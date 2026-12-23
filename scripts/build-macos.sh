#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

cargo build --release

VERSION="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)"
ARCH="$(uname -m)"
OUT_DIR="$ROOT/dist"
APP_DIR="$OUT_DIR/CosmicLauncher.app"

rm -rf "$APP_DIR"
mkdir -p "$APP_DIR/Contents/MacOS" "$APP_DIR/Contents/Resources"

cp "target/release/cosmiclauncher" "$APP_DIR/Contents/MacOS/cosmiclauncher"
chmod 755 "$APP_DIR/Contents/MacOS/cosmiclauncher"
if [ -f "assets/cosmiclauncher.png" ]; then
  cp "assets/cosmiclauncher.png" "$APP_DIR/Contents/Resources/cosmiclauncher.png"
fi

cat > "$APP_DIR/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key>
  <string>cosmiclauncher</string>
  <key>CFBundleIdentifier</key>
  <string>dev.febrix.cosmiclauncher</string>
  <key>CFBundleName</key>
  <string>CosmicLauncher</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF

ARCHIVE="$OUT_DIR/CosmicLauncher-v${VERSION}-macos-${ARCH}.tar.gz"
tar -czf "$ARCHIVE" -C "$OUT_DIR" "CosmicLauncher.app"
HASH="$(shasum -a 256 "$ARCHIVE" | awk '{print $1}')"
echo "$HASH  $(basename "$ARCHIVE")" > "${ARCHIVE}.sha256"
echo "Built $ARCHIVE"
echo "SHA-256: $HASH"
