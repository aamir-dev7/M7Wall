# Archived product-planning draft

> This document preserves an earlier design draft. It is not a description of the shipped app or a verified compatibility promise. See the [README](../../README.md) and [verification notes](../VERIFICATION.md) for the current scope.

* **Product name:** M7Wallpaper
* **Draft date:** December 9, 2026
* **Target platform:** Windows x64 (`x86_64-pc-windows-msvc`); Windows 10 coverage is not verified.
* **Primary stack:** Rust 2024, Rust 1.95 or newer

## User-directed scope update

The initial wallpaper library must be empty. Package no sample wallpapers, shader presets, or wallpaper preview images. Built-in wallpaper art, sourcing, and packaging are deferred until they are discussed and decided separately.

* **License:** MIT

---

## 1. Executive Summary & Performance Budgets

**M7Wall** is a next-generation, ultra-lightweight native Windows live wallpaper engine engineered in 100% Rust by **Minato Dev7**. Unlike Chromium/WebView2-based engines (such as Lively Wallpaper) that consume 300–800 MB RAM and continuous background CPU, **M7Wall** operates via a zero-copy GPU hardware decoding pipeline and an on-demand glassmorphic studio UI that completely exits when closed.

### Non-Negotiable Telemetry Targets

| Metric | Desktop Active (1080p @ Auto/30 FPS) | Fullscreen Game / Heavy App Running | Studio UI Closed |
| :--- | :--- | :--- | :--- |
| **CPU Usage** | $\le 0.1\% - 0.3\%$ | $0.0\%$ (OS Event Hook sleep) | $0.0\%$ (Process exited) |
| **GPU Usage** | $\le 1.0\% - 2.2\%$ | $0.0\%$ | $0.0\%$ |
| **VRAM Usage** | $\le 18\text{ MB} - 26\text{ MB}$ | $0\text{ MB}$ (Complete `Drop`) | $0\text{ MB}$ |
| **System RAM** | $\le 14\text{ MB} - 18\text{ MB}$ | $\le 3\text{ MB} - 5\text{ MB}$ | $0\text{ MB}$ |
| **Release Binary** | `m7wall-daemon.exe` (~4–5 MB) | `m7wall-studio.exe` (~5–6 MB) | Single portable folder |

---

## 2. Brand Identity & Programmatic Asset Pipeline (Zero Neon / Zero AI Slop)

To ensure million-dollar Swiss-minimalist visual polish across the Windows executable icon, system tray, titlebar, and every UI button—without relying on muddy raster images—Codex must programmatically generate a complete, deterministic vector-to-raster asset suite during Milestone 1 (`build.rs` or `xtask` asset generator using `resvg` + `tiny-skia` + `ico`):

### 2.1 The **M7W** Geometric Monogram Mark
* **Visual Geometry:** Original, hand-authored interlocking **`M` + `7` + `W`** vector monogram, with balanced negative space and sharp chamfered joins.
* **Color Variants:**
  1. **App Icon (`assets/brand/m7wall_app.ico` & `m7wall_logo_512.png`):** Matte Obsidian rounded-square base (`#0E0D14`, subtle `1px` `#2A2738` border) with Brushed Platinum Silver (`#F1F5F9` / `#CBD5E1`) interlocking `M7W` mark and a subtle Royal Indigo (`#6366F1`) diagonal accent cut. Multi-layer Windows `.ico` containing crisp `16×16`, `24×24`, `32×32`, `48×48`, `64×64`, and `256×256` frames.
  2. **Header / Monochrome Mark (`assets/brand/m7w_mark.svg`):** Pure crisp `#F8FAFC` vector path rendered natively in the `m7wall-studio` top-left header alongside the `"M7Wall"` wordmark.
  3. **System Tray Icon (`assets/brand/m7wall_tray.png`):** High-contrast `32×32` `M7W` monogram optimized for crisp legibility on both light and dark Windows 11 taskbars.

