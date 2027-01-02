#!/usr/bin/env python3
"""Generate the Amalgam overworld block library.

Grows the overworld block set to 300+ block types with a full family for every
existing block, stone families, wood species, coloured and decorated blocks,
building and village pieces, plants and farm blocks, and natural blocks.

Every new block gets:
  * one catalog entry with a unique placeable colour
  * an item definition under assets/common/items/overworld_library/
  * a unique icon under assets/voxygen/texture/overworld_library/icons/
  * unique top, bottom and side albedo/normal/roughness textures
  * a crafting recipe (and recipe group entry)
  * a world placement in the overworld block library yard
  * an i18n key and English stopgap text for all locales

The existing 75 overworld block types are listed in the catalog too, and each
gets slab, stair, wall, fence, door and/or trapdoor variants where it makes
sense. The existing overworld texture generator files are only read, never
rewritten.

Run from the repository root:
    python scripts/generate_overworld_block_library.py
    python scripts/generate_overworld_block_library.py --textures
    python scripts/generate_overworld_block_library.py --docs
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import random
import re
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
ITEMS = ROOT / "assets" / "common" / "items"
LIB_ITEMS = ITEMS / "overworld_library"
CATALOG_DIR = ROOT / "assets" / "common" / "overworld_library"
CATALOG = CATALOG_DIR / "blocks.ron"
RECIPE_FILE = ROOT / "assets" / "common" / "overworld_library_recipes.ron"
RECIPE_GROUP_FILE = ITEMS / "recipes" / "overworld_library.ron"
TEX_OUT = ROOT / "assets" / "voxygen" / "texture" / "overworld_library"
ICON_OUT = TEX_OUT / "icons"
EXISTING_MANIFEST = ROOT / "assets" / "voxygen" / "texture" / "overworld" / "manifest.ron"
I18N = ROOT / "assets" / "voxygen" / "i18n"
ITEM_I18N_MANIFEST = ROOT / "assets" / "common" / "item_i18n_manifest.ron"
ITEM_IMAGE_MANIFEST = ROOT / "assets" / "voxygen" / "item_image_manifest.ron"
DOC = ROOT / "docs" / "amalgam" / "OVERWORLD_BLOCKS.md"

SIZE = 32
SITE_BLOCKS = 12
RECIPE_GROUP_ITEM = "common.items.recipes.overworld_library"
ITEM_PREFIX = "common.items.overworld_library"

# Raw ingredients that are already gather sources or crafted in the overworld.
RAW_STONE = "common.items.crafting_ing.stones"
RAW_WOOD = "common.items.log.wood"
RAW_EARTH = "common.items.blocks.earth"
RAW_SAND = "common.items.blocks.sand"
RAW_SNOW = "common.items.blocks.snow"
RAW_ICE = "common.items.blocks.ice"
RAW_THREAD = "common.items.crafting_ing.sticky_thread"
RAW_FLOWER = "common.items.flowers.blue"

SHAPE_TITLE = {
    "block": "Block",
    "slab": "Slab",
    "stair": "Stairs",
    "wall": "Wall",
    "fence": "Fence",
    "door": "Door",
    "trapdoor": "Trapdoor",
    "boat": "Boat",
}

EXISTING = [
    ("grass", "Grass Block"),
    ("dirt", "Dirt"),
    ("coarse_dirt", "Coarse Dirt"),
    ("mud", "Mud"),
    ("clay", "Clay"),
    ("sand", "Sand"),
    ("sand_desert", "Desert Sand"),
    ("gravel", "Gravel"),
    ("water_edge", "Wet Shore"),
    ("moss", "Moss"),
    ("path", "Dirt Path"),
    ("farmland", "Farmland"),
    ("crop_soil", "Crop Soil"),
    ("snow", "Snow Block"),
    ("snow_packed", "Packed Snow"),
    ("ice", "Ice"),
    ("stone", "Stone"),
    ("stone_dark", "Dark Basalt"),
    ("stone_cold", "Cold Stone"),
    ("stone_warm", "Warm Sandstone"),
    ("stone_deep", "Deep Slate"),
    ("weak_rock", "Cracked Rock"),
    ("glowing_rock", "Glowing Rock"),
    ("granite", "Granite"),
    ("obsidian", "Obsidian"),
    ("cobble", "Cobblestone"),
    ("stone_mossy", "Mossy Stone"),
    ("stone_bricks", "Stone Bricks"),
    ("bricks", "Bricks"),
    ("plaster", "Plaster"),
    ("roof_tiles", "Roof Tiles"),
    ("thatch", "Thatch"),
    ("straw", "Straw"),
    ("hay", "Hay"),
    ("wattle", "Woven Wattle"),
    ("log_oak", "Oak Log"),
    ("log_pine", "Pine Log"),
    ("log_birch", "Birch Log"),
    ("log_palm", "Palm Log"),
    ("log_acacia", "Acacia Log"),
    ("log_redwood", "Redwood Log"),
    ("log_frostpine", "Frostpine Log"),
    ("log_dead", "Dead Log"),
    ("planks_oak", "Oak Planks"),
    ("planks_dark", "Dark Planks"),
    ("planks_light", "Light Planks"),
    ("leaves_oak", "Oak Leaves"),
    ("leaves_pine", "Pine Leaves"),
    ("leaves_palm", "Palm Leaves"),
    ("leaves_cherry", "Cherry Leaves"),
    ("leaves_autumn", "Autumn Leaves"),
    ("leaves_frostpine", "Frostpine Leaves"),
    ("leaves_mangrove", "Mangrove Leaves"),
    ("glowing_mushroom", "Glowing Mushroom"),
    ("ore_coal", "Coal Ore"),
    ("ore_copper", "Copper Ore"),
    ("ore_iron", "Iron Ore"),
    ("ore_tin", "Tin Ore"),
    ("ore_silver", "Silver Ore"),
    ("ore_gold", "Gold Ore"),
    ("ore_cobalt", "Cobalt Ore"),
    ("ore_velorite", "Velorite Ore"),
    ("ore_lodestone", "Lodestone Ore"),
    ("ore_bloodstone", "Bloodstone Ore"),
    ("gem_amethyst", "Amethyst Ore"),
    ("gem_ruby", "Ruby Ore"),
    ("metal_iron", "Iron Block"),
    ("metal_gold", "Gold Block"),
    ("metal_copper", "Copper Block"),
    ("metal_steel", "Steel Block"),
    ("glass", "Glass"),
    ("wool_white", "White Wool"),
    ("wool_red", "Red Wool"),
    ("wool_blue", "Blue Wool"),
    ("cloth", "Cloth"),
]

# base id -> (family, base rgb, texture style, tool)
BUILDING_BASES = [
    ("stone", "stone", (128, 130, 134), "stone", "Pick"),
    ("stone_dark", "stone", (72, 72, 78), "stone", "Pick"),
    ("stone_cold", "stone", (118, 138, 160), "stone", "Pick"),
    ("stone_warm", "stone", (170, 140, 106), "stone", "Pick"),
    ("stone_deep", "stone", (90, 94, 110), "stone", "Pick"),
    ("weak_rock", "stone", (136, 126, 110), "stone", "Pick"),
    ("granite", "stone", (150, 142, 132), "stone", "Pick"),
    ("obsidian", "stone", (44, 40, 56), "glass", "Pick"),
    ("cobble", "stone", (124, 120, 112), "cobble", "Pick"),
    ("stone_mossy", "stone", (122, 124, 122), "mossy", "Pick"),
    ("stone_bricks", "brick", (138, 134, 128), "brick", "Pick"),
    ("bricks", "brick", (164, 90, 72), "brick", "Pick"),
    ("plaster", "plaster", (214, 206, 190), "plaster", "Pick"),
    ("roof_tiles", "roof", (166, 84, 62), "roof", "Pick"),
    ("thatch", "thatch", (190, 164, 96), "thatch", "Axe"),
    ("straw", "thatch", (214, 190, 112), "thatch", "Axe"),
    ("hay", "thatch", (198, 172, 88), "thatch", "Axe"),
    ("wattle", "wicker", (160, 132, 92), "wicker", "Axe"),
    ("planks_oak", "wood", (158, 118, 70), "plank", "Axe"),
    ("planks_dark", "wood", (96, 64, 44), "plank", "Axe"),
    ("planks_light", "wood", (196, 166, 122), "plank", "Axe"),
    ("metal_iron", "metal", (196, 196, 200), "metal", "Pick"),
    ("metal_gold", "metal", (232, 192, 72), "metal", "Pick"),
    ("metal_copper", "metal", (196, 118, 66), "metal", "Pick"),
    ("metal_steel", "metal", (150, 154, 160), "metal", "Pick"),
    ("glass", "glass", (186, 214, 228), "glass", "Pick"),
    ("wool_white", "wool", (220, 214, 200), "wool", "Farming"),
    ("wool_red", "wool", (150, 44, 40), "wool", "Farming"),
    ("wool_blue", "wool", (48, 70, 130), "wool", "Farming"),
    ("cloth", "cloth", (176, 154, 120), "cloth", "Farming"),
]

LOG_BASES = [
    ("oak", (98, 74, 52)),
    ("pine", (84, 64, 48)),
    ("birch", (214, 208, 190)),
    ("palm", (156, 128, 88)),
    ("acacia", (140, 92, 62)),
    ("redwood", (128, 62, 46)),
    ("frostpine", (104, 120, 136)),
    ("dead", (118, 110, 100)),
]

GROUND_BASES = [
    ("grass", "earth", (92, 132, 58), "plant", "Shovel"),
    ("dirt", "earth", (112, 82, 56), "soil", "Shovel"),
    ("coarse_dirt", "earth", (98, 72, 50), "soil", "Shovel"),
    ("mud", "earth", (72, 58, 44), "soil", "Shovel"),
    ("clay", "earth", (156, 134, 116), "clay", "Shovel"),
    ("sand", "sand", (208, 190, 142), "sand", "Shovel"),
    ("sand_desert", "sand", (190, 144, 96), "sand", "Shovel"),
    ("gravel", "stone", (132, 128, 122), "cobble", "Shovel"),
    ("water_edge", "shore", (150, 140, 112), "sand", "Shovel"),
    ("moss", "plant", (72, 108, 48), "moss", "Axe"),
    ("path", "earth", (150, 130, 104), "soil", "Shovel"),
    ("farmland", "earth", (78, 56, 38), "soil", "Shovel"),
    ("crop_soil", "earth", (70, 50, 34), "soil", "Shovel"),
    ("snow", "snow", (232, 238, 246), "snow", "Shovel"),
    ("snow_packed", "snow", (214, 224, 236), "snow", "Shovel"),
    ("ice", "ice", (150, 192, 222), "ice", "Pick"),
]

STONE_FAMILIES = [
    ("granite", "Granite", (150, 142, 132), "cobble"),
    ("limestone", "Limestone", (196, 188, 168), "stone"),
    ("marble", "Marble", (224, 222, 216), "stone"),
    ("slate", "Slate", (78, 84, 92), "stone"),
    ("basalt", "Basalt", (66, 68, 74), "stone"),
    ("sandstone", "Sandstone", (206, 180, 132), "sand"),
    ("red_sandstone", "Red Sandstone", (176, 98, 72), "sand"),
    ("cobble", "Cobblestone", (124, 120, 112), "cobble"),
    ("mossy", "Mossy Stone", (108, 124, 92), "mossy"),
    ("cracked", "Cracked Stone", (116, 112, 106), "stone"),
    ("polished", "Polished Stone", (168, 166, 160), "stone"),
    ("bricks", "Bricks", (162, 84, 66), "brick"),
]

WOOD_SPECIES = [
    ("oak", "Oak", (98, 74, 52), (158, 118, 70)),
    ("pine", "Pine", (84, 64, 48), (132, 96, 62)),
    ("birch", "Birch", (214, 208, 190), (196, 172, 122)),
    ("palm", "Palm", (156, 128, 88), (176, 142, 92)),
    ("acacia", "Acacia", (140, 92, 62), (176, 110, 70)),
    ("redwood", "Redwood", (128, 62, 46), (146, 78, 58)),
    ("frostpine", "Frostpine", (104, 120, 136), (126, 142, 158)),
    ("dead", "Dead Wood", (118, 110, 100), (132, 122, 108)),
    ("mangrove", "Mangrove", (92, 76, 58), (118, 96, 72)),
    ("cherry", "Cherry", (110, 78, 70), (206, 148, 152)),
]

WOOD_PARTS = [
    ("log", "Log", "log"),
    ("stripped_log", "Stripped Log", "stripped"),
    ("planks", "Planks", "plank"),
    ("slab", "Slab", "plank"),
    ("stair", "Stairs", "plank"),
    ("fence", "Fence", "plank"),
    ("door", "Door", "plank"),
    ("trapdoor", "Trapdoor", "plank"),
    ("boat", "Boat", "plank"),
]

COLOURS = [
    ("white", "White", (236, 236, 232)),
    ("orange", "Orange", (232, 128, 40)),
    ("magenta", "Magenta", (196, 68, 190)),
    ("light_blue", "Light Blue", (96, 176, 222)),
    ("yellow", "Yellow", (238, 214, 68)),
    ("lime", "Lime", (128, 200, 56)),
    ("pink", "Pink", (234, 150, 176)),
    ("gray", "Gray", (96, 96, 100)),
    ("light_gray", "Light Gray", (158, 158, 154)),
    ("cyan", "Cyan", (52, 164, 168)),
    ("purple", "Purple", (128, 64, 176)),
    ("blue", "Blue", (58, 72, 168)),
    ("brown", "Brown", (116, 80, 52)),
    ("green", "Green", (84, 132, 52)),
    ("red", "Red", (172, 52, 48)),
    ("black", "Black", (32, 30, 36)),
]

BED_COLOURS = [
    ("white", "White", (236, 236, 232)),
    ("red", "Red", (172, 52, 48)),
    ("blue", "Blue", (58, 72, 168)),
    ("green", "Green", (84, 132, 52)),
    ("yellow", "Yellow", (238, 214, 68)),
    ("black", "Black", (32, 30, 36)),
    ("brown", "Brown", (116, 80, 52)),
    ("pink", "Pink", (234, 150, 176)),
]

BANNER_COLOURS = [
    ("red", "Red", (172, 52, 48)),
    ("blue", "Blue", (58, 72, 168)),
    ("green", "Green", (84, 132, 52)),
    ("yellow", "Yellow", (214, 178, 52)),
    ("white", "White", (232, 228, 216)),
    ("purple", "Purple", (128, 64, 176)),
]

WOOD_REF = {
    "oak": (158, 118, 70),
    "pine": (132, 96, 62),
    "dark": (96, 64, 44),
    "light": (196, 166, 122),
    "birch": (196, 172, 122),
    "acacia": (176, 110, 70),
    "cherry": (206, 148, 152),
}

CROP_STAGES = [("seedling", "Seedling", 0), ("growing", "Growing", 1), ("ripe", "Ripe", 2)]
CROPS = [
    ("wheat", "Wheat", (206, 188, 92)),
    ("carrot", "Carrot", (222, 130, 52)),
    ("potato", "Potato", (196, 172, 122)),
    ("beet", "Beet", (164, 52, 74)),
    ("cabbage", "Cabbage", (132, 180, 92)),
    ("onion", "Onion", (206, 188, 178)),
    ("tomato", "Tomato", (198, 62, 48)),
    ("pumpkin", "Pumpkin", (216, 132, 42)),
]

DYE_COLOUR = {cid: rgb for cid, _title, rgb in COLOURS}

ENTRIES: list[dict] = []
TEX_META: dict[str, dict] = {}
USED_COLORS: set[tuple[int, int, int]] = set()
USED_IDS: set[str] = set()
_COL_EXISTING = [
    (0x20, 65, 105, 53),
    (0x30, 91, 63, 43),
    (0x31, 192, 164, 105),
    (0x30, 120, 76, 48),
    (0x21, 238, 242, 248),
    (0x43, 154, 205, 226),
    (0x10, 105, 109, 116),
    (0x40, 60, 30, 0),
    (0x40, 220, 170, 160),
    (0x40, 110, 55, 10),
    (0x40, 80, 40, 10),
    (0x40, 126, 84, 52),
    (0x40, 150, 110, 60),
    (0x40, 110, 70, 50),
    (0x40, 95, 60, 45),
    (0x40, 100, 75, 50),
    (0x40, 175, 135, 75),
]


def clamp(v):
    return max(0, min(255, int(v)))


def hash_seed(text: str) -> int:
    return int.from_bytes(hashlib.sha256(text.encode()).digest()[:8], "big")


def write_lf(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text.encode("utf-8"))


def ron_str(text: str) -> str:
    return json.dumps(text)


def load_existing_colors() -> None:
    for kind, r, g, b in _COL_EXISTING:
        USED_COLORS.add((r, g, b))
    for path in ITEMS.rglob("*.ron"):
        try:
            text = path.read_text(encoding="utf-8")
        except OSError:
            continue
        for m in re.finditer(r"block:\s*\(\s*kind:\s*(\w+)\s*,\s*data:\s*\((\d+),\s*(\d+),\s*(\d+)\)", text):
            USED_COLORS.add((int(m.group(2)), int(m.group(3)), int(m.group(4))))


def unique_color(bid: str, base_rgb, index: int) -> tuple[int, int, int]:
    h = hashlib.sha256(f"owlib:{bid}".encode()).digest()
    shift = [h[i] - 128 for i in range(3)]
    color = tuple(clamp(base_rgb[i] + shift[i] // 10 + (index % 5) * 3 - 6) for i in range(3))
    step = 0
    while color in USED_COLORS:
        step += 1
        color = tuple(clamp(color[i] + ((step * (i + 2)) % 9) - 4) for i in range(3))
        if step > 2000:
            raise RuntimeError(f"could not find unique color for {bid}")
    USED_COLORS.add(color)
    return color


def station_for_family(family: str) -> str:
    if family in ("stone", "brick", "plaster", "metal", "glass", "crystal", "ice"):
        return "Forge"
    if family in ("tech", "machine", "power", "logistics", "automation", "ore"):
        return "Forge"
    if family in ("wood", "log", "thatch", "wicker", "roof", "furniture", "smithing"):
        return "CarpenterTable"
    if family in ("wool", "cloth", "carpet", "bed", "banner"):
        return "Loom"
    return "CraftingBench"


def recipe_inputs_for(family: str) -> list[tuple[str, int]]:
    if family in ("stone", "brick", "plaster", "cobble", "mossy", "roof"):
        return [(RAW_STONE, 1)]
    if family in ("metal", "smithing", "tech", "machine", "power", "logistics", "automation"):
        return [(RAW_STONE, 1), (RAW_WOOD, 1)]
    if family in ("ore",):
        return [(RAW_STONE, 1)]
    if family in ("glass", "crystal"):
        return [(RAW_STONE, 1), (RAW_SAND, 1)]
    if family in ("wood", "log", "thatch", "wicker", "furniture", "pot"):
        return [(RAW_WOOD, 1)]
    if family in ("wool", "cloth", "carpet", "bed", "banner"):
        return [(RAW_THREAD, 1)]
    if family in ("earth", "soil", "clay", "terracotta"):
        return [(RAW_EARTH, 1)]
    if family in ("sand", "glass_sand"):
        return [(RAW_SAND, 1)]
    if family in ("snow",):
        return [(RAW_SNOW, 1)]
    if family in ("ice",):
        return [(RAW_ICE, 1)]
    if family in ("plant", "crop", "sapling", "mushroom", "coral", "moss", "vine"):
        return [(RAW_EARTH, 1), (RAW_FLOWER, 1)]
    if family in ("ash", "charcoal", "sulfur", "salt"):
        return [(RAW_STONE, 1)]
    return [(RAW_STONE, 1)]


def add_existing() -> None:
    """Add the 75 existing overworld block types, read-only from the manifest."""
    manifest = EXISTING_MANIFEST.read_text(encoding="utf-8")
    layer_ids = re.findall(r'OverworldLayer\(\s*id:\s*"([^"]+)"', manifest)
    types = re.findall(
        r'OverworldBlockType\(id:\s*"([^"]+)",\s*name:\s*"([^"]+)",\s*top:\s*(-?\d+),\s*'
        r'bottom:\s*(-?\d+),\s*side:\s*(-?\d+),\s*rotated:\s*(-?\d+),\s*flags:\s*(\d+)\)',
        manifest,
    )
    by_id = {bid: (name, top, bottom, side, rotated, flags) for bid, name, top, bottom, side, rotated, flags in types}
    for bid, name in EXISTING:
        if bid not in by_id:
            raise RuntimeError(f"existing overworld block type {bid} missing from manifest")
        _, top, bottom, side, _rot, _flags = by_id[bid]
        top = int(top)
        bottom = int(bottom)
        side = int(side)
        tex = {
            "top": f"voxygen.texture.overworld.{layer_ids[top]}_albedo" if top >= 0 else "",
            "bottom": f"voxygen.texture.overworld.{layer_ids[bottom]}_albedo" if bottom >= 0 else "",
            "side": f"voxygen.texture.overworld.{layer_ids[side]}_albedo" if side >= 0 else "",
        }
        section = "existing"
        family = "existing"
        if bid.startswith("log_") or bid.startswith("planks_"):
            family = "wood"
        elif bid.startswith("leaves_"):
            family = "plant"
        elif bid.startswith("ore_") or bid.startswith("gem_"):
            family = "ore"
        elif bid.startswith("metal_") or bid == "glass":
            family = "metal"
        elif bid.startswith("wool_") or bid == "cloth":
            family = "wool"
        elif bid in ("stone", "stone_dark", "stone_cold", "stone_warm", "stone_deep", "weak_rock",
                     "granite", "obsidian", "cobble", "stone_mossy", "stone_bricks", "bricks",
                     "plaster", "roof_tiles", "thatch", "straw", "hay", "wattle", "glowing_rock"):
            family = "stone"
        ENTRIES.append({
            "id": bid,
            "name": name,
            "section": section,
            "family": family,
            "shape": "block",
            "existing": True,
            "glows": bid == "glowing_rock",
            "color": None,
            "item_id": None,
            "icon": None,
            "station_sprite": None,
            "tool": "Pick",
            "recipe": [],
            "found_in": "Existing overworld terrain block.",
            "block_kind": "Misc",
            "textures": tex,
        })
        USED_IDS.add(bid)


def add_new(
    section: str,
    bid: str,
    name: str,
    family: str,
    shape: str,
    base_rgb,
    style: str,
    *,
    glows: bool = False,
    tool: str = "Pick",
    station: str | None = None,
    found: str = "",
    recipe: list[tuple[str, int]] | None = None,
    output_amount: int = 1,
    faces: dict[str, str] | None = None,
    extra_meta: dict | None = None,
) -> None:
    if bid in USED_IDS:
        raise RuntimeError(f"duplicate block type id {bid}")
    idx = sum(1 for e in ENTRIES if not e["existing"])
    color = unique_color(bid, base_rgb, idx)
    item_id = f"{ITEM_PREFIX}.{bid}"
    sprite = station or station_for_family(family)
    inputs = recipe if recipe is not None else recipe_inputs_for(family)
    found_text = found or "Generated in the overworld block library yard."
    item_tex = f"voxygen.texture.overworld_library.{bid}"
    ENTRIES.append({
        "id": bid,
        "name": name,
        "section": section,
        "family": family,
        "shape": shape,
        "existing": False,
        "glows": glows,
        "color": color,
        "item_id": item_id,
        "icon": f"texture.overworld_library.icons.{bid}",
        "station_sprite": sprite,
        "tool": tool,
        "recipe": [(item, amount) for item, amount in inputs],
        "found_in": found_text,
        "block_kind": "Misc",
        "textures": {
            "top": f"{item_tex}_top_v0_albedo",
            "bottom": f"{item_tex}_bottom_v0_albedo",
            "side": f"{item_tex}_side_v0_albedo",
        },
        "_output_amount": output_amount,
    })
    USED_IDS.add(bid)
    meta = {"style": style, "rgb": tuple(base_rgb), "faces": faces or {}}
    if extra_meta:
        meta.update(extra_meta)
    TEX_META[bid] = meta


def add_existing_families() -> None:
    section = "existing_family"
    found = "Crafted from the existing overworld blocks for building across the world."
    for bid, family, rgb, style, tool in BUILDING_BASES:
        base_name = dict(EXISTING)[bid]
        for shape in ("slab", "stair", "wall", "fence", "door", "trapdoor"):
            out = 2 if shape == "slab" else 1
            add_new(
                section,
                f"{bid}_{shape}",
                f"{base_name} {SHAPE_TITLE[shape]}",
                family,
                shape,
                rgb,
                style,
                tool=tool,
                found=found,
                output_amount=out,
            )
    for species, rgb in LOG_BASES:
        base_name = f"{species.title()} Log"
        faces = {"top": "log_end", "bottom": "log_end", "side": "log_side"}
        for shape in ("slab", "stair", "wall", "fence"):
            out = 2 if shape == "slab" else 1
            add_new(
                section,
                f"log_{species}_{shape}",
                f"{base_name} {SHAPE_TITLE[shape]}",
                "log",
                shape,
                rgb,
                "log",
                tool="Axe",
                found="Crafted from overworld logs for cabins, palisades and paths.",
                faces=faces,
                output_amount=out,
            )
    for bid, family, rgb, style, tool in GROUND_BASES:
        base_name = dict(EXISTING)[bid]
        for shape in ("slab", "stair"):
            add_new(
                section,
                f"{bid}_{shape}",
                f"{base_name} {SHAPE_TITLE[shape]}",
                family,
                shape,
                rgb,
                style,
                tool=tool,
                found="Crafted from overworld ground for terraces and paths.",
                output_amount=2 if shape == "slab" else 1,
            )


def add_stone_families() -> None:
    found = "Stone outcrops, cliffs and cave walls in the overworld."
    for kind, title, rgb, style in STONE_FAMILIES:
        for shape in ("block", "slab", "stair", "wall"):
            out = 2 if shape == "slab" else 1
            add_new(
                "stone_family",
                f"stonefam_{kind}_{shape}",
                f"{title} {SHAPE_TITLE[shape]}",
                "stone",
                shape,
                rgb,
                style,
                tool="Pick",
                found=found,
                output_amount=out,
            )


def add_wood_species() -> None:
    found = "Woodland groves across the overworld; grown from saplings and felled with an axe."
    for species, title, log_rgb, plank_rgb in WOOD_SPECIES:
        for part, part_title, style in WOOD_PARTS:
            if part == "log":
                rgb = log_rgb
                faces = {"top": "log_end", "bottom": "log_end", "side": "log_side"}
            elif part == "stripped_log":
                rgb = tuple(int(c * 1.12 + 12) for c in log_rgb)
                faces = {"top": "log_end", "bottom": "log_end", "side": "stripped"}
            else:
                rgb = plank_rgb
                faces = None
            out = 2 if part == "slab" else 1
            add_new(
                "wood_species",
                f"wood_{species}_{part}",
                f"{title} {part_title}",
                "wood" if part != "log" and part != "stripped_log" else "log",
                "block" if part in ("log", "stripped_log", "planks") else part,
                rgb,
                style,
                tool="Axe",
                found=found,
                faces=faces,
                output_amount=out,
            )


def add_coloured() -> None:
    for cid, title, rgb in COLOURS:
        add_new(
            "coloured", f"dyed_wool_{cid}", f"{title} Wool", "wool", "block", rgb, "wool",
            tool="Farming", station="Loom",
            found="Crafted at the loom; used in village bedding and banners.",
        )
    for cid, title, rgb in COLOURS:
        add_new(
            "coloured", f"carpet_{cid}", f"{title} Carpet", "carpet", "carpet",
            tuple(int(c * 0.94) for c in rgb), "carpet",
            tool="Farming", station="Loom",
            found="Crafted at the loom; laid on village and town floors.",
        )
    for cid, title, rgb in COLOURS:
        add_new(
            "coloured", f"stained_glass_{cid}", f"{title} Stained Glass", "glass", "block",
            tuple(int(c * 0.86 + 24) for c in rgb), "glass",
            tool="Pick", station="Forge",
            found="Crafted at the forge; set in chapels, halls and lantern windows.",
        )
    for cid, title, rgb in COLOURS:
        add_new(
            "coloured", f"glazed_tile_{cid}", f"{title} Glazed Tile", "brick", "block",
            tuple(int(c * 0.9 + 12) for c in rgb), "glazed",
            tool="Pick", station="Forge",
            found="Crafted at the forge; used for town floors, fountains and hearths.",
        )
    for cid, title, rgb in BED_COLOURS:
        add_new(
            "coloured", f"bed_{cid}", f"{title} Bed", "bed", "bed",
            rgb, "bed",
            tool="Farming", station="Loom",
            found="Crafted at the loom; furnishes village houses, inns and barracks.",
        )


def add_building() -> None:
    found = "Villages, workshops and player builds across the overworld."

    def simple(prefix, title, shape, family, rgb, style, count_items, *, station=None, glows=False, tool="Axe", extra_found=None):
        for i, (suffix, label, item_rgb) in enumerate(count_items):
            add_new(
                "building", f"{prefix}_{suffix}", f"{label}" if label else title,
                family, shape, item_rgb if item_rgb else rgb, style,
                tool=tool, station=station, glows=glows,
                found=extra_found or found,
                output_amount=1,
            )

    for sp in ("oak", "pine", "birch", "acacia"):
        add_new("building", f"ladder_{sp}", f"{sp.title()} Ladder", "wood", "ladder",
                WOOD_REF[sp], "plank", tool="Axe", found=found)
    for sp in ("oak", "pine", "light"):
        add_new("building", f"scaffolding_{sp}", f"{sp.title()} Scaffolding", "wood", "scaffolding",
                WOOD_REF[sp], "plank", tool="Axe", found="Build sites, mines and harbour repairs across the overworld.")
    for sp in ("oak", "dark", "light", "cherry"):
        add_new("building", f"bookshelf_{sp}", f"{sp.title()} Bookshelf", "furniture", "bookshelf",
                WOOD_REF[sp], "bookshelf", tool="Axe", found="Village halls, mage towers and libraries.")
    for sp in ("oak", "dark", "pine"):
        add_new("building", f"barrel_{sp}", f"{sp.title()} Barrel", "furniture", "barrel",
                WOOD_REF[sp], "barrel", tool="Axe", found="Taverns, docks, cellars and farms.")
    for sp in ("oak", "dark", "light"):
        add_new("building", f"crate_{sp}", f"{sp.title()} Crate", "furniture", "crate",
                WOOD_REF[sp], "crate", tool="Axe", found="Village stores, docks and workshops.")
    for bid, title, rgb in [("hay", "Hay Bale", (198, 172, 88)), ("straw", "Straw Bale", (214, 190, 112)), ("meadow", "Meadow Bale", (166, 176, 92))]:
        add_new("building", f"hay_bale_{bid}", title, "thatch", "block", rgb, "thatch",
                tool="Axe", found="Farm yards and barns across the overworld.")
    for bid, title, rgb in [("clay", "Clay Flower Pot", (172, 112, 84)), ("terracotta", "Terracotta Flower Pot", (194, 108, 72)), ("stone", "Stone Flower Pot", (146, 146, 144))]:
        add_new("building", f"flower_pot_{bid}", title, "pot", "block", rgb, "clay",
                tool="Pick", station="CraftingBench", found="Village windowsills, gardens and market stalls.")
    for bid, title, rgb in [("iron", "Iron Lantern", (120, 122, 128)), ("copper", "Copper Lantern", (186, 116, 66)), ("gold", "Gold Lantern", (222, 184, 70)), ("glass", "Glass Lantern", (206, 226, 232)), ("stone", "Stone Lantern", (150, 148, 142))]:
        add_new("building", f"lantern_{bid}", title, "metal", "lantern", rgb, "lantern",
                tool="Pick", station="Anvil", glows=True, found="Town streets, gates, mines and harbour posts.")
    for bid, title, rgb in [("iron", "Iron Chain", (132, 134, 140)), ("copper", "Copper Chain", (186, 116, 66)), ("gold", "Gold Chain", (222, 184, 70))]:
        add_new("building", f"chain_{bid}", title, "metal", "chain", rgb, "chain",
                tool="Pick", station="Anvil", found="Harbours, bridges, gates and dungeons.")
    for cid, title, rgb in BANNER_COLOURS:
        add_new("building", f"banner_{cid}", f"{title} Banner", "banner", "banner", rgb, "banner",
                tool="Farming", station="Loom", found="Town halls, market squares and kingdom keeps.")
    for sp in ("oak", "pine", "birch", "acacia"):
        add_new("building", f"sign_{sp}", f"{sp.title()} Sign", "furniture", "sign",
                WOOD_REF[sp], "sign", tool="Axe", found="Village roads, shops and farm gates.")
    for bid, title, rgb, style in [("stone", "Stone Chimney", (132, 130, 128), "stone"), ("brick", "Brick Chimney", (156, 86, 68), "brick"), ("cobble", "Cobblestone Chimney", (124, 120, 112), "cobble"), ("plaster", "Plaster Chimney", (214, 206, 190), "plaster")]:
        add_new("building", f"chimney_{bid}", title, "stone", "chimney", rgb, style,
                tool="Pick", station="Forge", found="Cottages, smithies and town houses.")
    for bid, title, rgb, style in [("tile", "Tile Roof Ridge", (166, 84, 62), "roof"), ("slate", "Slate Roof Ridge", (80, 86, 94), "roof"), ("copper", "Copper Roof Ridge", (86, 154, 132), "metal"), ("dark", "Dark Roof Ridge", (86, 62, 52), "roof")]:
        add_new("building", f"roof_ridge_{bid}", title, "roof", "roof_ridge", rgb, style,
                tool="Pick", station="CraftingBench", found="Cottages, halls and towers.")
    for sp in ("oak", "pine", "birch", "acacia", "dark", "light"):
        add_new("building", f"window_frame_{sp}", f"{sp.title()} Window Frame", "furniture", "window_frame",
                WOOD_REF[sp], "plank", tool="Axe", station="CarpenterTable", found="Cottages, halls and workshops.")
    for bid, title, rgb in [("oak", "Oak Shutter", (132, 98, 62)), ("red", "Red Shutter", (162, 58, 52)), ("blue", "Blue Shutter", (64, 86, 158)), ("green", "Green Shutter", (86, 128, 62)), ("white", "White Shutter", (222, 218, 206)), ("dark", "Dark Shutter", (88, 62, 44))]:
        add_new("building", f"shutter_{bid}", title, "furniture", "shutter", rgb, "plank",
                tool="Axe", station="CarpenterTable", found="Village houses and town shopfronts.")
    for sp in ("oak", "pine", "dark", "cherry"):
        add_new("building", f"table_{sp}", f"{sp.title()} Table", "furniture", "table",
                WOOD_REF[sp], "furniture", tool="Axe", found="Taverns, halls, kitchens and libraries.")
    for sp in ("oak", "pine", "dark", "cherry"):
        add_new("building", f"chair_{sp}", f"{sp.title()} Chair", "furniture", "chair",
                WOOD_REF[sp], "furniture", tool="Axe", found="Taverns, halls, kitchens and libraries.")
    for sp in ("oak", "pine", "dark", "light"):
        add_new("building", f"shelf_{sp}", f"{sp.title()} Shelf", "furniture", "shelf",
                WOOD_REF[sp], "furniture", tool="Axe", found="Houses, workshops, shops and stores.")
    for bid, title, rgb, style in [("stone", "Stone Oven", (140, 138, 134), "stone"), ("brick", "Brick Oven", (158, 88, 68), "brick"), ("clay", "Clay Oven", (172, 122, 92), "clay")]:
        add_new("building", f"oven_{bid}", title, "brick", "oven", rgb, style,
                tool="Pick", station="Forge", found="Village bakeries, taverns and town kitchens.")
    for bid, title, rgb, style, station in [
        ("anvil", "Smithing Anvil Block", (86, 88, 96), "metal", "Anvil"),
        ("forge", "Smithing Forge Block", (128, 74, 60), "brick", "Anvil"),
        ("bellows", "Smithing Bellows", (132, 104, 72), "plank", "Anvil"),
        ("quench", "Quench Trough", (120, 130, 136), "plank", "Anvil"),
        ("grindstone", "Grindstone Block", (150, 148, 140), "cobble", "Anvil"),
        ("coal_forge", "Coal Forge Block", (58, 56, 62), "stone", "Anvil"),
        ("smithing_table", "Smithing Table", (116, 86, 60), "plank", "Anvil"),
    ]:
        add_new("building", f"smithing_{bid}", title, "smithing", "block", rgb, style,
                tool="Pick", station=station, found="Smithies, forges and barracks armourers.")


def add_round5_furniture() -> None:
    # Round 5 parlour and bedroom furniture.
    r5_found = "Houses, halls, taverns, inns and village squares across the overworld."
    for sp, title in [("oak", "Oak"), ("pine", "Pine"), ("birch", "Birch"), ("dark", "Dark"), ("cherry", "Cherry")]:
        add_new("building", f"bench_{sp}", f"{title} Bench", "furniture", "block",
                WOOD_REF[sp], "furniture", tool="Axe", station="CarpenterTable", found=r5_found)
    for sp, title in [("oak", "Oak"), ("pine", "Pine"), ("dark", "Dark"), ("cherry", "Cherry")]:
        add_new("building", f"stool_{sp}", f"{title} Stool", "furniture", "block",
                WOOD_REF[sp], "furniture", tool="Axe", station="CarpenterTable", found=r5_found)
    for sp, title in [("oak", "Oak"), ("pine", "Pine"), ("birch", "Birch"), ("dark", "Dark"), ("cherry", "Cherry")]:
        add_new("building", f"wardrobe_{sp}", f"{title} Wardrobe", "furniture", "block",
                WOOD_REF[sp], "plank", tool="Axe", station="CarpenterTable", found=r5_found)
    for sp, title in [("oak", "Oak"), ("pine", "Pine"), ("birch", "Birch"), ("dark", "Dark"), ("cherry", "Cherry")]:
        add_new("building", f"dresser_{sp}", f"{title} Dresser", "furniture", "block",
                WOOD_REF[sp], "furniture", tool="Axe", station="CarpenterTable", found=r5_found)
    for bid, title, rgb in [("red", "Red Woven Rug", (154, 62, 56)), ("blue", "Blue Woven Rug", (62, 86, 148)),
                            ("green", "Green Woven Rug", (74, 122, 68)), ("gold", "Gold Woven Rug", (196, 156, 62))]:
        add_new("building", f"rug_{bid}", title, "furniture", "block", rgb, "carpet",
                tool="Farming", station="Loom", found=r5_found)
    for sp, title in [("oak", "Oak"), ("pine", "Pine"), ("birch", "Birch")]:
        add_new("building", f"cot_{sp}", f"{title} Camp Cot", "furniture", "block",
                WOOD_REF[sp], "bed", tool="Axe", station="CarpenterTable", found=r5_found)
    for sp, title in [("oak", "Oak"), ("dark", "Dark")]:
        add_new("building", f"footstool_{sp}", f"{title} Footstool", "furniture", "block",
                WOOD_REF[sp], "furniture", tool="Axe", station="CarpenterTable", found=r5_found)
    add_new("building", "mirror_brass", "Brass Mirror", "furniture", "block", (198, 164, 82), "metal",
            tool="Pick", station="Anvil", found=r5_found)
    add_new("building", "mirror_oak", "Oak Mirror", "furniture", "block", (164, 132, 82), "furniture",
            tool="Axe", station="CarpenterTable", found=r5_found)
def add_plants() -> None:
    found_soil = "Farm plots, garden beds and tilled fields in the overworld."
    for bid, title, rgb, style in [("loam", "Loam Soil", (126, 94, 64), "soil"), ("silt", "Silt Soil", (142, 122, 92), "soil"), ("peat", "Peat Soil", (74, 58, 44), "soil")]:
        add_new("plants", f"soil_{bid}", title, "earth", "block", rgb, style,
                tool="Shovel", found=found_soil)
    for cid, title, fruit_rgb in CROPS:
        for stage_id, stage_title, stage in CROP_STAGES:
            rgb = (86, 62, 42) if stage < 2 else (98, 72, 46)
            add_new(
                "plants", f"crop_{cid}_{stage_id}", f"{title} Crop ({stage_title})", "crop", "crop",
                rgb, "crop", tool="Axe",
                found="Farm plots across the overworld; grown from seeds in tilled soil.",
                extra_meta={"stage": stage, "fruit": fruit_rgb},
            )
    for bid, title, rgb, style in [("short", "Short Grass Patch", (92, 136, 62), "plant"), ("tall", "Tall Grass Patch", (78, 128, 54), "plant"), ("dry", "Dry Grass Patch", (168, 152, 92), "plant"), ("lush", "Lush Grass Patch", (64, 132, 58), "plant")]:
        add_new("plants", f"grass_patch_{bid}", title, "plant", "patch", rgb, style,
                tool="Axe", found="Biomes, meadows, savannahs and wetlands.")
    for bid, title, rgb in [("ivy", "Ivy Vine", (68, 108, 52)), ("flowering", "Flowering Vine", (86, 128, 72)), ("cave", "Cave Vine", (62, 96, 68)), ("hanging", "Hanging Vine", (72, 112, 58))]:
        add_new("plants", f"vine_{bid}", title, "vine", "vine", rgb, "vine",
                tool="Axe", found="Jungles, caves, ruins and wetland trees.")
    for bid, title, rgb in [("green", "Green Lily Pad", (76, 136, 72)), ("flower", "Flowering Lily Pad", (92, 144, 82))]:
        add_new("plants", f"lily_pad_{bid}", title, "plant", "lily_pad", rgb, "plant",
                tool="Axe", found="Ponds, slow rivers and marsh pools.")
    for bid, title, rgb in [("soft", "Soft Moss", (74, 112, 52)), ("wet", "Wet Moss", (58, 100, 48)), ("hanging", "Hanging Moss", (86, 118, 62))]:
        add_new("plants", f"moss_{bid}", title, "moss", "patch", rgb, "moss",
                tool="Axe", found="Forest floors, cave mouths and damp stone.")
    for bid, title, rgb, glows in [("pale", "Pale Lichen", (176, 180, 160), False), ("golden", "Golden Lichen", (194, 164, 72), False), ("glowing", "Glowing Lichen", (118, 190, 164), True)]:
        add_new("plants", f"lichen_{bid}", title, "moss", "patch", rgb, "moss",
                tool="Axe", glows=glows, found="Caves, cliffs and northern woodland rocks.")
    for bid, title, rgb, glows in [("brown", "Brown Mushroom", (124, 92, 66), False), ("red", "Red Mushroom", (172, 58, 48), False), ("pale", "Pale Mushroom", (198, 188, 164), False), ("glowcap", "Glowcap Mushroom", (70, 150, 160), True), ("cave", "Cave Mushroom", (98, 108, 120), False), ("giant", "Giant Mushroom", (146, 96, 76), False)]:
        add_new("plants", f"mushroom_{bid}", title, "mushroom", "mushroom", rgb, "mushroom",
                tool="Axe", glows=glows, found="Forest floors, caves and damp hollows.")
    for bid, title, rgb in [("common", "Common Reeds", (138, 158, 86)), ("tall", "Tall Reeds", (118, 148, 76)), ("flowering", "Flowering Reeds", (154, 146, 118))]:
        add_new("plants", f"reeds_{bid}", title, "plant", "reeds", rgb, "plant",
                tool="Axe", found="River banks, marsh edges and lake shores.")
    for bid, title, rgb in [("green", "Green Cactus", (86, 142, 78)), ("flowering", "Flowering Cactus", (96, 148, 86)), ("barrel", "Barrel Cactus", (108, 150, 88))]:
        add_new("plants", f"cactus_{bid}", title, "plant", "cactus", rgb, "plant",
                tool="Axe", found="Desert and savannah biomes across the overworld.")
    for bid, title, rgb in [("red", "Red Berry Bush", (92, 128, 58)), ("blue", "Blue Berry Bush", (78, 118, 66)), ("black", "Black Berry Bush", (74, 104, 58)), ("golden", "Golden Berry Bush", (120, 138, 62))]:
        add_new("plants", f"berry_bush_{bid}", title, "plant", "bush", rgb, "leaves",
                tool="Axe", found="Forest edges, meadows and wetlands.")
    for sp, title in [("oak", "Oak Sapling"), ("pine", "Pine Sapling"), ("birch", "Birch Sapling"), ("acacia", "Acacia Sapling"), ("cherry", "Cherry Sapling"), ("mangrove", "Mangrove Sapling")]:
        rgb = WOOD_REF.get(sp, (100, 130, 66))
        add_new("plants", f"sapling_{sp}", title, "sapling", "sapling",
                tuple(int(c * 0.5 + 52) for c in rgb), "leaves",
                tool="Axe", found="Grasslands and forests; grows into a mature tree.")


def add_natural() -> None:
    found = "Caves, shorelines, mineral seams and cold biomes of the overworld."
    groups = [
        ("mud_brick", "Mud Brick", "brick", "block", (132, 100, 78), "brick", [
            ("raw", "Raw Mud Brick"), ("cracked", "Cracked Mud Brick"), ("mortared", "Mortared Mud Brick")]),
        ("clay_block", "Clay Block", "clay", "block", (162, 132, 108), "clay", [
            ("red", "Red Clay Block"), ("gray", "Gray Clay Block"), ("terracotta", "Terracotta Block")]),
    ]
    for prefix, title, family, shape, rgb, style, items in groups:
        for suffix, name in items:
            add_new("natural", f"{prefix}_{suffix}", name, family, shape, rgb, style,
                    tool="Pick" if family in ("brick",) else "Shovel", found=found)
    add_new("natural", "packed_ice_block", "Packed Ice Block", "ice", "block", (198, 216, 234), "ice",
            tool="Pick", found=found)
    add_new("natural", "packed_ice_snowy", "Snowy Packed Ice", "ice", "block", (216, 228, 240), "ice",
            tool="Pick", found=found)
    add_new("natural", "blue_ice_block", "Blue Ice Block", "ice", "block", (126, 172, 226), "ice",
            tool="Pick", found="Frozen caves and cold coastlines of the overworld.")
    add_new("natural", "blue_ice_deep", "Deep Blue Ice", "ice", "block", (92, 138, 204), "ice",
            tool="Pick", found="Frozen caves and cold coastlines of the overworld.")
    for suffix, name, mul in [("thin", "Thin Snow Layer", 0.96), ("mid", "Mid Snow Layer", 1.0), ("deep", "Deep Snow Layer", 1.04)]:
        add_new("natural", f"snow_layer_{suffix}", name, "snow", "snow_layer",
                tuple(clamp(c * mul) for c in (232, 238, 246)), "snow", tool="Shovel",
                found="Snowfields, tundra and mountain tops of the overworld.")
    for suffix, name, rgb in [("block", "Dripstone Block", (152, 138, 122)), ("thin", "Thin Dripstone", (162, 148, 132)), ("icicle", "Dripstone Icicle", (172, 158, 142))]:
        add_new("natural", f"dripstone_{suffix}", name, "stone", "block", rgb, "stone",
                tool="Pick", found="Caves and limestone cliffs of the overworld.")
    for suffix, name, rgb in [("small", "Small Stalagmite", (142, 128, 114)), ("medium", "Medium Stalagmite", (134, 120, 108)), ("large", "Large Stalagmite", (126, 114, 102))]:
        add_new("natural", f"stalagmite_{suffix}", name, "stone", "stalagmite", rgb, "stone",
                tool="Pick", found="Cave floors across the overworld.")
    coral = [
        ("tube", "Tube Coral", (196, 96, 112), False),
        ("brain", "Brain Coral", (206, 154, 86), False),
        ("branch", "Branch Coral", (168, 92, 164), False),
        ("fan", "Fan Coral", (96, 168, 172), False),
        ("dead", "Dead Coral", (156, 150, 138), False),
        ("glowing", "Glowing Coral", (96, 198, 190), True),
    ]
    for suffix, name, rgb, glows in coral:
        add_new("natural", f"coral_{suffix}", name, "coral", "coral", rgb, "coral",
                tool="Pick", glows=glows, found="Shallow seas, reefs and sea caves of the overworld.")
    for suffix, name, rgb in [("dry", "Sponge", (186, 172, 104)), ("wet", "Wet Sponge", (146, 166, 94))]:
        add_new("natural", f"sponge_{suffix}", name, "plant", "block", rgb, "sponge",
                tool="Axe", found="Shallow seas and reef floors of the overworld.")
    for suffix, name, rgb in [("short", "Short Sea Grass", (62, 130, 108)), ("tall", "Tall Sea Grass", (52, 118, 98)), ("flowering", "Flowering Sea Grass", (86, 146, 112))]:
        add_new("natural", f"sea_grass_{suffix}", name, "plant", "reeds", rgb, "plant",
                tool="Axe", found="Shallow seas and sea caves of the overworld.")
    for suffix, name, rgb in [("block", "Ash Block", (118, 112, 108)), ("brick", "Ash Brick", (128, 104, 92)), ("gravel", "Ash Gravel", (104, 100, 98))]:
        add_new("natural", f"ash_{suffix}", name, "ash", "block", rgb, "soil",
                tool="Shovel", found="Volcanic slopes and burned biomes of the overworld.")
    for suffix, name, rgb in [("block", "Charcoal Block", (62, 58, 56)), ("brick", "Charcoal Brick", (74, 68, 64))]:
        add_new("natural", f"charcoal_{suffix}", name, "charcoal", "block", rgb, "brick",
                tool="Pick", found="Burn sites, kilns and volcanic biomes of the overworld.")
    for suffix, name, rgb in [("block", "Sulfur Block", (210, 198, 84)), ("cluster", "Sulfur Cluster", (222, 206, 96))]:
        add_new("natural", f"sulfur_{suffix}", name, "sulfur", "block", rgb, "crystal",
                tool="Pick", found="Volcanic caves and hot springs of the overworld.")
    for suffix, name, rgb in [("block", "Salt Block", (228, 224, 214)), ("crystal", "Salt Crystal", (238, 236, 228))]:
        add_new("natural", f"salt_{suffix}", name, "salt", "block", rgb, "crystal",
                tool="Pick", found="Salt flats, beaches and dry lakebeds of the overworld.")
    crystals = [
        ("amethyst", "Amethyst Crystal Block", (156, 92, 206)),
        ("ruby", "Ruby Crystal Block", (198, 44, 62)),
        ("emerald", "Emerald Crystal Block", (62, 172, 118)),
        ("sapphire", "Sapphire Crystal Block", (64, 112, 206)),
        ("topaz", "Topaz Crystal Block", (228, 178, 62)),
        ("diamond", "Diamond Crystal Block", (166, 224, 228)),
    ]
    for suffix, name, rgb in crystals:
        add_new("natural", f"crystal_{suffix}", name, "crystal", "block", rgb, "crystal",
                tool="Pick", glows=True, found="Crystal caverns, deep caves and mineral seams of the overworld.")


TECH_MATERIALS = [
    ("andesite_alloy", "Andesite Alloy", (150, 148, 140), "andesite_alloy", "metal", False),
    ("brass", "Brass", (196, 152, 72), "brass_block", "metal", False),
    ("copper", "Copper", (184, 108, 62), "copper_block", "metal", False),
    ("zinc", "Zinc", (168, 176, 184), "zinc_block", "metal", False),
    ("steel", "Steel", (134, 142, 152), "steel_block", "metal", False),
    ("iron", "Iron", (118, 122, 128), "iron_block", "metal", False),
    ("bronze", "Bronze", (166, 118, 72), "bronze_block", "metal", False),
    ("charge_crystal", "Charge Crystal", (98, 196, 206), "charge_crystal_block", "crystal", True),
]


def add_tech() -> None:
    tech_found = "Crafted at a forge or crafting bench; powers machines, pipes and contraptions across the overworld."
    for mat, title, rgb, base_id, style, glows in TECH_MATERIALS:
        name = title if mat in ("andesite_alloy", "brass") else f"{title} Block"
        if mat == "brass":
            name = "Block of Brass"
        add_new("tech_parts", base_id, name, "crystal" if glows else "metal", "block",
                rgb, style, tool="Pick", station="Forge", glows=glows, found=tech_found)
        for shape in ("slab", "stair", "wall"):
            add_new("tech_parts", f"{base_id}_{shape}", f"{title} {SHAPE_TITLE[shape]}",
                    "crystal" if glows else "metal", shape, rgb, style, tool="Pick",
                    station="Forge", glows=glows, found=tech_found,
                    output_amount=2 if shape == "slab" else 1)
        casing_id = "andesite_casing" if mat == "andesite_alloy" else f"{mat}_casing"
        add_new("tech_parts", casing_id, f"{title} Casing", "metal", "block",
                tuple(int(c * 0.94 + 10) for c in rgb), "casing", tool="Pick",
                station="Forge", glows=glows, found=tech_found)
        for part, part_title, pstyle in [
            ("fluid_pipe", "Fluid Pipe", "pipe"),
            ("item_pipe", "Item Pipe", "pipe"),
            ("shaft", "Shaft", "cog"),
            ("small_cogwheel", "Small Cogwheel", "cog"),
            ("large_cogwheel", "Large Cogwheel", "cog"),
            ("tunnel", "Tunnel", "machine"),
        ]:
            bid = ("andesite_tunnel" if mat == "andesite_alloy" else f"{mat}_tunnel") if part == "tunnel" else f"{mat}_{part}"
            add_new("tech_parts", bid, f"{title} {part_title}", "metal", "block",
                    tuple(int(c * 0.92 + 6) for c in rgb), pstyle, tool="Pick",
                    station="Forge", glows=glows, found=tech_found)
        for part, part_title, pstyle in [
            ("grating", "Grating", "grating"),
            ("riveted_plate", "Riveted Plate", "metal"),
            ("beam", "Beam", "beam"),
            ("panel", "Panel", "casing"),
            ("vent", "Vent", "vent"),
        ]:
            add_new("tech_parts", f"{mat}_{part}", f"{title} {part_title}", "metal", "block",
                    tuple(int(c * 0.88 + 8) for c in rgb), pstyle, tool="Pick",
                    station="Forge", glows=glows, found=tech_found)
    for bid, title, rgb, style, glows in [
        ("fluid_pipe", "Fluid Pipe", (142, 146, 150), "pipe", False),
        ("item_pipe", "Item Pipe", (156, 142, 122), "pipe", False),
        ("shaft", "Shaft", (126, 122, 114), "cog", False),
        ("small_cogwheel", "Small Cogwheel", (152, 138, 110), "cog", False),
        ("large_cogwheel", "Large Cogwheel", (138, 128, 108), "cog", False),
        ("cogwheel_casing", "Cogwheel Casing", (132, 126, 116), "casing", False),
        ("gearbox", "Gearbox", (120, 122, 126), "machine", False),
        ("clutch", "Clutch", (136, 128, 116), "machine", False),
        ("gearshift", "Gearshift", (128, 120, 108), "machine", False),
        ("belt", "Belt", (92, 86, 78), "belt", False),
        ("chain_drive", "Chain Drive", (118, 116, 112), "chain", False),
        ("bearing", "Bearing", (144, 140, 132), "cog", False),
    ]:
        add_new("tech_parts", bid, title, "metal", "block", rgb, style,
                tool="Pick", station="Forge", glows=glows, found=tech_found)

    power_found = "Power generation for Create-style contraptions; craft at a forge and place near water, open air or a heated boiler."
    for bid, title, rgb, style in [
        ("water_wheel", "Water Wheel", (136, 104, 70), "plank"),
        ("windmill_sail", "Windmill Sail", (218, 210, 190), "wool"),
        ("windmill_bearing", "Windmill Bearing", (132, 126, 112), "cog"),
        ("hand_crank", "Hand Crank", (146, 132, 110), "cog"),
        ("steam_engine", "Steam Engine", (118, 120, 126), "machine"),
        ("boiler", "Boiler", (128, 112, 100), "machine"),
        ("furnace_heater", "Furnace Heater", (122, 92, 76), "brick"),
        ("flywheel", "Flywheel", (116, 118, 122), "cog"),
    ]:
        add_new("power", bid, title, "power", "block", rgb, style,
                tool="Pick", station="Forge", found=power_found)
    for bid, title, rgb, style in [
        ("large_water_wheel", "Large Water Wheel", (128, 98, 68), "plank"),
        ("dark_water_wheel", "Dark Oak Water Wheel", (102, 76, 54), "plank"),
        ("windmill_sail_white", "White Windmill Sail", (232, 228, 216), "wool"),
        ("windmill_sail_red", "Red Windmill Sail", (184, 64, 56), "wool"),
        ("boiler_copper", "Copper Boiler", (174, 110, 70), "machine"),
        ("boiler_brass", "Brass Boiler", (188, 150, 76), "machine"),
        ("boiler_steel", "Steel Boiler", (128, 136, 146), "machine"),
        ("steam_engine_brass", "Brass Steam Engine", (180, 146, 82), "machine"),
    ]:
        add_new("power", bid, title, "power", "block", rgb, style,
                tool="Pick", station="Forge", found=power_found)

    proc_found = "Processing machine; needs rotation from a shaft or cogwheel network to work."
    proc = [
        ("mechanical_press", "Mechanical Press", (124, 126, 132), "machine"),
        ("mechanical_mixer", "Mechanical Mixer", (132, 126, 118), "machine"),
        ("millstone", "Millstone", (156, 150, 140), "stone"),
        ("mechanical_saw", "Mechanical Saw", (148, 144, 136), "machine"),
        ("mechanical_drill", "Mechanical Drill", (134, 126, 112), "machine"),
        ("mechanical_crafter", "Mechanical Crafter", (140, 118, 88), "machine"),
        ("deployer", "Deployer", (122, 128, 134), "machine"),
        ("crusher", "Crusher", (118, 110, 102), "machine"),
        ("fan", "Fan", (152, 158, 162), "machine"),
        ("funnel", "Funnel", (142, 136, 124), "pipe"),
        ("chute", "Chute", (130, 122, 110), "pipe"),
    ]
    for bid, title, rgb, style in proc:
        add_new("processing", bid, title, "machine", "block", rgb, style,
                tool="Pick", station="Forge", found=proc_found)
    for base, title, rgb, style in proc:
        add_new("processing", f"brass_{base}", f"Brass {title}", "machine", "block",
                tuple(int(c * 0.72 + 60) for c in rgb), style,
                tool="Pick", station="Forge", found=proc_found)
    for base, title, rgb in [("mechanical_press", "Mechanical Press", (136, 140, 148)), ("crusher", "Crusher", (128, 132, 140))]:
        add_new("processing", f"steel_{base}", f"Steel {title}", "machine", "block", rgb, "machine",
                tool="Pick", station="Forge", found=proc_found)

    log_found = "Item and fluid logistics for machines, storage and Create-style signals."
    for bid, title, rgb, style, glows in [
        ("conveyor_belt", "Conveyor Belt", (88, 82, 74), "belt", False),
        ("item_vault", "Item Vault", (132, 124, 110), "casing", False),
        ("fluid_tank", "Fluid Tank", (118, 136, 148), "casing", False),
        ("pump", "Pump", (136, 142, 148), "machine", False),
        ("depot", "Depot", (144, 128, 102), "casing", False),
        ("signal_button", "Signal Button", (182, 142, 88), "casing", False),
        ("signal_lever", "Signal Lever", (154, 132, 102), "casing", False),
        ("signal_pressure_plate", "Signal Pressure Plate", (140, 136, 126), "casing", False),
        ("signal_wire", "Signal Wire", (176, 74, 62), "wire", False),
        ("signal_lamp", "Signal Lamp", (236, 208, 120), "lantern", True),
        ("signal_timer", "Signal Timer", (128, 132, 136), "machine", False),
    ]:
        add_new("logistics", bid, title, "logistics", "block", rgb, style,
                tool="Pick", station="CraftingBench", glows=glows, found=log_found)
    for cid, title, rgb in COLOURS:
        add_new("logistics", f"signal_lamp_{cid}", f"{title} Signal Lamp", "logistics", "block",
                tuple(int(c * 0.8 + 40) for c in rgb), "lantern", tool="Pick",
                station="CraftingBench", glows=True, found=log_found)
    for mat, title, rgb in [("copper", "Copper", (184, 108, 62)), ("brass", "Brass", (196, 152, 72)), ("steel", "Steel", (134, 142, 152)), ("iron", "Iron", (118, 122, 128))]:
        for part, part_title, style in [
            ("fluid_tank", "Fluid Tank", "casing"),
            ("item_vault", "Item Vault", "casing"),
            ("pump", "Pump", "machine"),
            ("depot", "Depot", "casing"),
        ]:
            add_new("logistics", f"{mat}_{part}", f"{title} {part_title}", "logistics", "block",
                    tuple(int(c * 0.96 + 8) for c in rgb), style, tool="Pick",
                    station="CraftingBench", found=log_found)
    for bid, title, rgb, style in [
        ("conveyor_belt_brass", "Brass Conveyor Belt", (168, 136, 78), "belt"),
        ("conveyor_belt_steel", "Steel Conveyor Belt", (126, 132, 142), "belt"),
        ("signal_receiver", "Signal Receiver", (142, 128, 118), "machine"),
        ("signal_transmitter", "Signal Transmitter", (146, 130, 118), "machine"),
        ("signal_repeater", "Signal Repeater", (136, 122, 112), "machine"),
        ("signal_comparator", "Signal Comparator", (128, 118, 112), "machine"),
    ]:
        add_new("logistics", bid, title, "logistics", "block", rgb, style,
                tool="Pick", station="CraftingBench", found=log_found)

    auto_found = "Automation for contraptions; crafted at a crafting bench."
    for bid, title, rgb, style in [
        ("mechanical_arm", "Mechanical Arm", (132, 128, 120), "machine"),
        ("blueprint_table", "Blueprint Table", (112, 138, 164), "furniture"),
    ]:
        add_new("automation", bid, title, "automation", "block", rgb, style,
                tool="Pick", station="CraftingBench", found=auto_found)
    for mat, title, rgb in [("brass", "Brass", (196, 152, 72)), ("copper", "Copper", (184, 108, 62)), ("steel", "Steel", (134, 142, 152))]:
        add_new("automation", f"{mat}_mechanical_arm", f"{title} Mechanical Arm", "automation", "block",
                tuple(int(c * 0.95 + 8) for c in rgb), "machine", tool="Pick",
                station="CraftingBench", found=auto_found)
        add_new("automation", f"blueprint_table_{mat}", f"{title} Blueprint Table", "automation", "block",
                tuple(int(c * 0.7 + 40) for c in rgb), "furniture", tool="Pick",
                station="CraftingBench", found=auto_found)

    ore_found = "Mineral seams and caves in the overworld; mined with a pickaxe and processed by machines."
    ores = [
        ("andesite_ore", "Andesite Ore", (142, 142, 136), False),
        ("zinc_ore", "Zinc Ore", (156, 166, 176), False),
        ("brass_ore", "Brass Ore", (182, 148, 78), False),
        ("quartz_ore", "Quartz Ore", (224, 218, 206), False),
        ("sulfur_ore", "Sulfur Ore", (208, 194, 86), False),
        ("salt_ore", "Salt Ore", (226, 222, 212), False),
        ("charge_crystal_ore", "Charge Crystal Ore", (94, 190, 204), True),
    ]
    for bid, title, rgb, glows in ores:
        add_new("ores_tech", bid, title, "ore", "block", rgb, "stone",
                tool="Pick", station="Forge", glows=glows, found=ore_found)
        add_new("ores_tech", f"{bid}_deep", f"Deepslate {title}", "ore", "block",
                tuple(int(c * 0.66) for c in rgb), "cobble", tool="Pick",
                station="Forge", glows=glows, found=ore_found)
        add_new("ores_tech", f"{bid}_rich", f"Rich {title}", "ore", "block",
                tuple(min(255, int(c * 1.08 + 8)) for c in rgb), "crystal" if glows else "stone",
                tool="Pick", station="Forge", glows=glows, found=ore_found)
        raw = bid.replace("_ore", "")
        add_new("ores_tech", f"raw_{raw}", f"Raw {raw.replace('_', ' ').title()}", "ore", "block",
                tuple(int(c * 0.86 + 10) for c in rgb), "soil", tool="Pick",
                station="Forge", glows=glows, found=ore_found)
    for bid, title, rgb, style, glows in [
        ("quartz_block", "Quartz Block", (226, 220, 208), "crystal", False),
        ("quartz_slab", "Quartz Slab", (222, 216, 204), "crystal", False),
        ("quartz_stair", "Quartz Stairs", (218, 212, 200), "crystal", False),
        ("quartz_wall", "Quartz Wall", (214, 208, 196), "crystal", False),
        ("quartz_pillar", "Quartz Pillar", (230, 224, 212), "crystal", False),
        ("quartz_bricks", "Quartz Bricks", (218, 212, 200), "brick", False),
        ("charge_crystal_lamp", "Charge Crystal Lamp", (112, 206, 214), "crystal", True),
        ("charge_crystal_pillar", "Charge Crystal Pillar", (90, 186, 198), "crystal", True),
    ]:
        add_new("ores_tech", bid, title, "crystal" if glows else "stone",
                "slab" if bid.endswith("_slab") else "stair" if bid.endswith("_stair") else "wall" if bid.endswith("_wall") else "block",
                rgb, style, tool="Pick", station="Forge", glows=glows, found=ore_found,
                output_amount=2 if bid.endswith("_slab") else 1)
    for kind, title, rgb in [("salt", "Salt", (228, 224, 214)), ("sulfur", "Sulfur", (210, 198, 84))]:
        for shape in ("brick", "brick_slab", "brick_stair", "brick_wall"):
            add_new("ores_tech", f"{kind}_{shape}", f"{title} Brick {SHAPE_TITLE.get(shape.split('_')[-1], '')}".strip(),
                    "brick", "slab" if shape.endswith("slab") else "stair" if shape.endswith("stair") else "wall" if shape.endswith("wall") else "block",
                    tuple(int(c * 0.94 + 4) for c in rgb), "brick", tool="Pick", station="Forge",
                    found=ore_found, output_amount=2 if shape.endswith("slab") else 1)


def build_entries() -> None:
    load_existing_colors()
    add_existing()
    add_existing_families()
    add_stone_families()
    add_wood_species()
    add_coloured()
    add_building()
    add_plants()
    add_natural()
    add_tech()
    add_round5_furniture()


# ---------------------------------------------------------------------------
# Procedural face textures (unique per block and face)
# ---------------------------------------------------------------------------

def pattern(style: str, x: int, y: int, p: dict, n1: float, n2: float):
    cell = p["cell"]
    rows = p["rows"]
    offx = p["offx"]
    offy = p["offy"]
    amp = p["amp"]
    phase = p["phase"]
    if style == "stone":
        strata = 0.07 * math.sin((y + offy) * 0.52 * amp)
        crack = 0.35 if ((x * 7 + y * 13 + offx) % (cell * 11) < 1 and n2 > 0.55) else 0.0
        h = 0.56 + (n1 - 0.5) * 0.18 + strata - crack
        light = strata * 0.9 - crack * 0.55 + (n1 - 0.5) * 0.2
    elif style == "cobble":
        gx = (x + offx) % cell
        gy = (y + offy) % cell
        mortar = 1.0 if gx == 0 or gy == 0 else 0.0
        bump = ((x + offx) // cell * 13 + (y + offy) // cell * 7) % 5 / 5.0 - 0.4
        h = 0.58 - mortar * 0.4 + bump * 0.14 + (n1 - 0.5) * 0.12
        light = -mortar * 0.45 + bump * 0.16 + (n2 - 0.5) * 0.1
    elif style == "brick":
        rh = max(4, rows + 2)
        ry = (y + offy) % rh
        row_i = (y + offy) // rh
        bw = max(5, cell * 2)
        rx = (x + offx + (row_i % 2) * (bw // 2)) % bw
        mortar = 1.0 if ry == 0 or rx == 0 else 0.0
        tint = ((row_i * 17 + ((x + offx) // bw) * 31) % 9) / 9.0 - 0.5
        h = 0.62 - mortar * 0.38 + (n1 - 0.5) * 0.12 + tint * 0.05
        light = -mortar * 0.45 + tint * 0.14 + (n2 - 0.5) * 0.06
    elif style == "plank":
        bh = max(4, rows + 2)
        ry = (y + offy) % bh
        row_i = (y + offy) // bh
        groove = 1.0 if ry == 0 else 0.0
        seam = 1.0 if (x + row_i * 11 + offx) % 32 == 0 else 0.0
        grain = math.sin((x + offx) * 0.35 * amp + row_i * 1.7)
        h = 0.58 - groove * 0.34 - seam * 0.2 + grain * 0.05 + (n1 - 0.5) * 0.1
        light = grain * 0.1 - groove * 0.34 - seam * 0.2 + (n2 - 0.5) * 0.05
    elif style == "stripped":
        grain = math.sin((x + offx) * 0.5 * amp + math.sin((y + offy) * 0.2) * 1.2)
        h = 0.55 + grain * 0.08 + (n1 - 0.5) * 0.08
        light = grain * 0.08 + (n2 - 0.5) * 0.06
    elif style == "log_side":
        ridge = math.sin((x + offx) * 0.85 * amp + math.sin((y + offy) * 0.18) * 1.5)
        crack = 0.3 if (x + offx) % max(4, cell * 2) == 0 else 0.0
        h = 0.5 + ridge * 0.15 - crack * 0.3 + (n1 - 0.5) * 0.15
        light = ridge * 0.15 - crack * 0.4 + (n2 - 0.5) * 0.08
    elif style == "log_end":
        dx = x + 0.5 - 16
        dy = y + 0.5 - 16
        d = math.hypot(dx, dy)
        ring = math.sin(d * 1.15 * amp + phase)
        crack = 0.22 if (abs(dx) < 0.8 or abs(dy) < 0.8) and d > 3 else 0.0
        edge = 0.22 if d > 14.5 else 0.0
        h = 0.55 + ring * 0.18 - crack - edge + (n1 - 0.5) * 0.08
        light = ring * 0.13 - 0.2 * edge - 0.25 * crack + (n2 - 0.5) * 0.06
    elif style == "leaves":
        blob = 1.0 if (n1 > 0.42 or n2 > 0.62) else 0.0
        h = 0.35 + blob * 0.45 + (n2 - 0.5) * 0.15
        light = (blob - 0.5) * 0.4 + (n1 - 0.5) * 0.16
    elif style == "wool":
        h = 0.5 + (n1 - 0.5) * 0.2 + 0.05 * math.sin((x + y + offx) * 0.8)
        light = (n2 - 0.5) * 0.14 + (n1 - 0.5) * 0.08
    elif style in ("cloth", "carpet"):
        weave = ((x + offx) % 3 == 0) ^ ((y + offy) % 3 == 0)
        border = 1.0 if x < 2 or y < 2 or x >= 30 or y >= 30 else 0.0 if style == "carpet" else 0.0
        h = 0.5 + (0.12 if weave else -0.05) + border * 0.1 + (n1 - 0.5) * 0.1
        light = (0.07 if weave else -0.03) + border * 0.2 + (n2 - 0.5) * 0.08
    elif style == "glass":
        frame = 1.0 if x < 2 or y < 2 or x >= 30 or y >= 30 or (x + offx) % 16 == 0 or (y + offy) % 16 == 0 else 0.0
        streak = 1.0 if (x + y + offx) % 12 < 2 else 0.0
        h = 0.4 + frame * 0.3 + streak * 0.1 + (n1 - 0.5) * 0.05
        light = frame * 0.25 + streak * 0.3 + (n2 - 0.5) * 0.05
    elif style == "glazed":
        tx = (x + offx) % 8
        ty = (y + offy) % 8
        grout = 1.0 if tx == 0 or ty == 0 else 0.0
        sheen = 0.12 * math.sin((x + y) * 0.4 + phase)
        h = 0.62 - grout * 0.4 + sheen + (n1 - 0.5) * 0.07
        light = sheen - grout * 0.35 + (n2 - 0.5) * 0.05
    elif style == "bed":
        band = 1.0 if (y + offy) % 32 < 9 else 0.0
        stripe = 1.0 if ((x + offx) // 4) % 2 == 0 else 0.0
        h = 0.5 + band * 0.2 + stripe * 0.05 + (n1 - 0.5) * 0.12
        light = band * 0.2 + stripe * 0.05 + (n2 - 0.5) * 0.1
    elif style == "metal":
        brush = math.sin((x + offx) * 2.2 * amp)
        rivet = 1.0 if ((x + offx) % 16 < 2 and (y + offy) % 16 < 2) else 0.0
        h = 0.55 + brush * 0.05 + rivet * 0.2 + (n1 - 0.5) * 0.04
        light = brush * 0.05 + rivet * 0.25 + (n2 - 0.5) * 0.04
    elif style == "thatch":
        stroke = math.sin((x + offx) * 1.6 * amp + ((y + offy) % 6) * 0.7)
        feed = 1.0 if (y + offy) % max(4, rows + 1) == 0 else 0.0
        h = 0.55 + stroke * 0.14 - feed * 0.2 + (n1 - 0.5) * 0.14
        light = stroke * 0.12 - feed * 0.3 + (n2 - 0.5) * 0.06
    elif style == "roof":
        rh = max(4, rows)
        ry = (y + offy) % rh
        sx = (x + offx + ry * 2) % max(4, cell * 2)
        scallop = 1.0 if ry < 2 or sx < 1 else 0.0
        h = 0.5 + (ry / rh) * 0.3 - scallop * 0.15 + (n1 - 0.5) * 0.1
        light = (ry / rh - 0.5) * 0.3 - scallop * 0.2 + (n2 - 0.5) * 0.05
    elif style == "soil":
        pebble = 1.0 if n2 > 0.93 else 0.0
        h = 0.45 + (n1 - 0.5) * 0.4 + pebble * 0.3
        light = (n1 - 0.5) * 0.25 + pebble * 0.2 + (n2 - 0.5) * 0.08
    elif style == "sand":
        h = 0.5 + (n1 - 0.5) * 0.25 + 0.03 * math.sin((x + offx) * 1.3 + (y + offy) * 0.7)
        light = (n2 - 0.5) * 0.2 + 0.04 * math.sin((x + y) * 1.1)
    elif style == "snow":
        h = 0.5 + (n1 - 0.5) * 0.14 + 0.04 * math.sin((x + offx) * 0.5 * amp)
        light = (n2 - 0.5) * 0.08 + (0.12 if n1 > 0.985 else 0.0)
    elif style == "ice":
        line = math.sin((x + offx) * 0.7 + (y + offy) * 0.9)
        crack = 1.0 if abs(line) < 0.08 and n2 > 0.4 else 0.0
        h = 0.45 + crack * 0.2 + (n1 - 0.5) * 0.1
        light = crack * 0.25 + (n2 - 0.5) * 0.06 + 0.05
    elif style == "moss":
        patch = 1.0 if n1 > 0.5 else 0.0
        h = 0.4 + patch * 0.25 + (n2 - 0.5) * 0.2
        light = (n1 - 0.5) * 0.25 + patch * 0.12
    elif style == "plant":
        stem = 1.0 if ((x + offx) % max(3, cell) == 0 and (y + offy) % 32 < 22) else 0.0
        blade = math.sin((x + offx) * 1.4 * amp + (y + offy) * 0.3)
        h = 0.35 + stem * 0.35 + blade * 0.12 + (n1 - 0.5) * 0.12
        light = stem * 0.18 + blade * 0.1 + (n2 - 0.5) * 0.1
    elif style == "crop":
        stage = p.get("stage", 0)
        sprout = 1.0 if ((x + offx) % max(4, cell * 2) < 1 + stage and (y + offy) % 4 < 1 + stage) else 0.0
        h = 0.42 + sprout * 0.35 + (n1 - 0.5) * 0.25
        light = sprout * 0.28 + (n1 - 0.5) * 0.18
    elif style == "mushroom":
        cap = 1.0 if n1 > 0.55 else 0.0
        h = 0.4 + cap * 0.35 + (n2 - 0.5) * 0.1
        light = cap * 0.22 + (n1 - 0.5) * 0.12
    elif style == "crystal":
        facet = math.sin((x + offx) * 0.5 + (y + offy) * 0.7) * math.sin((x + offx) * 0.3 - (y + offy) * 0.4)
        h = 0.5 + facet * 0.35 + (n1 - 0.5) * 0.08
        light = facet * 0.3 + (0.12 if facet > 0.6 else 0.0)
    elif style == "coral":
        blob = 1.0 if n1 > 0.52 else 0.0
        hole = 1.0 if n2 > 0.9 else 0.0
        h = 0.4 + blob * 0.35 - hole * 0.2 + (n2 - 0.5) * 0.1
        light = blob * 0.2 - hole * 0.25 + (n1 - 0.5) * 0.1
    elif style == "sponge":
        hole = 1.0 if n1 > 0.78 else 0.0
        h = 0.55 - hole * 0.45 + (n2 - 0.5) * 0.1
        light = -hole * 0.35 + (n2 - 0.5) * 0.1
    elif style == "ladder":
        rail = 1.0 if x < 3 or x >= 29 else 0.0
        rung = 1.0 if (y + offy) % max(4, rows + 2) < 2 else 0.0
        h = 0.35 + max(rail, rung) * 0.5 + (n1 - 0.5) * 0.1
        light = max(rail, rung) * 0.2 + (n2 - 0.5) * 0.08
    elif style == "bookshelf":
        shelf = 1.0 if (y + offy) % 8 < 1 else 0.0
        book = 1.0 if (x + offx) % 3 < 2 and not shelf else 0.0
        spine = ((x + offx) // 3) % 5
        h = 0.35 + book * 0.35 - shelf * 0.15 + (n1 - 0.5) * 0.1
        light = book * 0.18 - shelf * 0.3 + (spine - 2) * 0.06 + (n2 - 0.5) * 0.06
    elif style == "barrel":
        stave = 0.2 if (x + offx) % max(3, cell) == 0 else 0.0
        hoop = 1.0 if (y + offy) % 16 < 2 else 0.0
        h = 0.52 - stave * 0.35 + hoop * 0.2 + (n1 - 0.5) * 0.1
        light = -stave * 0.3 + hoop * 0.22 + (n2 - 0.5) * 0.08
    elif style == "lantern":
        frame = 1.0 if x < 4 or x >= 28 or y < 4 or y >= 28 or abs(x - 16) < 1 else 0.0
        core = 1.0 - min(1.0, math.hypot(x + 0.5 - 16, y + 0.5 - 16) / 13.0)
        h = 0.35 + frame * 0.45 + core * 0.2 + (n1 - 0.5) * 0.06
        light = frame * 0.15 + core * 0.55 + (n2 - 0.5) * 0.04
    elif style == "chain":
        link = 1.0 if (y + offy) % 8 < 5 and abs(x - 16) < 5 else 0.0
        hole = 1.0 if (y + offy) % 8 < 3 and abs(x - 16) < 2 else 0.0
        h = 0.35 + link * 0.35 - hole * 0.25 + (n1 - 0.5) * 0.08
        light = link * 0.15 - hole * 0.2 + (n2 - 0.5) * 0.06
    elif style == "banner":
        trim = 1.0 if x < 3 or x >= 29 or y < 3 or y >= 29 else 0.0
        emblem = 1.0 if abs(x - 16) + abs(y - 16) < 7 else 0.0
        h = 0.45 + trim * 0.15 + emblem * 0.2 + (n1 - 0.5) * 0.12
        light = trim * 0.15 + emblem * 0.22 + (n2 - 0.5) * 0.1
    elif style == "sign":
        frame = 1.0 if x < 3 or x >= 29 or y < 3 or y >= 29 else 0.0
        line = 1.0 if (y + offy) % 7 < 1 and 6 < x < 26 else 0.0
        h = 0.5 - frame * 0.2 - line * 0.15 + (n1 - 0.5) * 0.1
        light = -frame * 0.2 - line * 0.25 + (n2 - 0.5) * 0.08
    elif style == "furniture":
        groove = 1.0 if x < 4 or x >= 28 or y < 4 or y >= 28 else 0.0
        carve = 1.0 if ((x + offx) // 4 + (y + offy) // 4) % 2 == 0 and 5 < x < 27 and 5 < y < 27 else 0.0
        h = 0.5 + carve * 0.15 - groove * 0.2 + (n1 - 0.5) * 0.1
        light = carve * 0.12 - groove * 0.25 + (n2 - 5.0) * 0.0 + (n2 - 0.5) * 0.08
    elif style == "oven":
        opening = 1.0 if abs(x - 16) < 7 and 12 <= y < 27 else 0.0
        h = 0.5 - opening * 0.3 + (n1 - 0.5) * 0.14
        light = -opening * 0.4 + (n2 - 0.5) * 0.1
    elif style == "plaster":
        trowel = math.sin((x + offx) * 0.4 * amp + (y + offy) * 0.3)
        crack = 0.2 if ((x * 3 + y * 5 + offx) % 41 == 0 and n2 > 0.5) else 0.0
        h = 0.58 + trowel * 0.04 - crack + (n1 - 0.5) * 0.08
        light = trowel * 0.05 - crack * 0.4 + (n2 - 0.5) * 0.06
    elif style == "wicker":
        weave = 1.0 if ((x + offx) // 2 + (y + offy) // 2) % 2 == 0 else 0.0
        h = 0.42 + weave * 0.25 + (n1 - 0.5) * 0.12
        light = (weave - 0.5) * 0.25 + (n2 - 0.5) * 0.08
    elif style == "casing":
        frame = 1.0 if x < 3 or x >= 29 or y < 3 or y >= 29 else 0.0
        rivet = 1.0 if (x in (5, 26) and y in (5, 26)) else 0.0
        panel = 0.12 * math.sin((x + offx) * 0.3 + (y + offy) * 0.3)
        h = 0.55 - frame * 0.18 - rivet * 0.25 + panel + (n1 - 0.5) * 0.06
        light = -frame * 0.2 + rivet * 0.25 + panel * 0.5 + (n2 - 0.5) * 0.05
    elif style == "pipe":
        dx = min(x, 31 - x)
        band = 1.0 if 4 <= dx <= 6 else 0.0
        flange = 1.0 if (y + offy) % 10 < 2 else 0.0
        core = 1.0 if dx < 4 else 0.0
        h = 0.5 + band * 0.3 + flange * 0.25 - core * 0.2 + (n1 - 0.5) * 0.06
        light = band * 0.22 + flange * 0.2 - core * 0.2 + (n2 - 0.5) * 0.05
    elif style == "cog":
        cx, cy = x + 0.5 - 16, y + 0.5 - 16
        ang = math.atan2(cy, cx)
        rad = math.hypot(cx, cy)
        teeth = 1.0 if rad > 9 and math.sin(ang * 8 + phase) > 0 else 0.0
        axle = 1.0 if rad < 3.5 else 0.0
        h = 0.42 + teeth * 0.35 - axle * 0.25 + (n1 - 0.5) * 0.06
        light = teeth * 0.25 - axle * 0.2 + (n2 - 0.5) * 0.05
    elif style == "belt":
        tread = 1.0 if (y + offy) % 6 < 2 else 0.0
        edge = 1.0 if x < 3 or x >= 29 else 0.0
        h = 0.45 + tread * 0.3 + edge * 0.15 + (n1 - 0.5) * 0.08
        light = tread * 0.25 + edge * 0.12 + (n2 - 0.5) * 0.06
    elif style == "wire":
        line = 1.0 if abs(x - 16) < 3 or abs(y - 16) < 3 else 0.0
        glow_dot = 1.0 if (x in (15, 16) and y in (15, 16)) else 0.0
        h = 0.4 + line * 0.35 + glow_dot * 0.2 + (n1 - 0.5) * 0.05
        light = line * 0.3 + glow_dot * 0.4 + (n2 - 0.5) * 0.04
    elif style == "grating":
        bar = 1.0 if (x + offx) % 6 < 2 or (y + offy) % 6 < 2 else 0.0
        h = 0.35 + bar * 0.45 + (n1 - 0.5) * 0.06
        light = bar * 0.3 + (n2 - 0.5) * 0.05
    elif style == "beam":
        edge = 1.0 if y < 4 or y >= 28 or x < 4 or x >= 28 else 0.0
        web = 1.0 if (x + offx) % 8 < 2 else 0.0
        h = 0.5 + edge * 0.25 + web * 0.2 + (n1 - 0.5) * 0.06
        light = edge * 0.2 + web * 0.18 + (n2 - 0.5) * 0.05
    elif style == "vent":
        slot = 1.0 if (y + offy) % 5 < 2 and 5 < x < 27 else 0.0
        frame = 1.0 if x < 3 or x >= 29 or y < 3 or y >= 29 else 0.0
        h = 0.52 - slot * 0.35 + frame * 0.2 + (n1 - 0.5) * 0.06
        light = -slot * 0.35 + frame * 0.18 + (n2 - 0.5) * 0.05
    else:  # clay / fallback
        band = 0.1 * math.sin((y + offy) * 0.5 * amp + phase)
        h = 0.5 + band + (n1 - 0.5) * 0.16
        light = band * 0.8 + (n2 - 0.5) * 0.08
    return max(0.0, min(1.0, h)), light


def style_rough(style: str) -> float:
    if style in ("glass", "ice", "crystal"):
        return 0.18
    if style == "metal":
        return 0.3
    if style in ("sand", "snow", "plaster"):
        return 0.82
    if style in ("wool", "cloth", "carpet", "thatch", "soil", "leaves", "moss"):
        return 0.92
    if style in ("lantern", "glazed"):
        return 0.35
    return 0.75


def make_face(entry: dict, face: str):
    bid = entry["id"]
    meta = TEX_META[bid]
    faces = meta.get("faces") or {}
    style = faces.get(face) or meta["style"]
    rng = random.Random(hash_seed(f"owlib:{bid}:{face}"))
    cell = rng.choice([4, 5, 6, 7, 8])
    rows = rng.choice([5, 6, 7, 8, 9])
    offx = rng.randrange(0, 64)
    offy = rng.randrange(0, 64)
    phase = rng.random() * math.tau
    amp = 0.8 + rng.random() * 0.55
    params = {
        "cell": cell, "rows": rows, "offx": offx, "offy": offy,
        "phase": phase, "amp": amp,
        "stage": meta.get("stage", 0),
    }
    base = meta["rgb"]
    face_mul = {"top": 1.05, "bottom": 0.84, "side": 1.0}.get(face, 1.0)
    rough_base = style_rough(style)
    albedo = Image.new("RGB", (SIZE, SIZE))
    normal = Image.new("RGB", (SIZE, SIZE))
    rough = Image.new("RGB", (SIZE, SIZE))
    ap, np_, rp = albedo.load(), normal.load(), rough.load()
    height = [[0.0] * SIZE for _ in range(SIZE)]
    # Per-block unique hue shift so no two materials look like recoloured copies.
    hue = hashlib.sha256(f"owlib-hue:{bid}".encode()).digest()
    for y in range(SIZE):
        for x in range(SIZE):
            n1 = rng.random()
            n2 = rng.random()
            h, light = pattern(style, x, y, params, n1, n2)
            height[y][x] = h
            grain = (n1 - 0.5) * 24.0
            shade = 1.0 + light * 0.55 + grain / 255.0
            r = base[0] * face_mul * shade + (hue[0] - 128) * 0.035
            g = base[1] * face_mul * shade + (hue[1] - 128) * 0.035
            b = base[2] * face_mul * shade + (hue[2] - 128) * 0.035
            if style == "crop":
                fruit = meta.get("fruit")
                stage = meta.get("stage", 0)
                if fruit and stage >= 2 and n2 > 0.86:
                    r, g, b = fruit[0] * shade, fruit[1] * shade, fruit[2] * shade
            if entry.get("glows") and style in ("lantern", "crystal"):
                glow = max(0.0, h - 0.45) * 0.6
                r = r + 40 * glow
                g = g + 34 * glow
                b = b + 18 * glow
            ap[x, y] = (clamp(r), clamp(g), clamp(b))
            rv = clamp((rough_base + (n2 - 0.5) * 0.22 - light * 0.2) * 255)
            rp[x, y] = (rv, rv, rv)
    for y in range(SIZE):
        for x in range(SIZE):
            hl = height[y][(x - 1) % SIZE]
            hr = height[y][(x + 1) % SIZE]
            hu = height[(y - 1) % SIZE][x]
            hd = height[(y + 1) % SIZE][x]
            dx = (hr - hl) * 5.0
            dy = (hd - hu) * 5.0
            nx, ny, nz = -dx, -dy, 1.0
            length = math.sqrt(nx * nx + ny * ny + nz * nz)
            nx, ny, nz = nx / length, ny / length, nz / length
            np_[x, y] = (
                clamp((nx * 0.5 + 0.5) * 255),
                clamp((ny * 0.5 + 0.5) * 255),
                clamp((nz * 0.5 + 0.5) * 255),
            )
    return albedo, normal, rough


def make_icon(bid: str, top_img: Image.Image, side_img: Image.Image) -> Image.Image:
    """Small isometric-style block icon built from the block's own faces."""
    rng = random.Random(hash_seed(f"owlib-icon:{bid}"))
    icon = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    tp, sp = top_img.load(), side_img.load()
    ip = icon.load()
    for y in range(SIZE):
        for x in range(SIZE):
            cx, cy = x + 0.5, y + 0.5
            # Top diamond.
            dt = abs(cx - 16) / 14.0 + abs(cy - 9) / 8.0
            if dt <= 1.0:
                u = int((cx - 16 + (cy - 9) * 1.2) / 28.0 * SIZE + SIZE * 0.35) % SIZE
                v = int((cy - 9) / 16.0 * SIZE + SIZE * 0.25) % SIZE
                r, g, b = tp[u, v]
                ip[x, y] = (r, g, b, 255)
                continue
            # Lower cube body.
            if 10 <= y < 28 and 2 <= x < 30:
                if y <= 28 - abs(cx - 16) * 0.9:
                    if x < 16:
                        u = int((cx - 2) / 14.0 * SIZE) % SIZE
                        v = int((cy - 10) / 18.0 * SIZE) % SIZE
                        r, g, b = sp[u, v]
                        ip[x, y] = (r, g, b, 255)
                    else:
                        u = int((cx - 16) / 14.0 * SIZE) % SIZE
                        v = int((cy - 10) / 18.0 * SIZE) % SIZE
                        r, g, b = sp[u, v]
                        ip[x, y] = (int(r * 0.78), int(g * 0.78), int(b * 0.78), 255)
    # Slight highlight pixel to guarantee unique icon per block.
    ip[rng.randrange(4, 28), rng.randrange(4, 28)] = (
        min(255, int(180 + rng.randrange(0, 70))),
        min(255, int(180 + rng.randrange(0, 70))),
        min(255, int(180 + rng.randrange(0, 70))),
        255,
    )
    return icon


