$ErrorActionPreference = "Stop"
cargo test --release
cargo build --release
$bin = Join-Path $PSScriptRoot "..\..\target\release\openfrond.exe"
Write-Host "Standalone Windows executable ready: $bin" -ForegroundColor Green
