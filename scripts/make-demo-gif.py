"""Builds docs/images from screenshots of the demo page (see docs/development/guide.md).

Use: python scripts/make-demo-gif.py <folder with the screenshots>
The folder holds dashboard, scanning, scanned, recs, plan, done, tools and insights as PNG
files, and light-scanned and light-recs for the light theme.
"""
import os
import sys

from PIL import Image, ImageDraw, ImageFont

SRC = sys.argv[1].rstrip("/\\") + "/"
OUT = os.path.join(os.path.dirname(__file__), "..", "docs", "images") + "/"
STEPS = [
    ("dashboard", "1  Pick a volume"),
    ("scanning", "2  Scan the whole disk in seconds (NTFS master file table)"),
    ("scanned", "3  See where the space goes"),
    ("recs", "4  Get explained recommendations: builds, dependencies, downloads, caches"),
    ("plan", "5  Review the plan before anything changes"),
    ("done", "6  Clean. Everything goes to quarantine and you can restore it"),
    ("tools", "7  Deep clean of Windows system folders, trash and Docker"),
    ("insights", "8  Follow growth over time and get alerts"),
]
W, H = 1000, 625
try:
    font = ImageFont.truetype("C:/Windows/Fonts/segoeuib.ttf", 22)
except OSError:
    font = ImageFont.load_default()


def frame(name, caption):
    im = Image.open(SRC + name + ".png").convert("RGBA").resize((W, H), Image.LANCZOS)
    im.alpha_composite(Image.new("RGBA", (W, 46), (10, 12, 18, 225)), (0, H - 46))
    ImageDraw.Draw(im).text((18, H - 37), caption, font=font, fill=(233, 236, 242, 255))
    return im.convert("RGB")


frames = [frame(n, c) for n, c in STEPS]
seq, dur = [], []
for i, f in enumerate(frames):
    seq.append(f)
    dur.append(1100 if STEPS[i][0] == "scanning" else 2400)
    nxt = frames[(i + 1) % len(frames)]
    for a in (0.33, 0.66):  # two blended frames make a soft change
        seq.append(Image.blend(f, nxt, a))
        dur.append(70)
pal = [s.quantize(colors=128, dither=Image.Dither.NONE) for s in seq]
pal[0].save(OUT + "demo.gif", save_all=True, append_images=pal[1:], duration=dur, loop=0, optimize=True, disposal=1)
for n, t in [("dashboard", "dashboard"), ("scanned", "scan"), ("recs", "recommendations"), ("plan", "plan"), ("done", "result"), ("tools", "tools"), ("insights", "insights"), ("light-scanned", "scan-light"), ("light-recs", "recommendations-light")]:
    Image.open(SRC + n + ".png").convert("RGB").save(OUT + t + ".png", optimize=True)
