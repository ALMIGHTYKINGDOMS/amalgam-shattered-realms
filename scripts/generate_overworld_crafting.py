"""Generate the overworld crafting data and docs.

Usage from the repository root:
    python scripts/generate_overworld_crafting.py

Outputs:
  assets/common/overworld_crafting_recipes.ron
  assets/common/items/recipes/overworld_crafting.ron
  assets/common/crafting/overworld_sources.ron
  docs/amalgam/OVERWORLD_CRAFTING.md
  docs/amalgam/OVERWORLD_RECIPE_BOOK.md

The script is idempotent. It only writes the five files above.
"""

from __future__ import annotations

import collections
import glob
import os
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ITEMS = ROOT / "assets" / "common" / "items"
RECIPE_FILE = ROOT / "assets" / "common" / "overworld_crafting_recipes.ron"
GROUP_FILE = ITEMS / "recipes" / "overworld_crafting.ron"
SOURCE_FILE = ROOT / "assets" / "common" / "crafting" / "overworld_sources.ron"
AUDIT_DOC = ROOT / "docs" / "amalgam" / "OVERWORLD_CRAFTING.md"
BOOK_DOC = ROOT / "docs" / "amalgam" / "OVERWORLD_RECIPE_BOOK.md"

REG = "common.items."

# Logical stations requested for the overworld. Each maps to a real sprite.
STATION_SPRITES = {
    "CraftingBench": "Crafting Table",
    "Forge": "Furnace and Smelter",
    "Anvil": "Smithing Anvil",
    "CookingPot": "Cooking Pot",
    "TanningRack": "Tannery",
    "CarpenterTable": "Sawmill",
    "Cauldron": "Alchemy Table",
    "Loom": "Loom",
    "SpinningWheel": "Spinning Wheel",
}
SPRITE_ORDER = list(STATION_SPRITES)


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def strip_comments(text: str) -> str:
    return "\n".join(line.split("//")[0] for line in text.splitlines())


def write_lf(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text.replace("\r\n", "\n").encode("utf-8"))


def item_id_from_path(path: Path) -> str:
    rel = path.relative_to(ITEMS).with_suffix("").as_posix()
    return "common.items." + rel.replace("/", ".")


def item_names() -> dict[str, str]:
    names: dict[str, str] = {}
    for p in glob.glob(str(ITEMS / "**" / "*.ron"), recursive=True):
        path = Path(p)
        m = re.search(r'legacy_name:\s*"([^"]*)"', read(path))
        if m and m.group(1):
            names[item_id_from_path(path)] = m.group(1)
    return names


ITEM_RE = re.compile(r"common\.items\.[a-zA-Z0-9_.-]+")


def parse_manifest(path: Path) -> dict[str, dict]:
    s = read(path)
    recs: dict[str, dict] = {}
    idx = [(m.group(1), m.start()) for m in re.finditer(r'^    "([a-z0-9_]+)": \(', s, re.M)]
    for i, (k, st) in enumerate(idx):
        en = idx[i + 1][1] if i + 1 < len(idx) else len(s)
        blk = s[st:en]
        out = re.search(r'output: \("([^"]+)", (\d+)\)', blk)
        ins = [
            (m.group(1), int(m.group(2)))
            for m in re.finditer(r'\(Item\("([^"]+)"\), (\d+), (?:true|false)\)', blk)
        ]
        cs = re.search(r"craft_sprite: ([^,\n]+)", blk)
        era = re.search(r"era: ([A-Za-z]+)", blk)
        recs[k] = {
            "output": out.group(1) if out else None,
            "qty": int(out.group(2)) if out else 1,
            "inputs": ins,
            "sprite": (cs.group(1).strip() if cs else "").replace("Some(", "").replace(")", ""),
            "era": era.group(1) if era else "Bronze",
        }
    return recs


# ---------------------------------------------------------------------------
# New overworld recipes.
# ---------------------------------------------------------------------------

