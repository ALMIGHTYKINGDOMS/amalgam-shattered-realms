"""Audit overworld mob spawn coverage and entity tables.

Prints, and optionally writes JSON, the map of every wild/boss mob to:
- body keyword and body type
- surface spawn files (biome/folder)
- cave spawn flag (from world/src/layer/cave.rs)
- current loot table from the entity ron
"""

from __future__ import annotations

import glob
import json
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ENTITY = ROOT / "assets" / "common" / "entity"
SPAWN = ROOT / "assets" / "world" / "wildlife" / "spawn"
CAVE_RS = ROOT / "world" / "src" / "layer" / "cave.rs"


def keyword_to_body() -> dict[str, str]:
    names = (ROOT / "assets" / "common" / "npc_names.ron").read_text(encoding="utf-8")
    out: dict[str, str] = {}
    cur = None
    for line in names.splitlines():
        m = re.match(r"^    ([a-z_]+): \(", line)
        if m:
            cur = m.group(1)
            continue
        m = re.search(r'keyword: "([a-z_0-9]+)"', line)
        if m and cur:
            out[m.group(1)] = cur
    return out


def entity_body(text: str) -> str:
    m = re.search(r'body: RandomWith\("([^"]+)"\)', text)
    if m:
        return m.group(1)
    m = re.search(r"species: (\w+)", text)
    if not m:
        return "?"
    key = m.group(1)
    # Exact(...) uses Rust enum names; map to npc_names keyword.
    snake = re.sub(r"(?<!^)(?=[A-Z])", "_", key).lower()
    return snake


def spawn_map() -> dict[str, list[str]]:
    out: dict[str, list[str]] = {}
    for f in sorted(SPAWN.rglob("*.ron")):
        rel = f.relative_to(SPAWN).with_suffix("").as_posix()
        text = f.read_text(encoding="utf-8")
        for m in re.findall(r"common\.entity\.([a-z_.]+)", text):
            out.setdefault(m, []).append(rel)
    return out


def cave_map() -> set[str]:
    text = CAVE_RS.read_text(encoding="utf-8")
    return set(re.findall(r"common\.entity\.([a-z_.]+)", text))


def loot_of(text: str) -> str:
    m = re.search(r'loot: LootTable\("([^"]+)"\)', text)
    return m.group(1) if m else ""


def collect() -> list[dict]:
    kw_body = keyword_to_body()
    spawn = spawn_map()
    cave = cave_map()
    mobs = []
    for group in ("aggressive", "peaceful"):
        for f in sorted((ENTITY / "wild" / group).glob("*.ron")):
            text = f.read_text(encoding="utf-8")
            kw = entity_body(text)
            kind = f"wild.{group}.{f.stem}"
            mobs.append(
                {
                    "id": f.stem,
                    "kind": kind,
                    "group": f"wild/{group}",
                    "body": kw_body.get(kw, "unknown"),
                    "entity": f.relative_to(ROOT).as_posix(),
                    "loot": loot_of(text),
                    "spawns": spawn.get(kind, []),
                    "cave": kind in cave,
                    "boss": False,
                }
            )
    for f in sorted((ENTITY / "bosses").glob("*.ron")):
        text = f.read_text(encoding="utf-8")
        kw = entity_body(text)
        mobs.append(
            {
                "id": f.stem,
                "kind": f"bosses.{f.stem}",
                "group": "bosses",
                "body": kw_body.get(kw, "unknown"),
                "entity": f.relative_to(ROOT).as_posix(),
                "loot": loot_of(text),
                "spawns": ["boss arena / realm boss table"],
                "cave": False,
                "boss": True,
            }
        )
    return mobs


def main() -> int:
    mobs = collect()
    used = [m for m in mobs if m["spawns"] and m["spawns"] != ["boss arena / realm boss table"]]
    cave = [m for m in mobs if m["cave"]]
    unused = [m for m in mobs if not m["boss"] and not m["spawns"] and not m["cave"]]
    print(f"mobs: {len(mobs)} (wild {len(mobs) - 13}, bosses 13)")
    print(f"surface spawn: {len(used)}, cave: {len(cave)}, unused: {len(unused)}")
    print("unused:", ", ".join(m["id"] for m in unused))
    if "--json" in sys.argv:
        out = ROOT / "docs" / "amalgam" / "overworld_spawn_audit.json"
        out.write_text(json.dumps(mobs, indent=2), encoding="utf-8")
        print("wrote", out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