### 2.2 Complete A-to-Z Custom UI Vector Icon Set (`assets/icons/*.svg`)
Every UI icon in `m7wall-studio` must be drawn on a strict `24×24` viewBox with uniform `1.6px` round-cap/join strokes (matching the Swiss-minimalist icon system):
* **Navigation Rail:** `library.svg` (layered gallery frames), `shaders.svg` (code brackets with geometric prism `</>`), `gaming.svg` (minimalist precision gamepad), `audio.svg` (symmetric vertical acoustic waveform), `displays.svg` (sleek monitor bezel), `settings.svg` (precision 8-tooth gear).
* **Media & Controls:** `play.svg`, `pause.svg`, `volume_high.svg`, `volume_mute.svg`, `plus.svg`, `search.svg`, `star_outline.svg`, `star_filled.svg`, `more_dots.svg`, `folder_open.svg`, `trash.svg`, `check.svg`, `chevron_down.svg`.
* **Window Chrome:** `win_minimize.svg`, `win_maximize.svg`, `win_restore.svg`, `win_close.svg`.
* **Windows Resource Embedding (`winres`):** Embed `m7wall_app.ico` and version metadata (`ProductName = "M7Wall"`, `CompanyName = "Minato Dev7"`) directly into both `m7wall-daemon.exe` and `m7wall-studio.exe` via `build.rs`.

---

## 3. Deep Technical Audit: Bugs, Legacy Traps & Dec 2026 Upgrades

To prevent compilation failures, black screens on Windows 11 24H2/25H2, or silent memory leaks, the following legacy pitfalls have been eliminated and replaced with December 2026 best practices:

1. **Modern Dec 2026 Crate Ecosystem:**
   * **`wgpu` `31.x` (MSRV `1.87+`):** Uses `wgpu::Instance::new(&InstanceDescriptor::default())`, modern `SurfaceConfiguration`, and `PipelineCache` for instant startup.
   * **`egui` / `eframe` `0.38.x`:** Uses modern `egui` 0.38 rendering with `egui_extras` SVG loader so every `assets/icons/*.svg` renders at native physical DPI sharpness.
   * **`windows` `0.61+`:** Uses strict typed handles, `PCWSTR` (`w!("...")`), and modern COM `Interface` traits.

2. **Windows 11 24H2 / 25H2 `WorkerW` Desktop Injection Bug (CRITICAL FIX):**
   * *The Bug:* On newer Windows 11 builds (`24H2+`), sending `0x052C` to `Progman` places `WorkerW` as a **child window inside `Progman`** behind `SHELLDLL_DefView` rather than a top-level sibling. Legacy `EnumWindows`-only code fails to locate `WorkerW`.
   * *The Fix:* Implement a **Dual-Pass `WorkerW` Resolver**:
     * **Pass 1:** Check `FindWindowExW(progman, None, w!("WorkerW"), None)` (Windows 11 24H2+ child hierarchy).
     * **Pass 2 (Fallback):** Enumerate top-level windows via `EnumWindows`, find the window containing `SHELLDLL_DefView`, and grab its sibling `WorkerW` via `FindWindowExW(None, hwnd_with_defview, w!("WorkerW"), None)` (Windows 10 / 11 23H2 hierarchy).

3. **Borderless-Windowed Game Detection Bug:**
   * *The Bug:* Modern DX12/Vulkan games default to **Borderless Fullscreen** (`WS_POPUP` covering `100%` of the monitor rect) rather than exclusive fullscreen.
   * *The Fix:* Combine `GetWindowRect` monitor coverage check ($\ge 98\%$ of monitor bounds, excluding `Progman`, `WorkerW`, `Shell_TrayWnd`, and `WS_EX_TOOLWINDOW`) **PLUS** `SHQueryUserNotificationState` (`QUNS_BUSY`, `QUNS_RUNNING_D3D_FULL_SCREEN`, `QUNS_PRESENTATION_MODE`) **PLUS** per-`.exe` process name matching (`QueryFullProcessImageNameW`).