def generate_textures() -> int:
    TEX_OUT.mkdir(parents=True, exist_ok=True)
    ICON_OUT.mkdir(parents=True, exist_ok=True)
    new_entries = [e for e in ENTRIES if not e["existing"]]
    wanted = set()
    seen_hashes = {k: set() for k in ("albedo", "normal", "roughness", "icon")}
    count = 0
    for idx, entry in enumerate(new_entries):
        bid = entry["id"]
        faces = {}
        for face in ("top", "bottom", "side"):
            albedo, normal, rough = make_face(entry, face)
            faces[face] = albedo
            for map_name, img in (("albedo", albedo), ("normal", normal), ("roughness", rough)):
                path = TEX_OUT / f"{bid}_{face}_v0_{map_name}.png"
                wanted.add(path.name)
                img.save(path, format="PNG")
                digest = hashlib.sha256(path.read_bytes()).hexdigest()
                if digest in seen_hashes[map_name]:
                    raise RuntimeError(f"duplicate {map_name} texture for {bid}/{face}")
                seen_hashes[map_name].add(digest)
                count += 1
        icon = make_icon(bid, faces["top"], faces["side"])
        icon_path = ICON_OUT / f"{bid}.png"
        wanted.add(f"icons/{icon_path.name}")
        icon.save(icon_path, format="PNG")
        digest = hashlib.sha256(icon_path.read_bytes()).hexdigest()
        if digest in seen_hashes["icon"]:
            raise RuntimeError(f"duplicate icon for {bid}")
        seen_hashes["icon"].add(digest)
        count += 1
        if (idx + 1) % 100 == 0:
            print(f"[textures {idx + 1}/{len(new_entries)}] {bid}")
    # Remove stale generated files.
    for stale in list(TEX_OUT.glob("*.png")):
        if stale.name not in wanted:
            stale.unlink()
    for stale in list(ICON_OUT.glob("*.png")):
        if f"icons/{stale.name}" not in wanted:
            stale.unlink()
    return count


