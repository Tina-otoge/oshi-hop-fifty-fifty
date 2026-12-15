#!/usr/bin/env bash
# Build the Android APK of a macroquad crate with cargo-quad-apk.
#
# Intended to run inside the slop-doodlejump-android image (`make android`),
# which has JDK 17, Android SDK/NDK, the Rust android targets and a patched
# cargo-quad-apk (see Containerfile.android). CI should run it in that image
# too (`docker build -f Containerfile.android .` works on ubuntu runners).
# On another machine it needs: ANDROID_HOME (build-tools + platforms;android-36),
# NDK_HOME or ANDROID_NDK_HOME, javac 17, zip, cargo-quad-apk on PATH.
#
# Usage: scripts/build-android.sh [--crate DIR] [--bin NAME] [--debug]
#   --crate  crate to package (default: the root crate once its Cargo.toml
#            has [package.metadata.android], else android/spike); ABIs,
#            package id, label... come from its [package.metadata.android]
#   --bin    bin target whose APK to export (default: the crate's package name); fails on a stale APK
#   --debug  unoptimized build (the APK is debug-signed either way)
# Output: android/dist/oshi-hop.apk
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CRATE="$ROOT/android/spike"
if grep -q '^\[package\.metadata\.android\]' "$ROOT/Cargo.toml"; then
    CRATE="$ROOT"
fi
BIN=""
PROFILE="release"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --crate) CRATE="$(cd "$2" && pwd)"; shift 2 ;;
        --bin) BIN="$2"; shift 2 ;;
        --debug) PROFILE="debug"; shift ;;
        -h|--help) sed -n '2,17p' "$0"; exit 0 ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
done

: "${ANDROID_HOME:?ANDROID_HOME must point to the Android SDK}"
export NDK_HOME="${NDK_HOME:-${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}}"
: "${NDK_HOME:?set NDK_HOME (or ANDROID_NDK_HOME) to the Android NDK}"
command -v cargo-quad-apk > /dev/null || {
    echo "cargo-quad-apk not found; build inside the Containerfile.android image" >&2
    exit 1
}

build_args=(quad-apk build)
[[ "$PROFILE" == release ]] && build_args+=(--release)

marker="$(mktemp)"
trap 'rm -f "$marker"' EXIT

echo "==> cargo ${build_args[*]} ($CRATE)"
(cd "$CRATE" && cargo "${build_args[@]}")

target_dir="$(cd "$CRATE" && cargo metadata --format-version 1 --no-deps \
    | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')"
if [[ -z "$BIN" ]]; then
    BIN="$(cd "$CRATE" && cargo metadata --format-version 1 --no-deps \
        | sed -n 's/.*"packages":\[{"name":"\([^"]*\)".*/\1/p')"
fi
[[ -n "$BIN" ]] || { echo "cannot determine the bin name; pass --bin" >&2; exit 1; }
apk="$target_dir/android-artifacts/$PROFILE/apk/$BIN.apk"
[[ -f "$apk" ]] || { echo "no APK for bin $BIN at $apk" >&2; exit 1; }
[[ "$apk" -nt "$marker" ]] || { echo "$apk is stale (not produced by this run)" >&2; exit 1; }

mkdir -p "$ROOT/android/dist"
cp "$apk" "$ROOT/android/dist/oshi-hop.apk"
echo "==> android/dist/oshi-hop.apk (from $(basename "$apk"))"
