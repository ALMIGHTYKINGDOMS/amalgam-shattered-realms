"""Generate the Amalgam overworld block texture pack.

Every block type has an exact face table: its own top, bottom and side layer.
Each layer is generated in 2 texture variants (seeded), and the terrain shader
adds position-picked rotation/mirror variants on top. Sources are 512x512 JPG
maps: albedo, tangent-space normal and a separate roughness map.

Generated files:
  assets/voxygen/texture/overworld/<layer>_v<n>_albedo.jpg
  assets/voxygen/texture/overworld/<layer>_v<n>_normal.jpg
  assets/voxygen/texture/overworld/<layer>_v<n>_roughness.jpg
  assets/voxygen/texture/overworld/manifest.ron
  assets/voxygen/texture/overworld/CREDITS.md
  voxygen/src/mesh/overworld_materials.rs  (exact block type lookup)
  assets/voxygen/shaders/terrain-frag.glsl (generated face table block)
  docs/previews/overworld_textures_preview.png
  docs/previews/overworld_scene_preview.png
  docs/previews/overworld_closeup_preview.png

Run from the repository root:
    python scripts/generate_overworld_textures.py
    python scripts/generate_overworld_textures.py --textures
    python scripts/generate_overworld_textures.py --previews
"""

from __future__ import annotations

import argparse
import hashlib
import math
import re
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "assets" / "voxygen" / "texture" / "overworld"
PREVIEWS = ROOT / "docs" / "previews"
RUST_OUT = ROOT / "voxygen" / "src" / "mesh" / "overworld_materials.rs"
SHADER = ROOT / "assets" / "voxygen" / "shaders" / "terrain-frag.glsl"
SIZE = 512
ATLAS_COLS = 16
ATLAS_ROWS = 19
ATLAS_TILE = 256
ATLAS_PAD = 2
VARIANTS = 2
MAX_LAYERS = ATLAS_COLS * ATLAS_ROWS


def L(layer_id, style, base, **kw):
    spec = {"id": layer_id, "style": style, "base": base, "rough": 0.8}
    spec.update(kw)
    return spec


# ---------------------------------------------------------------------------
# Layer catalog. Each layer becomes VARIANTS atlas tiles.
# ---------------------------------------------------------------------------
LAYERS: list[dict] = [
    # Ground
    L("grass_top", "grass_top", (92, 132, 58), accent=(128, 164, 76), normal_strength=2.2, rough=0.86),
    L("grass_side", "grass_side", (108, 82, 56), accent=(88, 128, 54), normal_strength=2.6, rough=0.88),
    L("grass_bottom", "soil", (100, 74, 50), pebbles=30, detail=0.5, rough=0.9),
    L("dirt_top", "soil", (112, 82, 56), pebbles=34, detail=0.5, rough=0.92),
    L("dirt_side", "soil", (108, 80, 54), pebbles=20, detail=0.55, rough=0.92),
    L("dirt_bottom", "soil", (96, 72, 50), pebbles=22, detail=0.7, rough=0.94),
    L("coarse_dirt", "soil", (98, 72, 50), pebbles=64, detail=0.9, rough=0.94),
    L("mud", "mud", (72, 58, 44), rough=0.42),
    L("clay", "clay", (156, 134, 116), rough=0.7),
    L("sand_top", "sand", (208, 190, 142), rough=0.86),
    L("sand_side", "sand", (196, 176, 130), rough=0.88),
    L("sand_desert", "sand", (190, 144, 96), rough=0.86),
    L("gravel", "gravel", (132, 128, 122), rough=0.88),
    L("water_edge", "water_edge", (150, 140, 112), rough=0.35, wet=True),
    L("moss", "moss", (72, 108, 48), rough=0.9),
    L("path_top", "path", (150, 130, 104), rough=0.86),
    L("path_side", "path_side", (118, 92, 66), rough=0.9),
    L("farmland_top", "farmland", (78, 56, 38), rough=0.74),
    L("farmland_side", "farmland_side", (104, 78, 54), rough=0.9),
    L("crop_soil", "crop_soil", (70, 50, 34), rough=0.78),
    L("snow_top", "snow", (232, 238, 246), rough=0.5),
    L("snow_side", "snow_side", (112, 86, 60), accent=(226, 234, 244), rough=0.6),
    L("snow_bottom", "snow", (214, 224, 236), rough=0.6, packed=True),
    L("snow_packed", "snow", (214, 224, 236), rough=0.58, packed=True),
    L("ice", "ice", (150, 192, 222), rough=0.14),

    # Stone
    L("stone_top", "stone", (128, 130, 134), pits=0.6, cracks=0.15, rough=0.72),
    L("stone_side", "stone", (126, 128, 132), pits=0.45, cracks=0.35, strata=0.25, rough=0.74),
    L("stone_bottom", "stone", (116, 118, 122), pits=0.7, cracks=0.2, rough=0.78),
    L("stone_dark_top", "stone", (72, 72, 78), pits=0.45, cracks=0.5, rough=0.62),
    L("stone_dark_side", "stone", (68, 68, 74), pits=0.35, cracks=0.7, strata=0.3, rough=0.64),
    L("stone_cold_top", "stone", (118, 138, 160), pits=0.55, strata=0.35, rough=0.68),
    L("stone_cold_side", "stone", (112, 132, 154), pits=0.4, strata=0.6, cracks=0.2, rough=0.7),
    L("stone_warm_top", "stone", (170, 140, 106), pits=0.4, strata=0.7, rough=0.8),
    L("stone_warm_side", "stone", (164, 134, 100), pits=0.3, strata=0.9, rough=0.82),
    L("stone_deep_top", "stone", (90, 94, 110), pits=0.5, cracks=0.4, strata=0.5, rough=0.66),
    L("stone_deep_side", "stone", (84, 88, 104), pits=0.35, cracks=0.3, strata=0.7, rough=0.68),
    L("weak_rock", "stone", (136, 126, 110), pits=0.7, cracks=1.0, rough=0.82),
    L("glowing_rock", "glowing_rock", (58, 56, 62), accent=(255, 138, 46), rough=0.6),
    L("granite", "granite", (150, 142, 132), rough=0.7),
    L("obsidian", "obsidian", (30, 26, 40), rough=0.28),
    L("cobble", "cobble", (124, 120, 112), rough=0.84),
    L("stone_mossy", "stone_mossy", (122, 124, 122), accent=(74, 108, 48), rough=0.8),
    L("stone_bricks_top", "stone_bricks", (138, 136, 132), rough=0.82),
    L("stone_bricks_side", "stone_bricks", (134, 132, 128), rough=0.84),
    L("stone_bricks_bottom", "stone_bricks", (122, 120, 116), rough=0.86),
    L("bricks_top", "bricks", (152, 82, 62), rough=0.84),
    L("bricks_side", "bricks", (148, 80, 60), rough=0.84),
    L("bricks_bottom", "bricks", (132, 72, 56), rough=0.86),
    L("plaster", "plaster", (210, 200, 180), rough=0.78),
    L("roof_tiles_top", "roof_tiles", (138, 76, 62), rough=0.7),
    L("roof_tiles_side", "roof_tiles", (128, 70, 58), rough=0.72),
    L("thatch_top", "thatch", (176, 146, 86), rough=0.9),
    L("thatch_side", "thatch", (166, 138, 82), rough=0.9),
    L("straw", "straw", (206, 178, 102), rough=0.9),
    L("hay", "hay", (192, 164, 88), rough=0.92),
    L("wattle", "wattle", (146, 112, 68), rough=0.88),

    # Logs: bark side + ring end for each species
    L("log_oak", "bark", (96, 68, 42), pattern="furrow", rough=0.9),
    L("log_oak_end", "log_ring", (96, 68, 42), rough=0.86),
    L("log_pine", "bark", (86, 58, 40), pattern="plates", rough=0.88),
    L("log_pine_end", "log_ring", (86, 58, 40), rough=0.84),
    L("log_birch", "bark", (216, 206, 190), pattern="birch", rough=0.7),
    L("log_birch_end", "log_ring", (216, 206, 190), rough=0.76),
    L("log_palm", "bark", (140, 112, 74), pattern="rings", rough=0.86),
    L("log_palm_end", "log_ring", (140, 112, 74), rough=0.84),
    L("log_acacia", "bark", (122, 98, 72), pattern="plates", rough=0.84),
    L("log_acacia_end", "log_ring", (122, 98, 72), rough=0.82),
    L("log_redwood", "bark", (118, 62, 42), pattern="fibre", rough=0.88),
    L("log_redwood_end", "log_ring", (118, 62, 42), rough=0.84),
    L("log_frostpine", "bark", (104, 118, 132), pattern="furrow", rough=0.8),
    L("log_frostpine_end", "log_ring", (104, 118, 132), rough=0.8),
    L("log_dead", "bark", (128, 120, 108), pattern="cracked", rough=0.92),
    L("log_dead_end", "log_ring", (128, 120, 108), rough=0.9),

    # Planks (side + rotated variant)
    L("planks_oak", "planks", (158, 118, 70), boards=6, rough=0.72),
    L("planks_oak_rot", "planks_rot", (158, 118, 70), boards=6, rough=0.72),
    L("planks_dark", "planks", (96, 64, 44), boards=7, rough=0.76),
    L("planks_dark_rot", "planks_rot", (96, 64, 44), boards=7, rough=0.76),
    L("planks_light", "planks", (196, 166, 122), boards=5, rough=0.7),
    L("planks_light_rot", "planks_rot", (196, 166, 122), boards=5, rough=0.7),

    # Leaf clusters (albedo alpha = leaf mask, used as cutout)
    L("leaves_oak", "leaf_cluster", (58, 108, 44), accent=(94, 146, 62), rough=0.8),
    L("leaves_pine", "leaf_cluster", (34, 82, 62), accent=(64, 112, 76), rough=0.82),
    L("leaves_palm", "leaf_cluster", (70, 136, 52), accent=(110, 164, 68), rough=0.78),
    L("leaves_cherry", "leaf_cluster", (188, 112, 124), accent=(224, 150, 158), rough=0.78),
    L("leaves_autumn", "leaf_cluster", (156, 92, 36), accent=(206, 126, 46), rough=0.8),
    L("leaves_frostpine", "leaf_cluster", (74, 104, 132), accent=(128, 160, 190), rough=0.74),
    L("leaves_mangrove", "leaf_cluster", (60, 92, 38), accent=(92, 122, 54), rough=0.82),
    L("glowing_mushroom", "mushroom", (44, 54, 62), accent=(88, 222, 210), rough=0.6),

    # Ores as block faces
    L("ore_coal", "ore", (122, 122, 126), mineral=(20, 20, 24), glow=0.0, rough=0.78),
    L("ore_copper", "ore", (122, 122, 126), mineral=(198, 112, 62), glow=0.0, rough=0.55),
    L("ore_iron", "ore", (122, 122, 126), mineral=(180, 158, 140), glow=0.0, rough=0.62),
    L("ore_tin", "ore", (122, 122, 126), mineral=(176, 184, 192), glow=0.0, rough=0.54),
    L("ore_silver", "ore", (122, 122, 126), mineral=(224, 228, 236), glow=0.0, rough=0.38),
    L("ore_gold", "ore", (122, 122, 126), mineral=(236, 194, 66), glow=0.0, rough=0.32),
    L("ore_cobalt", "ore", (122, 122, 126), mineral=(58, 102, 208), glow=0.0, rough=0.5),
    L("ore_velorite", "ore", (118, 118, 124), mineral=(182, 92, 236), glow=0.75, rough=0.44),
    L("ore_lodestone", "ore", (122, 122, 126), mineral=(120, 92, 78), glow=0.0, rough=0.8),
    L("ore_bloodstone", "ore", (122, 122, 126), mineral=(156, 28, 40), glow=0.25, rough=0.48),
    L("gem_amethyst", "gem", (114, 114, 120), mineral=(156, 92, 206), rough=0.3),
    L("gem_ruby", "gem", (114, 114, 120), mineral=(198, 34, 52), rough=0.28),

    # Building: metal, glass, wool, cloth
    L("metal_iron", "metal", (196, 196, 200), rough=0.3),
    L("metal_gold", "metal", (232, 192, 72), rough=0.22),
    L("metal_copper", "metal", (196, 118, 66), rough=0.28),
    L("metal_steel", "metal", (150, 154, 160), rough=0.26),
    L("glass", "glass", (186, 214, 228), rough=0.08),
    L("wool_white", "wool", (220, 214, 200), rough=0.94),
    L("wool_red", "wool", (150, 44, 40), rough=0.94),
    L("wool_blue", "wool", (48, 70, 130), rough=0.94),
    L("cloth", "cloth", (176, 154, 120), rough=0.9),

    # Noble castle, jail and festival block faces. Every block type has its own
    # top, bottom and side layer, so no two types share a texture sheet.
    L("noble_castle_stone_top", "noble_stone", (134, 133, 128), accent=(88, 86, 82), pattern="ashlar", rows=4, cols=2, cracks=0.6, rough=0.78),
    L("noble_castle_stone_bottom", "noble_stone", (112, 112, 110), accent=(72, 70, 68), pattern="ashlar", rows=4, cols=2, cracks=0.8, rough=0.86),
    L("noble_castle_stone_side", "noble_stone", (124, 125, 122), accent=(80, 78, 76), pattern="ashlar", rows=4, cols=2, cracks=0.5, weather=0.45, rough=0.8),
    L("noble_dressed_stone_top", "noble_stone", (152, 146, 134), accent=(100, 94, 86), pattern="dressed", rows=2, cols=2, rough=0.6),
    L("noble_dressed_stone_bottom", "noble_stone", (128, 124, 114), accent=(84, 80, 74), pattern="dressed", rows=2, cols=2, rough=0.7),
    L("noble_dressed_stone_side", "noble_stone", (140, 136, 124), accent=(92, 88, 80), pattern="dressed", rows=2, cols=2, rough=0.68),
    L("noble_tower_stone_top", "noble_stone", (122, 122, 120), accent=(82, 80, 78), pattern="tower", rows=5, cols=2, cracks=0.5, rough=0.8),
    L("noble_tower_stone_bottom", "noble_stone", (102, 102, 102), accent=(68, 66, 66), pattern="tower", rows=5, cols=2, cracks=0.6, rough=0.86),
    L("noble_tower_stone_side", "noble_stone", (114, 116, 116), accent=(76, 76, 76), pattern="tower", rows=6, cols=2, cracks=0.4, weather=0.5, rough=0.8),
    L("noble_battlement_top", "noble_stone", (128, 126, 120), accent=(82, 80, 78), pattern="battlement_top", rows=2, cols=2, cracks=0.5, rough=0.78),
    L("noble_battlement_bottom", "noble_stone", (108, 106, 102), accent=(70, 68, 66), pattern="ashlar", rows=3, cols=2, cracks=0.6, rough=0.86),
    L("noble_battlement_side", "noble_stone", (120, 118, 112), accent=(78, 76, 74), pattern="battlement_side", rows=4, cols=2, cracks=0.4, weather=0.4, rough=0.8),
    L("noble_arrow_slit_top", "noble_stone", (138, 134, 126), accent=(86, 84, 80), pattern="ashlar", rows=4, cols=2, cracks=0.5, rough=0.8),
    L("noble_arrow_slit_bottom", "noble_stone", (114, 112, 108), accent=(72, 70, 68), pattern="ashlar", rows=4, cols=2, cracks=0.7, rough=0.86),
    L("noble_arrow_slit_side", "noble_stone", (134, 130, 122), accent=(84, 82, 78), pattern="slit", rows=4, cols=2, cracks=0.3, rough=0.78),
    L("noble_gate_metal_top", "noble_gate", (72, 68, 64), accent=(158, 162, 170), wood=(94, 68, 46), pattern="gate_top", rough=0.5),
    L("noble_gate_metal_bottom", "noble_gate", (64, 62, 60), accent=(140, 144, 152), wood=(82, 60, 42), pattern="gate_bottom", rough=0.56),
    L("noble_gate_metal_side", "noble_gate", (70, 66, 62), accent=(166, 170, 178), wood=(90, 66, 44), pattern="gate_side", rough=0.5),
    L("noble_jail_bars_top", "noble_bars", (36, 36, 40), accent=(124, 128, 136), backing=(60, 58, 56), pattern="bars_top", rough=0.52),
    L("noble_jail_bars_bottom", "noble_bars", (44, 42, 42), accent=(100, 104, 112), backing=(54, 52, 50), pattern="bars_bottom", rough=0.62),
    L("noble_jail_bars_side", "noble_bars", (34, 35, 39), accent=(132, 136, 144), backing=(64, 62, 60), pattern="bars_side", rough=0.5),
    L("noble_jail_floor_top", "noble_stone", (94, 86, 74), accent=(58, 52, 44), pattern="jailfloor", rows=3, cols=3, cracks=0.7, straw=(178, 152, 74), rough=0.84),
    L("noble_jail_floor_bottom", "noble_stone", (72, 66, 58), accent=(46, 42, 38), pattern="ashlar", rows=3, cols=3, cracks=0.8, rough=0.9),
    L("noble_jail_floor_side", "noble_stone", (86, 80, 70), accent=(52, 48, 42), pattern="ashlar", rows=3, cols=2, cracks=0.7, rough=0.86),
    L("noble_jail_wall_top", "noble_stone", (78, 76, 74), accent=(46, 46, 48), pattern="jailwall", rows=4, cols=2, cracks=0.8, rough=0.86),
    L("noble_jail_wall_bottom", "noble_stone", (62, 60, 60), accent=(38, 38, 40), pattern="jailwall", rows=4, cols=2, cracks=0.9, rough=0.9),
    L("noble_jail_wall_side", "noble_stone", (72, 70, 70), accent=(42, 42, 44), pattern="jailwall", rows=5, cols=2, cracks=0.7, weather=0.5, rough=0.88),
    L("festival_banner_cloth_top", "noble_cloth", (178, 42, 50), accent=(238, 194, 86), accent2=(248, 228, 170), pattern="banner_top", rough=0.88),
    L("festival_banner_cloth_bottom", "noble_cloth", (148, 32, 40), accent=(214, 170, 70), accent2=(232, 208, 150), pattern="banner_bottom", rough=0.9),
    L("festival_banner_cloth_side", "noble_cloth", (170, 36, 46), accent=(232, 182, 74), accent2=(246, 222, 164), pattern="banner", rough=0.87),
    L("festival_stall_wood_top", "noble_wood", (152, 108, 66), accent=(204, 160, 104), paint=(178, 44, 52), pattern="stall_top", rough=0.72),
    L("festival_stall_wood_bottom", "noble_wood", (122, 86, 52), accent=(172, 132, 84), paint=(154, 38, 46), pattern="stall_bottom", rough=0.8),
    L("festival_stall_wood_side", "noble_wood", (142, 98, 58), accent=(196, 150, 94), paint=(182, 46, 54), pattern="stall_side", rough=0.74),
    L("festival_stall_roof_top", "noble_cloth", (190, 78, 66), accent=(232, 216, 182), accent2=(120, 38, 34), pattern="awning", rough=0.86),
    L("festival_stall_roof_bottom", "noble_cloth", (160, 64, 56), accent=(214, 198, 168), accent2=(104, 34, 30), pattern="awning", rough=0.9),
    L("festival_stall_roof_side", "noble_cloth", (180, 72, 62), accent=(226, 210, 178), accent2=(112, 36, 32), pattern="awning", rough=0.87),
    L("festival_post_top", "noble_wood", (166, 128, 80), accent=(236, 194, 92), paint=(186, 46, 54), pattern="post_top", rough=0.68),
    L("festival_post_bottom", "noble_wood", (126, 94, 58), accent=(196, 156, 88), paint=(152, 38, 46), pattern="post_bottom", rough=0.78),
    L("festival_post_side", "noble_wood", (158, 122, 76), accent=(236, 192, 88), paint=(190, 48, 56), pattern="post_side", rough=0.7),
    L("festival_bunting_top", "noble_cloth", (76, 64, 54), accent=(184, 44, 52), accent2=(206, 184, 138), pattern="bunting", rough=0.9),
    L("festival_bunting_bottom", "noble_cloth", (62, 52, 44), accent=(150, 36, 44), accent2=(164, 146, 112), pattern="bunting", rough=0.92),
    L("festival_bunting_side", "noble_cloth", (68, 58, 48), accent=(190, 48, 56), accent2=(216, 192, 142), pattern="bunting", rough=0.88),
]

