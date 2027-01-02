#!/usr/bin/env python3
"""Generate dimmed amber-and-teal page background art for Amalgam UI pages.

Writes five 1280x720 PNG files to assets/voxygen/background/pages/:
settings.png, keybinds.png, inventory.png, map.png, quests.png.

The art is drawn dark on purpose so bone text stays readable on top. Use
--preview to write brighter copies to a temporary folder for review.
"""

from __future__ import annotations

import argparse
import math
import os
import random

from PIL import Image, ImageDraw, ImageFilter

WIDTH = 1280
HEIGHT = 720

INK = (8, 19, 32)
INK_DEEP = (4, 10, 18)
AMBER = (242, 189, 105)
AMBER_DIM = (110, 82, 46)
TEAL = (46, 217, 199)
TEAL_DIM = (18, 78, 82)
BONE = (204, 199, 179)


def base_gradient(top: tuple[int, int, int], bottom: tuple[int, int, int]) -> Image.Image:
    img = Image.new("RGB", (WIDTH, HEIGHT))
    px = img.load()
    for y in range(HEIGHT):
        t = y / (HEIGHT - 1)
        # Ease so the middle stays darkest for text.
        t = t * t * (3 - 2 * t)
        col = tuple(int(top[i] * (1 - t) + bottom[i] * t) for i in range(3))
        for x in range(WIDTH):
            px[x, y] = col
    return img


def vignette(img: Image.Image, strength: float = 0.72) -> Image.Image:
    overlay = Image.new("L", (WIDTH, HEIGHT), 0)
    px = overlay.load()
    cx, cy = WIDTH / 2, HEIGHT / 2
    max_d = math.hypot(cx, cy)
    for y in range(0, HEIGHT, 2):
        for x in range(0, WIDTH, 2):
            d = math.hypot(x - cx, y - cy) / max_d
            v = int(max(0.0, (d - 0.35) / 0.65) ** 1.6 * 255 * strength)
            px[x, y] = v
            if x + 1 < WIDTH:
                px[x + 1, y] = v
            if y + 1 < HEIGHT:
                px[x, y + 1] = v
                if x + 1 < WIDTH:
                    px[x + 1, y + 1] = v
    dark = Image.new("RGB", (WIDTH, HEIGHT), INK_DEEP)
    return Image.composite(dark, img, overlay)


def glow_line(draw: ImageDraw.ImageDraw, points, color, width=2):
    for off in range(3, 0, -1):
        c = tuple(int(v * (0.35 / off)) for v in color)
        draw.line(points, fill=c, width=width + off * 2)
    draw.line(points, fill=color, width=width)


def draw_settings(draw: ImageDraw.ImageDraw, rng: random.Random):
    cx, cy = WIDTH - 210, HEIGHT // 2
    for r, col, w in ((250, TEAL_DIM, 2), (196, AMBER_DIM, 2), (140, TEAL_DIM, 2)):
        draw.ellipse((cx - r, cy - r, cx + r, cy + r), outline=col, width=w)
    for i in range(12):
        a = i * math.pi / 6
        x1 = cx + math.cos(a) * 150
        y1 = cy + math.sin(a) * 150
        x2 = cx + math.cos(a) * 246
        y2 = cy + math.sin(a) * 246
        draw.line((x1, y1, x2, y2), fill=AMBER_DIM, width=6)
    draw.ellipse((cx - 76, cy - 76, cx + 76, cy + 76), outline=TEAL, width=2)
    draw.ellipse((cx - 30, cy - 30, cx + 30, cy + 30), outline=AMBER, width=2)
    for i in range(5):
        y = 96 + i * 34
        w = 260 - i * 24
        draw.rounded_rectangle((70, y, 70 + w, y + 10), radius=5, fill=TEAL_DIM if i % 2 else AMBER_DIM)
    for i in range(22):
        x = rng.randint(810, 1240)
        y = rng.randint(40, 680)
        draw.point((x, y), fill=BONE)


def draw_keybinds(draw: ImageDraw.ImageDraw, rng: random.Random):
    rows, cols = 4, 7
    x0, y0 = 640, 250
    kw, kh, gap = 66, 58, 14
    for r in range(rows):
        for c in range(cols):
            x = x0 + c * (kw + gap) + (r % 2) * 24
            y = y0 + r * (kh + gap)
            if x + kw > WIDTH - 40:
                continue
            col = TEAL_DIM if (r + c) % 3 else AMBER_DIM
            draw.rounded_rectangle((x, y, x + kw, y + kh), radius=9, outline=col, width=2)
            draw.rounded_rectangle((x + 10, y + 10, x + 30, y + 22), radius=4, fill=col)
    # A highlighted key and keycap line.
    draw.rounded_rectangle((x0, y0, x0 + kw, y0 + kh), radius=9, outline=AMBER, width=2)
    draw.line((120, 120, 460, 120), fill=AMBER_DIM, width=2)
    draw.line((120, 132, 340, 132), fill=TEAL_DIM, width=2)
    for i in range(26):
        x = rng.randint(80, 520)
        y = rng.randint(480, 660)
        draw.line((x, y, x + rng.randint(8, 30), y), fill=TEAL_DIM, width=2)


