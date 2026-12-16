#!/bin/sh
# Rebuilds assets/fonts/NotoSansJP-Kaomoji-Bold.ttf: Noto Sans JP (OFL) at weight 700,
# subset to printable ASCII, Latin-1 and the characters listed in
# assets/fonts/kaomoji-glyphs.txt. Add a kaomoji's new characters to that file and
# rerun when a chat line needs a glyph the subset lacks. Runs in podman.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
curl -sSfL -o "$work/NotoSansJP-VF.ttf" \
  'https://github.com/google/fonts/raw/main/ofl/notosansjp/NotoSansJP%5Bwght%5D.ttf'
cat > "$work/subset.py" <<'PY'
import sys
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

src, glyphs, out = sys.argv[1:4]
extra = set(open(glyphs, encoding="utf-8").read()) - {"\n"}
text = {chr(c) for c in range(0x20, 0x7F)} | {chr(c) for c in range(0xA0, 0x100)} | extra
font = instancer.instantiateVariableFont(TTFont(src), {"wght": 700})
opts = subset.Options()
opts.layout_features = []
opts.name_IDs = ["*"]
opts.notdef_outline = True
subsetter = subset.Subsetter(opts)
subsetter.populate(text="".join(sorted(text)))
subsetter.subset(font)
font.save(out)
cmap = TTFont(out).getBestCmap()
missing = sorted(c for c in extra if ord(c) not in cmap)
if missing:
    sys.exit(f"Noto Sans JP lacks: {' '.join(missing)}")
PY
cp assets/fonts/kaomoji-glyphs.txt "$work/"
podman run --rm -v "$work":/work:z docker.io/library/python:3.13-slim sh -c \
  'pip install -q fonttools >/dev/null 2>&1 && python -I /work/subset.py /work/NotoSansJP-VF.ttf /work/kaomoji-glyphs.txt /work/out.ttf'
cp "$work/out.ttf" assets/fonts/NotoSansJP-Kaomoji-Bold.ttf
echo "wrote assets/fonts/NotoSansJP-Kaomoji-Bold.ttf"
