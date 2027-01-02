"""Generate the overworld Build page background art (flat vector style).

Left side dim behind the Build panel text; right side shows an overworld town:
blue sky, green hills, oak timber house with teal roof and a stone path.
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter
import math

W, H = 1600, 900
img = Image.new("RGB", (W, H), (80, 150, 200))
px = img.load()
for y in range(H):
    t = y / (H - 1)
    for x in range(W):
        u = x / (W - 1)
        right = max(0.0, (u - 0.25) / 0.75)
        right = right * right * (3 - 2 * right)
        dim = 0.30 + 0.70 * right
        sky = (80 + int(80 * (1 - t)), 150 + int(60 * (1 - t)), 205 + int(35 * (1 - t)))
        ground = (46, 112, 60)
        mix = min(1.0, max(0.0, (t - 0.52) * 2.2))
        r = sky[0] * (1 - mix) + ground[0] * mix
        g = sky[1] * (1 - mix) + ground[1] * mix
        b = sky[2] * (1 - mix) + ground[2] * mix
        sun = math.exp(-((u - 0.78) ** 2) / 0.02) * math.exp(-((t - 0.22) ** 2) / 0.02)
        r += 255 * sun * 0.45
        g += 225 * sun * 0.45
        b += 150 * sun * 0.35
        px[x, y] = (
            max(0, min(255, int(r * dim))),
            max(0, min(255, int(g * dim))),
            max(0, min(255, int(b * dim))),
        )

ov = Image.new("RGBA", (W, H), (0, 0, 0, 0))
d = ImageDraw.Draw(ov)
for cx, cy, cw in [(520, 180, 220), (980, 140, 260), (1320, 210, 200), (720, 260, 160)]:
    d.ellipse([cx - cw // 2, cy - 28, cx + cw // 2, cy + 28], fill=(235, 245, 250, 150))


def hill(base_y, amp, color, phase):
    pts = [(0, H)]
    for x in range(0, W + 20, 20):
        u = x / W
        y = base_y - amp * (0.6 * math.sin(u * 3.8 + phase) + 0.3 * math.sin(u * 8.1 + phase * 2.0) + 0.1 * math.sin(u * 17.0))
        pts.append((x, y))
    pts.append((W, H))
    d.polygon(pts, fill=color)


hill(600, 60, (80, 150, 92, 255), 0.3)
hill(650, 42, (62, 132, 76, 255), 1.9)
hill(710, 28, (52, 118, 64, 255), 3.5)
d.polygon([(1050, 700), (1600, 640), (1600, 720), (1130, 760)], fill=(72, 148, 190, 230))
d.polygon([(1210, 706), (1600, 668), (1600, 690), (1245, 730)], fill=(150, 210, 230, 160))
d.polygon([(1040, 900), (1600, 760), (1600, 830), (1290, 900)], fill=(172, 160, 132, 255))
hx0, hx1, htop, hbase = 1110, 1420, 520, 730
d.rectangle([hx0, htop, hx1, hbase], fill=(214, 190, 148, 255))
d.rectangle([hx0, htop, hx0 + 26, hbase], fill=(112, 74, 44, 255))
d.rectangle([hx1 - 26, htop, hx1, hbase], fill=(112, 74, 44, 255))
for bx in range(hx0 + 70, hx1 - 40, 75):
    d.rectangle([bx, htop, bx + 14, hbase], fill=(112, 74, 44, 255))
d.rectangle([hx0 - 10, htop - 10, hx1 + 10, htop + 16], fill=(112, 74, 44, 255))
d.polygon([(hx0 - 50, htop), (1265, 400), (hx1 + 50, htop)], fill=(38, 112, 120, 255))
d.rectangle([1226, 618, 1286, hbase], fill=(86, 56, 36, 255))
d.rectangle([1160, 566, 1200, 610], fill=(255, 214, 130, 255))
d.rectangle([1330, 566, 1370, 610], fill=(255, 214, 130, 255))
d.rectangle([1440, 540, 1530, 710], fill=(188, 162, 120, 255))
d.polygon([(1430, 540), (1485, 488), (1540, 540)], fill=(120, 82, 48, 255))
for sx in [hx0 - 18, hx1 + 18]:
    d.line([(sx, htop - 30), (sx, hbase + 10)], fill=(132, 96, 58, 255), width=7)
for sy in [htop + 20, htop + 120, htop + 210]:
    d.line([(hx0 - 26, sy), (hx1 + 26, sy)], fill=(156, 118, 74, 255), width=6)
for tx, ty, sc in [(980, 650, 1.0), (1510, 640, 1.1), (1010, 590, 0.75)]:
    d.rectangle([tx - 8 * sc, ty - 20 * sc, tx + 8 * sc, ty + 60 * sc], fill=(88, 60, 38, 255))
    d.ellipse([tx - 46 * sc, ty - 100 * sc, tx + 46 * sc, ty + 6 * sc], fill=(42, 108, 58, 255))
    d.ellipse([tx - 30 * sc, ty - 116 * sc, tx + 34 * sc, ty - 36 * sc], fill=(54, 126, 66, 255))
base = Image.alpha_composite(img.convert("RGBA"), ov)
grid = Image.new("RGBA", (W, H), (0, 0, 0, 0))
gd = ImageDraw.Draw(grid)
for x in range(0, 820, 46):
    gd.line([(x, 0), (x, H)], fill=(235, 245, 240, 14), width=1)
for y in range(0, H, 46):
    gd.line([(0, y), (820, y)], fill=(235, 245, 240, 14), width=1)
base = Image.alpha_composite(base, grid)
shade = Image.new("L", (W, H), 0)
sd = ImageDraw.Draw(shade)
for x in range(W):
    u = x / (W - 1)
    v = int(175 * max(0.0, 1.0 - u / 0.62) ** 1.5)
    if v:
        sd.line([(x, 0), (x, H)], fill=v)
dark = Image.new("RGBA", (W, H), (10, 26, 24, 255))
dark.putalpha(shade)
base = Image.alpha_composite(base, dark)
noise = Image.effect_noise((W, H), 16).convert("L").point(lambda p: int((p - 128) * 0.08 + 128))
grain = Image.merge("RGBA", (noise, noise, noise, Image.new("L", (W, H), 22)))
base = Image.alpha_composite(base, grain)
vig = Image.new("L", (W, H), 0)
vd = ImageDraw.Draw(vig)
vd.rectangle([0, 0, W, 100], fill=80)
vd.rectangle([0, H - 90, W, H], fill=90)
vig = vig.filter(ImageFilter.GaussianBlur(70))
dark2 = Image.new("RGBA", (W, H), (8, 20, 20, 255))
dark2.putalpha(vig)
base = Image.alpha_composite(base, dark2)
out = Path("assets/voxygen/element/ui/build_page")
out.mkdir(parents=True, exist_ok=True)
base.convert("RGB").save(out / "build_page_bg.png", optimize=True)
print("saved", out / "build_page_bg.png")
