# /// script
# requires-python = ">=3.11"
# dependencies = ["fonttools[woff]>=4.60,<5"]
# ///
"""Convert the existing OFL webfont subsets once, never on a request."""
from pathlib import Path
import json
import shutil
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

base = Path(__file__).resolve().parent
source = base.parents[1] / "node_modules/@fontsource-variable/noto-sans-jp"
dest = base / "public/invite/fonts"
dest.mkdir(exist_ok=True, parents=True)
shutil.copyfile(source / "LICENSE", dest / "LICENSE.txt")
latin = source.parent / "google-sans-flex"
shutil.copyfile(latin / "LICENSE", dest / "Google-Sans-LICENSE.txt")
face = TTFont(latin/"files/google-sans-flex-latin-wght-normal.woff2")
face.flavor = None
instantiateVariableFont(face, {a.axisTag: 700 if a.axisTag == "wght" else a.defaultValue for a in face["fvar"].axes}, inplace=True)
face.save(dest / "google.ttf")
print(face["name"].getBestFamilyName())
mapping = {}
for file in sorted((source/"files").glob("*-wght-normal.woff2")):
    slug = file.stem.removeprefix("noto-sans-jp-").split("-wght")[0]
    font = TTFont(file)
    font.flavor = None
    instantiateVariableFont(font, {"wght": 700}, inplace=True)
    if slug=="latin": print(font["name"].getBestFamilyName())
    for point in font.getBestCmap():
        mapping[chr(point)] = slug
    font.save(dest / (slug+".ttf"))
(base/"glyphs.json").write_text(json.dumps(mapping,ensure_ascii=False),encoding="utf-8")
