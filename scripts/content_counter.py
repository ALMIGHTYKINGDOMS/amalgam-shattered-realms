#!/usr/bin/env python3
"""Count every shipped Amalgam content entry by type and by world.

Prints a per-type table, writes docs/amalgam/CONTENT_COUNT.md, and exits
non-zero with --check when the document is out of date. The whole game total
is the running number; the overworld subtotal is named clearly.

Run:
    python scripts/content_counter.py
    python scripts/content_counter.py --check
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "docs" / "amalgam" / "CONTENT_COUNT.md"
WORLDS = ("overworld", "realm", "ocean", "sky", "other")
WORLD_TITLES = {
    "overworld": "Overworld",
    "realm": "Realm",
    "ocean": "Ocean",
    "sky": "Sky Caves",
    "other": "Other",
}
TYPES = [
    "block faces",
    "items",
    "tools",
    "weapons",
    "armor",
    "food",
    "dishes",
    "seeds",
    "ores",
    "bars",
    "crops",
    "growth stages",
    "trees",
    "plant stages",
    "fish",
    "mobs",
    "bosses",
    "pets",
    "villager models",
    "animation clips",
    "recipes",
    "blueprints",
    "furniture",
    "structures",
    "sounds",
    "ambience",
    "music cues",
    "voice lines",
    "books",
    "quests",
    "ship parts",
]


def read(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""


def classify(rel: str) -> str:
    s = rel.lower().replace("\\", "/")
    parts = s.split("/")
    if any(
        k in s
        for k in (
            "realm",
            "/survival/",
            "hearthwake_reach",
            "cinderfall_marches",
        )
    ):
        return "realm"
    if "hearthwake" in s and ("survival" in s or "realm" in s or "realm_content" in s):
        return "realm"
    if any(k in s for k in ("ocean", "navy", "sea_", "/sea/", "ship_")):
        return "ocean"
    if any(k in s for k in ("sky_cave", "sky_island", "sky_life", "sky_air")):
        return "sky"
    if any(k in parts for k in ("dungeon", "calendar", "cosmetics", "debug", "testing", "tag_examples")):
        return "other"
    return "overworld"


def count_items(table: dict[str, dict[str, int]]) -> None:
    items_root = ROOT / "assets" / "common" / "items"
    for path in sorted(items_root.rglob("*.ron")):
        rel = path.relative_to(items_root).as_posix()
        world = classify("assets/common/items/" + rel)
        stem = path.stem
        text = read(path)
        table["items"][world] += 1
        if rel.startswith("tool/") or rel.startswith("crafting_tools/") or rel.startswith("weapons/tool/"):
            table["tools"][world] += 1
        if rel.startswith("weapons/") and not rel.startswith("weapons/tool/") and not rel.startswith("weapons/empty/"):
            table["weapons"][world] += 1
        if rel.startswith("armor/"):
            table["armor"][world] += 1
        if rel.startswith("food/"):
            if rel.startswith("food/fish/"):
                table["fish"][world] += 1 if not stem.endswith("_cooked") else 0
            elif "ComplexFood" in text:
                table["dishes"][world] += 1
            else:
                table["food"][world] += 1
        if "seed" in stem:
            table["seeds"][world] += 1
        if rel.startswith("mineral/ore/") or "/ores/" in "/" + rel:
            table["ores"][world] += 1
        if rel.startswith("mineral/ingot/") or "/bars/" in "/" + rel:
            table["bars"][world] += 1


def count_blocks(table: dict[str, dict[str, int]]) -> None:
    catalog = read(ROOT / "assets/common/overworld_library/blocks.ron")
    overworld_blocks = len(re.findall(r"\n        \(\n            id: \"", catalog))
    # Every cube block has six face directions: top, bottom, north, south,
    # east and west. The side texture serves the four vertical directions.
    face_directions = 6
    table["block faces"]["overworld"] = overworld_blocks * face_directions
    for path in sorted((ROOT / "assets/common/realm_content").glob("*blocks.ron")):
        n = len(re.findall(r"\n        \(\n            id: \"", read(path)))
        table["block faces"]["realm"] += n * face_directions
    ocean = read(ROOT / "assets/common/ocean/ocean_blocks.ron")
    table["block faces"]["ocean"] += len(re.findall(r"\n    \(\n        id: \"", ocean)) * face_directions
    sky_root = ROOT / "assets/common/sky_caves"
    if sky_root.is_dir():
        for path in sorted(sky_root.rglob("*block*.ron")):
            n = len(re.findall(r"\n        \(\n            id: \"", read(path)))
            table["block faces"]["sky"] += n * face_directions
    # Catalog sections count plant growth forms and furniture blocks.
    sections = re.findall(r'section: "([^"]+)"', catalog)
    families = re.findall(r'family: "([^"]+)"', catalog)
    shapes = re.findall(r'shape: "([^"]+)"', catalog)
    table["plant stages"]["overworld"] = sections.count("plants")
    furniture_families = {"furniture", "bed", "carpet"}
    furniture_shapes = {"bed", "table", "chair", "shelf", "bookshelf", "barrel", "crate", "banner", "sign", "lantern"}
    table["furniture"]["overworld"] = sum(
        1
        for i in range(min(len(families), len(shapes)))
        if families[i] in furniture_families or shapes[i] in furniture_shapes
    )
    # Existing crop varieties and their three growth stages.
    crop_root = ROOT / "assets/common/loot_tables/crops"
    crops = list(crop_root.glob("*.ron")) if crop_root.is_dir() else []
    table["crops"]["overworld"] = len(crops)
    lib_root = items_root("overworld_library")
    stages = [p for p in lib_root.glob("crop_*.ron") if p.stem.endswith(("_seedling", "_growing", "_ripe"))]
    table["growth stages"]["overworld"] = len(stages)


def items_root(sub: str) -> Path:
    return ROOT / "assets" / "common" / "items" / sub


def count_creatures(table: dict[str, dict[str, int]]) -> None:
    mob_art = read(ROOT / "assets/common/overworld_art/mob_art.ron")
    groups = re.findall(r'group: "([^"]+)"', mob_art)
    for group in groups:
        if group in ("wild/aggressive", "wild/peaceful"):
            table["mobs"]["overworld"] += 1
        elif group == "bosses":
            pass  # Counted per boss entity below without double counting.
        elif group == "ocean_life":
            table["mobs"]["ocean"] += 1
        elif group == "ocean_villages":
            table["mobs"]["ocean"] += 1
        elif group == "navy":
            table["mobs"]["ocean"] += 1
        elif group == "sky_caves":
            table["mobs"]["sky"] += 1
        elif group == "ocean_bosses":
            table["bosses"]["ocean"] += 1
        elif group.startswith("realm"):
            table["mobs"]["realm"] += 1
    realm_art = read(ROOT / "assets/common/realm_art/mob_art.ron")
    table["mobs"]["realm"] += len(re.findall(r"\n        id: \"", realm_art))

    # Pets come from entity pet lists and the Round 5 overworld pet pack.
    for path in sorted((ROOT / "assets/common/entity").rglob("*.ron")):
        rel = path.relative_to(ROOT).as_posix()
        text = read(path)
        for m in re.finditer(r"pets:\s*\[(.*?)\]", text, re.S):
            for _ in re.finditer(r'\("common\.entity\.', m.group(1)):
                table["pets"][classify(rel)] += 1
    round5 = ROOT / "assets/common/overworld_content"
    table["pets"]["overworld"] += len(re.findall(r'\bid:\s*"', read(round5 / "pets.ron")))

    # Villager model archetypes are entity village configs.
    village = ROOT / "assets/common/entity/village"
    if village.is_dir():
        for path in village.rglob("*.ron"):
            table["villager models"][classify(path.relative_to(ROOT).as_posix())] += 1

    # Bosses in the overworld entity folders, including realm delve bosses.
    for path in sorted((ROOT / "assets/common/entity/bosses").glob("*.ron")):
        stem = path.stem
        if stem.startswith("hearthwake_delve_"):
            table["bosses"]["realm"] += 1
        elif stem not in ("pirate_king",):
            table["bosses"]["overworld"] += 1
    for path in sorted((ROOT / "assets/common/entity/world/world_bosses").glob("*.ron")):
        if path.is_file():
            table["bosses"]["overworld"] += 1


def count_animations_and_audio(table: dict[str, dict[str, int]]) -> None:
    for path in sorted((ROOT / "assets/common").rglob("*.ron")):
        if "animations" in path.parts:
            rel = path.relative_to(ROOT).as_posix()
            clips = len(re.findall(r'\bclip:\s*"', read(path)))
            table["animation clips"][classify(rel)] += clips

    audio = ROOT / "assets/voxygen/audio"
    for path in sorted(audio.rglob("*.ogg")):
        rel = path.relative_to(audio).as_posix()
        world = classify("assets/voxygen/audio/" + rel)
        if rel.startswith("sfx/"):
            if rel.startswith("sfx/utterance/"):
                table["voice lines"][world] += 1
            else:
                table["sounds"][world] += 1
        elif rel.startswith("ambience/"):
            table["ambience"][world] += 1
        elif rel.startswith("soundtrack/"):
            table["music cues"][world] += 1
        elif rel.endswith(".ogg"):
            table["music cues"][world] += 1


def count_recipes_and_structures(table: dict[str, dict[str, int]]) -> None:
    recipe_files = {
        "overworld": [
            "assets/common/overworld_crafting_recipes.ron",
            "assets/common/overworld_library_recipes.ron",
            "assets/common/fishing_recipes.ron",
            "assets/common/animals_recipes.ron",
        ],
        "realm": [
            "assets/common/realm_block_recipes.ron",
            "assets/common/realm_portal_recipes.ron",
        ],
        "ocean": ["assets/common/ocean_crafting_recipes.ron"],
    }
    for world, paths in recipe_files.items():
        for rel in paths:
            text = read(ROOT / rel)
            table["recipes"][world] += len(re.findall(r'^\s{4}"[^"]+":\s*\(', text, re.M))
    # Base recipe book entries not generated into the world recipe files.
    base_recipes = read(ROOT / "assets/common/recipe_book_manifest.ron")
    table["recipes"]["other"] += len(re.findall(r'^\s{4}"[^"]+":\s*\(', base_recipes, re.M))

    # Overworld blueprints are the BuildKind variants in building_plan.rs.
    plan = read(ROOT / "common/src/building_plan.rs")
    m = re.search(r"pub enum BuildKind\s*\{(.*?)\n\}", plan, re.S)
    if m:
        table["blueprints"]["overworld"] += len(re.findall(r"^\s+[A-Z][A-Za-z0-9]*,\s*$", m.group(1), re.M))

    structure_roots = [
        ROOT / "assets/world/structure",
        ROOT / "assets/world/manifests/site_structures",
    ]
    for root in structure_roots:
        if root.is_dir():
            for path in root.rglob("*.ron"):
                table["structures"][classify(path.relative_to(ROOT).as_posix())] += 1
    realm_buildings = read(ROOT / "assets/common/realm_content/hearthwake_reach_buildings.ron")
    table["structures"]["realm"] += len(re.findall(r"\n        \(\n            id: \"", realm_buildings))
    ocean_cities = read(ROOT / "assets/common/ocean/ocean_cities.ron")
    table["structures"]["ocean"] += len(re.findall(r"\n    \(\n        id: \"", ocean_cities))
    round5 = ROOT / "assets/common/overworld_content"
    table["structures"]["overworld"] += len(re.findall(r'\bid:\s*"', read(round5 / "ruins.ron")))


def count_world_specific(table: dict[str, dict[str, int]]) -> None:
    # Trees: every shipped tree model (species x size x LOD).
    trees = read(ROOT / "assets/voxygen/texture/overworld/trees.ron")
    table["trees"]["overworld"] += len(re.findall(r"TreeModel\(", trees))

    # Crops, growth stages, fish and quests from the surviving data tables.
    crops_food = read(ROOT / "assets/common/survival/crops_food.ron")
    table["crops"]["realm"] += len(re.findall(r"seed_sources:\s*\[", crops_food))
    table["growth stages"]["realm"] += sum(int(x) for x in re.findall(r"stages:\s*(\d+)", crops_food))

    story = read(ROOT / "common/src/hearthwake_story.rs")
    side = read(ROOT / "common/src/hearthwake_sidequests.rs")
    table["quests"]["overworld"] += len(re.findall(r"pub const CHAPTERS: \[ChapterDef; (\d+)\]", story)) and int(
        re.search(r"pub const CHAPTERS: \[ChapterDef; (\d+)\]", story).group(1)
    )
    table["quests"]["overworld"] += len(re.findall(r"\bside_quest!\(\"", side))
    for rel, world in (
        ("common/src/ocean_depths.rs", "ocean"),
        ("common/src/sky_caves.rs", "sky"),
    ):
        text = read(ROOT / rel)
        table["quests"][world] += len(re.findall(r"QuestDef\s*\{", text))

    # Books: readable book definitions and quest book items.
    for path in items_root("").rglob("*.ron"):
        rel = path.relative_to(items_root("")).as_posix()
        if "book" in path.stem and "bookshelf" not in path.stem and "recipe" not in path.stem:
            table["books"][classify("assets/common/items/" + rel)] += 1
    for path in (ROOT / "assets/common").rglob("*book*.ron"):
        rel = path.relative_to(ROOT).as_posix()
        if "recipe_book" not in path.name and "bookshelf" not in path.name:
            table["books"][classify(rel)] += 1
    # Explicit readable lore volumes in story data.
    table["books"]["overworld"] += len(re.findall(r'BookDef\s*\{', story))
    round5 = ROOT / "assets/common/overworld_content"
    table["books"]["overworld"] += len(re.findall(r'\bid:\s*"', read(round5 / "books.ron")))

    # Ship and vehicle part models in the shared voxel part library.
    vox = ROOT / "assets/common/voxel"
    if vox.is_dir():
        for path in vox.rglob("*.vox"):
            rel = path.relative_to(vox).as_posix()
            folder = rel.split("/")[0]
            world = "ocean" if folder in {"navy", "sail_boat", "galleon", "skiff", "submarine", "galleon"} else (
                "sky" if folder in {"airship_human", "air_balloon"} else "overworld"
            )
            table["ship parts"][world] += 1


def compute() -> dict[str, dict[str, int]]:
    table = {t: {w: 0 for w in WORLDS} for t in TYPES}
    count_items(table)
    count_blocks(table)
    count_creatures(table)
    count_animations_and_audio(table)
    count_recipes_and_structures(table)
    count_world_specific(table)
    return table


def totals(table: dict[str, dict[str, int]]) -> tuple[int, int]:
    overworld = sum(row["overworld"] for row in table.values())
    whole = sum(sum(row.values()) for row in table.values())
    return overworld, whole


def render(table: dict[str, dict[str, int]]) -> str:
    overworld, whole = totals(table)
    lines = [
        "# Amalgam Content Count",
        "",
        "Generated by `scripts/content_counter.py`. Run it after content changes.",
        "",
        "| Type | " + " | ".join(WORLD_TITLES[w] for w in WORLDS) + " | Total |",
        "|---|" + "|".join("---:" for _ in WORLDS) + "|---:|",
    ]
    for t in TYPES:
        row = table[t]
        lines.append(
            f"| {t} | "
            + " | ".join(str(row[w]) for w in WORLDS)
            + f" | {sum(row.values())} |"
        )
    lines.extend(
        [
            "",
            f"**Overworld subtotal: {overworld}**",
            "",
            f"**Whole game total: {whole}**",
            "",
            "The whole game total is the running number. The overworld subtotal counts only",
            "entries assigned to the overworld world. Block faces count every cube face",
            "direction: top, bottom, north, south, east and west.",
            "",
        ]
    )
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true", help="fail if CONTENT_COUNT.md is stale")
    parser.add_argument("--json", action="store_true", help="print JSON counts")
    args = parser.parse_args()
    table = compute()
    text = render(table)
    if args.check:
        if read(OUT) != text:
            print("docs/amalgam/CONTENT_COUNT.md is out of date; run scripts/content_counter.py")
            return 1
        print(f"content count is current: {totals(table)[1]}")
        return 0
    if args.json:
        overworld, whole = totals(table)
        print(json.dumps({"types": table, "overworld": overworld, "total": whole}, indent=2))
        return 0
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(text, encoding="utf-8", newline="\n")
    print(text)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
