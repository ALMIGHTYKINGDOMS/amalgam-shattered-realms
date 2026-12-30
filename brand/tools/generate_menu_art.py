#!/usr/bin/env python3
"""Generate original Amalgam menu key art (no upstream art pixels reused).

Outputs:
  brand/backgrounds/amalgam-menu-1920x1080.png
  assets/voxygen/background/bg_main.jpg   (runtime main-menu backdrop)
  brand/installer/welcome.bmp             (NSIS welcome bitmap, 164x314)
  brand/installer/header.bmp              (NSIS header bitmap, 150x57)
"""

from __future__ import annotations

import math
import random
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
W, H = 1920, 1080
S = 2

INK_TOP = (4, 9, 18)
INK_MID = (10, 29, 44)
INK_HORIZON = (24, 58, 72)
EMBER_GLOW = (242, 184, 104)
TEAL = (46, 217, 200)
SHARD_LIGHT = (106, 241, 223)
GOLD = (255, 200, 87)
BONE = (244, 239, 228)


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def p(points):
    return [(x * S, y * S) for x, y in points]


def ring_segment(cx, cy, r_out, r_in, a0, a1, steps=14):
    pts = []
    for i in range(steps + 1):
        a = a0 + (a1 - a0) * i / steps
        pts.append((cx + r_out * math.cos(a), cy + r_out * math.sin(a)))
    for i in range(steps, -1, -1):
        a = a0 + (a1 - a0) * i / steps
        pts.append((cx + r_in * math.cos(a), cy + r_in * math.sin(a)))
    return pts


def blurred_layer(layer, radius):
    return layer.filter(ImageFilter.GaussianBlur(radius * S))


