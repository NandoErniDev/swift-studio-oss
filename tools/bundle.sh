#!/bin/bash
# Builds `dist/Swift Studio.app`: a double-clickable bundle with the icon, the
# preview library next to the executable and the sample project inside.
#
#   tools/bundle.sh            # release build, then the bundle
#   tools/bundle.sh --fast     # skip the builds, only repack
set -euo pipefail

cd "$(dirname "$0")/.."
root="$PWD"
app="$root/dist/Swift Studio.app"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"

if [ "${1:-}" != "--fast" ]; then
    echo "==> Swift preview library"
    (cd swift/PreviewHost && swift build -c release)
    echo "==> Rust app"
    cargo build --locked --release
fi

kit="$root/swift/PreviewHost/.build/release/libPreviewKit.dylib"
binary="$root/target/release/swiftstudio"
for file in "$kit" "$binary"; do
    if [ ! -f "$file" ]; then
        echo "missing $file — run without --fast" >&2
        exit 1
    fi
done

echo "==> Icon"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
png="$work/AppIcon.png"
swift tools/make_icon.swift "$png" >/dev/null
iconset="$work/AppIcon.iconset"
mkdir -p "$iconset"
for size in 16 32 64 128 256 512; do
    sips -z "$size" "$size" "$png" --out "$iconset/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" "$png" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$work/AppIcon.icns"

echo "==> Bundle"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$binary" "$app/Contents/MacOS/swiftstudio"
cp "$kit" "$app/Contents/MacOS/libPreviewKit.dylib"
cp "$work/AppIcon.icns" "$app/Contents/Resources/AppIcon.icns"
# The first start opens this folder when nothing else is remembered. It is the
# small iOS app with two tabs, so the first preview already looks like a phone.
rm -rf "$app/Contents/Resources/Sample"
mkdir -p "$app/Contents/Resources/Sample"
rsync -a --exclude '.build' --exclude '.swiftstudio' \
    "$root/samples/Bibliothek/" "$app/Contents/Resources/Sample/"

cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>Swift Studio</string>
    <key>CFBundleDisplayName</key>
    <string>Swift Studio</string>
    <key>CFBundleIdentifier</key>
    <string>ch.naerdev.swiftstudio</string>
    <key>CFBundleExecutable</key>
    <string>swiftstudio</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>1.2.0</string>
    <key>CFBundleVersion</key>
    <string>1.2.0</string>
    <key>LSMinimumSystemVersion</key>
    <string>14.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
</dict>
</plist>
PLIST

plutil -lint "$app/Contents/Info.plist" >/dev/null
codesign --force --deep -s - "$app" 2>/dev/null

size="$(du -sh "$app" | cut -f1)"
echo "$app ($size)"
