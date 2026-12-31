"""Generate unique realistic overworld block textures for Amalgam.

Every base overworld block type gets its own 512x512 albedo map and its own
512x512 normal map. The normal map alpha channel stores the roughness value,
so each material uses two PNG files.

Textures are seeded from the material id, so a rerun gives the same result.
Output:
  assets/voxygen/texture/overworld/<id>_albedo.png
  assets/voxygen/texture/overworld/<id>_normal.png
  assets/voxygen/texture/overworld/manifest.ron
  docs/previews/overworld_textures_preview.png
  docs/previews/overworld_scene_preview.png

Run from the repository root:
    python scripts/generate_overworld_textures.py
    python scripts/generate_overworld_textures.py --textures
    python scripts/generate_overworld_textures.py --previews
"""

from __future__ import annotations

import argparse
import hashlib
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets" / "voxygen" / "texture" / "overworld"
PREVIEWS = ROOT / "docs" / "previews"
SIZE = 512
ATLAS_COLS = 8
ATLAS_ROWS = 8
MAX_MATERIALS = ATLAS_COLS * ATLAS_ROWS

# ---------------------------------------------------------------------------
# Material catalog. Order defines the atlas layer index used by the terrain
# shader (assets/voxygen/shaders/terrain-frag.glsl).
# name, style, palette, extra parameters
# ---------------------------------------------------------------------------
MATERIALS: list[dict] = [
    # --- Ground -----------------------------------------------------------
    {"id": "grass_top", "name": "Grass Top", "cat": "Ground", "style": "grass_top",
     "base": (92, 132, 58), "accent": (128, 164, 76), "normal_strength": 2.2},
    {"id": "grass_side", "name": "Grass Side", "cat": "Ground", "style": "grass_side",
     "base": (108, 82, 56), "accent": (88, 128, 54), "normal_strength": 2.6},
    {"id": "dirt", "name": "Dirt", "cat": "Ground", "style": "soil",
     "base": (112, 82, 56), "pebbles": 26, "detail": 0.55, "rough": 0.92},
    {"id": "coarse_dirt", "name": "Coarse Dirt", "cat": "Ground", "style": "soil",
     "base": (98, 72, 50), "pebbles": 60, "detail": 0.85, "rough": 0.94},
    {"id": "mud", "name": "Mud", "cat": "Ground", "style": "mud",
     "base": (72, 58, 44), "rough": 0.55},
    {"id": "clay", "name": "Clay", "cat": "Ground", "style": "clay",
     "base": (156, 134, 116), "rough": 0.72},
    {"id": "sand", "name": "Sand", "cat": "Ground", "style": "sand",
     "base": (208, 190, 142), "rough": 0.86},
    {"id": "sand_desert", "name": "Desert Sand", "cat": "Ground", "style": "sand",
     "base": (190, 144, 96), "rough": 0.86},
    {"id": "gravel", "name": "Gravel", "cat": "Ground", "style": "gravel",
     "base": (132, 128, 122), "rough": 0.88},
    {"id": "water_edge", "name": "Wet Shore", "cat": "Ground", "style": "water_edge",
     "base": (150, 140, 112), "rough": 0.42},
    {"id": "moss", "name": "Moss", "cat": "Ground", "style": "moss",
     "base": (72, 108, 48), "rough": 0.9},

    # --- Stone ------------------------------------------------------------
    {"id": "stone", "name": "Stone", "cat": "Stone", "style": "stone",
     "base": (128, 130, 134), "rough": 0.74, "pits": 0.6},
    {"id": "stone_dark", "name": "Dark Basalt", "cat": "Stone", "style": "stone",
     "base": (72, 72, 78), "rough": 0.62, "pits": 0.45, "cracks": 0.5},
    {"id": "stone_cold", "name": "Cold Stone", "cat": "Stone", "style": "stone",
     "base": (118, 138, 160), "rough": 0.68, "pits": 0.55, "strata": 0.35},
    {"id": "stone_warm", "name": "Warm Sandstone", "cat": "Stone", "style": "stone",
     "base": (170, 140, 106), "rough": 0.8, "pits": 0.4, "strata": 0.7},
    {"id": "stone_deep", "name": "Deep Slate", "cat": "Stone", "style": "stone",
     "base": (90, 94, 110), "rough": 0.66, "pits": 0.5, "cracks": 0.4, "strata": 0.5},
    {"id": "weak_rock", "name": "Cracked Rock", "cat": "Stone", "style": "stone",
     "base": (136, 126, 110), "rough": 0.82, "pits": 0.7, "cracks": 1.0},
    {"id": "glowing_rock", "name": "Glowing Rock", "cat": "Stone", "style": "glowing_rock",
     "base": (58, 56, 62), "accent": (255, 138, 46), "rough": 0.6},
    {"id": "granite", "name": "Granite", "cat": "Stone", "style": "granite",
     "base": (150, 142, 132), "rough": 0.7},
    {"id": "obsidian", "name": "Obsidian", "cat": "Stone", "style": "obsidian",
     "base": (30, 26, 40), "rough": 0.32},
    {"id": "cobble", "name": "Cobblestone", "cat": "Stone", "style": "cobble",
     "base": (124, 120, 112), "rough": 0.84},
    {"id": "stone_mossy", "name": "Mossy Stone", "cat": "Stone", "style": "stone_mossy",
     "base": (122, 124, 122), "accent": (74, 108, 48), "rough": 0.8},
    {"id": "stone_bricks", "name": "Stone Bricks", "cat": "Stone", "style": "stone_bricks",
     "base": (138, 136, 132), "rough": 0.82},
    {"id": "bricks", "name": "Chipped Bricks", "cat": "Stone", "style": "bricks",
     "base": (152, 82, 62), "rough": 0.84},
    {"id": "plaster", "name": "Plaster", "cat": "Stone", "style": "plaster",
     "base": (210, 200, 180), "rough": 0.78},
    {"id": "roof_tiles", "name": "Roof Tiles", "cat": "Stone", "style": "roof_tiles",
     "base": (138, 76, 62), "rough": 0.7},
    {"id": "thatch", "name": "Thatch", "cat": "Stone", "style": "thatch",
     "base": (176, 146, 86), "rough": 0.9},
    {"id": "straw", "name": "Straw", "cat": "Stone", "style": "straw",
     "base": (206, 178, 102), "rough": 0.9},
    {"id": "hay", "name": "Hay", "cat": "Stone", "style": "hay",
     "base": (192, 164, 88), "rough": 0.92},
    {"id": "wattle", "name": "Woven Wattle", "cat": "Stone", "style": "wattle",
     "base": (146, 112, 68), "rough": 0.88},

    # --- Snow, ice --------------------------------------------------------
    {"id": "snow", "name": "Snow", "cat": "Cold", "style": "snow",
     "base": (232, 238, 246), "rough": 0.55},
    {"id": "snow_packed", "name": "Packed Snow", "cat": "Cold", "style": "snow",
     "base": (214, 224, 236), "rough": 0.62, "packed": True},
    {"id": "ice", "name": "Ice", "cat": "Cold", "style": "ice",
     "base": (150, 192, 222), "rough": 0.2},

    # --- Logs (bark) ------------------------------------------------------
    {"id": "log_oak", "name": "Oak Log", "cat": "Wood", "style": "bark",
     "base": (96, 68, 42), "pattern": "furrow", "rough": 0.9},
    {"id": "log_pine", "name": "Pine Log", "cat": "Wood", "style": "bark",
     "base": (86, 58, 40), "pattern": "plates", "rough": 0.88},
    {"id": "log_birch", "name": "Birch Log", "cat": "Wood", "style": "bark",
     "base": (216, 206, 190), "pattern": "birch", "rough": 0.7},
    {"id": "log_palm", "name": "Palm Log", "cat": "Wood", "style": "bark",
     "base": (140, 112, 74), "pattern": "rings", "rough": 0.86},
    {"id": "log_acacia", "name": "Acacia Log", "cat": "Wood", "style": "bark",
     "base": (122, 98, 72), "pattern": "plates", "rough": 0.84},
    {"id": "log_redwood", "name": "Redwood Log", "cat": "Wood", "style": "bark",
     "base": (118, 62, 42), "pattern": "fibre", "rough": 0.88},
    {"id": "log_frostpine", "name": "Frostpine Log", "cat": "Wood", "style": "bark",
     "base": (104, 118, 132), "pattern": "furrow", "rough": 0.8},
    {"id": "log_dead", "name": "Dead Log", "cat": "Wood", "style": "bark",
     "base": (128, 120, 108), "pattern": "cracked", "rough": 0.92},

    # --- Planks -----------------------------------------------------------
    {"id": "planks_oak", "name": "Oak Planks", "cat": "Wood", "style": "planks",
     "base": (158, 118, 70), "boards": 6, "rough": 0.72},
    {"id": "planks_dark", "name": "Dark Planks", "cat": "Wood", "style": "planks",
     "base": (96, 64, 44), "boards": 7, "rough": 0.76},
    {"id": "planks_light", "name": "Light Planks", "cat": "Wood", "style": "planks",
     "base": (196, 166, 122), "boards": 5, "rough": 0.7},

    # --- Leaves -----------------------------------------------------------
    {"id": "leaves_oak", "name": "Oak Leaves", "cat": "Leaves", "style": "leaves",
     "base": (58, 108, 44), "accent": (94, 146, 62), "rough": 0.8},
    {"id": "leaves_pine", "name": "Pine Leaves", "cat": "Leaves", "style": "leaves",
     "base": (34, 82, 62), "accent": (64, 112, 76), "rough": 0.82},
    {"id": "leaves_palm", "name": "Palm Leaves", "cat": "Leaves", "style": "leaves",
     "base": (70, 136, 52), "accent": (110, 164, 68), "rough": 0.78},
    {"id": "leaves_cherry", "name": "Cherry Leaves", "cat": "Leaves", "style": "leaves",
     "base": (188, 112, 124), "accent": (224, 150, 158), "rough": 0.78},
    {"id": "leaves_autumn", "name": "Autumn Leaves", "cat": "Leaves", "style": "leaves",
     "base": (156, 92, 36), "accent": (206, 126, 46), "rough": 0.8},
    {"id": "leaves_frostpine", "name": "Frostpine Leaves", "cat": "Leaves", "style": "leaves",
     "base": (74, 104, 132), "accent": (128, 160, 190), "rough": 0.74},
    {"id": "leaves_mangrove", "name": "Mangrove Leaves", "cat": "Leaves", "style": "leaves",
     "base": (60, 92, 38), "accent": (92, 122, 54), "rough": 0.82},
    {"id": "glowing_mushroom", "name": "Glowing Mushroom", "cat": "Leaves", "style": "mushroom",
     "base": (44, 54, 62), "accent": (88, 222, 210), "rough": 0.6},

    # --- Ores -------------------------------------------------------------
    {"id": "ore_coal", "name": "Coal Ore", "cat": "Ore", "style": "ore",
     "base": (122, 122, 126), "mineral": (22, 22, 26), "glow": 0.0, "rough": 0.78},
    {"id": "ore_copper", "name": "Copper Ore", "cat": "Ore", "style": "ore",
     "base": (122, 122, 126), "mineral": (198, 112, 62), "glow": 0.0, "rough": 0.6},
    {"id": "ore_iron", "name": "Iron Ore", "cat": "Ore", "style": "ore",
     "base": (122, 122, 126), "mineral": (180, 158, 140), "glow": 0.0, "rough": 0.66},
    {"id": "ore_tin", "name": "Tin Ore", "cat": "Ore", "style": "ore",
     "base": (122, 122, 126), "mineral": (176, 184, 192), "glow": 0.0, "rough": 0.58},
    {"id": "ore_silver", "name": "Silver Ore", "cat": "Ore", "style": "ore",
     "base": (122, 122, 126), "mineral": (224, 228, 236), "glow": 0.0, "rough": 0.44},
    {"id": "ore_gold", "name": "Gold Ore", "cat": "Ore", "style": "ore",
     "base": (122, 122, 126), "mineral": (236, 194, 66), "glow": 0.0, "rough": 0.4},
    {"id": "ore_cobalt", "name": "Cobalt Ore", "cat": "Ore", "style": "ore",
     "base": (122, 122, 126), "mineral": (58, 102, 208), "glow": 0.0, "rough": 0.52},
    {"id": "ore_velorite", "name": "Velorite Ore", "cat": "Ore", "style": "ore",
     "base": (118, 118, 124), "mineral": (182, 92, 236), "glow": 0.75, "rough": 0.46},
    {"id": "ore_lodestone", "name": "Lodestone Ore", "cat": "Ore", "style": "ore",
     "base": (122, 122, 126), "mineral": (120, 92, 78), "glow": 0.0, "rough": 0.8},
    {"id": "ore_bloodstone", "name": "Bloodstone Ore", "cat": "Ore", "style": "ore",
     "base": (122, 122, 126), "mineral": (156, 28, 40), "glow": 0.25, "rough": 0.5},
    {"id": "gem_amethyst", "name": "Amethyst Ore", "cat": "Ore", "style": "gem",
     "base": (114, 114, 120), "mineral": (156, 92, 206), "rough": 0.34},
    {"id": "gem_ruby", "name": "Ruby Ore", "cat": "Ore", "style": "gem",
     "base": (114, 114, 120), "mineral": (198, 34, 52), "rough": 0.32},
]

