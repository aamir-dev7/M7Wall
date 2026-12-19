#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-0.1.0}"
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
BIN_DIR="$ROOT/target/release"
OUT_DIR="$ROOT/dist"
APPDIR="$OUT_DIR/M7Wallpaper.AppDir"

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" \
  "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps" \
  "$APPDIR/usr/share/m7wall/shaders"

install -m 0755 "$BIN_DIR/m7wall-linux-daemon" "$APPDIR/usr/bin/m7wall-linux-daemon"
install -m 0755 "$BIN_DIR/m7wall-linux-studio" "$APPDIR/usr/bin/m7wall-linux-studio"
install -m 0644 "$SCRIPT_DIR/m7wall.desktop" "$APPDIR/m7wall.desktop"
install -m 0644 "$SCRIPT_DIR/m7wall.desktop" "$APPDIR/usr/share/applications/m7wall.desktop"
install -m 0644 "$ROOT"/shaders/*.wgsl "$APPDIR/usr/share/m7wall/shaders/"

# Use a minimal generated SVG icon if no PNG icon exists in the standalone package.
cat > "$APPDIR/m7wall.svg" <<'EOF'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">
  <rect width="128" height="128" rx="28" fill="#10111c"/>
  <path d="M26 92V36h18l20 34 20-34h18v56H84V62L64 94 44 62v30H26z" fill="#7c3aed"/>
</svg>
EOF
sed -i 's/^Categories=.*/Categories=Utility;Graphics;\nIcon=m7wall/' "$APPDIR/m7wall.desktop"

cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env sh
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="$HERE/usr/bin:$PATH"
exec "$HERE/usr/bin/m7wall-linux-studio" "$@"
EOF
chmod +x "$APPDIR/AppRun"

if command -v appimagetool >/dev/null 2>&1; then
  APP_ARCH="$(uname -m)"
  ARCH="$APP_ARCH" appimagetool "$APPDIR" "$OUT_DIR/M7Wallpaper-${VERSION}-${APP_ARCH}.AppImage"
  echo "Built $OUT_DIR/M7Wallpaper-${VERSION}-${APP_ARCH}.AppImage"
else
  tar -czf "$OUT_DIR/M7Wallpaper-${VERSION}-AppDir.tar.gz" -C "$OUT_DIR" M7Wallpaper.AppDir
  echo "appimagetool not found; packaged portable archive at $OUT_DIR/M7Wallpaper-${VERSION}-AppDir.tar.gz"
fi
rm -rf "$APPDIR"