# ---------------------------------------------------------------------------
# Catalog, items, recipes, manifests, docs
# ---------------------------------------------------------------------------

def write_catalog() -> None:
    existing_count = sum(1 for e in ENTRIES if e["existing"])
    new_count = len(ENTRIES) - existing_count
    lines = [
        "// Generated by scripts/generate_overworld_block_library.py. Do not edit by hand.",
        "(",
        '    title: "Amalgam Overworld Block Library",',
        f"    existing_count: {existing_count},",
        f"    new_count: {new_count},",
        f"    total_count: {len(ENTRIES)},",
        "    blocks: [",
    ]
    for e in ENTRIES:
        color = "None" if e["color"] is None else f"Some(({e['color'][0]}, {e['color'][1]}, {e['color'][2]}))"
        item_id = "None" if e["item_id"] is None else f"Some({ron_str(e['item_id'])})"
        icon = "None" if e["icon"] is None else f"Some({ron_str(e['icon'])})"
        station = "None" if e["station_sprite"] is None else f"Some({ron_str(e['station_sprite'])})"
        recipe_items = ", ".join(
            f'(item: {ron_str(item)}, amount: {amount})' for item, amount in e["recipe"]
        )
        lines.extend([
            "        (",
            f"            id: {ron_str(e['id'])},\n".rstrip("\n"),
            f"            name: {ron_str(e['name'])},",
            f"            section: {ron_str(e['section'])},",
            f"            family: {ron_str(e['family'])},",
            f"            shape: {ron_str(e['shape'])},",
            f"            existing: {'true' if e['existing'] else 'false'},",
            f"            glows: {'true' if e['glows'] else 'false'},",
            f"            color: {color},",
            f"            item_id: {item_id},",
            f"            icon: {icon},",
            f"            station_sprite: {station},",
            f"            tool: {ron_str(e['tool'])},",
            f"            recipe: [{recipe_items}],",
            f"            found_in: {ron_str(e['found_in'])},",
            f"            block_kind: {ron_str(e['block_kind'])},",
            "            textures: (",
            f"                top: {ron_str(e['textures']['top'])},",
            f"                bottom: {ron_str(e['textures']['bottom'])},",
            f"                side: {ron_str(e['textures']['side'])},",
            "            ),",
            "        ),",
        ])
    lines.extend(["    ],", ")", ""])
    write_lf(CATALOG, "\n".join(lines))