assert len(LAYERS) * VARIANTS <= MAX_LAYERS, (len(LAYERS), MAX_LAYERS)
LAYER_INDEX = {layer["id"]: i for i, layer in enumerate(LAYERS)}
assert len(LAYER_INDEX) == len(LAYERS)

# ---------------------------------------------------------------------------
# Block type table: each block type names its own top, bottom, side layer and
# an optional rotated side layer. No colour rule is used by the shader.
# `match` lists exact block identities for the Rust lookup (kind, rgb) or
# sprite names. Kinds are BlockKind byte values:
#   0x10 Rock, 0x11 WeakRock, 0x13 GlowingRock, 0x14 GlowingWeakRock,
#   0x20 Grass, 0x21 Snow, 0x22 ArtSnow, 0x30 Earth, 0x31 Sand,
#   0x40 Wood, 0x41 Leaves, 0x42 GlowingMushroom, 0x43 Ice,
#   0x44 ArtLeaves, 0xFE Misc.
# ---------------------------------------------------------------------------
BLOCK_TYPES: list[dict] = [
    {"id": "grass", "name": "Grass Block", "top": "grass_top", "bottom": "grass_bottom", "side": "grass_side",
     "exact": [(0x20, (65, 105, 53))]},
    {"id": "dirt", "name": "Dirt", "top": "dirt_top", "bottom": "dirt_bottom", "side": "dirt_side",
     "exact": [(0x30, (91, 63, 43))]},
    {"id": "coarse_dirt", "name": "Coarse Dirt", "top": "coarse_dirt", "bottom": "coarse_dirt", "side": "coarse_dirt"},
    {"id": "mud", "name": "Mud", "top": "mud", "bottom": "mud", "side": "mud"},
    {"id": "clay", "name": "Clay", "top": "clay", "bottom": "clay", "side": "clay"},
    {"id": "sand", "name": "Sand", "top": "sand_top", "bottom": "sand_top", "side": "sand_side",
     "exact": [(0x31, (192, 164, 105))]},
    {"id": "sand_desert", "name": "Desert Sand", "top": "sand_desert", "bottom": "sand_desert", "side": "sand_desert"},
    {"id": "gravel", "name": "Gravel", "top": "gravel", "bottom": "gravel", "side": "gravel"},
    {"id": "water_edge", "name": "Wet Shore", "top": "water_edge", "bottom": "water_edge", "side": "water_edge"},
    {"id": "moss", "name": "Moss", "top": "moss", "bottom": "moss", "side": "moss"},
    {"id": "path", "name": "Dirt Path", "top": "path_top", "bottom": "dirt_bottom", "side": "path_side"},
    {"id": "farmland", "name": "Farmland", "top": "farmland_top", "bottom": "dirt_bottom", "side": "farmland_side",
     "exact": [(0x30, (120, 76, 48))]},
    {"id": "crop_soil", "name": "Crop Soil", "top": "crop_soil", "bottom": "crop_soil", "side": "crop_soil"},

    {"id": "snow", "name": "Snow Block", "top": "snow_top", "bottom": "snow_bottom", "side": "snow_side",
     "exact": [(0x21, (238, 242, 248))]},
    {"id": "snow_packed", "name": "Packed Snow", "top": "snow_packed", "bottom": "snow_packed", "side": "snow_packed"},
    {"id": "ice", "name": "Ice", "top": "ice", "bottom": "ice", "side": "ice",
     "exact": [(0x43, (154, 205, 226))]},

    {"id": "stone", "name": "Stone", "top": "stone_top", "bottom": "stone_bottom", "side": "stone_side",
     "rotated": True, "exact": [(0x10, (105, 109, 116))]},
    {"id": "stone_dark", "name": "Dark Basalt", "top": "stone_dark_top", "bottom": "stone_dark_side", "side": "stone_dark_side", "rotated": True},
    {"id": "stone_cold", "name": "Cold Stone", "top": "stone_cold_top", "bottom": "stone_cold_side", "side": "stone_cold_side", "rotated": True},
    {"id": "stone_warm", "name": "Warm Sandstone", "top": "stone_warm_top", "bottom": "stone_warm_side", "side": "stone_warm_side", "rotated": True},
    {"id": "stone_deep", "name": "Deep Slate", "top": "stone_deep_top", "bottom": "stone_deep_side", "side": "stone_deep_side", "rotated": True},
    {"id": "weak_rock", "name": "Cracked Rock", "top": "weak_rock", "bottom": "weak_rock", "side": "weak_rock", "rotated": True},
    {"id": "glowing_rock", "name": "Glowing Rock", "top": "glowing_rock", "bottom": "glowing_rock", "side": "glowing_rock"},
    {"id": "granite", "name": "Granite", "top": "granite", "bottom": "granite", "side": "granite", "rotated": True},
    {"id": "obsidian", "name": "Obsidian", "top": "obsidian", "bottom": "obsidian", "side": "obsidian", "rotated": True},
    {"id": "cobble", "name": "Cobblestone", "top": "cobble", "bottom": "cobble", "side": "cobble", "rotated": True},
    {"id": "stone_mossy", "name": "Mossy Stone", "top": "stone_mossy", "bottom": "stone_mossy", "side": "stone_mossy", "rotated": True},
    {"id": "stone_bricks", "name": "Stone Bricks", "top": "stone_bricks_top", "bottom": "stone_bricks_bottom", "side": "stone_bricks_side", "rotated": True},
    {"id": "bricks", "name": "Bricks", "top": "bricks_top", "bottom": "bricks_bottom", "side": "bricks_side", "rotated": True},
    {"id": "plaster", "name": "Plaster", "top": "plaster", "bottom": "plaster", "side": "plaster"},
    {"id": "roof_tiles", "name": "Roof Tiles", "top": "roof_tiles_top", "bottom": "roof_tiles_top", "side": "roof_tiles_side", "rotated": True},
    {"id": "thatch", "name": "Thatch", "top": "thatch_top", "bottom": "thatch_side", "side": "thatch_side"},
    {"id": "straw", "name": "Straw", "top": "straw", "bottom": "straw", "side": "straw"},
    {"id": "hay", "name": "Hay", "top": "hay", "bottom": "hay", "side": "hay"},
    {"id": "wattle", "name": "Woven Wattle", "top": "wattle", "bottom": "wattle", "side": "wattle"},

    {"id": "log_oak", "name": "Oak Log", "top": "log_oak_end", "bottom": "log_oak_end", "side": "log_oak",
     "exact": [(0x40, (60, 30, 0))]},
    {"id": "log_pine", "name": "Pine Log", "top": "log_pine_end", "bottom": "log_pine_end", "side": "log_pine"},
    {"id": "log_birch", "name": "Birch Log", "top": "log_birch_end", "bottom": "log_birch_end", "side": "log_birch",
     "exact": [(0x40, (220, 170, 160))]},
    {"id": "log_palm", "name": "Palm Log", "top": "log_palm_end", "bottom": "log_palm_end", "side": "log_palm"},
    {"id": "log_acacia", "name": "Acacia Log", "top": "log_acacia_end", "bottom": "log_acacia_end", "side": "log_acacia",
     "exact": [(0x40, (110, 55, 10))]},
    {"id": "log_redwood", "name": "Redwood Log", "top": "log_redwood_end", "bottom": "log_redwood_end", "side": "log_redwood",
     "exact": [(0x40, (80, 40, 10))]},
    {"id": "log_frostpine", "name": "Frostpine Log", "top": "log_frostpine_end", "bottom": "log_frostpine_end", "side": "log_frostpine"},
    {"id": "log_dead", "name": "Dead Log", "top": "log_dead_end", "bottom": "log_dead_end", "side": "log_dead"},

    {"id": "planks_oak", "name": "Oak Planks", "top": "planks_oak", "bottom": "planks_oak", "side": "planks_oak",
     "rotated_layer": "planks_oak_rot", "exact": [(0x40, (126, 84, 52)), (0x40, (150, 110, 60)), (0x40, (110, 70, 50))]},
    {"id": "planks_dark", "name": "Dark Planks", "top": "planks_dark", "bottom": "planks_dark", "side": "planks_dark",
     "rotated_layer": "planks_dark_rot", "exact": [(0x40, (95, 60, 45)), (0x40, (100, 75, 50))]},
    {"id": "planks_light", "name": "Light Planks", "top": "planks_light", "bottom": "planks_light", "side": "planks_light",
     "rotated_layer": "planks_light_rot", "exact": [(0x40, (175, 135, 75))]},

    {"id": "leaves_oak", "name": "Oak Leaves", "top": "leaves_oak", "bottom": "leaves_oak", "side": "leaves_oak", "cutout": True, "rotated": True},
    {"id": "leaves_pine", "name": "Pine Leaves", "top": "leaves_pine", "bottom": "leaves_pine", "side": "leaves_pine", "cutout": True, "rotated": True},
    {"id": "leaves_palm", "name": "Palm Leaves", "top": "leaves_palm", "bottom": "leaves_palm", "side": "leaves_palm", "cutout": True, "rotated": True},
    {"id": "leaves_cherry", "name": "Cherry Leaves", "top": "leaves_cherry", "bottom": "leaves_cherry", "side": "leaves_cherry", "cutout": True, "rotated": True},
    {"id": "leaves_autumn", "name": "Autumn Leaves", "top": "leaves_autumn", "bottom": "leaves_autumn", "side": "leaves_autumn", "cutout": True, "rotated": True},
    {"id": "leaves_frostpine", "name": "Frostpine Leaves", "top": "leaves_frostpine", "bottom": "leaves_frostpine", "side": "leaves_frostpine", "cutout": True, "rotated": True},
    {"id": "leaves_mangrove", "name": "Mangrove Leaves", "top": "leaves_mangrove", "bottom": "leaves_mangrove", "side": "leaves_mangrove", "cutout": True, "rotated": True},
    {"id": "glowing_mushroom", "name": "Glowing Mushroom", "top": "glowing_mushroom", "bottom": "glowing_mushroom", "side": "glowing_mushroom"},

    {"id": "ore_coal", "name": "Coal Ore", "top": "ore_coal", "bottom": "ore_coal", "side": "ore_coal", "rotated": True, "sprite": "Coal"},
    {"id": "ore_copper", "name": "Copper Ore", "top": "ore_copper", "bottom": "ore_copper", "side": "ore_copper", "rotated": True, "sprite": "Copper"},
    {"id": "ore_iron", "name": "Iron Ore", "top": "ore_iron", "bottom": "ore_iron", "side": "ore_iron", "rotated": True, "sprite": "Iron"},
    {"id": "ore_tin", "name": "Tin Ore", "top": "ore_tin", "bottom": "ore_tin", "side": "ore_tin", "rotated": True, "sprite": "Tin"},
    {"id": "ore_silver", "name": "Silver Ore", "top": "ore_silver", "bottom": "ore_silver", "side": "ore_silver", "rotated": True, "sprite": "Silver"},
    {"id": "ore_gold", "name": "Gold Ore", "top": "ore_gold", "bottom": "ore_gold", "side": "ore_gold", "rotated": True, "sprite": "Gold"},
    {"id": "ore_cobalt", "name": "Cobalt Ore", "top": "ore_cobalt", "bottom": "ore_cobalt", "side": "ore_cobalt", "rotated": True, "sprite": "Cobalt"},
    {"id": "ore_velorite", "name": "Velorite Ore", "top": "ore_velorite", "bottom": "ore_velorite", "side": "ore_velorite", "rotated": True, "sprite": "Velorite"},
    {"id": "ore_lodestone", "name": "Lodestone Ore", "top": "ore_lodestone", "bottom": "ore_lodestone", "side": "ore_lodestone", "rotated": True, "sprite": "Lodestone"},
    {"id": "ore_bloodstone", "name": "Bloodstone Ore", "top": "ore_bloodstone", "bottom": "ore_bloodstone", "side": "ore_bloodstone", "rotated": True, "sprite": "Bloodstone"},
    {"id": "gem_amethyst", "name": "Amethyst Ore", "top": "gem_amethyst", "bottom": "gem_amethyst", "side": "gem_amethyst", "rotated": True, "sprite": "Amethyst"},
    {"id": "gem_ruby", "name": "Ruby Ore", "top": "gem_ruby", "bottom": "gem_ruby", "side": "gem_ruby", "rotated": True, "sprite": "Ruby"},

    {"id": "metal_iron", "name": "Iron Block", "top": "metal_iron", "bottom": "metal_iron", "side": "metal_iron", "rotated": True},
    {"id": "metal_gold", "name": "Gold Block", "top": "metal_gold", "bottom": "metal_gold", "side": "metal_gold", "rotated": True},
    {"id": "metal_copper", "name": "Copper Block", "top": "metal_copper", "bottom": "metal_copper", "side": "metal_copper", "rotated": True},
    {"id": "metal_steel", "name": "Steel Block", "top": "metal_steel", "bottom": "metal_steel", "side": "metal_steel", "rotated": True},
    {"id": "glass", "name": "Glass", "top": "glass", "bottom": "glass", "side": "glass"},
    {"id": "wool_white", "name": "White Wool", "top": "wool_white", "bottom": "wool_white", "side": "wool_white", "rotated": True},
    {"id": "wool_red", "name": "Red Wool", "top": "wool_red", "bottom": "wool_red", "side": "wool_red", "rotated": True},
    {"id": "wool_blue", "name": "Blue Wool", "top": "wool_blue", "bottom": "wool_blue", "side": "wool_blue", "rotated": True},
    {"id": "cloth", "name": "Cloth", "top": "cloth", "bottom": "cloth", "side": "cloth", "rotated": True},

    # Noble castle and jail blocks. Each block type has its own unique face
    # layers; the exact colour is defined once in `common/src/nobility_art.rs`.
    {"id": "noble_castle_stone", "name": "Castle Stone", "top": "noble_castle_stone_top", "bottom": "noble_castle_stone_bottom", "side": "noble_castle_stone_side", "exact": [(0x10, (132, 130, 126))]},
    {"id": "noble_dressed_stone", "name": "Dressed Stone", "top": "noble_dressed_stone_top", "bottom": "noble_dressed_stone_bottom", "side": "noble_dressed_stone_side", "exact": [(0x10, (146, 140, 128))]},
    {"id": "noble_tower_stone", "name": "Tower Stone", "top": "noble_tower_stone_top", "bottom": "noble_tower_stone_bottom", "side": "noble_tower_stone_side", "exact": [(0x10, (118, 116, 112))]},
    {"id": "noble_battlement", "name": "Battlement", "top": "noble_battlement_top", "bottom": "noble_battlement_bottom", "side": "noble_battlement_side", "exact": [(0x10, (124, 120, 114))]},
    {"id": "noble_arrow_slit", "name": "Arrow Slit", "top": "noble_arrow_slit_top", "bottom": "noble_arrow_slit_bottom", "side": "noble_arrow_slit_side", "exact": [(0x10, (136, 132, 124))]},
    {"id": "noble_gate_metal", "name": "Gate Metal", "top": "noble_gate_metal_top", "bottom": "noble_gate_metal_bottom", "side": "noble_gate_metal_side", "exact": [(0x10, (70, 66, 62))]},
    {"id": "noble_jail_bars", "name": "Jail Bars", "top": "noble_jail_bars_top", "bottom": "noble_jail_bars_bottom", "side": "noble_jail_bars_side", "exact": [(0x10, (58, 60, 66))]},
    {"id": "noble_jail_floor", "name": "Jail Floor", "top": "noble_jail_floor_top", "bottom": "noble_jail_floor_bottom", "side": "noble_jail_floor_side", "exact": [(0x10, (84, 78, 68))]},
    {"id": "noble_jail_wall", "name": "Jail Wall", "top": "noble_jail_wall_top", "bottom": "noble_jail_wall_bottom", "side": "noble_jail_wall_side", "exact": [(0x10, (74, 72, 70))]},

    # Festival blocks. Banner cloth, stall wood, stall roof, post and bunting.
    {"id": "festival_banner_cloth", "name": "Festival Banner Cloth", "top": "festival_banner_cloth_top", "bottom": "festival_banner_cloth_bottom", "side": "festival_banner_cloth_side", "exact": [(0x10, (172, 40, 48))]},
    {"id": "festival_stall_wood", "name": "Festival Stall Wood", "top": "festival_stall_wood_top", "bottom": "festival_stall_wood_bottom", "side": "festival_stall_wood_side", "exact": [(0x10, (150, 104, 62))]},
    {"id": "festival_stall_roof", "name": "Festival Stall Roof", "top": "festival_stall_roof_top", "bottom": "festival_stall_roof_bottom", "side": "festival_stall_roof_side", "exact": [(0x10, (188, 72, 64))]},
    {"id": "festival_post", "name": "Festival Post", "top": "festival_post_top", "bottom": "festival_post_bottom", "side": "festival_post_side", "exact": [(0x10, (160, 124, 76))]},
    {"id": "festival_bunting", "name": "Festival Bunting", "top": "festival_bunting_top", "bottom": "festival_bunting_bottom", "side": "festival_bunting_side", "exact": [(0x10, (98, 140, 172))]},
]

