<div align="center">

<img src="assets/brand/m7wall-hero.jpg" width="900" alt="M7Wallpaper across Windows, Linux, and Android">

<br><br>

# M7Wallpaper

**Native, zero-bloat live wallpapers for Windows, Android, and Linux.**

Play videos or interactive GPU shaders right behind your icons with minimal CPU, RAM, and VRAM overhead — no embedded browser engine, no bloat.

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
  <img src="https://img.shields.io/badge/Android-8.0%2B-3DDC84?style=for-the-badge&logo=android&logoColor=white" alt="Android 8.0+">
  <img src="https://img.shields.io/badge/Linux-Wayland%20%2F%20X11-FCC624?style=for-the-badge&logo=linux&logoColor=black" alt="Linux Wayland/X11">
  <img src="https://img.shields.io/badge/License-MIT-7C3AED?style=for-the-badge" alt="MIT License">
</p>

<p>
  <a href="https://github.com/aamir-dev7/M7Wall/releases/latest"><strong>⬇️ Download Latest (All Platforms)</strong></a>
  &nbsp;·&nbsp;
  <a href="https://discord.com/invite/TNChyf7ZH3"><img src="assets/icons/discord-blurple.svg" width="16" alt=""> <strong>Discord</strong></a>
  &nbsp;·&nbsp;
  <a href="https://www.youtube.com/@Minatodev7"><strong>📺 YouTube</strong></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/aamir-dev7/M7Wall/issues"><strong>🐛 Report a Bug</strong></a>
</p>

</div>

---

## Downloads

Every GitHub **Latest** release bundles all three platforms together with a unified **`SHA256SUMS.txt`**.

