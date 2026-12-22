#!/bin/sh
# Usage: macos/rubioh.sh target/release/ytm-rs /path/to/new/output
# Keep the upstream packaging path intact. The fork gets its own name, ID and icon.
set -eu
binary=$1
out=$2
root=$(cd "$(dirname "$0")/.." && pwd)
name="YT Music by Rubioh"
app="$out/$name.app"
test -x "$binary"
mkdir -p "$out"
if [ -e "$app" ]; then
    echo "Choose a new directory. $app already exists." >&2
    exit 1
fi
stage=$(mktemp -d "$out/.rubioh.XXXXXX")
trap 'rm -rf "$stage"' EXIT
version=$(awk -F '"' '/^version = /{print $2; exit}' "$root/Cargo.toml")
mkdir -p "$stage/ytm-rs.iconset"
swift "$root/macos/rubioh-icon.swift" "$stage/ytm-rs.iconset"
bundle="$stage/$name.app"
resources="$bundle/Contents/Resources"
mkdir -p "$resources/en.lproj" "$bundle/Contents/MacOS"
cp "$binary" "$bundle/Contents/MacOS/ytm-rs"
iconutil -c icns "$stage/ytm-rs.iconset" -o "$resources/ytm-rs.icns"
sed "s/@VERSION@/$version/g" "$root/macos/Info.plist" > "$bundle/Contents/Info.plist"
plutil -replace CFBundleIdentifier -string com.rubioh.ytmusic "$bundle/Contents/Info.plist"
for key in CFBundleDisplayName CFBundleName; do
    plutil -replace "$key" -string "$name" "$bundle/Contents/Info.plist"
    printf '"%s" = "%s";\n' "$key" "$name" >> "$resources/en.lproj/InfoPlist.strings"
done
cp "$root/LICENSE" "$resources/LICENSE"
plutil -lint "$bundle/Contents/Info.plist" "$resources/en.lproj/InfoPlist.strings"
codesign --force --sign - "$bundle"
codesign --verify --deep --strict "$bundle"
mv "$bundle" "$app"
printf 'Created %s\n' "$app"
