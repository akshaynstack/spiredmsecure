# Dot-source this file before running cargo/rustc manually:
#   . E:\SpiredmSecure\scripts\dev-env.ps1
# Keeps all Rust tooling, caches, temp files and build output on E:.

$env:CARGO_HOME       = 'E:\Rust\cargo'
$env:RUSTUP_HOME      = 'E:\Rust\rustup'
$env:CARGO_TARGET_DIR = 'E:\SpiredmSecure\target'
$env:TEMP             = 'E:\Rust\tmp'
$env:TMP              = 'E:\Rust\tmp'

$prefix = 'E:\Rust\cargo\bin;E:\Rust\tools\w64devkit\bin'
$current = $env:Path
if ($current -notlike "$prefix*") {
    $env:Path = "$prefix;$current"
}

Write-Host 'SpiredmSecure Rust dev env (E: drive only)' -ForegroundColor Green
Write-Host "  CARGO_HOME       = $env:CARGO_HOME"
Write-Host "  RUSTUP_HOME      = $env:RUSTUP_HOME"
Write-Host "  CARGO_TARGET_DIR = $env:CARGO_TARGET_DIR"
