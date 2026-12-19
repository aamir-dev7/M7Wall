<div align="center">

<img src="assets/brand/m7wall-hero.jpg" width="880" alt="M7Wallpaper — Your desktop, alive.">

<br><br>

# M7Wallpaper

**Fast, lightweight, zero-bloat live wallpapers for Windows — with Linux and Android tracks built alongside it.**

Play your own videos or interactive audio-reactive shaders right behind your icons while keeping CPU, RAM, and VRAM surprisingly low.

<p>
  <a href="https://github.com/aamir-dev7/M7Wall/actions/workflows/windows-build.yml">
    <img src="https://github.com/aamir-dev7/M7Wall/actions/workflows/windows-build.yml/badge.svg" alt="Windows build">
  </a>
  <a href="https://github.com/aamir-dev7/M7Wall/actions/workflows/linux-build.yml">
    <img src="https://github.com/aamir-dev7/M7Wall/actions/workflows/linux-build.yml/badge.svg" alt="Linux build">
  </a>
  <a href="https://github.com/aamir-dev7/M7Wall/actions/workflows/android-build.yml">
    <img src="https://github.com/aamir-dev7/M7Wall/actions/workflows/android-build.yml/badge.svg" alt="Android build">
  </a>
</p>

<p>
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D6?style=for-the-badge&logo=windows11&logoColor=white" alt="Windows 10/11 x64">
  <img src="https://img.shields.io/badge/Rust-2024-E45B2A?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 2024">
  <img src="https://img.shields.io/badge/Linux-Wayland%20%2F%20X11-FCC624?style=for-the-badge&logo=linux&logoColor=black" alt="Linux">
  <img src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?style=for-the-badge&logo=android&logoColor=white" alt="Android">
  <img src="https://img.shields.io/badge/License-MIT-7C5CFF?style=for-the-badge" alt="MIT License">
</p>

<p>
  <a href="https://github.com/aamir-dev7/M7Wall/releases/latest"><strong>⬇️ Download Latest</strong></a>
  &nbsp;·&nbsp;
  <a href="https://discord.gg/wKncq53GpF"><img src="assets/icons/discord-blurple.svg" width="16" alt=""> <strong>Discord</strong></a>
  &nbsp;·&nbsp;
  <a href="https://www.youtube.com/@Minatodev7"><strong>📺 YouTube</strong></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/aamir-dev7/M7Wall/issues"><strong>🐛 Report a Bug</strong></a>
</p>

</div>

---

## Why M7Wallpaper?

Most live wallpaper apps bundle a whole browser engine in the background and quietly chew through RAM while you game. **M7Wallpaper doesn't.**

It's a small native **Rust** app split into two processes: a feather-light **daemon** that owns playback and the tray icon, and **Studio** — a separate UI for your library, live hover previews, and settings. Close Studio whenever you want; your wallpaper keeps running smoothly with almost no overhead.

<div align="center">
  <img src="assets/screenshots/m7wall-showcase.jpg" width="880" alt="M7Wallpaper across desktop, laptop, and mobile">
</div>

---

## ✨ What It Does

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/icons/play.svg" width="18" alt=""> <strong>Video Wallpapers</strong><br>
      Drop in MP4, WebM, or MKV files. Hardware-decoded through Windows Media Foundation with seamless looping and volume control.
    </td>
    <td width="50%" valign="top">
      <img src="assets/icons/shaders.svg" width="18" alt=""> <strong>Live Shaders</strong><br>
      Runs WGSL and HLSL (DXC) shaders that react to your cursor position, clicks, and display bounds — ships with 3 built-in scenes.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/icons/bolt.svg" width="18" alt=""> <strong>Automatic Lightweight Proxies</strong><br>
      Oversized 4K videos get converted to a display-sized H.264 proxy in the background at low priority so playback stays cool and quiet.
    </td>
    <td width="50%" valign="top">
      <img src="assets/icons/displays.svg" width="18" alt=""> <strong>Multi-Monitor Ready</strong><br>
      Pick a different wallpaper per display, or span a single scene cleanly across your entire desk. Mixed-DPI aware.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/icons/audio.svg" width="18" alt=""> <strong>Audio-Reactive Visuals</strong><br>
      Feeds live WASAPI loopback spectrum bands straight into your shaders, and reconnects automatically when you switch headphones.
    </td>
    <td width="50%" valign="top">
      <img src="assets/icons/pause.svg" width="18" alt=""> <strong>Smart Pause &amp; Low Power</strong><br>
      Uses Windows EcoQoS, pauses automatically for fullscreen apps or battery saver, and sleeps the render loop when held.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/icons/settings.svg" width="18" alt=""> <strong>Safe &amp; Self-Updating</strong><br>
      Broken files can never replace your active wallpaper. Built-in WinHTTP + SHA-256 updater keeps installs clean and verifiable.
    </td>
    <td width="50%" valign="top">
      <img src="assets/icons/check.svg" width="18" alt=""> <strong>Starts Without Admin</strong><br>
      Per-user install under 13 MB, static CRT (no VC++ Redistributable), auto-starts at sign-in, and uninstalls cleanly.
    </td>
  </tr>
