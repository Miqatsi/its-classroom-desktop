#!/usr/bin/env bash
# Bungkus binary yang sudah di-build menjadi arsip rilis di dist/.
#   packaging/package.sh linux   <path-binary>
#   packaging/package.sh windows <path-exe>
#   packaging/package.sh macos   <path-binary-universal>   (harus di macOS)
set -euo pipefail
os=$1; bin=$2
root=$(cd "$(dirname "$0")/.." && pwd)
ver=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
name="its-classroom-$ver"
dist="$root/dist"; mkdir -p "$dist"
tmp=$(mktemp -d)

docs() {
    cp "$root/README.md" "$root/CHANGELOG.md" "$1/"
    mkdir -p "$1/licenses"
    cp "$root"/assets/fonts/*LICENSE*.txt "$root"/assets/fonts/*OFL*.txt "$1/licenses/"
}

case "$os" in
linux)
    d="$tmp/$name-linux-x86_64"; mkdir -p "$d"
    install -m 755 "$bin" "$d/its-classroom"
    cp "$root/assets/icon.png" "$d/its-classroom.png"
    cp "$root/packaging/linux/its-classroom.desktop" "$root/packaging/linux/install.sh" "$d/"
    docs "$d"
    tar -C "$tmp" -czf "$dist/$name-linux-x86_64.tar.gz" "$(basename "$d")"
    ;;
windows)
    d="$tmp/$name-windows-x86_64"; mkdir -p "$d"
    cp "$bin" "$d/ITS Classroom.exe"
    docs "$d"
    (cd "$tmp" && zip -qr "$dist/$name-windows-x86_64.zip" "$(basename "$d")")
    ;;
macos)
    app="$tmp/ITS Classroom.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    install -m 755 "$bin" "$app/Contents/MacOS/its-classroom"
    sed "s/VERSION/$ver/g" "$root/packaging/macos/Info.plist" > "$app/Contents/Info.plist"
    iconset="$tmp/its-classroom.iconset"; mkdir -p "$iconset"
    for s in 16 32 128 256; do
        sips -z $s $s "$root/assets/icon.png" --out "$iconset/icon_${s}x${s}.png" >/dev/null
        sips -z $((s*2)) $((s*2)) "$root/assets/icon.png" --out "$iconset/icon_${s}x${s}@2x.png" >/dev/null
    done
    cp "$root/assets/icon.png" "$iconset/icon_512x512.png"
    iconutil -c icns "$iconset" -o "$app/Contents/Resources/its-classroom.icns"
    codesign --force --deep --sign - "$app"   # ad-hoc, tanpa Apple Developer ID
    mkdir -p "$tmp/dmg"; cp -R "$app" "$tmp/dmg/"; ln -s /Applications "$tmp/dmg/Applications"
    hdiutil create -volname "ITS Classroom" -srcfolder "$tmp/dmg" -ov -format UDZO "$dist/$name-macos-universal.dmg" >/dev/null
    ;;
*) echo "os tidak dikenal: $os" >&2; exit 1 ;;
esac
rm -rf "$tmp"
ls -la "$dist"