def write_items() -> None:
    if LIB_ITEMS.exists():
        for stale in LIB_ITEMS.rglob("*.ron"):
            stale.unlink()
    LIB_ITEMS.mkdir(parents=True, exist_ok=True)
    for e in ENTRIES:
        if e["existing"]:
            continue
        r, g, b = e["color"]
        text = (
            "ItemDef(\n"
            f"    legacy_name: {ron_str(e['name'])},\n"
            f"    legacy_description: {ron_str(e['found_in'])},\n"
            "    kind: Block((\n"
            f"        block: (kind: {e['block_kind']}, data: ({r}, {g}, {b})),\n"
            "        require_replaceable_target: true,\n"
            "    )),\n"
            "    quality: Common,\n"
            "    tags: [],\n"
            ")\n"
        )
        write_lf(LIB_ITEMS / f"{e['id']}.ron", text)


def write_recipes() -> int:
    lines = [
        "// Generated by scripts/generate_overworld_block_library.py. Do not edit by hand.",
        "{",
    ]
    keys = []
    for e in ENTRIES:
        if e["existing"]:
            continue
        key = f"overworld_library_{e['id']}"
        keys.append(key)
        inputs = ", ".join(
            f'(Item({ron_str(item)}), {amount}, false)' for item, amount in e["recipe"]
        )
        out = e.get("_output_amount", 1)
        lines.extend([
            f"    {ron_str(key)}: (",
            f"        output: ({ron_str(e['item_id'])}, {out}),",
            f"        inputs: [{inputs}],",
            "        era: Stone,",
            f"        craft_sprite: Some({e['station_sprite']}),",
            "    ),",
        ])
    lines.extend(["}", ""])
    write_lf(RECIPE_FILE, "\n".join(lines))
    group = [
        "// Generated by scripts/generate_overworld_block_library.py. Do not edit by hand.",
        "ItemDef(",
        '    legacy_name: "",',
        '    legacy_description: "",',
        "    kind: RecipeGroup(",
        "        recipes: [",
        *[f'            "{key}",' for key in keys],
        "        ],",
        "    ),",
        "    quality: Common,",
        "    tags: [],",
        ")",
        "",
    ]
    write_lf(RECIPE_GROUP_FILE, "\n".join(group))
    return len(keys)


