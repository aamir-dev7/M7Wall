# M7Wallpaper AUR Package (`m7wall-bin`)

This directory contains the Arch Linux AUR `PKGBUILD` wrapping the official `m7wall_${pkgver}_amd64.deb` release (no FUSE required).

## One-time AUR Setup
1. Create an account at <https://aur.archlinux.org> and upload your SSH public key.
2. Clone the empty AUR package repo:
   ```bash
   git clone ssh://aur@aur.archlinux.org/m7wall-bin.git
   ```

## Updating for a New Release
Every `linux-v*` GitHub Release attaches a rendered `PKGBUILD` with the exact `pkgver` and `sha256sums`.

```bash
cp PKGBUILD m7wall-bin/PKGBUILD
cd m7wall-bin
makepkg --printsrcinfo > .SRCINFO
git add PKGBUILD .SRCINFO
git commit -m "Update m7wall-bin to v0.1.8"
git push
```

## Local Install Test (Arch / EndeavourOS / CachyOS / Manjaro)
```bash
makepkg -si
```
