#!/usr/bin/env python3
"""Generate original face textures for every sky and cave block.

Writes top and side albedo, normal and roughness PNGs (64x64) for each block in
common::sky_caves::SKY_BLOCK_ART:

    assets/voxygen/texture/sky_caves/<id>_{top,side}_{albedo,normal,roughness}.png

Each theme has its own pattern family (moss, crystal, fungal, ice, lava, abyss)
and each block has its own colour ramp and seed.

Run from the repository root:
    python scripts/generate_sky_cave_block_art.py
"""

from __future__ import annotations

import hashlib
import math
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets" / "voxygen" / "texture" / "sky_caves"
SIZE = 64

# block id -> (theme family, base colour, highlight colour, dark colour)
BLOCKS = {
    "moss_stone": ("moss", (72, 104, 62), (142, 210, 104), (38, 58, 34)),
    "crystal_stone": ("crystal", (96, 108, 160), (196, 232, 255), (44, 50, 86)),
    "fungal_stone": ("fungal", (58, 70, 82), (112, 240, 216), (28, 34, 44)),
    "ice_stone": ("ice", (150, 188, 218), (230, 246, 255), (84, 118, 152)),
    "lava_stone": ("lava", (58, 40, 36), (255, 128, 42), (26, 16, 14)),
    "abyss_stone": ("abyss", (24, 26, 40), (120, 104, 224), (10, 10, 20)),
    "moss_light": ("light", (168, 232, 132), (232, 255, 210), (84, 140, 72)),
    "crystal_light": ("light", (188, 224, 255), (255, 255, 255), (110, 160, 220)),
    "fungal_light": ("light", (112, 240, 216), (230, 255, 248), (40, 140, 128)),
    "ice_light": ("light", (176, 224, 255), (250, 255, 255), (100, 156, 208)),
    "lava_light": ("light", (255, 96, 24), (255, 230, 140), (150, 40, 10)),
    "abyss_light": ("light", (120, 104, 224), (220, 210, 255), (52, 44, 120)),
    "moss_ore": ("ore", (118, 150, 92), (72, 54, 40), (60, 84, 48)),
    "crystal_ore": ("ore", (158, 132, 216), (246, 236, 255), (76, 58, 120)),
    "fungal_ore": ("ore", (98, 142, 130), (210, 180, 120), (46, 78, 70)),
    "ice_ore": ("ore", (206, 236, 250), (130, 210, 255), (112, 158, 196)),
    "lava_ore": ("ore", (158, 74, 48), (255, 190, 90), (80, 30, 18)),
    "abyss_ore": ("ore", (52, 44, 88), (150, 190, 255), (24, 20, 44)),
    "crystal_cluster": ("prop_crystal", (188, 224, 255), (255, 255, 255), (96, 140, 210)),
    "mushroom_shelf": ("prop_fungal", (112, 240, 216), (240, 255, 250), (38, 132, 120)),
    "ice_spike": ("prop_ice", (196, 232, 252), (255, 255, 255), (108, 158, 204)),
    "lava_crust": ("prop_lava", (88, 44, 30), (255, 120, 40), (30, 16, 12)),
    "hanging_moss": ("prop_moss", (88, 132, 70), (168, 220, 120), (40, 64, 34)),
    "abyss_pillar": ("prop_abyss", (40, 38, 64), (140, 124, 232), (14, 12, 28)),
    "sky_stone": ("sky", (126, 122, 116), (206, 196, 172), (64, 60, 58)),
    "sky_ore": ("sky_ore", (148, 132, 96), (255, 224, 120), (70, 58, 40)),
    "mine_ore": ("mine_ore", (124, 126, 130), (230, 180, 100), (58, 56, 58)),
}


def hnoise(x: int, y: int, seed: int, scale: int = 8) -> float:
    v = math.sin((x / scale + seed * 0.013) * 1.7) * math.cos((y / scale - seed * 0.017) * 1.3)
    v += 0.5 * math.sin((x + y) / (scale * 0.55) + seed)
    return 0.5 + 0.25 * v


