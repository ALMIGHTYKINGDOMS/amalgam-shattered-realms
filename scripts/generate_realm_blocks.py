"""Generate realm block sets, crops, items, recipes, textures and locale text.

Usage from the repository root:
    python scripts/generate_realm_blocks.py                  # all realms
    python scripts/generate_realm_blocks.py --realm hearthwake_reach
    python scripts/generate_realm_blocks.py --realm cinderfall_marches

Each realm gets its own data:
  assets/common/realm_content/<realm>_blocks.ron
  assets/common/realm_content/<realm>_crops.ron
  assets/common/items/realm_blocks/<realm>/*.ron
  assets/common/items/realm_crops/<realm>/*.ron
  assets/voxygen/texture/realms/<realm>/blocks/*.png
  assets/voxygen/texture/realms/<realm>/crops/*.png
  assets/voxygen/texture/realms/<realm>/dishes/*.png
  assets/voxygen/i18n/<locale>/item/items/realm_<realm>.ftl (43 locales)

Shared outputs are rewritten between marker lines so other chats' entries keep
working:
  assets/common/realm_block_recipes.ron        (all realm block recipes)
  assets/common/items/recipes/realm_blocks.ron (recipe group asset)
  assets/common/item_i18n_manifest.ron         (marker section)
  assets/voxygen/item_image_manifest.ron       (marker section)
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import random
from pathlib import Path

from PIL import Image

def write_lf(path: Path, text: str):
    """Write UTF-8 text with LF line endings on every platform."""
    Path(path).write_bytes(text.encode("utf-8"))


ROOT = Path(__file__).resolve().parents[1]
CONTENT = ROOT / "assets" / "common" / "realm_content"
ITEMS = ROOT / "assets" / "common" / "items"
TEX_REALMS = ROOT / "assets" / "voxygen" / "texture" / "realms"
I18N = ROOT / "assets" / "voxygen" / "i18n"
ITEM_I18N_MANIFEST = ROOT / "assets" / "common" / "item_i18n_manifest.ron"
ITEM_IMAGE_MANIFEST = ROOT / "assets" / "voxygen" / "item_image_manifest.ron"
RECIPE_FILE = ROOT / "assets" / "common" / "realm_block_recipes.ron"
RECIPE_GROUP_FILE = ITEMS / "recipes" / "realm_blocks.ron"

SIZE = 32
GLOBAL_COLORS: set[tuple[int, int, int]] = set()

SHAPES = [
    ("block", "Block"),
    ("slab", "Slab"),
    ("stairs", "Stairs"),
    ("wall", "Wall"),
    ("pillar", "Pillar"),
    ("arch", "Arch"),
    ("fence", "Fence"),
    ("beam", "Beam"),
    ("tile", "Floor Tile"),
    ("roof", "Roof"),
    ("grate", "Grate"),
    ("lantern", "Lantern"),
]

FINISHES = [
    ("raw", "Raw"),
    ("smooth", "Smooth"),
    ("polished", "Polished"),
    ("carved", "Carved"),
    ("weathered", "Weathered"),
    ("glowing", "Glowing"),
]

FOUND_SPOTS_HEARTHWAKE = [
    "the Hearthwake coast and tide pools",
    "the Broken Span walkway",
    "Hearthwake town and its lantern road",
    "the sea-glass cliffs",
    "the old harbour docks",
    "the farm terraces above Hearthwake",
    "the forge yard and masonry bench",
    "the kelp shallows and breakwater",
    "the cliff-top watch posts",
    "the ruined bridge scaffold",
]

FOUND_SPOTS_CINDERFALL = [
    "the ash fields of Cinderfall",
    "the Ember Gate road",
    "Cinderfall town and its slag forges",
    "the cooled lava flows",
    "the old quarry pits",
    "the basalt cliffs",
    "the cinder kilns and furnace yard",
    "the bloodstone seams",
    "the smoke terraces",
    "the burned watch posts",
]

DECOR_HEARTHWAKE = [
    ("broken_span_lantern", "Broken Span Lantern", "dock_iron", "lantern", "glowing"),
    ("harbour_buoy", "Harbour Buoy", "sea_glass", "pillar", "smooth"),
    ("hearth_banner", "Hearth Banner", "rope", "wall", "carved"),
    ("bridge_scaffold_post", "Bridge Scaffold Post", "oak", "pillar", "raw"),
    ("tide_marker_stone", "Tide Marker Stone", "coast_stone", "slab", "weathered"),
    ("dock_bollard", "Dock Bollard", "dock_iron", "pillar", "weathered"),
    ("salt_rack", "Salt Rack", "sand", "fence", "raw"),
    ("kelp_drying_rack", "Kelp Drying Rack", "thatch", "fence", "weathered"),
    ("sea_glass_window", "Sea-Glass Window", "sea_glass", "arch", "glowing"),
    ("driftwood_bench", "Driftwood Bench", "driftwood", "beam", "smooth"),
    ("hearth_lamp_post", "Hearth Lamp Post", "dock_iron", "lantern", "glowing"),
    ("copper_brazier", "Copper Brazier", "copper", "lantern", "glowing"),
    ("tin_weathervane", "Tin Weathervane", "tin", "beam", "polished"),
    ("rope_fender", "Rope Fender", "rope", "fence", "raw"),
    ("clay_planter", "Clay Planter", "clay", "block", "smooth"),
    ("brick_hearth", "Brick Hearth", "brick", "block", "weathered"),
    ("salt_cairn", "Salt Cairn", "sand", "pillar", "weathered"),
    ("kelp_thatch_eave", "Kelp Thatch Eave", "thatch", "roof", "weathered"),
    ("fused_basalt_shrine", "Fused Basalt Shrine", "basalt", "arch", "carved"),
    ("coast_stone_lintel", "Coast Stone Lintel", "coast_stone", "beam", "carved"),
    ("oak_gate_frame", "Oak Gate Frame", "oak", "arch", "smooth"),
    ("driftwood_signpost", "Driftwood Signpost", "driftwood", "pillar", "carved"),
    ("copper_light_cage", "Copper Light Cage", "copper", "grate", "glowing"),
    ("sea_glass_paving", "Sea-Glass Paving", "sea_glass", "tile", "polished"),
    ("hearth_floor_tile", "Hearth Floor Tile", "clay", "tile", "smooth"),
    ("dock_plank_grate", "Dock Plank Grate", "driftwood", "grate", "weathered"),
    ("brick_pier_column", "Brick Pier Column", "brick", "pillar", "raw"),
    ("tin_roof_vent", "Tin Roof Vent", "tin", "grate", "polished"),
    ("salt_glass_jar", "Salt Glass Jar", "sand", "block", "polished"),
    ("kelp_rope_line", "Kelp Rope Line", "rope", "beam", "weathered"),
    ("basalt_fire_bowl", "Basalt Fire Bowl", "basalt", "lantern", "glowing"),
    ("oak_railing", "Oak Railing", "oak", "fence", "smooth"),
    ("cliff_watch_banner", "Cliff Watch Banner", "rope", "wall", "glowing"),
    ("harbour_bell", "Harbour Bell", "copper", "lantern", "polished"),
    ("salt_ledge_slab", "Salt Ledge Slab", "sand", "slab", "raw"),
    ("thatch_roof_bundle", "Thatch Roof Bundle", "thatch", "roof", "raw"),
    ("fused_basalt_step", "Fused Basalt Step", "basalt", "stairs", "weathered"),
    ("sea_glass_counter", "Sea-Glass Counter", "sea_glass", "slab", "smooth"),
    ("dock_iron_chain_post", "Dock Iron Chain Post", "dock_iron", "fence", "polished"),
    ("hearth_ember_basin", "Hearth Ember Basin", "clay", "lantern", "glowing"),
]

DECOR_CINDERFALL = [
    ("cinder_gate_lantern", "Cinder Gate Lantern", "slag_iron", "lantern", "glowing"),
    ("ash_banner", "Ash Banner", "soot_thatch", "wall", "carved"),
    ("bloodstone_marker", "Bloodstone Marker", "bloodstone", "pillar", "carved"),
    ("forge_bellows_post", "Forge Bellows Post", "cinder_wood", "pillar", "raw"),
    ("slag_bollard", "Slag Bollard", "slag_iron", "pillar", "weathered"),
    ("charcoal_rack", "Charcoal Rack", "coal_sand", "fence", "raw"),
    ("smoke_drying_rack", "Smoke Drying Rack", "soot_thatch", "fence", "weathered"),
    ("cinder_glass_window", "Cinder Glass Window", "cinder_glass", "arch", "glowing"),
    ("charred_bench", "Charred Bench", "cinder_wood", "beam", "smooth"),
    ("ember_lamp_post", "Ember Lamp Post", "slag_iron", "lantern", "glowing"),
    ("bloodstone_brazier", "Bloodstone Brazier", "bloodstone", "lantern", "glowing"),
    ("slag_weathervane", "Slag Weathervane", "slag_iron", "beam", "polished"),
    ("noose_fender", "Soot Fender", "soot_thatch", "fence", "raw"),
    ("ash_planter", "Ash Planter", "smoke_clay", "block", "smooth"),
    ("kiln_hearth", "Kiln Hearth", "furnace_brick", "block", "weathered"),
    ("ash_cairn", "Ash Cairn", "coal_sand", "pillar", "weathered"),
    ("soot_thatch_eave", "Soot Thatch Eave", "soot_thatch", "roof", "weathered"),
    ("obsidian_shrine", "Obsidian Shrine", "obsidian", "arch", "carved"),
    ("basalt_lintel", "Basalt Lintel", "basalt_stone", "beam", "carved"),
    ("cinder_gate_frame", "Cinder Gate Frame", "cinder_wood", "arch", "smooth"),
    ("charred_signpost", "Charred Signpost", "cinder_wood", "pillar", "carved"),
    ("ember_light_cage", "Ember Light Cage", "bloodstone", "grate", "glowing"),
    ("cinder_glass_paving", "Cinder Glass Paving", "cinder_glass", "tile", "polished"),
    ("kiln_floor_tile", "Kiln Floor Tile", "smoke_clay", "tile", "smooth"),
    ("slag_plank_grate", "Slag Plank Grate", "cinder_wood", "grate", "weathered"),
    ("furnace_brick_column", "Furnace Brick Column", "furnace_brick", "pillar", "raw"),
    ("slag_roof_vent", "Slag Roof Vent", "slag_iron", "grate", "polished"),
    ("ash_glass_jar", "Ash Glass Jar", "coal_sand", "block", "polished"),
    ("soot_rope_line", "Soot Rope Line", "soot_thatch", "beam", "weathered"),
    ("obsidian_fire_bowl", "Obsidian Fire Bowl", "obsidian", "lantern", "glowing"),
    ("charred_railing", "Charred Railing", "cinder_wood", "fence", "smooth"),
    ("quarry_banner", "Quarry Banner", "soot_thatch", "wall", "glowing"),
    ("slag_bell", "Slag Bell", "slag_iron", "lantern", "polished"),
    ("ash_ledge_slab", "Ash Ledge Slab", "coal_sand", "slab", "raw"),
    ("thatch_roof_bundle", "Soot Roof Bundle", "soot_thatch", "roof", "raw"),
    ("basalt_step", "Basalt Step", "basalt_stone", "stairs", "weathered"),
    ("cinder_glass_counter", "Cinder Glass Counter", "cinder_glass", "slab", "smooth"),
    ("slag_chain_post", "Slag Chain Post", "slag_iron", "fence", "polished"),
    ("ember_basin", "Ember Basin", "smoke_clay", "lantern", "glowing"),
    ("furnace_spark_lantern", "Furnace Spark Lantern", "furnace_brick", "lantern", "glowing"),
]

CROPS_HEARTHWAKE = [
    ("glassbarley", "Glass Barley"),
    ("tideoats", "Tide Oats"),
    ("cliffcabbage", "Cliff Cabbage"),
    ("saltbeet", "Salt Beet"),
    ("seaglass_pea", "Sea-Glass Pea"),
    ("breakwater_berry", "Breakwater Berry"),
    ("hearth_wheat", "Hearth Wheat"),
    ("dune_millet", "Dune Millet"),
    ("kelp_kale", "Kelp Kale"),
    ("harbor_turnip", "Harbour Turnip"),
    ("brine_onion", "Brine Onion"),
    ("lantern_gourd", "Lantern Gourd"),
]

CROPS_CINDERFALL = [
    ("ash_wheat", "Ash Wheat"),
    ("ember_pepper", "Ember Pepper"),
    ("basalt_bean", "Basalt Bean"),
    ("cinder_onion", "Cinder Onion"),
    ("smoke_pumpkin", "Smoke Pumpkin"),
    ("charcoal_rye", "Charcoal Rye"),
    ("slag_millet", "Slag Millet"),
    ("scorch_turnip", "Scorch Turnip"),
    ("lava_radish", "Lava Radish"),
    ("soot_cabbage", "Soot Cabbage"),
    ("flame_berry", "Flame Berry"),
    ("cinder_barley", "Cinder Barley"),
]

REALM_CONFIGS = {
    "hearthwake_reach": {
        "name": "Hearthwake Reach",
        "prefix": "hw",
        "index": 0,
        "materials": [
            ("soil", "Hearth Soil", (104, 78, 54)),
            ("driftwood", "Driftwood", (140, 118, 92)),
            ("oak", "Oak Timber", (112, 78, 44)),
            ("coast_stone", "Coastal Stone", (124, 110, 90)),
            ("sea_glass", "Sea-Glass", (74, 158, 150)),
            ("basalt", "Fused Basalt", (70, 66, 64)),
            ("copper", "Copper Vein", (176, 110, 64)),
            ("tin", "Tin Vein", (160, 166, 170)),
            ("rope", "Rope Fibre", (158, 132, 92)),
            ("clay", "Clay Tile", (150, 96, 72)),
            ("brick", "Hearth Brick", (150, 82, 60)),
            ("sand", "Salt Sand", (206, 194, 164)),
            ("thatch", "Kelp Thatch", (128, 136, 72)),
            ("dock_iron", "Dock Iron", (92, 100, 108)),
        ],
        "decor": DECOR_HEARTHWAKE,
        "crops": CROPS_HEARTHWAKE,
        "found": FOUND_SPOTS_HEARTHWAKE,
        "shape_names": {sid: name for sid, name in SHAPES},
        "finish_names": {fid: name for fid, name in FINISHES},
        "stations": {
            "raw": ("Hearth Forge", "Forge"),
            "smooth": ("Masonry Bench", "Anvil"),
            "polished": ("Masonry Bench", "Anvil"),
            "carved": ("Carpenter Bench", "CraftingBench"),
            "weathered": ("Hearth Forge", "Forge"),
            "glowing": ("Hearth Forge", "Forge"),
        },
        "dish_kinds": [
            ("porridge", "Porridge"),
            ("stew", "Stew"),
            ("flatbread", "Flatbread"),
            ("pie", "Pie"),
        ],
        "glow": (255, 180, 84),
        "stage_names": ["Seedling", "Sprout", "Growing", "Harvest Ready"],
        "header": "Hearthwake Reach",
    },
    "cinderfall_marches": {
        "name": "Cinderfall Marches",
        "prefix": "cf",
        "index": 1,
        "materials": [
            ("ash_soil", "Ash Soil", (74, 62, 54)),
            ("cinder_wood", "Cinder Wood", (88, 60, 46)),
            ("basalt_stone", "Basalt Stone", (82, 74, 72)),
            ("ember_rock", "Ember Rock", (110, 70, 56)),
            ("slag_iron", "Slag Iron", (120, 112, 110)),
            ("bloodstone", "Bloodstone Vein", (142, 62, 42)),
            ("cinder_glass", "Cinder Glass", (150, 78, 48)),
            ("smoke_clay", "Smoke Clay", (104, 86, 80)),
            ("ash_brick", "Ash Brick", (128, 70, 54)),
            ("coal_sand", "Coal Sand", (58, 52, 52)),
            ("soot_thatch", "Soot Thatch", (78, 64, 46)),
            ("furnace_brick", "Furnace Brick", (150, 86, 58)),
            ("obsidian", "Obsidian", (42, 36, 42)),
            ("ember_crystal", "Ember Crystal", (214, 98, 44)),
        ],
        "decor": DECOR_CINDERFALL,
        "crops": CROPS_CINDERFALL,
        "found": FOUND_SPOTS_CINDERFALL,
        "shape_names": {
            "block": "Ash Block",
            "slab": "Kiln Slab",
            "stairs": "Cinder Steps",
            "wall": "Basalt Wall",
            "pillar": "Smoke Column",
            "arch": "Furnace Arch",
            "fence": "Iron Fence",
            "beam": "Charred Beam",
            "tile": "Slag Tile",
            "roof": "Soot Shingle",
            "grate": "Ember Grate",
            "lantern": "Fire Lantern",
        },
        "finish_names": {
            "raw": "Raw",
            "smooth": "Smoothed",
            "polished": "Glazed",
            "carved": "Scorched",
            "weathered": "Cracked",
            "glowing": "Molten",
        },
        "stations": {
            "raw": ("Cinder Forge", "Forge"),
            "smooth": ("Kiln Bench", "Anvil"),
            "polished": ("Kiln Bench", "Anvil"),
            "carved": ("Charred Bench", "CraftingBench"),
            "weathered": ("Cinder Forge", "Forge"),
            "glowing": ("Cinder Forge", "Forge"),
        },
        "dish_kinds": [
            ("stew", "Stew"),
            ("flatbread", "Flatbread"),
            ("pie", "Pie"),
            ("skillet", "Skillet"),
        ],
        "glow": (255, 100, 40),
        "stage_names": ["Seedling", "Sprout", "Growing", "Harvest Ready"],
        "header": "Cinderfall Marches",
    },
}


def slug(text: str) -> str:
    return "".join(c if c.isalnum() else "_" for c in text.lower()).strip("_")


def clamp(v):
    return max(0, min(255, int(v)))


def hash_seed(text: str) -> int:
    return int.from_bytes(hashlib.sha256(text.encode()).digest()[:8], "big")


def unique_color(realm_id: str, bid: str, base_rgb, index: int):
    h = hashlib.sha256(f"{realm_id}:{bid}".encode()).digest()
    shift = [h[i] - 128 for i in range(3)]
    color = tuple(clamp(base_rgb[i] + shift[i] // 8 + (index % 5) * 3 - 6) for i in range(3))
    step = 0
    while tuple(color) in GLOBAL_COLORS:
        step += 1
        color = tuple(clamp(color[i] + ((step * (i + 1)) % 7) - 3) for i in range(3))
        if step > 500:
            raise RuntimeError(f"could not find unique color for {realm_id}:{bid}")
    GLOBAL_COLORS.add(tuple(color))
    return tuple(color)


def block_entries(realm_id: str, cfg: dict):
    entries = []
    prefix = cfg["prefix"]
    materials = cfg["materials"]
    shapes = [(sid, cfg["shape_names"][sid]) for sid, _ in SHAPES]
    finishes = [(fid, cfg["finish_names"][fid]) for fid, _ in FINISHES]
    idx = 0
    for m_idx, (mat_id, mat_name, mat_rgb) in enumerate(materials):
        for s_idx, (shape_id, shape_name) in enumerate(shapes):
            for f_idx, (fin_id, fin_name) in enumerate(finishes):
                bid = f"{prefix}_{mat_id}_{shape_id}_{fin_id}"
                glows = fin_id == "glowing" or shape_id == "lantern"
                found_idx = (m_idx * 7 + s_idx * 3 + f_idx) % len(cfg["found"])
                station, station_sprite = cfg["stations"][fin_id]
                color = unique_color(realm_id, bid, mat_rgb, idx)
                entries.append(
                    {
                        "id": bid,
                        "name": f"{fin_name} {mat_name} {shape_name}".replace("  ", " "),
                        "material": mat_id,
                        "shape": shape_id,
                        "finish": fin_id,
                        "kind": "grid",
                        "glows": glows,
                        "color": color,
                        "station": station,
                        "station_sprite": station_sprite,
                        "recipe": [
                            {"item": f"common.items.realm_blocks.{realm_id}.raw_{mat_id}", "amount": 2},
                            {"item": f"common.items.realm_blocks.{realm_id}.{fin_id}_binder", "amount": 1},
                        ],
                        "found_in": f"{cfg['name']}: found at {cfg['found'][found_idx]}.",
                    }
                )
                idx += 1
    mat_rgb_by_id = {mid: rgb for mid, _n, rgb in materials}
    for d_idx, (did, dname, mat_id, shape_id, fin_id) in enumerate(cfg["decor"]):
        bid = f"{prefix}_decor_{did}"
        glows = fin_id == "glowing" or shape_id == "lantern"
        station, station_sprite = cfg["stations"][fin_id]
        color = unique_color(realm_id, bid, mat_rgb_by_id[mat_id], idx)
        entries.append(
            {
                "id": bid,
                "name": dname,
                "material": mat_id,
                "shape": shape_id,
                "finish": fin_id,
                "kind": "decor",
                "glows": glows,
                "color": color,
                "station": station,
                "station_sprite": station_sprite,
                "recipe": [
                    {"item": f"common.items.realm_blocks.{realm_id}.raw_{mat_id}", "amount": 3},
                    {"item": f"common.items.realm_blocks.{realm_id}.{fin_id}_binder", "amount": 1},
                ],
                "found_in": f"{cfg['name']}: found at {cfg['found'][d_idx % len(cfg['found'])]}.",
            }
        )
        idx += 1
    return entries


def dish_item_id(realm_id: str, dish_id: str) -> str:
    return f"common.items.realm_crops.{realm_id}.{dish_id}"


def crop_entries(realm_id: str, cfg: dict):
    results = []
    crops = cfg["crops"]
    prefix = cfg["prefix"]
    base_ids = [base for base, _name in crops]
    for idx, (base_cid, cname) in enumerate(crops):
        # Prefix crop ids so they never collide with the legacy survival crops.
        cid = f"{prefix}_{base_cid}"
        seed_name = f"{cname} Seeds"
        stages = [
            {
                "stage": st,
                "name": f"{cname} {cfg['stage_names'][st]}",
                "texture": f"voxygen.texture.realms.{realm_id}.crops.{cid}_stage{st}",
            }
            for st in range(4)
        ]
        dishes = []
        for d_idx, (kind_id, kind_name) in enumerate(cfg["dish_kinds"]):
            other_a = f"{prefix}_{base_ids[(idx + 1 + d_idx) % len(crops)]}"
            other_b = f"{prefix}_{base_ids[(idx + 4 + d_idx) % len(crops)]}"
            ingredients = [
                {"crop": cid, "amount": 2 + (d_idx % 2)},
                {"crop": other_a, "amount": 1},
            ]
            if other_b not in (cid, other_a):
                ingredients.append({"crop": other_b, "amount": 1})
            dish_id = f"{cid}_{kind_id}"
            dishes.append(
                {
                    "id": dish_id,
                    "name": f"{cname} {kind_name}",
                    "item_id": dish_item_id(realm_id, dish_id),
                    "ingredients": ingredients,
                }
            )
        results.append(
            {
                "id": cid,
                "name": cname,
                "seed_id": f"common.items.realm_crops.{realm_id}.{cid}_seed",
                "seed_name": seed_name,
                "harvest_item_id": f"common.items.realm_crops.{realm_id}.{cid}",
                "stage_count": 4,
                "stages": stages,
                "grow_time_secs": 90.0 + idx * 12.0,
                "yield_min": 2,
                "yield_max": 4,
                "dishes": dishes,
            }
        )
    return results


def ingredient_entries(realm_id: str, cfg: dict):
    """Recipe input items (raw stock and finish binders) for one realm."""
    entries = []
    for mat_id, mat_name, _rgb in cfg["materials"]:
        iid = f"common.items.realm_blocks.{realm_id}.raw_{mat_id}"
        entries.append(
            {
                "id": iid,
                "short": f"raw_{mat_id}",
                "name": f"{mat_name} Stock",
                "key": f"realm-{realm_id}-mat-raw_{mat_id}",
                "icon": f"texture.realms.{realm_id}.blocks.{cfg['prefix']}_{mat_id}_block_raw_albedo",
            }
        )
    first_mat = cfg["materials"][0][0]
    for fin_id, fin_name in [(fid, cfg["finish_names"][fid]) for fid, _ in FINISHES]:
        iid = f"common.items.realm_blocks.{realm_id}.{fin_id}_binder"
        entries.append(
            {
                "id": iid,
                "short": f"{fin_id}_binder",
                "name": f"{cfg['name']} {fin_name} Binder",
                "key": f"realm-{realm_id}-mat-{fin_id}_binder",
                "icon": f"texture.realms.{realm_id}.blocks.{cfg['prefix']}_{first_mat}_block_{fin_id}_albedo",
            }
        )
    return entries


def ron_str(text: str) -> str:
    return json.dumps(text)


def tex_spec(realm_id: str, bid: str, map_name: str) -> str:
    return f"voxygen.texture.realms.{realm_id}.blocks.{bid}_{map_name}"


def write_blocks_ron(realm_id: str, cfg: dict, entries):
    lines = [
        "// Generated by scripts/generate_realm_blocks.py. Do not edit by hand.",
        "(",
        f'    realm_id: "{realm_id}",',
        f'    realm_name: "{cfg["name"]}",',
        "    grid: (materials: 14, shapes: 12, finishes: 6),",
        "    blocks: [",
    ]
    for e in entries:
        lines.append("        (")
        lines.append(f"            id: {ron_str(e['id'])},")
        lines.append(f"            name: {ron_str(e['name'])},")
        lines.append(f"            material: {ron_str(e['material'])},")
        lines.append(f"            shape: {ron_str(e['shape'])},")
        lines.append(f"            finish: {ron_str(e['finish'])},")
        lines.append(f"            kind: {ron_str(e['kind'])},")
        lines.append(f"            glows: {'true' if e['glows'] else 'false'},")
        lines.append(f"            color: ({e['color'][0]}, {e['color'][1]}, {e['color'][2]}),")
        lines.append(f"            station: {ron_str(e['station'])},")
        lines.append(f"            station_sprite: {ron_str(e['station_sprite'])},")
        lines.append("            recipe: [")
        for ing in e["recipe"]:
            lines.append(
                f"                (item: {ron_str(ing['item'])}, amount: {ing['amount']}),"
            )
        lines.append("            ],")
        lines.append(f"            found_in: {ron_str(e['found_in'])},")
        lines.append("            textures: (")
        lines.append(f"                albedo: {ron_str(tex_spec(realm_id, e['id'], 'albedo'))},")
        lines.append(f"                normal: {ron_str(tex_spec(realm_id, e['id'], 'normal'))},")
        lines.append(f"                roughness: {ron_str(tex_spec(realm_id, e['id'], 'roughness'))},")
        if e["glows"]:
            lines.append(f"                emission: Some({ron_str(tex_spec(realm_id, e['id'], 'emission'))}),")
        else:
            lines.append("                emission: None,")
        lines.append("                faces: (")
        lines.append(f"                    top: {ron_str(tex_spec(realm_id, e['id'], 'top'))},")
        lines.append(f"                    side: {ron_str(tex_spec(realm_id, e['id'], 'side'))},")
        lines.append(f"                    bottom: {ron_str(tex_spec(realm_id, e['id'], 'bottom'))},")
        lines.append("                ),")
        lines.append("            ),")
        lines.append("        ),")
    lines.append("    ],")
    lines.append(")")
    CONTENT.mkdir(parents=True, exist_ok=True)
    write_lf(CONTENT / f"{realm_id}_blocks.ron", "\n".join(lines) + "\n")


def write_crops_ron(realm_id: str, cfg: dict, crops):
    lines = [
        "// Generated by scripts/generate_realm_blocks.py. Do not edit by hand.",
        "(",
        f'    realm_id: "{realm_id}",',
        f'    realm_name: "{cfg["name"]}",',
        "    crops: [",
    ]
    for c in crops:
        lines.append("        (")
        lines.append(f"            id: {ron_str(c['id'])},")
        lines.append(f"            name: {ron_str(c['name'])},")
        lines.append(f"            seed_id: {ron_str(c['seed_id'])},")
        lines.append(f"            seed_name: {ron_str(c['seed_name'])},")
        lines.append(f"            harvest_item_id: {ron_str(c['harvest_item_id'])},")
        lines.append(f"            stage_count: {c['stage_count']},")
        lines.append("            stages: [")
        for st in c["stages"]:
            lines.append(
                f"                (stage: {st['stage']}, name: {ron_str(st['name'])}, texture: {ron_str(st['texture'])}),"
            )
        lines.append("            ],")
        lines.append(f"            grow_time_secs: {c['grow_time_secs']},")
        lines.append(f"            yield_min: {c['yield_min']},")
        lines.append(f"            yield_max: {c['yield_max']},")
        lines.append("            dishes: [")
        for d in c["dishes"]:
            ings = ", ".join(
                f"(crop: {ron_str(i['crop'])}, amount: {i['amount']})" for i in d["ingredients"]
            )
            lines.append(
                f"                (id: {ron_str(d['id'])}, name: {ron_str(d['name'])}, item_id: {ron_str(d['item_id'])}, ingredients: [{ings}]),"
            )
        lines.append("            ],")
        lines.append("        ),")
    lines.append("    ],")
    lines.append(")")
    CONTENT.mkdir(parents=True, exist_ok=True)
    write_lf(CONTENT / f"{realm_id}_crops.ron", "\n".join(lines) + "\n")


def generate_block_maps(realm_id: str, cfg: dict, entry, index):
    """Produce 32x32 albedo, normal, roughness and optional emission maps."""
    bid = entry["id"]
    rng = random.Random(hash_seed(f"{realm_id}:{bid}"))
    materials = cfg["materials"]
    mat_rgb = next(rgb for mid, _n, rgb in materials if mid == entry["material"])
    mat_idx = next(i for i, (mid, _n, _r) in enumerate(materials) if mid == entry["material"])
    shape_idx = next(i for i, (sid, _n) in enumerate(SHAPES) if sid == entry["shape"])
    finish_idx = next(i for i, (fid, _n) in enumerate(FINISHES) if fid == entry["finish"])
    if entry["kind"] == "decor":
        shift = hash_seed(bid) % 31 - 15
        mat_rgb = tuple(clamp(c + shift + (index % 7) * 3 - 9) for c in mat_rgb)
        shape_idx = (shape_idx + index) % len(SHAPES)
        finish_idx = (finish_idx + 1) % len(FINISHES)

    size = SIZE
    height = [[0.0] * size for _ in range(size)]
    albedo = Image.new("RGB", (size, size))
    normal = Image.new("RGB", (size, size))
    rough = Image.new("RGB", (size, size))
    emission = Image.new("RGB", (size, size)) if entry["glows"] else None
    a_px, n_px, r_px = albedo.load(), normal.load(), rough.load()
    e_px = emission.load() if emission else None
    glow_rgb = cfg["glow"]

    for y in range(size):
        for x in range(size):
            n1 = rng.random()
            n2 = rng.random()
            grain = (n1 - 0.5) * 28.0
            h = 0.0
            pattern_light = 0.0
            if shape_idx == 0:
                course = y // 8
                mortar = 1.0 if y % 8 == 0 or (x + (course % 2) * 8) % 16 == 0 else 0.0
                h = 0.65 - mortar * 0.45 + n1 * 0.12
                pattern_light = -mortar * 0.35
            elif shape_idx == 1:
                band = 0.5 + 0.5 * math.sin(y * 0.8)
                h = 0.45 + band * 0.25 + n1 * 0.08
                pattern_light = band * 0.2 - 0.1
            elif shape_idx == 2:
                step = ((x + y) // 8) % 2
                h = 0.35 + step * 0.45 + n1 * 0.08
                pattern_light = step * 0.28 - 0.14
            elif shape_idx == 3:
                bx = x % 16
                by = y % 8
                mortar = 1.0 if bx == 0 or by == 0 else 0.0
                h = 0.7 - mortar * 0.55 + n1 * 0.1
                pattern_light = -mortar * 0.4
            elif shape_idx == 4:
                flute = 0.5 + 0.5 * math.sin(x * 1.1)
                h = 0.4 + flute * 0.35 + n1 * 0.08
                pattern_light = flute * 0.22 - 0.11
            elif shape_idx == 5:
                d = math.hypot(x - 16, y - 22)
                rib = 0.5 + 0.5 * math.cos(d * 0.7)
                h = 0.35 + rib * 0.45 + n1 * 0.08
                pattern_light = rib * 0.25 - 0.12
            elif shape_idx == 6:
                gap = 1.0 if (x % 6) in (0, 5) else 0.0
                h = 0.7 - gap * 0.6 + n1 * 0.08
                pattern_light = -gap * 0.45
            elif shape_idx == 7:
                grain_line = 0.5 + 0.5 * math.sin(y * 0.55 + x * 0.12)
                h = 0.45 + grain_line * 0.3 + n1 * 0.08
                pattern_light = grain_line * 0.2 - 0.1
            elif shape_idx == 8:
                tile = ((x // 16) + (y // 16)) % 2
                seam = 1.0 if x % 16 == 0 or y % 16 == 0 else 0.0
                h = 0.65 - seam * 0.5 + n1 * 0.08
                pattern_light = tile * 0.24 - seam * 0.3
            elif shape_idx == 9:
                shingle = 0.5 + 0.5 * math.sin((x / 8.0) * math.pi) * (1.0 - (y % 8) / 12.0)
                h = 0.35 + shingle * 0.45 + n1 * 0.08
                pattern_light = shingle * 0.24 - 0.12
            elif shape_idx == 10:
                hole = 1.0 if (x % 8 in (2, 3, 4)) and (y % 8 in (2, 3, 4)) else 0.0
                h = 0.75 - hole * 0.7 + n1 * 0.06
                pattern_light = -hole * 0.5
            else:
                d = math.hypot(x - 16, y - 16) / 22.0
                core = max(0.0, 1.0 - d)
                h = 0.3 + core * 0.55 + n1 * 0.08
                pattern_light = core * 0.35 - 0.1

            if finish_idx == 0:
                h += (n2 - 0.5) * 0.16
                grain *= 1.25
            elif finish_idx == 1:
                h = 0.5 + (h - 0.5) * 0.72 + (n2 - 0.5) * 0.04
                grain *= 0.55
            elif finish_idx == 2:
                h = 0.55 + (h - 0.5) * 0.5 + (n2 - 0.5) * 0.03
                grain *= 0.4
                pattern_light += 0.12 * math.sin((x + y) * 0.35)
            elif finish_idx == 3:
                carve = 1.0 if ((x // 4 + y // 4) % 2 == 0 and abs(x - y) < 4) else 0.0
                h += carve * 0.18
                pattern_light += carve * 0.16 - 0.08
                grain *= 0.8
            elif finish_idx == 4:
                crack = 1.0 if n2 > 0.94 else 0.0
                h -= crack * 0.35 + (n2 - 0.5) * 0.12
                pattern_light -= crack * 0.35
                grain *= 1.4
            else:
                vein = 0.5 + 0.5 * math.sin((x + y) * 0.45 + n1 * 2.0)
                vein = max(0.0, vein - 0.55) * 2.2
                h = 0.4 + (h - 0.4) * 0.6 + vein * 0.3
                pattern_light += vein * 0.3

            height[y][x] = h
            mat_var = 1.0 + (mat_idx - 6.5) * 0.012 + (n1 - 0.5) * 0.08
            fin_tint = [1.0, 0.98, 1.04, 0.94, 0.88, 1.08][finish_idx]
            light = 1.0 + pattern_light + grain / 255.0
            r = clamp(mat_rgb[0] * mat_var * fin_tint * light)
            g = clamp(mat_rgb[1] * mat_var * fin_tint * light)
            b = clamp(mat_rgb[2] * mat_var * fin_tint * light)
            if entry["kind"] == "decor":
                r = clamp(r * (1.0 + 0.05 * math.sin(index * 0.7)))
                g = clamp(g * (1.0 + 0.04 * math.cos(index * 0.5)))
                b = clamp(b * (1.0 + 0.03 * math.sin(index * 0.3 + 1.0)))
            if finish_idx == 2:
                r = clamp(r + 16 * n2)
                g = clamp(g + 16 * n2)
                b = clamp(b + 18 * n2)
            if entry["glows"]:
                glow_amount = 0.0
                if finish_idx == 5:
                    vein = max(0.0, 0.5 + 0.5 * math.sin((x + y) * 0.45 + n1 * 2.0) - 0.55) * 2.2
                    glow_amount = min(1.0, vein * 1.4)
                if shape_idx == 11:
                    core = max(0.0, 1.0 - math.hypot(x - 16, y - 16) / 18.0)
                    glow_amount = max(glow_amount, min(1.0, core * 1.3))
                glow_amount = min(1.0, glow_amount + 0.12 * n2)
                r = clamp(r + glow_rgb[0] * glow_amount * 0.85)
                g = clamp(g + glow_rgb[1] * glow_amount * 0.85)
                b = clamp(b + glow_rgb[2] * glow_amount * 0.85)
                if e_px:
                    e_px[x, y] = (
                        clamp(glow_rgb[0] * glow_amount),
                        clamp(glow_rgb[1] * glow_amount),
                        clamp(glow_rgb[2] * glow_amount),
                    )
            a_px[x, y] = (r, g, b)

            fin_rough = [210, 150, 70, 170, 230, 110][finish_idx]
            mat_rough = [235, 190, 175, 220, 60, 200, 135, 120, 230, 180, 200, 240, 235, 130][mat_idx]
            rv = (fin_rough + mat_rough) * 0.5 + (n2 - 0.5) * 70 - pattern_light * 30
            if entry["glows"]:
                rv -= 40
            rv = clamp(rv)
            r_px[x, y] = (rv, rv, rv)

    for y in range(size):
        for x in range(size):
            hl = height[y][(x - 1) % size]
            hr = height[y][(x + 1) % size]
            hu = height[(y - 1) % size][x]
            hd = height[(y + 1) % size][x]
            dx = (hr - hl) * 6.0 + (rng.random() - 0.5) * 0.08
            dy = (hd - hu) * 6.0 + (rng.random() - 0.5) * 0.08
            nx, ny, nz = -dx, -dy, 1.0
            length = math.sqrt(nx * nx + ny * ny + nz * nz)
            nx, ny, nz = nx / length, ny / length, nz / length
            n_px[x, y] = (
                clamp((nx * 0.5 + 0.5) * 255),
                clamp((ny * 0.5 + 0.5) * 255),
                clamp((nz * 0.5 + 0.5) * 255),
            )

    return albedo, normal, rough, emission


def face_texture(albedo, realm_id: str, bid: str, face: str):
    """Build one unique 32x32 face image: top, side or bottom."""
    img = albedo.copy()
    px = img.load()
    rng = random.Random(hash_seed(f"{realm_id}:{bid}:face:{face}"))
    for y in range(SIZE):
        for x in range(SIZE):
            r, g, b = px[x, y]
            if face == "top":
                lift = 20 + (6 if (x // 4 + y // 4) % 2 == 0 else -4)
                r, g, b = r + lift, g + lift - 3, b + lift - 8
            elif face == "side":
                seam = -22 if x % 8 == 0 else 0
                band = 8 if (x // 8) % 2 == 0 else -5
                grain = (rng.random() - 0.5) * 16
                r, g, b = r + seam + band + grain, g + seam + band + grain * 0.8, b + seam + band + grain * 0.6
            else:
                shade = -18 - rng.random() * 10
                speck = 12 if rng.random() < 0.08 else 0
                r, g, b = r + shade + speck, g + shade + speck - 2, b + shade + speck - 6
            px[x, y] = (clamp(r), clamp(g), clamp(b))
    # Deterministic 48-bit face signature keeps every face image unique.
    digest = hashlib.sha256(f"{realm_id}:{bid}:face:{face}".encode("utf-8")).digest()
    px[0, 0] = (digest[0], digest[1], digest[2])
    px[1, 0] = (digest[3], digest[4], digest[5])
    px[0, 1] = (digest[6], digest[7], digest[8])
    px[1, 1] = (digest[9], digest[10], digest[11])
    return img


def write_textures(realm_id: str, cfg: dict, entries):
    arc = TEX_REALMS / realm_id / "blocks"
    arc.mkdir(parents=True, exist_ok=True)
    seen_hashes = {k: set() for k in ("albedo", "normal", "roughness", "emission")}
    face_hashes = set()
    base_hashes = set()
    total = 0
    for idx, entry in enumerate(entries):
        albedo, normal, rough, emission = generate_block_maps(realm_id, cfg, entry, idx)
        maps = {"albedo": albedo, "normal": normal, "roughness": rough}
        if emission is not None:
            maps["emission"] = emission
        for map_name, img in maps.items():
            path = arc / f"{entry['id']}_{map_name}.png"
            img.save(path, format="PNG", optimize=True)
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            if digest in seen_hashes[map_name]:
                raise RuntimeError(f"duplicate {map_name} texture for {realm_id}/{entry['id']}")
            seen_hashes[map_name].add(digest)
            base_hashes.add(digest)
            total += 1
        for face in ("top", "side", "bottom"):
            img = face_texture(albedo, realm_id, entry["id"], face)
            path = arc / f"{entry['id']}_{face}.png"
            img.save(path, format="PNG", optimize=True)
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            if digest in face_hashes or digest in base_hashes:
                raise RuntimeError(f"duplicate {face} face texture for {realm_id}/{entry['id']}")
            face_hashes.add(digest)
            total += 1
    return total


def write_crop_textures(realm_id: str, cfg: dict, crops):
    folder = TEX_REALMS / realm_id / "crops"
    folder.mkdir(parents=True, exist_ok=True)
    for stale in folder.glob("*.png"):
        stale.unlink()
    seen = set()
    for c_idx, crop in enumerate(crops):
        for st in range(4):
            key = f"{crop['id']}_stage{st}"
            rng = random.Random(hash_seed(f"{realm_id}:{key}"))
            img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
            px = img.load()
            leaf = (82 + c_idx * 5 % 60, 134 + c_idx * 7 % 60, 62 + c_idx * 3 % 50)
            fruit = (198 + c_idx * 4 % 50, 146 + c_idx * 5 % 60, 74 + c_idx * 6 % 80)
            if cfg["index"] == 1:
                leaf = (122 + c_idx * 3 % 50, 92 + c_idx * 4 % 40, 60 + c_idx * 2 % 30)
                fruit = (220 + c_idx * 2 % 30, 96 + c_idx * 4 % 60, 42 + c_idx * 3 % 30)
            stem_h = 6 + st * 6
            for y in range(SIZE - stem_h, SIZE):
                t = (SIZE - 1 - y) / max(1, stem_h)
                width = int(1 + t * (2 + st))
                for dx in range(-width, width + 1):
                    x = 16 + dx
                    if 0 <= x < SIZE:
                        jitter = int((rng.random() - 0.5) * 24)
                        shade = 0.7 + 0.5 * t + jitter / 200.0
                        px[x, y] = (
                            clamp(leaf[0] * shade),
                            clamp(leaf[1] * shade),
                            clamp(leaf[2] * shade),
                            255,
                        )
            for leaf_i in range(2 + st * 2):
                lx = 16 + (leaf_i % 2 * 2 - 1) * (3 + st * 2)
                ly = SIZE - 8 - st * 5 - (leaf_i // 2) * 3
                for dy in range(-1, 2):
                    for dx in range(-2, 3):
                        x, y = lx + dx, ly + dy
                        if 0 <= x < SIZE and 0 <= y < SIZE:
                            j = int((rng.random() - 0.5) * 30)
                            px[x, y] = (clamp(leaf[0] + j), clamp(leaf[1] + j), clamp(leaf[2] + j), 255)
            if st == 3:
                for fx in (12, 20):
                    for dy in range(-2, 3):
                        for dx in range(-2, 3):
                            if dx * dx + dy * dy <= 4:
                                x, y = fx + dx, SIZE - 16 + dy
                                if 0 <= x < SIZE and 0 <= y < SIZE:
                                    j = int((rng.random() - 0.5) * 30)
                                    px[x, y] = (clamp(fruit[0] + j), clamp(fruit[1] + j), clamp(fruit[2] + j), 255)
            path = folder / f"{key}.png"
            img.save(path, format="PNG", optimize=True)
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            if digest in seen:
                raise RuntimeError(f"duplicate crop texture {realm_id}/{key}")
            seen.add(digest)
    return len(seen)


def write_dish_textures(realm_id: str, cfg: dict, crops):
    folder = TEX_REALMS / realm_id / "dishes"
    folder.mkdir(parents=True, exist_ok=True)
    for stale in folder.glob("*.png"):
        stale.unlink()
    seen = set()
    for c_idx, crop in enumerate(crops):
        for d_idx, dish in enumerate(crop["dishes"]):
            rng = random.Random(hash_seed(f"{realm_id}:{dish['id']}"))
            img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
            px = img.load()
            base = [(150, 110, 74), (128, 86, 56), (182, 142, 92), (204, 160, 96)][d_idx % 4]
            if cfg["index"] == 1:
                base = [(96, 62, 48), (120, 70, 44), (168, 102, 56), (196, 108, 46)][d_idx % 4]
            # Bowl or plate body.
            for y in range(12, 28):
                half = int(10 * math.sin((y - 10) / 18.0 * math.pi))
                for x in range(16 - half, 16 + half + 1):
                    if 0 <= x < SIZE:
                        j = int((rng.random() - 0.5) * 22)
                        px[x, y] = (clamp(base[0] + j), clamp(base[1] + j), clamp(base[2] + j), 255)
            # Food colour topping from the crop.
            top = (80 + c_idx * 17 % 120, 110 + c_idx * 13 % 100, 60 + c_idx * 7 % 80)
            for i in range(18):
                x = 6 + int(rng.random() * 20)
                y = 11 + int(rng.random() * 8)
                if 0 <= x < SIZE and 0 <= y < SIZE:
                    px[x, y] = (clamp(top[0]), clamp(top[1]), clamp(top[2]), 255)
            path = folder / f"{dish['id']}.png"
            img.save(path, format="PNG", optimize=True)
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            if digest in seen:
                raise RuntimeError(f"duplicate dish texture {realm_id}/{dish['id']}")
            seen.add(digest)
    return len(seen)


def write_item_assets(realm_id: str, cfg: dict, entries, crops, ingredients):
    block_dir = ITEMS / "realm_blocks" / realm_id
    crop_dir = ITEMS / "realm_crops" / realm_id
    block_dir.mkdir(parents=True, exist_ok=True)
    crop_dir.mkdir(parents=True, exist_ok=True)
    for stale in crop_dir.glob("*.ron"):
        stale.unlink()
    for stale in block_dir.glob("*.ron"):
        stale.unlink()
    for e in entries:
        kind = "GlowingRealmBlock" if e["glows"] else "RealmBlock"
        r, g, b = e["color"]
        text = (
            "ItemDef(\n"
            f"    legacy_name: {ron_str(e['name'])},\n"
            f"    legacy_description: {ron_str(e['found_in'])},\n"
            "    kind: Block((\n"
            f"        block: (kind: {kind}, data: ({r}, {g}, {b})),\n"
            "        require_replaceable_target: true,\n"
            "    )),\n"
            "    quality: Common,\n"
            "    tags: [],\n"
            ")\n"
        )
        write_lf(block_dir / f"{e['id']}.ron", text)
    for ing in ingredients:
        text = (
            "ItemDef(\n"
            f"    legacy_name: {ron_str(ing['name'])},\n"
            f"    legacy_description: {ron_str('A realm crafting stock used at realm stations.')},\n"
            "    kind: Ingredient(\n"
            '        descriptor: "",\n'
            "    ),\n"
            "    quality: Common,\n"
            "    tags: [],\n"
            ")\n"
        )
        write_lf(block_dir / f"{ing['short']}.ron", text)
    for crop in crops:
        desc = f"A crop grown in {cfg['name']}."
        seed_desc = f"Plant these seeds in a garden bed or farm plot to grow {crop['name']}."
        write_lf(
            crop_dir / f"{crop['id']}_seed.ron",
            "ItemDef(\n"
            f"    legacy_name: {ron_str(crop['seed_name'])},\n"
            f"    legacy_description: {ron_str(seed_desc)},\n"
            "    kind: Ingredient(\n"
            '        descriptor: "",\n'
            "    ),\n"
            "    quality: Common,\n"
            "    tags: [],\n"
            ")\n",
        )
        write_lf(
            crop_dir / f"{crop['id']}.ron",
            "ItemDef(\n"
            f"    legacy_name: {ron_str(crop['name'])},\n"
            f"    legacy_description: {ron_str(desc)},\n"
            "    kind: Ingredient(\n"
            '        descriptor: "",\n'
            "    ),\n"
            "    quality: Common,\n"
            "    tags: [],\n"
            ")\n",
        )
        for dish in crop["dishes"]:
            dish_desc = f"A cooked dish made from {cfg['name']} crops."
            write_lf(
                crop_dir / f"{dish['id']}.ron",
                "ItemDef(\n"
                f"    legacy_name: {ron_str(dish['name'])},\n"
                f"    legacy_description: {ron_str(dish_desc)},\n"
                "    kind: Consumable(\n"
                "        kind: Food,\n"
                "        effects: All([\n"
                "            Buff((\n"
                "                kind: Saturation,\n"
                "                data: (\n"
                "                    strength: 2.5,\n"
                "                    duration: Some(60.0),\n"
                "                ),\n"
                "                cat_ids: [],\n"
                "            )),\n"
                "            Buff((\n"
                "                kind: Regeneration,\n"
                "                data: (\n"
                "                    strength: 1.0,\n"
                "                    duration: Some(45.0),\n"
                "                ),\n"
                "                cat_ids: [],\n"
                "            )),\n"
                "        ]),\n"
                "    ),\n"
                "    quality: Common,\n"
                "    tags: [Food],\n"
                ")\n",
            )


def block_item_id(realm_id: str, block_id: str) -> str:
    return f"common.items.realm_blocks.{realm_id}.{block_id}"


def block_recipe_key(block_id: str) -> str:
    return f"realm_block_{block_id}"


def write_shared_recipes(all_data: dict):
    """Write the block recipe manifest and recipe group for all realms."""
    lines = [
        "// Generated by scripts/generate_realm_blocks.py. Do not edit by hand.",
        "// Block recipes are merged into the recipe book by common/src/recipe.rs.",
        "{",
    ]
    keys = []
    for realm_id, data in all_data.items():
        for e in data["blocks"]:
            key = block_recipe_key(e["id"])
            keys.append(key)
            sprite = e["station_sprite"]
            inputs = ", ".join(
                f'(Item({ron_str(i["item"])}), {i["amount"]}, false)' for i in e["recipe"]
            )
            lines.append(f'    "{key}": (')
            lines.append(f'        output: ("{block_item_id(realm_id, e["id"])}", 1),')
            lines.append(f"        inputs: [{inputs}],")
            lines.append("        era: Stone,")
            lines.append(f"        craft_sprite: Some({sprite}),")
            lines.append("    ),")
    lines.append("}")
    write_lf(RECIPE_FILE, "\n".join(lines) + "\n")

    group_lines = [
        "// Generated by scripts/generate_realm_blocks.py. Do not edit by hand.",
        "ItemDef(",
        '    legacy_name: "",',
        '    legacy_description: "",',
        "    kind: RecipeGroup(",
        "        recipes: [",
    ]
    for key in keys:
        group_lines.append(f'            "{key}",')
    group_lines.extend(["        ],", "    ),", "    quality: Common,", "    tags: [],", ")"])
    RECIPE_GROUP_FILE.parent.mkdir(parents=True, exist_ok=True)
    write_lf(RECIPE_GROUP_FILE, "\n".join(group_lines) + "\n")
    return len(keys)


def ftl_text(realm_id: str, cfg: dict, entries, crops, ingredients) -> str:
    lines = [f"# {cfg['header']} realm block and crop names (English stopgap)", ""]
    if cfg["index"] == 0:
        lines.append("recipe-realm-blocks = Realm Block Recipes")
        lines.append("    .desc = Recipes for the building blocks of every realm.")
        lines.append("")
    for e in entries:
        lines.append(f"realm-{realm_id}-block-{e['id']} = {e['name']}")
        lines.append(f"    .desc = {e['found_in']}")
    lines.append("")
    for ing in ingredients:
        lines.append(f"{ing['key']} = {ing['name']}")
        lines.append("    .desc = A realm crafting stock used at realm stations.")
    lines.append("")
    for c in crops:
        lines.append(f"realm-{realm_id}-crop-{c['id']} = {c['name']}")
        lines.append(f"    .desc = A crop grown in {cfg['name']}.")
        lines.append(f"realm-{realm_id}-seed-{c['id']} = {c['seed_name']}")
        lines.append(
            f"    .desc = Plant these seeds in a garden bed or farm plot to grow {c['name']}."
        )
        for d in c["dishes"]:
            lines.append(f"realm-{realm_id}-dish-{d['id']} = {d['name']}")
            lines.append(f"    .desc = A cooked dish made from {cfg['name']} crops.")
    return "\n".join(lines) + "\n"


def write_locales(realm_id: str, cfg: dict, entries, crops, ingredients):
    text = ftl_text(realm_id, cfg, entries, crops, ingredients)
    locales = sorted(p.name for p in I18N.iterdir() if p.is_dir())
    if len(locales) != 43:
        raise RuntimeError(f"expected 43 locales, found {len(locales)}")
    for locale in locales:
        folder = I18N / locale / "item" / "items"
        folder.mkdir(parents=True, exist_ok=True)
        write_lf(folder / f"realm_{realm_id}.ftl", text)
    return len(locales)


def replace_marker_section(path: Path, section_name: str, body_lines, before_tail=None):
    """Replace a marker section in a shared manifest file.

    The section is always kept inside the item map: for manifests with a
    `fragments` map it is inserted before the map closing brace, else before
    the final closing brace.
    """
    text = path.read_text(encoding="utf-8")
    start_marker = f"    // >>> {section_name}"
    end_marker = f"    // <<< {section_name}"
    block = "\n".join([start_marker, *body_lines, end_marker])
    if start_marker in text and end_marker in text:
        start = text.index(start_marker)
        end = text.index(end_marker) + len(end_marker)
        text = text[:start] + text[end:]
    if "fragments: {" in text:
        frag = text.index("fragments: {")
        close = text.rfind("\n    },", 0, frag)
        if close == -1:
            raise RuntimeError(f"cannot find item map closing brace in {path}")
        insert_at = close + 1
        new_text = text[:insert_at] + block + "\n" + text[insert_at:]
    else:
        pos = text.rfind("}")
        new_text = text[:pos] + block + "\n" + text[pos:]
    write_lf(path, new_text)


def update_i18n_manifest(all_data: dict):
    body = [
        '        Simple("common.items.recipes.realm_blocks"): "recipe-realm-blocks",'
    ]
    for realm_id, data in all_data.items():
        for e in data["blocks"]:
            iid = block_item_id(realm_id, e["id"])
            key = f"realm-{realm_id}-block-{e['id']}"
            body.append(f'        Simple("{iid}"): "{key}",')
        for ing in data["ingredients"]:
            body.append(f'        Simple("{ing["id"]}"): "{ing["key"]}",')
        for c in data["crops"]:
            body.append(
                f'        Simple("{c["seed_id"]}"): "realm-{realm_id}-seed-{c["id"]}",'
            )
            body.append(
                f'        Simple("{c["harvest_item_id"]}"): "realm-{realm_id}-crop-{c["id"]}",'
            )
            for d in c["dishes"]:
                body.append(
                    f'        Simple("{d["item_id"]}"): "realm-{realm_id}-dish-{d["id"]}",'
                )
    replace_marker_section(
        ITEM_I18N_MANIFEST,
        "REALM_BLOCKS_CROPS",
        body,
        before_tail="    // <<< REALM_ART_ITEMS",
    )


def update_image_manifest(all_data: dict):
    body = []
    for realm_id, data in all_data.items():
        for e in data["blocks"]:
            iid = block_item_id(realm_id, e["id"])
            spec = f"texture.realms.{realm_id}.blocks.{e['id']}_albedo"
            body.append(f'    Simple("{iid}"): Png("{spec}"),')
        for ing in data["ingredients"]:
            body.append(f'    Simple("{ing["id"]}"): Png("{ing["icon"]}"),')
        for c in data["crops"]:
            body.append(
                f'    Simple("{c["seed_id"]}"): Png("texture.realms.{realm_id}.crops.{c["id"]}_stage0"),'
            )
            body.append(
                f'    Simple("{c["harvest_item_id"]}"): Png("texture.realms.{realm_id}.crops.{c["id"]}_stage3"),'
            )
            for d in c["dishes"]:
                body.append(
                    f'    Simple("{d["item_id"]}"): Png("texture.realms.{realm_id}.dishes.{d["id"]}"),'
                )
    replace_marker_section(ITEM_IMAGE_MANIFEST, "REALM_BLOCKS_CROPS", body)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument(
        "--realm",
        choices=sorted(REALM_CONFIGS),
        help="Generate one realm. Omit to generate all realms.",
    )
    args = parser.parse_args()
    selected = [args.realm] if args.realm else list(REALM_CONFIGS)

    # Build data for every realm first so shared manifests always stay complete.
    all_data = {}
    for realm_id, cfg in REALM_CONFIGS.items():
        blocks = block_entries(realm_id, cfg)
        crops = crop_entries(realm_id, cfg)
        ingredients = ingredient_entries(realm_id, cfg)
        all_data[realm_id] = {
            "cfg": cfg,
            "blocks": blocks,
            "crops": crops,
            "ingredients": ingredients,
        }

    for realm_id in selected:
        data = all_data[realm_id]
        cfg = data["cfg"]
        grid = sum(1 for e in data["blocks"] if e["kind"] == "grid")
        decor = sum(1 for e in data["blocks"] if e["kind"] == "decor")
        assert grid == 1008 and decor == 40, (realm_id, grid, decor)
        write_blocks_ron(realm_id, cfg, data["blocks"])
        write_crops_ron(realm_id, cfg, data["crops"])
        write_item_assets(
            realm_id, cfg, data["blocks"], data["crops"], data["ingredients"]
        )
        tex_files = write_textures(realm_id, cfg, data["blocks"])
        crop_tex = write_crop_textures(realm_id, cfg, data["crops"])
        dish_tex = write_dish_textures(realm_id, cfg, data["crops"])
        locales = write_locales(
            realm_id, cfg, data["blocks"], data["crops"], data["ingredients"]
        )
        print(
            f"{realm_id}: blocks={len(data['blocks'])} (grid {grid}, decor {decor}) "
            f"crops={len(data['crops'])} dishes={sum(len(c['dishes']) for c in data['crops'])} "
            f"textures={tex_files}+{crop_tex}+{dish_tex} locales={locales}"
        )

    recipe_count = write_shared_recipes(all_data)
    update_i18n_manifest(all_data)
    update_image_manifest(all_data)
    print(f"shared block recipes: {recipe_count}")


if __name__ == "__main__":
    main()
