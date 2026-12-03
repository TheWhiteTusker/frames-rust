# Demo content for the dev database: the White Tusker pictures, then the 12 demo frames.
# Stop the API first (Windows locks the program file). Safe to run again: pictures already there are
# kept, and the demo frames are made only once.
$ErrorActionPreference = "Stop"
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    foreach ($command in "seed-media", "seed-demo") {
        $ErrorActionPreference = "Continue"
        cargo run -q -p frames-api -- $command
        if ($LASTEXITCODE -ne 0) { throw "$command failed (exit code $LASTEXITCODE)" }
        $ErrorActionPreference = "Stop"
    }
} finally {
    Pop-Location
}
