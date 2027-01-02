"""Generate the 15 overworld fish: data, items, icons, text and cooking recipes.

Usage from the repository root:
    python scripts/generate_fishing.py

Outputs:
  assets/common/crafting/fishing_fish.ron
  assets/common/items/food/fish/*.ron
  assets/common/fishing_recipes.ron
  assets/common/items/recipes/fishing.ron
  assets/voxygen/voxel/item/food/fish/*.vox
  assets/voxygen/i18n/<locale>/item/items/fishing.ftl
  manifest blocks in item_image_manifest.ron, item_i18n_manifest.ron and default.ron

The script is idempotent.
"""

from __future__ import annotations

import hashlib
import re
import struct
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "assets"
ITEMS = ASSETS / "common" / "items" / "food" / "fish"
DATA_FILE = ASSETS / "common" / "crafting" / "fishing_fish.ron"
RECIPE_FILE = ASSETS / "common" / "fishing_recipes.ron"
GROUP_FILE = ASSETS / "common" / "items" / "recipes" / "fishing.ron"
DEFAULT_GROUP = ASSETS / "common" / "items" / "recipes" / "default.ron"
VOXEL = ASSETS / "voxygen" / "voxel" / "item" / "food" / "fish"
IMAGE_MANIFEST = ASSETS / "voxygen" / "item_image_manifest.ron"
I18N_MANIFEST = ASSETS / "common" / "item_i18n_manifest.ron"
I18N = ASSETS / "voxygen" / "i18n"

RAW = "common.items.food.fish."

# id, name, description, water, rarity, raw sat, cooked name, cooked desc, cooked sat, base rgb
FISH = [
    # River
    ("river_minnow", "River Minnow", "A tiny silver fish from fast river water.", "River", "Common", 0.35,
     "Grilled River Minnow", "Small, crisp and sweet.", 2.4, (176, 190, 200)),
    ("river_perch", "River Perch", "A striped perch that hugs the river stones.", "River", "Common", 0.45,
     "Pan-Seared Perch", "Golden skin with white flakes.", 2.9, (150, 168, 96)),
    ("silver_trout", "Silver Trout", "A quick trout with bright silver scales.", "River", "Uncommon", 0.55,
     "Butter-Baked Trout", "Rich and tender.", 3.5, (196, 204, 214)),
    ("river_pike", "River Pike", "A long, sharp-toothed hunter of the river.", "River", "Rare", 0.7,
     "Stuffed River Pike", "A feast fish for a hungry angler.", 4.4, (104, 132, 92)),
    # Lake
    ("lake_roach", "Lake Roach", "A calm-water fish common in quiet lakes.", "Lake", "Common", 0.35,
     "Roasted Lake Roach", "Simple lake food.", 2.3, (158, 154, 118)),
    ("golden_carp", "Golden Carp", "A bright carp said to bring luck.", "Lake", "Uncommon", 0.55,
     "Honey-Glazed Carp", "Sweet glaze over soft flesh.", 3.6, (216, 168, 64)),
    ("mirror_bream", "Mirror Bream", "A deep-bodied bream with mirror-bright sides.", "Lake", "Uncommon", 0.55,
     "Steamed Mirror Bream", "Clean and delicate.", 3.5, (172, 190, 186)),
    ("lake_sturgeon", "Lake Sturgeon", "An ancient armoured fish of deep lakes.", "Lake", "Rare", 0.75,
     "Smoked Sturgeon", "Dense, smoky and rich.", 4.6, (96, 104, 116)),
    # Sea
    ("sea_sprat", "Sea Sprat", "A small schooling fish from coastal water.", "Sea", "Common", 0.3,
     "Salted Sea Sprat", "Salty and crisp.", 2.2, (156, 190, 206)),
    ("blue_mackerel", "Blue Mackerel", "A fast sea fish with dark blue stripes.", "Sea", "Common", 0.5,
     "Grilled Mackerel", "Oily and filling.", 3.0, (74, 126, 156)),
    ("coral_grouper", "Coral Grouper", "A heavy grouper that lives near reefs.", "Sea", "Rare", 0.8,
     "Herb-Baked Grouper", "Firm white meat with herbs.", 4.6, (204, 108, 86)),
    ("storm_marlin", "Storm Marlin", "A huge marlin that leaps through storm waves.", "Sea", "Epic", 0.95,
     "Storm Marlin Steak", "A legendary sea meal.", 5.6, (48, 74, 128)),
    # Cave pool
    ("blind_cavefish", "Blind Cavefish", "A pale fish with no eyes from a dark cave pool.", "CavePool", "Uncommon", 0.5,
     "Cavefish Broth Fish", "Soft pale flesh with a clean taste.", 3.4, (206, 196, 188)),
    ("glow_loach", "Glow Loach", "A loach that glows faint blue in cave water.", "CavePool", "Rare", 0.7,
     "Glow Loach Skewer", "It still glows a little on the plate.", 4.3, (88, 196, 198)),
    ("abyssal_eel", "Abyssal Eel", "A long black eel from the deepest cave pool.", "CavePool", "Epic", 0.9,
     "Abyssal Eel Fillet", "Dark, rich meat for a master angler.", 5.4, (58, 52, 86)),
]

