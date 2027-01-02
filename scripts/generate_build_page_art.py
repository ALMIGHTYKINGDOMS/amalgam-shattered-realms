"""Generate the Build page background art (amber and teal palette).

The image is dim on the left (behind the Build panel text) and bright on the
right (away from the text), matching the main menu palette.
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter
import math
import random

W, H = 1600, 900
random.seed(11)
img = Image.new("RGB", (W, H), (8, 28, 34))
px = img.load()

# Sky and ground gradient in teal, with a warm amber horizon on the right.
for y in range(H):
    t = y / (H - 1)
    for x in range(W):
        u = x / (W - 1)
        # Brightness ramps up to the right, dim on the left.
        right = max(0.0, (u - 0.28) / 0.72)
        right = right * right * (3 - 2 * right)
        dim = 0.25 + 0.75 * right
        sky_teal = (
            8 + int(22 * (1 - t)),
            34 + int(60 * (1 - t)),
            44 + int(68 * (1 - t)),
        )
        warm_glow = math.exp(-((u - 0.84) ** 2) / 0.045) * math.exp(-((t - 0.56) ** 2) / 0.085)
        amber = (255, 158, 52)
        r = sky_teal[0] * (1 - t) + (10 + 18 * t) * t
        g = sky_teal[1] * (1 - t) + (34 + 26 * t) * t
        b = sky_teal[2] * (1 - t) + (38 + 24 * t) * t
        r += amber[0] * warm_glow * 0.85
        g += amber[1] * warm_glow * 0.85
        b += amber[2] * warm_glow * 0.75
        px[x, y] = (
            max(0, min(255, int(r * dim))),
            max(0, min(255, int(g * dim))),
            max(0, min(255, int(b * dim))),
        )

# distant haze / mist bands
overlay = Image.new("RGBA", (W, H), (0, 0, 0, 0))
od = ImageDraw.Draw(overlay)

# Teal mountain silhouettes, darker and clearer on the right.
def mountain(base_y, amp, color, phase):
    pts = [(0, H)]
    for x in range(0, W + 20, 20):
        u = x / W
        y = base_y - amp * (
            0.55 * math.sin(u * 5.1 + phase)
            + 0.3 * math.sin(u * 11.7 + phase * 2.1)
            + 0.15 * math.sin(u * 23.0 + phase * 0.7)
        )
        pts.append((x, y))
    pts.append((W, H))
    od.polygon(pts, fill=color)

mountain(565, 95, (14, 52, 62, 255), 0.4)
mountain(615, 70, (10, 40, 49, 255), 2.2)
mountain(670, 55, (8, 30, 37, 255), 4.1)

# Ground / valley plane
od.polygon([(0, 690), (W, 650), (W, H), (0, H)], fill=(9, 29, 31, 235))
# winding river with teal highlight on the right
od.polygon([(980, 690), (1600, 620), (1600, 700), (1080, 740)], fill=(24, 96, 104, 200))
od.polygon([(1180, 700), (1600, 655), (1600, 675), (1220, 716)], fill=(78, 172, 170, 130))

# Warm amber glow pool behind the building site on the right.
glow = Image.new("RGB", (W, H), (0, 0, 0))
gd = ImageDraw.Draw(glow)
gd.ellipse([1030, 360, 1540, 760], fill=(255, 145, 40))
gd.ellipse([1140, 440, 1450, 690], fill=(255, 195, 95))
glow = glow.filter(ImageFilter.GaussianBlur(85))
base = Image.alpha_composite(img.convert("RGBA"), overlay)
base = Image.blend(base, Image.alpha_composite(base, glow.convert("RGBA")), 0.42)

d = ImageDraw.Draw(base, "RGBA")

# Half-built timber and stone cottage on the bright right side.
bx, by = 1190, 405
bw, bh = 290, 205
# stone foundation
d.rectangle([bx - 18, by + bh - 4, bx + bw + 18, by + bh + 22], fill=(52, 68, 66, 255))
d.rectangle([bx - 10, by + bh + 10, bx + bw + 10, by + bh + 34], fill=(36, 52, 52, 255))
# walls (timber frame with stone infill)
d.rectangle([bx, by + 20, bx + bw, by + bh], fill=(92, 80, 62, 255))
d.rectangle([bx + 6, by + 84, bx + bw - 6, by + bh - 4], fill=(72, 82, 78, 255))
for row in range(by + 84, by + bh, 18):
    d.line([(bx + 6, row), (bx + bw - 6, row)], fill=(48, 58, 56, 255), width=2)
# timber posts and beams
for x in [bx, bx + bw // 2 - 6, bx + bw - 14]:
    d.rectangle([x, by + 14, x + 14, by + bh], fill=(64, 44, 28, 255))
    d.line([(x + 3, by + 16), (x + 3, by + bh)], fill=(118, 82, 46, 220), width=2)
d.rectangle([bx, by + 10, bx + bw, by + 28], fill=(70, 48, 30, 255))
# roof under construction: left half tiled, right rafters open
d.polygon([(bx - 22, by + 10), (bx + bw // 2, by - 92), (bx + bw + 22, by + 10)], fill=(30, 42, 42, 255))
d.polygon([(bx - 26, by + 10), (bx + bw // 2, by - 98), (bx + 22, by + 10)], fill=(56, 86, 86, 255))
for i in range(6):
    yy = by - 4 - i * 14
    d.line([(bx + bw // 2 - i * 22, yy), (bx + 16 + i * 4, yy + 4)], fill=(22, 34, 34, 230), width=3)
# rafters on the open side
for i in range(4):
    x0 = bx + bw // 2 + i * 24
    d.line([(bx + bw // 2, by - 90), (x0 + 24, by + 6)], fill=(116, 78, 40, 240), width=5)
d.line([(bx + bw // 2, by - 90), (bx + bw + 20, by + 6)], fill=(116, 78, 40, 240), width=6)
# doorway and windows
d.rectangle([bx + bw // 2 - 30, by + bh - 108, bx + bw // 2 + 30, by + bh], fill=(26, 22, 18, 255))
d.rectangle([bx + 28, by + 112, bx + 82, by + 166], fill=(255, 190, 92, 220))
d.line([(bx + 55, by + 112), (bx + 55, by + 166)], fill=(40, 32, 24, 255), width=5)
d.line([(bx + 28, by + 139), (bx + 82, by + 139)], fill=(40, 32, 24, 255), width=5)
d.rectangle([bx + bw - 88, by + 112, bx + bw - 34, by + 166], fill=(255, 176, 78, 200))
d.line([(bx + bw - 61, by + 112), (bx + bw - 61, by + 166)], fill=(40, 32, 24, 255), width=5)
d.line([(bx + bw - 88, by + 139), (bx + bw - 34, by + 139)], fill=(40, 32, 24, 255), width=5)

# Scaffolding around the building
scaffold = (132, 92, 48, 255)
for x in [bx - 40, bx + bw + 34]:
    for yline in range(by - 30, by + bh + 30, 4):
        d.line([(x, yline), (x, yline + 2)], fill=scaffold, width=6)
for x in [bx - 10, bx + bw // 2, bx + bw + 8]:
    d.line([(x, by - 24), (x, by + bh + 26)], fill=scaffold, width=6)
for yy in [by - 20, by + 58, by + 138, by + bh + 22]:
    d.line([(bx - 46, yy), (bx + bw + 42, yy)], fill=(152, 108, 56, 240), width=5)
# diagonal braces
d.line([(bx - 40, by + bh + 24), (bx + 8, by + 58)], fill=(148, 102, 50, 230), width=4)
d.line([(bx + bw + 34, by + bh + 24), (bx + bw - 2, by + 58)], fill=(148, 102, 50, 230), width=4)
# ladder
for lx in range(bx - 68, bx - 40, 12):
    d.line([(lx, by + 40), (lx + 20, by + bh + 28)], fill=(150, 104, 52, 255), width=5)
for i in range(7):
    ty = by + 70 + i * 26
    tx = bx - 58 + i * 3
    d.line([(tx, ty), (tx + 18, ty - 4)], fill=(170, 122, 62, 255), width=4)

# Second small cottage silhouette and crane/lantern poles further right.
d.rectangle([1480, 520, 1580, 640], fill=(24, 44, 44, 255))
d.polygon([(1466, 520), (1530, 468), (1596, 520)], fill=(36, 66, 66, 255))
d.rectangle([1500, 558, 1522, 592], fill=(255, 176, 80, 210))
# lantern posts around the site
for lx, ly in [(1110, 610), (1535, 612), (1360, 682)]:
    d.line([(lx, ly), (lx, ly - 92)], fill=(24, 24, 22, 255), width=5)
    d.rectangle([lx - 10, ly - 106, lx + 10, ly - 82], fill=(255, 185, 82, 255))
    d.ellipse([lx - 34, ly - 128, lx + 34, ly - 60], fill=(255, 160, 55, 70))

# Warm highlights / glow blotches on the right.
fx = Image.new("RGBA", (W, H), (0, 0, 0, 0))
fd = ImageDraw.Draw(fx)
for _ in range(28):
    x = random.randint(1040, 1580)
    y = random.randint(400, 860)
    r = random.randint(14, 42)
    fd.ellipse([x - r, y - r, x + r, y + r], fill=(255, 168, 70, random.randint(12, 34)))
fx = fx.filter(ImageFilter.GaussianBlur(14))
base = Image.alpha_composite(base, fx)

# Dim teal vignette on the left behind the panel text, subtle blueprint grid.
grid = Image.new("RGBA", (W, H), (0, 0, 0, 0))
gd = ImageDraw.Draw(grid)
for x in range(0, 820, 46):
    gd.line([(x, 0), (x, H)], fill=(120, 205, 200, 16), width=1)
for y in range(0, H, 46):
    gd.line([(0, y), (820, y)], fill=(120, 205, 200, 16), width=1)
base = Image.alpha_composite(base, grid)

# Left-side darkening (text area) with smooth falloff; right side stays bright.
shade = Image.new("L", (W, H), 0)
sd = ImageDraw.Draw(shade)
for x in range(W):
    u = x / (W - 1)
    v = int(170 * max(0.0, 1.0 - u / 0.62) ** 1.5)
    if v:
        sd.line([(x, 0), (x, H)], fill=v)
dark = Image.new("RGBA", (W, H), (3, 18, 22, 255))
dark.putalpha(shade)
base = Image.alpha_composite(base, dark)

# fine painterly grain
noise = Image.effect_noise((W, H), 18).convert("L").point(lambda p: int((p - 128) * 0.10 + 128))
grain = Image.merge("RGBA", (noise, noise, noise, Image.new("L", (W, H), 26)))
base = Image.alpha_composite(base, grain)
# vignette top and bottom for HUD readability
vig = Image.new("L", (W, H), 0)
vd = ImageDraw.Draw(vig)
vd.rectangle([0, 0, W, 110], fill=90)
vd.rectangle([0, H - 100, W, H], fill=100)
vig = vig.filter(ImageFilter.GaussianBlur(70))
dark2 = Image.new("RGBA", (W, H), (2, 14, 18, 255))
dark2.putalpha(vig)
base = Image.alpha_composite(base, dark2)

out = Path("assets/voxygen/element/ui/build_page")
out.mkdir(parents=True, exist_ok=True)
base.convert("RGB").save(out / "build_page_bg.png", optimize=True)
print("saved", out / "build_page_bg.png")