def generate():
    rng = random.Random(1818)
    w, h = W * S, H * S

    # Sky gradient with warm horizon and a cool upper-left wash.
    y = np.linspace(0.0, 1.0, h, dtype=np.float32)[:, None]
    stops = [
        (0.00, INK_TOP),
        (0.28, (6, 18, 30)),
        (0.52, INK_MID),
        (0.66, INK_HORIZON),
        (0.735, (76, 63, 55)),
        (0.78, (16, 34, 43)),
        (1.00, (3, 7, 12)),
    ]
    cols = np.zeros((h, 3), dtype=np.float32)
    for i in range(len(stops) - 1):
        y0, c0 = stops[i]
        y1, c1 = stops[i + 1]
        mask = (y[:, 0] >= y0) & (y[:, 0] <= y1)
        t = np.clip((y[mask, 0] - y0) / max(1e-6, y1 - y0), 0, 1)[:, None]
        cols[mask] = np.array(c0, dtype=np.float32) * (1 - t) + np.array(c1, dtype=np.float32) * t
    xs = np.linspace(0.0, 1.0, w, dtype=np.float32)[None, :]
    # Horizontal hue drift: slightly cooler on the left, warmer on the right horizon.
    warmth = np.exp(-((xs - 0.66) / 0.30) ** 2) * np.exp(-((y - 0.71) / 0.16) ** 2)
    cool = np.exp(-((xs - 0.22) / 0.35) ** 2) * np.exp(-((y - 0.35) / 0.35) ** 2)
    arr = cols[:, None, :] + warmth[:, :, None] * np.array([120, 71, 28], dtype=np.float32)
    arr += cool[:, :, None] * np.array([6, 28, 34], dtype=np.float32)
    arr = np.clip(arr, 0, 255).astype(np.uint8)
    base = Image.fromarray(arr, "RGB").convert("RGBA")

    # Warm glow behind the fracture and horizon.
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse(p([(760, 130), (1700, 800)]), fill=(*EMBER_GLOW, 70))
    gd.ellipse(p([(880, 380), (1460, 760)]), fill=(*GOLD, 58))
    gd.ellipse(p([(40, 20), (780, 660)]), fill=(*TEAL, 26))
    base = Image.alpha_composite(base, blurred_layer(glow, 130))

    # Stars.
    stars = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    sd = ImageDraw.Draw(stars)
    for _ in range(230):
        x = rng.uniform(0, W)
        yy = rng.uniform(0, 560) ** 1.12
        r = rng.choice([0.5, 0.6, 0.7, 1.0, 1.3])
        alpha = rng.randint(40, 140)
        col = rng.choice([BONE, (190, 228, 235), (255, 223, 174)])
        sd.ellipse([(x - r) * S, (yy - r) * S, (x + r) * S, (yy + r) * S], fill=(*col, alpha))
    base = Image.alpha_composite(base, stars)

    # Shattered halo: teal on the left, ember on the right, gold seam at the break.
    halo = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    hd = ImageDraw.Draw(halo)
    cx, cy, ro, ri = 1210, 352, 286, 250
    segments = [
        (math.radians(100), math.radians(151), 6, (*TEAL, 58)),
        (math.radians(157), math.radians(201), 2, (*SHARD_LIGHT, 46)),
        (math.radians(207), math.radians(246), 8, (*TEAL, 42)),
        (math.radians(-64), math.radians(-22), 3, (*GOLD, 64)),
        (math.radians(-17), math.radians(30), 1, (*EMBER_GLOW, 56)),
        (math.radians(36), math.radians(72), 5, (*GOLD, 46)),
    ]
    for a0, a1, gap, col in segments:
        hd.polygon(p(ring_segment(cx, cy, ro + gap, ri + gap, a0, a1)), fill=col)
    # Bright inner rim strokes.
    for a0, a1, col in [
        (math.radians(101), math.radians(151), (*SHARD_LIGHT, 120)),
        (math.radians(157), math.radians(201), (*SHARD_LIGHT, 90)),
        (math.radians(208), math.radians(246), (*TEAL, 90)),
        (math.radians(-63), math.radians(-22), (*GOLD, 130)),
        (math.radians(-17), math.radians(30), (*GOLD, 110)),
        (math.radians(37), math.radians(72), (*EMBER_GLOW, 100)),
    ]:
        pts = []
        for i in range(24):
            a = a0 + (a1 - a0) * i / 23
            pts.append((cx + (ri - 6) * math.cos(a), cy + (ri - 6) * math.sin(a)))
        hd.line(p(pts), fill=col, width=max(1, int(2.2 * S)))
    base = Image.alpha_composite(base, blurred_layer(halo, 1.2))

    # Floating shards scattered around the halo.
    shards = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    shd = ImageDraw.Draw(shards)
    for i in range(30):
        ang = rng.uniform(0, math.tau)
        dist = rng.uniform(300, 500)
        x = cx + math.cos(ang) * dist
        yy = cy + math.sin(ang) * dist * 0.62
        if not (0 < x < W and 20 < yy < 650):
            continue
        size = rng.uniform(8, 30)
        rot = rng.uniform(0, math.tau)
        pts = []
        for k in range(4):
            a = rot + k * math.tau / 4
            rr = size * (1.7 if k % 2 == 0 else 0.6)
            pts.append((x + math.cos(a) * rr, yy + math.sin(a) * rr * 0.75))
        col = (*TEAL, rng.randint(24, 70)) if x < cx else (*GOLD, rng.randint(24, 76))
        shd.polygon(p(pts), fill=col)
        shd.line(p([pts[0], pts[1], pts[2]]), fill=(*BONE, rng.randint(35, 80)), width=S)
    base = Image.alpha_composite(base, blurred_layer(shards, 1.6))

    # Distant mountain layers.
    def ridge(base_y, amp, color, alpha, n=14, seed=0):
        r2 = random.Random(seed)
        layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        d = ImageDraw.Draw(layer)
        pts = [(-10, H + 10)]
        x = -20.0
        while x < W + 60:
            step = rng.uniform(70, 170) if n else 100
            peak = base_y - r2.uniform(0.35, 1.0) * amp
            pts.append((x, base_y))
            pts.append((x + step * 0.45, peak))
            pts.append((x + step, base_y + r2.uniform(-8, 14)))
            x += step
        pts += [(W + 10, H + 10)]
        d.polygon(p(pts), fill=(*color, alpha))
        return layer

    for args in [
        (722, 150, (28, 56, 66), 185, 14, 11),
        (748, 125, (15, 35, 45), 235, 12, 23),
        (790, 105, (8, 21, 30), 255, 10, 37),
    ]:
        base = Image.alpha_composite(base, ridge(*args))

    # Valley water / mist floor.
    floor = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    fd = ImageDraw.Draw(floor)
    fd.rectangle(p([(0, 770), (W, H)]), fill=(5, 15, 23, 255))
    fd.ellipse(p([(720, 700), (1680, 850)]), fill=(*EMBER_GLOW, 50))
    fd.ellipse(p([(320, 735), (1120, 870)]), fill=(*TEAL, 34))
    base = Image.alpha_composite(base, blurred_layer(floor, 35))

    # Reflection streak below the fracture.
    refl = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    rd = ImageDraw.Draw(refl)
    for i in range(18):
        frac = i / 17
        y0 = 800 + frac * 230
        half = (1 - frac * 0.55) * (90 + 16 * math.sin(i * 1.7))
        xoff = 14 * math.sin(i * 0.8)
        col = (*GOLD, int(34 * (1 - frac * 0.7))) if i % 2 else (*TEAL, int(24 * (1 - frac * 0.6)))
        rd.rectangle(p([(1210 - half + xoff, y0), (1210 + half * 0.75 + xoff, y0 + 5)]), fill=col)
    base = Image.alpha_composite(base, blurred_layer(refl, 7))

    # The Broken Span: two half-bridges with a gap in the center.
    bridge = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    bd = ImageDraw.Draw(bridge)
    bridge_dark = (4, 12, 20, 255)
    bridge_mid = (11, 26, 36, 255)

    def tower(x, top, bottom, width, side):
        bd.polygon(p([(x - width / 2, bottom), (x - width * 0.32, top), (x - width * 0.2, top - 28),
                      (x, top - 54), (x + width * 0.2, top - 28), (x + width * 0.32, top),
                      (x + width / 2, bottom)]), fill=bridge_dark)
        # top edge accent
        bd.line(p([(x - width * 0.32, top), (x, top - 54), (x + width * 0.32, top)]),
                fill=(*GOLD, 85), width=max(2, int(2 * S)))
        # windows
        for k in range(3):
            wy = top + 58 + k * 54
            if wy < bottom - 20:
                bd.rectangle(p([(x - 3, wy), (x + 3, wy + 16)]), fill=(*GOLD, 120 if side == "L" else 88))
        # glow on lantern
        bd.ellipse(p([(x - 16, top + 6), (x + 16, top + 38)]), fill=(*GOLD, 38))

    # Decks: left ends in broken fingers, right mirrors.
    bd.polygon(p([(-20, 632), (610, 644), (652, 666), (618, 686), (552, 682), (510, 698), (-20, 690)]), fill=bridge_mid)
    bd.polygon(p([(1940, 630), (1320, 646), (1282, 664), (1310, 684), (1372, 680), (1420, 696), (1940, 690)]), fill=bridge_mid)
    bd.line(p([(-20, 632), (610, 644)]), fill=(*GOLD, 105), width=max(2, int(2.2 * S)))
    bd.line(p([(1940, 630), (1320, 646)]), fill=(*GOLD, 115), width=max(2, int(2.2 * S)))
    # Stone piers under the decks.
    for x0, wdt in [(90, 76), (330, 92), (540, 64), (1410, 66), (1600, 94), (1830, 78)]:
        bd.polygon(p([(x0, 680), (x0 + wdt * 0.22, 846), (x0 + wdt * 0.78, 846), (x0 + wdt, 680)]), fill=bridge_dark)
        bd.line(p([(x0 + wdt * 0.22, 846), (x0 + wdt * 0.78, 846)]), fill=(*TEAL, 45), width=S)
    # Hanging rubble and snapped cables around the gap.
    gap_pieces = [
        [(628, 668), (676, 690), (660, 738), (642, 706)],
        [(1218, 664), (1276, 684), (1258, 712), (1232, 700)],
        [(710, 652), (742, 666), (730, 692), (716, 674)],
        [(1138, 650), (1182, 660), (1160, 682), (1148, 668)],
        [(860, 590), (900, 604), (880, 624)],
        [(1008, 618), (1040, 596), (1028, 634)],
    ]
    for piece in gap_pieces:
        bd.polygon(p(piece), fill=bridge_dark)
        bd.line(p([piece[0], piece[1]]), fill=(*GOLD, 55), width=S)
    for x0, y0, x1, y1 in [(604, 652, 650, 760), (608, 654, 586, 722), (1272, 654, 1226, 772), (1268, 652, 1298, 730),
                           (846, 592, 812, 702), (1008, 620, 1046, 690)]:
        bd.line(p([(x0, y0), (x1, y1)]), fill=(*BONE, 42), width=S)

    tower(222, 470, 842, 78, "L")
    tower(1690, 484, 842, 82, "R")
    # Short secondary spire.
    tower(478, 560, 838, 48, "L")
    bridge = blurred_layer(bridge, 0.6)
    base = Image.alpha_composite(base, bridge)

    # Foreground cliffs and crystal growths.
    fg = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    fgd = ImageDraw.Draw(fg)
    fgd.polygon(p([(-30, 700), (90, 690), (210, 760), (330, 800), (420, 880), (500, 960), (530, 1100), (-30, 1100)]),
                fill=(2, 6, 11, 255))
    fgd.polygon(p([(1950, 700), (1840, 700), (1720, 780), (1620, 830), (1530, 900), (1470, 980), (1430, 1100), (1950, 1100)]),
                fill=(2, 6, 11, 255))
    fgd.polygon(p([(-30, 900), (270, 860), (600, 930), (920, 995), (1250, 985), (1580, 930), (1950, 900), (1950, 1100), (-30, 1100)]),
                fill=(2, 6, 11, 255))
    # Teal shard cluster on the left cliff.
    for pts, col in [
        ([(96, 684), (132, 566), (162, 690), (130, 730)], (*TEAL, 200)),
        ([(42, 706), (64, 632), (82, 712)], (*SHARD_LIGHT, 155)),
        ([(156, 700), (184, 610), (206, 712)], (*TEAL, 150)),
        ([(186, 700), (210, 660), (226, 712)], (*SHARD_LIGHT, 110)),
    ]:
        fgd.polygon(p(pts), fill=col)
        fgd.line(p([pts[0], pts[1]]), fill=(*BONE, 120), width=S)
    # Ember shard cluster on the right cliff.
    for pts, col in [
        ([(1810, 694), (1772, 568), (1738, 700), (1770, 742)], (*GOLD, 205)),
        ([(1856, 704), (1832, 628), (1808, 716)], (*EMBER_GLOW, 160)),
        ([(1728, 702), (1702, 642), (1682, 720)], (*GOLD, 145)),
        ([(1900, 696), (1870, 644), (1852, 712)], (*GOLD, 120)),
    ]:
        fgd.polygon(p(pts), fill=col)
        fgd.line(p([pts[0], pts[1]]), fill=(*BONE, 110), width=S)
    base = Image.alpha_composite(base, fg)

    # Lanterns and drifting motes.
    motes = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    md = ImageDraw.Draw(motes)
    for _ in range(120):
        x = rng.uniform(0, W)
        yy = rng.uniform(320, H - 20)
        if 500 < x < 1420 and 250 < yy < 900 and rng.random() < 0.72:
            continue
        r = rng.uniform(0.8, 2.6)
        col = GOLD if rng.random() < 0.55 else SHARD_LIGHT
        alpha = rng.randint(70, 190)
        md.ellipse([(x - r) * S, (yy - r) * S, (x + r) * S, (yy + r) * S], fill=(*col, alpha))
    base = Image.alpha_composite(base, motes)
    glow_motes = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    gmd = ImageDraw.Draw(glow_motes)
    for x, yy, r, col in [(120, 640, 26, GOLD), (1820, 640, 26, GOLD), (163, 592, 18, TEAL), (1768, 594, 18, GOLD),
                          (560, 760, 12, GOLD), (1390, 760, 12, GOLD), (970, 700, 9, GOLD), (1060, 676, 9, SHARD_LIGHT)]:
        gmd.ellipse([(x - r) * S, (yy - r) * S, (x + r) * S, (yy + r) * S], fill=(*col, 75))
    base = Image.alpha_composite(base, blurred_layer(glow_motes, 16))

    # Soft horizontal mist.
    mist = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    md2 = ImageDraw.Draw(mist)
    md2.ellipse(p([(120, 690), (1880, 840)]), fill=(*EMBER_GLOW, 26))
    md2.ellipse(p([(300, 720), (1650, 880)]), fill=(*TEAL, 22))
    base = Image.alpha_composite(base, blurred_layer(mist, 50))

    # Vignette + readability darkening for the menu UI (keeps the center calm).
    vign = Image.new("L", (w, h), 0)
    vd = ImageDraw.Draw(vign)
    vd.ellipse(p([(-220, -180), (2140, 1340)]), fill=255)
    vign = vign.filter(ImageFilter.GaussianBlur(180 * S))
    dark = Image.new("RGBA", (w, h), (2, 6, 11, 255))
    dark.putalpha(Image.eval(vign, lambda v: int((255 - v) * 0.50)))
    base = Image.alpha_composite(base, dark)

    read = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    rd2 = ImageDraw.Draw(read)
    # soft center-left readability veil (menu widgets sit across the middle)
    for i in range(10):
        a = int(6 + i * 2.5)
        rd2.rectangle(p([(340 + i * 10, 0), (W - 220 - i * 10, H)]), fill=(2, 8, 14, a))
    # darken bottom band for crisp text
    for i in range(50):
        yy = 820 + i * 5.2
        rd2.rectangle(p([(0, yy), (W, yy + 6)]), fill=(2, 7, 12, int(1.4 * i)))
    base = Image.alpha_composite(base, read)

    out = base.convert("RGB").resize((W, H), Image.Resampling.LANCZOS)
    # Fine grain.
    px = np.asarray(out, dtype=np.float32)
    grain = np.random.default_rng(918).normal(0.0, 2.2, (H, W, 1)).astype(np.float32)
    px = np.clip(px + grain, 0, 255).astype(np.uint8)
    out = Image.fromarray(px, "RGB")

    bg_dir = ROOT / "brand/backgrounds"
    inst_dir = ROOT / "brand/installer"
    bg_dir.mkdir(parents=True, exist_ok=True)
    inst_dir.mkdir(parents=True, exist_ok=True)
    master = bg_dir / "amalgam-menu-1920x1080.png"
    out.save(master, optimize=True)
    runtime = ROOT / "assets/voxygen/background/bg_main.jpg"
    out.save(runtime, "JPEG", quality=92, optimize=True, progressive=True)

    # Installer welcome bitmap: portrait crop with a legibility panel.
    welcome = out.resize((int(W * (314 / H)), 314), Image.Resampling.LANCZOS).crop((180, 0, 180 + 164, 314))
    panel = Image.new("RGBA", (164, 314), (4, 10, 18, 150))
    welcome = Image.alpha_composite(welcome.convert("RGBA"), panel).convert("RGB")
    welcome.save(inst_dir / "welcome.bmp", "BMP")

    # Installer header bitmap: crop of the halo/bridge area.
    header = out.crop((1040, 80, 1040 + 450, 80 + 171)).resize((150, 57), Image.Resampling.LANCZOS)
    header.save(inst_dir / "header.bmp", "BMP")

    print(f"wrote {master.relative_to(ROOT)} ({master.stat().st_size} bytes)")
    print(f"wrote {runtime.relative_to(ROOT)} ({runtime.stat().st_size} bytes)")
    print(f"wrote {(inst_dir / 'welcome.bmp').relative_to(ROOT)} and header.bmp")


if __name__ == "__main__":
    generate()