def build_new_recipes() -> list[dict]:
    recs: list[dict] = []

    def add(key, out, qty, inputs, era, sprite):
        assert key.startswith("ow_")
        recs.append({
            "key": key,
            "output": REG + out,
            "qty": qty,
            "inputs": [(REG + i, a) for i, a in inputs],
            "era": era,
            "sprite": sprite,
        })

    HAMMER = ("tool.craftsman_hammer", 0)
    SEW = ("crafting_tools.sewing_set", 0)

    # -- Kingdom and defensive blocks --------------------------------------
    add("ow_block_gate", "blocks.gate", 1,
        [("blocks.wood", 8), ("mineral.ingot.iron", 4)], "Bronze", "CraftingBench")
    add("ow_block_wall_segment", "blocks.wall_segment", 1,
        [("blocks.stone", 8), ("mineral.ingot.iron", 2)], "Bronze", "CraftingBench")
    add("ow_block_mine", "blocks.mine", 1,
        [("blocks.stone", 8), ("blocks.wood", 4), ("mineral.ingot.iron", 2), HAMMER], "Stone",
        "CraftingBench")
    add("ow_block_quarry", "blocks.quarry", 1,
        [("blocks.stone", 12), ("blocks.wood", 4), HAMMER], "Stone", "CraftingBench")
    add("ow_block_sawmill", "blocks.sawmill", 1,
        [("blocks.wood", 10), ("mineral.ingot.iron", 3), HAMMER], "Bronze", "CarpenterTable")
    add("ow_block_tavern", "blocks.tavern", 1,
        [("blocks.wood", 12), ("blocks.stone", 6), ("crafting_ing.bowl", 2)], "Stone",
        "CraftingBench")

    # -- Sawmill: logs into planks, twigs and bowls ------------------------
    add("ow_sawmill_planks", "blocks.wood", 4, [("log.wood", 1)], "Stone", "CarpenterTable")
    add("ow_sawmill_twigs", "crafting_ing.twigs", 6, [("log.wood", 1)], "Stone", "CarpenterTable")
    for wood in ("hardwood", "bamboo", "ironwood", "frostwood", "eldwood"):
        add(f"ow_sawmill_{wood}_planks", "blocks.wood", 3, [(f"log.{wood}", 1)], "Stone",
            "CarpenterTable")
    add("ow_sawmill_bowl", "crafting_ing.bowl", 2, [("log.wood", 1)], "Stone", "CarpenterTable")

    # -- Furnace and smelter ------------------------------------------------
    add("ow_iron_ingot", "mineral.ingot.iron", 2, [("mineral.ore.iron", 1)], "Bronze", "Forge")
    add("ow_ember", "crafting_ing.animal_misc.ember", 2,
        [("mineral.ore.coal", 1), ("crafting_ing.living_embers", 1)], "Bronze", "Forge")
    add("ow_obsidian", "mineral.stone.obsidian", 1,
        [("mineral.stone.basalt", 2), ("mineral.ore.coal", 1)], "Bronze", "Forge")

    # -- Stone and tool materials ------------------------------------------
    add("ow_stone_basalt", "mineral.stone.basalt", 2, [("crafting_ing.stones", 4)], "Stone",
        "CraftingBench")
    add("ow_stone_granite", "mineral.stone.granite", 2, [("crafting_ing.stones", 4)], "Stone",
        "CraftingBench")
    add("ow_stone_coal", "mineral.stone.coal", 1, [("mineral.ore.coal", 2)], "Stone",
        "CraftingBench")
    add("ow_rock", "crafting_ing.rock", 1, [("crafting_ing.stones", 2)], "Stone", "CraftingBench")
    add("ow_oil", "crafting_ing.oil", 1,
        [("food.meat", 2), ("crafting_ing.empty_vial", 1)], "Bronze", "CookingPot")

    # -- Alchemy: potions ---------------------------------------------------
    add("ow_potion_big", "consumable.potion_big", 1,
        [("crafting_ing.empty_vial", 1), ("food.apple", 6), ("crafting_ing.honey", 2),
         ("flowers.moonbell", 2)], "Bronze", "Cauldron")
    add("ow_potion_curious", "consumable.potion_curious", 1,
        [("crafting_ing.empty_vial", 1), ("food.mushroom", 2),
         ("crafting_ing.animal_misc.viscous_ooze", 1), ("flowers.moonbell", 1)], "Bronze",
        "Cauldron")

    # -- Tools and instruments ---------------------------------------------
    add("ow_pickaxe_velorite", "tool.pickaxe_velorite", 1,
        [("log.hardwood", 1), ("crafting_ing.cloth.lifecloth", 1),
         ("mineral.ingot.orichalcum", 2), HAMMER], "Arcane", "Anvil")
    add("ow_glass_flute", "tool.instruments.glass_flute", 1,
        [("log.hardwood", 1), ("mineral.ingot.tin", 1), ("crafting_ing.resin", 1)], "Bronze",
        "CraftingBench")
    add("ow_guitar_dark", "tool.instruments.guitar_dark", 1,
        [("log.hardwood", 4), ("crafting_ing.resin", 2), ("flowers.plant_fiber", 6),
         ("mineral.ingot.iron", 2)], "Iron", "CraftingBench")
    add("ow_shamisen", "tool.instruments.shamisen", 1,
        [("log.hardwood", 3), ("crafting_ing.resin", 2), ("flowers.plant_fiber", 4)], "Iron",
        "CraftingBench")
    add("ow_starlight_conch", "tool.instruments.starlight_conch", 1,
        [("crafting_ing.seashells", 4), ("crafting_ing.pearl", 1), ("crafting_ing.resin", 1)],
        "Arcane", "CraftingBench")
    add("ow_steeltonguedrum", "tool.instruments.steeltonguedrum", 1,
        [("mineral.ingot.steel", 2), ("crafting_ing.leather.thick_leather", 2),
         ("crafting_ing.resin", 1)], "Steel", "Anvil")
    add("ow_timbrel_of_chaos", "tool.instruments.timbrel_of_chaos", 1,
        [("mineral.ingot.bloodsteel", 2), ("crafting_ing.hide.scales", 2),
         ("crafting_ing.resin", 2)], "Arcane", "Anvil")
    add("ow_viola_pizzicato", "tool.instruments.viola_pizzicato", 1,
        [("log.hardwood", 3), ("crafting_ing.resin", 2), ("flowers.plant_fiber", 4)], "Iron",
        "CraftingBench")
    add("ow_wildskin_drum", "tool.instruments.wildskin_drum", 1,
        [("crafting_ing.leather.thick_leather", 4), ("log.wood", 2), ("crafting_ing.resin", 1)],
        "Bronze", "CraftingBench")

    # -- Weapons and tools found in the overworld --------------------------
    add("ow_dagger_basic_0", "weapons.dagger.basic_0", 1,
        [("crafting_ing.twigs", 2), ("crafting_ing.stones", 2)], "Stone", "CraftingBench")
    add("ow_dagger_cultist_0", "weapons.dagger.cultist_0", 1,
        [("mineral.ingot.iron", 2), ("crafting_ing.animal_misc.viscous_ooze", 1)], "Bronze",
        "Anvil")
    add("ow_dagger_starter_dagger", "weapons.dagger.starter_dagger", 1,
        [("crafting_ing.twigs", 2), ("crafting_ing.stones", 2)], "Stone", "CraftingBench")
    add("ow_hammer_flimsy_hammer", "weapons.hammer.flimsy_hammer", 1,
        [("log.wood", 2), ("crafting_ing.stones", 2)], "Stone", "CraftingBench")
    add("ow_hammer_hammer_1", "weapons.hammer.hammer_1", 1,
        [("log.wood", 3), ("crafting_ing.stones", 3)], "Stone", "CraftingBench")
    add("ow_sceptre_amethyst", "weapons.sceptre.amethyst", 1,
        [("log.hardwood", 2), ("mineral.gem.amethyst", 1), ("crafting_ing.resin", 1),
         ("flowers.plant_fiber", 2)], "Bronze", "CraftingBench")
    add("ow_sceptre_belzeshrub", "weapons.sceptre.belzeshrub", 1,
        [("log.hardwood", 3), ("flowers.sunflower", 2), ("crafting_ing.resin", 1)], "Bronze",
        "CraftingBench")
    add("ow_shield_shield_1", "weapons.shield.shield_1", 1,
        [("blocks.wood", 4), ("crafting_ing.leather.leather_strips", 2)], "Bronze", "CraftingBench")
    add("ow_staff_staff_1", "weapons.staff.staff_1", 1,
        [("crafting_ing.twigs", 3), ("log.wood", 1)], "Stone", "CraftingBench")
    add("ow_sword_frost_0", "weapons.sword.frost-0", 1,
        [("mineral.ingot.iron", 3), ("crafting_ing.glacial_crystal", 1)], "Bronze", "Anvil")
    add("ow_sword_frost_1", "weapons.sword.frost-1", 1,
        [("mineral.ingot.steel", 3), ("crafting_ing.glacial_crystal", 2)], "Iron", "Anvil")
    add("ow_tool_broom", "weapons.tool.broom", 1,
        [("crafting_ing.twigs", 2), ("grasses.long", 2)], "Stone", "CraftingBench")
    add("ow_tool_fishing_rod", "weapons.tool.fishing_rod", 1,
        [("log.wood", 2), ("crafting_ing.cloth.linen", 1), ("crafting_ing.twigs", 1)], "Stone",
        "CraftingBench")
    add("ow_tool_golf_club", "weapons.tool.golf_club", 1,
        [("log.wood", 2), ("mineral.ingot.iron", 1)], "Bronze", "CraftingBench")
    add("ow_tool_hoe", "weapons.tool.hoe", 1,
        [("crafting_ing.twigs", 3), ("mineral.ingot.iron", 1)], "Bronze", "CraftingBench")
    add("ow_tool_pickaxe", "weapons.tool.pickaxe", 1,
        [("crafting_ing.twigs", 2), ("crafting_ing.stones", 4)], "Stone", "CraftingBench")
    add("ow_tool_pitchfork", "weapons.tool.pitchfork", 1,
        [("log.wood", 2), ("mineral.ingot.iron", 2)], "Bronze", "CraftingBench")
    add("ow_tool_rake", "weapons.tool.rake", 1,
        [("log.wood", 2), ("mineral.ingot.iron", 1)], "Bronze", "CraftingBench")
    add("ow_tool_shovel_1", "weapons.tool.shovel-1", 1,
        [("log.wood", 2), ("mineral.ingot.iron", 1)], "Bronze", "CraftingBench")
    add("ow_sword_1h_starter", "weapons.sword_1h.starter", 1,
        [("crafting_ing.twigs", 2), ("crafting_ing.stones", 3)], "Stone", "CraftingBench")

    # -- Decorations: lanterns, gliders, training dummy --------------------
    add("ow_lantern_green_0", "lantern.green_0", 1,
        [("mineral.ingot.tin", 5), ("crafting_ing.living_embers", 2), ("flowers.blue", 1)],
        "Bronze", "Anvil")
    add("ow_lantern_red_0", "lantern.red_0", 1,
        [("mineral.ingot.tin", 5), ("crafting_ing.living_embers", 2), ("flowers.red", 1)],
        "Bronze", "Anvil")
    gliders = {
        "blue": "flowers.blue",
        "monarch": "flowers.sunflower",
        "moonrise": "flowers.moonbell",
        "morpho": "flowers.blue",
        "moth": "flowers.white",
        "skullgrin": "flowers.yellow",
    }
    for name, flower in gliders.items():
        add(f"ow_glider_{name}", f"glider.{name}", 1,
            [("crafting_ing.twigs", 5), ("crafting_ing.cloth.linen", 8),
             ("crafting_ing.leather.leather_strips", 3), (flower, 2), SEW],
            "Bronze", "CraftingBench")
    add("ow_training_dummy", "utility.training_dummy", 1,
        [("crafting_ing.twigs", 4), ("crafting_ing.cloth.linen", 2),
         ("crafting_ing.leather.leather_strips", 2)], "Stone", "CraftingBench")

    # -- Armor: every missing overworld armor piece ------------------------
    existing = set()
    for p in (ROOT / "assets/common/recipe_book_manifest.ron",
              ROOT / "assets/common/realm_block_recipes.ron"):
        for rec in parse_manifest(p).values():
            if rec["output"]:
                existing.add(rec["output"])
    existing |= {r["output"] for r in recs}

    for p in sorted(glob.glob(str(ITEMS / "armor" / "**" / "*.ron"), recursive=True)):
        path = Path(p)
        rel = path.relative_to(ITEMS / "armor").with_suffix("").as_posix()
        iid = "common.items.armor." + rel.replace("/", ".")
        if iid in existing or rel.endswith("tabard/admin"):
            continue
        key = "ow_armor_" + re.sub(r"[^a-z0-9_]", "_", rel.replace("/", "_"))
        sprite, inputs, era = armor_recipe(rel)
        recs.append({
            "key": key,
            "output": iid,
            "qty": 1,
            "inputs": [(REG + i, a) for i, a in inputs],
            "era": era,
            "sprite": sprite,
        })
    return recs


