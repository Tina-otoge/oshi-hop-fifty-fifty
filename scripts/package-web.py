#!/usr/bin/env python3
"""Assemble the offline (file://) build of the web game.

Reads dist/web-online/, writes dist/web-offline/ and dist/oshi-hop-web-offline.zip. The
zip holds a single top-level oshi-hop-web-offline/ folder with no fetchable assets: the wasm is
embedded as base64 in oshi-hop-wasm.js and web/oshi_file_loader.js boots it.
"""

import base64
import pathlib
import shutil
import sys
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
DIST = ROOT / "dist" / "web-online"
OUT_DIR = ROOT / "dist" / "web-offline"
ZIP_PATH = ROOT / "dist" / "oshi-hop-web-offline.zip"
ZIP_FOLDER = "oshi-hop-web-offline"
LOADER = ROOT / "web" / "oshi_file_loader.js"
LOAD_LINE = '<script>load("oshi-hop.wasm");</script>'
INLINE_SCRIPTS = (
    '<script src="oshi-hop-wasm.js"></script>\n'
    '<script src="oshi_file_loader.js"></script>\n'
    "<script>load_inline();</script>"
)
# Fixed entry date so the same inputs always produce the same zip bytes.
ZIP_DATE = (1980, 1, 1, 0, 0, 0)


def fail(message: str) -> None:
    print(f"package-web: {message}", file=sys.stderr)
    sys.exit(1)


def zip_entry(name: str) -> zipfile.ZipInfo:
    info = zipfile.ZipInfo(f"{ZIP_FOLDER}/{name}", ZIP_DATE)
    info.compress_type = zipfile.ZIP_DEFLATED
    info.external_attr = 0o644 << 16
    return info


def main() -> None:
    wasm = DIST / "oshi-hop.wasm"
    if not wasm.is_file():
        fail(f"{wasm} is missing; run `make web-online` first")
    index = (DIST / "index.html").read_text(encoding="utf-8")
    if index.count(LOAD_LINE) != 1:
        fail(f'{DIST / "index.html"} must contain {LOAD_LINE!r} exactly once (found {index.count(LOAD_LINE)})')

    if OUT_DIR.exists():
        shutil.rmtree(OUT_DIR)
    OUT_DIR.mkdir(parents=True)

    b64 = base64.b64encode(wasm.read_bytes()).decode("ascii")
    (OUT_DIR / "oshi-hop-wasm.js").write_text(f'window.OSHI_HOP_WASM_B64 = "{b64}";\n', encoding="ascii")
    shutil.copyfile(LOADER, OUT_DIR / LOADER.name)
    for name in ("mq_js_bundle.js", "oshi_storage.js", "oshi_download.js", "oshi_clipboard.js", "oshi_clock.js"):
        shutil.copyfile(DIST / name, OUT_DIR / name)
    (OUT_DIR / "index.html").write_text(index.replace(LOAD_LINE, INLINE_SCRIPTS), encoding="utf-8")

    ZIP_PATH.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(ZIP_PATH, "w", zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(OUT_DIR.iterdir()):
            data = path.read_bytes()
            archive.writestr(zip_entry(path.name), data)

    print(f"package-web: wrote {OUT_DIR.relative_to(ROOT)}")
    print(f"package-web: zip {ZIP_PATH.relative_to(ROOT)} ({ZIP_PATH.stat().st_size} bytes)")
    with zipfile.ZipFile(ZIP_PATH) as archive:
        for info in archive.infolist():
            print(f"  {info.file_size:>10}  {info.filename}")


if __name__ == "__main__":
    main()
