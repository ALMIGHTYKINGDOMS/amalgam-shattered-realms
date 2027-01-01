#!/usr/bin/env python3
"""Generate original art and data for the three cave bosses.

Each boss gets its own VOX model, own 512x512 texture, own animation set
(idle, walk, attack, hit, death, phase_shift), own sound family, own entity
config, own loot table and own unique drop item.

Bosses: mossbound_colossus (Moss Cave), rimewarden (Ice Cave),
magma_tyrant (Lava Cave).

Run from the repository root:
    python scripts/generate_sky_cave_boss_art.py
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import generate_overworld_art as g  # noqa: E402
import generate_sky_life_art as s  # noqa: E402

VOXEL = s.VOXEL
TEXTURE = s.TEXTURE
ANIM = s.ANIM
SFX = s.SFX
MANIFEST = s.MANIFEST
ENTITY = ROOT / "assets" / "common" / "entity" / "sky_caves"
LOOT = ROOT / "assets" / "common" / "loot_tables" / "creature" / "sky_caves"
ITEMS = ROOT / "assets" / "common" / "items" / "crafting_ing" / "animal_misc"

BOSSES = [
    {
        "id": "mossbound_colossus",
        "name": "Mossbound Colossus",
        "body": "tarasque",
        "keywords": "moss green wood ancient",
        "sound": "mossboundcolossus",
        "call": "mossbound_colossus_call",
        "params": (62, 28, 0.45, 0.35, 1.0),
        "loot_table": "common.loot_tables.creature.sky_caves.mossbound_colossus",
        "drops": [
            ("common.items.crafting_ing.animal_misc.colossus_heart", 1, 1),
            ("common.items.mineral.gem.emerald", 2, 4),
        ],
        "unique_item": "colossus_heart",
        "unique_name": "Colossus Heart",
        "unique_desc": "A knot of living bark and green light from the Mossbound Colossus.",
    },
    {
        "id": "rimewarden",
        "name": "Rimewarden",
        "body": "frostfang",
        "keywords": "ice blue frost crystal",
        "sound": "rimewardenboss",
        "call": "rimewarden_call",
        "params": (150, -40, 0.3, 0.2, 0.8),
        "loot_table": "common.loot_tables.creature.sky_caves.rimewarden",
        "drops": [
            ("common.items.crafting_ing.animal_misc.rime_core", 1, 1),
            ("common.items.mineral.gem.diamond", 2, 4),
        ],
        "unique_item": "rime_core",
        "unique_name": "Rime Core",
        "unique_desc": "A still-cold core cut from the Rimewarden.",
    },
    {
        "id": "magma_tyrant",
        "name": "Magma Tyrant",
        "body": "dreadhorn",
        "keywords": "lava fire red ash",
        "sound": "magmatyrantboss",
        "call": "magma_tyrant_call",
        "params": (72, -80, 0.55, 0.5, 1.0),
        "loot_table": "common.loot_tables.creature.sky_caves.magma_tyrant",
        "drops": [
            ("common.items.crafting_ing.animal_misc.tyrant_ember", 1, 1),
            ("common.items.mineral.gem.ruby", 2, 4),
        ],
        "unique_item": "tyrant_ember",
        "unique_name": "Tyrant Ember",
        "unique_desc": "A hot ember that never cools, torn from the Magma Tyrant.",
    },
    {
        "id": "dusk_stormcaller",
        "name": "Dusk Stormcaller",
        "body": "dreadhorn",
        "keywords": "storm dark blue lightning dusk",
        "sound": "duskstormcaller",
        "call": "dusk_stormcaller_call",
        "params": (88, -65, 0.5, 0.4, 0.9),
        "loot_table": "common.loot_tables.creature.sky_caves.dusk_stormcaller",
        "drops": [
            ("common.items.crafting_ing.animal_misc.dusk_storm_heart", 1, 1),
            ("common.items.mineral.gem.topaz", 2, 4),
        ],
        "unique_item": "dusk_storm_heart",
        "unique_name": "Dusk Storm Heart",
        "unique_desc": "A humming storm heart from the Dusk Stormcaller above Duskhollow.",
    },
    {
        "id": "sunspire_abyss_warden",
        "name": "Sunspire Abyss Warden",
        "body": "tarasque",
        "keywords": "sun gold void abyss crystal",
        "sound": "sunspirewarden",
        "call": "sunspire_abyss_warden_call",
        "params": (66, -90, 0.45, 0.5, 1.0),
        "loot_table": "common.loot_tables.creature.sky_caves.sunspire_abyss_warden",
        "drops": [
            ("common.items.crafting_ing.animal_misc.sunspire_abyss_eye", 1, 1),
            ("common.items.mineral.gem.diamond", 2, 4),
        ],
        "unique_item": "sunspire_abyss_eye",
        "unique_name": "Sunspire Abyss Eye",
        "unique_desc": "A gold-rimmed eye from the Abyss Warden that guards the Sunspire breach.",
    },
]


def build_colossus(p):
    v = g.Vox(64, 60, 64)
    # trunk-like torso and rooted legs
    v.ellipsoid(32, 30, 30, 14, 12, 18, p["base"])
    v.ellipsoid(32, 30, 24, 10, 9, 10, p["belly"])
    v.box(20, 28, 4, 12, 10, 15, p["dark"])
    v.box(36, 44, 4, 12, 10, 15, p["dark"])
    # arms with bark slabs
    v.box(8, 18, 22, 40, 10, 16, p["base"])
    v.box(46, 56, 22, 40, 10, 16, p["base"])
    v.box(4, 12, 16, 30, 14, 22, p["light"])
    v.box(52, 60, 16, 30, 14, 22, p["light"])
    # head with glowing eyes and antler branches
    v.ellipsoid(32, 34, 47, 9, 9, 9, p["base"])
    v.box(25, 39, 48, 52, 4, 8, p["tusk"])
    v.put(28, 39, 49, p["glow"])
    v.put(36, 39, 49, p["glow"])
    v.limb((22, 34, 52), (16, 34, 60), 2.0, 1.0, p["dark"])
    v.limb((42, 34, 52), (48, 34, 60), 2.0, 1.0, p["dark"])
    # glowing heart and moss patches
    v.ellipsoid(32, 20, 30, 5, 3, 5, p["glow"])
    for x in range(18, 48, 4):
        v.put(x, 30, 49, p["accent"])
        v.put(x + 1, 29, 49, p["accent"])
    return v


def build_rimewarden(p):
    v = g.Vox(60, 48, 58)
    # hunched body and frost cloak
    v.ellipsoid(28, 24, 26, 17, 11, 13, p["base"])
    v.ellipsoid(30, 24, 20, 12, 9, 8, p["belly"])
    # head and ice crown
    v.ellipsoid(44, 24, 36, 8, 7, 8, p["light"])
    v.box(48, 55, 21, 27, 32, 36, p["tusk"])
    for i, x in enumerate(range(40, 51, 3)):
        v.limb((x, 24, 42), (x - 2 + i, 24, 50 + (i % 2) * 3), 1.6, 0.5, p["accent"])
    v.put(47, 20, 38, p["glow"])
    v.put(47, 28, 38, p["glow"])
    # legs and shard arms
    v.box(20, 28, 6, 20, 10, 14, p["dark"])
    v.box(32, 40, 6, 20, 10, 14, p["dark"])
    v.limb((16, 24, 36), (4, 24, 14), 3.2, 1.2, p["base"])
    v.limb((40, 24, 34), (50, 24, 12), 3.2, 1.2, p["base"])
    for x in range(10, 20, 3):
        v.put(x, 24, 30, p["accent"])
    # back shards
    for (x, z) in [(20, 42), (26, 46), (32, 45), (38, 42)]:
        v.limb((x, 24, 36), (x, 24, z), 2.2, 0.6, p["glow"])
    return v


def build_tyrant(p):
    v = g.Vox(68, 52, 52)
    # heavy low body
    v.ellipsoid(32, 26, 22, 22, 12, 12, p["base"])
    v.ellipsoid(34, 26, 17, 15, 9, 6, p["belly"])
    # head and jaws
    v.ellipsoid(52, 26, 24, 9, 8, 8, p["dark"])
    v.box(58, 66, 21, 31, 20, 25, p["tusk"])
    v.put(54, 21, 28, p["glow"])
    v.put(54, 31, 28, p["glow"])
    # horns
    v.limb((50, 20, 32), (58, 16, 42), 2.4, 0.7, p["accent"])
    v.limb((50, 32, 32), (58, 36, 42), 2.4, 0.7, p["accent"])
    # four legs
    for (x, y) in [(16, 12), (16, 40), (40, 12), (40, 40)]:
        v.box(x, x + 8, y - 4, y + 4, 4, 16, p["dark"])
    # tail
    v.limb((12, 26, 22), (2, 26, 26), 4.0, 1.5, p["dark"])
    v.put(2, 26, 27, p["glow"])
    # glowing vents and lava cracks
    for x in range(18, 48, 5):
        v.put(x, 26, 34, p["glow"])
        v.put(x, 24, 34, p["accent"])
    v.ellipsoid(36, 26, 33, 6, 4, 3, p["glow"])
    return v


def build_stormcaller(p):
    v = g.Vox(60, 52, 60)
    v.ellipsoid(28, 26, 24, 16, 13, 16, p["base"])
    v.ellipsoid(28, 26, 19, 11, 9, 8, p["belly"])
    # storm crest and wide horns
    v.ellipsoid(46, 26, 36, 8, 8, 8, p["dark"])
    v.limb((42, 17, 42), (52, 8, 50), 2.2, 0.7, p["accent"])
    v.limb((42, 35, 42), (52, 44, 50), 2.2, 0.7, p["accent"])
    v.put(49, 21, 39, p["glow"])
    v.put(49, 31, 39, p["glow"])
    # lightning arms and cloud cloak
    v.limb((18, 12, 30), (4, 8, 16), 3.0, 1.0, p["dark"])
    v.limb((18, 40, 30), (4, 44, 16), 3.0, 1.0, p["dark"])
    for x in range(12, 46, 4):
        v.put(x, 26, 38, p["glow"])
    for (x, y) in [(16, 20), (38, 34), (22, 44)]:
        v.box(x, x + 5, y, y + 4, 4, 12, p["dark"])
    v.ellipsoid(26, 26, 31, 6, 4, 4, p["glow"])
    return v


def build_sunwarden(p):
    v = g.Vox(70, 58, 60)
    # squat gold-rimmed abyss body
    v.ellipsoid(32, 29, 25, 20, 14, 14, p["base"])
    v.ellipsoid(32, 29, 19, 14, 10, 8, p["belly"])
    # crown of sun rays
    v.ellipsoid(50, 29, 34, 9, 9, 9, p["light"])
    v.box(57, 66, 25, 33, 32, 38, p["tusk"])
    for i, y in enumerate(range(20, 40, 4)):
        v.limb((46, y, 42), (44 + (i % 2) * 6, y, 52 + (i % 3) * 2), 1.8, 0.5, p["glow"])
    v.put(54, 25, 36, p["glow"])
    v.put(54, 33, 36, p["glow"])
    # four pillar legs and claw arms
    for (x, y) in [(16, 16), (16, 42), (40, 16), (40, 42)]:
        v.box(x, x + 8, y - 4, y + 4, 4, 17, p["dark"])
    v.limb((18, 16, 32), (4, 10, 12), 3.4, 1.2, p["base"])
    v.limb((18, 42, 32), (4, 48, 12), 3.4, 1.2, p["base"])
    # abyss core
    v.ellipsoid(32, 29, 31, 7, 5, 5, p["glow"])
    v.box(12, 16, 22, 36, 34, 37, p["accent"])
    return v


BUILDERS = {
    "dusk_stormcaller": build_stormcaller,
    "sunspire_abyss_warden": build_sunwarden,
    "mossbound_colossus": build_colossus,
    "rimewarden": build_rimewarden,
    "magma_tyrant": build_tyrant,
}


def make_boss_animation(boss):
    cid = boss["id"]
    clips = {
        "idle": (2.6, True, [(0.0, 0.0, 0.0, 0.0), (1.3, 0.0, 2.0, 1.0), (2.6, 0.0, 0.0, 0.0)]),
        "walk": (1.4, True, [(0.0, 2.0, 0.0, 0.0), (0.35, 2.0, 4.0, 6.0), (0.7, 2.0, 0.0, 0.0),
                            (1.05, 2.0, -4.0, -6.0), (1.4, 2.0, 0.0, 0.0)]),
        "attack": (1.1, False, [(0.0, 0.0, 0.0, 0.0), (0.3, 10.0, 22.0, -20.0),
                               (0.65, 16.0, -26.0, 24.0), (1.1, 2.0, 0.0, 0.0)]),
        "hit": (0.5, False, [(0.0, 0.0, 0.0, 0.0), (0.15, -6.0, 12.0, 10.0), (0.5, 0.0, 0.0, 0.0)]),
        "death": (2.2, False, [(0.0, 0.0, 0.0, 0.0), (0.8, -4.0, -30.0, 26.0),
                              (2.2, -12.0, -80.0, 44.0)]),
        "phase_shift": (1.2, False, [(0.0, 0.0, 0.0, 0.0), (0.4, 8.0, 14.0, -14.0),
                                     (0.8, 8.0, -14.0, 14.0), (1.2, 0.0, 0.0, 0.0)]),
    }
    lines = [
        f"// Generated cave boss animation set for: {cid}",
        "(",
        f'    family: "{cid}",',
        f'    archetype: "{cid}",',
        "    clips: [",
    ]
    for clip, (dur, looped, keys) in clips.items():
        lines += [
            "        (",
            f'            clip: "{clip}",',
            f"            duration: {dur},",
            f"            looped: {'true' if looped else 'false'},",
            "            keyframes: [",
        ]
        for t, fwd, tilt, swing in keys:
            for bone, scale in (("body", 1.0), ("arm", 1.5), ("head", 0.7)):
                lines += [
                    "                (",
                    f"                    time: {t},",
                    f'                    bone: "{bone}",',
                    f"                    offset: ({round(fwd, 3)}, 0.0, {round(swing * 0.02 * scale, 3)}),",
                    f"                    rotation: ({round(tilt * scale, 2)}, 0.0, {round(swing * scale, 2)}),",
                    "                    scale: (1.0, 1.0, 1.0),",
                    "                ),",
                ]
        lines += ["            ],", "        ),"]
    lines += ["    ],", ")", ""]
    return "\n".join(lines)


def update_manifest(sound_map):
    text = MANIFEST.read_text(encoding="utf-8")
    for boss in BOSSES:
        text = re.sub(
            r"        \(\n            id: \"" + re.escape(boss["id"]) + r"\",.*?\n        \),\n",
            "",
            text,
            flags=re.S,
        )
    entries = []
    for boss in BOSSES:
        entries += [
            "        (",
            f'            id: "{boss["id"]}",',
            f'            name: "{boss["name"]}",',
            f'            body: "{boss["body"]}",',
            '            group: "sky_caves",',
            f'            archetype: "{boss["id"]}",',
            f'            model: "assets/voxygen/voxel/overworld_mobs/{boss["id"]}.vox",',
            f'            texture: "assets/voxygen/texture/overworld_mobs/{boss["id"]}.png",',
            f'            animation: "assets/common/overworld_art/animations/{boss["id"]}.ron",',
            f'            sound_family: "{boss["sound"]}",',
            f'            loot_table: "{boss["loot_table"]}",',
            "        ),",
        ]
    text = text.replace("    ],\n    sounds: {", "\n".join(entries) + "\n    ],\n    sounds: {", 1)
    for boss in BOSSES:
        text = re.sub(
            r"        " + re.escape(boss["sound"]) + r": \(\n.*?\n        \),\n",
            "",
            text,
            flags=re.S,
        )
    lines = []
    for boss in BOSSES:
        fam = boss["sound"]
        clips = sound_map[fam]
        lines.append(f"        {fam}: (")
        for clip, files in clips.items():
            quoted = ", ".join(f'"{f}"' for f in files)
            lines.append(f"            {clip}: [{quoted}],")
        lines.append("        ),")
    text = text.replace("    },\n)", "\n".join(lines) + "\n    },\n)", 1)
    MANIFEST.write_text(text, encoding="utf-8", newline="\n")


def write_entity(boss):
    body = (
        "#![enable(implicit_some)]\n(\n"
        "    name: Automatic,\n"
        f'    body: RandomWith("{boss["body"]}"),\n'
        "    alignment: Alignment(Enemy),\n"
        f'    loot: LootTable("{boss["loot_table"]}"),\n'
        "    inventory: (\n"
        "        loadout: Inline((\n"
        '            inherit: Asset("common.loadout.world.traveler0.linen"),\n'
        "            active_hands: None,\n"
        "        )),\n"
        "    ),\n"
        "    meta: [],\n)\n"
    )
    (ENTITY / f'{boss["id"]}.ron').write_text(body, encoding="utf-8", newline="\n")


def write_loot(boss):
    lines = ["["]
    for item, lo, hi in boss["drops"]:
        lines.append(f'    (1.0, MultiDrop(Item("{item}"), {lo}, {hi})),')
    lines.append("]\n")
    (LOOT / f'{boss["id"]}.ron').write_text("\n".join(lines), encoding="utf-8", newline="\n")


def write_item(boss):
    text = (
        "ItemDef(\n"
        f'    legacy_name: "{boss["unique_name"]}",\n'
        f'    legacy_description: "{boss["unique_desc"]}",\n'
        "    kind: Ingredient(\n"
        '        descriptor: "",\n'
        "    ),\n"
        "    quality: Epic,\n"
        "    tags: [],\n"
        ")\n"
    )
    (ITEMS / f'{boss["unique_item"]}.ron').write_text(text, encoding="utf-8", newline="\n")


def main():
    for d in (VOXEL, TEXTURE, ANIM, SFX, ENTITY, LOOT, ITEMS):
        d.mkdir(parents=True, exist_ok=True)
    sound_map = {}
    for boss in BOSSES:
        pal_mob = {"id": boss["id"], "body_key": boss["keywords"]}
        p = g.mob_palette(pal_mob)
        v = BUILDERS[boss["id"]](p)
        v.save(VOXEL / f'{boss["id"]}.vox')
        (TEXTURE / f'{boss["id"]}.png').write_bytes(s.make_texture(boss, p))
        (ANIM / f'{boss["id"]}.ron').write_text(make_boss_animation(boss), encoding="utf-8", newline="\n")
        g.SOUND_PARAMS[boss["sound"]] = boss["params"]
        call_path = s.AMBIENT / f'{boss["call"]}.ogg'
        g.write_ogg(call_path, g.sound_samples(boss["sound"], "idle", 0))
        sound_map[boss["sound"]] = s.write_sounds(boss)
        write_entity(boss)
        write_loot(boss)
        write_item(boss)
        print(f"cave boss {boss['id']}: model, texture, animation, sounds, entity, loot, item")
    update_manifest(sound_map)
    print("updated mob_art.ron")


if __name__ == "__main__":
    main()