assert len(BLOCK_TYPES) < 255
BLOCK_INDEX = {b["id"]: i for i, b in enumerate(BLOCK_TYPES)}
for b in BLOCK_TYPES:
    for face in ("top", "bottom", "side"):
        assert b[face] in LAYER_INDEX, (b["id"], face, b[face])
    if "rotated_layer" in b:
        assert b["rotated_layer"] in LAYER_INDEX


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
    """Real turf: clumps of short blades of mixed length, tiny flowers and
    bare soil patches showing through."""
    base = rgb(m["base"])
    accent = rgb(m["accent"])
    xx = np.ones((SIZE, 1), np.float32) * np.linspace(0, 1, SIZE, dtype=np.float32)[None, :]
    yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)

    # Clump layout: rounded tufts of different size.
    clump_big = smoothstep(0.72, 0.2, worley(seed + 3, 7, 0.95))
    clump_small = smoothstep(0.65, 0.15, worley(seed + 5, 17, 0.9))
    clumps = np.clip(0.55 * clump_big + 0.45 * clump_small, 0, 1)

    # Blades: many short strands with varied length, leaning in clumps.
    strand_a = abs(2 * value_noise(seed + 7, 160, 34) - 1)
    strand_b = abs(2 * value_noise(seed + 9, 110, 20) - 1)
    blade_len = 0.45 + 0.55 * fbm(seed + 11, 9, 3)
    blades = np.maximum(smoothstep(0.36, 0.06, strand_a), smoothstep(0.45, 0.08, strand_b) * blade_len)
    blades *= smoothstep(0.25, 0.55, clumps + 0.25 * fbm(seed + 13, 12, 2))
    # Dark gaps between clumps and under the canopy.
    gaps = smoothstep(0.45, 0.85, 1.0 - clumps) * 0.75

    # Bare soil patches with ragged edges, with pebbles in them.
    soil_n = fbm(seed + 15, 4, 3) + 0.12 * value_noise(seed + 17, 40, 10)
    soil = smoothstep(0.64, 0.7, soil_n)
    soil_detail = norm01(fbm(seed + 19, 30, 2))
    peb_cell = smoothstep(0.28, 0.12, worley(seed + 21, 16, 0.9)) * (fbm(seed + 23, 12, 2) > 0.5)
    soil_col = np.array([0.31, 0.23, 0.15], np.float32)[None, None, :] * (0.72 + 0.5 * soil_detail)[..., None]
    soil_col = mix(soil_col, (0.47, 0.44, 0.40), peb_cell * 0.8)

    # Blade colour: deep green roots to brighter tips, clump tone variation.
    t = norm01(fbm(seed + 25, 12, 3))
    col = mix(base[None, None, :] * np.ones((SIZE, SIZE, 1), np.float32), accent, np.clip(t * 0.6 + blades * 0.55, 0, 1))
    col *= (0.58 + 0.75 * blades * (0.45 + 0.55 * clump_small))[..., None]
    col *= (0.82 + 0.36 * clumps)[..., None]
    dry = smoothstep(0.6, 0.86, fbm(seed + 27, 7, 2))
    col = mix(col, (0.6, 0.55, 0.27), dry * 0.3)
    col = mix(col, (0.06, 0.1, 0.04), gaps * 0.45 * (1 - soil))
    col = mix(col, soil_col, soil)
    col *= (0.86 + 0.24 * fbm(seed + 29, 110, 1))[..., None]

    # Tiny flowers: small 5-petal dots in white, yellow and pink.
    rng = np.random.default_rng(seed_for(f"flowerdots:{seed}"))
    for _ in range(26):
        cx, cy = rng.uniform(0.05, 0.95), rng.uniform(0.05, 0.95)
        if soil[int(cy * (SIZE - 1)), int(cx * (SIZE - 1))] > 0.5:
            continue
        r = rng.uniform(0.008, 0.015)
        petal = [np.array([0.94, 0.92, 0.82], np.float32), np.array([0.95, 0.82, 0.25], np.float32), np.array([0.86, 0.5, 0.62], np.float32)][int(rng.integers(0, 3))]
        d2 = ((xx - cx) / r) ** 2 + ((yy - cy) / r) ** 2
        dot = smoothstep(1.15, 0.55, d2)
        col = mix(col, petal[None, None, :], dot * 0.92)
        core = smoothstep(0.35, 0.1, d2)
        col = mix(col, np.array([0.85, 0.66, 0.15], np.float32)[None, None, :], core * 0.8)

    # Height: tufts stand up, soil is low, tiny flowers lift a little.
    h = np.clip(0.18 + 0.42 * clumps + 0.4 * blades * (0.4 + 0.6 * clump_small), 0, 1)
    h = h * (1 - soil) + soil * (0.12 + 0.2 * soil_detail + 0.25 * peb_cell)
    rough = m.get("rough", 0.86) + 0.06 * (h - 0.5) + 0.08 * soil
    return h, np.clip(col, 0, 1), np.clip(rough, 0, 1)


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
    # Close-range detail: two scales of hairline cracks and fine pitting.
    ridge1 = abs(fbm(seed + 31, 9, 3) - 0.5) * 2
    ridge2 = abs(fbm(seed + 33, 26, 2) - 0.5) * 2
    fine_cracks = np.maximum(smoothstep(0.035, 0.0, ridge1), smoothstep(0.03, 0.0, ridge2) * 0.7)
    h = np.clip(h - 0.16 * fine_cracks + 0.05 * (fbm(seed + 35, 120, 1) - 0.5), 0, 1)
    albedo *= (1 - 0.38 * fine_cracks)[..., None]
    # Darken pits and cracks.
    dark = smoothstep(0.45, 0.2, h)
    albedo *= (1 - 0.28 * dark)[..., None]
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.07 * (h - 0.5) - 0.06 * fine_cracks, 0, 1)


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
    # Close-range detail: moss in the mortar gaps and hairline stone cracks.
    moss_gap = smoothstep(0.45, 0.75, fbm(seed + 21, 8, 3)) * smoothstep(0.25, 0.85, mortar)
    moss_fine = norm01(fbm(seed + 23, 90, 1))
    moss_col = mix(np.array([0.16, 0.28, 0.1], np.float32)[None, None, :] * np.ones((SIZE, SIZE, 1), np.float32),
                   (0.34, 0.46, 0.16), moss_fine * 0.6)
    albedo = mix(albedo, moss_col, moss_gap * 0.8)
    moss_mask = moss_gap * 0.6
    ridge = abs(fbm(seed + 25, 22, 2) - 0.5) * 2
    hair = smoothstep(0.03, 0.0, ridge) * (1 - mortar)
    albedo *= (1 - 0.3 * hair)[..., None]
    h = np.clip(h + 0.16 * moss_gap - 0.12 * hair + 0.04 * (moss_fine - 0.5) * moss_gap, 0, 1)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.06 * (h - 0.5) + 0.08 * moss_mask, 0, 1)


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
    # Close-range detail: hairline grain lines and small splits along the boards.
    lines = abs(2 * value_noise(seed + 31, 5, 150) - 1)
    fine_lines = smoothstep(0.07, 0.0, lines) * (1 - gap)
    albedo *= (1 - 0.28 * fine_lines)[..., None]
    h = np.clip(h - 0.14 * fine_lines + 0.05 * (fbm(seed + 33, 6, 2, cells_y=120) - 0.5), 0, 1)
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.07 * (h - 0.5) + 0.05 * fine_lines, 0, 1)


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




def clamp_noise(a):
    return np.clip(a, 0.0, 1.0)


def make_path(m, seed):
    base = rgb(m["base"])
    h = norm01(fbm(seed, 7, 4) * 0.6 + fbm(seed + 3, 40, 2) * 0.4)
    cell = worley(seed + 5, 16, 0.9)
    peb = smoothstep(0.3, 0.12, cell) * (fbm(seed + 6, 10, 2) > 0.55)
    h = np.clip(h * (1 - 0.25 * peb) + 0.25 * peb * smoothstep(0.5, 0.1, worley(seed + 8, 16)), 0.0, 1.0)
    albedo = base[None, None, :] * (0.82 + 0.32 * h)[..., None]
    worn = smoothstep(0.55, 0.8, fbm(seed + 9, 5, 2))
    albedo = mix(albedo, (0.72, 0.66, 0.56), worn * 0.3)
    albedo = mix(albedo, (0.46, 0.44, 0.40), peb * 0.8)
    albedo *= (0.92 + 0.16 * fbm(seed + 12, 90, 1))[..., None]
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.05 * (h - 0.5), 0, 1)


def make_path_side(m, seed):
    h, albedo, rough = make_soil({"base": m["base"], "pebbles": 22, "detail": 0.5, "rough": m["rough"]}, seed)
    yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    cap = smoothstep(0.2, 0.12, yy + (fbm(seed + 4, 12, 2) - 0.5) * 0.08)
    albedo = mix(albedo, np.array([0.58, 0.53, 0.44], np.float32) * (0.8 + 0.35 * h)[..., None], cap * 0.85)
    return h, np.clip(albedo, 0, 1), rough


def make_farmland(m, seed):
    base = rgb(m["base"])
    yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    xx = np.ones((SIZE, 1), np.float32) * np.linspace(0, 1, SIZE, dtype=np.float32)[None, :]
    furrow = 0.5 + 0.5 * np.sin((yy * 7 + (fbm(seed, 5, 2) - 0.5) * 0.25) * math.tau)
    clods = fbm(seed + 3, 20, 3)
    h = np.clip(0.2 + 0.55 * furrow + 0.35 * clods, 0, 1)
    albedo = base[None, None, :] * (0.62 + 0.55 * h)[..., None]
    albedo *= (0.88 + 0.24 * fbm(seed + 6, 8, 2))[..., None]
    wet = smoothstep(0.45, 0.75, furrow)
    albedo *= (1 - 0.18 * wet)[..., None]
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] - 0.16 * wet, 0, 1)


def make_farmland_side(m, seed):
    h, albedo, rough = make_soil({"base": m["base"], "pebbles": 16, "detail": 0.5, "rough": m["rough"]}, seed)
    yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    cap = smoothstep(0.28, 0.18, yy + (fbm(seed + 4, 10, 2) - 0.5) * 0.12)
    albedo = mix(albedo, np.array([0.24, 0.17, 0.11], np.float32) * (0.7 + 0.5 * fbm(seed + 7, 24, 2))[..., None], cap * 0.85)
    return h, np.clip(albedo, 0, 1), rough


def make_crop_soil(m, seed):
    base = rgb(m["base"])
    clods = fbm(seed, 14, 4)
    cell = worley(seed + 3, 20, 0.9)
    h = np.clip(0.5 * clods + 0.5 * smoothstep(0.55, 0.1, cell), 0, 1)
    albedo = base[None, None, :] * (0.62 + 0.55 * h)[..., None]
    albedo *= (0.88 + 0.24 * fbm(seed + 5, 50, 2))[..., None]
    damp = smoothstep(0.5, 0.8, fbm(seed + 9, 6, 2))
    albedo *= (1 - 0.2 * damp)[..., None]
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] - 0.15 * damp, 0, 1)


def make_snow_side(m, seed):
    h, albedo, rough = make_soil({"base": m["base"], "pebbles": 18, "detail": 0.5, "rough": m["rough"]}, seed)
    snow = rgb(m.get("accent", (226, 234, 244)))
    yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    edge = 0.24 + 0.1 * fbm(seed + 5, 14, 3)
    mask = smoothstep(edge + 0.05, edge - 0.05, yy)
    cap = snow[None, None, :] * (0.86 + 0.18 * fbm(seed + 7, 24, 2))[..., None]
    albedo = mix(albedo, cap, mask)
    h = np.clip(h * (1 - mask) + (0.72 + 0.25 * fbm(seed + 9, 12, 2)) * mask, 0, 1)
    rough = rough * (1 - mask) + 0.52 * mask
    return h, np.clip(albedo, 0, 1), np.clip(rough, 0, 1)


def make_log_ring(m, seed):
    bark = rgb(m["base"])
    # Wood colour derived from the bark: lighter and warmer.
    wood = np.clip(bark * np.array([1.35, 1.45, 1.55], np.float32) + np.array([0.08, 0.05, 0.01], np.float32), 0, 1)
    ys = (np.linspace(-1, 1, SIZE, dtype=np.float32)[:, None])
    xs = (np.linspace(-1, 1, SIZE, dtype=np.float32)[None, :])
    # Slight offset centre to avoid a perfect target.
    r = np.sqrt((xs * 1.02 + 0.02) ** 2 + (ys * 1.02 - 0.02) ** 2)
    wobble = (fbm(seed, 5, 3) - 0.5) * 0.08
    rr = r + wobble
    rings = 0.5 + 0.5 * np.sin(rr * 26 + fbm(seed + 3, 7, 2) * 2.5)
    # Bark rim on the outer 18%.
    rim = smoothstep(0.78, 0.88, r)
    crack_ridge = abs(fbm(seed + 7, 11, 2) - 0.5) * 2
    radial = smoothstep(0.045, 0.0, crack_ridge) * smoothstep(0.15, 0.4, r) * (1 - rim)
    h = np.clip(0.35 + 0.4 * rings + 0.15 * fbm(seed + 9, 30, 2), 0, 1)
    h = h * (1 - rim) + 0.85 * rim
    h = np.clip(h - 0.4 * radial, 0, 1)
    albedo = wood[None, None, :] * (0.68 + 0.45 * rings)[..., None]
    albedo *= (0.9 + 0.2 * fbm(seed + 11, 22, 2))[..., None]
    albedo = albedo * (1 - rim[..., None]) + bark[None, None, :] * (0.72 + 0.45 * fbm(seed + 13, 30, 2))[..., None] * rim[..., None]
    albedo = mix(albedo, (0.09, 0.06, 0.04), radial * 0.85)
    albedo *= (0.86 + 0.22 * h)[..., None]
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.05 * (h - 0.5), 0, 1)


def make_planks_rot(m, seed):
    h, albedo, rough = make_planks(m, seed)
    return h.T.copy(), np.transpose(albedo, (1, 0, 2)).copy(), rough.T.copy()


def make_leaf_cluster(m, seed):
    base = rgb(m["base"])
    accent = rgb(m["accent"])
    yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    xx = np.ones((SIZE, 1), np.float32) * np.linspace(0, 1, SIZE, dtype=np.float32)[None, :]
    # Several generations of leaf clusters with real gaps (alpha).
    c1 = worley(seed, 6, 0.95)
    c2 = worley(seed + 2, 10, 0.9)
    c3 = worley(seed + 4, 17, 0.95)
    field = c1 * 0.5 + c2 * 0.3 + c3 * 0.2
    alpha = smoothstep(0.47, 0.36, field)
    # Leaf veins / midribs inside each clump.
    vein = abs(2 * value_noise(seed + 6, 70, 70) - 1)
    leaf_mask = smoothstep(0.6, 0.25, field)
    h = np.clip(leaf_mask * 0.85 + 0.25 * (1 - vein) + 0.1 * fbm(seed + 8, 50, 2), 0, 1)
    tone = fbm(seed + 10, 6, 3)
    albedo = mix(base[None, None, :] * np.ones((SIZE, SIZE, 1), np.float32), accent, tone)
    albedo *= (0.58 + 0.6 * leaf_mask)[..., None]
    albedo *= (0.86 + 0.3 * (1 - vein))[..., None]
    # Darken edges of clumps to read as thickness.
    edge = smoothstep(0.47, 0.4, field) * smoothstep(0.3, 0.4, field)
    albedo *= (1 - 0.35 * edge)[..., None]
    rough = np.full((SIZE, SIZE), m["rough"], np.float32) + 0.06 * (h - 0.5)
    return h, np.clip(albedo, 0, 1), np.clip(rough, 0, 1), np.clip(alpha, 0, 1)


def make_metal(m, seed):
    base = rgb(m["base"])
    h = norm01(fbm(seed, 6, 4) * 0.5 + fbm(seed + 3, 60, 2) * 0.5)
    # Plate seams in a 2x2 panel + rivets in each corner.
    ys = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    xs = np.ones((SIZE, 1), np.float32) * np.linspace(0, 1, SIZE, dtype=np.float32)[None, :]
    seam = np.maximum(smoothstep(0.018, 0.0, np.abs(((xs * 2) % 1) - 0.5) * 0.0 + np.minimum((xs * 2) % 1, 1 - (xs * 2) % 1)),
                      smoothstep(0.018, 0.0, np.minimum((ys * 2) % 1, 1 - (ys * 2) % 1)))
    riv = np.zeros((SIZE, SIZE), np.float32)
    for cx, cy in ((0.08, 0.08), (0.42, 0.08), (0.92, 0.08), (0.58, 0.08),
                   (0.08, 0.42), (0.42, 0.42), (0.92, 0.42), (0.58, 0.42),
                   (0.08, 0.92), (0.42, 0.92), (0.92, 0.92), (0.58, 0.92),
                   (0.08, 0.58), (0.42, 0.58), (0.92, 0.58), (0.58, 0.58)):
        d = np.sqrt((xs - cx) ** 2 + (ys - cy) ** 2)
        riv = np.maximum(riv, smoothstep(0.028, 0.018, d))
    h = np.clip(h * 0.7 + 0.3 * riv - 0.4 * seam, 0, 1)
    # Brushed streaks along x.
    brush = fbm(seed + 7, 6, 2, cells_y=90)
    albedo = base[None, None, :] * (0.72 + 0.42 * (0.5 + 0.5 * brush))[..., None]
    albedo *= (0.9 + 0.2 * h)[..., None]
    albedo = mix(albedo, base[None, None, :] * 0.35, seam * 0.7)
    albedo = mix(albedo, np.clip(base * 1.25, 0, 1), riv * 0.5)
    rough = np.clip(m["rough"] + 0.12 * (0.5 - brush) + 0.2 * seam, 0, 1)
    return h, np.clip(albedo, 0, 1), rough


