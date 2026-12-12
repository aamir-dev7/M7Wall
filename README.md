<div align="center">
  <a href="https://github.com/aamir-dev7/M7Wall">
    <img src="assets/brand/m7wall_logo_512.png" width="112" alt="M7Wallpaper logo">
  </a>
  <h1>M7Wallpaper</h1>
  <p>A native live wallpaper app for Windows, built with Rust.</p>
  <p>
    <a href="https://github.com/aamir-dev7">GitHub</a> ·
    <a href="https://www.youtube.com/@Minatodev7">YouTube</a> ·
    <a href="https://discord.gg/wKncq53GpF"><img src="assets/icons/discord-blurple.svg" width="18" alt=""> Discord</a>
  </p>
  <p>
    <a href="https://github.com/aamir-dev7/M7Wall/actions/workflows/windows-build.yml">
      <img src="https://github.com/aamir-dev7/M7Wall/actions/workflows/windows-build.yml/badge.svg" alt="Windows build">
    </a>
  </p>
</div>

M7Wallpaper plays your own videos and shaders as desktop wallpapers. The daemon handles playback and the tray icon; Studio is a separate app for managing the library and settings. Closing Studio leaves the wallpaper running.

## What it does

- Starts with an empty library. No wallpaper videos, shader presets, or sample scenes are bundled.
- Hover over a library card for a muted live preview. Move the pointer away to stop it, or click the card to apply the wallpaper.
- Plays local MP4, WebM, and MKV files through Windows Media Foundation.
- Imports WGSL and HLSL shaders. HLSL needs the DirectX Shader Compiler (DXC).
- Supports per-display assignments, scaling controls, pause and resume, and a system tray menu.
- Can pause rendering for qualifying full-screen apps or while on battery.
- Registers a no-delay, current-user logon task by default when installed. You can change this in Settings.

M7Wallpaper is an early Windows x64 project. Its low-resource goal is still being measured; current requirements and known gaps are listed in [Verification](docs/VERIFICATION.md).

## Requirements

- Windows 11 x64. Windows 10 22H2 is an intended target, but has not been verified in the current build.
- A Direct3D 12-capable graphics adapter for shader rendering.
- Video codecs provided by Windows Media Foundation. File support varies with the installed codecs.
- The current Microsoft Visual C++ x64 runtime may be needed on a clean Windows installation: [download it from Microsoft](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist/).

Windows ARM64, macOS, and Linux are not supported. The app has not been checked across a broad range of graphics cards or multi-monitor setups, so there is no universal hardware or performance guarantee.

## Run from a build

Start `m7wall-studio.exe` from the release folder. Keep `m7wall-daemon.exe` beside it. Studio starts the daemon if needed. Closing Studio leaves playback running. Use **Exit** in the tray menu to stop it. The installer schedules the daemon to start at sign-in without a configured delay.

Settings and the thumbnail cache are stored under `%APPDATA%\M7Wall`. Oversized videos may be converted to a display-sized H.264 proxy in the background. The original stays in the library, and playback switches only after the proxy passes a first-frame decode check. The first conversion can temporarily use more CPU and memory; see [Verification](docs/VERIFICATION.md) for the available measurements.

## Build on Windows x64

Install Rust 1.95 or newer, Visual Studio C++ Build Tools, and a Windows SDK. In an x64 Developer PowerShell, run:

```powershell
rustup target add x86_64-pc-windows-msvc
cargo fmt --all -- --check
cargo check --workspace --locked --target x86_64-pc-windows-msvc
cargo build --workspace --release --locked --target x86_64-pc-windows-msvc
```

The executables are written to `target\x86_64-pc-windows-msvc\release`. The logo PNG, tray icon, and multi-size Windows icon are generated reproducibly from `assets/brand/m7w_mark.svg` during the build.

## Build the installer

Install [Inno Setup 7](https://jrsoftware.org/inno-setup/downloads) and download the Windows archive from the [DXC v1.10.2611 release](https://github.com/microsoft/DirectXShaderCompiler/releases/tag/v1.10.2611). Extract it so the selected folder contains `dxc.exe`, `dxcompiler.dll`, and the DXC license files, then run:

```powershell
.\installer\build.ps1 -DxcDirectory "C:\path\to\dxc" -InnoCompiler "C:\Program Files (x86)\Inno Setup 7\ISCC.exe"
```

The installer is written to `dist\M7Wallpaper-Setup.exe`. Inno Setup has separate commercial-use terms; check its [current licensing page](https://jrsoftware.org/isorder.php) before building it for commercial use. This does not change the MIT license on M7Wallpaper's source code.

## Project layout

- `crates/daemon` — wallpaper playback, tray, and Windows integrations
- `crates/studio` — library and settings UI
- `crates/shared` — configuration, display helpers, and named-pipe protocol
- `assets/brand` and `assets/icons` — local, reproducible branding and interface icons
- `installer` — per-user Windows setup scripts

## License

M7Wallpaper is licensed under the [MIT License](LICENSE). Third-party libraries and the bundled DXC compiler keep their own licenses; see [Third-party notices](THIRD-PARTY-NOTICES.txt).

<p align="center">
  Made by <a href="https://github.com/aamir-dev7">Minato Dev7</a> ·
  <a href="https://www.youtube.com/@Minatodev7">YouTube channel</a>
</p>
