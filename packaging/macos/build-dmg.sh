#!/bin/bash
# Baut Blitzbild.app (Apple Silicon) und ein DMG. Läuft auf macOS mit Xcode-Kommandozeilenwerkzeugen.
#   packaging/macos/build-dmg.sh            → dist/Blitzbild-<version>-arm64.dmg
set -euo pipefail
cd "$(dirname "$0")/../.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
TARGET=aarch64-apple-darwin
export MACOSX_DEPLOYMENT_TARGET=12.0

cargo build --release -p blitzbild --target "$TARGET"

APP=dist/Blitzbild.app
rm -rf "$APP" dist/dmg
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "target/$TARGET/release/blitzbild" "$APP/Contents/MacOS/blitzbild"
sed "s/__VERSION__/$VERSION/g" packaging/macos/Info.plist > "$APP/Contents/Info.plist"
cp LICENSE "$APP/Contents/Resources/LICENSE.txt"
cp THIRD_PARTY_NOTICES.md "$APP/Contents/Resources/"

# Icon aus assets/icon-1024.png
ICONSET=$(mktemp -d)/Blitzbild.iconset
mkdir -p "$ICONSET"
for s in 16 32 128 256 512; do
  sips -z $s $s assets/icon-1024.png --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2))
  sips -z $d $d assets/icon-1024.png --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/Blitzbild.icns"

# Ad-hoc-Signatur (ohne Apple-Entwicklerkonto; Apple Silicon verlangt mindestens diese)
codesign --force --deep --sign - "$APP"

mkdir -p dist/dmg
cp -R "$APP" dist/dmg/
ln -s /Applications dist/dmg/Programme
DMG="dist/Blitzbild-$VERSION-arm64.dmg"
rm -f "$DMG"
hdiutil create -volname "Blitzbild $VERSION" -srcfolder dist/dmg -ov -format UDZO "$DMG"
rm -rf dist/dmg
(cd dist && shasum -a 256 "$(basename "$DMG")" > "$(basename "$DMG").sha256")
echo "$DMG"