assert len(MATERIALS) <= MAX_MATERIALS, len(MATERIALS)
assert len({m["id"] for m in MATERIALS}) == len(MATERIALS)


# ---------------------------------------------------------------------------
# Noise helpers (periodic so every texture tiles)
# ---------------------------------------------------------------------------
def seed_for(name: str) -> int:
    return int.from_bytes(hashlib.sha256(name.encode("utf-8")).digest()[:4], "little")


def value_noise(seed: int, cells: int, cells_y: int | None = None) -> np.ndarray:
    cy = cells if cells_y is None else cells_y
    rng = np.random.default_rng(seed)
    grid = rng.random((cy, cells), dtype=np.float32)
    ys = (np.arange(SIZE, dtype=np.float32) + 0.5) / SIZE * cy
    xs = (np.arange(SIZE, dtype=np.float32) + 0.5) / SIZE * cells
    y0 = np.floor(ys).astype(np.int32) % cy
    x0 = np.floor(xs).astype(np.int32) % cells
    y1 = (y0 + 1) % cy
    x1 = (x0 + 1) % cells
    fy = ys - np.floor(ys)
    fx = xs - np.floor(xs)
    fy = fy * fy * (3 - 2 * fy)
    fx = fx * fx * (3 - 2 * fx)
    a = grid[np.ix_(y0, x0)]
    b = grid[np.ix_(y0, x1)]
    c = grid[np.ix_(y1, x0)]
    d = grid[np.ix_(y1, x1)]
    top = a * (1 - fx)[None, :] + b * fx[None, :]
    bot = c * (1 - fx)[None, :] + d * fx[None, :]
    return top * (1 - fy)[:, None] + bot * fy[:, None]


def fbm(seed: int, cells: int, octaves: int = 4, gain: float = 0.5,
        cells_y: int | None = None) -> np.ndarray:
    total = np.zeros((SIZE, SIZE), dtype=np.float32)
    amp = 1.0
    norm = 0.0
    c = cells
    cy = cells_y if cells_y is not None else cells
    for o in range(octaves):
        total += amp * value_noise(seed + o * 79, c, cy)
        norm += amp
        amp *= gain
        c *= 2
        cy *= 2
    return total / norm


def worley(seed: int, cells: int, jitter: float = 0.85, cells_y: int | None = None) -> np.ndarray:
    cy = cells if cells_y is None else cells_y
    rng = np.random.default_rng(seed)
    pts = rng.random((cy, cells, 2), dtype=np.float32) * jitter + (1 - jitter) * 0.5
    ys = (np.arange(SIZE, dtype=np.float32) + 0.5) / SIZE * cy
    xs = (np.arange(SIZE, dtype=np.float32) + 0.5) / SIZE * cells
    gy = ys[:, None] * np.ones((1, SIZE), dtype=np.float32)
    gx = np.ones((SIZE, 1), dtype=np.float32) * xs[None, :]
    ci = np.floor(gy).astype(np.int32) % cy
    cj = np.floor(gx).astype(np.int32) % cells
    fy = gy - np.floor(gy)
    fx = gx - np.floor(gx)
    best = np.full((SIZE, SIZE), 9.0, dtype=np.float32)
    second = best.copy()
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            ny = (ci + dy) % cy
            nx = (cj + dx) % cells
            py = pts[ny, nx, 0] + dy
            px = pts[ny, nx, 1] + dx
            d = (fy - py) ** 2 + (fx - px) ** 2
            closer = d < best
            second = np.where(closer, best, np.minimum(second, d))
            best = np.where(closer, d, best)
    return np.sqrt(best)