def mix(a, b, t):
    t = max(0.0, min(1.0, t))
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def shade_pattern(fam: str, x: int, y: int, seed: int, face: str) -> float:
    n = hnoise(x, y, seed)
    u, v = x / SIZE, y / SIZE
    if fam == "moss":
        return n * 0.6 + (0.4 if math.sin((x * 0.7 + y * 0.3) + seed) > 0.6 else 0.0)
    if fam == "crystal":
        facets = abs(math.sin((u * 6 + v * 3) * math.pi + seed * 0.1))
        return 0.25 + 0.55 * facets + 0.2 * n
    if fam == "fungal":
        spots = math.sin(u * 22) * math.cos(v * 22)
        return n * 0.5 + (0.5 if spots > 0.45 else 0.0)
    if fam == "ice":
        streaks = math.sin((v * 10 + u * 2 + seed * 0.01) * math.pi)
        return 0.35 + 0.35 * streaks + 0.3 * n
    if fam == "lava":
        crack = abs(math.sin((u * 5 + v * 5 + seed * 0.03) * math.pi))
        return 0.2 + (0.8 if crack < 0.16 else 0.15) + 0.15 * n
    if fam == "abyss":
        veins = abs(math.sin((u * 8 - v * 4) * math.pi + seed * 0.05))
        return 0.18 + (0.6 if veins < 0.2 else 0.12) + 0.2 * n
    if fam.startswith("prop_crystal") or fam == "light":
        core = abs(math.sin((u + v) * 5 * math.pi + seed * 0.1))
        return 0.45 + 0.45 * core + 0.1 * n
    if fam == "prop_fungal":
        return 0.4 + 0.45 * abs(math.sin(u * 12 + seed)) * abs(math.cos(v * 8))
    if fam == "prop_ice":
        return 0.5 + 0.4 * abs(math.sin((u * 4 + seed * 0.1) * math.pi))
    if fam == "prop_lava":
        return 0.25 + 0.6 * abs(math.sin((u * 3 + v * 2) * math.pi))
    if fam == "prop_moss":
        strands = abs(math.sin(u * 26 + seed))
        return 0.3 + 0.5 * strands + 0.2 * n
    if fam == "prop_abyss":
        return 0.3 + 0.5 * abs(math.sin((v * 3 + seed * 0.1) * math.pi)) + 0.2 * n
    if fam in ("ore", "sky_ore", "mine_ore"):
        vein = abs(math.sin((u * 5 + v * 7 + seed * 0.07) * math.pi))
        return 0.25 + (0.75 if vein < 0.14 else 0.18 * n)
    # sky stone
    return 0.35 + 0.35 * n


def make_maps(block_id: str, fam: str, base, hi, dark, face: str):
    seed = int.from_bytes(hashlib.md5(f"{block_id}:{face}".encode()).digest()[:4], "little")
    albedo = Image.new("RGB", (SIZE, SIZE))
    normal = Image.new("RGB", (SIZE, SIZE))
    rough = Image.new("L", (SIZE, SIZE))
    heights = [[shade_pattern(fam, x, y, seed, face) for y in range(SIZE)] for x in range(SIZE)]
    ap, np_, rp = albedo.load(), normal.load(), rough.load()
    for y in range(SIZE):
        for x in range(SIZE):
            h = heights[x][y]
            hi_weight = 0.75 if fam in ("light", "prop_crystal", "prop_fungal", "prop_ice", "prop_lava") else 0.45
            col = mix(dark, base, min(1.0, h * 1.4))
            col = mix(col, hi, max(0.0, (h - 0.55) * hi_weight * 2.2))
            dither = ((x * 73 + y * 151 + seed) % 19) - 9
            ap[x, y] = tuple(max(0, min(255, c + dither)) for c in col)
            # height derivative gives a simple normal map
            hx = h - heights[(x + 1) % SIZE][y]
            hy = h - heights[x][(y + 1) % SIZE]
            np_[x, y] = (
                int(max(0, min(255, 128 + hx * 420 + dither))),
                int(max(0, min(255, 128 + hy * 420 - dither))),
                int(max(0, min(255, 190 + h * 60 + dither))),
            )
            rp[x, y] = int(max(0, min(255, 225 - h * 130 + dither)))
    return albedo, normal, rough


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    count = 0
    for block_id, (fam, base, hi, dark) in BLOCKS.items():
        for face in ("top", "side"):
            albedo, normal, rough = make_maps(block_id, fam, base, hi, dark, face)
            albedo.save(OUT / f"{block_id}_{face}_albedo.png")
            normal.save(OUT / f"{block_id}_{face}_normal.png")
            rough.save(OUT / f"{block_id}_{face}_roughness.png")
            count += 3
    print(f"wrote {count} block face textures for {len(BLOCKS)} blocks")


if __name__ == "__main__":
    main()
