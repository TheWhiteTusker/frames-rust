# Fails if the player draws anything that exists only for editing.
# Usage: scripts\check-player-dom.ps1 -Url http://localhost:3010/play/<slug>
# The API at that address must be on a temporary database, never the dev one.
param([Parameter(Mandatory = $true)][string]$Url)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "temp-db.ps1")
Assert-TempDatabase ([Uri]$Url).GetLeftPart([UriPartial]::Authority)
$ErrorActionPreference = "Continue"

$chrome = 'C:\Program Files\Google\Chrome\Application\chrome.exe'
$dom = & $chrome --headless=new --disable-gpu --virtual-time-budget=8000 --dump-dom $Url | Out-String
if ($dom -notmatch 'tl2|class="stage|dz-page') {
    Write-Error "The player did not render a frame at $Url"
    exit 2
}
$dom = $dom -replace '(?s)<style.*?</style>', ''
$forbidden = 'tl2-toolbar', 'tl2-plus', 'tl2-hit', 'contenteditable', 'data-placeholder', 'tl2-field', 'tl2-editable', 'tlx-tb', 'tlx-add', 'tlx-words', 'hero-edit', 'hero-empty', 'thumb-add', 'detail-words', 'detail-body-text', 'ly-handle', 'ly-guide', 'ly-editable', 'ly-empty', 'data-layer', 'data-item=', 'card-edit', 'dz-frame-empty', 'dc-box', 'dc-handle', 'dc-mini', 'dc-typing', 'dc-guide', 'dc-pages', 'dc-layer-row'
$found = $forbidden | Where-Object { $dom -match [regex]::Escape($_) }
if ($found) {
    Write-Error ("Edit-only elements in the player: " + ($found -join ', '))
    exit 1
}
Write-Host 'OK: the player renders no edit-only elements.'
