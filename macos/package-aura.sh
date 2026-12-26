#!/bin/sh
# A local Apple Development disk image. No signing material goes into the image.
set -eu
umask 077
if [ "$#" != 2 ]; then
    echo "Usage: package-aura.sh new-output-directory previous-Aura.app" >&2
    exit 2
fi
root=$(cd "$(dirname "$0")/.." && pwd)
previous=$(cd "$2" && pwd)
test "$(uname -m)" = arm64
test -x "$previous/Contents/MacOS/ytm-rs"
command -v dmgbuild >/dev/null || { echo "Install dmgbuild in a packaging virtual environment." >&2; exit 1; }
python3 -B "$root/macos/aura_sign.py" "$previous"
test ! -e "$1" || { echo "Choose a new output directory." >&2; exit 1; }
mkdir -p "$(dirname "$1")"
parent=$(cd "$(dirname "$1")" && pwd)
out="$parent/$(basename "$1")"
case "$out/" in "$root/"*) echo "Keep personal packages outside the repository." >&2; exit 1;; esac
cd "$root"
test -z "$(git status --porcelain)" || { echo "Use a clean checkout." >&2; exit 1; }
version=$(awk -F '"' '/^version = /{print $2; exit}' Cargo.toml)
case "$version" in ""|*[!0-9a-z.-]*) exit 2;; esac
name="Aura-$version-arm64.dmg"
stage=$(mktemp -d "$parent/.aura-dmg.XXXXXX")
mounted=
cleanup() {
    if [ -n "$mounted" ]; then
        hdiutil detach "$stage/mount" >/dev/null || return 1
    fi
    rm -rf "$stage"
}
trap cleanup EXIT
mkdir "$stage/mount" "$stage/export"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$stage/target}"
cargo build --release --locked
bin="$CARGO_TARGET_DIR/release/ytm-rs"
test "$(lipo -archs "$bin")" = arm64
sh macos/rubioh.sh "$bin" "$stage/app" --previous "$previous"
app="$stage/app/Aura.app"
swift macos/dmg-background.swift "$stage"
image="$stage/export/$name"
dmgbuild -s macos/dmg-settings.py -D "app=$app" -D "background=$stage/background.png" "Aura $version" "$image"
hdiutil verify "$image" >/dev/null
hdiutil attach -nobrowse -readonly -mountpoint "$stage/mount" "$image" >/dev/null
mounted=1
test "$(readlink "$stage/mount/Applications")" = /Applications
test -s "$stage/mount/.DS_Store"
test -s "$stage/mount/.background.tiff"
python3 -B macos/aura_sign.py "$stage/mount/Aura.app" --previous "$previous"
cmp "$app/Contents/MacOS/ytm-rs" "$stage/mount/Aura.app/Contents/MacOS/ytm-rs"
hdiutil detach "$stage/mount" >/dev/null
mounted=
git rev-parse HEAD > "$stage/export/COMMIT"
(cd "$stage/export" && shasum -a 256 "$name" > SHA256SUMS && shasum -a 256 -c SHA256SUMS)
mv "$stage/export" "$out"
printf 'Local package verified: %s/%s\n' "$out" "$name"
