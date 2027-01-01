"""Generate Round 7 mythic content: two new beasts, items and audio bindings.

Run from the repository root:
    python scripts/gen_round7_content.py

Writes the two new beast art sets (own VOX, texture, animation, 3D audio),
items, loot tables, entities, spawn entries, and updates the art/audio/SFX/item
manifests. Safe to run more than once.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import generate_mythic_assets as ma  # noqa: E402
import generate_overworld_art as oa  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
VOXEL = ROOT / "assets" / "voxygen" / "voxel" / "overworld_mobs"
TEXTURE = ROOT / "assets" / "voxygen" / "texture" / "overworld_mobs"
ANIM = ROOT / "assets" / "common" / "overworld_art" / "animations"
AUDIO = ROOT / "assets" / "voxygen" / "audio" / "sfx" / "overworld_mobs"
ART = ROOT / "assets" / "common" / "overworld_art"
ENT_WILD = ROOT / "assets" / "common" / "entity" / "wild" / "aggressive"
ENT_SPOT = ROOT / "assets" / "common" / "entity" / "spot"
LOOT = ROOT / "assets" / "common" / "loot_tables" / "creature" / "overworld"
ITEMS = ROOT / "assets" / "common" / "items"
MANIFEST = ROOT / "assets" / "common" / "item_i18n_manifest.ron"
FTL_ITEMS = ROOT / "assets" / "voxygen" / "i18n" / "en" / "item" / "items" / "crafting.ftl"
NAME_FTL = ROOT / "assets" / "voxygen" / "i18n" / "en" / "name.ftl"
SFX = ROOT / "assets" / "voxygen" / "audio" / "sfx.ron"

NEW_CREATURES = {
    "regrowth_hydra": {
        "archetype": "quadruped_low",
        "winged": False,
        "family": "regrowth_hydra",
        "body": "hydra",
        "name": "Regrowth Hydra",
        "name_key": "name-custom-mythic-regrowth-hydra",
        "loot": "common.loot_tables.creature.overworld.regrowth_hydra",
        "palette": ma.pal((58, 106, 74), (128, 178, 112), (26, 50, 42), (126, 58, 148), (176, 255, 118)),
    },
    "ashborn_phoenix": {
        "archetype": "bird_large",
        "winged": True,
        "family": "ashborn_phoenix",
        "body": "phoenix",
        "name": "Ashborn Phoenix",
        "name_key": "name-custom-mythic-ashborn-phoenix",
        "loot": "common.loot_tables.creature.overworld.ashborn_phoenix",
        "palette": ma.pal((112, 92, 86), (224, 198, 170), (42, 34, 34), (236, 112, 42), (255, 208, 140)),
    },
}

NEW_AUDIO_PARAMS = {
    "emberheart_titan": (44, -16, 0.56, 0.58, 1.45, 0.84),
    "regrowth_hydra": (116, -52, 0.52, 0.34, 1.08, 0.62),
    "ashborn_phoenix": (548, 460, 0.16, 0.06, 0.88, 0.22),
}


def build_regrowth_hydra(p):
    v = ma.build_hydra(p)
    # Two extra outer heads and a crown of regrowth cysts make this a distinct
    # five-headed model rather than a copy of the swamp hydra.
    for side in (-21, 21):
        hx, hy, hz = 58, 47, 37 + side // 3
        v.limb((46, 30, 37 + side // 3), (hx, hy, hz), 3.2, 2.2, p["base"])
        v.ellipsoid(hx + 3, hy + 1, hz, 6.2, 4.6, 4.4, p["base"])
        ma.box(v, hx + 8, hx + 15, hy - 2, hy + 1, hz - 2, hz + 2, p["dark"])
        ma.box(v, hx + 8, hx + 13, hy - 5, hy - 2, hz - 2, hz + 2, p["accent"])
        for t in (-1, 1):
            ma.box(v, hx + 10, hx + 12, hy - 4, hy - 1, hz + t * 2, hz + t * 2 + 1, p["tusk"])
            v.limb((hx, hy + 3, hz + t * 3), (hx - 5, hy + 9, hz + t * 5), 1.6, 0.5, p["tusk"])
            ma.box(v, hx + 5, hx + 7, hy + 2, hy + 4, hz + t * 3 - 1, hz + t * 3 + 1, p["glow"])
    for i in range(6):
        v.put(40 + i * 4, 34 + (i % 2) * 3, 24 + i * 4, p["glow"])
    return v


def build_ashborn_phoenix(p):
    v = ma.build_phoenix(p)
    # Ash crown and longer burial-ash tail streamers.
    cx, cy, cz = 36, 34, 36
    for i in range(7):
        ma.box(v, cx + 16 + i, cx + 18 + i, cy + 26 + i % 2, cy + 30 + i % 2, cz - 2, cz + 2, p["glow"] if i % 2 else p["accent"])
    for i in range(5):
        dz = (i - 2) * 3
        v.limb((cx - 14, cy - 1, cz + dz // 2), (cx - 42 - abs(dz), cy - 10 - abs(dz) // 3, cz + dz), 1.8, 0.4, p["dark"] if i % 2 else p["accent"])
    for i in range(10):
        v.put(20 + (i * 5) % 36, 16 + (i * 7) % 26, cz + ((i * 9) % 28) - 14, p["glow"])
    return v


BUILDERS = {
    "regrowth_hydra": build_regrowth_hydra,
    "ashborn_phoenix": build_ashborn_phoenix,
}


def write_items():
    items = {
        "common.items.crafting_ing.animal_misc.regrowth_hydra_gall": (
            "crafting_ing/animal_misc/regrowth_hydra_gall.ron",
            "Regrowth Hydra Gall",
            "A bitter gall from a regrowth hydra. Each lost neck leaves a weaker echo in it.",
            "Ingredient",
        ),
        "common.items.crafting_ing.animal_misc.regrowth_hydra_venom": (
            "crafting_ing/animal_misc/regrowth_hydra_venom.ron",
            "Regrowth Hydra Venom",
            "Thick green venom that burns less with every head the hydra regrows.",
            "Ingredient",
        ),
        "common.items.crafting_ing.animal_misc.ashborn_phoenix_plume": (
            "crafting_ing/animal_misc/ashborn_phoenix_plume.ron",
            "Ashborn Phoenix Plume",
            "A grey-and-gold plume that stays warm even after the ash cools.",
            "Ingredient",
        ),
        "common.items.crafting_ing.animal_misc.ashborn_phoenix_ash": (
            "crafting_ing/animal_misc/ashborn_phoenix_ash.ron",
            "Ashborn Phoenix Ash",
            "Fine ash from the first burning of an Ashborn Phoenix. It still holds the shape of a wing.",
            "Ingredient",
        ),
        "common.items.mythic.titanbound_seal": (
            "mythic/titanbound_seal.ron",
            "Titanbound Seal",
            "A seal forged when both titan trophies stand on their plinths. It marks a hunter who has felled both titans.",
            "Charm",
        ),
        "common.items.mythic.master_hunter_seal": (
            "mythic/master_hunter_seal.ron",
            "Master Hunter Seal",
            "The hunter's guild gives this seal only to a hunter who opens and finishes the master hunt.",
            "Ingredient",
        ),
    }
    for item_id, (rel, name, desc, kind) in items.items():
        path = ITEMS / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        if kind == "Charm":
            text = f'''ItemDef(
    legacy_name: "{name}",
    legacy_description: "{desc}",
    kind: Consumable(
        kind: Charm,
        effects: All([
            Buff((
                kind: ProtectingWard,
                data: (
                    strength: 0.60,
                    duration: Some(60),
                    secondary_duration: Some(15),
                ),
                cat_ids: [RemoveOnAttack],
            )),
        ])
    ),
    quality: Legendary,
    tags: [Charm],
)
'''
        else:
            text = f'''ItemDef(
    legacy_name: "{name}",
    legacy_description: "{desc}",
    kind: Ingredient(
        descriptor: "{name}",
    ),
    quality: Legendary,
    tags: [],
)
'''
        path.write_text(text, encoding="utf-8", newline="\n")
        if item_id not in MANIFEST.read_text(encoding="utf-8"):
            manifest = MANIFEST.read_text(encoding="utf-8")
            needle = "    map: {\n"
            if needle not in manifest:
                needle = "map: {\n"
            entry = f'''        Simple(
            "{item_id}",
        ): "mythic-{item_id.replace("common.items.", "").replace("_", "-").replace(".", "-")}",
'''
            manifest = manifest.replace(needle, needle + entry, 1)
            MANIFEST.write_text(manifest, encoding="utf-8", newline="\n")
        key = f"mythic-{item_id.replace('common.items.', '').replace('_', '-').replace('.', '-')}"
        ftl = FTL_ITEMS.read_text(encoding="utf-8")
        if key not in ftl:
            ftl += f"\n{key} = {name}\n    .desc = {desc}\n"
            FTL_ITEMS.write_text(ftl, encoding="utf-8", newline="\n")
    # Extra English name keys for the two new mythic beasts.
    names = {
        "regrowth_hydra": "Regrowth Hydra",
        "ashborn_phoenix": "Ashborn Phoenix",
    }
    name_ftl = NAME_FTL.read_text(encoding="utf-8")
    for cid, name in names.items():
        key = f"name-custom-mythic-{cid.replace('_', '-')}"
        if key not in name_ftl:
            name_ftl += f"{key} =\n    .fem = {name}\n    .masc = {name}\n"
            NAME_FTL.write_text(name_ftl, encoding="utf-8", newline="\n")


def write_loot_entities_spawns():
    loot = {
        "regrowth_hydra": '''[
    (1, All([
        MultiDrop(Item("common.items.food.meat.tough_raw"), 3, 6),
        MultiDrop(Item("common.items.crafting_ing.animal_misc.regrowth_hydra_venom"), 2, 4),
        MultiDrop(Item("common.items.crafting_ing.animal_misc.regrowth_hydra_gall"), 1, 2),
        MultiDrop(Item("common.items.crafting_ing.animal_misc.hydra_scale"), 1, 2),
        MultiDrop(Item("common.items.crafting_ing.animal_misc.sharp_fang"), 2, 4),
        Lottery([
            (0.30, Item("common.items.mineral.gem.emerald")),
            (0.70, Nothing),
        ]),
    ])),
]
''',
        "ashborn_phoenix": '''[
    (1, All([
        MultiDrop(Item("common.items.food.meat.bird_large_raw"), 2, 4),
        MultiDrop(Item("common.items.crafting_ing.animal_misc.ashborn_phoenix_plume"), 1, 2),
        MultiDrop(Item("common.items.crafting_ing.animal_misc.ashborn_phoenix_ash"), 1, 3),
        MultiDrop(Item("common.items.crafting_ing.animal_misc.phoenix_ash"), 1, 2),
        MultiDrop(Item("common.items.crafting_ing.animal_misc.ember"), 1, 3),
        MultiDrop(Item("common.items.crafting_ing.animal_misc.elegant_crest"), 1, 2),
        Lottery([
            (0.30, Item("common.items.mineral.gem.ruby")),
            (0.70, Nothing),
        ]),
    ])),
]
''',
    }
    for cid, text in loot.items():
        (LOOT / f"{cid}.ron").write_text(text, encoding="utf-8", newline="\n")

    (ENT_WILD / "regrowth_hydra.ron").write_text('''#![enable(implicit_some)]
// Regrowth hydra: five-headed mire boss. Lost heads regrow weaker until only the last remains.
(
    name: Translate("name-custom-mythic-regrowth-hydra"),
    body: RandomWith("hydra"),
    alignment: Alignment(Enemy),
    agent: (
        aggro_range_multiplier: 1.5,
        idle_wander_factor: 0.2,
    ),
    loot: LootTable("common.loot_tables.creature.overworld.regrowth_hydra"),
    inventory: (
        loadout: FromBody,
    ),
    death_effects: [
        (
            target: Target,
            effect: Buff((
                kind: Poisoned,
                dur_secs: 6.0,
                strength: DamageFraction(0.25),
                chance: 1.0,
            )),
            requirements: [],
            modifications: [],
        ),
    ],
    meta: [],
    scale: 2.1,
)
''', encoding="utf-8", newline="\n")
    (ENT_WILD / "ashborn_phoenix.ron").write_text('''#![enable(implicit_some)]
// Ashborn phoenix: burns to ash and is reborn once per fight.
(
    name: Translate("name-custom-mythic-ashborn-phoenix"),
    body: RandomWith("phoenix"),
    alignment: Alignment(Enemy),
    agent: (
        aggro_range_multiplier: 1.35,
        idle_wander_factor: 0.7,
    ),
    loot: LootTable("common.loot_tables.creature.overworld.ashborn_phoenix"),
    inventory: (
        loadout: FromBody,
    ),
    death_effects: [
        (
            target: Target,
            effect: Transform(entity_spec: "common.entity.spot.ashborn_phoenix_risen"),
            requirements: [],
            modifications: [],
        ),
        (
            target: Target,
            effect: Buff((
                kind: Burning,
                dur_secs: 5.0,
                strength: DamageFraction(0.55),
                chance: 1.0,
            )),
            requirements: [],
            modifications: [],
        ),
    ],
    meta: [],
    scale: 1.6,
)
''', encoding="utf-8", newline="\n")
    (ENT_SPOT / "ashborn_phoenix_risen.ron").write_text('''#![enable(implicit_some)]
// Ashborn phoenix after its single rebirth from ash. It dies for good now.
(
    name: Translate("name-custom-mythic-ashborn-phoenix"),
    body: RandomWith("phoenix"),
    alignment: Alignment(Enemy),
    agent: (
        aggro_range_multiplier: 1.35,
        idle_wander_factor: 0.7,
    ),
    loot: LootTable("common.loot_tables.creature.overworld.ashborn_phoenix"),
    inventory: (
        loadout: FromBody,
    ),
    meta: [],
    scale: 1.6,
)
''', encoding="utf-8", newline="\n")

    for rel, line in [
        ("assets/world/wildlife/spawn/swamp/den.ron", '                (1, (1, 1, "common.entity.wild.aggressive.regrowth_hydra")),'),
        ("assets/world/wildlife/spawn/desert/hot.ron", '                (1, (1, 1, "common.entity.wild.aggressive.ashborn_phoenix")),'),
        ("assets/world/wildlife/spawn/volcanic/ash.ron", '                (1, (1, 1, "common.entity.wild.aggressive.ashborn_phoenix")),'),
    ]:
        path = ROOT / rel
        text = path.read_text(encoding="utf-8")
        if "regrowth_hydra" not in text and "ashborn_phoenix" not in text:
            marker = "            groups: [\n"
            idx = text.find(marker)
            if idx != -1:
                end = text.find("\n", idx + len(marker))
                text = text[: end + 1] + line + "\n" + text[end + 1 :]
                path.write_text(text, encoding="utf-8", newline="\n")


def write_art_and_audio():
    for cid, spec in NEW_CREATURES.items():
        p = spec["palette"]
        v = BUILDERS[cid](p)
        v.save(VOXEL / f"{cid}.vox")
        (TEXTURE / f"{cid}.png").write_bytes(
            oa.make_texture({"id": cid, "archetype": spec["archetype"]}, p)
        )
        (ANIM / f"{cid}.ron").write_text(
            ma.animation_file(cid, spec["archetype"], spec["winged"]),
            encoding="utf-8",
            newline="\n",
        )

    # Add new audio families (plus emberheart_titan) to the synth table.
    ma.AUDIO_PARAMS.update(NEW_AUDIO_PARAMS)
    families = {
        "regrowth_hydra": False,
        "ashborn_phoenix": True,
        "emberheart_titan": False,
    }
    clip_specs = [("idle", 2), ("roar", 1), ("attack", 2), ("hurt", 1), ("death", 1), ("phase_change", 1)]
    family_clips = {}
    for family, winged in families.items():
        clips = {}
        for clip, variants in clip_specs + [("wingbeat" if winged else "footfall", 1)]:
            files = []
            for v in range(variants):
                name = f"{family}_{clip}_{v + 1}.ogg"
                oa.write_ogg(AUDIO / name, ma.synth_family(family, clip, v))
                files.append(f"voxygen.audio.sfx.overworld_mobs.{family}_{clip}_{v + 1}")
            clips[clip] = files
        family_clips[family] = clips

    # Update mob_art.ron: own animation/sound for emberheart_titan, fixed loot
    # paths for secret bosses, and entries/sounds for the two new beasts.
    art_path = ART / "mob_art.ron"
    text = art_path.read_text(encoding="utf-8")
    text = text.replace(
        '''            model: "assets/voxygen/voxel/overworld_mobs/emberheart_titan.vox",
            texture: "assets/voxygen/texture/overworld_mobs/emberheart_titan.png",
            animation: "assets/common/overworld_art/animations/biped_large.ron",
            sound_family: "giant",
            loot_table: "common.loot_tables.bosses.emberheart_titan",''',
        '''            model: "assets/voxygen/voxel/overworld_mobs/emberheart_titan.vox",
            texture: "assets/voxygen/texture/overworld_mobs/emberheart_titan.png",
            animation: "assets/common/overworld_art/animations/emberheart_titan.ron",
            sound_family: "emberheart_titan",
            loot_table: "common.loot_tables.bosses.emberheart_titan",''',
    )
    text = text.replace(
        "            sound_family: \"ashen_colossus\",\n            loot_table: \"common.loot_tables.bosses.cinder_colossus\",",
        "            sound_family: \"ashen_colossus\",\n            loot_table: \"common.loot_tables.creature.overworld.ashen_colossus\",",
    )
    text = text.replace(
        "            sound_family: \"starfall_herald\",\n            loot_table: \"common.loot_tables.bosses.starfall_archon\",",
        "            sound_family: \"starfall_herald\",\n            loot_table: \"common.loot_tables.creature.overworld.starfall_herald\",",
    )
    for cid, spec in NEW_CREATURES.items():
        if f'id: "{cid}"' in text:
            continue
        entry = (
            "        (\n"
            f'            id: "{cid}",\n'
            f'            name: "{spec["name"]}",\n'
            f'            body: "{spec["body"]}",\n'
            '            group: "wild/aggressive",\n'
            f'            archetype: "{spec["archetype"]}",\n'
            f'            model: "assets/voxygen/voxel/overworld_mobs/{cid}.vox",\n'
            f'            texture: "assets/voxygen/texture/overworld_mobs/{cid}.png",\n'
            f'            animation: "assets/common/overworld_art/animations/{cid}.ron",\n'
            f'            sound_family: "{spec["family"]}",\n'
            f'            loot_table: "{spec["loot"]}",\n'
            "        ),\n"
        )
        marker = "    ],\n    sounds: {"
        assert marker in text, "mob_art sounds marker missing"
        text = text.replace(marker, entry + marker, 1)
    # Sounds map entries for the new families and emberheart_titan.
    for family, clips in family_clips.items():
        if f"        {family}: (" in text:
            continue
        lines = [f"        {family}: ("]
        for clip in ["idle", "attack", "hurt", "death"]:
            f = ", ".join(f'"{x}"' for x in clips[clip])
            lines.append(f"            {clip}: [{f}],")
        lines.append("        ),\n")
        marker = "    sounds: {\n"
        text = text.replace(marker, marker + "\n".join(lines), 1)
    art_path.write_text(text, encoding="utf-8", newline="\n")

    # Update mythic_audio.ron with emberheart_titan and both new beasts.
    audio_path = ART / "mythic_audio.ron"
    audio = audio_path.read_text(encoding="utf-8")
    for cid, family in [
        ("emberheart_titan", "emberheart_titan"),
        ("regrowth_hydra", "regrowth_hydra"),
        ("ashborn_phoenix", "ashborn_phoenix"),
    ]:
        if f'id: "{cid}"' in audio:
            continue
        clips = family_clips[family]
        lines = [
            "        (",
            f'            id: "{cid}",',
            f'            sound_family: "{family}",',
            "            clips: {",
        ]
        for clip, files in clips.items():
            f = ", ".join(f'"{x}"' for x in files)
            lines.append(f"                {clip}: [{f}],")
        lines += ["            },", "        ),"]
        marker = "    ],\n    lair_ambience:"
        assert marker in audio, "mythic_audio creatures marker missing"
        audio = audio.replace(marker, "\n".join(lines) + "\n" + marker, 1)
    audio_path.write_text(audio, encoding="utf-8", newline="\n")

    # Update sfx.ron utterance blocks with full calls for every mythic voice.
    sfx = SFX.read_text(encoding="utf-8")
    voice_map = {
        "MobDragon": ("dragon", False),
        "MobWyrm": ("wyrm", True),
        "MobElderDragon": ("elder_dragon", True),
        "MobTroll": ("troll", False),
        "MobGriffin": ("griffin", True),
        "MobHydra": ("hydra", False),
        "MobPhoenix": ("phoenix", True),
        "MobTitan": ("titan", False),
        "MobLeviathan": ("leviathan", False),
        "MobAshenColossus": ("ashen_colossus", False),
        "MobStarfallHerald": ("starfall_herald", False),
        "MobEmberheartTitan": ("emberheart_titan", False),
        "MobRegrowthHydra": ("regrowth_hydra", False),
        "MobAshbornPhoenix": ("ashborn_phoenix", True),
    }

    def clip_list(family, clips):
        return [f"voxygen.audio.sfx.overworld_mobs.{family}_{c}" for c in clips]

    def build_block(kind, voice, files, threshold):
        body = ",\n".join(f'            "{x}"' for x in files)
        return f"    Utterance({kind}, {voice}): (\n        files: [\n{body},\n        ],\n        threshold: {threshold},\n    ),"

    for voice, (family, winged) in voice_map.items():
        move = "wingbeat" if winged else "footfall"
        blocks = {
            "Calm": (clip_list(family, ["idle_1", "idle_2", f"{move}_1"]), "2.0"),
            "Angry": (clip_list(family, ["roar_1", "attack_1", "attack_2", "phase_change_1"]), "1.0"),
            "Hurt": (clip_list(family, ["hurt_1"]), "0.5"),
            "Death": (clip_list(family, ["death_1"]), "0.5"),
        }
        for kind, (files, threshold) in blocks.items():
            block = build_block(kind, voice, files, threshold)
            pattern = re.compile(
                r"    Utterance\(" + kind + r", " + voice + r"\): \(\n(?:.*?\n)?    \),",
                re.S,
            )
            if pattern.search(sfx):
                sfx = pattern.sub(block, sfx, count=1)
            else:
                marker = "\n    //\n    // Material mining impacts"
                assert marker in sfx
                sfx = sfx.replace(marker, "\n" + block + marker, 1)
    for event, theme in [
        ("ThemeAshenColossus", "theme_ashen_colossus"),
        ("ThemeStarfallHerald", "theme_starfall_herald"),
    ]:
        if f"    {event}: (" in sfx:
            continue
        block = (
            f"    {event}: (\n"
            f'        files: ["voxygen.audio.sfx.overworld_mobs.{theme}"],\n'
            "        threshold: 1.0,\n"
            "    ),"
        )
        marker = "\n    //\n    // Material mining impacts"
        sfx = sfx.replace(marker, "\n" + block + marker, 1)
    SFX.write_text(sfx, encoding="utf-8", newline="\n")

    # Write the own animation file for emberheart_titan.
    if not (ANIM / "emberheart_titan.ron").exists():
        (ANIM / "emberheart_titan.ron").write_text(
            ma.animation_file("emberheart_titan", "biped_large", False),
            encoding="utf-8",
            newline="\n",
        )


def main():
    write_items()
    write_loot_entities_spawns()
    write_art_and_audio()
    print("Round 7 assets and manifests generated.")


if __name__ == "__main__":
    main()