def make_glass(m, seed):
    base = rgb(m["base"])
    ys = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    xs = np.ones((SIZE, 1), np.float32) * np.linspace(0, 1, SIZE, dtype=np.float32)[None, :]
    streaks = 0.5 + 0.5 * np.sin((xs * 2 + ys * 3 + fbm(seed, 5, 2)) * math.tau)
    h = np.clip(0.35 + 0.15 * streaks + 0.15 * fbm(seed + 3, 30, 2), 0, 1)
    # Light frame around the tile edge.
    d = np.minimum(np.minimum(xs, 1 - xs), np.minimum(ys, 1 - ys))
    frame = smoothstep(0.035, 0.02, d)
    h = np.clip(h + 0.35 * frame, 0, 1)
    albedo = base[None, None, :] * (0.78 + 0.3 * streaks)[..., None]
    albedo = mix(albedo, (0.86, 0.92, 0.96), smoothstep(0.65, 0.95, streaks) * 0.55)
    albedo = mix(albedo, (0.62, 0.68, 0.72), frame * 0.8)
    rough = np.clip(m["rough"] + 0.05 + 0.3 * frame, 0, 1)
    return h, np.clip(albedo, 0, 1), rough


def make_wool(m, seed):
    base = rgb(m["base"])
    curls = fbm(seed, 26, 3)
    loops = abs(2 * value_noise(seed + 3, 70, 70) - 1)
    h = np.clip(0.5 * curls + 0.5 * (1 - loops), 0, 1)
    albedo = base[None, None, :] * (0.72 + 0.48 * h)[..., None]
    albedo *= (0.93 + 0.14 * fbm(seed + 5, 90, 1))[..., None]
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.03 * (h - 0.5), 0, 1)


def make_cloth(m, seed):
    base = rgb(m["base"])
    ys = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    xs = np.ones((SIZE, 1), np.float32) * np.linspace(0, 1, SIZE, dtype=np.float32)[None, :]
    warp = 0.5 + 0.5 * np.sin(xs * math.tau * 26)
    weft = 0.5 + 0.5 * np.sin(ys * math.tau * 26)
    check = np.where(((np.floor(xs * 26) + np.floor(ys * 26)) % 2) == 0, warp, weft)
    h = np.clip(0.35 + 0.45 * check + 0.2 * fbm(seed, 30, 2), 0, 1)
    albedo = base[None, None, :] * (0.72 + 0.45 * check)[..., None]
    albedo *= (0.9 + 0.2 * fbm(seed + 5, 8, 2))[..., None]
    return h, np.clip(albedo, 0, 1), np.clip(m["rough"] + 0.04 * (h - 0.5), 0, 1)


# ---------------------------------------------------------------------------
# Noble castle, jail and festival block face painters
# ---------------------------------------------------------------------------


def _noble_grid():
    yy = np.linspace(0, 1, SIZE, dtype=np.float32)[:, None] * np.ones((1, SIZE), np.float32)
    xx = np.ones((SIZE, 1), np.float32) * np.linspace(0, 1, SIZE, dtype=np.float32)[None, :]
    return yy, xx


def make_noble_stone(m, seed):
    """Castle ashlar, dressed floor slabs, tower courses, battlements, arrow
    slits, jail walls and damp jail flagstones with straw."""
    base = rgb(m["base"])
    accent = rgb(m.get("accent", (70, 68, 66)))
    pattern = m.get("pattern", "ashlar")
    rows = m.get("rows", 4)
    cols = m.get("cols", 2)
    rough = m.get("rough", 0.8)
    yy, xx = _noble_grid()
    if pattern == "dressed":
        h = np.clip(0.3 + 0.4 * fbm(seed, 4, 3) + 0.3 * fbm(seed + 3, 40, 2), 0, 1)
        ry = yy * rows
        rx = xx * cols + (np.floor(ry) % 2) * 0.5
        fy = ry - np.floor(ry)
        fx = rx - np.floor(rx)
        joint = np.maximum(
            smoothstep(0.04, 0.0, np.minimum(fy, 1 - fy)),
            smoothstep(0.03, 0.0, np.minimum(fx, 1 - fx)),
        )
        h = np.clip(h * (1 - 0.5 * joint) - 0.22 * joint, 0, 1)
        albedo = base[None, None, :] * (0.86 + 0.2 * h)[..., None]
        albedo *= (0.92 + 0.16 * fbm(seed + 7, 6, 3))[..., None]
        tool = 0.5 + 0.5 * np.sin((xx * 70 + fbm(seed + 11, 8, 2) * 3) * math.pi)
        albedo *= (0.97 + 0.05 * tool)[..., None]
        albedo = mix(albedo, accent[None, None, :] * 0.8, joint * 0.85)
        chip = smoothstep(0.7, 0.82, fbm(seed + 13, 26, 2)) * smoothstep(0.1, 0.0, np.minimum(fy, 1 - fy))
        albedo = mix(albedo, np.clip(base * 1.3, 0, 1), chip * 0.4)
        return (
            np.clip(h, 0, 1),
            np.clip(albedo, 0, 1),
            np.clip(rough + 0.05 * (h - 0.5) + 0.1 * joint, 0, 1),
        )
    mortar = m.get("mortar", 0.085)
    h, mortar_mask, shade, chip = brick_layout(seed, rows, cols, mortar, 0.012)
    albedo = base[None, None, :] * (0.74 + 0.42 * shade)[..., None] * (0.84 + 0.3 * h)[..., None]
    albedo *= (0.92 + 0.18 * fbm(seed + 5, 24, 2))[..., None]
    grain = fbm(seed + 9, 96, 1)
    albedo *= (0.93 + 0.14 * grain)[..., None]
    albedo = mix(albedo, accent[None, None, :] * (0.72 + 0.35 * shade)[..., None], mortar_mask * 0.82)
    albedo = mix(albedo, np.clip(base * 1.28 + 0.02, 0, 1), chip * 0.5)
    ridge = abs(fbm(seed + 15, 12, 3) - 0.5) * 2
    crack = smoothstep(0.028, 0.0, ridge) * (1 - mortar_mask) * m.get("cracks", 0.6)
    albedo *= (1 - 0.35 * crack)[..., None]
    h = np.clip(h - 0.12 * crack, 0, 1)
    streak = smoothstep(0.55, 0.85, fbm(seed + 21, 5, 3, cells_y=14)) * m.get("weather", 0.3)
    albedo = mix(albedo, (0.22, 0.21, 0.2), streak * 0.45)
    if pattern == "tower":
        edge = smoothstep(0.55, 1.0, np.abs(xx - 0.5) * 2) * 0.35
        albedo *= (1 - edge)[..., None]
        for cy in (0.3, 0.72):
            hole = smoothstep(0.045, 0.02, np.sqrt((xx - 0.5) ** 2 + (yy - cy) ** 2))
            albedo = mix(albedo, (0.12, 0.11, 0.11), hole * 0.85)
            h = np.clip(h - 0.4 * hole, 0, 1)
    elif pattern == "jailfloor":
        damp = smoothstep(0.42, 0.72, fbm(seed + 31, 6, 3))
        albedo *= (1 - 0.28 * damp)[..., None]
        straw_mask = np.zeros((SIZE, SIZE), np.float32)
        rng = np.random.default_rng(seed + 37)
        for _ in range(26):
            x0, y0 = rng.random(), rng.random()
            ang = rng.random() * math.pi
            ln = 0.035 + rng.random() * 0.05
            dx = (xx - x0) * np.cos(ang) + (yy - y0) * np.sin(ang)
            dy = -(xx - x0) * np.sin(ang) + (yy - y0) * np.cos(ang)
            s = smoothstep(0.006, 0.001, np.abs(dy)) * smoothstep(ln, ln * 0.6, np.abs(dx))
            straw_mask = np.maximum(straw_mask, s)
        straw_col = rgb(m.get("straw", (176, 150, 72)))
        albedo = mix(albedo, straw_col[None, None, :] * (0.8 + 0.3 * grain)[..., None], straw_mask * 0.9)
        h = np.clip(h + 0.12 * straw_mask, 0, 1)
        rough = rough - 0.2 * damp
    elif pattern == "jailwall":
        damp = smoothstep(0.45, 0.8, fbm(seed + 31, 4, 3, cells_y=10)) * smoothstep(0.1, 0.55, yy)
        albedo *= (1 - 0.3 * damp)[..., None]
        rough = rough - 0.12 * damp
        rng = np.random.default_rng(seed + 41)
        for _ in range(7):
            x0 = 0.15 + rng.random() * 0.7
            y0 = 0.25 + rng.random() * 0.4
            n = 2 + int(rng.random() * 4)
            for i in range(n):
                sx = x0 + i * 0.022
                scratch = smoothstep(0.004, 0.001, np.abs(xx - sx)) * smoothstep(
                    0.11, 0.08, np.abs(yy - (y0 + 0.05 * rng.random()))
                )
                albedo = mix(albedo, (0.72, 0.68, 0.6), scratch * 0.35)
        ring_d = np.sqrt((xx - 0.5) ** 2 + (yy - 0.5) ** 2)
        ring = smoothstep(0.02, 0.008, np.abs(ring_d - 0.09))
        albedo = mix(albedo, (0.16, 0.16, 0.17), ring * 0.85)
        h = np.clip(h + 0.15 * ring, 0, 1)
    elif pattern == "slit":
        sx = np.abs(xx - 0.5)
        slit = smoothstep(0.055, 0.035, sx) * smoothstep(0.12, 0.16, yy) * smoothstep(0.86, 0.82, yy)
        frame = (
            smoothstep(0.085, 0.06, sx)
            * smoothstep(0.1, 0.14, yy)
            * smoothstep(0.88, 0.84, yy)
            * (1 - slit)
        )
        albedo = mix(albedo, np.clip(base * 1.25, 0, 1), frame * 0.5)
        albedo = mix(albedo, (0.03, 0.03, 0.04), slit * 0.96)
        h = np.clip(h * (1 - slit * 0.95) + frame * 0.1, 0, 1)
        rough = rough + 0.05 * frame - 0.4 * slit
    elif pattern == "battlement_top":
        merlon = ((np.floor(xx * 4) % 2) == 0).astype(np.float32)
        gap = (1 - merlon) * (yy > 0.2).astype(np.float32) * (yy < 0.8).astype(np.float32)
        albedo = mix(albedo, np.clip(base * 1.12, 0, 1), merlon * 0.2)
        albedo = mix(albedo, (0.06, 0.06, 0.07), gap * 0.88)
        h = np.clip(h + 0.1 * merlon - 0.45 * gap, 0, 1)
        rough = rough - 0.2 * gap
    elif pattern == "battlement_side":
        merlon = ((np.floor(xx * 4) % 2) == 0).astype(np.float32)
        cap = smoothstep(0.32, 0.28, yy)
        notches = cap * (1 - merlon)
        lip = smoothstep(0.04, 0.0, np.abs(yy - 0.32))
        albedo = mix(albedo, np.clip(base * 1.1, 0, 1), lip * 0.25)
        albedo = mix(albedo, (0.06, 0.06, 0.07), notches * 0.9)
        h = np.clip(h * (1 - 0.8 * notches) - 0.15 * notches + 0.1 * cap * merlon, 0, 1)
        rough = rough - 0.15 * notches
    return np.clip(h, 0, 1), np.clip(albedo, 0, 1), np.clip(rough + 0.06 * (h - 0.5), 0, 1)


def make_noble_gate(m, seed):
    """Oak gate boards with riveted iron strap bands and rust."""
    iron = rgb(m["base"])
    wood = rgb(m.get("wood", (92, 66, 44)))
    band = rgb(m.get("accent", (156, 160, 168)))
    pattern = m.get("pattern", "gate_side")
    yy, xx = _noble_grid()
    boards = 4 if pattern == "gate_top" else 5
    bx = xx * boards
    board_i = np.floor(bx)
    bf = bx - board_i
    seam = smoothstep(0.04, 0.0, np.minimum(bf, 1 - bf))
    grain = fbm(seed + 3, 6, 2, cells_y=70)
    h = np.clip(0.45 + 0.3 * grain - 0.3 * seam, 0, 1)
    albedo = wood[None, None, :] * (0.72 + 0.45 * grain)[..., None] * (0.82 + 0.3 * h)[..., None]
    albedo = mix(albedo, (0.08, 0.07, 0.06), seam * 0.85)
    if pattern == "gate_top":
        band_mask = smoothstep(0.09, 0.06, np.abs(yy - 0.5))
        rivet_rows = [0.5]
    elif pattern == "gate_bottom":
        band_mask = smoothstep(0.1, 0.07, np.abs(yy - 0.1))
        rivet_rows = [0.1]
    else:
        band_mask = np.maximum(
            smoothstep(0.085, 0.06, np.abs(yy - 0.16)),
            smoothstep(0.085, 0.06, np.abs(yy - 0.84)),
        )
        brace = np.maximum(
            smoothstep(0.06, 0.035, np.abs(yy - (0.2 + xx * 0.6))),
            smoothstep(0.06, 0.035, np.abs(yy - (0.8 - xx * 0.6))),
        )
        band_mask = np.maximum(band_mask, brace * 0.95)
        rivet_rows = [0.16, 0.84]
    riv = np.zeros_like(h)
    for ry_ in rivet_rows:
        for cx in (0.1, 0.3, 0.5, 0.7, 0.9):
            d = np.sqrt((xx - cx) ** 2 + (yy - ry_) ** 2)
            riv = np.maximum(riv, smoothstep(0.024, 0.012, d))
    iron_h = 0.55 + 0.35 * norm01(fbm(seed + 7, 8, 3)) + 0.25 * riv
    h = np.clip(h * (1 - band_mask) + iron_h * band_mask + 0.2 * riv, 0, 1)
    iron_col = iron[None, None, :] * (0.62 + 0.55 * norm01(fbm(seed + 9, 5, 3)))[..., None]
    albedo = mix(albedo, iron_col, band_mask)
    albedo = mix(albedo, np.clip(band * 1.05, 0, 1), riv * 0.85)
    rust = smoothstep(0.62, 0.85, fbm(seed + 11, 10, 3)) * band_mask
    albedo = mix(albedo, (0.42, 0.2, 0.08), rust * 0.5)
    rough = np.clip(m.get("rough", 0.5) + 0.25 * band_mask - 0.2 * riv + 0.15 * rust, 0, 1)
    return np.clip(h, 0, 1), np.clip(albedo, 0, 1), rough


def make_noble_bars(m, seed):
    """Iron jail bars: grate top, bar foot, and barred cell side."""
    iron = rgb(m["base"])
    steel = rgb(m.get("accent", (120, 124, 132)))
    back = rgb(m.get("backing", (58, 56, 56)))
    pattern = m.get("pattern", "bars_side")
    yy, xx = _noble_grid()
    h = norm01(fbm(seed, 6, 4) * 0.6 + fbm(seed + 3, 30, 2) * 0.4)
    albedo = back[None, None, :] * (0.42 + 0.5 * h)[..., None]
    albedo *= (0.85 + 0.25 * fbm(seed + 5, 14, 2))[..., None]
    bars = np.zeros_like(h)
    if pattern == "bars_top":
        for k in range(1, 5):
            c = k / 5.0
            bars = np.maximum(bars, smoothstep(0.032, 0.016, np.abs(xx - c)))
            bars = np.maximum(bars, smoothstep(0.032, 0.016, np.abs(yy - c)))
    elif pattern == "bars_bottom":
        for k in range(1, 5):
            c = k / 5.0
            bars = np.maximum(bars, smoothstep(0.028, 0.014, np.abs(xx - c)))
    else:
        for k in range(1, 6):
            c = k / 6.0
            bars = np.maximum(bars, smoothstep(0.03, 0.014, np.abs(xx - c)))
        bars = np.maximum(bars, smoothstep(0.028, 0.014, np.abs(yy - 0.5)))
    bar_tex = 0.62 + 0.5 * norm01(fbm(seed + 7, 10, 3))
    h = np.clip(h * 0.25 + 0.75 * bars + 0.06 * fbm(seed + 9, 60, 2), 0, 1)
    albedo = albedo * (1 - bars[..., None]) + iron[None, None, :] * bar_tex[..., None] * bars[..., None]
    albedo = mix(albedo, steel[None, None, :], bars * 0.18)
    rust = smoothstep(0.68, 0.9, fbm(seed + 11, 18, 2)) * bars
    albedo = mix(albedo, (0.4, 0.2, 0.09), rust * 0.45)
    rough = np.clip(m.get("rough", 0.55) + 0.35 * (1 - bars) - 0.1 * bars + 0.2 * rust, 0, 1)
    return np.clip(h, 0, 1), np.clip(albedo, 0, 1), rough


