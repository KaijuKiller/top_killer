#!/usr/bin/env python3
"""Joins docs/screenshots/theme-*.png into docs/screenshots/themes.png,
three themes to a row, each labelled, then deletes the single shots.
Run by docs/screenshots.sh. Needs Pillow and the JetBrains Mono font."""
import glob, os, subprocess, sys
from PIL import Image, ImageDraw, ImageFont

shots = os.path.join(os.path.dirname(os.path.abspath(__file__)), "screenshots")
font_file = subprocess.run(["fc-match", "-f", "%{file}", "JetBrains Mono:bold"], capture_output=True, text=True).stdout
font = ImageFont.truetype(font_file, 22) if font_file else ImageFont.load_default()

fams = ["entropy", "cobalt", "emerald", "amber", "amethyst", "mono"]
rows = [fams[:3], [f + "-bright" for f in fams[:3]], fams[3:], [f + "-bright" for f in fams[3:]], ["classic"]]
tw, pad, lab = 680, 20, 38


def tile(name):
    im = Image.open(os.path.join(shots, f"theme-{name}.png")).convert("RGB")
    return im.resize((tw, round(im.height * tw / im.width)), Image.LANCZOS)


th = tile("entropy").height
out = Image.new("RGB", (3 * tw + 4 * pad, len(rows) * (th + lab + pad) + pad), "#000000")
draw = ImageDraw.Draw(out)
y = pad
for row in rows:
    for i, name in enumerate(row):
        x = pad + i * (tw + pad)
        draw.text((x, y + 6), name.replace("-", " "), font=font, fill="#d8d0d0")
        out.paste(tile(name), (x, y + lab))
    y += th + lab + pad
out.quantize(256, dither=Image.Dither.NONE).save(os.path.join(shots, "themes.png"), optimize=True)
for f in glob.glob(os.path.join(shots, "theme-*.png")):
    os.remove(f)
print("themes.png", out.size, file=sys.stderr)
