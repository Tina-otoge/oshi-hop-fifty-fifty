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
#   --bin    bin target whose APK to export (default: the freshest APK)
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

echo "==> cargo ${build_args[*]} ($CRATE)"
(cd "$CRATE" && cargo "${build_args[@]}")

target_dir="$(cd "$CRATE" && cargo metadata --format-version 1 --no-deps \
    | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')"
apk_dir="$target_dir/android-artifacts/$PROFILE/apk"
if [[ -n "$BIN" ]]; then
    apk="$apk_dir/$BIN.apk"
else
    apk="$(ls -t "$apk_dir"/*.apk 2> /dev/null | head -n1 || true)"
fi
[[ -n "$apk" && -f "$apk" ]] || { echo "no APK found in $apk_dir" >&2; exit 1; }

mkdir -p "$ROOT/android/dist"
cp "$apk" "$ROOT/android/dist/oshi-hop.apk"
echo "==> android/dist/oshi-hop.apk (from $(basename "$apk"))"