def draw_inventory(draw: ImageDraw.ImageDraw, rng: random.Random):
    x0, y0, cell, gap = 760, 120, 54, 10
    for r in range(5):
        for c in range(8):
            x = x0 + c * (cell + gap)
            y = y0 + r * (cell + gap)
            col = AMBER_DIM if (r * 3 + c) % 4 == 0 else TEAL_DIM
            draw.rounded_rectangle((x, y, x + cell, y + cell), radius=6, outline=col, width=2)
            if rng.random() < 0.35:
                draw.rectangle((x + 14, y + 14, x + cell - 14, y + cell - 14), fill=col)
    draw.rounded_rectangle((90, 150, 640, 560), radius=18, outline=AMBER_DIM, width=3)
    draw.line((120, 560, 610, 560), fill=TEAL_DIM, width=2)
    draw.rounded_rectangle((90, 150, 640, 196), radius=18, fill=(14, 34, 44))
    for i in range(3):
        draw.line((130, 280 + i * 70, 590 - i * 60, 280 + i * 70), fill=TEAL_DIM, width=2)


def draw_map(draw: ImageDraw.ImageDraw, rng: random.Random):
    cx, cy = WIDTH // 2, HEIGHT // 2
    for ring in range(1, 6):
        pts = []
        radius = ring * 70
        for step in range(0, 361, 6):
            a = math.radians(step)
            wobble = math.sin(a * 3 + ring) * 16 + math.cos(a * 5 - ring) * 8
            r = radius + wobble + rng.randint(-4, 4)
            pts.append((cx + math.cos(a) * r, cy + math.sin(a) * r * 0.62))
        draw.line(pts, fill=TEAL_DIM if ring % 2 else AMBER_DIM, width=2)
    for i in range(6):
        a = i * math.pi / 3 + 0.3
        draw.line((cx, cy, cx + math.cos(a) * 420, cy + math.sin(a) * 260), fill=(16, 45, 58), width=1)
    # Compass star and markers.
    for a, col in ((0, AMBER), (math.pi / 2, TEAL), (math.pi, AMBER_DIM), (3 * math.pi / 2, TEAL_DIM)):
        draw.line((cx, cy, cx + math.cos(a) * 54, cy + math.sin(a) * 54), fill=col, width=3)
    for x, y, col in ((340, 200, AMBER), (940, 230, TEAL), (430, 520, TEAL), (880, 520, AMBER)):
        draw.ellipse((x - 7, y - 7, x + 7, y + 7), outline=col, width=2)
        draw.line((x, y - 16, x, y - 8), fill=col, width=2)


def draw_quests(draw: ImageDraw.ImageDraw, rng: random.Random):
    # Stylised open book with amber lines and a teal ribbon.
    draw.polygon([(180, 200), (630, 170), (630, 550), (180, 580)], outline=AMBER_DIM, width=3)
    draw.polygon([(650, 170), (1100, 200), (1100, 580), (650, 550)], outline=AMBER_DIM, width=3)
    for side, x in ((0, 230), (1, 700)):
        for i in range(5):
            y = 260 + i * 52
            draw.line((x, y, x + 320, y - 8), fill=TEAL_DIM, width=2)
    draw.line((640, 172, 640, 548), fill=AMBER, width=2)
    draw.polygon([(600, 170), (650, 170), (650, 610), (625, 580), (600, 610)], fill=(20, 86, 88), outline=TEAL, width=2)
    draw.ellipse((980, 90, 1180, 290), outline=AMBER_DIM, width=2)
    draw.ellipse((1040, 150, 1120, 230), outline=TEAL_DIM, width=2)
    for i in range(30):
        x = rng.randint(160, 1140)
        y = rng.randint(80, 660)
        draw.point((x, y), fill=BONE)


PAGES = {
    "settings": (draw_settings, (10, 24, 36), (5, 13, 22)),
    "keybinds": (draw_keybinds, (12, 22, 34), (6, 12, 20)),
    "inventory": (draw_inventory, (11, 23, 32), (5, 12, 19)),
    "map": (draw_map, (8, 22, 32), (4, 11, 18)),
    "quests": (draw_quests, (13, 23, 31), (6, 12, 19)),
}


def build(name: str, preview: bool = False) -> Image.Image:
    draw_fn, top, bottom = PAGES[name]
    rng = random.Random(f"amalgam-page-{name}")
    img = base_gradient(top, bottom)
    layer = Image.new("RGB", (WIDTH, HEIGHT), (0, 0, 0))
    layer_mask = Image.new("L", (WIDTH, HEIGHT), 0)
    draw = ImageDraw.Draw(layer)
    # Draw on black, then add with low strength so the art stays dim.
    draw_fn(draw, rng)
    layer_mask = layer.convert("L").point(lambda v: min(255, int(v * (1.7 if preview else 1.0))))
    img = Image.composite(layer, img, layer_mask.point(lambda v: min(255, int(v * 0.58))))
    img = img.filter(ImageFilter.GaussianBlur(radius=0.6))
    img = vignette(img, 0.78 if not preview else 0.35)
    if preview:
        img = img.point(lambda v: min(255, int(v * 1.9 + 12)))
    return img


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", default="assets/voxygen/background/pages")
    parser.add_argument("--preview", action="store_true")
    args = parser.parse_args()
    os.makedirs(args.out, exist_ok=True)
    for name in PAGES:
        img = build(name, preview=args.preview)
        path = os.path.join(args.out, f"{name}.png")
        img.save(path, format="PNG", optimize=True)
        print(f"wrote {path} {img.size[0]}x{img.size[1]}")


if __name__ == "__main__":
    main()