def smoothstep(e0: float, e1: float, x: np.ndarray) -> np.ndarray:
    t = np.clip((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def norm01(a: np.ndarray) -> np.ndarray:
    lo, hi = float(a.min()), float(a.max())
    if hi - lo < 1e-6:
        return np.zeros_like(a)
    return (a - lo) / (hi - lo)


def rgb(c) -> np.ndarray:
    return np.array(c, dtype=np.float32) / 255.0


def mix(a: np.ndarray, b, t: np.ndarray) -> np.ndarray:
    b = np.asarray(b, dtype=np.float32)
    if b.ndim == 1:
        b = b[None, None, :]
    return a * (1 - t[..., None]) + b * t[..., None]


# ---------------------------------------------------------------------------
# Material style functions. Each returns (height 0..1, albedo HxWx3 0..1,
# roughness 0..1).
# ---------------------------------------------------------------------------
def make_soil(m: dict, seed: int):
    base = rgb(m["base"])
    h = fbm(seed, 6, 4) * 0.6 + fbm(seed + 11, 32, 2) * 0.4
    h = norm01(h)
    # Small embedded stones via worley cells.
    cell = worley(seed + 5, max(6, m["pebbles"] // 3))
    stone_mask = smoothstep(0.26, 0.12, cell) * (fbm(seed + 23, 10, 2) > 0.42)
    stones = worley(seed + 7, max(8, m["pebbles"] // 2))
    stone_bump = smoothstep(0.55, 0.15, stones) * stone_mask
    h = np.clip(h * (1 - 0.25 * stone_mask) + 0.25 * stone_bump, 0, 1)
    # Colour: warm soil variation, darker damp patches, grey pebbles.
    tone = 0.82 + 0.3 * fbm(seed + 3, 5, 3)
    albedo = base[None, None, :] * tone[..., None]
    damp = smoothstep(0.55, 0.8, fbm(seed + 31, 4, 2))
    albedo *= (1 - 0.18 * damp[..., None])
    stone_col = mix(albedo, (0.48, 0.46, 0.43), np.full((SIZE, SIZE), 0.85, np.float32))
    albedo = mix(albedo, stone_col, stone_mask)
    albedo *= (0.86 + 0.28 * h)[..., None]
    albedo *= 1 + (m["detail"] - 0.5) * 0.35 * (fbm(seed + 41, 64, 1) - 0.5)[..., None]
    rough = m["rough"] - 0.06 * stone_mask + 0.06 * (h - 0.5)
    return h, np.clip(albedo, 0, 1), np.clip(rough, 0, 1)


def make_grass_top(m: dict, seed: int):
    base = rgb(m["base"])
    accent = rgb(m["accent"])
    blades = fbm(seed + 2, 8, 4, cells_y=8) * 0.35
    strands = abs(2 * value_noise(seed + 4, 128, 40) - 1)
    clumps = fbm(seed + 6, 10, 3)
    h = np.clip(0.35 + 0.3 * clumps + 0.35 * (1 - strands), 0, 1)
    t = norm01(fbm(seed + 9, 14, 3))
    albedo = mix(base[None, None, :] * np.ones((SIZE, SIZE, 1), np.float32), accent, t * 0.8)
    albedo *= (0.78 + 0.42 * h)[..., None]
    dry = smoothstep(0.62, 0.86, fbm(seed + 12, 6, 2))
    albedo = mix(albedo, (0.62, 0.58, 0.28), dry * 0.35)
    fine = (fbm(seed + 15, 96, 1) - 0.5)
    albedo *= (1 + 0.25 * fine)[..., None]
    rough = m.get("rough", 0.86) + 0.05 * (h - 0.5)
    return h, np.clip(albedo, 0, 1), np.clip(rough, 0, 1)


def make_grass_side(m: dict, seed: int):
    base = rgb(m["base"])
    grass = rgb(m["accent"])
    # Dirt lower part.
    h_dirt = norm01(fbm(seed + 3, 6, 4) * 0.6 + fbm(seed + 8, 30, 2) * 0.4)
    cell = worley(seed + 5, 9)
    peb = smoothstep(0.22, 0.1, cell) * (fbm(seed + 6, 8, 2) > 0.45)
    h_dirt = np.clip(h_dirt + 0.18 * peb, 0, 1)
    dirt_col = base[None, None, :] * (0.82 + 0.3 * fbm(seed + 7, 5, 3))[..., None]
    dirt_col *= (0.85 + 0.25 * h_dirt)[..., None]
    dirt_col = mix(dirt_col, (0.48, 0.46, 0.43), peb * 0.85)

    # Grass cap with jagged hanging fringe. y=0 is top of the texture.
    yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    edge_noise = fbm(seed + 21, 16, 3) * 0.9 + value_noise(seed + 22, 64, 8) * 0.35
    fringe = 0.20 + 0.14 * edge_noise
    grass_mask = smoothstep(fringe + 0.04, fringe - 0.04, yy)
    # Drip streaks.
    drips = smoothstep(0.72, 0.92, value_noise(seed + 24, 60, 6)) * 0.25
    grass_mask = np.clip(grass_mask + drips * smoothstep(0.45, 0.2, yy), 0, 1)

    strands = abs(2 * value_noise(seed + 25, 128, 30) - 1)
    h_grass = np.clip(0.5 + 0.3 * (1 - strands) + 0.2 * fbm(seed + 26, 12, 2), 0, 1)
    gcol = grass[None, None, :] * (0.78 + 0.42 * h_grass)[..., None]
    gcol *= 1 + 0.22 * (fbm(seed + 27, 80, 1) - 0.5)[..., None]

    h = h_dirt * (1 - grass_mask) + (0.55 + 0.45 * h_grass) * grass_mask
    albedo = mix(dirt_col, gcol, grass_mask)
    # Dark lip under the grass edge.
    lip = np.exp(-((yy - fringe) / 0.045) ** 2) * 0.22
    albedo *= (1 - lip)[..., None]
    rough = m.get("rough", 0.88) + 0.04 * (h - 0.5)
    return h, np.clip(albedo, 0, 1), np.clip(rough, 0, 1)


def make_mud(m: dict, seed: int):
    base = rgb(m["base"])
    h = fbm(seed, 7, 4)
    puddle = smoothstep(0.58, 0.34, fbm(seed + 4, 6, 3))
    h = h * 0.8 + puddle * 0.2
    albedo = base[None, None, :] * (0.8 + 0.35 * h)[..., None]
    albedo = mix(albedo, (0.12, 0.10, 0.08), puddle * 0.35)
    cracks = smoothstep(0.42, 0.48, abs(fbm(seed + 9, 9, 2) - 0.5) * 4)
    albedo *= (1 - 0.15 * cracks)[..., None]
    rough = m["rough"] - 0.25 * puddle
    return h, np.clip(albedo, 0, 1), np.clip(rough, 0, 1)


def make_clay(m: dict, seed: int):
    base = rgb(m["base"])
    h = norm01(fbm(seed, 9, 4))
    fine = fbm(seed + 3, 64, 2)
    albedo = base[None, None, :] * (0.88 + 0.2 * h + 0.08 * (fine - 0.5))[..., None]
    veins = smoothstep(0.47, 0.5, abs(fbm(seed + 5, 7, 2) - 0.5) * 3)
    albedo = mix(albedo, albedo * 0.72, veins * 0.5)
    h = np.clip(h - 0.08 * veins, 0, 1)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.06 * (h - 0.5), 0, 1)


def make_sand(m: dict, seed: int):
    base = rgb(m["base"])
    ripples = 0.5 + 0.5 * np.sin(
        (np.linspace(0, 1, SIZE, dtype=np.float32)[None, :] * 9
         + fbm(seed + 2, 4, 2) * 5.5) * math.tau
    )
    grain = fbm(seed + 4, 128, 2)
    h = np.clip(0.25 * ripples + 0.45 * fbm(seed + 6, 8, 3) + 0.3 * grain, 0, 1)
    albedo = base[None, None, :] * (0.82 + 0.32 * h)[..., None]
    albedo *= (0.94 + 0.12 * (grain - 0.5))[..., None]
    darks = (fbm(seed + 10, 24, 1) > 0.72).astype(np.float32)
    albedo = mix(albedo, albedo * 0.68, darks * 0.55)
    lights = (fbm(seed + 11, 22, 1) > 0.74).astype(np.float32)
    albedo = mix(albedo, (0.95, 0.90, 0.78), lights * 0.28)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.04 * (h - 0.5), 0, 1)


def make_gravel(m: dict, seed: int):
    base = rgb(m["base"])
    cells = worley(seed, 17, 0.9)
    h = smoothstep(0.62, 0.08, cells)
    tint = fbm(seed + 3, 20, 2)
    albedo = base[None, None, :] * (0.62 + 0.55 * h)[..., None]
    warm = smoothstep(0.55, 0.8, tint)
    cool = smoothstep(0.45, 0.2, tint)
    albedo = mix(albedo, albedo * np.array([1.14, 1.0, 0.86], np.float32), warm * 0.7)
    albedo = mix(albedo, albedo * np.array([0.86, 0.96, 1.14], np.float32), cool * 0.7)
    # Dark gaps between stones.
    albedo *= (0.5 + 0.5 * smoothstep(0.0, 0.35, h))[..., None]
    fine = fbm(seed + 8, 96, 1)
    albedo *= (0.9 + 0.2 * fine)[..., None]
    return np.clip(h, 0, 1), np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.05 * (h - 0.5), 0, 1)


def make_water_edge(m: dict, seed: int):
    base = rgb(m["base"])
    h = norm01(fbm(seed, 7, 3) * 0.6 + fbm(seed + 4, 40, 2) * 0.4)
    cell = worley(seed + 5, 14)
    peb = smoothstep(0.3, 0.12, cell) * (fbm(seed + 6, 10, 2) > 0.5)
    h = np.clip(h * (1 - 0.3 * peb) + 0.3 * smoothstep(0.5, 0.1, worley(seed + 8, 14)), 0, 1)
    albedo = base[None, None, :] * (0.66 + 0.42 * h)[..., None]
    albedo = mix(albedo, (0.42, 0.40, 0.36), peb * 0.8)
    # Wet sheen bands.
    wet = smoothstep(0.45, 0.75, fbm(seed + 12, 5, 2))
    albedo *= (1 - 0.16 * wet)[..., None]
    rough = m["rough"] + 0.25 * (1 - wet)
    return h, np.clip(albedo, 0, 1), np.clip(rough, 0, 1)


def make_moss(m: dict, seed: int):
    base = rgb(m["base"])
    clumps = fbm(seed, 12, 4)
    fine = abs(2 * value_noise(seed + 3, 96, 96) - 1)
    h = np.clip(0.55 * clumps + 0.45 * (1 - fine), 0, 1)
    albedo = base[None, None, :] * (0.68 + 0.62 * h)[..., None]
    light = smoothstep(0.55, 0.85, fbm(seed + 5, 18, 2))
    albedo = mix(albedo, (0.42, 0.56, 0.22), light * 0.45)
    dark = smoothstep(0.5, 0.28, fbm(seed + 7, 9, 2))
    albedo *= (1 - 0.3 * dark)[..., None]
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.05 * (h - 0.5), 0, 1)


def stone_height(seed: int, pits: float, cracks: float = 0.0, strata: float = 0.0) -> np.ndarray:
    h = norm01(fbm(seed, 5, 5) * 0.7 + fbm(seed + 5, 22, 3) * 0.3)
    # Pits: small dark depressions.
    pit_cells = worley(seed + 7, 22, 0.95)
    pits_mask = smoothstep(0.16, 0.03, pit_cells) * (fbm(seed + 8, 12, 2) > 0.55)
    h -= pits * 0.35 * pits_mask
    # Hairline cracks from ridges.
    if cracks > 0:
        ridge = abs(fbm(seed + 13, 7, 3) - 0.5) * 2
        crack_mask = smoothstep(0.06, 0.0, ridge)
        h -= cracks * 0.3 * crack_mask
    if strata > 0:
        yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None]
        layers = 0.5 + 0.5 * np.sin((yy * 7 + fbm(seed + 17, 4, 2) * 2.2) * math.tau)
        h = h * (1 - 0.4 * strata) + layers * 0.4 * strata
    return np.clip(h, 0, 1)


def make_stone(m: dict, seed: int):
    base = rgb(m["base"])
    h = stone_height(seed, m.get("pits", 0.5), m.get("cracks", 0.0), m.get("strata", 0.0))
    shade = 0.72 + 0.5 * h
    albedo = base[None, None, :] * shade[..., None]
    tint = fbm(seed + 19, 4, 3)
    albedo *= (0.9 + 0.22 * tint)[..., None]
    # Mineral flecks.
    fleck = (fbm(seed + 21, 90, 1) > 0.8).astype(np.float32)
    albedo = mix(albedo, albedo * 1.28 + 0.06, fleck * 0.5)
    darkfleck = (fbm(seed + 23, 80, 1) > 0.82).astype(np.float32)
    albedo = mix(albedo, albedo * 0.62, darkfleck * 0.6)
    # Darken pits and cracks.
    dark = smoothstep(0.45, 0.2, h)
    albedo *= (1 - 0.28 * dark)[..., None]
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.07 * (h - 0.5), 0, 1)


def make_granite(m: dict, seed: int):
    base = rgb(m["base"])
    h = stone_height(seed, 0.35)
    albedo = base[None, None, :] * (0.8 + 0.4 * h)[..., None]
    # Speckled crystals: dark mica and light feldspar.
    dark = (fbm(seed + 3, 128, 1) > 0.68).astype(np.float32)
    light = (fbm(seed + 5, 128, 1) > 0.7).astype(np.float32)
    albedo = mix(albedo, (0.16, 0.14, 0.14), dark * 0.55)
    albedo = mix(albedo, (0.82, 0.78, 0.72), light * 0.4)
    pink = smoothstep(0.5, 0.8, fbm(seed + 7, 30, 2))
    albedo = mix(albedo, albedo * np.array([1.16, 0.98, 0.94], np.float32), pink * 0.5)
    h = np.clip(h + 0.1 * light - 0.08 * dark, 0, 1)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.05 * (h - 0.5), 0, 1)