4. **Hardware `NV12` Stride / Pitch Alignment Bug:**
   * *The Bug:* Windows Media Foundation (`IMFSourceReader`) outputs `NV12` buffers with hardware pitch/stride (`MF_MT_DEFAULT_STRIDE`) that can exceed video width (e.g., `1920` width with `2048` byte stride), causing diagonal green/purple tearing if copied naively.
   * *The Fix:* Query `MF_MT_DEFAULT_STRIDE` on the output media type and pass exact `bytes_per_row` into `wgpu::TexelCopyBufferLayout` when uploading `Y` (`R8Unorm`) and interleaved `UV` (`Rg8Unorm`, half width/height) planes.

5. **Multi-Monitor `PerMonitorV2` DPI Scaling Bug:**
   * *The Fix:* Call `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` as the very first instruction in `main()` for both `m7wall-daemon` and `m7wall-studio`, and enumerate physical pixel bounds via `EnumDisplayMonitors` + `GetMonitorInfoW`.

6. **Self-Healing Named Pipe IPC & Clean Tray Exit:**
   * *The Fix:* Recycle the Named Pipe server instance immediately on `ERROR_BROKEN_PIPE` so `m7wall-studio.exe` can be opened and closed endlessly without losing connection, and explicitly drop `TrayIcon` before `std::process::exit(0)`.

---

## 4. Repository & Cargo Workspace Structure

```
m7wall/
├── AGENTS.md                         # Authoritative architectural rules for GPT-6 Astra
├── Cargo.toml                        # Workspace root (Edition 2024, LTO fat release profile)
├── assets/
│   ├── brand/
│   │   ├── m7w_mark.svg              # Precision M7W geometric monogram vector
│   │   ├── m7wall_logo_512.png       # High-res Obsidian & Platinum brand mark
│   │   ├── m7wall_tray.png           # Crisp 32x32 taskbar tray icon
│   │   └── m7wall_app.ico            # Multi-size Windows executable icon
│   ├── icons/                        # Complete A-to-Z 24x24 uniform-stroke SVG icon set
│   └── shaders/
│       └── uniforms.wgsl             # Shared ABI for imported custom shaders
└── crates/
    ├── shared/                       # IPC protocol, config schema, telemetry structs, asset manifest
    ├── daemon/                       # Headless background wallpaper engine (`m7wall-daemon.exe`)
    └── studio/                       # Glassmorphic UI (`m7wall-studio.exe`)
```

---

## 5. UI/UX Specification (`m7wall-studio.exe` — Matching Attached Reference)

When implementing Milestone 3, inspect the attached UI reference image (`Premium Glass Live Wallpaper UI.png`) and enforce pixel-accurate layout parity while using the **M7Wall** brand identity and custom **M7W** vector icons:

### 5.1 Window Chrome, Vibrancy & Radius Discipline
* **Default Window Size:** `1120 × 680` logical pixels (resizable, minimum `960 × 580`), borderless custom chrome (`with_decorations(false)` + `with_transparent(true)`).
* **Windows 11 Native Glass:** Apply `DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND` and `window_vibrancy::apply_acrylic(&window, Some((18, 15, 28, 215)))`.
* **Color System (Deep Obsidian & Violet Glass):**
  * Window Tint: `rgba(19, 17, 28, 0.85)`
  * Elevated Cards & Sidebars: `#1B1826` with `1.0px` border `#2E2942`
  * Primary Accent & Active Pills: `#7C3AED` $\rightarrow$ `#8B5CF6` gradient
  * Active Status Badge: `#10B981` emerald dot inside `#064E3B` pill (`• Active`)
  * Typography: Crisp sans-serif (`Inter` / `Segoe UI Variable`), Primary `#F8FAFC`, Muted `#94A3B8`
  * Corner Radius: `6px` for buttons, filter pills, inputs, and metadata tags; `10px` for wallpaper cards and inspector containers.

### 5.2 Three-Zone Functional Layout
1. **Top Header Bar (`48px`):**
   * **Left:** Crisp **`M7W` monogram** vector icon (`24×24`) + **"M7Wall"** title.
   * **Center (Live Telemetry Pill):** Dark glass pill showing green live indicator + **`• CPU: 0.1%  |  GPU: 1.2%  |  VRAM: 18 MB  |  RAM: 14 MB`** streamed via IPC every `1000ms`.
   * **Right:** Custom interactive Minimize (`—`), Maximize/Restore (`□`), and Close (`✕` — exits `m7wall-studio.exe` immediately) buttons.
