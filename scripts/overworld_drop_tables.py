#!/usr/bin/env python3
"""Fill the overworld drop tables found by the content audits.

Writes one real loot table for every overworld food item, fish species, plant
stage and breakable block. Existing mob, boss and crop tables are kept.

Run:
    python scripts/overworld_drop_tables.py
"""

from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ITEMS = ROOT / "assets/common/items"
LOOT = ROOT / "assets/common/loot_tables"

EXISTING_BLOCK_DROPS = {
    "grass": "common.items.blocks.grass",
    "dirt": "common.items.blocks.earth",
    "coarse_dirt": "common.items.blocks.earth",
    "mud": "common.items.blocks.earth",
    "clay": "common.items.blocks.earth",
    "sand": "common.items.blocks.sand",
    "sand_desert": "common.items.blocks.sand",
    "gravel": "common.items.crafting_ing.stones",
    "water_edge": "common.items.blocks.sand",
    "moss": "common.items.blocks.grass",
    "path": "common.items.blocks.earth",
    "farmland": "common.items.blocks.farm_plot",
    "crop_soil": "common.items.blocks.farm_plot",
    "snow": "common.items.blocks.snow",
    "snow_packed": "common.items.blocks.snow",
    "ice": "common.items.blocks.ice",
    "stone": "common.items.blocks.stone",
    "stone_dark": "common.items.blocks.stone",
    "stone_cold": "common.items.blocks.stone",
    "stone_warm": "common.items.blocks.stone",
    "stone_deep": "common.items.blocks.stone",
    "weak_rock": "common.items.blocks.stone",
    "glowing_rock": "common.items.blocks.stone",
    "granite": "common.items.blocks.stone",
    "obsidian": "common.items.blocks.stone",
    "cobble": "common.items.blocks.stone",
    "stone_mossy": "common.items.blocks.stone",
    "stone_bricks": "common.items.blocks.stone",
    "bricks": "common.items.blocks.stone",
    "plaster": "common.items.blocks.stone",
    "roof_tiles": "common.items.blocks.stone",
    "thatch": "common.items.blocks.wood",
    "straw": "common.items.blocks.wood",
    "hay": "common.items.blocks.wood",
    "wattle": "common.items.blocks.wood",
    "log_oak": "common.items.log.wood",
    "log_pine": "common.items.log.wood",
    "log_birch": "common.items.log.wood",
    "log_palm": "common.items.log.wood",
    "log_acacia": "common.items.log.wood",
    "log_redwood": "common.items.log.wood",
    "log_frostpine": "common.items.log.wood",
    "log_dead": "common.items.log.wood",
    "planks_oak": "common.items.blocks.wood",
    "planks_dark": "common.items.blocks.wood",
    "planks_light": "common.items.blocks.wood",
    "leaves_oak": "common.items.crafting_ing.twigs",
    "leaves_pine": "common.items.crafting_ing.twigs",
    "leaves_palm": "common.items.crafting_ing.twigs",
    "leaves_cherry": "common.items.crafting_ing.twigs",
    "leaves_autumn": "common.items.crafting_ing.twigs",
    "leaves_frostpine": "common.items.crafting_ing.twigs",
    "leaves_mangrove": "common.items.crafting_ing.twigs",
    "glowing_mushroom": "common.items.overworld_library.mushroom_glowcap",
    "ore_coal": "common.items.mineral.ore.coal",
    "ore_copper": "common.items.mineral.ore.copper",
    "ore_iron": "common.items.mineral.ore.iron",
    "ore_tin": "common.items.mineral.ore.tin",
    "ore_silver": "common.items.mineral.ore.silver",
    "ore_gold": "common.items.mineral.ore.gold",
    "ore_cobalt": "common.items.mineral.ore.cobalt",
    "ore_velorite": "common.items.mineral.ore.velorite",
    "ore_lodestone": "common.items.mineral.ore.lodestone",
    "ore_bloodstone": "common.items.mineral.ore.bloodstone",
    "gem_amethyst": "common.items.mineral.gem.amethyst",
    "gem_ruby": "common.items.mineral.gem.ruby",
    "metal_iron": "common.items.mineral.ingot.iron",
    "metal_gold": "common.items.mineral.ingot.gold",
    "metal_copper": "common.items.mineral.ingot.copper",
    "metal_steel": "common.items.mineral.ingot.steel",
    "glass": "common.items.blocks.sand",
    "wool_white": "common.items.crafting_ing.cloth.wool",
    "wool_red": "common.items.crafting_ing.cloth.wool",
    "wool_blue": "common.items.crafting_ing.cloth.wool",
    "cloth": "common.items.crafting_ing.cloth.cloth_strips",
}


