"""Generate ocean content for Amalgam: blocks, drops, mobs, cities, boats.

Usage from the repository root:
    python scripts/generate_ocean.py

Outputs:
  assets/common/ocean/ocean_blocks.ron
  assets/common/ocean/ocean_mobs.ron
  assets/common/ocean/ocean_cities.ron
  assets/common/ocean/ocean_boats.ron
  assets/common/items/ocean/**/*.ron
  assets/common/loot_tables/ocean/**/*.ron
  assets/common/entity/ocean/*.ron
  assets/common/ocean_crafting_recipes.ron
  assets/common/items/recipes/ocean.ron
  assets/voxygen/texture/ocean/**/*.png
  assets/voxygen/i18n/<locale>/item/items/ocean.ftl
  manifest sections in item_i18n_manifest.ron and item_image_manifest.ron

The script is idempotent.
"""

from __future__ import annotations

import hashlib
import math
import random
import shutil
import struct
import subprocess
import tempfile
import wave
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "assets"
COMMON = ASSETS / "common"
OCEAN = COMMON / "ocean"
ITEMS = COMMON / "items"
LOOT = COMMON / "loot_tables" / "ocean"
ENTITIES = COMMON / "entity" / "ocean"
BOSS_ENTITIES = COMMON / "entity" / "ocean_bosses"
BOSS_LOOT = COMMON / "loot_tables" / "ocean_bosses"
BOSS_TEX = ASSETS / "voxygen" / "texture" / "ocean_bosses"
BOSS_VOX = ASSETS / "voxygen" / "voxel" / "ocean_bosses"
BOSS_ANIM = COMMON / "ocean_bosses" / "animations"
BOSS_SFX = ASSETS / "voxygen" / "audio" / "sfx" / "ocean_bosses"
MOB_ART = COMMON / "overworld_art" / "mob_art.ron"
SFX_RON = ASSETS / "voxygen" / "audio" / "sfx.ron"
TEX = ASSETS / "voxygen" / "texture" / "ocean"
I18N = ASSETS / "voxygen" / "i18n"
ITEM_I18N_MANIFEST = COMMON / "item_i18n_manifest.ron"
ITEM_IMAGE_MANIFEST = ASSETS / "voxygen" / "item_image_manifest.ron"

SECTION = "OCEAN_DEEP"


def write_lf(path: Path, text: str):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text.replace("\r\n", "\n").encode("utf-8"))


def ron_str(text: str) -> str:
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


def slug(text: str) -> str:
    return text.replace(".", "-").replace("_", "-").lower()


def item_path(item_id: str) -> Path:
    rel = item_id.removeprefix("common.items.")
    return ITEMS / Path(*rel.split(".")).with_suffix(".ron")


def loot_path(loot_id: str) -> Path:
    rel = loot_id.removeprefix("common.loot_tables.")
    return COMMON / "loot_tables" / Path(*rel.split(".")).with_suffix(".ron")


# ---------------------------------------------------------------------------
# Data
# ---------------------------------------------------------------------------

BLOCKS = [
    # id, name, category, color, drop item, tool, hits, desc, found_in
    ("reef_rock", "Reef Rock", "stone", (84, 118, 128), "common.items.ocean.blocks.reef_rock", "Pick", 3,
     "A porous rock grown from centuries of coral sand.", "coral reefs and the ocean floor"),
    ("brain_coral_block", "Brain Coral", "coral", (214, 92, 116), "common.items.ocean.drops.brain_coral", "Pick", 2,
     "A rounded coral block with winding grooves.", "shallow coral reefs"),
    ("tube_coral_block", "Tube Coral", "coral", (232, 142, 58), "common.items.ocean.drops.tube_coral", "Pick", 2,
     "A cluster of hollow coral tubes.", "shallow coral reefs"),
    ("kelp_stalk", "Kelp Stalk", "plant", (54, 116, 62), "common.items.ocean.drops.kelp_frond", "Farming", 1,
     "A tall green stalk from a kelp forest.", "temperate kelp forests"),
    ("seagrass_clump", "Seagrass Clump", "plant", (78, 148, 84), "common.items.ocean.drops.seagrass_blade", "Farming", 1,
     "Soft blades of sea grass that sway in the current.", "seagrass meadows on the sea floor"),
    ("sea_urchin", "Sea Urchin", "plant", (86, 52, 108), "common.items.ocean.drops.urchin_spine", "Pick", 1,
     "A spiny urchin clinging to the reef.", "coral reefs and rocky sea floors"),
    ("pearl_clam", "Pearl Clam", "clam", (196, 182, 160), "common.items.ocean.drops.clam_pearl", "Pick", 2,
     "A heavy clam that sometimes holds a pearl.", "sandy sea floors and sunken ruins"),
    ("abyssal_ore", "Abyssal Ore", "ore", (38, 66, 122), "common.items.ocean.drops.abyssal_ore", "Pick", 4,
     "Dark ore vein that grows in deep ocean rock.", "deep sea floor ore veins"),
    ("brine_crystal_ore", "Brine Crystal Ore", "ore", (86, 196, 188), "common.items.ocean.drops.brine_crystal", "Pick", 4,
     "Glowing crystal ore formed in salt water.", "deep sea floor ore veins"),
    ("sunken_brick", "Sunken Brick", "stone", (72, 104, 112), "common.items.ocean.blocks.sunken_brick", "Pick", 3,
     "A weathered brick from a drowned city.", "sunken cities and drowned ruins"),
    ("drowned_tile", "Drowned Tile", "stone", (52, 86, 94), "common.items.ocean.blocks.drowned_tile", "Pick", 3,
     "A worn floor tile from a flooded hall.", "sunken cities and drowned ruins"),
    ("sanctum_stone", "Sanctum Stone", "stone", (30, 54, 84), "common.items.ocean.blocks.sanctum_stone", "Pick", 4,
     "A carved stone from the inner sanctum of a deep city.", "the inner sanctum of the abyssal city"),
]

