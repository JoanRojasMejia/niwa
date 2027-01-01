#!/bin/zsh
# Builds the final version and bundles the app. It goes to target/ by default; with --install, to ~/Applications.
set -e
HERE="$(cd "$(dirname "$0")" && pwd)"; cd "$HERE"; export PATH="$HOME/.cargo/bin:$PATH"
N="Niwa"; T="$(mktemp -d)"; A="$T/$N.app"; DEST="$HERE/target/$N.app"; [ "$1" = --install ] && DEST="$HOME/Applications/$N.app"
cargo build --profile final
mkdir -p "$A/Contents/MacOS" "$A/Contents/Resources" "$T/i.iconset" "$(dirname "$DEST")"
for s in 16 32 128 256 512; do sips -z $s $s assets/icon.png --out "$T/i.iconset/icon_${s}x${s}.png" >/dev/null; sips -z $((s*2)) $((s*2)) assets/icon.png --out "$T/i.iconset/icon_${s}x${s}@2x.png" >/dev/null; done
iconutil -c icns "$T/i.iconset" -o "$A/Contents/Resources/icon.icns"
cp target/final/niwa "$A/Contents/MacOS/niwa"
cat > "$A/Contents/Info.plist" <<X
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>$N</string><key>CFBundleDisplayName</key><string>$N</string>
<key>CFBundleIdentifier</key><string>local.niwa</string><key>CFBundleExecutable</key><string>niwa</string>
<key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>0.1.0</string><key>CFBundleVersion</key><string>1</string>
<key>CFBundleIconFile</key><string>icon</string><key>CFBundleDevelopmentRegion</key><string>es</string>
<key>LSMinimumSystemVersion</key><string>13.0</string><key>NSHighResolutionCapable</key><true/>
<key>NSDocumentsFolderUsageDescription</key><string>Niwa lee ahí los archivos de finanzas que elegiste en su configuración.</string>
<key>NSAppDataUsageDescription</key><string>Niwa lee las notas y los datos de salud que elegiste en su configuración, y guarda los tuyos en iCloud.</string>
</dict></plist>
X
plutil -lint -s "$A/Contents/Info.plist"
# with a development certificate macOS remembers permissions between versions; without one, the signature is local
F="$(security find-identity -v -p codesigning | awk '/Apple Development/ {print $2; exit}')"; codesign --force -s "${F:--}" "$A"
[ -e "$DEST" ] && mv "$DEST" "$HOME/.Trash/$N $(date +%H%M%S).app"
mv "$A" "$DEST"; echo "Ready: $DEST"