def replace_marker_section(path: Path, section_name: str, body_lines) -> None:
    text = path.read_text(encoding="utf-8")
    start_marker = f"    // >>> {section_name}"
    end_marker = f"    // <<< {section_name}"
    block = "\n".join([start_marker, *body_lines, end_marker])
    if start_marker in text and end_marker in text:
        start = text.index(start_marker)
        end = text.index(end_marker) + len(end_marker)
        text = text[:start] + text[end:]
    pos = text.rfind("}")
    new_text = text[:pos] + block + "\n" + text[pos:]
    write_lf(path, new_text)


def update_manifests() -> None:
    i18n_body = [
        f'        Simple("{RECIPE_GROUP_ITEM}"): "overworld-library-recipes",'
    ]
    image_body = [
        f'    Simple("{RECIPE_GROUP_ITEM}"): Png("texture.overworld_library.icons.recipe_book"),'
    ]
    for e in ENTRIES:
        if e["existing"]:
            continue
        key = f"overworld-library-{e['id']}"
        i18n_body.append(f'        Simple("{e["item_id"]}"): "{key}",')
        image_body.append(
            f'    Simple("{e["item_id"]}"): Png("texture.overworld_library.icons.{e["id"]}"),'
        )
    replace_marker_section(ITEM_I18N_MANIFEST, "OVERWORLD_LIBRARY", i18n_body)
    replace_marker_section(ITEM_IMAGE_MANIFEST, "OVERWORLD_LIBRARY", image_body)
    # Recipe book icon.
    ICON_OUT.mkdir(parents=True, exist_ok=True)
    icon_path = ICON_OUT / "recipe_book.png"
    if not icon_path.exists():
        img = Image.new("RGBA", (SIZE, SIZE), (86, 112, 74, 255))
        px = img.load()
        for y in range(SIZE):
            for x in range(SIZE):
                if x < 2 or y < 2 or x >= SIZE - 2 or y >= SIZE - 2:
                    px[x, y] = (56, 42, 32, 255)
                elif (y // 4) % 2 == 0:
                    px[x, y] = (108, 138, 92, 255)
        img.save(icon_path, format="PNG")


def write_locales() -> int:
    lines = [
        "# Overworld block library names (English stopgap)",
        "",
        "overworld-library-recipes = Overworld Block Library",
        "    .desc = Recipes for every overworld block in the library.",
        "",
    ]
    for e in ENTRIES:
        if e["existing"]:
            continue
        lines.append(f"overworld-library-{e['id']} = {e['name']}")
        lines.append(f"    .desc = {e['found_in']}")
    text = "\n".join(lines) + "\n"
    locales = sorted(p.name for p in I18N.iterdir() if p.is_dir())
    for locale in locales:
        folder = I18N / locale / "item" / "items"
        folder.mkdir(parents=True, exist_ok=True)
        write_lf(folder / "overworld_library.ftl", text)
    return len(locales)


def write_texture_manifest() -> None:
    """Write the material table in the same OverworldTexturePack shape as the
    75-block overworld pack: OverworldLayer entries with albedo, normal and
    roughness, and OverworldBlockType entries with numeric top, bottom, side,
    rotated slots and flags."""
    manifest_text = EXISTING_MANIFEST.read_text(encoding="utf-8")
    existing_layers = re.findall(r"\s*(OverworldLayer\([^\n]+\)),", manifest_text)
    if not existing_layers:
        raise RuntimeError("could not read existing overworld layers")
    existing_types = {}
    for m in re.finditer(
        r'OverworldBlockType\(id:\s*"([^"]+)",\s*name:\s*"([^"]+)",\s*top:\s*(-?\d+),\s*'
        r'bottom:\s*(-?\d+),\s*side:\s*(-?\d+),\s*rotated:\s*(-?\d+),\s*flags:\s*(\d+)\)',
        manifest_text,
    ):
        existing_types[m.group(1)] = m.groups()[1:]
    new_entries = [e for e in ENTRIES if not e["existing"]]
    existing_entries = [e for e in ENTRIES if e["existing"]]
    total_layers = len(existing_layers) + len(new_entries) * 3
    columns = 64
    rows = (total_layers + columns - 1) // columns
    lines = [
        "// Generated by scripts/generate_overworld_block_library.py. Do not edit by hand.",
        "// Same shape as assets/voxygen/texture/overworld/manifest.ron (OverworldTexturePack).",
        "OverworldTexturePack(",
        '    name: "Amalgam Overworld Block Library Textures",',
        f"    tile_size: {SIZE},",
        f"    atlas_tile_size: {SIZE},",
        f"    columns: {columns},",
        f"    rows: {rows},",
        "    padding: 2,",
        "    variants: 1,",
        "    layers: [",
    ]
    for layer in existing_layers:
        lines.append(f"        {layer},")
    base = len(existing_layers)
    for i, e in enumerate(new_entries):
        bid = e["id"]
        for face in ("top", "bottom", "side"):
            lines.append(
                "        OverworldLayer("
                f'id: "{bid}_{face}_v0", '
                f'albedo: "voxygen.texture.overworld_library.{bid}_{face}_v0_albedo", '
                f'normal: "voxygen.texture.overworld_library.{bid}_{face}_v0_normal", '
                f'roughness: "voxygen.texture.overworld_library.{bid}_{face}_v0_roughness"'
                "),"
            )
    lines.append("    ],")
    lines.append("    block_types: [")
    for e in existing_entries:
        bid = e["id"]
        if bid not in existing_types:
            raise RuntimeError(f"existing block type {bid} missing from overworld manifest")
        name, top, bottom, side, rotated, flags = existing_types[bid]
        lines.append(
            "        OverworldBlockType("
            f'id: "{bid}", name: {ron_str(name)}, top: {top}, bottom: {bottom}, '
            f'side: {side}, rotated: {rotated}, flags: {flags}),'
        )
    for i, e in enumerate(new_entries):
        bid = e["id"]
        top = base + i * 3
        lines.append(
            "        OverworldBlockType("
            f'id: "{bid}", name: {ron_str(e["name"])}, top: {top}, bottom: {top + 1}, '
            f'side: {top + 2}, rotated: -1, flags: 0),'
        )
    lines.extend(["    ],", ")", ""])
    write_lf(TEX_OUT / "manifest.ron", "\n".join(lines))


def write_docs() -> None:
    existing_count = sum(1 for e in ENTRIES if e["existing"])
    new_count = len(ENTRIES) - existing_count
    sections = {}
    for e in ENTRIES:
        sections.setdefault(e["section"], []).append(e)
    section_titles = {
        "existing": "Existing overworld block types",
        "existing_family": "1. Families for every existing block",
        "stone_family": "2. Stone families (block, slab, stair, wall)",
        "wood_species": "3. Wood species (log, stripped log, planks, slab, stair, fence, door, trapdoor, boat)",
        "coloured": "4. Coloured and decorated (wool, carpet, stained glass, glazed tile, beds)",
        "building": "5. Building and village pieces",
        "plants": "6. Plants and farms",
        "natural": "7. Natural blocks",
        "tech_parts": "8. Metal, casings, pipes, shafts, cogwheels and tech building parts",
        "power": "9. Power generators and storage",
        "processing": "10. Processing machines",
        "logistics": "11. Logistics, tanks, pumps, depots and signal blocks",
        "automation": "12. Automation arms and blueprint tables",
        "ores_tech": "13. Ores, raw blocks, quartz, salt, sulfur and charge crystal",
    }
    lines = [
        "# Overworld Block Library",
        "",
        "Generated by `scripts/generate_overworld_block_library.py`. Do not edit by hand.",
        "",
        f"- Total block types: **{len(ENTRIES)}**",
        f"- Existing overworld block types: {existing_count}",
        f"- New block types: {new_count}",
        "",
        "Every new block has an item definition, a unique icon, a unique top, bottom",
        "and side albedo/normal/roughness texture, a crafting recipe, a world placement",
        "in the overworld block library yard, and its own i18n key.",
        "",
        "## Counts by section",
        "",
        "| Section | Block types |",
        "| --- | --- |",
    ]
    for key, title in section_titles.items():
        lines.append(f"| {title} | {len(sections.get(key, []))} |")
    lines.append("")
    lines.append("## Full list")
    lines.append("")
    for key, title in section_titles.items():
        entries = sections.get(key, [])
        lines.extend([f"### {title} ({len(entries)})", "", "| Id | Name | Shape | Family | Found in |", "| --- | --- | --- | --- | --- |"])
        for e in entries:
            lines.append(
                f"| `{e['id']}` | {e['name']} | {e['shape']} | {e['family']} | {e['found_in']} |"
            )
        lines.append("")
    lines.extend([
        "## World placement",
        "",
        "New blocks are placed in deterministic overworld block library yards.",
        f"Each yard holds {SITE_BLOCKS} blocks, laid out on a 4-wide grid.",
        "Yard positions sit in rows south of the realm centres (x 120..260, y -80..-260).",
        "",
        "## Machine rules",
        "",
        "`common/src/tech_machines.rs` holds working rules for every machine block:",
        "water wheels need flowing water, windmills need open air and steam engines",
        "need a heated boiler. Processing machines, conveyors and pumps need rotation",
        "or power. The mechanical arm places and breaks blocks, and the blueprint table",
        "copies a built structure and places it again. Unit tests cover every rule.",
        "",
        "## Rendering data",
        "",
        "The library manifest (`assets/voxygen/texture/overworld_library/manifest.ron`)",
        "has the same `OverworldTexturePack` shape as the 75-block pack:",
        "`OverworldLayer` entries with `albedo`, `normal` and `roughness`, and",
        "`OverworldBlockType` entries with `top`, `bottom`, `side`, `rotated` and `flags`.",
        "Every block face is a `_v0` layer with its own top, bottom and side triplet.",
        "The shader and pack loader stay with the texture chat; this is the data they read.",
    ])
    write_lf(DOC, "\n".join(lines) + "\n")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--textures", action="store_true", help="Only regenerate textures and icons")
    parser.add_argument("--docs", action="store_true", help="Only regenerate the docs")
    args = parser.parse_args()

    build_entries()
    existing_count = sum(1 for e in ENTRIES if e["existing"])
    new_count = len(ENTRIES) - existing_count
    assert len(ENTRIES) >= 1000, len(ENTRIES)
    assert existing_count == len(EXISTING) == 75, existing_count
    if not args.textures:
        write_catalog()
        write_items()
        recipes = write_recipes()
        update_manifests()
        locales = write_locales()
        write_texture_manifest()
        write_docs()
        print(f"catalog: {len(ENTRIES)} block types ({existing_count} existing, {new_count} new)")
        print(f"recipes: {recipes}, locales: {locales}")
    if not args.docs:
        count = generate_textures()
        print(f"textures: {count} PNG files ({new_count} new blocks)")
    if args.docs and not args.textures:
        write_docs()
    print("done")


if __name__ == "__main__":
    main()