RARITY_QUALITY = {"Common": "Common", "Uncommon": "Moderate", "Rare": "High", "Epic": "Epic"}
WATER_KEY = {"River": "river", "Lake": "lake", "Sea": "sea", "CavePool": "cave_pool"}


def write_lf(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text.replace("\r\n", "\n").encode("utf-8"))


def clamp(v):
    return max(0, min(255, int(v)))


class Vox:
    def __init__(self, sx, sy, sz):
        self.size = (sx, sy, sz)
        self.voxels = {}

    def put(self, x, y, z, rgb):
        sx, sy, sz = self.size
        if 0 <= x < sx and 0 <= y < sy and 0 <= z < sz:
            self.voxels[(x, y, z)] = tuple(clamp(c) for c in rgb)

    def box(self, x0, x1, y0, y1, z0, z1, rgb):
        for z in range(z0, z1):
            for y in range(y0, y1):
                for x in range(x0, x1):
                    self.put(x, y, z, rgb)

    def ellipse(self, cx, cy, cz, rx, ry, rz, rgb, pred=None):
        sx, sy, sz = self.size
        for z in range(max(0, int(cz - rz)), min(sz, int(cz + rz) + 1)):
            for y in range(max(0, int(cy - ry)), min(sy, int(cy + ry) + 1)):
                for x in range(max(0, int(cx - rx)), min(sx, int(cx + rx) + 1)):
                    if ((x - cx) / max(rx, 0.01)) ** 2 + ((y - cy) / max(ry, 0.01)) ** 2 + (
                        (z - cz) / max(rz, 0.01)
                    ) ** 2 <= 1.0:
                        if pred is None or pred(x, y, z):
                            self.put(x, y, z, rgb)

    def save(self, path: Path):
        path.parent.mkdir(parents=True, exist_ok=True)
        colors = sorted(set(self.voxels.values()))
        if len(colors) > 254:
            raise ValueError(f"too many colors in {path}: {len(colors)}")
        index = {c: i + 1 for i, c in enumerate(colors)}
        payload = bytearray()
        for (x, y, z), c in sorted(self.voxels.items()):
            payload.extend((x, y, z, index[c]))
        palette = [(0, 0, 0, 0)] + [c + (255,) for c in colors]
        size = self.size
        with open(path, "wb") as f:
            f.write(b"VOX ")
            f.write(struct.pack("<I", 150))
            f.write(b"MAIN")
            main_chunk = struct.pack("<II", 0, 0)
            f.write(struct.pack("<I", len(main_chunk) + 4 + 12 + len(payload)))
            f.write(main_chunk)
            chunk = bytearray()
            chunk.extend(struct.pack("<I", 4 * len(payload)))
            chunk.extend(struct.pack("<I", 4 * len(palette)))
            chunk.extend(struct.pack("<III", *size))
            chunk.extend(payload)
            f.write(b"SIZE")
            f.write(struct.pack("<II", len(chunk) - 4, 0))
            f.write(chunk)
            f.write(b"XYZI")
            f.write(struct.pack("<II", len(payload) + 4, 0))
            f.write(bytes([len(payload)]))
            f.write(payload)
            f.write(b"RGBA")
            f.write(struct.pack("<II", 4 * len(palette), 0))
            f.write(b"".join(bytes(c) for c in palette))


