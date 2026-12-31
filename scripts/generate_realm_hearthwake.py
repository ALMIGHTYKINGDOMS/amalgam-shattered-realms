"""Generate Realm 1 (Hearthwake Reach) block set, textures, crops and i18n.

Run from the repository root:
    python scripts/generate_realm_hearthwake.py

Outputs:
  assets/common/realm_content/hearthwake_reach_blocks.ron
  assets/common/realm_content/hearthwake_reach_crops.ron
  assets/voxygen/texture/realms/hearthwake_reach/blocks/<id>_{albedo,normal,roughness,emission}.png
  assets/voxygen/i18n/<locale>/item/items/realm_hearthwake_reach.ftl  (43 locales, English stopgap)

Block set: 14 materials x 12 shapes x 6 finishes = 1008 grid blocks,
plus 40 decor blocks = 1048 block types. Every block has its own unique
32x32 albedo, normal and roughness PNG. Glowing blocks also get an emission PNG.
"""

from __future__ import annotations

import hashlib
import json
import math
import random
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
CONTENT = ROOT / "assets" / "common" / "realm_content"
TEX_REALM = ROOT / "assets" / "voxygen" / "texture" / "realms" / "hearthwake_reach"
TEX_BLOCKS = TEX_REALM / "blocks"
I18N = ROOT / "assets" / "voxygen" / "i18n"

REALM_ID = "hearthwake_reach"
REALM_NAME = "Hearthwake Reach"
SIZE = 32

# Hearthwake Reach palette (from common/src/bosses.rs REALMS + expansion atlas).
PALETTE = {
    "floor": (104, 90, 68),
    "stone": (124, 110, 90),
    "dark": (80, 70, 58),
    "accent": (168, 132, 82),
    "wood": (96, 66, 40),
    "glow": (255, 180, 84),
    "ruin": (96, 94, 80),
    "sea_glass": (74, 158, 150),
    "copper": (176, 110, 64),
    "salt": (214, 204, 176),
    "kelp": (82, 134, 62),
}

MATERIALS = [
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
]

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

