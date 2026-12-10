# Verification status

This repository targets Windows x64. The GitHub workflow checks formatting and compiles the workspace; it does not launch the app or exercise a live desktop.

## Current checks

On December 10, 2026, these source checks passed on Windows x64:

- `cargo fmt --all -- --check`
- `cargo check --workspace --locked --target x86_64-pc-windows-msvc`
- `cargo build --workspace --release --locked --target x86_64-pc-windows-msvc`
- PowerShell syntax parsing for `installer/build.ps1`

Playback through the latest executables, named-pipe apply/restore, and current resource use have not been re-measured in this pass. No universal hardware or low-resource claim should be inferred from the older measurements below.

The existing `dist/M7Wallpaper-Setup.exe` is ignored by Git, unsigned, and was not rebuilt for this MIT-only source preparation. Rebuild it with `installer/build.ps1` after providing the pinned DXC files and Inno Setup compiler.

The previous runtime coverage used Windows 11 Pro build 28000, one 1920 × 1080 display, and a GeForce GTX 1660 SUPER. It covered local MP4, WebM, and MKV imports, WGSL/HLSL imports, Studio-to-daemon launch, tray controls, and Gaming Mode. Those checks predate the current empty-library cleanup and do not replace a check of this exact source revision.

## Historical video snapshots

These readings came from earlier local playback runs at 1920 × 1080 with Studio closed. The cached-proxy figures were sampled after the cache was ready. They are observations from one PC, not promised limits.

| Source | CPU | Peak GPU engine | Dedicated VRAM | RAM working set |
| --- | ---: | ---: | ---: | ---: |
| 4K 30 FPS, direct | 0.76% | 16.78% | 312 MiB | 100.7 MiB |
| 1080p 30 FPS, direct | 0.40% | 5.36% | 111.5 MiB | 101.5 MiB |
| 4K source through cached 1080p proxy | 0.62–1.51% | 4.56–5.99% | 91.4 MiB | 97.7–102.8 MiB |

The first proxy conversion previously reached about 909 MiB working set. A later cache-hit run used about 91 MiB dedicated VRAM. The old RAM readings varied from roughly 101 MiB after warm-up to about 292 MiB shortly after startup. These figures do not meet the original 26 MiB VRAM and 18 MiB RAM goals, and they do not show how the current build behaves on other hardware.

## Still to verify

- Windows 10 22H2, Windows ARM64, and non-Windows platforms
- Different Direct3D 12 GPUs and Media Foundation codec combinations
- Physical multi-monitor setups, display changes, and long playback sessions
- Playback and IPC through the latest shipped executables
- Current CPU, RAM, and VRAM with a documented sampling method
- Installer signing and a clean-machine install/uninstall
