# Build SpiredmSecure (release) entirely on E:.
# Usage:  powershell -ExecutionPolicy Bypass -File E:\SpiredmSecure\scripts\build.ps1 [-Run]
param([switch]$Run)

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'dev-env.ps1')

Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    Write-Host 'Building SpiredmSecure (release)...' -ForegroundColor Cyan
    & cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }

    $exe = Join-Path $env:CARGO_TARGET_DIR 'release\spiredmsecure.exe'
    if (-not (Test-Path -LiteralPath $exe)) {
        # fallback when CARGO_TARGET_DIR points elsewhere
        $exe = Join-Path (Split-Path $PSScriptRoot -Parent) 'target\release\spiredmsecure.exe'
    }
    Write-Host "Built: $exe" -ForegroundColor Green
    if ($Run) {
        Write-Host 'Launching...' -ForegroundColor Cyan
        Start-Process -FilePath $exe
    }
}
finally {
    Pop-Location
}