def make_obsidian(m: dict, seed: int):
    base = rgb(m["base"])
    h = norm01(fbm(seed, 7, 4))
    # Conchoidal glassy facets.
    cells = worley(seed + 3, 9, 0.9)
    facet = smoothstep(0.5, 0.05, cells)
    h = np.clip(h * 0.5 + facet * 0.5, 0, 1)
    albedo = base[None, None, :] + (0.03 + 0.12 * h)[..., None] * np.array([0.5, 0.4, 1.0], np.float32)
    sheen = smoothstep(0.55, 0.85, fbm(seed + 8, 6, 3))
    albedo = mix(albedo, (0.16, 0.10, 0.26), sheen * 0.5)
    edge = smoothstep(0.12, 0.0, cells)
    albedo = mix(albedo, (0.32, 0.28, 0.42), edge * 0.4)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.1 * (h - 0.5), 0, 1)


def make_glowing_rock(m: dict, seed: int):
    base = rgb(m["base"])
    glow = rgb(m["accent"])
    h = stone_height(seed, 0.5, 0.6)
    albedo = base[None, None, :] * (0.7 + 0.5 * h)[..., None]
    ridge = abs(fbm(seed + 9, 6, 3) - 0.5) * 2
    veins = smoothstep(0.11, 0.0, ridge)
    hot = smoothstep(0.3, 0.7, fbm(seed + 11, 12, 2))
    mask = np.clip(veins * (0.55 + 0.45 * hot), 0, 1)
    albedo = mix(albedo, glow, mask)
    albedo = np.clip(albedo * (1 + 0.6 * mask[..., None]), 0, 1)
    h = np.clip(h - 0.12 * mask, 0, 1)
    return h, albedo, np.clip(m["rough"] - 0.15 * mask, 0, 1)


def make_stone_mossy(m: dict, seed: int):
    base = rgb(m["base"])
    moss = rgb(m["accent"])
    h = stone_height(seed + 1, 0.5, 0.3)
    albedo = base[None, None, :] * (0.72 + 0.5 * h)[..., None]
    albedo *= (0.92 + 0.16 * fbm(seed + 3, 5, 3))[..., None]
    patch = fbm(seed + 5, 6, 4) * 0.7 + fbm(seed + 7, 18, 2) * 0.3
    mask = smoothstep(0.48, 0.62, patch)
    fuzz = 0.5 + 0.5 * (1 - abs(2 * value_noise(seed + 11, 96, 96) - 1))
    moss_col = moss[None, None, :] * (0.68 + 0.55 * fuzz)[..., None]
    albedo = mix(albedo, moss_col, mask)
    h = np.clip(h * (1 - 0.35 * mask) + (0.55 + 0.4 * fuzz) * 0.35 * mask, 0, 1)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.05 * (h - 0.5), 0, 1)


def brick_layout(seed: int, rows: int, cols: int, mortar: float, wobble: float = 0.02):
    """Return (height, mortar_mask, brick_shade, chip_mask) for a brick grid."""
    yy = (np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32))
    xx = (np.ones((SIZE, 1), np.float32) * np.linspace(0, 1, SIZE, dtype=np.float32)[None, :])
    # Slight waviness so the grid is not perfectly straight.
    wob = (fbm(seed, 8, 2) - 0.5) * wobble
    ry = (yy + wob) * rows
    row = np.floor(ry)
    fy = ry - row
    offset = (row % 2) * 0.5
    rx = (xx + wob * 0.5) * cols + offset
    col = np.floor(rx)
    fx = rx - col
    rng = np.random.default_rng(seed + 3)
    tone = rng.random((rows, cols + 2), dtype=np.float32)
    row_i = np.mod(row.astype(np.int32), rows)
    col_i = np.mod(col.astype(np.int32), cols + 2)
    shade = tone[row_i, col_i]
    # Mortar lines.
    my = np.minimum(fy, 1 - fy)
    mx = np.minimum(fx, 1 - fx)
    m = np.minimum(my * rows / 8.0, mx * (cols + (row % 2)) / 10.0)
    mortar_mask = smoothstep(mortar, mortar * 0.35, m)
    # Chips on brick edges.
    chip_noise = fbm(seed + 7, 30, 2)
    chip = smoothstep(0.62, 0.75, chip_noise) * smoothstep(mortar * 2.4, mortar * 0.6, m)
    height = (1 - mortar_mask) * (0.55 + 0.35 * fbm(seed + 11, 40, 2)) + mortar_mask * 0.12
    height -= chip * 0.2
    return height, mortar_mask, shade, chip


def make_cobble(m: dict, seed: int):
    base = rgb(m["base"])
    cell = worley(seed, 8, 0.9)
    cells2 = worley(seed + 3, 8, 0.9)
    stone_mask = smoothstep(0.62, 0.42, cell)
    dome = smoothstep(0.55, 0.05, cell)
    tone = fbm(seed + 5, 8, 3)
    albedo = base[None, None, :] * (0.62 + 0.5 * dome)[..., None]
    albedo *= (0.82 + 0.36 * tone)[..., None]
    mortar = np.clip(1 - stone_mask, 0, 1)
    albedo = mix(albedo, (0.20, 0.19, 0.17), mortar * 0.85)
    h = np.clip(dome * 0.9 * stone_mask + 0.08 * fbm(seed + 9, 30, 2), 0, 1)
    _ = cells2
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.08 * (h - 0.5), 0, 1)


def make_stone_bricks(m: dict, seed: int):
    base = rgb(m["base"])
    h, mortar, shade, chip = brick_layout(seed, 4, 2, 0.09, 0.012)
    albedo = base[None, None, :] * (0.72 + 0.42 * shade)[..., None]
    albedo *= (0.86 + 0.28 * h)[..., None]
    albedo *= (0.92 + 0.18 * fbm(seed + 5, 26, 2))[..., None]
    albedo = mix(albedo, (0.24, 0.23, 0.22), mortar * 0.78)
    albedo = mix(albedo, (0.62, 0.58, 0.52), chip * 0.5)
    fine = fbm(seed + 9, 64, 2)
    albedo *= (0.92 + 0.16 * fine)[..., None]
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.06 * (h - 0.5), 0, 1)


def make_bricks(m: dict, seed: int):
    base = rgb(m["base"])
    h, mortar, shade, chip = brick_layout(seed, 8, 4, 0.085, 0.02)
    albedo = base[None, None, :] * (0.7 + 0.48 * shade)[..., None]
    albedo *= (0.82 + 0.34 * h)[..., None]
    # Small firing variation per brick and fine sand texture.
    albedo *= np.stack([
        0.94 + 0.16 * fbm(seed + 11, 24, 2),
        0.9 + 0.18 * fbm(seed + 13, 22, 2),
        0.86 + 0.2 * fbm(seed + 15, 20, 2),
    ], axis=-1)
    albedo = mix(albedo, (0.36, 0.31, 0.26), mortar * 0.85)
    albedo = mix(albedo, (0.72, 0.52, 0.40), chip * 0.55)
    h = np.clip(h + 0.06 * (fbm(seed + 17, 80, 1) - 0.5), 0, 1)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.07 * (h - 0.5), 0, 1)


def make_plaster(m: dict, seed: int):
    base = rgb(m["base"])
    h = norm01(fbm(seed, 6, 4))
    # Trowel sweeps.
    sweep = 0.5 + 0.5 * np.sin((fbm(seed + 3, 3, 2) * 4 + np.linspace(0, 1, SIZE)[None, :] * 3) * math.tau)
    h = np.clip(h * 0.65 + sweep * 0.35, 0, 1)
    albedo = base[None, None, :] * (0.86 + 0.22 * h)[..., None]
    albedo *= (0.95 + 0.1 * fbm(seed + 7, 50, 2))[..., None]
    stain = smoothstep(0.55, 0.85, fbm(seed + 9, 7, 3))
    albedo = mix(albedo, (0.66, 0.60, 0.48), stain * 0.35)
    ridge = abs(fbm(seed + 11, 6, 2) - 0.5) * 2
    cracks = smoothstep(0.045, 0.0, ridge)
    albedo = mix(albedo, (0.34, 0.30, 0.26), cracks * 0.7)
    h = np.clip(h - 0.25 * cracks, 0, 1)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.05 * (h - 0.5), 0, 1)


def make_roof_tiles(m: dict, seed: int):
    base = rgb(m["base"])
    yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    xx = np.ones((SIZE, 1), np.float32) * np.linspace(0, 1, SIZE, dtype=np.float32)[None, :]
    rows = 6
    ry = (yy + (fbm(seed, 10, 2) - 0.5) * 0.012) * rows
    row = np.floor(ry)
    fy = ry - row
    cols = 5
    rx = xx * cols + (row % 2) * 0.5
    col = np.floor(rx)
    fx = rx - col
    # Scalloped lower edge of each tile.
    scallop = np.sqrt(np.clip(1 - (2 * (fx - 0.5)) ** 2, 0, 1)) * 0.22
    overlap = smoothstep(0.0, 0.06, fy - (0.08 + scallop * 0.3) + 0.06)
    edge = smoothstep(0.055, 0.0, np.minimum(fx, 1 - fx))
    gap = smoothstep(0.12, 0.02, fy) * smoothstep(0.3, 0.06, fx) * smoothstep(0.7, 0.94, fx)
    rng = np.random.default_rng(seed + 2)
    tone = rng.random((rows, cols + 1), dtype=np.float32)
    shade = tone[np.mod(row.astype(np.int32), rows), np.mod(col.astype(np.int32), cols + 1)]
    h = (0.45 + 0.4 * (1 - fy)) * overlap * (1 - 0.6 * edge)
    h -= gap * 0.25
    h = np.clip(h + 0.12 * (fbm(seed + 5, 30, 2) - 0.5), 0, 1)
    albedo = base[None, None, :] * (0.68 + 0.46 * shade)[..., None]
    albedo *= (0.78 + 0.36 * h)[..., None]
    albedo *= (0.9 + 0.2 * fbm(seed + 9, 22, 2))[..., None]
    albedo = mix(albedo, (0.16, 0.13, 0.12), (1 - overlap) * 0.45 + gap * 0.5)
    # Weathering moss streaks.
    moss = smoothstep(0.62, 0.85, fbm(seed + 11, 9, 3)) * smoothstep(0.4, 0.9, fy)
    albedo = mix(albedo, (0.34, 0.42, 0.22), moss * 0.4)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.06 * (h - 0.5), 0, 1)