2. **Left Navigation Rail (`190px`):**
   * 6 interactive views using the custom `assets/icons/*.svg` vector set:
     1. **`Library`** (Active item styled with horizontal purple gradient pill `#5B21B6` $\rightarrow$ `#3B1D6E`)
     2. **`HLSL Shaders`** (Imported `.wgsl` / `.hlsl` shader gallery with live speed/color uniforms)
     3. **`Gaming Rules`** (`Zero-VRAM Gaming Mode` master switch, fullscreen detection sensitivity, `.exe` process blacklist manager)
     4. **`Audio Reactive`** (WASAPI loopback toggle, bass/mid/treble reactivity gain slider, real-time 3-bar level meter)
     5. **`Displays`** (Detected monitors list with physical resolution/DPI, per-monitor wallpaper assignment, `Span` mode)
     6. **`Settings`** (`Start M7Wall with Windows` registry toggle `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, Global Next-Wallpaper Hotkey `Ctrl+Alt+Right`, config folder shortcut)
3. **Center Content Area (`Library` View):**
   * Header: `"Library"` (`24px` SemiBold).
   * Filter Bar: Live search input (`"Search wallpapers..."`) + segmented filter pills: **`All`**, **`Videos`**, **`Shaders`**, **`Favorites`**.
   * Action Row: **`+ Add Wallpaper`** primary violet button (`rfd` native file dialog supporting `.mp4`, `.webm`, `.mkv`, `.wgsl`, `.hlsl` + OS drag-and-drop onto window + automatic first-frame thumbnail extraction) + helper text `"Supports MP4, WebM, and HLSL files"`.
   * **3-Column Wallpaper Grid:** `16:10` preview cards with `1.5px` `#8B5CF6` glowing border on the active item, top-left **`• Active`** green pill, top-right media type badge (`[▶]` or `[</>]`), bottom title, resolution pill (`3840 × 2160`), FPS pill (`Auto` / `60 FPS`), interactive Favorite star (`☆`/`★`), and `•••` popup menu (Rename, Open File Location, Delete).
4. **Right Inspector Sidebar (`310px`):**
   * **Selected Wallpaper Card:** Large `16:10` preview thumbnail, title, **`• Active`** badge, and format/resolution/FPS pills.
   * **Playback & Performance Card:**
     * Purple Play/Pause square button + Mute/Unmute speaker button + custom purple volume slider (`0%–100%`).
     * **FPS Limiter:** **`Auto`** (default), **`30 FPS`**, **`60 FPS`**.
     * **Scaling:** **`Fill`** (default), **`Fit`**, **`Stretch`**, **`Span`**.
     * **Displays:** Dropdown (`All Monitors (N)`, `Monitor 1`, etc.).
   * **Automation Card:**
     * **`Zero-VRAM Gaming Mode`** row with gamepad icon + smooth animated toggle switch.
     * **`Battery Guard`** row with battery icon + smooth animated toggle switch.

---

## 6. Master Prompt for OpenAI Codex (`gpt-6-astra`)

Copy and paste the entire prompt below into Codex (`codex -m gpt-6-astra --reasoning medium`) with your UI reference image attached:

```
You are building **M7Wall**, an open-source, next-generation ultra-lightweight native Windows live wallpaper engine written in 100% Rust (`x86_64-pc-windows-msvc`, Edition 2024) by **Minato Dev7**.

Inspect the attached UI reference image (`Premium Glass Live Wallpaper UI.png`). Build both the ultra-low-resource background engine and the exact glassmorphic desktop studio UI shown in the image, branded as **M7Wall** with a custom **M7W** geometric monogram and crisp Swiss-minimalist vector icons (strictly zero neon glow slop).

### Strict Architecture & Performance Rules
1. **Cargo Workspace (3 Crates):**
   - `crates/shared`: `serde` JSON IPC protocol over Windows Named Pipes (`\\.\pipe\m7wall_ipc`), atomic config persistence (`%APPDATA%\M7Wall\config.json`), wallpaper metadata/thumbnail registry, and live telemetry payloads.
   - `crates/daemon` (`m7wall-daemon.exe`): Headless background engine. Target footprint: **~0.1% CPU, < 26 MB VRAM, < 18 MB RAM** when active on desktop; **0.0% CPU, 0 MB VRAM, < 5 MB RAM** during fullscreen games.
   - `crates/studio` (`m7wall-studio.exe`): On-demand glassmorphic UI built with `eframe` (`egui = "0.38"`) + `window-vibrancy`. Closing the UI window (`X`) must exit `m7wall-studio.exe` (`std::process::exit(0)`) while keeping `m7wall-daemon.exe` running in the system tray.
2. **Programmatic Brand & A-to-Z Vector Icon Generation:**
   - Generate clean, Swiss-minimalist SVG assets in `assets/brand/` and `assets/icons/` (uniform `1.6px` stroke on a `24x24` grid—zero neon effects):
     - `assets/brand/m7w_mark.svg`: Precision-angled interlocking **M + 7 + W** geometric monogram.
     - Complete A-to-Z UI icon set in `assets/icons/`: `library.svg`, `shaders.svg`, `gaming.svg`, `audio.svg`, `displays.svg`, `settings.svg`, `play.svg`, `pause.svg`, `volume_high.svg`, `volume_mute.svg`, `plus.svg`, `search.svg`, `star_outline.svg`, `star_filled.svg`, `more_dots.svg`, `folder_open.svg`, `trash.svg`, `win_minimize.svg`, `win_maximize.svg`, `win_restore.svg`, `win_close.svg`.
   - Use a build script (`resvg` + `tiny-skia` + `ico` + `winres`) to rasterize `m7w_mark.svg` onto a matte obsidian (`#0E0D14`) rounded badge with brushed platinum silver (`#F1F5F9`) & subtle royal indigo (`#6366F1`) accents into `assets/brand/m7wall_logo_512.png`, `assets/brand/m7wall_tray.png` (`32x32`), and multi-resolution `assets/brand/m7wall_app.ico` (`16..256px`), embedding the `.ico` into both Windows executables.
3. **Modern Dec 2026 Crate Versions & Release Profile:** Use `wgpu = "31"`, `egui = "0.38"`, `eframe = "0.38"`, `egui_extras` (with SVG support), `windows = "0.61"`, `tray-icon`, `muda`, `global-hotkey`, `cpal`, `sysinfo`, `rfd`, `spin_sleep`, and `window-vibrancy`. Configure `[profile.release]` with `lto = "fat"`, `codegen-units = 1`, `opt-level = "z"`, and `strip = true`.
4. **Zero Stubs / Zero `todo!()`:** Every button, toggle, slider, search box, filter tab, drag-and-drop handler, tray menu action, hotkey, and IPC message must be 100% implemented and wired.

### Critical Windows Engineering Requirements (Must Implement Correctly)
- **DPI Awareness:** Call `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` at startup in both binaries.
- **Windows 10 & Windows 11 24H2/25H2 `WorkerW` Injection:** Send `0x052C` (`WPARAM(0xD), LPARAM(0x1)`) to `Progman`. Resolve `WorkerW` using a dual-pass lookup: first check `FindWindowExW(progman, None, w!("WorkerW"), None)` (Win11 24H2+ child layout), and fallback to `EnumWindows` finding the sibling `WorkerW` behind `SHELLDLL_DefView` (Win10/23H2 layout). Parent a borderless `WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW` child window to `WorkerW`.
- **Zero-Copy Hardware `NV12` Video Pipeline:** Use Windows Media Foundation (`IMFSourceReader`) with DXGI hardware acceleration outputting `MFVideoFormat_NV12`. Respect `MF_MT_DEFAULT_STRIDE` (`bytes_per_row`) when uploading `Y` (`R8Unorm`) and `UV` (`Rg8Unorm`) textures to `wgpu`, converting BT.709 YUV->RGB in WGSL. Support `.mp4`, `.webm`, and `.mkv` with seamless looping and volume/mute control.
- **Smart Auto FPS Pacing:** Default `Auto` mode paces `spin_sleep` to the video's native frame timestamps (`llTimestamp`) without rendering duplicate frames, and caps procedural shaders at `30 FPS`. Also support `30 FPS` and `60 FPS` overrides.
- **Zero-VRAM Gaming Mode (`0 MB VRAM`):** Hook `SetWinEventHook(EVENT_SYSTEM_FOREGROUND, ...)` + `SHQueryUserNotificationState` + monitor rect coverage ($\ge 98\%$) + user `.exe` blacklist. When triggered, `.take()` `Option<RenderEngineState>` so Rust `Drop` destroys all `wgpu` surfaces, buffers, textures, and Media Foundation readers (**0 MB VRAM**). Restore automatically within `< 50ms` when focus returns.
- **Battery Guard & Audio Reactive:** Hook `WM_POWERBROADCAST` to freeze rendering on DC battery power (`0% GPU`), and implement optional `cpal` WASAPI loopback audio reactivity feeding `(bass, mid, treble, energy)` uniforms to WGSL shaders.
- **Live Telemetry & Resilient IPC:** Stream `CPU %`, `GPU %`, `VRAM MB` (via `IDXGIAdapter3::QueryVideoMemoryInfo`), and `RAM MB` (`sysinfo`) every `1000ms` over a self-healing Named Pipe server that cleanly recycles broken pipe connections when `studio` closes and reopens.

### Step-by-Step Execution Order (Verify Each Phase with `cargo check`)
1. **Phase 1:** Create `AGENTS.md`, root `Cargo.toml`, `assets/brand/` (`m7w_mark.svg` + reproducible generator for `.png` and `.ico`), `assets/icons/` (A-to-Z vector SVGs), `crates/shared`, and `crates/daemon` with PerMonitorV2 DPI, Dual-Pass `WorkerW` injection, `wgpu 31` renderer, an empty initial library, scaling modes (`Fill`, `Fit`, `Stretch`, `Span`), `spin_sleep` FPS pacing, and `tray-icon` + `muda` menu (*Open M7Wall*, *Pause / Resume*, *Next Wallpaper*, *Exit*). Built-in wallpapers are deferred until their design is discussed. Run `cargo check`.
2. **Phase 2:** Add `IMFSourceReader` hardware `NV12` video decoding, thumbnail generator, Zero-VRAM Gaming Mode (`Option<RenderEngineState>` drop), Battery Guard, `cpal` WASAPI audio-reactive uniforms, global hotkeys, and the resilient Named Pipe IPC + live telemetry server. Run `cargo check`.
3. **Phase 3:** Build `crates/studio` with `eframe` (`egui 0.38`) + `window-vibrancy` Acrylic dark violet-obsidian glass matching the attached reference image pixel-for-pixel using the custom **M7W** monogram and `assets/icons/*.svg` icons (Top header with `M7W` mark + `"M7Wall"`, live `CPU | GPU | VRAM | RAM` pill & custom window controls; Left 6-item sidebar with purple gradient active pill; Center `Library` grid with search, filters, `+ Add Wallpaper`, drag-and-drop, and full views for `HLSL Shaders`, `Gaming Rules`, `Audio Reactive`, `Displays`, and `Settings`; Right Inspector with live preview, Play/Pause, Volume slider, `Auto | 30 FPS | 60 FPS`, `Fill | Fit | Stretch | Span`, `Displays` selector, and animated `Zero-VRAM Gaming Mode` + `Battery Guard` toggles). Run `cargo check`.
4. **Phase 4:** Run `cargo build --release`, fix all compiler warnings, and generate a clean `README.md` for the **Minato Dev7 / M7Wall** open-source release.

Start immediately by creating the workspace structure, generating the M7W brand & A-to-Z SVG assets, and implementing Phase 1.
```
