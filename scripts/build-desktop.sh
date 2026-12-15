#!/usr/bin/env bash
# Build and package the desktop game for one target.
#
# Usage: scripts/build-desktop.sh <linux|windows|macos-arm64|macos-x64>
#
# Outputs into dist/:
#   linux        dist/oshi-hop-linux-x86_64.tar.gz  (binary + README + font license)
#   windows      dist/oshi-hop-windows-x86_64.zip   (exe)
#   macos-arm64  dist/oshi-hop-macos-arm64.zip      (binary)
#   macos-x64    dist/oshi-hop-macos-x64.zip        (binary)
#
# Runs on Linux (CI ubuntu runner / dev container), Git Bash on Windows and
# bash on macOS. macroquad links against the system X11/GL/ALSA on Linux and
# the platform frameworks on macOS/Windows, so no extra runtime files ship.
set -euo pipefail

target="${1:?usage: $0 <linux|windows|macos-arm64|macos-x64>}"

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

bin_name="slop-doodlejump"
dist="$root/dist"

# Zip the contents of a directory (not the directory itself). The archive is
# passed relative to the staging dir so Windows tools (7z/PowerShell) never see
# an MSYS-style /c/... path.
make_zip() {
    local archive="$1" dir="$2" name
    name="$(basename "$archive")"
    if command -v 7z >/dev/null 2>&1; then
        (cd "$dir" && 7z a -tzip "../$name" ./* >/dev/null)
    elif command -v powershell >/dev/null 2>&1; then
        (cd "$dir" && powershell -NoProfile -Command \
            "Compress-Archive -Path './*' -DestinationPath '../$name' -Force")
    elif command -v zip >/dev/null 2>&1; then
        (cd "$dir" && zip -qr "../$name" ./*)
    else
        echo "error: no zip tool found (looked for 7z, powershell, zip)" >&2
        return 1
    fi
}

case "$target" in
    linux | windows | macos-arm64 | macos-x64) ;;
    *)
        echo "error: unknown target '$target' (expected linux, windows, macos-arm64 or macos-x64)" >&2
        exit 1
        ;;
esac

echo "==> cargo build --release --locked ($target)"
cargo build --release --locked

exe="$root/target/release/$bin_name"
if [ "$target" = windows ]; then
    exe="$exe.exe"
fi
if [ ! -f "$exe" ]; then
    echo "error: expected binary not found: $exe" >&2
    exit 1
fi

rm -rf "$dist"
mkdir -p "$dist"
stage="$dist/.stage"
mkdir -p "$stage"

case "$target" in
    linux)
        cp "$exe" "$stage/$bin_name"
        cp README.md "$stage/README.md"
        cp assets/fonts/LICENSE-OFL.txt "$stage/LICENSE-OFL.txt"
        archive="$dist/oshi-hop-linux-x86_64.tar.gz"
        echo "==> tar $archive"
        tar -czf "$archive" -C "$stage" .
        ;;
    windows)
        cp "$exe" "$stage/$bin_name.exe"
        archive="$dist/oshi-hop-windows-x86_64.zip"
        echo "==> zip $archive"
        make_zip "$archive" "$stage"
        ;;
    macos-*)
        cp "$exe" "$stage/$bin_name"
        chmod +x "$stage/$bin_name"
        archive="$dist/oshi-hop-$target.zip"
        echo "==> zip $archive"
        make_zip "$archive" "$stage"
        ;;
esac

rm -rf "$stage"

echo "==> packaged:"
ls -l "$dist"