def make_thatch(m: dict, seed: int):
    base = rgb(m["base"])
    yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    rows = 6
    ry = yy * rows + (fbm(seed, 14, 2) - 0.5) * 0.1
    row = np.floor(ry)
    fy = ry - row
    strand = (value_noise(seed + 3, 60, 5) - 0.5)
    # Diagonal straw direction changes per row.
    strand2 = np.abs(2 * value_noise(seed + 5, 90, 70) - 1)
    h = np.clip(0.3 + 0.5 * (1 - fy) + 0.35 * (1 - strand2) + 0.2 * strand, 0, 1)
    shade = (np.mod(row.astype(np.int32), rows))
    rng = np.random.default_rng(seed + 7)
    tone = rng.random(rows, dtype=np.float32)[shade]
    albedo = base[None, None, :] * (0.66 + 0.4 * tone)[..., None] * (0.72 + 0.5 * h)[..., None]
    albedo = mix(albedo, (0.36, 0.28, 0.16), smoothstep(0.15, 0.0, fy) * 0.55)
    tip = smoothstep(0.66, 0.9, fbm(seed + 9, 80, 1))
    albedo = mix(albedo, (0.78, 0.68, 0.4), tip * 0.3)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.05 * (h - 0.5), 0, 1)


def make_straw(m: dict, seed: int):
    base = rgb(m["base"])
    strands = fbm(seed + 2, 6, 2, cells_y=90)
    fine = abs(2 * value_noise(seed + 4, 150, 40) - 1)
    h = np.clip(0.5 * strands + 0.5 * (1 - fine), 0, 1)
    albedo = base[None, None, :] * (0.68 + 0.5 * h)[..., None]
    band = smoothstep(0.72, 0.9, fbm(seed + 6, 8, 2, cells_y=6))
    albedo = mix(albedo, (0.44, 0.32, 0.18), band * 0.45)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.05 * (h - 0.5), 0, 1)


def make_hay(m: dict, seed: int):
    base = rgb(m["base"])
    # Dense dry grass with seed heads.
    strand = fbm(seed + 2, 8, 2, cells_y=110)
    fine = abs(2 * value_noise(seed + 4, 160, 50) - 1)
    h = np.clip(0.45 * strand + 0.4 * (1 - fine) + 0.15 * fbm(seed + 6, 30, 2), 0, 1)
    albedo = base[None, None, :] * (0.62 + 0.58 * h)[..., None]
    heads = smoothstep(0.74, 0.9, value_noise(seed + 8, 40, 60))
    albedo = mix(albedo, (0.72, 0.60, 0.34), heads * 0.55)
    dark = smoothstep(0.5, 0.25, strand)
    albedo *= (1 - 0.25 * dark)[..., None]
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.05 * (h - 0.5), 0, 1)


def make_wattle(m: dict, seed: int):
    base = rgb(m["base"])
    yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    xx = np.ones((SIZE, 1), np.float32) * np.linspace(0, 1, SIZE, dtype=np.float32)[None, :]
    # Vertical stakes with horizontal woven rods passing in front/behind.
    stakes = 0.5 + 0.5 * np.cos(xx * math.tau * 9)
    stake_mask = smoothstep(0.55, 0.85, stakes)
    weave = np.sin((yy * 13 + np.floor(xx * 9) * 0.5) * math.tau)
    rod = smoothstep(0.45, 0.3, np.abs(weave - 0.5 * stake_mask))
    grain = fbm(seed + 3, 40, 2, cells_y=8)
    h = np.clip(0.35 + 0.35 * stake_mask + 0.3 * rod + 0.14 * (grain - 0.5), 0, 1)
    tone = 0.72 + 0.4 * fbm(seed + 5, 12, 3)
    albedo = base[None, None, :] * tone[..., None] * (0.62 + 0.5 * h)[..., None]
    gaps = (1 - np.clip(stake_mask + rod * 0.8, 0, 1))
    albedo = mix(albedo, (0.14, 0.10, 0.07), gaps * 0.75)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.05 * (h - 0.5), 0, 1)


def make_snow(m: dict, seed: int):
    base = rgb(m["base"])
    packed = m.get("packed", False)
    drift = fbm(seed, 4, 4)
    fine = fbm(seed + 3, 48, 2)
    h = norm01(drift * 0.7 + fine * 0.3)
    if packed:
        h = norm01(h * 0.6 + fbm(seed + 5, 12, 3) * 0.4)
    albedo = base[None, None, :] * (0.86 + 0.18 * h)[..., None]
    # Blue shadow in hollows, sparkle crystals on high spots.
    albedo = mix(albedo, (0.72, 0.82, 0.96), smoothstep(0.55, 0.25, h) * 0.35)
    sparkle = (fbm(seed + 7, 110, 1) > 0.88).astype(np.float32) * smoothstep(0.5, 0.8, h)
    albedo = mix(albedo, (0.99, 0.99, 1.0), sparkle * 0.7)
    h = np.clip(h + 0.05 * sparkle, 0, 1)
    if packed:
        ridge = abs(fbm(seed + 9, 8, 2) - 0.5) * 2
        cracks = smoothstep(0.05, 0.0, ridge)
        albedo = mix(albedo, (0.56, 0.68, 0.84), cracks * 0.45)
        h = np.clip(h - 0.2 * cracks, 0, 1)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.06 * (h - 0.5), 0, 1)


def make_ice(m: dict, seed: int):
    base = rgb(m["base"])
    h = norm01(fbm(seed, 4, 4))
    # Subsurface fissures.
    ridge = abs(fbm(seed + 3, 6, 3) - 0.5) * 2
    cracks = smoothstep(0.07, 0.0, ridge)
    ridge2 = abs(fbm(seed + 5, 12, 2) - 0.5) * 2
    cracks2 = smoothstep(0.05, 0.0, ridge2) * 0.6
    bubbles = (fbm(seed + 7, 70, 1) > 0.82).astype(np.float32)
    h = np.clip(h - 0.3 * cracks - 0.18 * cracks2 - 0.08 * bubbles, 0, 1)
    albedo = base[None, None, :] * (0.82 + 0.3 * fbm(seed + 9, 5, 3))[..., None]
    albedo = mix(albedo, (0.86, 0.94, 0.99), smoothstep(0.6, 0.9, h) * 0.45)
    albedo = mix(albedo, (0.68, 0.86, 0.96), cracks * 0.55 + cracks2 * 0.35)
    albedo = mix(albedo, (0.94, 0.98, 1.0), bubbles * 0.5)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.15 * cracks + 0.06 * (h - 0.5), 0, 1)


def make_bark(m: dict, seed: int):
    base = rgb(m["base"])
    pattern = m["pattern"]
    yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    xx = np.ones((SIZE, 1), np.float32) * np.linspace(0, 1, SIZE, dtype=np.float32)[None, :]
    if pattern == "furrow":
        # Deep vertical ridges (oak / frostpine).
        ridge = abs(fbm(seed + 2, 18, 3, cells_y=4) - 0.5) * 2
        h = 1 - smoothstep(0.0, 0.55, ridge)
        h = np.clip(h * 0.85 + 0.15 * fbm(seed + 5, 50, 2, cells_y=10), 0, 1)
        albedo = base[None, None, :] * (0.55 + 0.65 * h)[..., None]
        albedo *= (0.86 + 0.28 * fbm(seed + 7, 9, 3))[..., None]
        albedo = mix(albedo, (0.20, 0.13, 0.08), smoothstep(0.35, 0.0, h) * 0.55)
    elif pattern == "plates":
        # Flaky plates (pine / acacia).
        cell = worley(seed + 2, 9, 0.9, cells_y=5)
        h = smoothstep(0.62, 0.12, cell)
        h = np.clip(h * 0.8 + 0.2 * fbm(seed + 5, 40, 2, cells_y=10), 0, 1)
        albedo = base[None, None, :] * (0.6 + 0.55 * h)[..., None]
        tile_tone = fbm(seed + 7, 10, 3, cells_y=5)
        albedo *= (0.82 + 0.36 * tile_tone)[..., None]
        albedo = mix(albedo, (0.18, 0.12, 0.08), smoothstep(0.3, 0.0, h) * 0.6)
        albedo = mix(albedo, (0.52, 0.42, 0.3), smoothstep(0.72, 0.9, tile_tone) * 0.35)
    elif pattern == "birch":
        # Papery white bark with dark lenticels.
        h = norm01(fbm(seed + 2, 8, 4, cells_y=10))
        lent = smoothstep(0.68, 0.78, value_noise(seed + 5, 7, 46))
        lent2 = smoothstep(0.74, 0.82, value_noise(seed + 7, 11, 60)) * smoothstep(0.4, 0.8, value_noise(seed + 9, 3, 3))
        dark = np.clip(lent + lent2 * 0.7, 0, 1)
        h = np.clip(h - 0.35 * dark, 0, 1)
        albedo = base[None, None, :] * (0.86 + 0.22 * h)[..., None]
        albedo *= (0.94 + 0.12 * fbm(seed + 11, 80, 1))[..., None]
        albedo = mix(albedo, (0.16, 0.13, 0.11), dark * 0.85)
        albedo = mix(albedo, (0.86, 0.78, 0.72), smoothstep(0.55, 0.85, fbm(seed + 13, 5, 2)) * 0.3)
    elif pattern == "rings":
        # Palm: ringed leaf scars.
        ring = 0.5 + 0.5 * np.sin((yy * 22 + fbm(seed + 2, 4, 2) * 0.8) * math.tau)
        h = np.clip(0.25 + 0.55 * ring + 0.2 * fbm(seed + 4, 60, 2, cells_y=10), 0, 1)
        albedo = base[None, None, :] * (0.62 + 0.55 * ring)[..., None]
        albedo = mix(albedo, (0.30, 0.22, 0.12), smoothstep(0.2, 0.0, ring) * 0.5)
        albedo *= (0.9 + 0.2 * fbm(seed + 6, 8, 3))[..., None]
    elif pattern == "fibre":
        # Redwood: fibrous vertical strands.
        strand = fbm(seed + 2, 26, 3, cells_y=3)
        fine = abs(2 * value_noise(seed + 4, 150, 24) - 1)
        h = np.clip(0.6 * strand + 0.4 * (1 - fine), 0, 1)
        albedo = base[None, None, :] * (0.6 + 0.6 * h)[..., None]
        albedo = mix(albedo, (0.24, 0.10, 0.06), smoothstep(0.4, 0.1, strand) * 0.45)
    else:  # cracked (dead)
        h = norm01(fbm(seed + 2, 6, 4, cells_y=6))
        ridge = abs(fbm(seed + 5, 14, 2, cells_y=5) - 0.5) * 2
        cracks = smoothstep(0.06, 0.0, ridge)
        h = np.clip(h - 0.35 * cracks, 0, 1)
        albedo = base[None, None, :] * (0.68 + 0.45 * h)[..., None]
        albedo *= (0.86 + 0.27 * fbm(seed + 7, 10, 3))[..., None]
        albedo = mix(albedo, (0.24, 0.21, 0.18), cracks * 0.75)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.05 * (h - 0.5), 0, 1)