def fish_icon(fish_id, rgb, cooked=False):
    h = hashlib.md5((fish_id + ("_cooked" if cooked else "")).encode()).digest()
    base = rgb if not cooked else tuple(clamp(c * 0.85 + 40) for c in rgb)
    light = tuple(clamp(c + 38) for c in base)
    dark = tuple(clamp(c - 42) for c in base)
    v = Vox(10, 6, 4)
    length = 8 if fish_id not in ("abyssal_eel",) else 9
    height = 3 if fish_id not in ("lake_sturgeon", "storm_marlin", "coral_grouper") else 4
    v.ellipse(4.5, 3.0, 1.6, length * 0.5, height * 0.5, 1.4, base)
    v.ellipse(4.5, 2.2, 2.3, length * 0.36, height * 0.24, 0.6, light)
    v.ellipse(4.5, 3.9, 1.4, length * 0.4, height * 0.25, 0.6, dark)
    # Tail fin
    tx = 9 if length >= 8 else 8
    v.box(tx - 1, tx, 2, 4, 1, 3, dark)
    # Top fin
    v.box(3, 6, 2, 3, 3, 4, base)
    # Eye
    v.put(2, 2, 2, (20, 20, 20) if fish_id != "blind_cavefish" else light)
    if cooked:
        # Warm grill marks
        for x in (3, 5, 7):
            v.put(x, 2, 3, (120, 70, 30))
    return v


def item_ron(name, desc, quality, saturation):
    return f'''ItemDef(
    legacy_name: "{name}",
    legacy_description: "{desc}",
    kind: Consumable(
        kind: Food,
        effects: One(
            Buff((
                kind: Saturation,
                data: (
                    strength: {saturation},
                    duration: Some(12.0),
                ),
                cat_ids: [],
            )),
        ),
    ),
    quality: {quality},
    tags: [Food],
)
'''


def replace_marker_block(path: Path, start: str, end: str, body: str, anchor: str | None = None) -> None:
    text = path.read_text(encoding="utf-8")
    if start in text and end in text:
        a = text.index(start)
        b = text.index(end) + len(end)
        text = text[:a] + text[b:]
    block = start + body + end
    if anchor:
        if anchor not in text:
            raise RuntimeError(f"anchor not found in {path}: {anchor!r}")
        text = text.replace(anchor, block + anchor, 1)
    else:
        idx = text.rstrip().rfind("\n}")
        text = text[:idx] + "\n" + block + text[idx:]
    write_lf(path, text)


