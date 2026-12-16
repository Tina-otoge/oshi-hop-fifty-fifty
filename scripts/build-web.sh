#!/usr/bin/env bash
# Build the web (wasm32) version of the game into dist/web-online/.
#
# Usage: scripts/build-web.sh
#
# Runs inside the web build image (`make web-online`), but works anywhere the Rust
# wasm32 target and the web/ sources are available.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

# Rust >= 1.96 no longer passes --allow-undefined to wasm-ld
# (rust-lang/rust PR 149868), but quad-snd 0.2.8's web extern block lacks
# #[link(wasm_import_module = "env")], so its audio imports would go undefined.
export RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=--allow-undefined"

echo "==> cargo build --release --locked --target wasm32-unknown-unknown"
cargo build --release --locked --target wasm32-unknown-unknown

wasm="target/wasm32-unknown-unknown/release/slop-doodlejump.wasm"
if [ ! -f "$wasm" ]; then
    echo "error: expected wasm not found: $wasm" >&2
    exit 1
fi

dist="dist/web-online"
rm -rf "$dist"
mkdir -p "$dist"

raw_size=$(stat -c %s "$wasm")

if command -v wasm-opt >/dev/null 2>&1; then
    echo "==> wasm-opt -Oz"
    # The Rust wasm output uses bulk memory and sign extension; mutable globals
    # are needed by LLVM's stack pointer handling. wasm-opt refuses to validate
    # features it was not told about, so all of them are enabled explicitly.
    wasm-opt -Oz \
        --enable-bulk-memory \
        --enable-nontrapping-float-to-int \
        --enable-sign-ext \
        --enable-mutable-globals \
        "$wasm" -o "$dist/oshi-hop.wasm"
else
    echo "warning: wasm-opt not found on PATH; copying the wasm unoptimized" >&2
    cp "$wasm" "$dist/oshi-hop.wasm"
fi

opt_size=$(stat -c %s "$dist/oshi-hop.wasm")

# The JS loader must match the locked macroquad crate exactly. This hash is
# pinned for macroquad 0.4.16 only.
mq_version="$(awk '/^name = "macroquad"$/{f=1; next} f && /^version = /{gsub(/[",]/, "", $3); print $3; exit}' Cargo.lock)"
if [ -z "$mq_version" ]; then
    echo "error: macroquad not found in Cargo.lock" >&2
    exit 1
fi
mq_js_url_hash="4bf663a44a06c113bed92e0596c58139cd9db7f0d67ef2cc49ca06016e0b5ea0"
if [ "$mq_version" != "0.4.16" ]; then
    echo "error: mq_js_bundle.js sha256 is only pinned for macroquad 0.4.16, Cargo.lock has $mq_version" >&2
    exit 1
fi

mq_js=""
for candidate in "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/macroquad-"$mq_version"/js/mq_js_bundle.js; do
    if [ -f "$candidate" ]; then
        mq_js="$candidate"
        break
    fi
done
if [ -z "$mq_js" ]; then
    echo "error: mq_js_bundle.js not found in the cargo registry for macroquad $mq_version" >&2
    exit 1
fi

actual_hash="$(sha256sum "$mq_js" | cut -d' ' -f1)"
if [ "$actual_hash" != "$mq_js_url_hash" ]; then
    echo "error: mq_js_bundle.js sha256 mismatch: $actual_hash" >&2
    exit 1
fi
cp "$mq_js" "$dist/mq_js_bundle.js"

cp web/index.html "$dist/"
for js in web/*.js; do
    # oshi_file_loader.js belongs only to the file:// zip (scripts/package-web.py).
    if [ -f "$js" ] && [ "$js" != "web/oshi_file_loader.js" ]; then
        cp "$js" "$dist/"
    fi
done

echo "==> wasm sizes:"
echo "    raw:       $raw_size bytes ($(awk "BEGIN {printf \"%.2f\", $raw_size / 1048576}") MiB)"
echo "    optimized: $opt_size bytes ($(awk "BEGIN {printf \"%.2f\", $opt_size / 1048576}") MiB)"

echo "==> output:"
ls -l "$dist"