def make_noble_cloth(m, seed):
    """Heraldic festival banners, striped stall awnings and pennant bunting."""
    base = rgb(m["base"])
    accent = rgb(m["accent"])
    accent2 = rgb(m.get("accent2", (236, 214, 160)))
    pattern = m.get("pattern", "banner")
    yy, xx = _noble_grid()
    warp = 0.5 + 0.5 * np.sin(xx * math.tau * 30)
    weft = 0.5 + 0.5 * np.sin(yy * math.tau * 30)
    weave = np.where(((np.floor(xx * 30) + np.floor(yy * 30)) % 2) == 0, warp, weft)
    fold = 0.5 + 0.5 * np.sin((xx * 5 + fbm(seed, 4, 2) * 0.6) * math.tau)
    h = np.clip(0.3 + 0.4 * weave + 0.3 * fold, 0, 1)
    albedo = base[None, None, :] * (0.66 + 0.42 * weave)[..., None] * (0.82 + 0.3 * fold)[..., None]
    if pattern == "awning":
        stripe = ((np.floor(xx * 6) % 2) == 0).astype(np.float32)
        stripe_col = accent[None, None, :] * (0.68 + 0.4 * weave)[..., None]
        albedo = albedo * stripe[..., None] + stripe_col * (1 - stripe[..., None])
        edge = np.maximum(
            smoothstep(0.03, 0.0, np.abs(((xx * 6) % 1) - 0.0)),
            smoothstep(0.03, 0.0, np.abs(((xx * 6) % 1) - 1.0)),
        )
        albedo = mix(albedo, accent2[None, None, :] * 0.8, edge * 0.35)
        h = np.clip(h + 0.1 * edge, 0, 1)
    elif pattern == "bunting":
        rope = smoothstep(0.03, 0.012, np.abs(yy - 0.12 + 0.04 * np.sin(xx * math.tau * 2)))
        h = h * 0.4
        albedo = albedo * 0.45
        albedo = mix(albedo, accent2[None, None, :] * 0.9, rope * 0.9)
        h = np.clip(h + 0.45 * rope, 0, 1)
        flags = [accent, accent2, rgb((72, 108, 170)), rgb((74, 138, 82)), rgb((232, 226, 214))]
        count = 5
        for i in range(count):
            x0 = (i + 0.1) / count
            x1 = (i + 0.9) / count
            cx = (x0 + x1) * 0.5
            half = (x1 - x0) * 0.5
            tri = (np.abs(xx - cx) <= half) & (yy >= 0.12) & (
                yy <= 0.12 + 0.7 * (1.0 - np.abs(xx - cx) / max(half, 1e-3))
            )
            col = flags[i % len(flags)]
            tri_f = tri.astype(np.float32)
            flag_col = col[None, None, :] * (0.72 + 0.38 * (weave * 0.5 + fold * 0.5))[..., None]
            albedo = albedo * (1 - tri_f[..., None]) + flag_col * tri_f[..., None]
            h = np.clip(h + 0.35 * tri_f, 0, 1)
        hem = smoothstep(0.03, 0.0, np.abs(yy - 0.94))
        albedo = mix(albedo, accent[None, None, :] * 0.92, hem * 0.6)
    else:
        trim = np.maximum(smoothstep(0.06, 0.03, np.abs(yy - 0.08)), smoothstep(0.06, 0.03, np.abs(yy - 0.92)))
        albedo = mix(albedo, accent[None, None, :] * (0.72 + 0.4 * weave)[..., None], trim * 0.92)
        h = np.clip(h + 0.12 * trim, 0, 1)
        d = np.abs(xx - 0.5) + np.abs(yy - 0.5)
        emblem = smoothstep(0.24, 0.21, d) * smoothstep(0.11, 0.14, d)
        inner = smoothstep(0.11, 0.08, d)
        albedo = mix(albedo, accent[None, None, :] * (0.8 + 0.3 * weave)[..., None], emblem * 0.95)
        albedo = mix(albedo, accent2[None, None, :] * (0.8 + 0.25 * weave)[..., None], inner * 0.9)
        crown = ((np.abs(xx - 0.5) < 0.09) & (yy > 0.34) & (yy < 0.42)).astype(np.float32)
        albedo = mix(albedo, accent[None, None, :] * 1.05, crown * 0.8)
        if pattern == "banner_bottom":
            albedo *= 0.8
        h = np.clip(h + 0.1 * emblem, 0, 1)
        if pattern == "banner":
            fringe = (yy > 0.96).astype(np.float32) * (np.sin(xx * math.tau * 24) > 0).astype(np.float32)
            albedo = mix(albedo, accent[None, None, :], fringe * 0.85)
    return np.clip(h, 0, 1), np.clip(albedo, 0, 1), np.clip(m.get("rough", 0.88) + 0.05 * (h - 0.5), 0, 1)


def make_noble_wood(m, seed):
    """Warm market stall boards and a carved, ribboned festival post."""
    base = rgb(m["base"])
    paint = rgb(m.get("paint", (182, 44, 52)))
    accent = rgb(m.get("accent", (236, 196, 100)))
    pattern = m.get("pattern", "stall_side")
    yy, xx = _noble_grid()
    if pattern.startswith("post"):
        grain = fbm(seed + 2, 5, 3, cells_y=90)
        rings = 0.5 + 0.5 * np.sin((xx * 12 + fbm(seed + 3, 6, 2) * 1.5) * math.tau)
        h = np.clip(0.45 + 0.3 * grain + 0.25 * rings, 0, 1)
        albedo = base[None, None, :] * (0.72 + 0.38 * grain)[..., None] * (0.84 + 0.26 * rings)[..., None]
        if pattern == "post_side":
            for cy in (0.22, 0.78):
                band = smoothstep(0.045, 0.03, np.abs(yy - cy))
                albedo = mix(albedo, accent[None, None, :] * (0.78 + 0.3 * grain)[..., None], band * 0.9)
                h = np.clip(h + 0.12 * band, 0, 1)
            ribbon = np.abs(((yy * 3.0 + xx * 0.55 + (seed % 7) * 0.01) % 1.0) - 0.5)
            rib = smoothstep(0.14, 0.1, ribbon) * smoothstep(0.16, 0.14, yy) * smoothstep(0.84, 0.86, yy)
            albedo = mix(albedo, paint[None, None, :] * (0.7 + 0.4 * grain)[..., None], rib * 0.82)
            h = np.clip(h + 0.08 * rib, 0, 1)
            br = np.maximum(smoothstep(0.04, 0.025, np.abs(yy - 0.06)), smoothstep(0.04, 0.025, np.abs(yy - 0.94)))
            albedo = mix(albedo, (0.2, 0.2, 0.22), br * 0.85)
            h = np.clip(h + 0.15 * br, 0, 1)
        elif pattern == "post_top":
            d = np.sqrt((xx - 0.5) ** 2 + (yy - 0.5) ** 2)
            cap = smoothstep(0.44, 0.42, d)
            albedo = mix(albedo, paint[None, None, :] * (0.72 + 0.34 * grain)[..., None], cap * 0.85)
            star = smoothstep(0.03, 0.0, np.abs(np.abs(xx - 0.5) + np.abs(yy - 0.5) - 0.22))
            albedo = mix(albedo, accent[None, None, :], star * 0.9)
            h = np.clip(h + 0.1 * cap, 0, 1)
        else:
            albedo *= 0.86
        return np.clip(h, 0, 1), np.clip(albedo, 0, 1), np.clip(m.get("rough", 0.7) + 0.06 * (h - 0.5), 0, 1)
    boards = 6
    by = yy * boards
    row = np.floor(by)
    fy = by - row
    seam = np.clip(smoothstep(0.05, 0.0, fy) + smoothstep(0.05, 0.0, 1 - fy), 0, 1)
    grain = fbm(seed + 5, 5, 3, cells_y=70)
    tone_rng = np.random.default_rng(seed + 6)
    toy = tone_rng.random(boards, dtype=np.float32)
    tone = toy[np.mod(row.astype(np.int32), boards)]
    h = np.clip(0.42 + 0.3 * grain + 0.2 * tone - 0.32 * seam, 0, 1)
    albedo = base[None, None, :] * (0.7 + 0.4 * grain)[..., None] * (0.78 + 0.3 * tone)[..., None]
    albedo = mix(albedo, (0.1, 0.07, 0.05), seam * 0.85)
    if pattern == "stall_side":
        valance = smoothstep(0.12, 0.08, np.abs(yy - 0.13))
        albedo = mix(albedo, paint[None, None, :] * (0.72 + 0.35 * grain)[..., None], valance * 0.8)
        h = np.clip(h + 0.08 * valance, 0, 1)
    riv = np.zeros_like(h)
    for r in range(boards):
        cy = (r + 0.5) / boards
        for cx0 in (0.07, 0.5, 0.93):
            cx = cx0 + (0.11 if (r + int(cx0 * 10)) % 2 else 0.0)
            d = np.sqrt((xx - cx) ** 2 + ((yy - cy) * 0.35) ** 2)
            riv = np.maximum(riv, smoothstep(0.022, 0.01, d))
    albedo = mix(albedo, (0.26, 0.24, 0.22), riv * 0.85)
    h = np.clip(h + 0.18 * riv, 0, 1)
    if pattern == "stall_top":
        albedo *= 1.08
        edge = np.maximum(smoothstep(0.04, 0.0, xx), smoothstep(0.04, 0.0, 1 - xx))
        albedo = mix(albedo, paint[None, None, :] * 0.85, edge * 0.35)
    else:
        albedo *= 0.9
    return np.clip(h, 0, 1), np.clip(albedo, 0, 1), np.clip(m.get("rough", 0.74) + 0.06 * (h - 0.5), 0, 1)


STYLES.update({
    "noble_stone": make_noble_stone,
    "noble_gate": make_noble_gate,
    "noble_bars": make_noble_bars,
    "noble_cloth": make_noble_cloth,
    "noble_wood": make_noble_wood,
})


STYLES.update({
    "path": make_path,
    "path_side": make_path_side,
    "farmland": make_farmland,
    "farmland_side": make_farmland_side,
    "crop_soil": make_crop_soil,
    "snow_side": make_snow_side,
    "log_ring": make_log_ring,
    "planks_rot": make_planks_rot,
    "leaf_cluster": make_leaf_cluster,
    "metal": make_metal,
    "glass": make_glass,
    "wool": make_wool,
    "cloth": make_cloth,
})

CUTOUT_STYLES = {"leaf_cluster"}


def height_to_normal(h: np.ndarray, strength: float = 4.0) -> np.ndarray:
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
    k = strength * SIZE / 8.0 * 0.25
    nx = -hx * k
    ny = -hy * k
    nz = np.ones_like(h)
    inv = 1.0 / np.sqrt(nx * nx + ny * ny + nz * nz)
    nx *= inv
    ny *= inv
    nz *= inv
    return np.stack([nx * 0.5 + 0.5, ny * 0.5 + 0.5, nz * 0.5 + 0.5], axis=-1)


def layer_file(layer_id: str, v: int) -> str:
    return f"{layer_id}_v{v}"


def generate_textures() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    # Remove old generated maps so stale files do not linger.
    for old in list(OUT.glob("*.png")) + list(OUT.glob("*.jpg")):
        old.unlink()
    for index, layer in enumerate(LAYERS):
        style = STYLES[layer["style"]]
        for v in range(VARIANTS):
            seed = seed_for(f"{layer['id']}:v{v}")
            result = style(layer, seed)
            alpha = None
            if len(result) == 4:
                h, albedo, rough, alpha = result
            else:
                h, albedo, rough = result
            h = np.clip(h.astype(np.float32), 0, 1)
            albedo = np.clip(albedo.astype(np.float32), 0, 1)
            rough = np.clip(rough.astype(np.float32), 0, 1)
            albedo = np.clip(albedo * (0.9 + 0.2 * h)[..., None], 0, 1)
            name = layer_file(layer["id"], v)

            if alpha is not None:
                rgba = np.empty((SIZE, SIZE, 4), dtype=np.uint8)
                rgba[..., :3] = (albedo * 255.0 + 0.5).astype(np.uint8)
                rgba[..., 3] = (alpha * 255.0 + 0.5).astype(np.uint8)
                Image.fromarray(rgba, "RGBA").save(OUT / f"{name}_albedo.png", optimize=True)
            else:
                a8 = (albedo * 255.0 + 0.5).astype(np.uint8)
                Image.fromarray(a8, "RGB").save(OUT / f"{name}_albedo.jpg", quality=92)

            n = height_to_normal(h, layer.get("normal_strength", 4.0))
            n8 = (np.clip(n, 0, 1) * 255.0 + 0.5).astype(np.uint8)
            Image.fromarray(n8, "RGB").save(OUT / f"{name}_normal.jpg", quality=95)

            r8 = (rough * 255.0 + 0.5).astype(np.uint8)
            r_rgb = np.stack([r8, r8, r8], axis=-1)
            Image.fromarray(r_rgb, "RGB").save(OUT / f"{name}_roughness.jpg", quality=92)
        print(f"[{index + 1:3d}/{len(LAYERS)}] {layer['id']}")

    write_manifest()
    write_credits()
    write_rust_module()
    write_shader_table()


def write_manifest() -> None:
    lines = [
        "OverworldTexturePack(",
        '    name: "Amalgam Overworld Realistic Block Textures",',
        f"    tile_size: {SIZE},",
        f"    atlas_tile_size: {ATLAS_TILE},",
        f"    columns: {ATLAS_COLS},",
        f"    rows: {ATLAS_ROWS},",
        f"    padding: {ATLAS_PAD},",
        f"    variants: {VARIANTS},",
        "    layers: [",
    ]
    for layer in LAYERS:
        for v in range(VARIANTS):
            name = layer_file(layer["id"], v)
            albedo_ext = "png" if layer["style"] in CUTOUT_STYLES else "jpg"
            lines.append(
                "        OverworldLayer("
                f'id: "{name}", '
                f'albedo: "voxygen.texture.overworld.{name}_albedo", '
                f'normal: "voxygen.texture.overworld.{name}_normal", '
                f'roughness: "voxygen.texture.overworld.{name}_roughness"'
                "),"
            )
            _ = albedo_ext
    lines.append("    ],")
    lines.append("    block_types: [")
    for b in BLOCK_TYPES:
        top = LAYER_INDEX[b["top"]] * VARIANTS
        bottom = LAYER_INDEX[b["bottom"]] * VARIANTS
        side = LAYER_INDEX[b["side"]] * VARIANTS
        rot = LAYER_INDEX[b["rotated_layer"]] * VARIANTS if "rotated_layer" in b else -1
        flags = (1 if b.get("rotated") else 0) | (2 if b.get("cutout") else 0)
        lines.append(
            "        OverworldBlockType("
            f'id: "{b["id"]}", '
            f'name: "{b["name"]}", '
            f"top: {top}, bottom: {bottom}, side: {side}, rotated: {rot}, flags: {flags}"
            "),"
        )
    lines.append("    ],")
    lines.append(")")
    (OUT / "manifest.ron").write_text("\n".join(lines) + "\n", encoding="utf-8")


def write_credits() -> None:
    rows = "\n".join(
        f"| {i} | `{b['id']}` | {b['name']} | `{b['top']}` | `{b['bottom']}` | `{b['side']}` |"
        + (f" `{b['rotated_layer']}` |" if "rotated_layer" in b else " - |")
        for i, b in enumerate(BLOCK_TYPES)
    )
    layer_rows = "\n".join(
        f"| {i} | `{layer['id']}` | {layer['style']} | {VARIANTS} |" for i, layer in enumerate(LAYERS)
    )
    text = f"""# Overworld texture credits

All overworld block textures in `assets/voxygen/texture/overworld/` are original
procedural art made for Amalgam: The Shattered Realms. No third-party images
are used.

- Generator: `scripts/generate_overworld_textures.py`
- Source resolution: {SIZE} x {SIZE} pixels per map
- In-game atlas tile: {ATLAS_TILE} x {ATLAS_TILE} (downsampled from the 512 sources)
- Atlas: {ATLAS_COLS} columns x {ATLAS_ROWS} rows, {ATLAS_PAD} px wrapped padding
- Variants: {VARIANTS} seeded texture variants per layer; the terrain shader
  adds position-picked rotation and mirror variants (8 combinations per layer)
- Files per layer variant: albedo JPG (PNG RGBA for leaf cutouts), normal JPG,
  separate roughness JPG
- {len(LAYERS)} layers, {len(LAYERS) * VARIANTS} atlas tiles, {len(BLOCK_TYPES)} block types
- Exact per-face mapping: each block type names its own top, bottom and side
  layer in `manifest.ron` and in the generated shader table. The shader does
  not pick layers from block colour.
- Rust block lookup: `voxygen/src/mesh/overworld_materials.rs`
- Old 8-family pack in `assets/voxygen/texture/pbr/` is fallback only
- Realm block textures in `assets/voxygen/texture/realms/` are not changed

## Block types

| Type | Id | Name | Top | Bottom | Side | Rotated side |
|---|---|---|---|---|---|---|
{rows}

## Layers

| Index | Id | Style | Variants |
|---|---|---|---|
{layer_rows}
"""
    (OUT / "CREDITS.md").write_text(text, encoding="utf-8")


