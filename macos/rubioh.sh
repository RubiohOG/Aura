#!/bin/sh
# Usage: rubioh.sh binary new-directory [--first-development | --previous Aura.app | --test-adhoc]
# Only explicit disposable tests may use an ad hoc signature.
set -eu
binary=$1
out=$2
root=$(cd "$(dirname "$0")/.." && pwd)
name="Aura"
app="$out/$name.app"
test -x "$binary"
mode=${3:-}
previous=
case "$mode" in
    --test-adhoc) test "$#" -eq 3; identity=- ;;
    --first-development) test "$#" -eq 3; identity=$(python3 -B "$root/macos/aura_sign.py") ;;
    --previous|"")
        if [ "$mode" = --previous ]; then
            test "$#" -eq 4
            previous=$4
        else
            previous=/Applications/Aura.app
        fi
        test -n "$previous"
        identity=$(python3 -B "$root/macos/aura_sign.py")
        python3 -B "$root/macos/aura_sign.py" "$previous"
        ;;
    *) echo "Unknown packaging mode" >&2; exit 2 ;;
esac
mkdir -p "$out"
if [ -e "$app" ]; then
    echo "Choose a new directory. $app already exists." >&2
    exit 1
fi
stage=$(mktemp -d "$out/.rubioh.XXXXXX")
trap 'rm -rf "$stage"' EXIT
version=$(awk -F '"' '/^version = /{print $2; exit}' "$root/Cargo.toml")
# Keep the full Cargo version in About. Use Apple's numeric release version
# and beta build suffix in the signed bundle.
short_version=${version%%-*}
case "$version" in
    "$short_version") build_version=$short_version ;;
    "$short_version"-beta.*)
        beta=${version##*.}
        case "$beta" in ''|0*|*[!0-9]*) echo "Invalid beta number" >&2; exit 1 ;; esac
        test "$beta" -le 255 || { echo "Invalid beta number" >&2; exit 1; }
        build_version="${short_version}b$beta" ;;
    *) echo "Unsupported Aura version" >&2; exit 1 ;;
esac
mkdir -p "$stage/ytm-rs.iconset"
swift "$root/macos/rubioh-icon.swift" "$stage/ytm-rs.iconset"
bundle="$stage/$name.app"
resources="$bundle/Contents/Resources"
mkdir -p "$resources/en.lproj" "$bundle/Contents/MacOS"
cp "$binary" "$bundle/Contents/MacOS/ytm-rs"
iconutil -c icns "$stage/ytm-rs.iconset" -o "$resources/ytm-rs.icns"
sed "s/@VERSION@/$short_version/g" "$root/macos/Info.plist" > "$bundle/Contents/Info.plist"
plutil -replace CFBundleVersion -string "$build_version" "$bundle/Contents/Info.plist"
plutil -replace CFBundleIdentifier -string com.rubioh.ytmusic "$bundle/Contents/Info.plist"
for key in CFBundleDisplayName CFBundleName; do
    plutil -replace "$key" -string "$name" "$bundle/Contents/Info.plist"
    printf '"%s" = "%s";\n' "$key" "$name" >> "$resources/en.lproj/InfoPlist.strings"
done
cp "$root/LICENSE" "$resources/LICENSE"
plutil -lint "$bundle/Contents/Info.plist" "$resources/en.lproj/InfoPlist.strings"
codesign --force --sign "$identity" "$bundle"
codesign --verify --deep --strict "$bundle"
if [ "$mode" = --test-adhoc ]; then
    echo "Ad hoc rehearsal only. Do not install this copy." >&2
elif [ -n "$previous" ]; then
    python3 -B "$root/macos/aura_sign.py" "$bundle" --previous "$previous"
else
    python3 -B "$root/macos/aura_sign.py" "$bundle"
fi
mv "$bundle" "$app"
printf 'Created %s\n' "$app"