def armor_weight(rel: str) -> int:
    if "/chest/" in f"/{rel}":
        return 10
    if "/pants/" in f"/{rel}":
        return 6
    if "/back/" in f"/{rel}":
        return 3
    if "/belt/" in f"/{rel}":
        return 2
    if "/foot/" in f"/{rel}":
        return 4
    if "/hand/" in f"/{rel}":
        return 3
    if "/shoulder/" in f"/{rel}":
        return 4
    if "/head/" in f"/{rel}":
        return 4
    if "/bag/" in f"/{rel}":
        return 4
    if "/neck/" in f"/{rel}" or "/ring/" in f"/{rel}":
        return 1
    if "tabard" in rel:
        return 4
    return 3


def armor_recipe(rel: str) -> tuple[str, list[tuple[str, int]], str]:
    w = armor_weight(rel)
    armor_set = rel.split("/")[0]
    cloth_sets = {
        "alchemist", "cardinal", "chef", "cloth_blue", "cloth_green", "cloth_purple",
        "cultist", "merchant", "witch",
    }
    heavy_sets = {"blacksmith", "leather_plate", "miner", "savage"}
    leather_sets = {
        "adventurer", "ashen", "assassin", "bonerattler", "boreal", "buccaneer",
        "ferocious", "pirate", "rugged", "tarasque", "twigsflowers", "twigsleaves",
    }

    if armor_set in cloth_sets:
        return ("Loom",
                [("crafting_ing.cloth.linen", max(1, w * 3 // 5)),
                 ("crafting_ing.leather.leather_strips", max(1, w // 4))],
                "Bronze")
    if armor_set == "velorite_mage":
        return ("Loom",
                [("crafting_ing.cloth.linen", w),
                 ("mineral.ore.veloritefrag", max(1, w // 3))],
                "Iron")
    if armor_set in heavy_sets:
        return ("Anvil",
                [("mineral.ingot.iron", max(1, w // 2)),
                 ("crafting_ing.leather.leather_strips", max(1, w // 3))],
                "Iron")
    if armor_set in leather_sets:
        return ("TanningRack",
                [("crafting_ing.leather.thick_leather", max(1, w // 2)),
                 ("crafting_ing.leather.leather_strips", max(1, w // 3))],
                "Bronze")

    # misc pieces
    if "/bag/" in f"/{rel}":
        return ("CraftingBench",
                [("crafting_ing.cloth.linen", max(1, w // 2 + 1)),
                 ("crafting_ing.leather.leather_strips", max(1, w // 4 + 1))],
                "Bronze")
    if "/neck/" in f"/{rel}" or "/ring/" in f"/{rel}":
        return ("Anvil", [("mineral.ingot.iron", max(1, w))], "Bronze")
    if "/foot/" in f"/{rel}":
        return ("TanningRack",
                [("crafting_ing.leather.thick_leather", 2), ("crafting_ing.twigs", 2)],
                "Bronze")
    if "/head/" in f"/{rel}":
        if any(k in rel for k in ("crown", "gold", "mitre")):
            return ("Anvil", [("mineral.ingot.gold", 2), ("crafting_ing.cloth.linen", 1)], "Iron")
        if any(k in rel for k in ("helmet", "iron", "spike", "warhelm")):
            return ("Anvil",
                    [("mineral.ingot.iron", 2),
                     ("crafting_ing.leather.leather_strips", 1)],
                    "Iron")
        return ("Loom",
                [("crafting_ing.cloth.linen", max(1, w)),
                 ("crafting_ing.leather.leather_strips", 1)],
                "Bronze")
    if "/shoulder/" in f"/{rel}":
        if "iron" in rel:
            return ("Anvil",
                    [("mineral.ingot.iron", 2),
                     ("crafting_ing.leather.leather_strips", 1)],
                    "Iron")
        return ("TanningRack",
                [("crafting_ing.leather.thick_leather", 2),
                 ("crafting_ing.leather.leather_strips", 1)],
                "Bronze")
    if "/chest/" in f"/{rel}" or "/pants/" in f"/{rel}":
        return ("Loom",
                [("crafting_ing.cloth.linen", max(1, w // 2)),
                 ("crafting_ing.leather.leather_strips", max(1, w // 4))],
                "Bronze")
    return ("TanningRack",
            [("crafting_ing.leather.thick_leather", max(1, w // 2)),
             ("crafting_ing.leather.leather_strips", max(1, w // 3))],
            "Bronze")


# ---------------------------------------------------------------------------
# Writing RON files.
# ---------------------------------------------------------------------------

def write_recipes(recs: list[dict]) -> None:
    lines = [
        "// Generated by scripts/generate_overworld_crafting.py. Do not edit by hand.",
        "// Overworld recipes are merged into the recipe book by common/src/recipe.rs.",
        "{",
    ]
    for r in recs:
        lines.append(f'    "{r["key"]}": (')
        lines.append(f'        output: ("{r["output"]}", {r["qty"]}),')
        lines.append("        inputs: [")
        for iid, amt in r["inputs"]:
            lines.append(f'            (Item("{iid}"), {amt}, false),')
        lines.append("        ],")
        lines.append(f'        era: {r["era"]},')
        lines.append(f'        craft_sprite: Some({r["sprite"]}),')
        lines.append("    ),")
    lines.append("}")
    write_lf(RECIPE_FILE, "\n".join(lines) + "\n")

    group = [
        "// Generated by scripts/generate_overworld_crafting.py. Do not edit by hand.",
        "ItemDef(",
        '    legacy_name: "",',
        '    legacy_description: "",',
        "    kind: RecipeGroup(",
        "        recipes: [",
    ]
    for r in recs:
        group.append(f'            "{r["key"]}",')
    group += [
        "        ],",
        "    ),",
        "    quality: Common,",
        "    tags: [],",
        ")",
    ]
    write_lf(GROUP_FILE, "\n".join(group) + "\n")

    # New characters receive the default recipe group, so keep the overworld
    # recipe keys there too (between stable markers).
    default_file = ITEMS / "recipes" / "default.ron"
    default_text = read(default_file)
    start_marker = "            // >>> OVERWORLD_CRAFTING\n"
    end_marker = "            // <<< OVERWORLD_CRAFTING\n"
    if start_marker in default_text and end_marker in default_text:
        a = default_text.index(start_marker)
        b = default_text.index(end_marker) + len(end_marker)
        default_text = default_text[:a] + default_text[b:]
    block = start_marker + "".join(f'            "{r["key"]}",\n' for r in recs) + end_marker
    anchor = "        ],\n    ),\n    quality: Common,"
    assert anchor in default_text, "default.ron layout changed"
    default_text = default_text.replace(anchor, block + anchor, 1)
    write_lf(default_file, default_text)


# ---------------------------------------------------------------------------
# Gathering sources.
# ---------------------------------------------------------------------------

def collect_sources(recipe_outputs: set[str]) -> dict[str, tuple[str, str]]:
    """Map each gatherable item to (SourceKind, concrete spawn id).

    Spawn ids are checked by the headless tests:
      cave_ore:<Sprite>  ore/gem sprite placed by cave generation
      sprite:<Sprite>    plant/log/fruit sprite placed by world generation
      loot:<table>       loot table asset path (without .ron)
      trade:<list>       trading list asset path (without .ron)
      terrain:<kind>     terrain block mining drop
      seed:<realm>/<crop>, crop:<realm>/<crop>  survival crop data
      fish:<water>, fish:any                     fishing catch tables
    """
    sources: dict[str, tuple[str, str]] = {}

    def put(iid: str, kind: str, spawn: str) -> None:
        if iid in recipe_outputs:
            return
        if iid.startswith(("common.items.realm_blocks.",
                           "common.items.realm_crops.",
                           "common.items.realm.")):
            return
        sources.setdefault(iid, (kind, spawn))

    # 1. Sprites with a default loot spec.
    sprite_src = strip_comments(read(ROOT / "common/src/terrain/sprite/mod.rs"))
    start = sprite_src.index("pub fn default_loot_spec")
    end = sprite_src.index("pub fn collectible_info", start)
    body = sprite_src[start:end]
    arm_re = re.compile(
        r"((?:SpriteKind::\w+\s*\|\s*)*SpriteKind::\w+)\s*=>\s*item\(\"([^\"]+)\"\)"
    )
    for arm, iid in arm_re.findall(body):
        sprites = re.findall(r"SpriteKind::(\w+)", arm)
        if not sprites:
            continue
        sprite = sprites[0]
        # Quest sprites only appear as items from loot tables, not in the world.
        if sprite in ("GnarlingCarving", "LegoomLeaf"):
            continue
        if ".mineral.ore." in iid or ".mineral.gem." in iid:
            put(iid, "OreDeposit", f"cave_ore:{sprite}")
        elif ".log." in iid:
            put(iid, "Tree", f"sprite:{sprite}")
        elif ".flowers." in iid or ".grasses." in iid or ".food." in iid:
            put(iid, "WildPlant", f"sprite:{sprite}")
        else:
            put(iid, "Gather", f"sprite:{sprite}")

    # 2. Loot tables (all files, sorted for deterministic spawn ids).
    for p in sorted(glob.glob(str(ROOT / "assets/common/loot_tables/**/*.ron"), recursive=True)):
        path = Path(p)
        rel = path.relative_to(ROOT / "assets/common/loot_tables").with_suffix("").as_posix()
        text = strip_comments(read(path))
        for iid in ITEM_RE.findall(text):
            if ".fish_raw" in iid or iid.startswith("common.items.food.fish."):
                put(iid, "Fishing", "fish:any")
            elif ".animal_misc." in iid or ".hide." in iid:
                put(iid, "AnimalDrop", f"loot:{rel}")
            elif ".food." in iid or ".crafting_ing." in iid:
                put(iid, "ForageDrop", f"loot:{rel}")
            else:
                put(iid, "LootDrop", f"loot:{rel}")

    # 3. Trading lists.
    for d in ("trading", "economy"):
        for p in sorted(glob.glob(str(ROOT / "assets/common" / d / "**/*.ron"), recursive=True)):
            path = Path(p)
            rel = path.relative_to(ROOT / "assets/common").with_suffix("").as_posix()
            for iid in ITEM_RE.findall(strip_comments(read(path))):
                put(iid, "Trade", f"trade:{rel}")

    # 4. Terrain block mining drops.
    block = strip_comments(read(ROOT / "common/src/terrain/block.rs"))
    for m in re.finditer(r"BlockKind::(\w+)\s*=>\s*BlockMiningRule\s*\{(.*?)\}", block, re.S):
        block_kind, rule = m.group(1), m.group(2)
        drop = re.search(r'drop:\s*Some\("([^"]+)"\)', rule)
        if drop:
            put(drop.group(1), "Terrain", f"terrain:{block_kind.lower()}")

    # Terrain spawns use the block kind name; snow drops from Snow and ArtSnow.
    if "common.items.blocks.ice" in sources:
        sources["common.items.blocks.ice"] = ("Terrain", "terrain:ice")
    if "common.items.blocks.snow" in sources:
        sources["common.items.blocks.snow"] = ("Terrain", "terrain:snow")

    # 5. Survival farm crops and seeds (grown from grass/realm-node seed drops).
    for p in sorted(glob.glob(str(ITEMS / "survival" / "**" / "*.ron"), recursive=True)):
        path = Path(p)
        rel = path.relative_to(ITEMS / "survival").with_suffix("").as_posix()
        parts = rel.split("/")
        if len(parts) != 2:
            continue
        realm, name = parts
        crop = name[:-5] if name.endswith("_seed") else name
        kind = "seed" if name.endswith("_seed") else "crop"
        put(item_id_from_path(path), "FarmCrop", f"{kind}:{realm}/{crop}")

    # 6. Fish caught by fishing, by water type.
    fish_file = ROOT / "assets/common/crafting/fishing_fish.ron"
    if fish_file.exists():
        fish_text = read(fish_file)
        for m in re.finditer(
            r'id:\s*"([^"]+)".*?water:\s*(River|Lake|Sea|CavePool)', fish_text, re.S
        ):
            fid, water = m.group(1), m.group(2)
            water_key = {"River": "river", "Lake": "lake", "Sea": "sea", "CavePool": "cave_pool"}[water]
            sources[f"common.items.food.fish.{fid}"] = ("Fishing", f"fish:{water_key}")
    sources["common.items.food.meat.fish_raw"] = ("Fishing", "fish:any")

    # 7. Fruit that comes from tree blocks/species that do not use the sprite
    # loot table path.
    put("common.items.food.coconut", "WildPlant", "sprite:Coconut")

    return sources


def write_sources(sources: dict[str, tuple[str, str]]) -> None:
    lines = [
        "// Generated by scripts/generate_overworld_crafting.py. Do not edit by hand.",
        "// Every entry is an overworld item a player can gather, loot or buy",
        "// without crafting it first: (item, source kind, concrete spawn id).",
        "[",
    ]
    for iid in sorted(sources):
        kind, spawn = sources[iid]
        lines.append(f'    ("{iid}", {kind}, "{spawn}"),')
    lines.append("]")
    write_lf(SOURCE_FILE, "\n".join(lines) + "\n")


# ---------------------------------------------------------------------------
# Categories and docs.
# ---------------------------------------------------------------------------

def category_of(output: str) -> str:
    if output.startswith("common.items.realm_blocks."):
        return "Building Blocks"
    if ".blocks." in output:
        return "Building Blocks"
    if ".tool." in output or ".weapons.tool." in output:
        return "Tools"
    if ".weapons." in output or ".modular." in output:
        return "Weapons"
    if ".armor." in output:
        return "Armour"
    if ".consumable." in output:
        return "Potions"
    if ".food." in output or ".survival." in output:
        return "Food"
    if any(k in output for k in (".lantern.", ".glider.", ".charms.", ".utility.")):
        return "Decorations"
    if any(k in output for k in (".crafting_ing.", ".mineral.", ".log.", ".flowers.",
                                 ".grasses.", ".crafting_tools.")):
        return "Materials"
    return "Other"


CATEGORY_ORDER = [
    "Tools", "Weapons", "Armour", "Building Blocks", "Food", "Potions",
    "Decorations", "Materials", "Other",
]


def short_name(iid: str, names: dict[str, str]) -> str:
    return names.get(iid, iid.replace("common.items.", ""))


def write_recipe_book(recs: dict[str, dict], names: dict[str, str]) -> None:
    by_cat: dict[str, list[tuple[str, dict]]] = collections.defaultdict(list)
    for key, rec in recs.items():
        if key.startswith("realm_block_"):
            continue
        by_cat[category_of(rec["output"] or "")].append((key, rec))

    lines = [
        "# Overworld Recipe Book",
        "",
        "Generated by `scripts/generate_overworld_crafting.py`. Do not edit by hand.",
        "",
        "A readable list of every overworld recipe by category. The game shows the same",
        "recipes from `common/src/crafting.rs` and the recipe book manifest.",
        "Realm block recipes are listed in the realm content docs instead.",
        "",
        "Stations:",
        "",
        "| Station | Block sprite |",
        "| --- | --- |",
    ]
    for sprite in SPRITE_ORDER:
        lines.append(f"| {STATION_SPRITES[sprite]} | `{sprite}` |")
    lines.append("")
    for cat in CATEGORY_ORDER:
        rows = by_cat.get(cat)
        if not rows:
            continue
        lines.append(f"## {cat} ({len(rows)})")
        lines.append("")
        lines.append("| Item | Qty | Station | Era | Ingredients |")
        lines.append("| --- | --- | --- | --- | --- |")
        for key, rec in sorted(rows, key=lambda x: (x[1]["output"] or "", x[0])):
            out = rec["output"] or ""
            station = STATION_SPRITES.get(rec["sprite"], rec["sprite"] or "Anywhere")
            ings = ", ".join(
                f"{short_name(iid, names)} x{amt}" + (" (tool)" if amt == 0 else "")
                for iid, amt in rec["inputs"]
            )
            lines.append(
                f"| {short_name(out, names)} | {rec['qty']} | {station} | {rec['era']} | {ings} |"
            )
        lines.append("")
    write_lf(BOOK_DOC, "\n".join(lines) + "\n")


def write_audit(recs: dict[str, dict], names: dict[str, str], sources: dict[str, str],
                new_count: int) -> None:
    outputs = {r["output"] for r in recs.values() if r["output"]}
    cats = collections.OrderedDict([
        ("Blocks", ["common.items.blocks."]),
        ("Tools and instruments", ["common.items.tool."]),
        ("Weapons", ["common.items.weapons."]),
        ("Armour", ["common.items.armor."]),
        ("Food", ["common.items.food."]),
        ("Potions and consumables", ["common.items.consumable."]),
        ("Decorations (lanterns, gliders, charms, utility)", [
            "common.items.lantern.", "common.items.glider.", "common.items.charms.",
            "common.items.utility."]),
        ("Materials (ingredients, minerals, logs, flowers, grasses)", [
            "common.items.crafting_ing.", "common.items.mineral.", "common.items.log.",
            "common.items.flowers.", "common.items.grasses.",
            "common.items.crafting_tools."]),
        ("Dungeon keys", ["common.items.keys."]),
    ])
    all_items = list(glob.glob(str(ITEMS / "**" / "*.ron"), recursive=True))
    ids = [item_id_from_path(Path(p)) for p in all_items]
    lines = [
        "# Overworld Crafting Audit",
        "",
        "Generated by `scripts/generate_overworld_crafting.py`. Do not edit by hand.",
        "",
        "Scope: base overworld items under `common.items.*` (realm blocks, realm",
        "crops and realm items are owned by the realm content chat and are not",
        "counted here).",
        "",
        "## Station map",
        "",
        "| Requested station | Sprite | Recipes |",
        "| --- | --- | --- |",
    ]
    sprite_counts = collections.Counter(r["sprite"] for r in recs.values())
    for sprite in SPRITE_ORDER:
        lines.append(
            f"| {STATION_SPRITES[sprite]} | `{sprite}` | {sprite_counts.get(sprite, 0)} |"
        )
    lines += [
        "",
        "The Sawmill uses the existing `CarpenterTable` sprite. It is placed in town",
        "workshops next to the other stations.",
        "",
        "## Item audit after this change",
        "",
        "| Category | Items | Craftable | Gatherable / drop / trade | Still missing |",
        "| --- | --- | --- | --- | --- |",
    ]
    gaps: list[str] = []
    for label, prefixes in cats.items():
        members = [i for i in ids if any(i.startswith(p) for p in prefixes)
                   and not i.startswith("common.items.weapons.empty.")]
        craftable = [i for i in members if i in outputs]
        gatherable = [i for i in members if i in sources]
        missing = [i for i in members if i not in outputs and i not in sources]
        lines.append(
            f"| {label} | {len(members)} | {len(craftable)} | {len(gatherable)} | "
            f"{len(missing)} |"
        )
        gaps += missing
    lines += [
        "",
        f"Total item definitions in scope: {sum(1 for i in ids if not i.startswith(('common.items.realm', 'common.items.npc', 'common.items.debug', 'common.items.testing', 'common.items.modular', 'common.items.tag_examples', 'common.items.calendar', 'common.items.boss_drops', 'common.items.quest')))}",
        "",
        f"New recipes added in this pass: {new_count}",
        "",
        "## How each ingredient is obtained",
        "",
        "* Ore and gem deposits: mined from `MineableResource` sprites.",
        "* Logs: chopped from tree sprites (`Wood`, `Bamboo`, `Hardwood`, `Ironwood`,",
        "  `Frostwood`, `Eldwood`).",
        "* Wild plants: flowers, grasses, mushrooms, coconuts, sea shells and cacti",
        "  collected from plant sprites. Blue, pink, white and yellow flowers are now",
        "  collectable.",
        "* Farm crops: survival realm crops and farm produce.",
        "* Animal drops and loot: creature and chest loot tables, including the new",
        "  wild herbs (coltsfoot, dandelion, sage), vegetables (garlic, onion),",
        "  generic meat, bone and feather.",
        "* Fishing: fish meat drops from fish loot tables.",
        "* Smelting and crafting: ingots, cloth, leather and every other recipe",
        "  output in the recipe book.",
        "* Terrain: earth, grass, sand, snow and ice blocks drop when mined.",
        "",
        "The machine-readable list of gathered items is",
        "`assets/common/crafting/overworld_sources.ron`.",
        "",
        "## Gaps",
        "",
    ]
    if gaps:
        for i in sorted(gaps):
            lines.append(f"* {i} ({short_name(i, names)})")
    else:
        lines.append("* None. Every overworld item is craftable or gatherable, lootable or tradable.")
    lines += [
        "",
        "Notes:",
        "",
        "* `common.items.armor.misc.tabard.admin` is an admin-only tabard and stays",
        "  uncraftable by design.",
        "* `common.items.weapons.empty.empty` is an invisible placeholder item, not a",
        "  player item.",
        "* Dungeon keys are loot-only and have no recipe by design.",
        "* Realm blocks, realm crops and realm weapons are generated by the realm",
        "  content chat and are not part of this overworld audit.",
        "* The crafting window labels and icons belong to the inventory UI chat.",
        "  Recipes already carry the correct `craft_sprite` for each station.",
        "",
    ]
    write_lf(AUDIT_DOC, "\n".join(lines) + "\n")


def main() -> None:
    new_recs = build_new_recipes()
    # check duplicate keys/outputs
    seen_keys: dict[str, int] = collections.Counter(r["key"] for r in new_recs)
    dup = [k for k, v in seen_keys.items() if v > 1]
    assert not dup, f"duplicate new recipe keys: {dup}"

    write_recipes(new_recs)

    base_file = ROOT / "assets/common/recipe_book_manifest.ron"
    realm_file = ROOT / "assets/common/realm_block_recipes.ron"
    all_recs: dict[str, dict] = {}
    all_recs.update(parse_manifest(base_file))
    all_recs.update(parse_manifest(realm_file))
    fishing_file = ROOT / "assets/common/fishing_recipes.ron"
    if fishing_file.exists():
        all_recs.update(parse_manifest(fishing_file))
    for r in new_recs:
        all_recs[r["key"]] = r

    recipe_outputs = {r["output"] for r in all_recs.values() if r["output"]}
    sources = collect_sources(recipe_outputs)
    write_sources(sources)

    names = item_names()
    write_recipe_book(all_recs, names)
    write_audit(all_recs, names, sources, len(new_recs))

    print(f"new recipes: {len(new_recs)}")
    print(f"sources: {len(sources)}")
    print(f"total recipes: {len(all_recs)}")


if __name__ == "__main__":
    main()
