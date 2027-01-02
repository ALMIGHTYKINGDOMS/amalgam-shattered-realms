#!/usr/bin/env python3
"""Generate the dim amber-and-teal background art for the social page.

Writes one 1280x720 PNG to assets/voxygen/background/pages/social.png.
The art is drawn dark on purpose so bone text stays readable on top, and
matches the style of the other new page backgrounds (settings, keybinds,
inventory, map, quests).

Use --preview to write a brighter copy to a temporary folder for review.
"""

from __future__ import annotations

import argparse
import math
import os
import random

from PIL import Image, ImageDraw, ImageFilter

WIDTH = 1280
HEIGHT = 720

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


def person(draw: ImageDraw.ImageDraw, cx: int, cy: int, r: int, col, ring=None):
    """A stylised person: head circle and shoulders arc."""
    draw.ellipse((cx - r, cy - r * 2, cx + r, cy), outline=col, width=3)
    draw.arc((cx - r * 2, cy, cx + r * 2, cy + r * 4), 200, 340, fill=col, width=3)
    if ring is not None:
        draw.ellipse((cx - r - 6, cy - r * 2 - 6, cx + r + 6, cy + 6), outline=ring, width=2)


def speak_mark(draw: ImageDraw.ImageDraw, cx: int, cy: int, col, r: int = 26):
    """A speaking indicator: three arcs like sound waves."""
    for i in range(3):
        rr = r + i * 14
        draw.arc((cx - rr, cy - rr, cx + rr, cy + rr), 300, 420, fill=col, width=3)


def chat_bubble(draw: ImageDraw.ImageDraw, x: int, y: int, w: int, h: int, col, lines: int = 2):
    draw.rounded_rectangle((x, y, x + w, y + h), radius=12, outline=col, width=3)
    draw.polygon([(x + 18, y + h), (x + 34, y + h), (x + 20, y + h + 16)], outline=col, width=3)
    for i in range(lines):
        ly = y + 18 + i * 16
        draw.line((x + 18, ly, x + w - 22 - i * 26, ly), fill=col, width=2)


def draw_social(draw: ImageDraw.ImageDraw, rng: random.Random):
    # Party group on the left: three people linked by a ring and lines.
    cx, cy = 330, 320
    draw.ellipse((cx - 230, cy - 190, cx + 230, cy + 210), outline=AMBER_DIM, width=2)
    draw.ellipse((cx - 170, cy - 140, cx + 170, cy + 160), outline=TEAL_DIM, width=2)
    members = [(cx, cy - 70, 30, TEAL, "mid"), (cx - 140, cy + 50, 24, AMBER, "left"),
               (cx + 140, cy + 50, 24, AMBER_DIM, "right")]
    for mx, my, r, col, _ in members:
        draw.line((cx, cy - 70, mx, my), fill=TEAL_DIM if col != TEAL_DIM else AMBER_DIM, width=2)
        person(draw, mx, my, r, col, ring=TEAL if col == TEAL else None)
    speak_mark(draw, cx + 46, cy - 104, TEAL, 22)

    # Chat bubbles on the right: world, party, friends.
    chat_bubble(draw, 720, 130, 230, 72, AMBER, 3)
    chat_bubble(draw, 820, 250, 250, 84, TEAL, 3)
    chat_bubble(draw, 680, 400, 280, 92, AMBER_DIM, 4)
    chat_bubble(draw, 900, 500, 190, 66, TEAL_DIM, 2)
    # Small reply tail and typing dots.
    for i in range(3):
        draw.ellipse((1010 + i * 18, 590, 1022 + i * 18, 602), fill=TEAL_DIM)
    # Ping marker: a diamond with a distance ring.
    px, py = 600, 560
    draw.polygon([(px, py - 26), (px + 22, py), (px, py + 26), (px - 22, py)], outline=AMBER, width=3)
    draw.ellipse((px - 46, py - 46, px + 46, py + 46), outline=TEAL_DIM, width=2)
    draw.line((px, py - 52, px, py - 26), fill=AMBER_DIM, width=2)

    # Faint network lattice and dust.
    for i in range(10):
        x = rng.randint(80, 1200)
        y = rng.randint(60, 660)
        x2 = min(WIDTH - 60, max(60, x + rng.randint(-120, 120)))
        y2 = min(HEIGHT - 60, max(60, y + rng.randint(-90, 90)))
        draw.line((x, y, x2, y2), fill=(14, 40, 52), width=1)
        draw.ellipse((x - 3, y - 3, x + 3, y + 3), fill=(20, 62, 70))
    for i in range(40):
        x = rng.randint(80, 1200)
        y = rng.randint(60, 660)
        draw.point((x, y), fill=BONE)
    # Header/footer accent lines.
    draw.line((120, 88, 560, 88), fill=AMBER_DIM, width=2)
    draw.line((120, 102, 380, 102), fill=TEAL_DIM, width=2)
    draw.line((700, 650, 1160, 650), fill=TEAL_DIM, width=2)


def build(preview: bool = False) -> Image.Image:
    rng = random.Random("amalgam-page-social")
    img = base_gradient((10, 24, 35), (5, 13, 22))
    layer = Image.new("RGB", (WIDTH, HEIGHT), (0, 0, 0))
    draw = ImageDraw.Draw(layer)
    draw_social(draw, rng)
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
    img = build(preview=args.preview)
    path = os.path.join(args.out, "social.png")
    img.save(path, format="PNG", optimize=True)
    mean = sum(img.convert("L").getdata()) / (WIDTH * HEIGHT)
    print(f"wrote {path} {img.size[0]}x{img.size[1]} mean={mean:.1f}")


if __name__ == "__main__":
    main()