def write_rust_module() -> None:
    lines = [
        "// @generated by scripts/generate_overworld_textures.py",
        "// Exact block type lookup for the overworld terrain shader. Do not edit by hand.",
        "",
        "use common::terrain::{Block, SpriteKind};",
        "",
        f"pub const TYPE_COUNT: u8 = {len(BLOCK_TYPES)};",
        "pub const NO_TYPE: u8 = 255;",
        "",
        "pub fn block_type(block: &Block) -> u8 {",
        "    if let Some(sprite) = block.get_sprite() {",
        "        match sprite {",
    ]
    for i, b in enumerate(BLOCK_TYPES):
        if "sprite" in b:
            lines.append(f"            SpriteKind::{b['sprite']} => return {i},")
    lines += [
        "            _ => {}",
        "        }",
        "    }",
        "    let kind = block.kind() as u8;",
        "    if let Some(color) = block.get_color() {",
        "        let (r, g, b) = (color.r, color.g, color.b);",
        "        match (kind, r, g, b) {",
    ]
    for i, b in enumerate(BLOCK_TYPES):
        for kind, (r, g, b) in b.get("exact", []):
            lines.append(f"            (0x{kind:02X}, {r}, {g}, {b}) => return {i},")
    lines += [
        "            _ => {}",
        "        }",
        "        // Worldgen leaf colours are interpolated from the species palettes in",
        "        // assets/world/style/colors.ron. Match each palette exactly so every",
        "        // leaf species gets its own layer.",
        "        if kind == 0x41 || kind == 0x44 {",
        "            if let Some(t) = leaf_palette_type(r, g, b) {",
        "                return t;",
        "            }",
        "        }",
        "        // Worldgen rock colours are blended from biome stone palettes.",
        "        // Pick the named stone layer for the biome family from that colour.",
        "        if kind == 0x10 {",
        "            return rock_biome_type(r, g, b);",
        "        }",
        "    }",
        "    // Exact kind fallback for blocks that carry no type colour or item entry.",
        "    match kind {",
        f"        0x20 => {BLOCK_INDEX['grass']},",
        f"        0x30 => {BLOCK_INDEX['dirt']},",
        f"        0x31 => {BLOCK_INDEX['sand']},",
        f"        0x10 => {BLOCK_INDEX['stone']},",
        f"        0x11 => {BLOCK_INDEX['weak_rock']},",
        f"        0x13 | 0x14 => {BLOCK_INDEX['glowing_rock']},",
        f"        0x21 => {BLOCK_INDEX['snow']},",
        f"        0x22 => {BLOCK_INDEX['snow_packed']},",
        f"        0x43 => {BLOCK_INDEX['ice']},",
        f"        0x40 => {BLOCK_INDEX['log_oak']},",
        f"        0x41 | 0x44 => {BLOCK_INDEX['leaves_oak']},",
        f"        0x42 => {BLOCK_INDEX['glowing_mushroom']},",
        f"        0xFE => {BLOCK_INDEX['stone_bricks']},",
        "        _ => NO_TYPE,",
        "    }",
        "}",
        "",
    ]
    leaf_palettes = [
        ("leaves_oak", 0x20, [((20, 100, 40), (60, 120, 0)), ((30, 80, 0), (50, 120, 0)), ((50, 100, 40), (50, 90, 0))]),
        ("leaves_pine", 0x20, [((0, 60, 50), (30, 80, 10))]),
        ("leaves_frostpine", 0x20, [((24, 89, 85), (67, 22, 82))]),
        ("leaves_palm", 0x20, [((70, 140, 43), (55, 140, 32)), ((60, 130, 38), (30, 130, 65)), ((35, 70, 0), (100, 120, 30))]),
        ("leaves_mangrove", 0x20, [((20, 60, 0), (40, 90, 30)), ((0, 125, 107), (0, 155, 129))]),
        ("leaves_cherry", 0x20, [((210, 109, 116), (217, 102, 102)), ((191, 128, 151), (206, 113, 123))]),
        ("leaves_autumn", 0x20, [((198, 87, 24), (184, 57, 15)), ((230, 151, 27), (213, 130, 20)), ((131, 23, 31), (115, 5, 31)), ((103, 32, 21), (131, 24, 26)), ((96, 30, 44), (92, 9, 46))]),
    ]
    lines += [
        "#[inline]",
        "fn leaf_palette_type(r: u8, g: u8, b: u8) -> Option<u8> {",
        "    let c = [r as i32, g as i32, b as i32];",
        "    let mut best: Option<(i32, u8)> = None;",
    ]
    for name, _, ranges in leaf_palettes:
        idx = BLOCK_INDEX[name]
        for (s, e) in ranges:
            lines.append("    {")
            lines.append(f"        let (s, e) = ([{s[0]}, {s[1]}, {s[2]}], [{e[0]}, {e[1]}, {e[2]}]);")
            lines.append("        let d: i32 = (0..3).map(|i| { let le = (e[i] - s[i]) as f32; let t = if le.abs() > 1e-3 { ((c[i] - s[i]) as f32 / le).clamp(0.0, 1.0) } else { 0.0 }; let p = s[i] as f32 + le * t; ((c[i] as f32 - p).powi(2)) as i32 }).sum();")
            lines.append(f"        if best.map_or(true, |(bd, _)| d < bd) {{ best = Some((d, {idx})); }}")
            lines.append("    }")
    lines += [
        "    // Only accept a close palette match; otherwise use the kind default.",
        "    best.and_then(|(d, t)| (d <= 900).then_some(t))",
        "}",
        "",
        "/// Named stone layer for a blended biome rock colour.",
        "fn rock_biome_type(r: u8, g: u8, b: u8) -> u8 {",
        "    let (r, g, b) = (r as i32, g as i32, b as i32);",
        "    let sum = r + g + b;",
        "    // Hot or volcanic stone: near-black rock.",
        f"    if sum < 190 {{ return {BLOCK_INDEX['stone_dark']}; }}",
        "    // Cold mountain and tundra stone leans blue.",
        f"    if b - r >= 12 && b >= g - 10 {{ return {BLOCK_INDEX['stone_cold']}; }}",
        "    // Desert, mesa and savanna stone leans warm brown or red.",
        f"    if r - b >= 16 && r >= g - 6 {{ return {BLOCK_INDEX['stone_warm']}; }}",
        "    // Deep and damp cave stone is cool and dark grey.",
        f"    if b - r >= 7 && sum < 360 {{ return {BLOCK_INDEX['stone_deep']}; }}",
        f"    {BLOCK_INDEX['stone']}",
        "}",
        "",
    ]
    RUST_OUT.write_text("\n".join(lines), encoding="utf-8")


def write_shader_table() -> None:
    top = ", ".join(str(LAYER_INDEX[b["top"]] * VARIANTS) for b in BLOCK_TYPES)
    bottom = ", ".join(str(LAYER_INDEX[b["bottom"]] * VARIANTS) for b in BLOCK_TYPES)
    side = ", ".join(str(LAYER_INDEX[b["side"]] * VARIANTS) for b in BLOCK_TYPES)
    rot = ", ".join(
        str(LAYER_INDEX[b["rotated_layer"]] * VARIANTS) if "rotated_layer" in b else "-1"
        for b in BLOCK_TYPES
    )
    flags = ", ".join(
        str((1 if b.get("rotated") else 0) | (2 if b.get("cutout") else 0)) for b in BLOCK_TYPES
    )
    block = "\n".join([
        "// BEGIN OVERWORLD TABLE",
        f"#define OW_TYPE_COUNT {len(BLOCK_TYPES)}",
        f"#define OW_VARIANTS {VARIANTS}",
        f"#define OW_ATLAS_COLS {ATLAS_COLS}",
        f"#define OW_ATLAS_ROWS {ATLAS_ROWS}",
        f"#define OW_DEFAULT_TYPE {[b['id'] for b in BLOCK_TYPES].index('stone')}",
        f"const int OW_TOP[{len(BLOCK_TYPES)}] = int[]({top});",
        f"const int OW_BOTTOM[{len(BLOCK_TYPES)}] = int[]({bottom});",
        f"const int OW_SIDE[{len(BLOCK_TYPES)}] = int[]({side});",
        f"const int OW_ROT[{len(BLOCK_TYPES)}] = int[]({rot});",
        f"const int OW_FLAGS[{len(BLOCK_TYPES)}] = int[]({flags});",
        "// END OVERWORLD TABLE",
    ])
    text = SHADER.read_text(encoding="utf-8")
    start_marker = "// BEGIN OVERWORLD TABLE"
    end_marker = "// END OVERWORLD TABLE"
    if start_marker in text and end_marker in text:
        pre = text[: text.index(start_marker)]
        post = text[text.index(end_marker) + len(end_marker):]
        text = pre + block + post
    else:
        raise SystemExit("terrain-frag.glsl is missing the OVERWORLD TABLE markers")
    SHADER.write_text(text, encoding="utf-8")


# ---------------------------------------------------------------------------
# Previews: numpy voxel raycaster with exact face layers, variants, normal
# maps, roughness and crossed plant models.
# ---------------------------------------------------------------------------
LAYER_TEX = {}
BLOCK_SPEC = {i: b for i, b in enumerate(BLOCK_TYPES)}


def plant_dir() -> Path:
    return OUT / "plants"


def make_plant_texture(kind: str) -> np.ndarray:
    """Return a 256x256 RGBA crossed-plant texture: 6 to 10 thick blades with
    a taper, real leaf shapes and fuller flower heads."""
    S = 256
    img = np.zeros((S, S, 4), dtype=np.float32)
    rng = np.random.default_rng(seed_for("plant:" + kind))
    yy, xx = np.mgrid[0:S, 0:S].astype(np.float32)
    u = xx / (S - 1)
    v = 1.0 - yy / (S - 1)  # v=0 bottom, 1 top

    def blade(x0, x1, width, base_col, tip_col, top_h, curve=1.6, leaf=False):
        # Thick tapered blade: broad base, gentle curve, pointed tip.
        t = np.clip(v / max(top_h, 1e-3), 0.0, 1.0)
        center = x0 + (x1 - x0) * (t ** curve)
        if leaf:
            # Wide oval leaf shape along the blade.
            profile = np.sin(np.pi * np.clip(t * 1.15, 0, 1)) ** 0.7 * (1.0 - 0.35 * t)
        else:
            profile = (1.0 - t) ** 0.75 * 0.85 + 0.15 * (1.0 - t)
        half_w = width * profile
        d = np.abs(u - center)
        cov = np.clip((half_w - d) / 0.0035 + 0.5, 0, 1) * (v >= 0) * (v <= top_h)
        if not np.any(cov > 0):
            return
        col = base_col[None, None, :] * (1 - t[..., None] * 0.45) + tip_col[None, None, :] * (t[..., None] * 0.45)
        col = col * (0.84 + 0.26 * rng.random((S, S, 1)).astype(np.float32))
        img[..., :3] = img[..., :3] * (1 - cov[..., None]) + col * cov[..., None]
        img[..., 3] = np.maximum(img[..., 3], cov)
        # Midrib and side veins.
        rib = np.clip((half_w * 0.16 - d) / 0.003 + 0.5, 0, 1) * cov
        img[..., :3] *= (1 - 0.22 * rib[..., None])
        if leaf:
            for k in range(1, 6):
                fy = k / 6.0
                band = np.clip((0.012 - np.abs(t - fy)) / 0.004 + 0.5, 0, 1) * cov * (d > half_w * 0.2)
                img[..., :3] *= (1 - 0.12 * band[..., None])

    def ellipse(cx, cy, rx, ry, col):
        d = ((u - cx) / rx) ** 2 + ((v - cy) / ry) ** 2
        cov = np.clip((1.0 - d) * 5.0 + 0.5, 0, 1)
        img[..., :3] = img[..., :3] * (1 - cov[..., None]) + col[None, None, :] * cov[..., None]
        img[..., 3] = np.maximum(img[..., 3], cov)

    def thick_stem(xc, width, col, top=1.0, lean=0.03):
        d = np.abs(u - (xc + lean * np.sin(v * 4.0)))
        cov = np.clip((width - d) / 0.0035 + 0.5, 0, 1) * (v < top)
        img[..., :3] = img[..., :3] * (1 - cov[..., None]) + col[None, None, :] * cov[..., None]
        img[..., 3] = np.maximum(img[..., 3], cov)

    def grass_palette():
        g = rng.uniform(0.0, 1.0)
        base = np.array([0.11 + 0.1 * g, 0.3 + 0.16 * g, 0.06 + 0.07 * g], np.float32)
        return base, base * np.array([1.55, 1.35, 1.0], np.float32)

    n_blades = int(rng.integers(7, 11))
    if kind == "grass":
        # 7 to 10 thick tapered blades of different heights, fanning out.
        order = rng.permutation(n_blades)
        for i in order:
            frac = (i + 0.5) / n_blades
            x0 = 0.5 + (frac - 0.5) * 0.62 + rng.uniform(-0.04, 0.04)
            lean = (frac - 0.5) * 0.55 + rng.uniform(-0.12, 0.12)
            base, tip = grass_palette()
            blade(x0, x0 + lean, rng.uniform(0.034, 0.058), base, tip, top_h=rng.uniform(0.55, 0.98), curve=1.5)
    elif kind == "flower":
        # 6 to 8 broad leaves plus 3 stems with full flower heads.
        for i in range(int(rng.integers(7, 9))):
            frac = (i + 0.5) / 8.0
            x0 = 0.5 + (frac - 0.5) * 0.56 + rng.uniform(-0.03, 0.03)
            base, tip = grass_palette()
            blade(x0, x0 + (frac - 0.5) * 0.5, rng.uniform(0.045, 0.068), base, tip, top_h=rng.uniform(0.42, 0.62), curve=1.2, leaf=True)
        for fi, fx in enumerate((0.28, 0.5, 0.72)):
            top = rng.uniform(0.78, 0.94)
            thick_stem(fx, 0.017, np.array([0.2, 0.42, 0.14], np.float32), top=top)
            col = [np.array([0.92, 0.36, 0.42], np.float32), np.array([0.95, 0.82, 0.3], np.float32), np.array([0.86, 0.58, 0.84], np.float32)][fi]
            for k in range(6):
                a = k * math.tau / 6 + fi
                ellipse(fx + math.cos(a) * 0.055, top + math.sin(a) * 0.05, 0.043, 0.042, col)
            for k in range(3):
                a = k * math.tau / 3
                ellipse(fx + math.cos(a) * 0.02, top + math.sin(a) * 0.02, 0.022, 0.022, col * 0.78)
            ellipse(fx, top, 0.026, 0.026, np.array([0.55, 0.36, 0.07], np.float32))
            for lf in range(2):
                ly = top - 0.22 - lf * 0.14
                ellipse(fx - 0.05, ly, 0.065, 0.024, np.array([0.18, 0.44, 0.14], np.float32))
                ellipse(fx + 0.05, ly - 0.05, 0.065, 0.024, np.array([0.2, 0.47, 0.15], np.float32))
    elif kind == "reed":
        # 7 to 9 tall thick stalks with long leaves and fuller seed heads.
        for i in range(int(rng.integers(7, 10))):
            x = 0.16 + (i + 0.5) / 9.0 * 0.68 + rng.uniform(-0.025, 0.025)
            top = rng.uniform(0.74, 0.99)
            thick_stem(x, rng.uniform(0.019, 0.028), np.array([0.33, 0.42, 0.16], np.float32), top=top, lean=0.02)
            if i % 2 == 0:
                ellipse(x, top - 0.1, 0.042, 0.115, np.array([0.37, 0.25, 0.12], np.float32))
                ellipse(x - 0.012, top - 0.12, 0.026, 0.09, np.array([0.48, 0.34, 0.16], np.float32))
            for lf in range(2):
                ly = 0.25 + 0.25 * lf + rng.uniform(0, 0.1)
                lx = x + (0.1 if lf == 0 else -0.1)
                base, tip = grass_palette()
                blade(x, lx, rng.uniform(0.03, 0.045), base, tip, top_h=ly + 0.16, curve=1.1, leaf=True)
    else:  # crop (wheat)
        for i in range(int(rng.integers(9, 11))):
            x = 0.14 + (i + 0.5) / 10.0 * 0.72 + rng.uniform(-0.018, 0.018)
            top = rng.uniform(0.86, 0.98)
            thick_stem(x, rng.uniform(0.016, 0.023), np.array([0.62, 0.52, 0.22], np.float32), top=top - 0.1, lean=0.015)
            st = np.array([0.82, 0.69, 0.3], np.float32)
            for k in range(8):
                cy = top - 0.02 - k * 0.038
                ellipse(x - 0.028, cy, 0.034, 0.034, st)
                ellipse(x + 0.028, cy - 0.016, 0.034, 0.034, st * 0.9)
            ellipse(x, top + 0.012, 0.022, 0.04, st * 1.08)
        for i in range(4):
            base, tip = grass_palette()
            blade(rng.uniform(0.18, 0.82), rng.uniform(0.2, 0.8), rng.uniform(0.024, 0.036), base,
                  np.array([0.6, 0.58, 0.26], np.float32), top_h=rng.uniform(0.4, 0.65), curve=1.3, leaf=True)

    out = (np.clip(img, 0, 1) * 255.0 + 0.5).astype(np.uint8)
    return out


def write_plant_textures() -> None:
    pdir = plant_dir()
    pdir.mkdir(parents=True, exist_ok=True)
    for kind in ("grass", "flower", "reed", "crop"):
        tex = make_plant_texture(kind)
        Image.fromarray(tex, "RGBA").save(pdir / f"{kind}.png", optimize=True)
        print("wrote", pdir / f"{kind}.png")


def load_textures_for_preview() -> None:
    LAYER_TEX.clear()
    for layer in LAYERS:
        for v in range(VARIANTS):
            name = layer_file(layer["id"], v)
            ab = Image.open(OUT / f"{name}_albedo.{'png' if layer['style'] in CUTOUT_STYLES else 'jpg'}")
            if ab.mode != "RGBA":
                ab = ab.convert("RGBA")
            albedo = np.asarray(ab, dtype=np.uint8)
            nrm = np.asarray(Image.open(OUT / f"{name}_normal.jpg").convert("RGB"), dtype=np.uint8)
            rgh = np.asarray(Image.open(OUT / f"{name}_roughness.jpg").convert("L"), dtype=np.uint8)
            LAYER_TEX[(layer["id"], v)] = (albedo, nrm, rgh)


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


def cell_hash(cell, type_id):
    v = np.sin(
        cell[:, 0].astype(np.float64) * 12.9898
        + cell[:, 1].astype(np.float64) * 78.233
        + cell[:, 2].astype(np.float64) * 37.719
        + type_id.astype(np.float64) * 1.37
    ) * 43758.5453
    return (v - np.floor(v)).astype(np.float32)


