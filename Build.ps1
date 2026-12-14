$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Install Rust via rustup and reopen PowerShell.' }
& cargo test --all-targets
if ($LASTEXITCODE -ne 0) { throw 'Tests failed; executable not accepted.' }
& cargo build --release
if ($LASTEXITCODE -ne 0) { throw 'Build failed.' }
$exe = Join-Path $PSScriptRoot 'target/release/caro-iced.exe'
if (-not (Test-Path -LiteralPath $exe)) { throw 'Expected Windows executable not found.' }
Write-Host "Executable: $exe"
Get-FileHash -Algorithm SHA256 -LiteralPath $exe