DROPS = [
    # item id, name, desc, quality
    ("common.items.ocean.drops.brain_coral", "Brain Coral Piece", "A piece of brain coral cut from the reef.", "Common"),
    ("common.items.ocean.drops.tube_coral", "Tube Coral Piece", "A hollow tube of bright reef coral.", "Common"),
    ("common.items.ocean.drops.kelp_frond", "Kelp Frond", "A long, slick frond from a kelp forest.", "Common"),
    ("common.items.ocean.drops.seagrass_blade", "Seagrass Blade", "A fresh blade of sea grass.", "Low"),
    ("common.items.ocean.drops.urchin_spine", "Urchin Spine", "A sharp spine from a sea urchin.", "Common"),
    ("common.items.ocean.drops.clam_pearl", "Clam Pearl", "A smooth pearl taken from a pearl clam.", "High"),
    ("common.items.ocean.drops.abyssal_ore", "Abyssal Ore", "Raw dark ore from the deep ocean floor.", "Moderate"),
    ("common.items.ocean.drops.brine_crystal", "Brine Crystal", "A glowing crystal that tastes of salt.", "High"),
    ("common.items.ocean.drops.fish_scale", "Bright Fish Scale", "A shining scale from a schooling fish.", "Low"),
    ("common.items.ocean.drops.ray_barb", "Ray Barb", "A venomous barb from a manta ray tail.", "Moderate"),
    ("common.items.ocean.drops.jellyfish_gel", "Jellyfish Gel", "A cool, glowing gel from a jellyfish.", "Common"),
    ("common.items.ocean.drops.shark_tooth", "Shark Tooth", "A curved tooth from a reef shark.", "Moderate"),
    ("common.items.ocean.drops.crab_shell", "Giant Crab Shell", "A thick plate of chitin from a giant crab.", "High"),
    ("common.items.ocean.drops.drowned_guard_token", "Drowned Guard Token", "A corroded badge carried by a drowned guard.", "Moderate"),
    ("common.items.ocean.drops.drowned_relic", "Drowned Relic", "A salt-crusted relic from a drowned priest.", "High"),
    ("common.items.ocean.drops.guardian_core", "Guardian Core", "The still-beating core of a drowned guardian.", "Epic"),
    ("common.items.ocean.drops.kraken_ink_sac", "Kraken Ink Sac", "A heavy ink sac from the Kraken. The ink still stains everything it touches.", "Epic"),
    ("common.items.ocean.drops.leviathan_scale", "Leviathan Scale", "A palm-sized scale from the deep Leviathan.", "Epic"),
    ("common.items.ocean.drops.megalodon_tooth", "Megalodon Tooth", "A huge fossil tooth from the Megalodon.", "Epic"),
]

# id, name, body, model dims, texture palette, loot drops, sounds, spawn rule, health, damage, scale
OCEAN_BOSSES = [
    {
        "id": "kraken",
        "name": "Kraken",
        "body": "sandshark",
        "scale": 3.2,
        "health": 12000.0,
        "damage": 74.0,
        "spawn_rule": "open_sea_boat",
        "drops": [
            ("common.items.ocean.drops.kraken_ink_sac", 1, 2, 1.0),
            ("common.items.ocean.drops.guardian_core", 1, 1, 0.5),
            ("common.items.food.meat.fish_raw", 3, 6, 0.8),
        ],
        "sounds": ("kraken_roar", "kraken_splash", "kraken_death"),
        "palette": ((78, 34, 92), (114, 48, 128), (42, 22, 58), (228, 180, 86)),
    },
    {
        "id": "leviathan",
        "name": "Leviathan",
        "body": "sandshark",
        "scale": 4.0,
        "health": 16000.0,
        "damage": 92.0,
        "spawn_rule": "flooded_cave_or_sunken_city",
        "drops": [
            ("common.items.ocean.drops.leviathan_scale", 1, 3, 1.0),
            ("common.items.ocean.drops.brine_crystal", 2, 4, 0.7),
            ("common.items.ocean.drops.abyssal_ore", 1, 2, 0.6),
        ],
        "sounds": ("leviathan_call", "leviathan_wake", "leviathan_death"),
        "palette": ((22, 74, 104), (32, 120, 148), (12, 42, 66), (120, 226, 214)),
    },
    {
        "id": "megalodon",
        "name": "Megalodon",
        "body": "sandshark",
        "scale": 2.6,
        "health": 9000.0,
        "damage": 68.0,
        "spawn_rule": "reef_or_shallow_bay_blood",
        "drops": [
            ("common.items.ocean.drops.megalodon_tooth", 1, 2, 1.0),
            ("common.items.ocean.drops.shark_tooth", 2, 3, 0.9),
            ("common.items.food.meat.fish_raw", 3, 5, 0.9),
        ],
        "sounds": ("megalodon_roar", "megalodon_bite", "megalodon_death"),
        "palette": ((74, 84, 94), (104, 116, 128), (32, 38, 48), (232, 232, 222)),
    },
]

TOOLS = [
    ("common.items.ocean.tools.diving_bell", "Diving Bell", "A brass bell of air. It lets you dive deep and breathe far longer under water.", "High"),
]

BOATS = [
    # id, name, desc, item id, ship body, seats, oars, sail, quality
    ("rowboat", "Rowboat", "A small wooden rowboat with two oars. Craft it, place it on water and step aboard.", "common.items.ocean.boats.rowboat", "Skiff", 2, True, False, "Common"),
    ("fishing_boat", "Fishing Boat", "A sturdy fishing boat with oars and a sail. Built for long trips on the sea.", "common.items.ocean.boats.fishing_boat", "SailBoat", 2, True, True, "Moderate"),
    ("fishing_boat", "dummy", "dummy", "dummy", "dummy", 0, False, False, "Common"),
]
BOATS = [b for b in BOATS if b[0] != "fishing_boat" or b[1] != "dummy"]

MOBS = [
    # id, name, body, alignment, scale, water, drops [(item, min, max, chance)], badges
    ("reef_fish_school", "Reef Fish School", "clownfish", "Wild", 0.7, "Salt",
     [("common.items.ocean.drops.fish_scale", 1, 3, 1.0),
      ("common.items.food.meat.fish_raw", 1, 2, 0.6)]),
    ("river_fish_school", "River Fish School", "piranha", "Wild", 0.7, "Fresh",
     [("common.items.ocean.drops.fish_scale", 1, 3, 1.0),
      ("common.items.food.meat.fish_raw", 1, 2, 0.6)]),
    ("manta_ray", "Manta Ray", "sandshark", "Wild", 1.1, "Salt",
     [("common.items.ocean.drops.ray_barb", 1, 2, 1.0),
      ("common.items.food.meat.fish_raw", 1, 3, 0.8)]),
    ("jellyfish", "Jellyfish", "clownfish", "Wild", 1.4, "Salt",
     [("common.items.ocean.drops.jellyfish_gel", 1, 3, 1.0)]),
    ("reef_shark", "Reef Shark", "sandshark", "Enemy", 1.4, "Salt",
     [("common.items.ocean.drops.shark_tooth", 1, 2, 1.0),
      ("common.items.food.meat.fish_raw", 2, 4, 0.9)]),
    ("giant_crab", "Giant Crab", "soldier_crab", "Enemy", 2.0, "Salt",
     [("common.items.ocean.drops.crab_shell", 1, 2, 1.0),
      ("common.items.crafting_ing.animal_misc.strong_pincer", 1, 2, 0.7)]),
    ("drowned_guard", "Drowned Guard", "danari", "Enemy", 1.0, "Salt",
     [("common.items.ocean.drops.drowned_guard_token", 1, 1, 1.0),
      ("common.items.crafting_ing.animal_misc.bone", 1, 2, 0.5)]),
    ("drowned_priest", "Drowned Priest", "danari", "Enemy", 1.05, "Salt",
     [("common.items.ocean.drops.drowned_relic", 1, 1, 1.0),
      ("common.items.ocean.drops.clam_pearl", 1, 1, 0.25)]),
    ("drowned_guardian", "Drowned Guardian", "coralgolem", "Enemy", 1.3, "Salt",
     [("common.items.ocean.drops.guardian_core", 1, 1, 1.0),
      ("common.items.ocean.drops.abyssal_ore", 1, 2, 0.5)]),
]