| Platform | Status | Latest Download | Size |
|:--|:--|:--|:--|
| **Windows 10 (1809+) / 11 x64** | 🟢 **Stable** | [`M7Wallpaper-Setup.exe`](https://github.com/aamir-dev7/M7Wall/releases/latest/download/M7Wallpaper-Setup.exe) (`v0.1.17`) | 9.11 MB |
| **Android 8.0+ (API 26–35)** | 🟢 **Ready (Signed)** | [`app-release.apk`](https://github.com/aamir-dev7/M7Wall/releases/latest/download/app-release.apk) (`android-v0.1.10`) | 1.76 MB |
| **Linux x86_64 (Debian/Ubuntu/Mint/Pop!_OS)** | 🟢 **Ready** | [`m7wall_0.1.8_amd64.deb`](https://github.com/aamir-dev7/M7Wall/releases/latest/download/m7wall_0.1.8_amd64.deb) (`linux-v0.1.8`) | 7.78 MB |
| **Linux x86_64 (All Distros / Fedora / Arch)** | 🟢 **Ready** | [`M7Wallpaper-0.1.8-x86_64.AppImage`](https://github.com/aamir-dev7/M7Wall/releases/latest/download/M7Wallpaper-0.1.8-x86_64.AppImage) (`linux-v0.1.8`) | 9.89 MB |

Arch-based distro users (Arch, EndeavourOS, CachyOS, Manjaro) can also build directly from the attached **`PKGBUILD`** on [`linux-v0.1.8`](https://github.com/aamir-dev7/M7Wall/releases/tag/linux-v0.1.8) (see [`platforms/linux/packaging/aur/README.md`](platforms/linux/packaging/aur/README.md)).

> **Android sideload note:** Because M7Wallpaper is not on Google Play Store yet, Play Protect may show an *"Unknown app"* prompt on first install — tap **More details → Install anyway**. The APK is signed, strictly silent, and requests only **`INTERNET`** (catalog/update checks) and **`REQUEST_INSTALL_PACKAGES`** (in-app updates).

---

<div align="center">
  <img src="assets/brand/m7wall-showcase.jpg" width="900" alt="M7Wallpaper UI across Windows, Android, and Linux">
</div>

---

## Built-In Interactive Shaders (All 3 Platforms)

All three platforms ship the same curated GPU shader collection — ported natively to **HLSL** (Windows), **WGSL** (Linux), and **GLSL ES 3.0** (Android):

| Shader | Description | Interaction |
|:--|:--|:--|
| **`ronin_storm`** | Kurosawa midnight rain rooftop samurai arena with persistent combat simulation | Move/tap to dash, slash enemies, and trigger storm impacts |
| **`void_singularity`** | Volumetric gravitational-lensing black hole with relativistic Doppler accretion disk | Move/drag to orbit camera, press to pulse lensing |
| **`koi_eclipse`** | Golden-dusk temple koi pond with domain-warped caustics, lilies, and lotuses | Move/touch to ripple water and gently attract koi |

---

## Real Measured Performance

Baseline numbers captured on real hardware (older build benchmarks; results vary by GPU driver, resolution, and codec):

### Windows 11 x64 (`v0.1.5` baseline)
Playing a **`4096 × 1714 · 30 FPS`** MP4 wallpaper (active playback):

| Metric | Measured |
|:--|:--|
| **CPU** | **0.0%** |
| **GPU** | **0.0%** |
| **VRAM** | **74 MB** |
| **RAM** | **78 MB** |
| **Installer (`v0.1.17`)** | **9.11 MB** (no VC++ Redistributable required) |

### Android 15 (`v0.1.2` baseline)
Live wallpaper active on a budget **Moto G05** (`MediaTek MT6769V/CB`):

| Metric | Measured |
|:--|:--|
| **Total PSS RAM** | **47.4 MB** (`~4.8 MB` Java · `~3.5 MB` Native · `~24.4 MB` Graphics/EGL) |
| **CPU** | **~15.6–17.0%** of 1 core (~2% total across 8 cores) |
| **Audio** | **Strictly silent** (zero audio playback, zero mic permissions) |
| **APK Size (`android-v0.1.10`)** | **1.76 MB** |

### Linux x86_64 (`linux-v0.1.8`)
Standalone Rust workspace supporting **`wlr-layer-shell`** compositors (**Hyprland**, **Sway**, **Niri**, **KDE Plasma 6**, **River**) and **X11**, with:
- Fullscreen auto-pause on **X11**, **Hyprland** (`hyprctl`), **Sway** (`swaymsg`), and **Niri** (`niri msg --json`).
- Native Wayland **`wl_pointer`** cursor tracking for interactive shaders on desktop surfaces.
- GNOME Wayland notes: [`platforms/linux/packaging/gnome-wayland-note.md`](platforms/linux/packaging/gnome-wayland-note.md).

---

## Features

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/icons/play.svg" width="18" alt=""> <strong>Video Wallpapers</strong><br>
      Hardware-decoded MP4, WebM, and MKV playback with seamless looping and Fill / Fit / Stretch / Span scaling.
    </td>
    <td width="50%" valign="top">
      <img src="assets/icons/shaders.svg" width="18" alt=""> <strong>Interactive GPU Shaders</strong><br>
      Native HLSL (Windows), WGSL (Linux), and GLSL ES 3.0 (Android) shipping with <code>ronin_storm</code>, <code>void_singularity</code>, and <code>koi_eclipse</code>.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/icons/bolt.svg" width="18" alt=""> <strong>Discover Catalog</strong><br>
      Browse and download curated online wallpapers directly in-app with background downloads and strict SHA-256 verification.
    </td>
    <td width="50%" valign="top">
      <img src="assets/icons/displays.svg" width="18" alt=""> <strong>Multi-Monitor &amp; Lite-GPU Tuning</strong><br>
      Per-monitor assignments, mixed-DPI scaling, automatic low-VRAM / iGPU lite profile (720p cap), and adaptive FPS governor.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/icons/pause.svg" width="18" alt=""> <strong>Smart Pause &amp; Low Power</strong><br>
      Pauses automatically on fullscreen games/apps, screen-off, or battery saver — with GPU-stress gating for background proxy encoding.
    </td>
    <td width="50%" valign="top">
      <img src="assets/icons/settings.svg" width="18" alt=""> <strong>Safe &amp; Self-Updating</strong><br>
      Per-user SID-isolated IPC, automatic DX12 → Vulkan/GL fallback after driver panics, and HTTPS + SHA-256 verified auto-updaters.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/icons/audio.svg" width="18" alt=""> <strong>Desktop Audio-Reactive</strong><br>
      WASAPI loopback spectrum bands on Windows and PipeWire/PulseAudio on Linux. Android remains strictly silent.
    </td>
    <td width="50%" valign="top">
      <img src="assets/icons/check.svg" width="18" alt=""> <strong>Privacy First</strong><br>
      Anonymous diagnostics are <strong>off by default</strong> and never upload wallpaper names, file paths, or screenshots.
    </td>
  </tr>
</table>

---

## Quick Start

### Windows
1. Download and run [`M7Wallpaper-Setup.exe`](https://github.com/aamir-dev7/M7Wall/releases/latest/download/M7Wallpaper-Setup.exe) (per-user install, no admin required).
2. Studio launches with 3 built-in interactive shaders — click **+ Add Wallpaper** or open **Discover** to download more.
3. Close Studio anytime; the lightweight daemon keeps running in your system tray.
4. Press `Ctrl + Alt + Right` to cycle wallpapers. Logs live in `%APPDATA%\M7Wall\logs\`.

### Android
1. Install [`app-release.apk`](https://github.com/aamir-dev7/M7Wall/releases/latest/download/app-release.apk).
2. Tap **Set as Live Wallpaper** and select a video or shader (a clear notice appears if Battery Saver is pausing playback).
3. Check **Settings → Updates** anytime for SHA-256 verified updates.

### Linux
- **Debian / Ubuntu / Mint / Pop!_OS:** `sudo apt install ./m7wall_0.1.8_amd64.deb`
- **Other distros:** `chmod +x M7Wallpaper-0.1.8-x86_64.AppImage && ./M7Wallpaper-0.1.8-x86_64.AppImage`
  *(If your distro lacks `libfuse2`, append `--appimage-extract-and-run`.)*
- **Optional (video wallpapers):** `sudo apt install ffmpeg`

---

## Build From Source

### Windows
Requires **Rust 1.95+**, **Visual Studio C++ Build Tools**, and the **Windows SDK**:

```powershell
rustup target add x86_64-pc-windows-msvc
cargo fmt --all -- --check
cargo check --workspace --locked --target x86_64-pc-windows-msvc
cargo test --workspace --locked --target x86_64-pc-windows-msvc
cargo build --workspace --release --locked --target x86_64-pc-windows-msvc
```

Package the installer with [Inno Setup 6 or 7](https://jrsoftware.org/inno-setup/downloads):

```powershell
.\installer\build.ps1
```

### Linux & Android
- **Linux:** `platforms/linux/` (built via [`.github/workflows/linux-build.yml`](.github/workflows/linux-build.yml))
- **Android:** `platforms/android/` (built & signed via [`.github/workflows/android-build.yml`](.github/workflows/android-build.yml))
- **Unified Latest Sync:** [`tools/sync-latest-release.sh`](tools/sync-latest-release.sh) mirrors all 3 platform builds onto the Latest GitHub release automatically.

---

## Repository Layout

```text
crates/
  daemon/     wallpaper engine, tray icon, Media Foundation video, HLSL shaders, arena, audio
  studio/     library, Discover & settings UI (separate process over SID-scoped named-pipe IPC)
  shared/     config, display helpers, IPC protocol, catalog, updater, diagnostics
assets/       brand artwork, UI SVGs, HLSL shaders (ronin_storm, void_singularity, koi_eclipse)
installer/    per-user Inno Setup scripts & CI build helper
tools/        unified multi-platform release sync script
platforms/
  linux/      isolated Linux Rust workspace (Wayland/X11, WGSL shaders, arena, .deb, AppImage, AUR PKGBUILD)
  android/    isolated Android Kotlin project (GLES 3.0, GLSL shaders, RoninArena, silent MediaPlayer)
```

---

## Contributing & License

Pull requests and bug reports are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

Licensed under **MIT** — see [LICENSE](LICENSE). Bundled components retain their original licenses in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

<div align="center">
  <br>
  <strong>Built by <a href="https://github.com/aamir-dev7">Minato Dev7</a></strong><br>
  <a href="https://github.com/aamir-dev7">GitHub</a> · <a href="https://www.youtube.com/@Minatodev7">YouTube</a> · <a href="https://discord.com/invite/TNChyf7ZH3">Discord</a>
</div>
