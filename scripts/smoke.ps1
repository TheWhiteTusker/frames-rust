# End-to-end check of the API. Never runs against the dev database.
#   .\scripts\smoke.ps1                          makes a temporary database and API, then removes them
#   .\scripts\smoke.ps1 -Base http://host:port   uses an API you started on a temporary database
param([string]$Base)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "temp-db.ps1")

# cargo and psql report progress on stderr, so judge them by their exit code.
function Invoke-Tool($what, [scriptblock]$run) {
    $ErrorActionPreference = "Continue"
    & $run
    if ($LASTEXITCODE -ne 0) { throw "$what failed (exit code $LASTEXITCODE)" }
}
# The server the temporary database is made on: TEST_DATABASE_URL (environment or .env), otherwise
# the local Docker database. Only this machine is accepted, so checks never reach Neon.
# Needs psql (it comes with PostgreSQL) on the PATH.
function Get-TestServerUrl {
    $url = $env:TEST_DATABASE_URL
    if (-not $url) {
        $line = Get-Content (Join-Path $Root ".env") -ErrorAction SilentlyContinue |
            Where-Object { $_ -match '^\s*TEST_DATABASE_URL=' } | Select-Object -First 1
        if ($line) { $url = ($line -replace '^\s*TEST_DATABASE_URL=', '').Trim().Trim('"') }
    }
    if (-not $url) { $url = "postgres://frames:frames@localhost:5432/frames" }
    $hostName = ([Uri]$url).Host
    if ($hostName -notin "localhost", "127.0.0.1", "[::1]" -or $url -match '[?&]host(addr)?=') {
        throw "Refusing to run: TEST_DATABASE_URL must be a database on this machine."
    }
    return $url
}
function Invoke-Sql($sql) {
    if (-not (Get-Command psql -ErrorAction SilentlyContinue)) { throw "psql is not on the PATH (it comes with PostgreSQL)." }
    $url = Get-TestServerUrl
    Invoke-Tool "database command" { psql $url -q -c $sql }
}

$server = $null
$database = $null
function Stop-Temporary {
    if ($script:server -and -not $script:server.HasExited) {
        Stop-Process -Id $script:server.Id -Force
        $script:server.WaitForExit()
    }
    if ($script:database) { Invoke-Sql "drop database if exists $($script:database) with (force)" }
}