FOUND_SPOTS = [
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

STATIONS = {
    "raw": "Hearth Forge",
    "smooth": "Masonry Bench",
    "polished": "Masonry Bench",
    "carved": "Carpenter Bench",
    "weathered": "Hearth Forge",
    "glowing": "Hearth Forge",
}

DECOR = [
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

CROPS = [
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

DISH_KINDS = [
    ("porridge", "Porridge"),
    ("stew", "Stew"),
    ("flatbread", "Flatbread"),
    ("pie", "Pie"),
]

STAGE_NAMES = ["Seedling", "Sprout", "Growing", "Harvest Ready"]


def slug(text: str) -> str:
    return "".join(c if c.isalnum() else "_" for c in text.lower()).strip("_")


def title_material(name: str) -> str:
    return name


def block_entries():
    entries = []
    for m_idx, (mat_id, mat_name, _rgb) in enumerate(MATERIALS):
        for s_idx, (shape_id, shape_name) in enumerate(SHAPES):
            for f_idx, (fin_id, fin_name) in enumerate(FINISHES):
                bid = f"hw_{mat_id}_{shape_id}_{fin_id}"
                glows = fin_id == "glowing" or shape_id == "lantern"
                found_idx = (m_idx * 7 + s_idx * 3 + f_idx) % len(FOUND_SPOTS)
                entries.append(
                    {
                        "id": bid,
                        "name": f"{fin_name} {mat_name} {shape_name}",
                        "material": mat_id,
                        "shape": shape_id,
                        "finish": fin_id,
                        "glows": glows,
                        "station": STATIONS[fin_id],
                        "recipe": [
                            {"item": f"common.items.realm_blocks.{REALM_ID}.raw_{mat_id}", "amount": 2},
                            {"item": f"common.items.realm_blocks.{REALM_ID}.{fin_id}_binder", "amount": 1},
                        ],
                        "found_in": f"{REALM_NAME}: found at {FOUND_SPOTS[found_idx]}.",
                        "kind": "grid",
                    }
                )
    # Decor blocks keep the same fields, with their own material/shape/finish picks.
    for d_idx, (did, dname, mat_id, shape_id, fin_id) in enumerate(DECOR):
        bid = f"hw_decor_{did}"
        glows = fin_id == "glowing" or shape_id == "lantern"
        entries.append(
            {
                "id": bid,
                "name": dname,
                "material": mat_id,
                "shape": shape_id,
                "finish": fin_id,
                "glows": glows,
                "station": STATIONS[fin_id],
                "recipe": [
                    {"item": f"common.items.realm_blocks.{REALM_ID}.raw_{mat_id}", "amount": 3},
                    {"item": f"common.items.realm_blocks.{REALM_ID}.{fin_id}_binder", "amount": 1},
                ],
                "found_in": f"{REALM_NAME}: found at {FOUND_SPOTS[d_idx % len(FOUND_SPOTS)]}.",
                "kind": "decor",
            }
        )
    return entries


def crop_entries():
    results = []
    for idx, (cid, cname) in enumerate(CROPS):
        seed_name = f"{cname} Seeds"
        stages = [
            {
                "stage": st,
                "name": f"{cname} {STAGE_NAMES[st]}",
                "texture": f"voxygen.texture.realms.{REALM_ID}.crops.{cid}_stage{st}",
            }
            for st in range(4)
        ]
        dishes = []
        for d_idx, (kind_id, kind_name) in enumerate(DISH_KINDS):
            other_a = CROPS[(idx + 1 + d_idx) % len(CROPS)][0]
            other_b = CROPS[(idx + 4 + d_idx) % len(CROPS)][0]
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
                    "ingredients": ingredients,
                }
            )
        results.append(
            {
                "id": cid,
                "name": cname,
                "seed_id": f"common.items.realm_crops.{REALM_ID}.{cid}_seed",
                "seed_name": seed_name,
                "harvest_item_id": f"common.items.realm_crops.{REALM_ID}.{cid}",
                "stage_count": 4,
                "stages": stages,
                "grow_time_secs": 90.0 + idx * 12.0,
                "yield_min": 2,
                "yield_max": 4,
                "dishes": dishes,
            }
        )
    return results


def ron_str(text: str) -> str:
    return json.dumps(text)


def tex_spec(bid: str, map_name: str) -> str:
    return f"voxygen.texture.realms.{REALM_ID}.blocks.{bid}_{map_name}"


def write_blocks_ron(entries):
    lines = [
        "// Generated by scripts/generate_realm_hearthwake.py. Do not edit by hand.",
        "(",
        f'    realm_id: "{REALM_ID}",',
        f'    realm_name: "{REALM_NAME}",',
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
        lines.append(f"            station: {ron_str(e['station'])},")
        lines.append("            recipe: [")
        for ing in e["recipe"]:
            lines.append(
                f"                (item: {ron_str(ing['item'])}, amount: {ing['amount']}),"
            )
        lines.append("            ],")
        lines.append(f"            found_in: {ron_str(e['found_in'])},")
        lines.append("            textures: (")
        lines.append(f"                albedo: {ron_str(tex_spec(e['id'], 'albedo'))},")
        lines.append(f"                normal: {ron_str(tex_spec(e['id'], 'normal'))},")
        lines.append(f"                roughness: {ron_str(tex_spec(e['id'], 'roughness'))},")
        if e["glows"]:
            lines.append(f"                emission: Some({ron_str(tex_spec(e['id'], 'emission'))}),")
        else:
            lines.append("                emission: None,")
        lines.append("            ),")
        lines.append("        ),")
    lines.append("    ],")
    lines.append(")")
    CONTENT.mkdir(parents=True, exist_ok=True)
    (CONTENT / f"{REALM_ID}_blocks.ron").write_text("\n".join(lines) + "\n", encoding="utf-8")


def write_crops_ron(crops):
    lines = [
        "// Generated by scripts/generate_realm_hearthwake.py. Do not edit by hand.",
        "(",
        f'    realm_id: "{REALM_ID}",',
        f'    realm_name: "{REALM_NAME}",',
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
                f"                (id: {ron_str(d['id'])}, name: {ron_str(d['name'])}, ingredients: [{ings}]),"
            )
        lines.append("            ],")
        lines.append("        ),")
    lines.append("    ],")
    lines.append(")")
    CONTENT.mkdir(parents=True, exist_ok=True)
    (CONTENT / f"{REALM_ID}_crops.ron").write_text("\n".join(lines) + "\n", encoding="utf-8")


def clamp(v):
    return max(0, min(255, int(v)))


def hash_seed(text: str) -> int:
    return int.from_bytes(hashlib.sha256(text.encode()).digest()[:8], "big")


def generate_block_maps(entry, index):
    """Produce 32x32 albedo, normal, roughness and optional emission maps."""
    bid = entry["id"]
    rng = random.Random(hash_seed(bid))
    mat_rgb = next(rgb for mid, _n, rgb in MATERIALS if mid == entry["material"])
    mat_idx = next(i for i, (mid, _n, _r) in enumerate(MATERIALS) if mid == entry["material"])
    shape_idx = next(i for i, (sid, _n) in enumerate(SHAPES) if sid == entry["shape"])
    finish_idx = next(i for i, (fid, _n) in enumerate(FINISHES) if fid == entry["finish"])
    if entry["kind"] == "decor":
        # Decor blocks get their own palette shift so they differ from the grid.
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
    a_px, n_px, r_px, e_px = albedo.load(), normal.load(), rough.load(), emission.load() if emission else (None, None)
    glow_rgb = PALETTE["glow"]

    for y in range(size):
        for x in range(size):
            # Per-pixel deterministic grain gives each block its own surface.
            n1 = rng.random()
            n2 = rng.random()
            grain = (n1 - 0.5) * 28.0
            # Shape height and pattern.
            h = 0.0
            pattern_light = 0.0
            if shape_idx == 0:  # block: rough masonry courses
                course = y // 8
                mortar = 1.0 if y % 8 == 0 or (x + (course % 2) * 8) % 16 == 0 else 0.0
                h = 0.65 - mortar * 0.45 + n1 * 0.12
                pattern_light = -mortar * 0.35
            elif shape_idx == 1:  # slab: horizontal bands
                band = 0.5 + 0.5 * math.sin(y * 0.8)
                h = 0.45 + band * 0.25 + n1 * 0.08
                pattern_light = band * 0.2 - 0.1
            elif shape_idx == 2:  # stairs: stepped bands
                step = ((x + y) // 8) % 2
                h = 0.35 + step * 0.45 + n1 * 0.08
                pattern_light = step * 0.28 - 0.14
            elif shape_idx == 3:  # wall: brick grid
                bx = x % 16
                by = y % 8
                mortar = 1.0 if bx == 0 or by == 0 else 0.0
                h = 0.7 - mortar * 0.55 + n1 * 0.1
                pattern_light = -mortar * 0.4
            elif shape_idx == 4:  # pillar: vertical flutes
                flute = 0.5 + 0.5 * math.sin(x * 1.1)
                h = 0.4 + flute * 0.35 + n1 * 0.08
                pattern_light = flute * 0.22 - 0.11
            elif shape_idx == 5:  # arch: curved ribs
                d = math.hypot(x - 16, y - 22)
                rib = 0.5 + 0.5 * math.cos(d * 0.7)
                h = 0.35 + rib * 0.45 + n1 * 0.08
                pattern_light = rib * 0.25 - 0.12
            elif shape_idx == 6:  # fence: vertical slats with gaps
                gap = 1.0 if (x % 6) in (0, 5) else 0.0
                h = 0.7 - gap * 0.6 + n1 * 0.08
                pattern_light = -gap * 0.45
            elif shape_idx == 7:  # beam: long grain
                grain_line = 0.5 + 0.5 * math.sin(y * 0.55 + x * 0.12)
                h = 0.45 + grain_line * 0.3 + n1 * 0.08
                pattern_light = grain_line * 0.2 - 0.1
            elif shape_idx == 8:  # floor tile: checker tiles
                tile = ((x // 16) + (y // 16)) % 2
                seam = 1.0 if x % 16 == 0 or y % 16 == 0 else 0.0
                h = 0.65 - seam * 0.5 + n1 * 0.08
                pattern_light = tile * 0.24 - seam * 0.3
            elif shape_idx == 9:  # roof: shingles
                shingle = 0.5 + 0.5 * math.sin((x / 8.0) * math.pi) * (1.0 - (y % 8) / 12.0)
                h = 0.35 + shingle * 0.45 + n1 * 0.08
                pattern_light = shingle * 0.24 - 0.12
            elif shape_idx == 10:  # grate: holes
                hole = 1.0 if (x % 8 in (2, 3, 4)) and (y % 8 in (2, 3, 4)) else 0.0
                h = 0.75 - hole * 0.7 + n1 * 0.06
                pattern_light = -hole * 0.5
            else:  # lantern: glowing core
                d = math.hypot(x - 16, y - 16) / 22.0
                core = max(0.0, 1.0 - d)
                h = 0.3 + core * 0.55 + n1 * 0.08
                pattern_light = core * 0.35 - 0.1

            # Finish changes the surface.
            if finish_idx == 0:  # raw
                h += (n2 - 0.5) * 0.16
                grain *= 1.25
            elif finish_idx == 1:  # smooth
                h = 0.5 + (h - 0.5) * 0.72 + (n2 - 0.5) * 0.04
                grain *= 0.55
            elif finish_idx == 2:  # polished
                h = 0.55 + (h - 0.5) * 0.5 + (n2 - 0.5) * 0.03
                grain *= 0.4
                pattern_light += 0.12 * math.sin((x + y) * 0.35)
            elif finish_idx == 3:  # carved
                carve = 1.0 if ((x // 4 + y // 4) % 2 == 0 and abs(x - y) < 4) else 0.0
                h += carve * 0.18
                pattern_light += carve * 0.16 - 0.08
                grain *= 0.8
            elif finish_idx == 4:  # weathered
                crack = 1.0 if n2 > 0.94 else 0.0
                h -= crack * 0.35 + (n2 - 0.5) * 0.12
                pattern_light -= crack * 0.35
                grain *= 1.4
            else:  # glowing
                vein = 0.5 + 0.5 * math.sin((x + y) * 0.45 + n1 * 2.0)
                vein = max(0.0, vein - 0.55) * 2.2
                h = 0.4 + (h - 0.4) * 0.6 + vein * 0.3
                pattern_light += vein * 0.3

            height[y][x] = h

            # Albedo colour with per-material and per-finish variation.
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
            if finish_idx == 2:  # polished sheen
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

            # Roughness: finish controls gloss, noise adds wear. White = rough.
            fin_rough = [210, 150, 70, 170, 230, 110][finish_idx]
            mat_rough = [235, 190, 175, 220, 60, 200, 135, 120, 230, 180, 200, 240, 235, 130][mat_idx]
            rv = (fin_rough + mat_rough) * 0.5 + (n2 - 0.5) * 70 - pattern_light * 30
            if entry["glows"]:
                rv -= 40
            rv = clamp(rv)
            r_px[x, y] = (rv, rv, rv)

    # Normal map from the height field (Sobel-like central differences).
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


def write_crop_textures(crops):
    """One unique 32x32 growth-stage PNG per crop stage (12 crops x 4 stages)."""
    folder = TEX_REALM / "crops"
    folder.mkdir(parents=True, exist_ok=True)
    seen = set()
    for c_idx, crop in enumerate(crops):
        for st in range(4):
            key = f"{crop['id']}_stage{st}"
            rng = random.Random(hash_seed(key))
            img = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
            px = img.load()
            leaf = (82 + c_idx * 5 % 60, 134 + c_idx * 7 % 60, 62 + c_idx * 3 % 50)
            fruit = (198 + c_idx * 4 % 50, 146 + c_idx * 5 % 60, 74 + c_idx * 6 % 80)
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
            # Leaves and fruit grow with the stage.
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
                raise RuntimeError(f"duplicate crop texture {key}")
            seen.add(digest)
    return len(seen)


def write_textures(entries):
    TEX_BLOCKS.mkdir(parents=True, exist_ok=True)
    seen_hashes = {k: set() for k in ("albedo", "normal", "roughness", "emission")}
    manifest_meta = []
    for idx, entry in enumerate(entries):
        albedo, normal, rough, emission = generate_block_maps(entry, idx)
        maps = {"albedo": albedo, "normal": normal, "roughness": rough}
        if emission is not None:
            maps["emission"] = emission
        for map_name, img in maps.items():
            path = TEX_BLOCKS / f"{entry['id']}_{map_name}.png"
            # Save explicitly so PNG output is deterministic across runs.
            img.save(path, format="PNG", optimize=True)
            digest = hashlib.sha256(path.read_bytes()).hexdigest()
            if digest in seen_hashes[map_name]:
                raise RuntimeError(f"duplicate {map_name} texture for {entry['id']}")
            seen_hashes[map_name].add(digest)
        manifest_meta.append(
            {"id": entry["id"], "maps": sorted(maps.keys()), "bytes": sum(
                (TEX_BLOCKS / f"{entry['id']}_{m}.png").stat().st_size for m in maps
            )}
        )
    return manifest_meta


def i18n_lines(entries, crops):
    lines = ["# Hearthwake Reach realm block and crop names (English stopgap)", ""]
    for e in entries:
        lines.append(f"realm-{REALM_ID}-block-{e['id']} = {e['name']}")
    lines.append("")
    for c in crops:
        lines.append(f"realm-{REALM_ID}-crop-{c['id']} = {c['name']}")
        lines.append(f"realm-{REALM_ID}-seed-{c['id']} = {c['seed_name']}")
        for d in c["dishes"]:
            lines.append(f"realm-{REALM_ID}-dish-{d['id']} = {d['name']}")
    return "\n".join(lines) + "\n"


def write_locales(entries, crops):
    text = i18n_lines(entries, crops)
    locales = sorted(p.name for p in I18N.iterdir() if p.is_dir())
    if len(locales) != 43:
        raise RuntimeError(f"expected 43 locales, found {len(locales)}")
    for locale in locales:
        folder = I18N / locale / "item" / "items"
        folder.mkdir(parents=True, exist_ok=True)
        (folder / f"realm_{REALM_ID}.ftl").write_text(text, encoding="utf-8")
    return locales


def main():
    entries = block_entries()
    crops = crop_entries()
    grid = sum(1 for e in entries if e["kind"] == "grid")
    decor = sum(1 for e in entries if e["kind"] == "decor")
    assert grid == 1008 and decor == 40, (grid, decor)
    write_blocks_ron(entries)
    write_crops_ron(crops)
    meta = write_textures(entries)
    crop_tex = write_crop_textures(crops)
    locales = write_locales(entries, crops)
    total_bytes = sum(m["bytes"] for m in meta)
    print(f"blocks: {len(entries)} (grid {grid}, decor {decor})")
    print(f"crops: {len(crops)} with {sum(len(c['dishes']) for c in crops)} dishes")
    print(f"texture files: {sum(len(m['maps']) for m in meta)} in {TEX_BLOCKS} (+{crop_tex} crop stage textures)")
    print(f"texture bytes: {total_bytes}")
    print(f"locales written: {len(locales)}")


if __name__ == "__main__":
    main()