def main():
    data_lines = [
        "// Generated by scripts/generate_fishing.py. Do not edit by hand.",
        "(",
        "    fish: [",
    ]
    for f in FISH:
        fid, name, desc, water, rarity, raw_sat, cname, cdesc, csat, _rgb = f
        data_lines.append(
            f'        (id: "{fid}", name: "{name}", description: "{desc}", water: {water}, '
            f'rarity: {rarity}, raw_saturation: {raw_sat}, cooked_name: "{cname}", '
            f'cooked_description: "{cdesc}", cooked_saturation: {csat}),'
        )
    data_lines += ["    ],", ")", ""]
    write_lf(DATA_FILE, "\n".join(data_lines))

    # Remove old generated item files then write all.
    ITEMS.mkdir(parents=True, exist_ok=True)
    for old in ITEMS.glob("*.ron"):
        old.unlink()
    recipe_lines = [
        "// Generated by scripts/generate_fishing.py. Do not edit by hand.",
        "// Raw fish cook into their own dish at the cooking pot.",
        "{",
    ]
    image_lines = []
    i18n_lines = []
    ftl_lines = ["# Generated by scripts/generate_fishing.py. Do not edit by hand.", ""]
    for f in FISH:
        fid, name, desc, water, rarity, raw_sat, cname, cdesc, csat, rgb = f
        q = RARITY_QUALITY[rarity]
        write_lf(ITEMS / f"{fid}.ron", item_ron(name, desc, q, raw_sat))
        write_lf(ITEMS / f"{fid}_cooked.ron", item_ron(cname, cdesc, q, csat))
        fish_icon(fid, rgb, False).save(VOXEL / f"{fid}.vox")
        fish_icon(fid, rgb, True).save(VOXEL / f"{fid}_cooked.vox")
        recipe_lines += [
            f'    "fish_cook_{fid}": (',
            f'        output: ("{RAW}{fid}_cooked", 1),',
            "        inputs: [",
            f'            (Item("{RAW}{fid}"), 1, false),',
            "        ],",
            "        era: Stone,",
            "        craft_sprite: Some(CookingPot),",
            "    ),",
        ]
        for suffix, label in (("", fid), ("_cooked", fid + "_cooked")):
            item_id = f"{RAW}{label}"
            image_lines += [
                f'    // Fish: {label}',
                f'    Simple("{item_id}"): VoxTrans(',
                f'        "voxel.item.food.fish.{label}",',
                "        (0.5, 0.5, 0.0), (-50.0, 30.0, 20.0), 0.8,",
                "    ),",
            ]
            i18n_lines.append(f'        Simple("{item_id}"): "fish-{label}",')
        ftl_lines += [
            f"fish-{fid} = {name}",
            f"    .desc = {desc}",
            "",
            f"fish-{fid}_cooked = {cname}",
            f"    .desc = {cdesc}",
            "",
        ]
    recipe_lines += ["}", ""]
    write_lf(RECIPE_FILE, "\n".join(recipe_lines))

    keys = [f"fish_cook_{f[0]}" for f in FISH]
    group = [
        "// Generated by scripts/generate_fishing.py. Do not edit by hand.",
        "ItemDef(",
        '    legacy_name: "",',
        '    legacy_description: "",',
        "    kind: RecipeGroup(",
        "        recipes: [",
    ] + [f'            "{k}",' for k in keys] + [
        "        ],",
        "    ),",
        "    quality: Common,",
        "    tags: [],",
        ")",
        "",
    ]
    write_lf(GROUP_FILE, "\n".join(group))

    image_body = "\n" + "\n".join(image_lines) + "\n    "
    replace_marker_block(IMAGE_MANIFEST, "    // >>> FISHING_ITEMS\n", "    // <<< FISHING_ITEMS\n", image_body)
    i18n_body = "\n" + "\n".join(i18n_lines) + "\n    "
    replace_marker_block(I18N_MANIFEST, "        // >>> FISHING_ITEMS\n", "        // <<< FISHING_ITEMS\n", i18n_body,
                         anchor="\n    },\n    // Templating support")

    # Add keys to the default recipe group between stable markers.
    text = DEFAULT_GROUP.read_text(encoding="utf-8")
    start = "            // >>> FISHING\n"
    end = "            // <<< FISHING\n"
    if start in text and end in text:
        a = text.index(start)
        b = text.index(end) + len(end)
        text = text[:a] + text[b:]
    block = start + "".join(f'            "{k}",\n' for k in keys) + end
    anchor = "        ],\n    ),\n    quality: Common,"
    if anchor not in text:
        raise RuntimeError("default.ron layout changed")
    text = text.replace(anchor, block + anchor, 1)
    write_lf(DEFAULT_GROUP, text)

    # English stopgap text in all locale folders.
    ftl_text = "\n".join(ftl_lines)
    for locale_dir in sorted(p for p in I18N.iterdir() if p.is_dir()):
        write_lf(locale_dir / "item" / "items" / "fishing.ftl", ftl_text)

    print(f"fish: {len(FISH)}, items: {len(FISH) * 2}, cooking recipes: {len(keys)}")


if __name__ == "__main__":
    main()