def make_planks(m: dict, seed: int):
    base = rgb(m["base"])
    boards = m["boards"]
    yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    xx = np.ones((SIZE, 1), np.float32) * np.linspace(0, 1, SIZE, dtype=np.float32)[None, :]
    ry = yy * boards + (fbm(seed, 6, 2) - 0.5) * 0.015
    row = np.floor(ry)
    fy = ry - row
    # Staggered end joints per board.
    rng = np.random.default_rng(seed + 3)
    offset = rng.random(boards, dtype=np.float32)[np.mod(row.astype(np.int32), boards)]
    joint = np.floor((xx + offset) * 2.0)
    jx = (xx + offset) * 2.0 - joint
    gap_y = smoothstep(0.075, 0.02, np.minimum(fy, 1 - fy))
    gap_x = smoothstep(0.035, 0.008, np.minimum(jx, 1 - jx))
    gap = np.clip(np.maximum(gap_y, gap_x * 0.9), 0, 1)
    # Grain along the board length.
    grain = fbm(seed + 5, 4, 3, cells_y=60)
    fine = fbm(seed + 7, 120, 2, cells_y=8)
    ridges = abs(2 * fbm(seed + 9, 5, 2, cells_y=80) - 1)
    h = np.clip(0.55 + 0.25 * grain + 0.18 * (1 - ridges) + 0.12 * (fine - 0.5) - 0.55 * gap, 0, 1)
    tone = rng.random(boards, dtype=np.float32)[np.mod(row.astype(np.int32), boards)]
    albedo = base[None, None, :] * (0.72 + 0.4 * tone + 0.2 * (grain - 0.5))[..., None]
    albedo *= (0.78 + 0.4 * h)[..., None]
    albedo = mix(albedo, (0.20, 0.14, 0.09), gap * 0.55)
    # Knots on some boards.
    knot_n = fbm(seed + 13, 9, 2, cells_y=6)
    knot = smoothstep(0.72, 0.84, knot_n)
    albedo = mix(albedo, (0.28, 0.18, 0.10), knot * 0.6)
    albedo = mix(albedo, (0.5, 0.48, 0.44), smoothstep(0.75, 0.9, fine) * 0.15)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.07 * (h - 0.5), 0, 1)


def make_leaves(m: dict, seed: int):
    base = rgb(m["base"])
    accent = rgb(m["accent"])
    # Overlapping leaf clumps with dark gaps.
    clump = worley(seed, 9, 0.95)
    clump2 = worley(seed + 2, 15, 0.9)
    leaf = smoothstep(0.6, 0.15, clump * 0.65 + clump2 * 0.35)
    gaps = smoothstep(0.52, 0.72, clump * 0.55 + clump2 * 0.45)
    h = np.clip(leaf * 0.9 + 0.15 * fbm(seed + 4, 60, 2), 0, 1)
    tone = fbm(seed + 6, 6, 3)
    albedo = mix(base[None, None, :] * np.ones((SIZE, SIZE, 1), np.float32), accent, tone)
    albedo *= (0.62 + 0.55 * leaf)[..., None]
    albedo = mix(albedo, (0.03, 0.05, 0.02), gaps * 0.8)
    veins = abs(2 * value_noise(seed + 8, 70, 70) - 1)
    albedo *= (0.9 + 0.2 * veins)[..., None]
    albedo *= (1 + 0.18 * (fbm(seed + 10, 90, 1) - 0.5))[..., None]
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.05 * (h - 0.5), 0, 1)


def make_mushroom(m: dict, seed: int):
    base = rgb(m["base"])
    accent = rgb(m["accent"])
    h = norm01(fbm(seed, 6, 4))
    cell = worley(seed + 3, 11, 0.9)
    cap = smoothstep(0.42, 0.3, cell) * (fbm(seed + 4, 6, 2) > 0.35)
    dome = smoothstep(0.4, 0.05, cell)
    albedo = base[None, None, :] * (0.7 + 0.4 * h)[..., None]
    albedo = mix(albedo, accent * (0.5 + 0.5 * dome[..., None]), cap)
    albedo = np.clip(albedo * (1 + 0.45 * cap[..., None]), 0, 1)
    h = np.clip(h * 0.7 + 0.3 * cap * (0.4 + 0.6 * dome), 0, 1)
    return h, albedo, np.clip(m["rough"] - 0.12 * cap, 0, 1)


def make_ore(m: dict, seed: int):
    base = rgb(m["base"])
    mineral = rgb(m["mineral"])
    glow = m.get("glow", 0.0)
    sh = stone_height(seed, 0.55, 0.25)
    albedo = base[None, None, :] * (0.72 + 0.5 * sh)[..., None]
    albedo *= (0.9 + 0.22 * fbm(seed + 3, 5, 3))[..., None]
    # Mineral veins + embedded nuggets.
    cell = worley(seed + 5, 7, 0.9)
    cell2 = worley(seed + 7, 13, 0.9)
    nugget = smoothstep(0.34, 0.16, cell * 0.7 + cell2 * 0.3)
    ridge = abs(fbm(seed + 9, 6, 3) - 0.5) * 2
    vein = smoothstep(0.06, 0.0, ridge) * smoothstep(0.4, 0.7, fbm(seed + 11, 5, 2))
    mask = np.clip(nugget + vein * 0.7, 0, 1)
    # Faceted mineral shading.
    facet = fbm(seed + 13, 40, 2)
    mcol = mineral[None, None, :] * (0.6 + 0.7 * facet)[..., None]
    mcol = mix(mcol, (0.95, 0.95, 0.98), smoothstep(0.75, 0.95, facet) * 0.5)
    albedo = mix(albedo, mcol, mask)
    if glow > 0:
        albedo = np.clip(albedo + mineral[None, None, :] * (glow * 0.55 * mask[..., None]), 0, 1)
    h = np.clip(sh * (1 - 0.45 * mask) + (0.6 + 0.35 * facet) * mask * 0.45, 0, 1)
    rough = m["rough"] - 0.18 * mask * (1 - glow * 0.3)
    return h, np.clip(albedo, 0, 1), np.clip(rough + 0.05 * (h - 0.5), 0, 1)


def make_gem(m: dict, seed: int):
    base = rgb(m["base"])
    mineral = rgb(m["mineral"])
    sh = stone_height(seed, 0.5, 0.3)
    albedo = base[None, None, :] * (0.7 + 0.5 * sh)[..., None]
    # Sharp crystal clusters: angular worley cells.
    cell = worley(seed + 5, 9, 0.95)
    cell2 = worley(seed + 6, 9, 0.95)
    crystal = smoothstep(0.32, 0.12, cell) * smoothstep(0.28, 0.1, cell2)
    edge = smoothstep(0.36, 0.2, cell) * smoothstep(0.2, 0.02, np.abs(cell - cell2))
    tone = fbm(seed + 8, 30, 2)
    ccol = mineral[None, None, :] * (0.55 + 0.8 * tone)[..., None]
    ccol = mix(ccol, (1.0, 1.0, 1.0), smoothstep(0.78, 0.96, tone) * 0.6)
    albedo = mix(albedo, ccol, crystal)
    albedo = mix(albedo, np.clip(ccol * 1.3, 0, 1), edge * 0.5)
    h = np.clip(sh * (1 - 0.5 * crystal) + (0.55 + 0.35 * tone) * crystal * 0.5, 0, 1)
    rough = m["rough"] - 0.14 * crystal
    return h, np.clip(albedo, 0, 1), np.clip(rough, 0, 1)


STYLES = {
    "grass_top": make_grass_top,
    "grass_side": make_grass_side,
    "soil": make_soil,
    "mud": make_mud,
    "clay": make_clay,
    "sand": make_sand,
    "gravel": make_gravel,
    "water_edge": make_water_edge,
    "moss": make_moss,
    "stone": make_stone,
    "granite": make_granite,
    "obsidian": make_obsidian,
    "glowing_rock": make_glowing_rock,
    "stone_mossy": make_stone_mossy,
    "cobble": make_cobble,
    "stone_bricks": make_stone_bricks,
    "bricks": make_bricks,
    "plaster": make_plaster,
    "roof_tiles": make_roof_tiles,
    "thatch": make_thatch,
    "straw": make_straw,
    "hay": make_hay,
    "wattle": make_wattle,
    "snow": make_snow,
    "ice": make_ice,
    "bark": make_bark,
    "planks": make_planks,
    "leaves": make_leaves,
    "mushroom": make_mushroom,
    "ore": make_ore,
    "gem": make_gem,
}


def height_to_normal(h: np.ndarray, strength: float = 4.0) -> np.ndarray:
    # Sobel with wrap-around for seamless tiling.
    hx = (
        np.roll(h, -1, axis=1) * 2 + np.roll(np.roll(h, -1, axis=1), -1, axis=0)
        + np.roll(np.roll(h, -1, axis=1), 1, axis=0)
        - np.roll(h, 1, axis=1) * 2 - np.roll(np.roll(h, 1, axis=1), -1, axis=0)
        - np.roll(np.roll(h, 1, axis=1), 1, axis=0)
    ) / 8.0
    hy = (
        np.roll(h, -1, axis=0) * 2 + np.roll(np.roll(h, -1, axis=0), -1, axis=1)
        + np.roll(np.roll(h, -1, axis=0), 1, axis=1)
        - np.roll(h, 1, axis=0) * 2 - np.roll(np.roll(h, 1, axis=0), -1, axis=1)
        - np.roll(np.roll(h, 1, axis=0), 1, axis=1)
    ) / 8.0
    # Multiply by SIZE/8 so the slope is independent of resolution.
    k = strength * SIZE / 8.0 * 0.25
    nx = -hx * k
    ny = -hy * k
    nz = np.ones_like(h)
    inv = 1.0 / np.sqrt(nx * nx + ny * ny + nz * nz)
    nx *= inv
    ny *= inv
    nz *= inv
    return np.stack([nx * 0.5 + 0.5, ny * 0.5 + 0.5, nz * 0.5 + 0.5], axis=-1)


