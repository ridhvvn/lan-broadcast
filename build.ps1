$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo build --release --locked
if ($LASTEXITCODE) { throw 'Cargo build failed' }

New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target/release/lan-broadcast.exe,README.md,setup.ps1,mediamtx.yml,download-tools.ps1 dist -Force
if (Test-Path LICENSE) { Copy-Item LICENSE dist -Force }
& ./download-tools.ps1
New-Item -ItemType Directory -Force dist/tools/mtx,dist/tools/vdd | Out-Null
Copy-Item tools/ffmpeg.exe dist/tools -Force
Copy-Item tools/ff/ffmpeg-9.1-essentials_build/LICENSE dist/tools/FFmpeg-LICENSE.txt -Force
Copy-Item tools/mtx/mediamtx.exe,tools/mtx/LICENSE dist/tools/mtx -Force
Copy-Item tools/vdd/* dist/tools/vdd -Force
