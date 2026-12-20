#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-0.1.0}"
ARCH="${2:-amd64}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BIN_DIR="$ROOT/target/release"
OUT_DIR="$ROOT/dist"
PKG_ROOT="$OUT_DIR/m7wall_${VERSION}_${ARCH}"

rm -rf "$PKG_ROOT"
mkdir -p "$PKG_ROOT/DEBIAN" \
  "$PKG_ROOT/usr/bin" \
  "$PKG_ROOT/usr/share/applications" \
  "$PKG_ROOT/usr/share/doc/m7wall" \
  "$PKG_ROOT/usr/share/m7wall/shaders"

install -m 0755 "$BIN_DIR/m7wall-linux-daemon" "$PKG_ROOT/usr/bin/m7wall-linux-daemon"
install -m 0755 "$BIN_DIR/m7wall-linux-studio" "$PKG_ROOT/usr/bin/m7wall-linux-studio"
install -m 0644 "$SCRIPT_DIR/m7wall.desktop" "$PKG_ROOT/usr/share/applications/m7wall.desktop"
install -m 0644 "$SCRIPT_DIR/gnome-wayland-note.md" "$PKG_ROOT/usr/share/doc/m7wall/gnome-wayland-note.md"
install -m 0644 "$ROOT"/shaders/*.wgsl "$PKG_ROOT/usr/share/m7wall/shaders/"
REPO_ICON="$ROOT/../../assets/brand/m7wall_logo_512.png"
if [ -f "$REPO_ICON" ]; then
  mkdir -p "$PKG_ROOT/usr/share/icons/hicolor/512x512/apps"
  install -m 0644 "$REPO_ICON" "$PKG_ROOT/usr/share/icons/hicolor/512x512/apps/m7wall.png"
fi

cat > "$PKG_ROOT/DEBIAN/control" <<EOF
Package: m7wall
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Depends: libc6, libwayland-client0, libxcb1, libxcb-randr0, libxkbcommon0
Recommends: ffmpeg, pulseaudio-utils | pipewire-bin, libvulkan1
Maintainer: Minato Dev7
Description: Lightweight live wallpaper studio and daemon for Linux (Wayland & X11)
 Runs animated WGSL/GLSL shaders and hardware-decoded videos behind your desktop
 with audio reactivity and automatic battery/fullscreen pause.
EOF

dpkg-deb --build --root-owner-group "$PKG_ROOT" "$OUT_DIR/m7wall_${VERSION}_${ARCH}.deb"
rm -rf "$PKG_ROOT"
echo "Built $OUT_DIR/m7wall_${VERSION}_${ARCH}.deb"
