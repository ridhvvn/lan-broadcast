$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
function Expand-ReleasePackage($name,$url,$hash) {
    $archive="tools/$name.zip"
    if (!(Test-Path $archive)) {
        Invoke-WebRequest $url -OutFile "$archive.part"
        Move-Item "$archive.part" $archive
    }
    if ((Get-FileHash $archive).Hash -ne $hash){throw "Unexpected $name archive. Check the release version and hash."}
    Expand-Archive $archive "tools/$name" -Force
}
New-Item -ItemType Directory -Force tools | Out-Null
Expand-ReleasePackage ff 'https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.zip' 'B9BBBB3ACECE000CBEEC994F856649354E52C773807841E78908374B24D658FD'
Expand-ReleasePackage mtx 'https://github.com/bluenviron/mediamtx/releases/download/v1.23.0/mediamtx_v1.23.0_windows_amd64.zip' '4BD2A2D5347C9644FAA1479AACFB6BD7D376870F4B27A60DE829AC8D3C5A1534'
Expand-ReleasePackage vdd 'https://github.com/VirtualDrivers/Virtual-Display-Driver/releases/download/26.12.3/VirtualDisplayDriver-x64.Driver.Only.zip' '9238068C6288E05445381E7BFB111D71E1A554D44F5F9293D5156D181C83C066'
Copy-Item tools/ff/ffmpeg-9.1-essentials_build/bin/ffmpeg.exe tools/ffmpeg.exe -Force
