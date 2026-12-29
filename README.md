# LAN Broadcast

Turn a browser on another computer into a second Windows display. Drag a window onto the virtual monitor and everyone watching the LAN address sees the same desktop. The host encodes video once using NVIDIA NVENC.

> [!WARNING]
> Use a trusted private LAN. Anyone who can reach the stream on an allowed network can watch without a password. **System audio includes private calls and notifications from all displays.** Muting a browser only affects that viewer. Keep the service off the public internet.

| Host | Viewer |
| --- | --- |
| Windows 11 x64, NVIDIA GPU with H.264 NVENC | Current WebRTC browser with H.264 and Opus |
| One dedicated Virtual Display Driver monitor | No client installation |
| 1920 × 1080 at 60 Hz, stereo system audio | Fullscreen, volume and mute controls |

## Get started

1. Download the Windows x64 ZIP from **Releases** and extract it to a permanent folder. If no release is available, follow [Build from source](#build-from-source).
2. From the extracted folder, run the following in regular PowerShell. The script downloads FFmpeg, MediaMTX and the driver, checks SHA-256 hashes, and unpacks them. Internet access is only needed for setup.

   ~~~powershell
   powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\download-tools.ps1
   ~~~

3. Review the setup script. Open PowerShell **as administrator** in the same folder and run it once.

   ~~~powershell
   powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\setup.ps1
   ~~~

   Setup installs the signed virtual display driver if needed. It allows TCP 8080 and UDP 8189 for MediaMTX on the local subnet with the Windows Private profile. Restart if prompted. Keep a physical display primary and dedicate the virtual adapter to this app.

4. Launch **lan-broadcast.exe** as a regular user. Drag a window onto the new monitor.
5. Open the printed URL on another PC, for example `http://192.168.1.100:8080/screen/`. Choose the address on the same network as the viewer. Unmute in the browser to hear audio.
6. Press **Ctrl+C** on the host to stop streaming and disconnect the extra monitor. The driver stays installed.

## How it works

~~~mermaid
flowchart LR
  A[Virtual monitor] --> B[Desktop Duplication]
  B --> C[NVENC H.264]
  D[Windows audio] --> E[WASAPI loopback]
  E --> F[Opus]
  C --> G[Local MediaMTX server]
  F --> G
  G -->|WebRTC| H[Browser 1]
  G -->|WebRTC| I[Browser 2]
~~~

Rust controls the display, captures audio and supervises FFmpeg and MediaMTX. FFmpeg publishes a single stream over local RTSP. Each browser uses roughly 12 Mbps plus overhead. Slow viewers can drop frames. The console reports encoder throughput. Actual playback depends on the viewer and network.

WebRTC encrypts media. The viewer page and signaling use HTTP. No cloud server or external STUN service is required.

## Troubleshooting

| Symptom | Check |
| --- | --- |
| Missing monitor | Check Virtual Display Driver in Device Manager and keep the physical monitor primary. |
| Viewer cannot connect | Check the LAN address, Windows Private profile, firewall rules and Wi-Fi client isolation. Local TCP ports 8554, 9997 and 39861 must be free. |
| No sound | Unmute the browser. Use a shared-mode Windows playback endpoint with a floating-point mix format. Restart the host after switching devices. |
| Echo | Mute playback on the host to prevent loopback feedback. |
| Monitor remains after exit | Disconnect the virtual monitor in Windows Settings → System → Display. |

To uninstall, stop the app, remove the two LAN Broadcast firewall rules and uninstall the dedicated virtual display driver in Device Manager if no other application needs it.

## Build from source

Install Rust with the MSVC toolchain, Visual Studio C++ build tools and PowerShell 7 on Windows x64. From the repository root run:

~~~powershell
.\build.ps1
.\dist\lan-broadcast.exe
~~~

The build assembles a complete local distribution in `dist`. Skip the download step in [Get started](#get-started) and run setup from that folder before the first launch.

## Tests

~~~powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
~~~

On a host with NVENC, run either six-second loopback check from the distribution folder.

- `.\lan-broadcast.exe --self-test` uses generated graphics and silence.
- `.\lan-broadcast.exe --local-test` uses the real virtual display and system audio. It disconnects the display afterward.

With Node.js and Chrome installed, run `node browser-test.cjs` from the project root after building. It checks for two simultaneous local viewers. Add `--local-test` for real capture.

## Releases

Run `.\package.ps1` to create a Windows x64 ZIP and SHA-256 checksum in `artifacts`. The ZIP includes the app and setup scripts. It downloads third-party software separately during setup.

GitHub Actions checks pull requests and pushes to main. Pushing a tag matching the Cargo version, such as `v0.1.0`, creates a **draft** release with both files. Review the draft and test on Windows hardware before publishing.

## Runtime dependencies

Each project retains its own license.

- [FFmpeg 9.1 essentials](https://www.gyan.dev/ffmpeg/builds/) handles video and audio encoding.
- [MediaMTX 1.23.0](https://github.com/bluenviron/mediamtx/releases/tag/v1.23.0) serves WebRTC viewers.
- [Virtual Display Driver 26.12.3](https://github.com/VirtualDrivers/Virtual-Display-Driver/releases/tag/26.12.3) provides the extended desktop.

## License

LAN Broadcast is available under the [MIT License](LICENSE). Third-party tools and drivers retain their own licenses.
