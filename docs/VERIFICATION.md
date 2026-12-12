# Verification status

M7Wallpaper targets Windows x64 with Direct3D 12. Current coverage is one Windows PC; this is not a universal hardware certification.

## Final build and hover preview, December 12, 2026

- Release build, strict Clippy, formatting, and the monitor selection regression test passed.
- The selected 4K, 30 FPS wallpaper ran through its cached 1080p proxy for 32 seconds. PresentMon measured 29.9 FPS, 0.52% average CPU, 114.26 MiB daemon working set, and 91.43 MiB dedicated VRAM. Three of 952 frame intervals exceeded 50 ms, with an 83.59 ms maximum.
- The live video and shader previews played inside their hovered cards, stopped when the pointer left, and did not apply a desktop wallpaper. Preview idle CPU was below 0.2% in the short check.
- ClamAV 1.5.5 with signature database 28209 scanned the release folder and found zero infected files. Microsoft Defender was disabled on this PC, so its scan could not run. The installer remains unsigned.
- The installer updated the existing installation. Every installed release file matched the packaged SHA-256, user settings were preserved, and the startup task was enabled.

## Checks on December 11, 2026

- `cargo fmt --all -- --check` passed.
- `cargo check --workspace --locked --target x86_64-pc-windows-msvc` passed.
- `cargo build --workspace --release --locked --target x86_64-pc-windows-msvc` passed.
- Strict workspace Clippy and the monitor selection regression test passed.
- The release daemon restored a monitor-only wallpaper after restart. Pause, resume, clearing the assignment, and switching to Span worked on one physical display.
- Corrupting an imported MP4, WGSL, or HLSL file before applying it left the previous wallpaper selected. A corrupt 1080p playback cache fell back to the original video. Restoring a missing source file allowed playback to resume on retry.
- A build with the Studio executable locked stopped before overwriting the previous release. All staged file hashes were unchanged.
- Task Scheduler accepted an `ONLOGON`, interactive-only task using an executable path with spaces. The temporary verification task was removed afterward.
- The release daemon imported a 320 × 180, 24 FPS MP4 through the named pipe and applied it. It reported `Wallpaper playing`.
- Five one-second samples on a 1920 × 1080 display reported 0.39–1.05% CPU, 28.51 MiB dedicated VRAM, and 93.88–98.88 MiB daemon working set. Studio was closed. This short run measures one small fixture on one PC.
- A second Studio launch reused the existing window. Closing Studio left the daemon playing. Removing a library entry deleted its thumbnail and kept the original video.
- The new installer compiled successfully. It is about 12.7 MiB and unsigned. The compiler reported Inno Setup 7.1.1 non-commercial use. A clean install/uninstall was not run because the existing user installation is active.

The default startup task has no configured delay and runs in the current user's interactive session at logon. Windows does not let a normal wallpaper app draw on the protected lock screen or start before the user session exists. The daemon retries Explorer's wallpaper layer every 250 ms while that layer is unavailable.

## Older video snapshots

These earlier measurements came from a GeForce GTX 1660 SUPER and a 1920 × 1080 display. They are historical comparisons, not limits for the current release or other PCs.

| Source | CPU | Peak GPU engine | Dedicated VRAM | RAM working set |
| --- | ---: | ---: | ---: | ---: |
| 4K 30 FPS, direct | 0.76% | 16.78% | 312 MiB | 100.7 MiB |
| 1080p 30 FPS, direct | 0.40% | 5.36% | 111.5 MiB | 101.5 MiB |
| 4K source through cached 1080p proxy | 0.62–1.51% | 4.56–5.99% | 91.4 MiB | 97.7–102.8 MiB |

The first proxy conversion previously reached about 909 MiB working set. A later cache-hit run used about 91 MiB dedicated VRAM. These results exceed the original 26 MiB VRAM and 18 MiB RAM goals.

## Still to verify

- Windows 10 22H2 and other Windows builds
- Different GPUs, Media Foundation codecs, and physical multi-monitor setups
- Long playback, sleep/resume, battery transitions, and current performance across more hardware
- Clean installer install/uninstall and signed distribution
- Windows ARM64, macOS, and Linux; these are outside the current x64 Windows build
