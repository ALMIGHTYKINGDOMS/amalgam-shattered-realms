#!/usr/bin/env python3
"""Generate one original plant texture for each sky island look.

Each texture is unique in palette and leaf shape so no island shares a plant
texture with another island.
"""

from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets" / "voxygen" / "texture" / "sky_islands"

PLANTS = {
    "aerie_verde": ((44, 98, 52), (142, 210, 104), (232, 220, 120), "reed"),
    "glass_crown": ((72, 112, 148), (196, 232, 255), (255, 255, 255), "crystal"),
    "stormspire": ((54, 74, 96), (150, 188, 228), (232, 244, 255), "thistle"),
    "cinderfloat": ((92, 48, 34), (214, 118, 56), (255, 204, 96), "root"),
    "duskhollow": ((54, 60, 92), (132, 148, 204), (206, 224, 255), "cap"),
    "sunspire": ((102, 84, 58), (238, 200, 92), (255, 244, 180), "petal"),
}


def draw_plant(name: str, colors) -> Image.Image:
    dark, mid, light, shape = colors
    img = Image.new("RGBA", (32, 48), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    cx = 16
    # stem
    d.line([(cx, 46), (cx, 24)], fill=dark + (255,), width=3)
    if shape == "reed":
        for i in range(4):
            x = cx + (i - 1) * 4
            d.line([(x, 28 + i * 2), (x - 4, 10 + i * 3)], fill=mid + (255,), width=2)
            d.ellipse([x - 4, 6 + i * 3, x, 11 + i * 3], fill=light + (255,))
    elif shape == "crystal":
        d.polygon([(cx - 7, 30), (cx, 8), (cx + 7, 30)], fill=mid + (255,))
        d.polygon([(cx - 3, 28), (cx, 13), (cx + 3, 28)], fill=light + (255,))
    elif shape == "thistle":
        d.ellipse([cx - 8, 12, cx + 8, 30], fill=mid + (255,))
        for a in range(8):
            d.line([(cx, 14), (cx - 8 + a * 2, 3 + (a % 3) * 2)], fill=light + (255,), width=1)
    elif shape == "root":
        d.polygon([(cx - 6, 40), (cx, 18), (cx + 6, 40)], fill=mid + (255,))
        d.line([(cx - 8, 39), (cx - 12, 44)], fill=light + (255,), width=2)
        d.line([(cx + 8, 39), (cx + 12, 44)], fill=light + (255,), width=2)
    elif shape == "cap":
        d.pieslice([cx - 11, 8, cx + 11, 34], 180, 360, fill=mid + (255,))
        d.rectangle([cx - 3, 21, cx + 3, 42], fill=light + (255,))
        d.ellipse([cx - 6, 16, cx - 2, 20], fill=light + (255,))
        d.ellipse([cx + 2, 13, cx + 6, 17], fill=light + (255,))
    else:  # petal
        for a in range(6):
            px = cx + int(8 * __import__("math").cos(a * 3.14159 / 3))
            py = 20 + int(8 * __import__("math").sin(a * 3.14159 / 3))
            d.ellipse([px - 4, py - 4, px + 4, py + 4], fill=mid + (255,))
        d.ellipse([cx - 4, 16, cx + 4, 24], fill=light + (255,))
    return img


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for island, colors in PLANTS.items():
        img = draw_plant(island, colors)
        img.save(OUT / f"{island}_plant.png")
    print(f"wrote {len(PLANTS)} island plant textures")


if __name__ == "__main__":
    main()