CITIES = [
    {
        "id": "sunken_city",
        "name": "Sunken City",
        "depth": 16,
        "size": [48, 48],
        "has_inner_sanctum": False,
        "room_types": [
            ("gatehouse", "City Gatehouse", 1, 1, 9, 9, 5, "common.loot_tables.ocean.chests.gatehouse", ["drowned_guard"]),
            ("market", "Drowned Market", 1, 2, 11, 9, 5, "common.loot_tables.ocean.chests.market", ["drowned_guard", "drowned_priest"]),
            ("barracks", "Drowned Barracks", 1, 2, 10, 9, 5, "common.loot_tables.ocean.chests.barracks", ["drowned_guard"]),
            ("temple", "Temple of Tides", 1, 1, 13, 11, 7, "common.loot_tables.ocean.chests.temple", ["drowned_priest", "drowned_guard"]),
            ("library", "Sunken Library", 1, 1, 10, 10, 5, "common.loot_tables.ocean.chests.library", ["drowned_priest"]),
            ("treasury", "Coral Treasury", 1, 1, 9, 9, 5, "common.loot_tables.ocean.chests.treasury", ["drowned_guard"]),
        ],
    },
    {
        "id": "abyssal_city",
        "name": "Abyssal City",
        "depth": 38,
        "size": [64, 64],
        "has_inner_sanctum": True,
        "room_types": [
            ("gatehouse", "Abyssal Gatehouse", 1, 1, 10, 10, 6, "common.loot_tables.ocean.chests.gatehouse", ["drowned_guard"]),
            ("market", "Abyssal Market", 1, 2, 12, 10, 6, "common.loot_tables.ocean.chests.market", ["drowned_guard"]),
            ("barracks", "Abyssal Barracks", 1, 2, 11, 10, 6, "common.loot_tables.ocean.chests.barracks", ["drowned_guard", "drowned_guardian"]),
            ("temple", "Abyssal Temple", 1, 1, 14, 12, 8, "common.loot_tables.ocean.chests.temple", ["drowned_priest", "drowned_guard"]),
            ("library", "Abyssal Archive", 1, 1, 11, 11, 6, "common.loot_tables.ocean.chests.library", ["drowned_priest"]),
            ("treasury", "Abyssal Treasury", 1, 1, 10, 10, 6, "common.loot_tables.ocean.chests.treasury", ["drowned_guard", "giant_crab"]),
            ("inner_sanctum", "Inner Sanctum", 1, 1, 17, 15, 10, "common.loot_tables.ocean.chests.inner_sanctum", ["drowned_guardian", "drowned_priest"]),
        ],
    },
]

CHEST_LOOT = {
    "gatehouse": [
        ("common.items.ocean.drops.clam_pearl", 1, 2, 0.35),
        ("common.items.crafting_ing.coral_branch", 1, 2, 0.6),
        ("common.items.food.meat.fish_raw", 1, 2, 0.8),
    ],
    "market": [
        ("common.items.ocean.drops.clam_pearl", 1, 2, 0.4),
        ("common.items.ocean.drops.tube_coral", 1, 2, 0.6),
        ("common.items.crafting_ing.seashells", 1, 2, 0.7),
    ],
    "barracks": [
        ("common.items.ocean.drops.drowned_guard_token", 1, 2, 0.5),
        ("common.items.mineral.ingot.iron", 1, 2, 0.5),
        ("common.items.food.meat.fish_raw", 1, 2, 0.8),
    ],
    "temple": [
        ("common.items.ocean.drops.brine_crystal", 1, 2, 0.45),
        ("common.items.ocean.drops.drowned_relic", 1, 2, 0.35),
        ("common.items.crafting_ing.pearl", 1, 2, 0.5),
    ],
    "library": [
        ("common.items.ocean.drops.brain_coral", 1, 2, 0.5),
        ("common.items.ocean.drops.kelp_frond", 1, 2, 0.5),
        ("common.items.ocean.drops.clam_pearl", 1, 2, 0.4),
    ],
    "treasury": [
        ("common.items.ocean.drops.clam_pearl", 1, 2, 0.6),
        ("common.items.ocean.drops.guardian_core", 1, 2, 0.2),
        ("common.items.ocean.drops.brine_crystal", 1, 2, 0.5),
    ],
    "inner_sanctum": [
        ("common.items.ocean.drops.guardian_core", 1, 2, 0.75),
        ("common.items.ocean.drops.brine_crystal", 1, 2, 0.8),
        ("common.items.ocean.drops.clam_pearl", 1, 2, 0.9),
        ("common.items.ocean.tools.diving_bell", 1, 2, 0.5),
        ("common.items.ocean.boats.fishing_boat", 1, 2, 0.35),
    ],
}

ICONS = []  # (item_id, png_rel_no_ext, seed_key, base rgb)


# ---------------------------------------------------------------------------
# Textures
# ---------------------------------------------------------------------------

def clamp(v):
    return max(0, min(255, int(v)))


def make_icon(path: Path, seed: str, base: tuple[int, int, int]):
    rng = random.Random(hashlib.sha256(seed.encode()).hexdigest())
    img = Image.new("RGBA", (64, 64), (0, 0, 0, 0))
    px = img.load()
    r, g, b = base
    for y in range(64):
        for x in range(64):
            dx, dy = x - 32, y - 32
            if dx * dx + dy * dy <= 27 * 27:
                n = rng.randint(-18, 18)
                shade = 1.0 - (dy / 90.0)
                px[x, y] = (clamp((r + n) * shade), clamp((g + n) * shade), clamp((b + n) * shade), 255)
    # unique mark so icons never collide
    for i in range(6):
        x = 20 + (rng.randint(0, 24))
        y = 20 + (rng.randint(0, 24))
        rr, gg, bb = rng.randint(0, 255), rng.randint(0, 255), rng.randint(0, 255)
        px[x, y] = (rr, gg, bb, 255)
    path.parent.mkdir(parents=True, exist_ok=True)
    img.save(path)