def generate_textures() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for index, m in enumerate(MATERIALS):
        seed = seed_for(m["id"])
        style = STYLES[m["style"]]
        h, albedo, rough = style(m, seed)
        h = np.clip(h.astype(np.float32), 0, 1)
        albedo = np.clip(albedo.astype(np.float32), 0, 1)
        rough = np.clip(rough.astype(np.float32), 0, 1)

        # Gentle albedo shading from the height map so detail reads at distance.
        albedo = np.clip(albedo * (0.9 + 0.2 * h)[..., None], 0, 1)

        a8 = (albedo * 255.0 + 0.5).astype(np.uint8)
        Image.fromarray(a8, "RGB").save(OUT / f"{m['id']}_albedo.png", optimize=True)

        n = height_to_normal(h, m.get("normal_strength", 4.0))
        rgba = np.empty((SIZE, SIZE, 4), dtype=np.uint8)
        rgba[..., :3] = (np.clip(n, 0, 1) * 255.0 + 0.5).astype(np.uint8)
        rgba[..., 3] = (rough * 255.0 + 0.5).astype(np.uint8)
        Image.fromarray(rgba, "RGBA").save(OUT / f"{m['id']}_normal.png", optimize=True)
        print(f"[{index + 1:2d}/{len(MATERIALS)}] {m['id']}")

    write_manifest()
    write_credits()


def write_manifest() -> None:
    lines = [
        "OverworldTexturePack(",
        '    name: "Amalgam Overworld Realistic Block Textures",',
        f"    tile_size: {SIZE},",
        f"    columns: {ATLAS_COLS},",
        f"    rows: {ATLAS_ROWS},",
        "    padding: 4,",
        "    materials: [",
    ]
    for m in MATERIALS:
        lines.append(
            "        OverworldMaterial("
            f'id: "{m["id"]}", '
            f'name: "{m["name"]}", '
            f'category: "{m["cat"]}", '
            f'albedo: "voxygen.texture.overworld.{m["id"]}_albedo", '
            f'normal: "voxygen.texture.overworld.{m["id"]}_normal"'
            "),"
        )
    lines.append("    ],")
    lines.append(")")
    (OUT / "manifest.ron").write_text("\n".join(lines) + "\n", encoding="utf-8")


def write_credits() -> None:
    rows = "\n".join(
        f"| {i} | `{m['id']}` | {m['name']} | {m['cat']} | `{m['style']}` |"
        for i, m in enumerate(MATERIALS)
    )
    text = f"""# Overworld texture credits

All overworld block textures in `assets/voxygen/texture/overworld/` are original
procedural art made for Amalgam: The Shattered Realms. No third-party images
are used.

- Generator: `scripts/generate_overworld_textures.py`
- Resolution: {SIZE} x {SIZE} pixels per map
- Files per material: `<id>_albedo.png` (RGB) and `<id>_normal.png`
  (RGB tangent-space normal, alpha = roughness)
- Seed: the SHA-256 hash of the material id, so every material has its own
  pattern and a rerun gives the same result
- Atlas layout: {ATLAS_COLS} columns x {ATLAS_ROWS} rows, 4 px wrapped padding
  per tile, loaded by `voxygen/src/texture_pack.rs`
- Materials: {len(MATERIALS)} of {MAX_MATERIALS} slots
- Old Veloren-style 8-family pack in `assets/voxygen/texture/pbr/` is kept
  only as a fallback when the overworld pack is missing or invalid
- Realm block textures in `assets/voxygen/texture/realms/` are not changed by
  this pass

## Material list (atlas layer index)

| Layer | Id | Name | Category | Style |
|---|---|---|---|---|
{rows}
"""
    (OUT / "CREDITS.md").write_text(text, encoding="utf-8")


# ---------------------------------------------------------------------------
# Previews: small numpy voxel raycaster with albedo + normal maps, a sun and
# sky ambient light to match the game's realistic look mode.
# ---------------------------------------------------------------------------
MAT_INDEX = {m["id"]: i for i, m in enumerate(MATERIALS)}
ALBEDO_TEX: list[np.ndarray] = []
NORMAL_TEX: list[np.ndarray] = []
ROUGH_TEX: list[np.ndarray] = []


def load_textures_for_preview() -> None:
    ALBEDO_TEX.clear()
    NORMAL_TEX.clear()
    ROUGH_TEX.clear()
    for m in MATERIALS:
        a = np.asarray(Image.open(OUT / f"{m['id']}_albedo.png").convert("RGB"), dtype=np.float32) / 255.0
        n = np.asarray(Image.open(OUT / f"{m['id']}_normal.png").convert("RGBA"), dtype=np.float32) / 255.0
        ALBEDO_TEX.append(a)
        NORMAL_TEX.append(n[..., :2] * 2.0 - 1.0)
        ROUGH_TEX.append(n[..., 3])


def update_normal_tex() -> None:
    pass


def look_at(eye, target):
    eye = np.asarray(eye, dtype=np.float32)
    target = np.asarray(target, dtype=np.float32)
    f = target - eye
    f /= np.linalg.norm(f)
    up = np.array([0, 0, 1], dtype=np.float32)
    if abs(float(np.dot(f, up))) > 0.98:
        up = np.array([0, 1, 0], dtype=np.float32)
    r = np.cross(f, up)
    r /= np.linalg.norm(r)
    u = np.cross(r, f)
    return eye, f, r, u


def render_voxels(
    voxels: np.ndarray,
    mats: np.ndarray,
    eye,
    target,
    width: int,
    height: int,
    fov_deg: float,
    ortho_scale: float | None = None,
    sun=(0.35, -0.55, 0.76),
    sky_top=(0.38, 0.56, 0.86),
    sky_horizon=(0.78, 0.85, 0.92),
    fog_density: float = 0.006,
    ambient: float = 0.46,
) -> np.ndarray:
    """Raycast a voxel grid. voxels: bool [nx, ny, nz]; mats: int [nx, ny, nz]."""
    eye, f, r, u = look_at(eye, target)
    xs = (np.arange(width, dtype=np.float32) + 0.5) / width * 2 - 1
    ys = (np.arange(height, dtype=np.float32) + 0.5) / height * 2 - 1
    aspect = width / height
    if ortho_scale is None:
        tan_half = math.tan(math.radians(fov_deg) * 0.5)
        dirs = (
            f[None, None, :]
            + r[None, None, :] * (xs[None, :, None] * aspect * tan_half)
            - u[None, None, :] * (ys[:, None, None] * tan_half)
        )
        origins = np.broadcast_to(eye[None, None, :], dirs.shape).copy()
    else:
        dirs = np.broadcast_to(f[None, None, :], (height, width, 3)).astype(np.float32).copy()
        origins = (
            eye[None, None, :]
            + r[None, None, :] * (xs[None, :, None] * aspect * ortho_scale * 0.5)
            - u[None, None, :] * (ys[:, None, None] * ortho_scale * 0.5)
        ).astype(np.float32)
    dirs = dirs.reshape(-1, 3)
    origins = origins.reshape(-1, 3)
    if ortho_scale is None:
        dirs /= np.linalg.norm(dirs, axis=1, keepdims=True)

    n_pix = width * height
    nx, ny, nz = voxels.shape
    sun = np.asarray(sun, dtype=np.float32)
    sun /= np.linalg.norm(sun)
    eps = 1e-5

    horiz = np.clip(dirs[:, 2] * 1.4 + 0.15, 0, 1)
    bg = (
        np.asarray(sky_horizon, dtype=np.float32)[None, :] * (1 - horiz)[:, None]
        + np.asarray(sky_top, dtype=np.float32)[None, :] * horiz[:, None]
    )

    # Ray-box intersection to find the starting point.
    inv = 1.0 / np.where(np.abs(dirs) < eps, eps, dirs)
    t0 = (np.zeros(3, np.float32)[None, :] - origins) * inv
    t1 = (np.array([nx, ny, nz], np.float32)[None, :] - origins) * inv
    tmin = np.maximum.reduce(np.minimum(t0, t1), axis=1)
    tmax = np.minimum.reduce(np.maximum(t0, t1), axis=1)
    enter = (tmax > np.maximum(tmin, 0)) & np.isfinite(tmin)

    active = np.where(enter)[0]
    d = dirs[active]
    o = origins[active]
    t_start = np.maximum(tmin[active], 0.0) + 1e-4
    pos = o + d * t_start[:, None]
    cell = np.clip(np.floor(pos).astype(np.int32), 0, np.array([nx - 1, ny - 1, nz - 1]))
    step = np.where(d >= 0, 1, -1).astype(np.int32)
    inv_abs = 1.0 / np.maximum(np.abs(d), eps)
    t_delta = inv_abs
    next_bound = cell + (d >= 0)
    t_max = (next_bound - pos) * inv_abs

    hit = np.zeros(len(active), dtype=bool)
    face_axis = np.full(len(active), -1, dtype=np.int32)
    hit_pos = np.zeros((len(active), 3), dtype=np.float32)

    # Starting cells.
    start_solid = voxels[cell[:, 0], cell[:, 1], cell[:, 2]]
    if np.any(start_solid):
        hit |= start_solid
        face_axis[start_solid] = 2
        hit_pos[start_solid] = pos[start_solid]

    pending = np.where(~hit)[0]
    max_steps = int((nx + ny + nz) * 1.6) + 8
    for _ in range(max_steps):
        if len(pending) == 0:
            break
        c = cell[pending]
        st = step[pending]
        tm = t_max[pending]
        axis = np.argmin(tm, axis=1)
        rows = np.arange(len(pending))
        c[rows, axis] += st[rows, axis]
        tm[rows, axis] += t_delta[pending, axis]
        t_max[pending] = tm
        cell[pending] = c
        inside = (
            (c[:, 0] >= 0) & (c[:, 0] < nx)
            & (c[:, 1] >= 0) & (c[:, 1] < ny)
            & (c[:, 2] >= 0) & (c[:, 2] < nz)
        )
        solid = np.zeros(len(pending), dtype=bool)
        solid[inside] = voxels[c[inside, 0], c[inside, 1], c[inside, 2]]
        if np.any(solid):
            hit_idx = pending[solid]
            ax = axis[solid]
            hit[hit_idx] = True
            face_axis[hit_idx] = ax
            t_hit = tm[solid, ax] - t_delta[hit_idx, ax]
            hit_pos[hit_idx] = o[hit_idx] + d[hit_idx] * t_hit[:, None]
        keep = inside & ~solid
        pending = pending[keep]

    out = bg.copy()
    local = np.where(hit)[0]
    if len(local) == 0:
        return (out.reshape(height, width, 3) * 255).astype(np.uint8)

    cells = cell[local]
    ax = face_axis[local]
    normals = np.zeros((len(local), 3), dtype=np.float32)
    rows = np.arange(len(local))
    normals[rows, ax] = -step[local, ax]
    pos_h = hit_pos[local]
    mat_ids = mats[cells[:, 0], cells[:, 1], cells[:, 2]]

    # Face UVs in world units.
    uu = np.where(ax == 0, pos_h[:, 1], pos_h[:, 0])
    vv = np.where(ax == 2, pos_h[:, 1], pos_h[:, 2])
    uu = uu - np.floor(uu)
    vv = vv - np.floor(vv)
    tx = np.clip((uu * SIZE).astype(np.int32), 0, SIZE - 1)
    ty = np.clip(((1.0 - vv) * SIZE).astype(np.int32), 0, SIZE - 1)

    albedo = np.empty((len(local), 3), dtype=np.float32)
    nrm = np.empty((len(local), 3), dtype=np.float32)
    rough = np.empty(len(local), dtype=np.float32)
    for m_id in np.unique(mat_ids):
        sel = mat_ids == m_id
        im = int(m_id)
        albedo[sel] = ALBEDO_TEX[im][ty[sel], tx[sel]]
        ntx = NORMAL_TEX[im][ty[sel], tx[sel]]
        nn = normals[sel]
        ax_s = ax[sel]
        t1 = np.zeros_like(nn)
        t1[ax_s == 0, 1] = 1.0
        t1[ax_s == 1, 0] = 1.0
        t1[ax_s == 2, 0] = 1.0
        t2 = np.cross(nn, t1)
        n3 = nn + t1 * ntx[:, 0:1] * 0.85 + t2 * (-ntx[:, 1:2]) * 0.85
        n3 /= np.maximum(np.linalg.norm(n3, axis=1, keepdims=True), 1e-5)
        nrm[sel] = n3
        rough[sel] = ROUGH_TEX[im][ty[sel], tx[sel]]

    ndl = np.clip(nrm @ sun, 0, 1)
    sun_col = np.array([1.0, 0.96, 0.86], dtype=np.float32)
    sky_col = np.array([0.55, 0.68, 0.86], dtype=np.float32)

    ao = np.ones(len(local), dtype=np.float32)
    for off in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)):
        cc = cells + np.asarray(off, dtype=np.int32)
        inside = (
            (cc[:, 0] >= 0) & (cc[:, 0] < nx) & (cc[:, 1] >= 0) & (cc[:, 1] < ny)
            & (cc[:, 2] >= 0) & (cc[:, 2] < nz)
        )
        occ = np.zeros(len(local), dtype=bool)
        occ[inside] = voxels[cc[inside, 0], cc[inside, 1], cc[inside, 2]]
        ao -= 0.09 * occ.astype(np.float32)
    ao = np.clip(ao, 0.42, 1.0)

    shadow = np.ones(len(local), dtype=np.float32)
    origin_s = pos_h + normals * 0.02
    for k in range(1, 18):
        p = origin_s + sun[None, :] * (k * 0.42)
        ci = np.floor(p).astype(np.int32)
        inside = (
            (ci[:, 0] >= 0) & (ci[:, 0] < nx) & (ci[:, 1] >= 0) & (ci[:, 1] < ny)
            & (ci[:, 2] >= 0) & (ci[:, 2] < nz)
        )
        occ = np.zeros(len(local), dtype=bool)
        occ[inside] = voxels[ci[inside, 0], ci[inside, 1], ci[inside, 2]]
        shadow = np.where(occ, np.minimum(shadow, 0.62), shadow)

    light = ambient * sky_col[None, :] * ao[:, None] + sun_col[None, :] * (ndl * shadow)[:, None] * 0.95
    lit = albedo * light
    dist = np.linalg.norm(pos_h - o[local], axis=1)
    fog = 1 - np.exp(-dist * fog_density)
    lit = lit * (1 - fog[:, None]) + np.asarray(sky_horizon, dtype=np.float32)[None, :] * fog[:, None]
    out[active[local]] = np.clip(lit, 0, 1)
    return (out.reshape(height, width, 3) * 255 + 0.5).astype(np.uint8)