</table>

> **Ships with 3 interactive shaders:** `anime_multiverse` (night ocean & energy wisps), `nebula_drift` (deep-space parallax nebula), and `synthwave_grid` (retro sun & horizon grid). Writing your own? Check [`assets/shaders/uniforms.wgsl`](assets/shaders/uniforms.wgsl) for the uniform layout.

---

## ⚡ Real Performance

Measured on **Windows 11 · RTX 3050 · 1920×1080** playing a 4K / 30 FPS video via its cached 1080p proxy:

| Metric | Measured |
|:--|:--|
| **Playback** | **29.6 FPS** avg (30 FPS source) |
| **Daemon CPU** | **~0.4%** (across 12 logical cores) |
| **RAM** | **~85 MiB** avg (~101 MiB peak) |
| **Dedicated VRAM** | **~91 MiB** (down from ~312 MiB direct 4K on a GTX 1660 SUPER) |
| **Paused CPU** | **~0.1%** (render loop sleeps) |

*Numbers come from real playback on one test rig — results vary slightly by GPU driver and video codec.*

---

## 🧭 Platforms

| Platform | Status | Stack | Packaging |
|:--|:--|:--|:--|
| **Windows 10 (1809+) / 11 x64** | 🟢 **Stable** | Rust 2024 · D3D12 / Vulkan / GL · Media Foundation · WinHTTP | `M7Wallpaper-Setup.exe` (< 13 MiB) |
| **Linux x86_64** | 🟡 **Preview** | Standalone Rust (`platforms/linux/`) · `wlr-layer-shell` + X11 · `wgpu` · PipeWire/PulseAudio | `.deb` & `AppImage` |
| **Android 8.0+ (API 26–35)** | 🟡 **Preview** | Standalone Kotlin (`platforms/android/`) · GLES 3.0 · `MediaCodec` · Audio FFT | `APK` |

> Linux Wayland supports `wlr-layer-shell` compositors (KDE Plasma 6, Hyprland, Sway, River, Niri) plus X11. GNOME Wayland notes live in [`platforms/linux/packaging/gnome-wayland-note.md`](platforms/linux/packaging/gnome-wayland-note.md).

---

## 🚀 Quick Start (Windows)

1. Download **`M7Wallpaper-Setup.exe`** from the [latest release](https://github.com/aamir-dev7/M7Wall/releases/latest) (optionally verify against `SHA256SUMS.txt`).
2. Run the installer — per-user, no admin prompt, no extra runtimes needed.
3. Studio opens with 3 ready-to-use shaders. Hit **+ Import** to add your own videos or shaders.
4. Hover any card to preview it muted, click to apply, and close Studio anytime — the daemon stays in your tray.

**Shortcuts & Data**
- `Ctrl + Alt + Right` — switch to next wallpaper
- Library, thumbnails, and settings live in `%APPDATA%\M7Wall`
- Rotating logs live in `%APPDATA%\M7Wall\logs\` (`studio.log`, `daemon.log`) — also reachable via **Settings → Open diagnostic logs**
- Telemetry is **off by default** and strictly anonymous if you opt in

---

## 🛠️ Build From Source

Requires **Rust 1.95+**, **Visual Studio C++ Build Tools**, and the **Windows SDK**:

```powershell
rustup target add x86_64-pc-windows-msvc
cargo fmt --all -- --check
cargo check --workspace --locked --target x86_64-pc-windows-msvc
cargo build --workspace --release --locked --target x86_64-pc-windows-msvc
```

### Package the Windows Installer

Install [Inno Setup 6 or 7](https://jrsoftware.org/inno-setup/downloads), then run:

```powershell
.\installer\build.ps1
```

This locates `ISCC.exe`, verifies DXC v1.10.2611 by SHA-256, precompiles the 3 built-in shaders, and writes **`dist\M7Wallpaper-Setup.exe`** while keeping the installer within its 13 MiB budget.

---

## 🗂️ Repository Layout

```text
crates/
  daemon/     wallpaper engine, tray icon, Media Foundation video, shaders, audio
  studio/     library & settings UI (separate process over named-pipe IPC)
  shared/     config, display helpers, IPC protocol, updater, diagnostics
assets/       reproducible logo/icon artwork, UI SVGs, example shaders, screenshots
installer/    per-user Inno Setup scripts & CI build helper
platforms/
  linux/      isolated Linux Rust workspace (Wayland/X11, .deb & AppImage)
  android/    isolated Android Kotlin project (GLES 3.0, MediaCodec, audio FFT)
```

---

## 🤝 Contributing & License

Pull requests and bug reports are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) for the short guidelines.

Licensed under **MIT** — see [LICENSE](LICENSE). Bundled components keep their original licenses in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

<div align="center">
  <br>
  <strong>Built by <a href="https://github.com/aamir-dev7">Minato Dev7</a></strong><br>
  <a href="https://github.com/aamir-dev7">GitHub</a> · <a href="https://www.youtube.com/@Minatodev7">YouTube</a> · <a href="https://discord.gg/wKncq53GpF">Discord</a>
</div>
