#!/usr/bin/env python3
"""Generate the 12 unique Round 5 small ruin loot tables.

Each ruin gets two unique tomes (all 24 tomes across the 12 ruins, each used
exactly once) plus themed supplies and coins.
"""
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT_DIR = ROOT / "assets/common/loot_tables/ruins"

# ruin id -> (tomes, [(item id, min, max, weight)])
RUINS = {
    "broken_watchpost": (
        ["ruins_of_the_old_kingdom", "ruin_warning"],
        [
            ("common.items.mineral.ingot.iron", 1, 2, 1.0),
            ("common.items.crafting_ing.animal_misc.bone", 1, 2, 1.0),
            ("common.items.utility.coins", 10, 20, 1.0),
        ],
    ),
    "sunken_chapel": (
        ["hearth_and_home", "clinic_ledger"],
        [
            ("common.items.mineral.ingot.bronze", 1, 2, 1.0),
            ("common.items.crafting_ing.animal_misc.feather", 2, 3, 1.0),
            ("common.items.utility.coins", 12, 22, 1.0),
        ],
    ),
    "mossy_shrine": (
        ["fields_and_seasons", "herbalist_recipe"],
        [
            ("common.items.mineral.gem.emerald", 1, 1, 1.0),
            ("common.items.food.apple", 2, 3, 1.0),
            ("common.items.mineral.ingot.copper", 1, 2, 1.0),
        ],
    ),
    "tumbled_arch": (
        ["bridge_engineers", "ruin_survey"],
        [
            ("common.items.mineral.stone.granite", 2, 4, 1.0),
            ("common.items.mineral.ingot.iron", 1, 2, 1.0),
            ("common.items.utility.lockpick.lockpick_copper", 1, 1, 1.0),
        ],
    ),
    "old_mill": (
        ["bakery_order", "millers_receipt"],
        [
            ("common.items.food.cheese", 1, 2, 1.0),
            ("common.items.food.carrot", 2, 3, 1.0),
            ("common.items.utility.coins", 8, 16, 1.0),
        ],
    ),
    "militia_barracks": (
        ["guard_roster", "old_road"],
        [
            ("common.items.mineral.ingot.iron", 1, 2, 1.0),
            ("common.items.utility.lockpick.lockpick_iron", 1, 1, 1.0),
            ("common.items.crafting_ing.animal_misc.bone", 2, 3, 1.0),
        ],
    ),
    "well_court": (
        ["festival_plan", "river_crossing"],
        [
            ("common.items.mineral.ingot.tin", 1, 2, 1.0),
            ("common.items.food.egg", 2, 3, 1.0),
            ("common.items.utility.coins", 5, 10, 1.0),
        ],
    ),
    "signal_tower": (
        ["starfall_cache", "carpenters_tally"],
        [
            ("common.items.mineral.gem.topaz", 1, 1, 1.0),
            ("common.items.utility.firework_red", 1, 1, 1.0),
            ("common.items.mineral.ingot.iron", 1, 2, 1.0),
        ],
    ),
    "hermit_hut": (
        ["library_donation", "travellers_directions"],
        [
            ("common.items.food.blue_cheese", 1, 1, 1.0),
            ("common.items.consumable.potion_minor", 1, 1, 1.0),
            ("common.items.crafting_ing.animal_misc.feather", 2, 3, 1.0),
        ],
    ),
    "bridge_abutment": (
        ["roads_of_the_reach", "tide_and_harbour"],
        [
            ("common.items.mineral.stone.granite", 2, 3, 1.0),
            ("common.items.mineral.ingot.iron", 2, 2, 1.0),
            ("common.items.utility.lockpick.lockpick_iron", 1, 1, 1.0),
        ],
    ),
    "shepherd_wall": (
        ["shepherds_count", "beasts_of_meadow_and_wood"],
        [
            ("common.items.food.egg", 2, 4, 1.0),
            ("common.items.crafting_ing.animal_misc.feather", 1, 2, 1.0),
            ("common.items.crafting_ing.animal_misc.bone", 1, 2, 1.0),
        ],
    ),
    "fallen_gate": (
        ["harbour_tide", "fishermans_almanac"],
        [
            ("common.items.mineral.ingot.steel", 1, 1, 1.0),
            ("common.items.mineral.ingot.iron", 2, 2, 1.0),
            ("common.items.utility.coins", 15, 25, 1.0),
        ],
    ),
}


def table_text(tomes, items):
    lines = ["["]
    drops = []
    for short in tomes:
        drops.append(
            '        MultiDrop(Item("common.items.overworld_tomes.%s"), 1, 1),' % short
        )
    for item_id, lo, hi, weight in items:
        lines.append("    (%.1f, All([" % weight)
        lines.extend(drops)
        drops = []
        lines.append(
            '        MultiDrop(Item("%s"), %d, %d),' % (item_id, lo, hi)
        )
        lines.append("    ])),")
    return "\n".join(lines) + "\n]\n"


def main():
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    seen_tomes = []
    for ruin_id, (tomes, items) in RUINS.items():
        seen_tomes.extend(tomes)
        (OUT_DIR / ("%s.ron" % ruin_id)).write_text(table_text(tomes, items), encoding="utf-8")
    assert len(seen_tomes) == 24, len(seen_tomes)
    assert len(set(seen_tomes)) == 24
    print("wrote %d ruin loot tables with %d unique tomes" % (len(RUINS), len(seen_tomes)))


if __name__ == "__main__":
    main()