def render_voxels(
    types: np.ndarray,
    eye,
    target,
    width: int,
    height: int,
    fov_deg: float,
    sun=(0.35, -0.55, 0.76),
    sky_top=(0.38, 0.56, 0.86),
    sky_horizon=(0.78, 0.85, 0.92),
    fog_density: float = 0.006,
    ambient: float = 0.46,
    plants=None,
    cards=None,
) -> np.ndarray:
    """Raycast a voxel grid. types: int [nx,ny,nz] with -1 for air, else block type id."""
    eye, f, r, u = look_at(eye, target)
    xs = (np.arange(width, dtype=np.float32) + 0.5) / width * 2 - 1
    ys = (np.arange(height, dtype=np.float32) + 0.5) / height * 2 - 1
    aspect = width / height
    tan_half = math.tan(math.radians(fov_deg) * 0.5)
    dirs = (
        f[None, None, :]
        + r[None, None, :] * (xs[None, :, None] * aspect * tan_half)
        - u[None, None, :] * (ys[:, None, None] * tan_half)
    )
    origins = np.broadcast_to(eye[None, None, :], dirs.shape).copy()
    dirs = dirs.reshape(-1, 3)
    origins = origins.reshape(-1, 3)
    dirs /= np.linalg.norm(dirs, axis=1, keepdims=True)

    n_pix = width * height
    nx, ny, nz = types.shape
    solid = types >= 0
    sun = np.asarray(sun, dtype=np.float32)
    sun /= np.linalg.norm(sun)
    eps = 1e-5

    horiz = np.clip(dirs[:, 2] * 1.4 + 0.15, 0, 1)
    bg = (
        np.asarray(sky_horizon, dtype=np.float32)[None, :] * (1 - horiz)[:, None]
        + np.asarray(sky_top, dtype=np.float32)[None, :] * horiz[:, None]
    )

    inv = 1.0 / np.where(np.abs(dirs) < eps, eps, dirs)
    t0 = (np.zeros(3, np.float32)[None, :] - origins) * inv
    t1 = (np.array([nx, ny, nz], np.float32)[None, :] - origins) * inv
    tmin = np.maximum.reduce(np.minimum(t0, t1), axis=1)
    tmax = np.minimum.reduce(np.maximum(t0, t1), axis=1)
    enter_axis = np.argmax(np.minimum(t0, t1), axis=1)
    enter = (tmax > np.maximum(tmin, 0)) & np.isfinite(tmin)

    active = np.where(enter)[0]
    d = dirs[active]
    o = origins[active]
    t_start = np.maximum(tmin[active], 0.0) + 1e-4
    pos = o + d * t_start[:, None]
    cell = np.clip(np.floor(pos).astype(np.int32), 0, np.array([nx - 1, ny - 1, nz - 1]))
    step = np.where(d >= 0, 1, -1).astype(np.int32)
    d_safe = np.where(np.abs(d) < eps, eps, d)
    inv_signed = 1.0 / d_safe
    inv_abs = np.abs(inv_signed)
    t_delta = inv_abs
    next_bound = cell + (d >= 0)
    t_max = (next_bound - pos) * inv_signed

    hit = np.zeros(len(active), dtype=bool)
    face_axis = np.full(len(active), -1, dtype=np.int32)
    hit_pos = np.zeros((len(active), 3), dtype=np.float32)
    hit_t = np.full(len(active), 1e9, dtype=np.float32)

    # Starting cells (rays that enter the grid already inside a solid block).
    start_solid = solid[cell[:, 0], cell[:, 1], cell[:, 2]]
    if np.any(start_solid):
        hit |= start_solid
        face_axis[start_solid] = enter_axis[active][start_solid]
        hit_pos[start_solid] = pos[start_solid]
        hit_t[start_solid] = t_start[start_solid]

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
        sol = np.zeros(len(pending), dtype=bool)
        sol[inside] = solid[c[inside, 0], c[inside, 1], c[inside, 2]]
        if np.any(sol):
            hit_idx = pending[sol]
            ax = axis[sol]
            hit[hit_idx] = True
            face_axis[hit_idx] = ax
            t_hit = tm[sol, ax] - t_delta[hit_idx, ax]
            hit_t[hit_idx] = t_hit
            hit_pos[hit_idx] = o[hit_idx] + d[hit_idx] * t_hit[:, None]
        keep = inside & ~sol
        pending = pending[keep]

    out = bg.copy()
    pix_t = np.full(n_pix, 1e9, dtype=np.float32)
    local = np.where(hit)[0]
    if len(local) > 0:
        pix_t[active[local]] = hit_t[local]
    if len(local) > 0:
        cells = cell[local]
        ax = face_axis[local]
        rows = np.arange(len(local))
        normals = np.zeros((len(local), 3), dtype=np.float32)
        normals[rows, ax] = -step[local, ax]
        pos_h = hit_pos[local]
        type_ids = types[cells[:, 0], cells[:, 1], cells[:, 2]]

        uu = np.where(ax == 0, pos_h[:, 1], pos_h[:, 0])
        vv = np.where(ax == 2, pos_h[:, 1], pos_h[:, 2])
        uu = uu - np.floor(uu)
        vv = vv - np.floor(vv)
        # Face-layer lookup and variant/rotation selection, same logic as the shader.
        albedo = np.zeros((len(local), 4), dtype=np.float32)
        nrm = np.zeros((len(local), 3), dtype=np.float32)
        rough = np.full(len(local), 0.8, dtype=np.float32)
        cutout = np.zeros(len(local), dtype=bool)
        hsh = cell_hash(cells, type_ids)
        var = (hsh * 8.0).astype(np.int32) % VARIANTS
        hbits = (hsh * 64.0).astype(np.int32)
        topf = normals[:, 2] > 0.5
        botf = normals[:, 2] < -0.5
        for t_id in np.unique(type_ids):
            b = BLOCK_SPEC[int(t_id)]
            sel_t = type_ids == t_id
            sel_top = sel_t & topf
            sel_bot = sel_t & botf
            sel_side = sel_t & ~topf & ~botf
            flags = (1 if b.get("rotated") else 0) | (2 if b.get("cutout") else 0)
            if flags & 2:
                cutout[sel_t] = True
            for sel, layer_id in ((sel_top, b["top"]), (sel_bot, b["bottom"]), (sel_side, b["side"])):
                if not np.any(sel):
                    continue
                idxs = np.where(sel)[0]
                layer_variants = []
                for v in range(VARIANTS):
                    tex = LAYER_TEX[(layer_id, v)]
                    layer_variants.append(tex)
                if sel is sel_side and "rotated_layer" in b:
                    use_rot = (hbits[idxs] & 2) != 0
                    for v in range(VARIANTS):
                        rottex = LAYER_TEX[(b["rotated_layer"], v)]
                        for j, ii in enumerate(idxs):
                            if use_rot[j] and var[ii] == v:
                                layer_variants[v] = rottex
                for j, ii in enumerate(idxs):
                    a_img, n_img, r_img = layer_variants[var[ii]]
                    uu_i = uu[ii]
                    vv_i = vv[ii]
                    hb = hbits[ii]
                    # Rotate/mirror the tile coordinates.
                    if topf[ii] or botf[ii]:
                        rot = int(hb & 3)
                        if rot == 1:
                            uu_i, vv_i = vv_i, 1.0 - uu_i
                        elif rot == 2:
                            uu_i, vv_i = 1.0 - uu_i, 1.0 - vv_i
                        elif rot == 3:
                            uu_i, vv_i = 1.0 - vv_i, uu_i
                        if (int(hb) & 4) != 0:
                            uu_i = 1.0 - uu_i
                    else:
                        if flags & 1:
                            if (int(hb) & 2) != 0:
                                uu_i, vv_i = 1.0 - uu_i, 1.0 - vv_i
                            if (int(hb) & 4) != 0:
                                uu_i = 1.0 - uu_i
                        else:
                            if (int(hb) & 1) != 0:
                                uu_i = 1.0 - uu_i
                    tx = int(np.clip(uu_i * SIZE, 0, SIZE - 1))
                    ty = int(np.clip((1.0 - vv_i) * SIZE, 0, SIZE - 1))
                    px = a_img[ty, tx].astype(np.float32) / 255.0
                    albedo[ii, :3] = px[:3]
                    albedo[ii, 3] = px[3]
                    nt = n_img[ty, tx].astype(np.float32) / 255.0 * 2.0 - 1.0
                    rough[ii] = r_img[ty, tx].astype(np.float32) / 255.0
                    nn = normals[ii]
                    ax_i = ax[ii]
                    t1 = np.zeros(3, dtype=np.float32)
                    if ax_i == 0:
                        t1[1] = 1.0
                    elif ax_i == 1:
                        t1[0] = 1.0
                    else:
                        t1[0] = 1.0
                    t2 = np.cross(nn, t1)
                    n3 = nn + t1 * nt[0] * 0.85 + t2 * (-nt[1]) * 0.85
                    n3 /= max(float(np.linalg.norm(n3)), 1e-5)
                    nrm[ii] = n3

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
            occ[inside] = solid[cc[inside, 0], cc[inside, 1], cc[inside, 2]]
            ao -= 0.09 * occ.astype(np.float32)
        ao = np.clip(ao, 0.42, 1.0)

        shadow = np.ones(len(local), dtype=np.float32)
        origin_s = pos_h + normals * 0.02
        for k in range(1, 22):
            p = origin_s + sun[None, :] * (k * 0.42)
            ci = np.floor(p).astype(np.int32)
            inside = (
                (ci[:, 0] >= 0) & (ci[:, 0] < nx) & (ci[:, 1] >= 0) & (ci[:, 1] < ny)
                & (ci[:, 2] >= 0) & (ci[:, 2] < nz)
            )
            occ = np.zeros(len(local), dtype=bool)
            occ[inside] = solid[ci[inside, 0], ci[inside, 1], ci[inside, 2]]
            shadow = np.where(occ, np.minimum(shadow, 0.58), shadow)

        # Roughness: glossy wet surfaces get a sun highlight, rough ones do not.
        view = eye[None, :] - pos_h
        view /= np.maximum(np.linalg.norm(view, axis=1, keepdims=True), 1e-5)
        half = sun[None, :] + view
        half /= np.maximum(np.linalg.norm(half, axis=1, keepdims=True), 1e-5)
        ndh = np.clip(np.sum(nrm * half, axis=1), 0, 1)
        gloss = np.power(ndh, 4.0 + (1.0 - rough) * 90.0) * (1.0 - rough) * (1.0 - rough) * shadow
        spec = gloss[:, None] * sun_col[None, :] * 1.6

        light = ambient * sky_col[None, :] * (0.6 + 0.4 * (1.0 - 0.4 * rough))[:, None] * ao[:, None] \
            + sun_col[None, :] * (ndl * shadow * (0.68 + 0.32 * (1.0 - rough)))[:, None] * 0.95
        lit = albedo[:, :3] * light + spec

        dist = np.linalg.norm(pos_h - o[local], axis=1)
        fog = 1 - np.exp(-dist * fog_density)
        lit = lit * (1 - fog[:, None]) + np.asarray(sky_horizon, dtype=np.float32)[None, :] * fog[:, None]
        hit_pixels = active[local]
        out[hit_pixels] = np.clip(lit, 0, 1)
        # Leaf cutout: transparent texels show the sky.
        transparent = cutout & (albedo[:, 3] < 0.45)
        if np.any(transparent):
            out[hit_pixels[transparent]] = bg[hit_pixels[transparent]]
            pix_t[hit_pixels[transparent]] = 1e9

    # Crossed plant models (two crossed quads per plant cell).
    if plants:
        plant_tex = {}
        for kind in ("grass", "flower", "reed", "crop"):
            tex = np.asarray(Image.open(plant_dir() / f"{kind}.png").convert("RGBA"), dtype=np.uint8)
            plant_tex[kind] = tex
        tan_half = math.tan(math.radians(fov_deg) * 0.5)
        aspect = width / height

        def project(p):
            d = p - eye
            zc = float(np.dot(d, f))
            if zc <= 0.05:
                return None
            xs = float(np.dot(d, r)) / (zc * aspect * tan_half)
            ys = -float(np.dot(d, u)) / (zc * tan_half)
            return (int((xs + 1.0) * 0.5 * width), int((ys + 1.0) * 0.5 * height))

        for (bx, by, bz, kind) in plants:
            center = np.array([bx + 0.5, by + 0.5, bz + 0.5], dtype=np.float32)
            tex = plant_tex[kind]
            th, tw = tex.shape[:2]
            for normal, horiz_axis, qwidth in (
                (np.array([1.0, -1.0, 0.0], np.float32) / math.sqrt(2), np.array([1.0, 1.0, 0.0], np.float32) / math.sqrt(2), 0.92),
                (np.array([1.0, 1.0, 0.0], np.float32) / math.sqrt(2), np.array([1.0, -1.0, 0.0], np.float32) / math.sqrt(2), 0.92),
            ):
                half = horiz_axis * (qwidth * 0.5)
                corners = [
                    center - half + np.array([0, 0, -0.5], np.float32),
                    center + half + np.array([0, 0, -0.5], np.float32),
                    center - half + np.array([0, 0, 0.5], np.float32),
                    center + half + np.array([0, 0, 0.5], np.float32),
                ]
                proj = [project(c) for c in corners]
                if any(q is None for q in proj):
                    continue
                x0 = max(0, min(q[0] for q in proj) - 2)
                x1 = min(width - 1, max(q[0] for q in proj) + 2)
                y0 = max(0, min(q[1] for q in proj) - 2)
                y1 = min(height - 1, max(q[1] for q in proj) + 2)
                if x1 < x0 or y1 < y0:
                    continue
                yy, xx = np.mgrid[y0:y1 + 1, x0:x1 + 1]
                sub = (yy * width + xx).reshape(-1)
                dsub = dirs[sub]
                osub = origins[sub]
                denom = dsub @ normal
                valid_ray = np.abs(denom) > 1e-5
                t = ((center[None, :] - osub) @ normal) / np.where(valid_ray, denom, 1.0)
                good = valid_ray & (t > 1e-3) & (t < pix_t[sub])
                if not np.any(good):
                    continue
                idx = sub[good]
                p = origins[idx] + dirs[idx] * t[good, None]
                uu = ((p - center[None, :]) @ horiz_axis) / qwidth + 0.5
                vv = p[:, 2] - bz
                inside = (uu >= 0) & (uu <= 1) & (vv >= 0) & (vv <= 1)
                if not np.any(inside):
                    continue
                idx = idx[inside]
                t_cur = t[good][inside]
                uu = uu[inside]
                vv = vv[inside]
                tx = np.clip((uu * (tw - 1)).astype(np.int32), 0, tw - 1)
                ty = np.clip(((1.0 - vv) * (th - 1)).astype(np.int32), 0, th - 1)
                sample = tex[ty, tx].astype(np.float32) / 255.0
                opaque = sample[:, 3] >= 0.45
                if not np.any(opaque):
                    continue
                idx = idx[opaque]
                sample = sample[opaque]
                t_cur = t_cur[opaque]
                p = origins[idx] + dirs[idx] * t_cur[:, None]
                dist = np.linalg.norm(p - eye[None, :], axis=1)
                fog = 1 - np.exp(-dist * fog_density)
                lit = sample[:, :3] * (
                    ambient * 0.9 * np.array([0.7, 0.82, 0.95], np.float32)[None, :]
                    + sun_col[None, :] * 0.7
                )
                lit = lit * (1 - fog[:, None]) + np.asarray(sky_horizon, np.float32)[None, :] * fog[:, None]
                out[idx] = np.clip(lit, 0, 1)
                pix_t[idx] = t_cur

    # Crossed cards: tree trunks, branches and leaf clusters.
    if cards:
        tan_half = math.tan(math.radians(fov_deg) * 0.5)
        aspect = width / height

        def proj_card(p):
            dv = p - eye
            zc = float(np.dot(dv, f))
            if zc <= 0.05:
                return None
            xs = float(np.dot(dv, r)) / (zc * aspect * tan_half)
            ys = -float(np.dot(dv, u)) / (zc * tan_half)
            return (int((xs + 1.0) * 0.5 * width), int((ys + 1.0) * 0.5 * height))

        for card in cards:
            c = card["c"]
            a = card["a"]
            b = card["b"]
            tex = card["tex"]
            alpha = card.get("alpha", True)
            shade = card.get("shade", 1.0)
            nrm = np.cross(a, b)
            ln = float(np.linalg.norm(nrm))
            if ln < 1e-6:
                continue
            nrm = nrm / ln
            corners = [c - a - b, c + a - b, c - a - b + b * 2, c + a + b]
            corners = [c - a - b, c + a - b, c - a + b, c + a + b]
            proj = [proj_card(q) for q in corners]
            if any(q is None for q in proj):
                continue
            x0 = max(0, min(q[0] for q in proj) - 2)
            x1 = min(width - 1, max(q[0] for q in proj) + 2)
            y0 = max(0, min(q[1] for q in proj) - 2)
            y1 = min(height - 1, max(q[1] for q in proj) + 2)
            if x1 < x0 or y1 < y0:
                continue
            yy, xx = np.mgrid[y0:y1 + 1, x0:x1 + 1]
            sub = (yy * width + xx).reshape(-1)
            dsub = dirs[sub]
            osub = origins[sub]
            denom = dsub @ nrm
            valid_ray = np.abs(denom) > 1e-5
            t = ((c[None, :] - osub) @ nrm) / np.where(valid_ray, denom, 1.0)
            good = valid_ray & (t > 1e-3) & (t < pix_t[sub])
            if not np.any(good):
                continue
            idx = sub[good]
            t_cur = t[good]
            p = origins[idx] + dirs[idx] * t_cur[:, None]
            aa = float(np.dot(a, a))
            bb = float(np.dot(b, b))
            if aa < 1e-8 or bb < 1e-8:
                continue
            uu = ((p - c[None, :]) @ a) / aa * 0.5 + 0.5
            vv = ((p - c[None, :]) @ b) / bb * 0.5 + 0.5
            inside = (uu >= 0) & (uu <= 1) & (vv >= 0) & (vv <= 1)
            if not np.any(inside):
                continue
            idx = idx[inside]
            t_cur = t_cur[inside]
            uu = uu[inside]
            vv = vv[inside]
            tx = np.clip((uu * (tex.shape[1] - 1)).astype(np.int32), 0, tex.shape[1] - 1)
            ty = np.clip((vv * (tex.shape[0] - 1)).astype(np.int32), 0, tex.shape[0] - 1)
            sample = tex[ty, tx].astype(np.float32) / 255.0
            if alpha:
                keep = sample[:, 3] >= 0.45
                if not np.any(keep):
                    continue
                idx = idx[keep]
                t_cur = t_cur[keep]
                sample = sample[keep]
            p = origins[idx] + dirs[idx] * t_cur[:, None]
            # Soft two-sided lighting from the sun and sky.
            side = np.clip(np.abs(nrm[None, :] @ sun), 0.0, 1.0) * 0.65 + 0.35
            lit = sample[:, :3] * (
                ambient * 0.85 * np.array([0.62, 0.76, 0.92], np.float32)[None, :]
                + sun_col[None, :] * (side * shade * 0.92)[:, None]
            )
            dist = np.linalg.norm(p - eye[None, :], axis=1)
            fog = 1 - np.exp(-dist * fog_density)
            lit = lit * (1 - fog[:, None]) + np.asarray(sky_horizon, np.float32)[None, :] * fog[:, None]
            out[idx] = np.clip(lit, 0, 1)
            pix_t[idx] = t_cur

    return (np.clip(out.reshape(height, width, 3), 0, 1) * 255 + 0.5).astype(np.uint8)


