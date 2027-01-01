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
import random
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "assets"
COMMON = ASSETS / "common"
OCEAN = COMMON / "ocean"
ITEMS = COMMON / "items"
LOOT = COMMON / "loot_tables" / "ocean"
ENTITIES = COMMON / "entity" / "ocean"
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
        ("common.items.ocean.drops.clam_pearl", 2, 1, 0.35),
        ("common.items.crafting_ing.coral_branch", 2, 1, 0.6),
        ("common.items.food.meat.fish_raw", 2, 1, 0.8),
    ],
    "market": [
        ("common.items.ocean.drops.clam_pearl", 2, 1, 0.4),
        ("common.items.ocean.drops.tube_coral", 2, 1, 0.6),
        ("common.items.crafting_ing.seashells", 2, 1, 0.7),
    ],
    "barracks": [
        ("common.items.ocean.drops.drowned_guard_token", 2, 1, 0.5),
        ("common.items.mineral.ingot.iron", 2, 1, 0.5),
        ("common.items.food.meat.fish_raw", 2, 1, 0.8),
    ],
    "temple": [
        ("common.items.ocean.drops.brine_crystal", 2, 1, 0.45),
        ("common.items.ocean.drops.drowned_relic", 2, 1, 0.35),
        ("common.items.crafting_ing.pearl", 2, 1, 0.5),
    ],
    "library": [
        ("common.items.ocean.drops.brain_coral", 2, 1, 0.5),
        ("common.items.ocean.drops.kelp_frond", 2, 1, 0.5),
        ("common.items.ocean.drops.clam_pearl", 2, 1, 0.4),
    ],
    "treasury": [
        ("common.items.ocean.drops.clam_pearl", 2, 1, 0.6),
        ("common.items.ocean.drops.guardian_core", 2, 1, 0.2),
        ("common.items.ocean.drops.brine_crystal", 2, 1, 0.5),
    ],
    "inner_sanctum": [
        ("common.items.ocean.drops.guardian_core", 2, 1, 0.75),
        ("common.items.ocean.drops.brine_crystal", 2, 1, 0.8),
        ("common.items.ocean.drops.clam_pearl", 2, 1, 0.9),
        ("common.items.ocean.tools.diving_bell", 2, 1, 0.5),
        ("common.items.ocean.boats.fishing_boat", 2, 1, 0.35),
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
    print(f"Ocean content generated: {len(BLOCKS)} blocks, {len(DROPS)} drops, {len(MOBS)} mobs, {len(CITIES)} cities, {len(BOATS)} boats")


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