def item_exists(item_id: str) -> bool:
    if not item_id.startswith("common.items."):
        return False
    rel = item_id[len("common.items."):].replace(".", "/")
    return (ITEMS / f"{rel}.ron").is_file()


def table_text(item_id: str, lo: int = 1, hi: int = 1) -> str:
    assert item_exists(item_id), f"drop item does not exist: {item_id}"
    assert 1 <= lo <= hi
    return (
        "[\n"
        "    (1.0, All([\n"
        f'        MultiDrop(Item("{item_id}"), {lo}, {hi}),\n'
        "    ])),\n"
        "]\n"
    )


def write_table(rel: str, text: str) -> None:
    path = LOOT / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def parse_catalog() -> list[tuple[str, str, bool]]:
    text = (ROOT / "assets/common/overworld_library/blocks.ron").read_text(encoding="utf-8")
    blocks = text.split("        (\n")[1:]
    out = []
    for block in blocks:
        bid = re.search(r'\bid: "([^"]+)"', block).group(1)
        existing = "existing: true" in block
        item = re.search(r'item_id: Some\("([^"]+)"\)', block)
        section = re.search(r'section: "([^"]+)"', block).group(1)
        out.append((bid, item.group(1) if item else "", existing, section))
    return out


def main() -> int:
    # Food tables: one per food item, raw foods give 1-2, cooked and dishes 1.
    food_root = ITEMS / "food"
    seen = {}
    for path in sorted(food_root.rglob("*.ron")):
        rel = path.relative_to(food_root).as_posix()
        stem = path.stem
        assert stem not in seen, f"duplicate food table name {stem}: {seen[stem]} and {rel}"
        seen[stem] = rel
        item_id = "common.items.food." + rel[:-4].replace("/", ".")
        raw = not stem.endswith("_cooked") and stem not in {
            "apple_mushroom_curry", "cheese", "blue_cheese", "honeycorn", "milk",
            "cactus_colada", "plainsalad", "tomatosalad", "sunflower_icetea",
            "pumpkin_spice_brew", "apple_stick", "mushroom_stick", "spore_corruption",
        }
        write_table(f"food/{stem}.ron", table_text(item_id, 1, 2 if raw else 1))

    # Fish tables: one per fish species, raw fish 1-2.
    fish_root = ITEMS / "food/fish"
    for path in sorted(fish_root.glob("*.ron")):
        if path.stem.endswith("_cooked"):
            continue
        item_id = f"common.items.food.fish.{path.stem}"
        write_table(f"fish/{path.stem}.ron", table_text(item_id, 1, 2))

    catalog = parse_catalog()
    # Plant stage tables: ripe crops give 1-2, other plant stages give 1.
    plants = 0
    for bid, item_id, existing, section in catalog:
        if section != "plants":
            continue
        assert item_id, f"plant {bid} has no item id"
        lo, hi = (1, 2) if bid.endswith("_ripe") else (1, 1)
        write_table(f"plants/{bid}.ron", table_text(item_id, lo, hi))
        plants += 1

    # Breakable block tables: every catalog block, existing 75 mapped to real items.
    blocks = 0
    for bid, item_id, existing, section in catalog:
        if existing:
            drop = EXISTING_BLOCK_DROPS.get(bid)
            assert drop, f"existing block {bid} has no real drop mapping"
        else:
            drop = item_id
            assert drop, f"block {bid} has no item id"
        write_table(f"blocks/{bid}.ron", table_text(drop, 1, 1))
        blocks += 1

    print(f"wrote {len(seen)} food tables, {plants} plant tables, {blocks} block tables, fish tables")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
