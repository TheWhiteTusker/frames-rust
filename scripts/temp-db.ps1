# Shared by the check scripts (dot-source it). Tests and browser checks never touch the dev database.
$Root = Split-Path $PSScriptRoot -Parent

# DATABASE_URL from .env: the dev database.
function Get-DevDatabaseUrl {
    $line = Get-Content (Join-Path $Root ".env") -ErrorAction SilentlyContinue |
        Where-Object { $_ -match '^\s*DATABASE_URL=' } | Select-Object -First 1
    if (-not $line) { $line = (Get-Content (Join-Path $Root ".env.example") | Where-Object { $_ -match '^\s*DATABASE_URL=' }) }
    return ($line -replace '^\s*DATABASE_URL=', '').Trim().Trim('"')
}

function Get-DatabaseName($url) { return ($url -replace '\?.*$', '' -replace '^.*/', '') }

# Stops the script unless the API at $Base says it is on a database other than the dev one.
function Assert-TempDatabase($Base) {
    $dev = Get-DatabaseName (Get-DevDatabaseUrl)
    try { $health = Invoke-RestMethod "$Base/api/health" -TimeoutSec 10 }
    catch { throw "Refusing to run: no API answers at $Base." }
    if (-not $health.database) {
        throw "Refusing to run: the API at $Base does not say which database it uses (old build?)."
    }
    if ($health.database -eq $dev) {
        throw "Refusing to run: the API at $Base uses the dev database '$dev' (DATABASE_URL). Checks need a temporary one: run .\scripts\smoke.ps1 without -Base."
    }
}