def _title(img_arr, text):
    out = Image.fromarray(img_arr, "RGB")
    draw = ImageDraw.Draw(out)
    try:
        font = ImageFont.truetype("arial.ttf", 17)
    except Exception:
        font = ImageFont.load_default()
    draw.rectangle([0, 0, out.width, 40], fill=(18, 20, 26))
    draw.text((16, 9), text, fill=(236, 232, 222), font=font)
    return out



# ---------------------------------------------------------------------------
# Trees: trunk, branches and leaf clusters as crossed cards. Three sizes per
# species, with a low detail version used past 30 m.
# ---------------------------------------------------------------------------
TREE_SPECIES = {
    "oak": {"trunk": "log_oak", "leaves": "leaves_oak", "shape": "round", "height": (5.0, 7.5), "radius": (0.34, 0.5), "branches": 5, "clusters": 9},
    "pine": {"trunk": "log_pine", "leaves": "leaves_pine", "shape": "cone", "height": (8.0, 12.0), "radius": (0.3, 0.44), "branches": 0, "clusters": 11},
    "birch": {"trunk": "log_birch", "leaves": "leaves_oak", "shape": "slim", "height": (6.0, 9.0), "radius": (0.24, 0.34), "branches": 4, "clusters": 7},
    "palm": {"trunk": "log_palm", "leaves": "leaves_palm", "shape": "palm", "height": (6.5, 9.0), "radius": (0.26, 0.36), "branches": 0, "clusters": 8},
    "cherry": {"trunk": "log_oak", "leaves": "leaves_cherry", "shape": "round", "height": (4.5, 6.5), "radius": (0.3, 0.42), "branches": 4, "clusters": 8},
}
TREE_SIZES = [("small", 0.72), ("medium", 1.0), ("large", 1.35)]
TREE_LOD_DISTANCE = 30.0


def build_tree(species: str, size_name: str, lod_low: bool = False) -> dict:
    """Procedural tree model: vertical trunk segments, branches and leaf clusters."""
    spec = TREE_SPECIES[species]
    size_scale = dict(TREE_SIZES)[size_name]
    rng = np.random.default_rng(seed_for(f"tree:{species}:{size_name}"))
    h = float(rng.uniform(*spec["height"]) * size_scale)
    r = float(rng.uniform(*spec["radius"]) * size_scale)
    shape = spec["shape"]
    segments = []
    branches = []
    clusters = []

    if shape == "palm":
        # Bent trunk in 5 segments.
        n = 5
        lean = rng.uniform(0.5, 1.1) * size_scale
        px, py, pz = 0.0, 0.0, 0.0
        for i in range(n):
            t = (i + 1) / n
            nx = lean * t * t
            ny = 0.15 * math.sin(t * 3.0) * size_scale
            nz = h * t
            radius = r * (1.15 - 0.45 * t)
            segments.append((px, py, pz, nx, ny, nz, radius, radius * 0.82))
            px, py, pz = nx, ny, nz
        top = (px, py, pz)
        n_fronds = 7 if not lod_low else 5
        for i in range(n_fronds):
            ang = i * math.tau / n_fronds + rng.uniform(-0.15, 0.15)
            reach = rng.uniform(2.2, 3.0) * size_scale
            droop = rng.uniform(0.5, 1.3) * size_scale
            cx = top[0] + math.cos(ang) * reach * 0.55
            cy = top[1] + math.sin(ang) * reach * 0.55
            cz = top[2] + 0.25 - droop * 0.45
            clusters.append((cx, cy, cz, rng.uniform(1.0, 1.35) * size_scale, ang, droop))
    else:
        # Straight trunk with a slight taper, in 2 to 3 stacked segments.
        n_seg = 3
        for i in range(n_seg):
            t0, t1 = i / n_seg, (i + 1) / n_seg
            wob = 0.08 * math.sin(t0 * 5 + rng.uniform(0, 1)) if shape != "cone" else 0.0
            segments.append((wob, 0.0, h * t0, wob * 0.5, 0.0, h * t1, r * (1.12 - 0.3 * t0), r * (1.08 - 0.3 * t1)))
        # Branches on round / slim crowns.
        if shape in ("round", "slim") and not lod_low:
            n_branch = spec["branches"]
            for i in range(n_branch):
                ang = i * math.tau / n_branch + rng.uniform(-0.3, 0.3)
                z0 = h * rng.uniform(0.45, 0.78)
                length = rng.uniform(1.6, 2.6) * size_scale * (0.85 if shape == "slim" else 1.0)
                rise = rng.uniform(0.35, 0.9) * size_scale
                x1 = math.cos(ang) * length
                y1 = math.sin(ang) * length
                z1 = z0 + rise
                br = r * 0.45
                branches.append((0.0, 0.0, z0, x1, y1, z1, br, br * 0.55))
                clusters.append((x1, y1, z1 + 0.2, rng.uniform(1.15, 1.55) * size_scale, ang, 0.3))
        if shape == "cone":
            n_clusters = spec["clusters"] if not lod_low else 6
            for i in range(n_clusters):
                t = i / max(n_clusters - 1, 1)
                z = h * (0.34 + 0.66 * t)
                ang = i * 2.399 + rng.uniform(-0.2, 0.2)
                rad = max(0.2, (1.0 - t) * 2.2 + 0.35) * size_scale
                cx = math.cos(ang) * rad * 0.55
                cy = math.sin(ang) * rad * 0.55
                clusters.append((cx, cy, z + 0.2, (1.0 - 0.45 * t) * 1.25 * size_scale, ang, 0.15))
        elif shape in ("round", "slim"):
            n_clusters = spec["clusters"] if not lod_low else 4
            crown_r = (1.9 if shape == "round" else 1.35) * size_scale
            for i in range(n_clusters):
                ang = i * 2.399 + rng.uniform(-0.25, 0.25)
                rad = crown_r * rng.uniform(0.35, 0.95) * (0.55 + 0.45 * (i / n_clusters))
                cz = h * rng.uniform(0.72, 1.02)
                clusters.append((math.cos(ang) * rad, math.sin(ang) * rad, cz, rng.uniform(1.15, 1.6) * size_scale, ang, 0.2))
            clusters.append((0.0, 0.0, h + 0.25, 1.45 * size_scale, 0.0, 0.1))

    return {
        "species": species,
        "size": size_name,
        "lod": "low" if lod_low else "full",
        "height": round(h, 2),
        "trunk_radius": round(r, 2),
        "bark_layer": spec["trunk"],
        "leaf_layer": spec["leaves"],
        "segments": [tuple(round(float(v), 3) for v in s) for s in segments],
        "branches": [tuple(round(float(v), 3) for v in s) for s in branches],
        "clusters": [tuple(round(float(v), 3) for v in (c[0], c[1], c[2], c[3])) for c in clusters],
    }


def write_tree_manifest() -> None:
    """Write the tree model catalog next to the overworld pack."""
    lines = ["// @generated by scripts/generate_overworld_textures.py", "(", f"    lod_distance: {TREE_LOD_DISTANCE},", "    species: ["]
    for species in TREE_SPECIES:
        lines.append("        (")
        lines.append(f'            id: "{species}",')
        lines.append('            sizes: [')
        for size_name, _ in TREE_SIZES:
            for lod_low in (False, True):
                tree = build_tree(species, size_name, lod_low)
                lines.append("                TreeModel(")
                lines.append(f'                    size: "{size_name}",')
                lines.append(f'                    lod: "{tree["lod"]}",')
                lines.append(f'                    bark_layer: "{tree["bark_layer"]}",')
                lines.append(f'                    leaf_layer: "{tree["leaf_layer"]}",')
                lines.append(f'                    height: {tree["height"]},')
                lines.append(f'                    trunk_segments: {len(tree["segments"])},')
                lines.append(f'                    branches: {len(tree["branches"])},')
                lines.append(f'                    leaf_clusters: {len(tree["clusters"])},')
                lines.append("                ),")
        lines.append("            ],")
        lines.append("        ),")
    lines.append("    ],")
    lines.append(")")
    (OUT / "trees.ron").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("wrote", OUT / "trees.ron")


def tree_cards(tree: dict, x0: float, y0: float, z0: float, lod_low: bool, fade: float = 1.0) -> list:
    """Turn a tree model into crossed card quads for the preview renderer."""
    bark = LAYER_TEX[(tree["bark_layer"], 0)][0].copy()
    bark[..., 3] = 255
    leaf = LAYER_TEX[(tree["leaf_layer"], 0)][0]
    cards = []
    up = np.array([0.0, 0.0, 1.0], np.float32)

    def add_segment(p0, p1, r0, r1):
        p0 = np.array(p0, np.float32) + np.array([x0, y0, z0], np.float32)
        p1 = np.array(p1, np.float32) + np.array([x0, y0, z0], np.float32)
        axis = p1 - p0
        ln = float(np.linalg.norm(axis))
        if ln < 1e-4:
            return
        axis = axis / ln
        ref = up if abs(float(axis[2])) < 0.95 else np.array([1.0, 0.0, 0.0], np.float32)
        d1 = np.cross(axis, ref)
        d1 /= max(float(np.linalg.norm(d1)), 1e-5)
        d2 = np.cross(axis, d1)
        # Tapered strip: split the card along the axis into two halves.
        mid = (p0 + p1) * 0.5
        rm = (r0 + r1) * 0.5
        for d in (d1, d2):
            cards.append({"c": mid, "a": d * rm, "b": axis * (ln * 0.5), "tex": bark, "alpha": False, "shade": 0.92})

    for seg in tree["segments"]:
        add_segment(seg[0:3], seg[3:6], seg[6], seg[7])
    if not lod_low:
        for br in tree["branches"]:
            add_segment(br[0:3], br[3:6], br[6], br[7])
    clusters = tree["clusters"]
    if lod_low:
        clusters = clusters[::2]
    for i, cl in enumerate(clusters):
        c = np.array([x0 + cl[0], y0 + cl[1], z0 + cl[2]], np.float32)
        s = cl[3] * (1.25 if lod_low else 1.0)
        # Two crossed vertical cards and one tilted card per leaf cluster.
        angs = (0.0,) if lod_low else (0.0, math.pi / 3, 2 * math.pi / 3)
        for ang in angs:
            a = np.array([math.cos(ang + i * 0.4), math.sin(ang + i * 0.4), 0.08], np.float32) * s
            cards.append({"c": c, "a": a, "b": up * (s * 0.9), "tex": leaf, "alpha": True, "shade": 0.9 + 0.12 * ((i * 7) % 3) / 2})
        if not lod_low:
            a2 = np.array([math.cos(i), math.sin(i), 0.0], np.float32) * s * 0.95
            b2 = np.array([-math.sin(i), math.cos(i), 0.35], np.float32) * s * 0.85
            cards.append({"c": c + up * s * 0.15, "a": a2, "b": b2, "tex": leaf, "alpha": True, "shade": 1.0})
    return cards


def render_block_grid() -> None:
    """Preview 1: 8x8 block grid with one block of each block type."""
    load_textures_for_preview()
    nx, ny, nz = 8, 10, 1
    types = np.full((nx, ny, nz), -1, dtype=np.int32)
    count = len(BLOCK_TYPES)
    for i in range(count):
        x = i % nx
        y = ny - 1 - (i // nx)
        types[x, y, 0] = i
    img = render_voxels(
        types,
        eye=(nx * 0.5 - 0.5, -8.0, 13.0),
        target=(nx * 0.5 - 0.5, ny * 0.5 - 0.6, 0.0),
        width=1600, height=1000,
        fov_deg=40,
        sun=(0.42, -0.5, 0.76),
        fog_density=0.0,
        ambient=0.6,
    )
    out = _title(img, f"Amalgam overworld block textures - {len(LAYERS)} face layers x {VARIANTS} variants, {count} block types, exact top/bottom/side mapping, 8 position-picked variants")
    out.save(PREVIEWS / "overworld_textures_preview.png", optimize=True)
    print("wrote", PREVIEWS / "overworld_textures_preview.png")


def render_scene() -> None:
    """Preview 2: eye-height view of a small grove: oak, pine, birch, palm and
    cherry trees, turf, path, crops and crossed plants."""
    load_textures_for_preview()
    nx, ny, nz = 48, 48, 32
    types = np.full((nx, ny, nz), -1, dtype=np.int32)
    grass = BLOCK_INDEX["grass"]
    dirt = BLOCK_INDEX["dirt"]
    stone = BLOCK_INDEX["stone"]
    sand = BLOCK_INDEX["sand"]
    path = BLOCK_INDEX["path"]
    farmland = BLOCK_INDEX["farmland"]
    crop_soil = BLOCK_INDEX["crop_soil"]

    def h_at(x, y):
        base = 5 + 1.3 * math.sin(x * 0.26) * math.cos(y * 0.24) + 0.7 * math.sin((x + y) * 0.18)
        return int(round(3 + base))

    for x in range(nx):
        for y in range(ny):
            h = h_at(x, y)
            for z in range(0, min(h, nz)):
                types[x, y, z] = grass if z == h - 1 else (dirt if z >= h - 3 else stone)

    # Stone outcrop far right.
    for x in range(36, 44):
        for y in range(30, 40):
            for z in range(0, 13):
                d = ((x - 40) / 4.0) ** 2 + ((y - 35) / 4.5) ** 2 + ((z - 4) / 7.0) ** 2
                if d < 1.0:
                    types[x, y, z] = stone if z > 3 else dirt
    # Sand patch left front, path across the middle, crop plot right front.
    for x in range(5, 13):
        for y in range(5, 11):
            types[x, y, h_at(x, y) - 1] = sand
    for y in range(4, 26):
        for x in range(20, 23):
            types[x, y, h_at(x, y) - 1] = path
    for x in range(26, 34):
        for y in range(8, 14):
            h = h_at(x, y)
            types[x, y, h - 1] = farmland
            types[x, y, h] = crop_soil

    # Plant tufts, flowers and reeds on grass; crops on the plot.
    plants = []
    rng = np.random.default_rng(23)
    for x in range(3, 45):
        for y in range(3, 45):
            solid_z = np.where(types[x, y, :] >= 0)[0]
            if len(solid_z) == 0 or solid_z.max() + 1 >= nz:
                continue
            zt = int(solid_z.max())
            surf = int(types[x, y, zt])
            if surf == farmland:
                if 26 <= x < 33 and 8 <= y < 13:
                    plants.append((x, y, zt + 1, "crop"))
                continue
            if surf != grass:
                continue
            r = rng.random()
            if r < 0.16:
                plants.append((x, y, zt + 1, "grass"))
            elif r < 0.21:
                plants.append((x, y, zt + 1, "flower"))
            elif r < 0.24 and 4 <= x <= 8 and 12 <= y <= 24:
                plants.append((x, y, zt + 1, "reed"))

    # Small grove: oak, pine, birch, palm and cherry, each in another size.
    grove = [
        ("oak", "large", 14, 15),
        ("oak", "small", 10, 22),
        ("pine", "large", 32, 30),
        ("pine", "medium", 38, 24),
        ("birch", "medium", 15, 32),
        ("birch", "small", 11, 36),
        ("palm", "medium", 38, 12),
        ("cherry", "large", 28, 19),
        ("cherry", "small", 34, 17),
    ]
    cards = []
    for species, size_name, tx, ty in grove:
        tree = build_tree(species, size_name, lod_low=False)
        base_z = h_at(tx, ty)
        cards += tree_cards(tree, tx + 0.5, ty + 0.5, float(base_z), lod_low=False)

    cam_z = h_at(22, 3) + 1.75
    img = render_voxels(
        types,
        eye=(22.0, 3.0, cam_z),
        target=(24.0, 22.0, cam_z - 1.0),
        width=1600, height=1000,
        fov_deg=64,
        sun=(0.42, -0.48, 0.76),
        sky_top=(0.30, 0.50, 0.86),
        sky_horizon=(0.74, 0.84, 0.94),
        fog_density=0.011,
        plants=plants,
        cards=cards,
    )
    out = _title(img, "Amalgam overworld block textures - eye-height grove: oak, pine, birch, palm and cherry trees, turf, path, crops and crossed plants")
    out.save(PREVIEWS / "overworld_scene_preview.png", optimize=True)
    print("wrote", PREVIEWS / "overworld_scene_preview.png")


def render_closeup() -> None:
    """Preview 3: grass block and stone block at one block distance."""
    load_textures_for_preview()
    nx, ny, nz = 3, 2, 1
    types = np.full((nx, ny, nz), -1, dtype=np.int32)
    types[0, 0, 0] = BLOCK_INDEX["grass"]
    types[1, 0, 0] = BLOCK_INDEX["stone"]
    types[2, 0, 0] = BLOCK_INDEX["planks_oak"]
    types[0, 1, 0] = BLOCK_INDEX["dirt"]
    types[1, 1, 0] = BLOCK_INDEX["stone_bricks"]
    types[2, 1, 0] = BLOCK_INDEX["leaves_oak"]
    plants = [(0, 0, 1, "grass"), (0, 1, 1, "flower")]
    img = render_voxels(
        types,
        eye=(1.05, -2.75, 1.62),
        target=(1.05, 0.35, 0.42),
        width=1400, height=1000,
        fov_deg=46,
        sun=(0.55, -0.62, 0.56),
        sky_top=(0.32, 0.52, 0.86),
        sky_horizon=(0.74, 0.84, 0.94),
        fog_density=0.0,
        ambient=0.5,
        plants=plants,
    )
    out = _title(img, "Amalgam overworld block textures - close up at one block distance: grass block, stone block, dirt, planks, bricks and leaf cluster")
    out.save(PREVIEWS / "overworld_closeup_preview.png", optimize=True)
    print("wrote", PREVIEWS / "overworld_closeup_preview.png")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--textures", action="store_true", help="only generate the texture files and manifest")
    parser.add_argument("--previews", action="store_true", help="only render the preview pictures")
    args = parser.parse_args()
    if not args.previews:
        generate_textures()
        write_plant_textures()
        write_tree_manifest()
    if not args.textures:
        PREVIEWS.mkdir(parents=True, exist_ok=True)
        render_block_grid()
        render_scene()
        render_closeup()


if __name__ == "__main__":
    main()