Push-Location $Root
try {
    if (-not $Base) {
        $database = "frames_smoke_$PID"
        $Base = "http://127.0.0.1:3010"
        $busy = $false
        try { Invoke-RestMethod "$Base/api/health" -TimeoutSec 2 | Out-Null; $busy = $true } catch {}
        if ($busy) { throw "Something already answers on port 3010. Stop it first." }

        $saved = @{}
        foreach ($n in "DATABASE_URL", "DATABASE_URL_UNPOOLED", "BIND_ADDR", "CARGO_TARGET_DIR") { $saved[$n] = [Environment]::GetEnvironmentVariable($n) }
        try {
            # Its own build folder: a running dev server locks the usual one.
            $env:CARGO_TARGET_DIR = "target\verify"
            Write-Host "Building the API..."
            Invoke-Tool "cargo build" { cargo build -q -p frames-api }
            Invoke-Sql "create database $database"
            $env:DATABASE_URL = (Get-TestServerUrl) -replace '/[^/?]+(\?.*)?$', "/$database`$1"
            $env:DATABASE_URL_UNPOOLED = $env:DATABASE_URL
            $env:BIND_ADDR = "127.0.0.1:3010"
            # Template pictures: one tiny local image stands in for each, nothing is downloaded.
            Invoke-Tool "picture fixture" { & (Join-Path $Root "target/verify/debug/frames-api.exe") seed-media --fixture | Out-Null }
            $log = Join-Path $env:TEMP "frames-smoke-api"
            $server = Start-Process -FilePath "$Root\target\verify\debug\frames-api.exe" -WorkingDirectory $Root `
                -PassThru -WindowStyle Hidden -RedirectStandardOutput "$log.log" -RedirectStandardError "$log.err"
        } finally {
            foreach ($n in $saved.Keys) { [Environment]::SetEnvironmentVariable($n, $saved[$n]) }
        }
        $up = $false
        for ($i = 0; $i -lt 60 -and -not $up; $i++) {
            try { Invoke-RestMethod "$Base/api/health" -TimeoutSec 2 | Out-Null; $up = $true } catch { Start-Sleep -Milliseconds 500 }
        }
        if (-not $up) { throw "The temporary API did not start. See $log.log" }
        Write-Host "Temporary database $database, API on $Base"
    }
    Assert-TempDatabase $Base

function Check($ok, $what) { if ($ok) { Write-Host "PASS  $what" -ForegroundColor Green } else { Write-Host "FAIL  $what" -ForegroundColor Red; $script:failed = $true } }
function Json($o) { $o | ConvertTo-Json -Depth 20 -Compress }
function Post($url, $body) { Invoke-RestMethod -Method Post -Uri "$Base$url" -ContentType "application/json" -Body (Json $body) }

# A company comes with its first (default) brand and that brand's theme
$company = Post "/api/companies" @{ name = "Smoke Co $PID" }
$brandUrl = "$Base/api/brands/$($company.default_brand_id)"
$brand = Invoke-RestMethod $brandUrl
Check ($brand.is_default -and $brand.theme_count -eq 1) "company created with a default brand and theme"

function Set-Accent($hex) {
    ($brand.palette | Where-Object name -eq "Accent").hex = $hex
    Invoke-RestMethod -Method Put -Uri $brandUrl -ContentType "application/json" -Body (Json @{ palette = @($brand.palette) }) | Out-Null
}
Set-Accent "#ff6600"

# Templates: the built-in ones are there
$tpls = Invoke-RestMethod "$Base/api/templates?scope=all&kind=interactive&main_type=timeline"
Check ($tpls.Count -ge 10) "built-in timeline templates listed"
$look = Invoke-RestMethod "$Base/api/templates/look"
$wave = $tpls | Where-Object name -like "Wave*"
Check ($wave.brand_id -eq $look.brand_id -and $wave.theme_id -eq $look.theme_id) "built-ins carry the template brand"
Check ($wave.content.main.events[0].detail.media.Count -eq 1) "built-ins have their imported pictures"

# Frame from template
$frame = Post "/api/frames" @{ name = "Smoke Frame"; kind = "interactive"; main_type = "timeline"; brand_id = $brand.id; width = 1920; height = 1080; interaction = "touch"; template_id = $tpls[0].id }
Check ($frame.slug -like "smoke-frame-*" -and $frame.content.theme.accent -eq "#ff6600") "frame created with brand theme copied"

# A colour change in the brand flags the frame but does not restyle it
Set-Accent "#00ff00"
$again = Invoke-RestMethod "$Base/api/frames/$($frame.id)"
Check ($again.content.theme.accent -eq "#ff6600" -and $again.theme_outdated) "editing the brand leaves the frame alone and flags it"

# Autosave with out-of-range values gets clamped
$content = $again.content
$content.width = 99999
Invoke-RestMethod -Method Put -Uri "$Base/api/frames/$($frame.id)" -ContentType "application/json" -Body (Json @{ content = $content }) | Out-Null
$saved = Invoke-RestMethod "$Base/api/frames/$($frame.id)"
Check ($saved.width -eq 7680) "update validates and clamps width"

# Player lookup by slug
$play = Invoke-RestMethod "$Base/api/play/$($frame.slug)"
Check ($play.id -eq $frame.id) "player fetch by slug"

# Media: upload, dedupe, Range
$tmp = Join-Path $env:TEMP "frames-smoke.png"
[IO.File]::WriteAllBytes($tmp, [Convert]::FromBase64String("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg=="))
$up1 = curl.exe -s -F "file=@$tmp;type=image/png" "$Base/api/media" | ConvertFrom-Json
$up2 = curl.exe -s -F "file=@$tmp;type=image/png" "$Base/api/media" | ConvertFrom-Json
Check ($up1[0].id -eq $up2[0].id -and $up1[0].width -eq 1) "upload stored once, dimensions read"
$id = $up1[0].id
$head = curl.exe -s -D - -o NUL -H "Range: bytes=0-7" "$Base/media/$id"
Check ($head -match "206" -and $head -match "(?i)content-range: bytes 0-7/") "Range request answered 206 with Content-Range"
$pdf = curl.exe -s -o NUL -w "%{http_code}" -F "file=@$PSCommandPath;type=application/pdf" "$Base/api/media"
Check ($pdf -eq "415") "non-media upload rejected"

# Screens and push
$screens = Invoke-RestMethod "$Base/api/screens"
Check ($screens.Count -ge 1) "mock screens listed"
$push = Post "/api/frames/$($frame.id)/push" @{ screen_id = $screens[0].id }
Check ($push.player_url -eq "/play/$($frame.slug)") "push returns player URL"
$after = Invoke-RestMethod "$Base/api/screens"
Check (($after | Where-Object id -eq $screens[0].id).now_showing -eq $frame.id) "screen reports now_showing"
Invoke-RestMethod -Method Delete -Uri "$Base/api/screens/$($screens[0].id)/push" | Out-Null
$gone = Invoke-RestMethod "$Base/api/screens"
Check ($null -eq ($gone | Where-Object id -eq $screens[0].id).now_showing) "remove clears now_showing"

# Deleting the frame hides it (the rest goes when the temporary database is dropped)
Invoke-RestMethod -Method Delete -Uri "$Base/api/frames/$($frame.id)" | Out-Null
$left = Invoke-RestMethod "$Base/api/frames"
Check ($null -eq ($left | Where-Object id -eq $frame.id)) "deleted frame is gone from the list"

} finally {
    Stop-Temporary
    Pop-Location
}

if ($script:failed) { exit 1 }