def make_block_maps(block_id: str, base: tuple[int, int, int]):
    for map_name in ("albedo", "normal", "roughness"):
        rng = random.Random(hashlib.sha256(f"{block_id}:{map_name}".encode()).hexdigest())
        img = Image.new("RGB", (32, 32))
        px = img.load()
        r, g, b = base
        for y in range(32):
            for x in range(32):
                n = rng.randint(-22, 22)
                if map_name == "albedo":
                    px[x, y] = (clamp(r + n), clamp(g + n), clamp(b + n))
                elif map_name == "normal":
                    px[x, y] = (clamp(128 + n), clamp(128 + n // 2), clamp(200 + rng.randint(-20, 20)))
                else:
                    px[x, y] = (clamp(170 + n), clamp(170 + n), clamp(170 + n))
        out = TEX / "blocks" / f"{block_id}_{map_name}.png"
        out.parent.mkdir(parents=True, exist_ok=True)
        img.save(out)


# ---------------------------------------------------------------------------
# Ocean boss assets: VOX models, textures, animations, 3D sounds
# ---------------------------------------------------------------------------

def write_vox(path: Path, voxels: dict[tuple[int, int, int], tuple[int, int, int]]):
    """Write a standard MagicaVoxel VOX model with palette colours."""
    if not voxels:
        raise ValueError("empty vox model")
    xs = [p[0] for p in voxels]
    ys = [p[1] for p in voxels]
    zs = [p[2] for p in voxels]
    size = (max(xs) + 1, max(ys) + 1, max(zs) + 1)
    uniq = []
    for c in voxels.values():
        if c not in uniq:
            uniq.append(c)
    uniq = uniq[:254]
    idx = {c: i + 1 for i, c in enumerate(uniq)}
    voxels = {p: idx[c] for p, c in voxels.items() if c in idx}

    def chunk(cid, content, children=b""):
        return cid + struct.pack("<ii", len(content), len(children)) + content + children

    size_chunk = chunk(b"SIZE", struct.pack("<iii", *size))
    xyzi = struct.pack("<i", len(voxels))
    for (x, y, z), c in sorted(voxels.items()):
        xyzi += struct.pack("<BBBB", x, y, z, c)
    xyzi_chunk = chunk(b"XYZI", xyzi)
    rgba = bytearray()
    for i in range(256):
        if i < len(uniq):
            r, g, b = uniq[i]
            rgba += struct.pack("<BBBB", r, g, b, 255)
        else:
            rgba += struct.pack("<BBBB", 0, 0, 0, 0)
    rgba_chunk = chunk(b"RGBA", bytes(rgba))
    main = chunk(b"MAIN", b"", size_chunk + xyzi_chunk + rgba_chunk)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"VOX " + struct.pack("<i", 150) + main)


def ellipsoid(vox, cx, cy, cz, rx, ry, rz, color, step=1):
    for x in range(max(0, int(cx - rx)), int(cx + rx) + 1, step):
        for y in range(max(0, int(cy - ry)), int(cy + ry) + 1, step):
            for z in range(max(0, int(cz - rz)), int(cz + rz) + 1, step):
                if ((x - cx) / max(rx, 0.01)) ** 2 + ((y - cy) / max(ry, 0.01)) ** 2 + ((z - cz) / max(rz, 0.01)) ** 2 <= 1.0:
                    vox[(x, y, z)] = color


def make_boss_model(boss):
    bid = boss["id"]
    dark, mid, deep, glow = boss["palette"]
    vox = {}
    if bid == "kraken":
        ellipsoid(vox, 24, 24, 30, 15, 12, 13, mid)
        ellipsoid(vox, 24, 17, 25, 11, 8, 8, dark)
        ellipsoid(vox, 24, 10, 25, 7, 5, 6, glow)
        ellipsoid(vox, 19, 16, 29, 2, 2, 2, glow)
        ellipsoid(vox, 29, 16, 29, 2, 2, 2, glow)
        for arm in range(8):
            ang = arm * math.tau / 8.0
            for t in range(26):
                f = t / 25.0
                r = 12.0 + 15.0 * f
                x = int(24 + math.cos(ang) * r * 0.9 + math.sin(f * 7.0 + arm) * 2.2)
                y = int(24 + math.sin(ang) * r * 0.9 + math.cos(f * 6.0 + arm) * 2.2)
                z = int(22 - 16.0 * f + math.sin(f * 9.0 + arm) * 2.0)
                ellipsoid(vox, x, y, max(1, z), 1.9 - f, 1.9 - f, 1.9 - f, mid if arm % 2 == 0 else dark)
                if t > 20:
                    ellipsoid(vox, x, y, max(1, z), 1.0, 1.0, 1.0, glow)
        ellipsoid(vox, 24, 7, 22, 3, 3, 2, glow)
    elif bid == "leviathan":
        for t in range(60):
            f = t / 59.0
            x = int(20 + math.sin(f * math.tau * 1.6) * 5.0)
            y = 2 + t
            z = int(16 + math.cos(f * math.tau * 1.2) * 2.0 - 4.0 * f)
            r = 6.5 * (1.0 - 0.55 * f) + (1.8 if f > 0.85 else 0.0)
            ellipsoid(vox, x, y, z, r, 2.2, r * 0.85, mid if t % 6 < 3 else dark)
            if t % 10 == 0:
                ellipsoid(vox, x, y, z + int(r), 1.2, 1.2, 2.0, glow)
        ellipsoid(vox, 20, 58, 13, 7, 6, 5, dark)
        ellipsoid(vox, 16, 61, 13, 2.4, 2.5, 2.4, deep)
        ellipsoid(vox, 24, 61, 13, 2.4, 2.5, 2.4, deep)
        ellipsoid(vox, 20, 63, 12, 4.0, 2.0, 1.6, glow)
        for side in (-1, 1):
            for i in range(10):
                ellipsoid(vox, int(20 + side * (6 + i * 1.2)), 24, int(14 - i * 0.5), 1.5, 2.4, 1.2, glow if i > 6 else dark)
        for side in (-1, 1):
            for i in range(9):
                ellipsoid(vox, int(24 + side * (4 + i * 1.6)), 3, int(10 + i * 0.4), 1.4, 2.2, 1.2, dark)
    else:
        for t in range(44):
            f = t / 43.0
            y = 2 + t
            z = int(13 + math.sin(f * math.pi) * 2.0)
            r = 8.5 * (1.0 - 0.65 * f) + (1.5 if f < 0.12 else 0.0)
            ellipsoid(vox, 24, y, z, r, 2.4, r * 0.88, dark)
            ellipsoid(vox, 24, y, z - int(r * 0.45), r * 0.82, 2.0, r * 0.45, mid)
        ellipsoid(vox, 24, 46, 12, 5.5, 3.0, 4.0, dark)
        ellipsoid(vox, 24, 47, 9, 4.5, 2.0, 1.5, deep)
        for i in range(7):
            ellipsoid(vox, 20 + i, 47, 9, 0.6, 0.8, 1.0, glow)
        for i in range(10):
            ellipsoid(vox, 24, 26 + i // 3, 22 + i, 1.0, 1.8, 1.2, dark)
        for side in (-1, 1):
            for i in range(11):
                ellipsoid(vox, int(24 + side * (5 + i * 1.4)), 34 - i // 2, int(10 - i * 0.2), 1.2, 2.2, 0.9, dark)
        for side in (-1, 1):
            for i in range(10):
                ellipsoid(vox, 24, 2, int(13 + side * (3 + i * 1.5)), 1.1, 2.2, 1.4, dark)
        for g in range(4):
            for z in range(10, 20):
                x = 16 if z % 2 == 0 else 32
                if (x, 38 + g, z) in vox:
                    vox[(x, 38 + g, z)] = deep
    write_vox(BOSS_VOX / f"{bid}.vox", vox)


def make_boss_texture(boss):
    bid = boss["id"]
    dark, mid, deep, glow = boss["palette"]
    rng = random.Random(hashlib.sha256(f"boss-texture:{bid}".encode()).hexdigest())
    img = Image.new("RGBA", (256, 256), (255, 255, 255, 255))
    px = img.load()
    for y in range(256):
        for x in range(256):
            n = rng.randint(-35, 35)
            if bid == "kraken":
                ring = ((x - 128) ** 2 + (y - 128) ** 2) // 220 % 4
                base = mid if ring % 2 == 0 else dark
                if ring == 0:
                    base = glow
            elif bid == "leviathan":
                scale = ((x // 16 + y // 12) % 2)
                base = mid if scale else dark
                if (x + y * 3) % 97 < 4:
                    base = glow
            else:
                stripe = (y // 18) % 2
                base = dark if stripe else mid
                if x % 64 < 3 or y % 64 < 3:
                    base = glow
            px[x, y] = (clamp(base[0] + n), clamp(base[1] + n), clamp(base[2] + n), 255)
    BOSS_TEX.mkdir(parents=True, exist_ok=True)
    img.save(BOSS_TEX / f"{bid}.png")


def write_boss_animation(boss):
    bid = boss["id"]
    if bid == "kraken":
        clips = ["idle", "swim", "roar", "tentacle_wrap", "ink_cloud", "beak_strike", "death"]
        bones = ["root", "head", "tentacle_a", "tentacle_b", "beak"]
        durations = {"idle": 2.6, "swim": 1.8, "roar": 1.4, "tentacle_wrap": 2.0, "ink_cloud": 1.6, "beak_strike": 0.9, "death": 2.4}
    elif bid == "leviathan":
        clips = ["idle", "swim", "dive", "surface", "wake", "call", "death"]
        bones = ["root", "head", "spine", "tail", "fin"]
        durations = {"idle": 3.0, "swim": 1.6, "dive": 1.8, "surface": 1.5, "wake": 2.2, "call": 2.0, "death": 2.8}
    else:
        clips = ["idle", "swim", "circle", "bite", "frenzy", "death"]
        bones = ["root", "head", "jaw", "tail", "fin"]
        durations = {"idle": 2.2, "swim": 1.2, "circle": 3.0, "bite": 0.7, "frenzy": 1.8, "death": 2.0}
    looped = {"idle", "swim", "wake", "circle"}
    lines = [
        f'// Generated ocean boss animation set for {bid}. Do not edit by hand.',
        "(",
        f'    family: "{bid}",',
        f'    archetype: "{bid}",',
        "    clips: [",
    ]
    for ci, clip in enumerate(clips):
        dur = durations[clip]
        lines += [
            "        (",
            f'            clip: "{clip}",',
            f"            duration: {dur},",
            f"            looped: {'true' if clip in looped else 'false'},",
            "            keyframes: [",
        ]
        steps = 5
        for k in range(steps):
            t = dur * k / (steps - 1)
            f = k / (steps - 1)
            bone = bones[(ci + k) % len(bones)]
            amp = 1.0 if clip in ("roar", "bite", "beak_strike") else 0.5
            if clip == "death":
                amp = 2.5
            off_x = math.sin(f * math.tau + ci) * 1.2 * amp
            off_y = math.sin(f * math.pi) * 2.4 * amp
            off_z = math.cos(f * math.tau + ci) * 0.8 * amp
            rot_x = math.sin(f * math.tau + ci) * 14.0 * amp
            scale = 1.0 - (0.25 * f if clip == "death" else 0.0)
            lines += [
                "                (",
                f"                    time: {round(t, 3)},",
                f'                    bone: "{bone}",',
                f"                    offset: ({round(off_x, 3)}, {round(off_y, 3)}, {round(off_z, 3)}),",
                f"                    rotation: ({round(rot_x, 3)}, 0.0, 0.0),",
                f"                    scale: ({round(scale, 3)}, {round(scale, 3)}, {round(scale, 3)}),",
                "                ),",
            ]
        lines += ["            ],", "        ),"]
    lines += ["    ],", ")", ""]
    BOSS_ANIM.mkdir(parents=True, exist_ok=True)
    write_lf(BOSS_ANIM / f"{bid}.ron", "\n".join(lines))


def make_boss_sound(name: str):
    """Synthesise a distinct 3D boss sound as OGG in the game sfx folder."""
    rng = random.Random(hashlib.sha256(f"boss-sound:{name}".encode()).hexdigest())
    rate = 22050
    if "roar" in name or "call" in name or "death" in name:
        dur = 1.8 if "death" not in name else 2.4
    elif "splash" in name or "wake" in name:
        dur = 1.5
    else:
        dur = 0.7
    n = int(rate * dur)
    base = {
        "kraken_roar": 72.0, "kraken_splash": 140.0, "kraken_death": 48.0,
        "leviathan_call": 42.0, "leviathan_wake": 96.0, "leviathan_death": 36.0,
        "megalodon_roar": 110.0, "megalodon_bite": 180.0, "megalodon_death": 60.0,
    }.get(name, 80.0)
    samples = []
    for i in range(n):
        t = i / rate
        f = base * (1.0 + 0.15 * math.sin(t * 2.2)) * (1.0 - 0.35 * t / dur)
        env = min(1.0, t / 0.08) * min(1.0, (dur - t) / 0.4)
        if "splash" in name or "wake" in name or "bite" in name:
            val = (rng.random() * 2.0 - 1.0) * (0.55 + 0.45 * math.sin(t * 35.0))
        else:
            val = 0.6 * math.sin(2.0 * math.pi * f * t) + 0.25 * math.sin(2.0 * math.pi * f * 2.02 * t) + 0.15 * (rng.random() * 2.0 - 1.0)
        samples.append(int(max(-1.0, min(1.0, val * env)) * 24000))
    BOSS_SFX.mkdir(parents=True, exist_ok=True)
    out = BOSS_SFX / f"{name}.ogg"
    ffmpeg = shutil.which("ffmpeg")
    with tempfile.TemporaryDirectory() as td:
        wav_path = Path(td) / "sound.wav"
        with wave.open(str(wav_path), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(rate)
            w.writeframes(struct.pack("<" + "h" * len(samples), *samples))
        if ffmpeg:
            subprocess.run([ffmpeg, "-y", "-loglevel", "error", "-i", str(wav_path), "-c:a", "libvorbis", "-q:a", "4", str(out)], check=True)
        else:
            raw = wav_path.read_bytes()
            out.write_bytes(raw)
    return out


def append_marker_section(path: Path, start: str, end: str, body_lines, close_char=None):
    text = path.read_text(encoding="utf-8")
    if start in text and end in text:
        a = text.index(start)
        b = text.index(end) + len(end)
        if a > 0 and text[a - 1] == "\n":
            a -= 1
        text = text[:a] + text[b:]
    block = "\n".join([start, *body_lines, end]) + "\n"
    if close_char == "]":
        # Insert inside the final list, before its closing bracket line.
        insert_at = text.rfind(chr(10) + "    ],")
        if insert_at == -1:
            insert_at = text.rfind("]")
        text = text[:insert_at + 1] + chr(10) + block + text[insert_at + 1:]
    else:
        insert_at = text.rfind(close_char)
        text = text[:insert_at] + block + text[insert_at:]
    path.write_text(text, encoding="utf-8")


def write_ocean_bosses():
    boss_lines = []
    art_lines = []
    sfx_lines = []
    for boss in OCEAN_BOSSES:
        bid = boss["id"]
        entity_id = f"common.entity.ocean_bosses.{bid}"
        loot_id = f"common.loot_tables.ocean_bosses.{bid}"
        make_boss_model(boss)
        make_boss_texture(boss)
        write_boss_animation(boss)
        sounds = boss["sounds"]
        for snd in sounds:
            make_boss_sound(snd)
        write_lf(
            BOSS_ENTITIES / f"{bid}.ron",
            "#![enable(implicit_some)]\n(\n"
            f'    name: Translate("hud-boss-{bid}-name"),\n'
            f'    body: RandomWith({ron_str(boss["body"])}),\n'
            "    alignment: Alignment(Enemy),\n"
            f"    loot: LootTable({ron_str(loot_id)}),\n"
            "    inventory: (\n        loadout: FromBody,\n    ),\n"
            f"    scale: {boss['scale']},\n"
            "    meta: [],\n)\n",
        )
        entries = []
        for (iid, lo, hi, chance) in boss["drops"]:
            entries.append(
                "        Lottery([\n"
                f"            ({chance}, MultiDrop(Item({ron_str(iid)}), {lo}, {hi})),\n"
                f"            ({round(1.0 - chance, 3)}, Nothing),\n"
                "        ]),"
            )
        write_lf(
            loot_path(loot_id),
            "[\n    (1.0, All([\n" + "\n".join(entries) + "\n    ])),\n]\n",
        )
        sound_specs = [f"voxygen.audio.sfx.ocean_bosses.{snd}" for snd in sounds]
        boss_lines.append(
            "    (\n"
            f"        id: {ron_str(bid)},\n"
            f"        name: {ron_str(boss['name'])},\n"
            f"        entity: {ron_str(entity_id)},\n"
            f"        body: {ron_str(boss['body'])},\n"
            f"        model: {ron_str('assets/voxygen/voxel/ocean_bosses/' + bid + '.vox')},\n"
            f"        texture: {ron_str('assets/voxygen/texture/ocean_bosses/' + bid + '.png')},\n"
            f"        animation: {ron_str('assets/common/ocean_bosses/animations/' + bid + '.ron')},\n"
            f"        loot_table: {ron_str(loot_id)},\n"
            "        drops: [" + ", ".join(ron_str(d[0]) for d in boss["drops"]) + "],\n"
            f"        roar_sound: {ron_str(sound_specs[0])},\n"
            f"        splash_sound: {ron_str(sound_specs[1])},\n"
            f"        death_sound: {ron_str(sound_specs[2])},\n"
            f"        spawn_rule: {ron_str(boss['spawn_rule'])},\n"
            f"        health: {boss['health']},\n"
            f"        damage: {boss['damage']},\n"
            f"        scale: {boss['scale']},\n"
            "    ),"
        )
        art_lines += [
            "        (",
            f'            id: "{bid}",',
            f'            name: "{boss["name"]}",',
            f'            body: "{boss["body"]}",',
            '            group: "ocean_bosses",',
            f'            archetype: "{bid}",',
            f'            model: "assets/voxygen/voxel/ocean_bosses/{bid}.vox",',
            f'            texture: "assets/voxygen/texture/ocean_bosses/{bid}.png",',
            f'            animation: "assets/common/ocean_bosses/animations/{bid}.ron",',
            '            sound_family: "giant",',
            f'            loot_table: "{loot_id}",',
            "        ),",
        ]
        for event, snd in zip(("Roar", "Splash", "Death"), sound_specs):
            variant = f"OceanBoss{boss['name'].replace(' ', '')}{event}"
            sfx_lines += [
                f"    {variant}: (",
                "        files: [",
                f'            "{snd}",',
                "        ],",
                "        threshold: 0.0,",
                "        subtitle: None,",
                "    ),",
            ]
    write_lf(
        OCEAN / "ocean_bosses.ron",
        "// Generated by scripts/generate_ocean.py. Do not edit by hand.\n(\n    bosses: [\n"
        + "\n".join(boss_lines)
        + "\n    ],\n)\n",
    )
    append_marker_section(MOB_ART, "    // >>> OCEAN_DEEP_BOSSES", "    // <<< OCEAN_DEEP_BOSSES", art_lines, close_char="]")
    append_marker_section(SFX_RON, "    // >>> OCEAN_DEEP_BOSSES", "    // <<< OCEAN_DEEP_BOSSES", sfx_lines, close_char="}")


# ---------------------------------------------------------------------------
# Writers
# ---------------------------------------------------------------------------

def item_ron(name: str, desc: str, kind: str, quality: str, tags: str = "[]") -> str:
    return (
        "ItemDef(\n"
        f"    legacy_name: {ron_str(name)},\n"
        f"    legacy_description: {ron_str(desc)},\n"
        f"    kind: {kind},\n"
        f"    quality: {quality},\n"
        f"    tags: {tags},\n"
        ")\n"
    )


def write_all():
    OCEAN.mkdir(parents=True, exist_ok=True)
    all_items = []  # (item_id, name, desc, icon_seed, rgb)

    # Blocks
    block_lines = []
    for (bid, name, cat, color, drop, tool, hits, desc, found) in BLOCKS:
        iid = f"common.items.ocean.blocks.{bid}"
        make_block_maps(bid, color)
        kind = (
            "Block((\n"
            f"        block: (kind: Misc, data: ({color[0]}, {color[1]}, {color[2]})),\n"
            "        require_replaceable_target: true,\n"
            "    ))"
        )
        write_lf(item_path(iid), item_ron(name, desc, kind, "Common"))
        icon = f"texture.ocean.icons.{bid}"
        make_icon(TEX / "icons" / f"{bid}.png", iid, color)
        all_items.append((iid, name, desc, icon, color))
        block_lines.append(
            "    (\n"
            f"        id: {ron_str(bid)},\n"
            f"        name: {ron_str(name)},\n"
            f"        category: {ron_str(cat)},\n"
            f"        color: ({color[0]}, {color[1]}, {color[2]}),\n"
            f"        item_id: {ron_str(iid)},\n"
            f"        drop_item: {ron_str(drop)},\n"
            f"        tool: {ron_str(tool)},\n"
            f"        required_hits: {hits},\n"
            f"        description: {ron_str(desc)},\n"
            f"        found_in: {ron_str(found)},\n"
            f"        albedo: {ron_str('texture.ocean.blocks.' + bid + '_albedo')},\n"
            f"        normal: {ron_str('texture.ocean.blocks.' + bid + '_normal')},\n"
            f"        roughness: {ron_str('texture.ocean.blocks.' + bid + '_roughness')},\n"
            f"        icon: {ron_str(icon)},\n"
            "    ),"
        )
    write_lf(
        OCEAN / "ocean_blocks.ron",
        "// Generated by scripts/generate_ocean.py. Do not edit by hand.\n(\n    blocks: [\n"
        + "\n".join(block_lines)
        + "\n    ],\n)\n",
    )

    # Drops and tools
    for (iid, name, desc, quality) in DROPS:
        kind = 'Ingredient(\n        descriptor: "",\n    )'
        write_lf(item_path(iid), item_ron(name, desc, kind, quality))
        s = iid.rsplit(".", 1)[1]
        icon = f"texture.ocean.icons.drop_{s}"
        make_icon(TEX / "icons" / f"drop_{s}.png", iid, (110, 160, 170))
        all_items.append((iid, name, desc, icon, (110, 160, 170)))

    for (iid, name, desc, quality) in TOOLS:
        kind = "Utility(\n        kind: DivingBell,\n    )"
        write_lf(item_path(iid), item_ron(name, desc, kind, quality))
        icon = "texture.ocean.icons.diving_bell"
        make_icon(TEX / "icons" / "diving_bell.png", iid, (196, 156, 66))
        all_items.append((iid, name, desc, icon, (196, 156, 66)))

    for (bid, name, desc, iid, ship, seats, oars, sail, quality) in BOATS:
        kind = "Utility(\n        kind: Boat,\n    )"
        write_lf(item_path(iid), item_ron(name, desc, kind, quality))
        icon = f"texture.ocean.icons.boat_{bid}"
        make_icon(TEX / "icons" / f"boat_{bid}.png", iid, (150, 104, 60))
        all_items.append((iid, name, desc, icon, (150, 104, 60)))

    # Boats data
    boat_lines = []
    for (bid, name, desc, iid, ship, seats, oars, sail, quality) in BOATS:
        boat_lines.append(
            "    (\n"
            f"        id: {ron_str(bid)},\n"
            f"        name: {ron_str(name)},\n"
            f"        description: {ron_str(desc)},\n"
            f"        item_id: {ron_str(iid)},\n"
            f"        ship: {ship},\n"
            f"        seats: {seats},\n"
            f"        oars: {'true' if oars else 'false'},\n"
            f"        sail: {'true' if sail else 'false'},\n"
            f"        craft_station: \"CraftingBench\",\n"
            "    ),"
        )
        if bid == "rowboat":
            pass
    write_lf(
        OCEAN / "ocean_boats.ron",
        "// Generated by scripts/generate_ocean.py. Do not edit by hand.\n(\n    boats: [\n"
        + "\n".join(boat_lines)
        + "\n    ],\n)\n",
    )

    # Mobs, loot tables and entity configs
    mob_lines = []
    for (mid, name, body, alignment, scale, water, drops) in MOBS:
        loot_id = f"common.loot_tables.ocean.{mid}"
        entries = []
        for (iid, lo, hi, chance) in drops:
            entries.append(
                "        Lottery([\n"
                f"            ({chance}, MultiDrop(Item({ron_str(iid)}), {lo}, {hi})),\n"
                f"            ({round(1.0 - chance, 3)}, Nothing),\n"
                "        ]),"
            )
        write_lf(
            loot_path(loot_id),
            "[\n    (1.0, All([\n" + "\n".join(entries) + "\n    ])),\n]\n",
        )
        entity_id = f"common.entity.ocean.{mid}"
        write_lf(
            ENTITIES / f"{mid}.ron",
            "#![enable(implicit_some)]\n(\n"
            "    name: Automatic,\n"
            f"    body: RandomWith({ron_str(body)}),\n"
            f"    alignment: Alignment({alignment}),\n"
            f"    loot: LootTable({ron_str(loot_id)}),\n"
            "    inventory: (\n        loadout: FromBody,\n    ),\n"
            f"    scale: {scale},\n"
            "    meta: [],\n)\n",
        )
        mob_lines.append(
            "    (\n"
            f"        id: {ron_str(mid)},\n"
            f"        name: {ron_str(name)},\n"
            f"        entity: {ron_str(entity_id)},\n"
            f"        body: {ron_str(body)},\n"
            f"        alignment: {ron_str(alignment)},\n"
            f"        scale: {scale},\n"
            f"        water: {water},\n"
            f"        loot_table: {ron_str(loot_id)},\n"
            "        drops: [" + ", ".join(ron_str(i) for (i, _, _, _) in drops) + "],\n"
            "    ),"
        )
    write_lf(
        OCEAN / "ocean_mobs.ron",
        "// Generated by scripts/generate_ocean.py. Do not edit by hand.\n(\n    mobs: [\n"
        + "\n".join(mob_lines)
        + "\n    ],\n)\n",
    )

    # Chest loot tables
    for room, drops in CHEST_LOOT.items():
        loot_id = f"common.loot_tables.ocean.chests.{room}"
        entries = []
        for (iid, lo, hi, chance) in drops:
            entries.append(
                "        Lottery([\n"
                f"            ({chance}, MultiDrop(Item({ron_str(iid)}), {lo}, {hi})),\n"
                f"            ({round(1.0 - chance, 3)}, Nothing),\n"
                "        ]),"
            )
        write_lf(
            loot_path(loot_id),
            "[\n    (1.0, All([\n" + "\n".join(entries) + "\n    ])),\n]\n",
        )
    # Mob drops list in chests must use existing items only.
    # Remove diving bell/boat from sanctum chest? Boats are valid items, keep.

    # Cities data
    city_lines = []
    for city in CITIES:
        room_lines = []
        for (rid, rname, mn, mx, sx, sy, h, loot, mobs) in city["room_types"]:
            room_lines.append(
                "            (\n"
                f"                id: {ron_str(rid)},\n"
                f"                name: {ron_str(rname)},\n"
                f"                min_rooms: {mn},\n"
                f"                max_rooms: {mx},\n"
                f"                size: ({sx}, {sy}),\n"
                f"                height: {h},\n"
                f"                chest_loot: {ron_str(loot)},\n"
                "                mobs: [" + ", ".join(ron_str(m) for m in mobs) + "],\n"
                "            ),"
            )
        city_lines.append(
            "        (\n"
            f"            id: {ron_str(city['id'])},\n"
            f"            name: {ron_str(city['name'])},\n"
            f"            depth: {city['depth']},\n"
            f"            size: ({city['size'][0]}, {city['size'][1]}),\n"
            f"            has_inner_sanctum: {'true' if city['has_inner_sanctum'] else 'false'},\n"
            "            room_types: [\n" + "\n".join(room_lines) + "\n            ],\n"
            "        ),"
        )
    write_lf(
        OCEAN / "ocean_cities.ron",
        "// Generated by scripts/generate_ocean.py. Do not edit by hand.\n(\n    cities: [\n"
        + "\n".join(city_lines)
        + "\n    ],\n)\n",
    )

    # Recipes
    recipes = [
        ("ocean_rowboat", "common.items.ocean.boats.rowboat", 1,
         [("common.items.blocks.wood", 8), ("common.items.crafting_ing.cloth.linen", 2), ("common.items.mineral.ingot.iron", 1)],
         "Bronze", "CraftingBench"),
        ("ocean_fishing_boat", "common.items.ocean.boats.fishing_boat", 1,
         [("common.items.blocks.wood", 16), ("common.items.crafting_ing.cloth.wool", 4), ("common.items.mineral.ingot.iron", 3)],
         "Bronze", "CraftingBench"),
        ("ocean_diving_bell", "common.items.ocean.tools.diving_bell", 1,
         [("common.items.mineral.ingot.iron", 4), ("common.items.blocks.wood", 2), ("common.items.crafting_ing.cloth.wool", 2)],
         "Bronze", "CraftingBench"),
        ("ocean_block_sunken_brick", "common.items.ocean.blocks.sunken_brick", 4,
         [("common.items.ocean.blocks.reef_rock", 4)], "Bronze", "CraftingBench"),
        ("ocean_block_drowned_tile", "common.items.ocean.blocks.drowned_tile", 4,
         [("common.items.ocean.blocks.sunken_brick", 4)], "Bronze", "CraftingBench"),
        ("ocean_block_sanctum_stone", "common.items.ocean.blocks.sanctum_stone", 2,
         [("common.items.ocean.blocks.drowned_tile", 2), ("common.items.ocean.drops.brine_crystal", 1)], "Iron", "CraftingBench"),
    ]
    recipe_lines = ["// Generated by scripts/generate_ocean.py. Do not edit by hand.\n{"]
    for key, out, amount, inputs, era, sprite in recipes:
        ins = "\n".join(f"            (Item({ron_str(i)}), {a}, false)," for i, a in inputs)
        recipe_lines.append(
            f"    {ron_str(key)}: (\n"
            f"        output: ({ron_str(out)}, {amount}),\n"
            "        inputs: [\n" + ins + "\n        ],\n"
            f"        era: {era},\n"
            f"        craft_sprite: Some({sprite}),\n"
            "    ),"
        )
    recipe_lines.append("}\n")
    write_lf(COMMON / "ocean_crafting_recipes.ron", "\n".join(recipe_lines))

    group = (
        "// Generated by scripts/generate_ocean.py. Do not edit by hand.\n"
        "ItemDef(\n    legacy_name: \"\",\n    legacy_description: \"\",\n"
        "    kind: RecipeGroup(\n        recipes: [\n"
        + "\n".join(f"            {ron_str(k)}," for k, *_ in recipes)
        + "\n        ],\n    ),\n    quality: Common,\n    tags: [],\n)\n"
    )
    write_lf(ITEMS / "recipes" / "ocean.ron", group)

    # i18n manifest and ftl for every locale
    i18n_body = ['        Simple("common.items.recipes.ocean"): "recipe-ocean",']
    image_body = ['    Simple("common.items.recipes.ocean"): Png("texture.ocean.icons.recipe_ocean"),']
    make_icon(TEX / "icons" / "recipe_ocean.png", "common.items.recipes.ocean", (80, 140, 170))
    ftl_lines = ["recipe-ocean = Ocean Recipes\n    .desc = Boats, diving gear and sunken city masonry.\n"]
    for (iid, name, desc, icon, _rgb) in all_items:
        key = "ocean-" + slug(iid.removeprefix("common.items.ocean."))
        i18n_body.append(f'        Simple("{iid}"): "{key}",')
        image_body.append(f'    Simple("{iid}"): Png("{icon}"),')
        ftl_lines.append(f"{key} = {name}\n    .desc = {desc}\n")
    for locale_dir in sorted(p for p in I18N.iterdir() if p.is_dir()):
        write_lf(locale_dir / "item" / "items" / "ocean.ftl", "\n".join(ftl_lines))

    replace_marker_section(ITEM_I18N_MANIFEST, i18n_body)
    replace_marker_section(ITEM_IMAGE_MANIFEST, image_body)
    write_ocean_bosses()
    print(f"Ocean content generated: {len(BLOCKS)} blocks, {len(DROPS)} drops, {len(MOBS)} mobs, {len(CITIES)} cities, {len(BOATS)} boats, {len(OCEAN_BOSSES)} bosses")


def replace_marker_section(path: Path, body_lines):
    text = path.read_text(encoding="utf-8")
    start_marker = f"    // >>> {SECTION}"
    end_marker = f"    // <<< {SECTION}"
    block = "\n".join([start_marker, *body_lines, end_marker])
    if start_marker in text and end_marker in text:
        start = text.index(start_marker)
        end = text.index(end_marker) + len(end_marker)
        text = text[:start] + text[end:]
    # Insert after the OVERWORLD_LIBRARY section marker so it stays in the map.
    anchor = "    // <<< OVERWORLD_LIBRARY"
    if anchor not in text:
        raise RuntimeError(f"missing anchor in {path}")
    pos = text.index(anchor) + len(anchor)
    new_text = text[:pos] + "\n" + block + text[pos:]
    write_lf(path, new_text)


if __name__ == "__main__":
    write_all()
