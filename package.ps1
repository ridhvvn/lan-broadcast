param([string]$Tag)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$metadata = cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Unable to read Cargo metadata' }
$version = $metadata.packages[0].version
if ($Tag -and $Tag -cne "v$version") { throw "Expected tag v$version for this Cargo.toml" }

cargo build --locked --release --target x86_64-pc-windows-msvc
if ($LASTEXITCODE) { throw 'Release build failed' }
New-Item -ItemType Directory -Force artifacts | Out-Null
$zip = "artifacts/lan-broadcast-v$version-windows-x64.zip"
$files = @('target/x86_64-pc-windows-msvc/release/lan-broadcast.exe','mediamtx.yml','download-tools.ps1','setup.ps1','README.md')
if (Test-Path LICENSE) { $files += 'LICENSE' }
Compress-Archive -LiteralPath $files -DestinationPath $zip -Force
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  $(Split-Path $zip -Leaf)" | Set-Content "$zip.sha256" -Encoding ascii
Write-Host "Created $zip"