def make_preview_textures() -> None:
    load_textures_for_preview()


def render_block_grid() -> None:
    """Preview 1: 8x8 block grid with one block of each material."""
    load_textures_for_preview()
    nx, ny = 8, 8
    nz = 2
    voxels = np.zeros((nx, ny, nz), dtype=bool)
    mats = np.zeros((nx, ny, nz), dtype=np.int32)
    # One flat block of each material, so every tile is readable.
    order = list(range(len(MATERIALS)))
    for i, m_id in enumerate(order):
        x = i % nx
        y = 7 - (i // nx)
        voxels[x, y, 0] = True
        mats[x, y, 0] = m_id
    img = render_voxels(
        voxels, mats,
        eye=(nx * 0.5 - 0.5, -6.5, 11.5),
        target=(nx * 0.5 - 0.5, ny * 0.5 - 0.5, 0.0),
        width=1600, height=1000,
        fov_deg=38,
        sun=(0.42, -0.5, 0.76),
        fog_density=0.0,
        ambient=0.62,
    )
    out = Image.fromarray(img, "RGB")
    draw = ImageDraw.Draw(out)
    try:
        font = ImageFont.truetype("arial.ttf", 17)
    except Exception:
        font = ImageFont.load_default()
    draw.rectangle([0, 0, 1600, 40], fill=(18, 20, 26))
    draw.text((16, 9), f"Amalgam overworld textures - {len(MATERIALS)} unique materials, 512x512 albedo + normal, game-style sun and sky light", fill=(236, 232, 222), font=font)
    out.save(PREVIEWS / "overworld_textures_preview.png", optimize=True)
    print("wrote", PREVIEWS / "overworld_textures_preview.png")


def render_scene() -> None:
    """Preview 2: eye-height view of grass, dirt, stone and a tree trunk."""
    load_textures_for_preview()
    nx, ny, nz = 44, 44, 28
    voxels = np.zeros((nx, ny, nz), dtype=bool)
    mats = np.zeros((nx, ny, nz), dtype=np.int32)
    grass = MAT_INDEX["grass_top"]
    grass_side = MAT_INDEX["grass_side"]
    dirt = MAT_INDEX["dirt"]
    stone = MAT_INDEX["stone"]
    log = MAT_INDEX["log_oak"]
    leaves = MAT_INDEX["leaves_oak"]
    sand = MAT_INDEX["sand"]

    rng = np.random.default_rng(7)
    def h_at(x, y):
        base = 5 + 1.4 * math.sin(x * 0.28) * math.cos(y * 0.24) + 0.8 * math.sin((x + y) * 0.17)
        return int(round(3 + base))

    for x in range(nx):
        for y in range(ny):
            h = h_at(x, y)
            for z in range(0, min(h, nz)):
                voxels[x, y, z] = True
                if z == h - 1:
                    mats[x, y, z] = grass
                elif z >= h - 3:
                    mats[x, y, z] = dirt
                elif z >= h - 6:
                    mats[x, y, z] = dirt if (x * 3 + y * 5) % 7 < 3 else stone
                else:
                    mats[x, y, z] = stone
    # Stone outcrop on the right.
    for x in range(28, 36):
        for y in range(16, 28):
            for z in range(0, 12):
                d = ((x - 32) / 4.5) ** 2 + ((y - 22) / 5.5) ** 2 + ((z - 4) / 7.0) ** 2
                if d < 1.0:
                    voxels[x, y, z] = True
                    mats[x, y, z] = stone if z > 3 else dirt
    # Tree trunk and canopy.
    tx, ty = 19, 16
    base_h = h_at(tx, ty)
    for z in range(base_h, base_h + 9):
        voxels[tx, ty, z] = True
        mats[tx, ty, z] = log
        voxels[tx + 1, ty, z] = True
        mats[tx + 1, ty, z] = log
        voxels[tx, ty + 1, z] = True
        mats[tx + 1, ty + 1, z] = log
    for x in range(tx - 4, tx + 6):
        for y in range(ty - 4, ty + 6):
            for z in range(base_h + 7, base_h + 13):
                d = ((x - tx - 0.5) / 4.2) ** 2 + ((y - ty - 0.5) / 4.2) ** 2 + ((z - base_h - 9.5) / 3.2) ** 2
                if d < 1.0 and (x * 7 + y * 13 + z * 5) % 11 != 0:
                    voxels[x, y, z] = True
                    mats[x, y, z] = leaves
    # Small sand patch on the left near the camera.
    for x in range(8, 16):
        for y in range(6, 13):
            h = h_at(x, y)
            voxels[x, y, h - 1] = True
            mats[x, y, h - 1] = sand
    # Raised dirt bank in the middle ground so the dirt side is visible.
    for x in range(25, 35):
        for y in range(11, 14):
            h = h_at(x, y)
            for z in range(h, h + 2):
                voxels[x, y, z] = True
                mats[x, y, z] = grass if z == h + 1 else dirt
    # Cut a little edge of dirt/stone wall to show layers.
    for y in range(28, 33):
        for x in range(6, 14):
            for z in range(0, h_at(x, y)):
                voxels[x, y, z] = False

    cam_z = h_at(22, 6) + 1.75
    img = render_voxels(
        voxels, mats,
        eye=(22.0, 6.0, cam_z),
        target=(24.0, 20.0, cam_z - 1.2),
        width=1600, height=1000,
        fov_deg=62,
        sun=(0.42, -0.48, 0.76),
        sky_top=(0.30, 0.50, 0.86),
        sky_horizon=(0.74, 0.84, 0.94),
        fog_density=0.012,
    )
    out = Image.fromarray(img, "RGB")
    draw = ImageDraw.Draw(out)
    try:
        font = ImageFont.truetype("arial.ttf", 17)
    except Exception:
        font = ImageFont.load_default()
    draw.rectangle([0, 0, 1600, 40], fill=(18, 20, 26))
    draw.text((16, 9), "Amalgam overworld textures - player eye-height scene: grass, dirt, stone and an oak trunk", fill=(236, 232, 222), font=font)
    out.save(PREVIEWS / "overworld_scene_preview.png", optimize=True)
    print("wrote", PREVIEWS / "overworld_scene_preview.png")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--textures", action="store_true", help="only generate the texture files and manifest")
    parser.add_argument("--previews", action="store_true", help="only render the preview pictures")
    args = parser.parse_args()
    if not args.previews:
        generate_textures()
    if not args.textures:
        PREVIEWS.mkdir(parents=True, exist_ok=True)
        render_block_grid()
        render_scene()


if __name__ == "__main__":
    main()
