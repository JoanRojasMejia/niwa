#!/bin/zsh
# Compila la versión final y arma la app. Por defecto queda en target/; con --instalar va a ~/Applications.
set -e
AQUI="$(cd "$(dirname "$0")" && pwd)"; cd "$AQUI"; export PATH="$HOME/.cargo/bin:$PATH"
N="Niwa"; T="$(mktemp -d)"; A="$T/$N.app"; FIN="$AQUI/target/$N.app"; [ "$1" = --instalar ] && FIN="$HOME/Applications/$N.app"
cargo build --profile final
mkdir -p "$A/Contents/MacOS" "$A/Contents/Resources" "$T/i.iconset" "$(dirname "$FIN")"
for s in 16 32 128 256 512; do sips -z $s $s recursos/icono.png --out "$T/i.iconset/icon_${s}x${s}.png" >/dev/null; sips -z $((s*2)) $((s*2)) recursos/icono.png --out "$T/i.iconset/icon_${s}x${s}@2x.png" >/dev/null; done
iconutil -c icns "$T/i.iconset" -o "$A/Contents/Resources/icono.icns"
cp target/final/niwa "$A/Contents/MacOS/niwa"
cat > "$A/Contents/Info.plist" <<X
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>$N</string><key>CFBundleDisplayName</key><string>$N</string>
<key>CFBundleIdentifier</key><string>local.niwa</string><key>CFBundleExecutable</key><string>niwa</string>
<key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>0.1.0</string><key>CFBundleVersion</key><string>1</string>
<key>CFBundleIconFile</key><string>icono</string><key>CFBundleDevelopmentRegion</key><string>es</string>
<key>LSMinimumSystemVersion</key><string>13.0</string><key>NSHighResolutionCapable</key><true/>
<key>NSDocumentsFolderUsageDescription</key><string>Niwa lee ahí los archivos de finanzas que elegiste en su configuración.</string>
<key>NSAppDataUsageDescription</key><string>Niwa lee las notas y los datos de salud que elegiste en su configuración, y guarda los tuyos en iCloud.</string>
</dict></plist>
X
plutil -lint -s "$A/Contents/Info.plist"; 
# con un certificado de desarrollo, macOS recuerda los permisos de una versión a otra; sin él, la firma es local
F="$(security find-identity -v -p codesigning | awk '/Apple Development/ {print $2; exit}')"; codesign --force -s "${F:--}" "$A"
[ -e "$FIN" ] && mv "$FIN" "$HOME/.Trash/$N $(date +%H%M%S).app"
mv "$A" "$FIN"; echo "Lista: $FIN"
