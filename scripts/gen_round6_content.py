#!/usr/bin/env python3
"""Generate Round 6 mythic gear items, loot tables and i18n entries."""
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def write(rel, text):
    path = ROOT / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def title(item_id):
    return " ".join(w.capitalize() for w in item_id.split("_"))


# New gear pieces: (item_id, name, kind, body)
GEAR = [
    (
        "drake_ember_maul",
        "Drake Ember Maul",
        """ItemDef(
    legacy_name: "Drake Ember Maul",
    legacy_description: "A heavy maul plated with drake scale. Each blow leaves a coal-hot bruise.",
    kind: Tool((
        kind: Hammer,
        hands: Two,
        stats: (
            equip_time_secs: 0.35,
            power: 2.25,
            effect_power: 1.2,
            speed: 0.72,
            range: 1.0,
            energy_efficiency: 0.85,
            buff_strength: 1.15,
        ),
    )),
    quality: Epic,
    tags: [],
    ability_spec: None,
)""",
    ),
    (
        "drake_scale_harness",
        "Drake Scale Harness",
        """ItemDef(
    legacy_name: "Drake Scale Harness",
    legacy_description: "Overlapping red-brown drake scales strapped across the chest.",
    kind: Armor((
        kind: Chest,
        stats: Direct((
            protection: Some(Normal(13.5)),
            poise_resilience: Some(Normal(8.0)),
            energy_max: Some(2.0),
            precision_power: Some(0.02),
            stealth: Some(0.0),
        )),
    )),
    quality: Epic,
    tags: [],
)""",
    ),
    (
        "drake_heart_charm",
        "Drake Heart Charm",
        """ItemDef(
    legacy_name: "Drake Heart Charm",
    legacy_description: "A warm coal charm cut from a drake's chest. It steels the wearer against flame.",
    kind: Consumable(
        kind: Charm,
        effects: All([
            Buff((
                kind: ProtectingWard,
                data: (
                    strength: 0.32,
                    duration: Some(36),
                    secondary_duration: Some(8),
                ),
                cat_ids: [RemoveOnAttack],
            )),
        ])
    ),
    quality: Epic,
    tags: [Charm],
)""",
    ),
    (
        "wyrm_frost_glaive",
        "Wyrm Frost Glaive",
        """ItemDef(
    legacy_name: "Wyrm Frost Glaive",
    legacy_description: "A long glaive with a blade of blue ice. It bites with the cold of high passes.",
    kind: Tool((
        kind: Spear,
        hands: Two,
        stats: (
            equip_time_secs: 0.3,
            power: 1.95,
            effect_power: 1.3,
            speed: 0.88,
            range: 1.25,
            energy_efficiency: 0.92,
            buff_strength: 1.05,
        ),
    )),
    quality: Epic,
    tags: [],
    ability_spec: None,
)""",
    ),
    (
        "wyrm_scale_hauberk",
        "Wyrm Scale Hauberk",
        """ItemDef(
    legacy_name: "Wyrm Scale Hauberk",
    legacy_description: "Pale wyrm scales linked into a cold, light hauberk.",
    kind: Armor((
        kind: Chest,
        stats: Direct((
            protection: Some(Normal(12.5)),
            poise_resilience: Some(Normal(7.0)),
            energy_max: Some(5.0),
            precision_power: Some(0.04),
            stealth: Some(0.02),
        )),
    )),
    quality: Epic,
    tags: [],
)""",
    ),
    (
        "wyrm_fang_pendant",
        "Wyrm Fang Pendant",
        """ItemDef(
    legacy_name: "Wyrm Fang Pendant",
    legacy_description: "A curved frost-white fang hung on a silver cord.",
    kind: Consumable(
        kind: Charm,
        effects: All([
            Buff((
                kind: ProtectingWard,
                data: (
                    strength: 0.38,
                    duration: Some(42),
                    secondary_duration: Some(10),
                ),
                cat_ids: [RemoveOnAttack],
            )),
        ])
    ),
    quality: Epic,
    tags: [Charm],
)""",
    ),
    (
        "elder_dragon_greatblade",
        "Elder Dragon Greatblade",
        """ItemDef(
    legacy_name: "Elder Dragon Greatblade",
    legacy_description: "A black greatblade forged in an elder dragon's hoard. It carries old fire.",
    kind: Tool((
        kind: Sword,
        hands: Two,
        stats: (
            equip_time_secs: 0.4,
            power: 2.45,
            effect_power: 1.35,
            speed: 0.7,
            range: 1.1,
            energy_efficiency: 0.8,
            buff_strength: 1.25,
        ),
    )),
    quality: Legendary,
    tags: [],
    ability_spec: None,
)""",
    ),
    (
        "elder_dragon_wing_mail",
        "Elder Dragon Wing Mail",
        """ItemDef(
    legacy_name: "Elder Dragon Wing Mail",
    legacy_description: "A dark mantle of elder dragon wing-hide, warm to the touch.",
    kind: Armor((
        kind: Shoulder,
        stats: Direct((
            protection: Some(Normal(15.0)),
            poise_resilience: Some(Normal(9.5)),
            energy_max: Some(6.0),
            precision_power: Some(0.03),
            stealth: Some(0.0),
        )),
    )),
    quality: Legendary,
    tags: [],
)""",
    ),
    (
        "elder_dragon_eye",
        "Elder Dragon Eye",
        """ItemDef(
    legacy_name: "Elder Dragon Eye",
    legacy_description: "A slit-pupil dragon eye set in gold. It watches the wearer's back.",
    kind: Consumable(
        kind: Charm,
        effects: All([
            Buff((
                kind: ProtectingWard,
                data: (
                    strength: 0.46,
                    duration: Some(50),
                    secondary_duration: Some(12),
                ),
                cat_ids: [RemoveOnAttack],
            )),
        ])
    ),
    quality: Legendary,
    tags: [Charm],
)""",
    ),
    (
        "troll_bridge_club",
        "Troll Bridge Club",
        """ItemDef(
    legacy_name: "Bridge Troll Club",
    legacy_description: "A knotted bridge timber studded with river stone. Simple and very heavy.",
    kind: Tool((
        kind: Hammer,
        hands: Two,
        stats: (
            equip_time_secs: 0.45,
            power: 2.0,
            effect_power: 1.05,
            speed: 0.68,
            range: 0.95,
            energy_efficiency: 0.95,
            buff_strength: 1.2,
        ),
    )),
    quality: Epic,
    tags: [],
    ability_spec: None,
)""",
    ),
    (
        "troll_hide_belt",
        "Troll Hide Belt",
        """ItemDef(
    legacy_name: "Troll Hide Belt",
    legacy_description: "A thick troll-hide belt with river-bone buckles.",
    kind: Armor((
        kind: Legs,
        stats: Direct((
            protection: Some(Normal(10.5)),
            poise_resilience: Some(Normal(9.0)),
            energy_max: Some(1.0),
            precision_power: Some(0.01),
            stealth: Some(0.04),
        )),
    )),
    quality: Epic,
    tags: [],
)""",
    ),
    (
        "troll_tooth_charm",
        "Troll Tooth Charm",
        """ItemDef(
    legacy_name: "Troll Tooth Charm",
    legacy_description: "A river-worn troll tooth on rawhide. It makes the wearer hard to knock down.",
    kind: Consumable(
        kind: Charm,
        effects: All([
            Buff((
                kind: ProtectingWard,
                data: (
                    strength: 0.34,
                    duration: Some(44),
                    secondary_duration: Some(9),
                ),
                cat_ids: [RemoveOnAttack],
            )),
        ])
    ),
    quality: Epic,
    tags: [Charm],
)""",
    ),
    (
        "griffin_talon_trinket",
        "Griffin Talon Trinket",
        """ItemDef(
    legacy_name: "Griffin Talon Trinket",
    legacy_description: "Three hooked griffin talons bound in storm-grey cord.",
    kind: Consumable(
        kind: Charm,
        effects: All([
            Buff((
                kind: ProtectingWard,
                data: (
                    strength: 0.3,
                    duration: Some(38),
                    secondary_duration: Some(8),
                ),
                cat_ids: [RemoveOnAttack],
            )),
        ])
    ),
    quality: Epic,
    tags: [Charm],
)""",
    ),
    (
        "hydra_venom_flask",
        "Hydra Venom Flask",
        """ItemDef(
    legacy_name: "Hydra Venom Flask",
    legacy_description: "A sealed flask of green hydra venom that coats the wearer's guard.",
    kind: Consumable(
        kind: Charm,
        effects: All([
            Buff((
                kind: ProtectingWard,
                data: (
                    strength: 0.36,
                    duration: Some(40),
                    secondary_duration: Some(9),
                ),
                cat_ids: [RemoveOnAttack],
            )),
        ])
    ),
    quality: Epic,
    tags: [Charm],
)""",
    ),
    (
        "phoenix_feather_mantle",
        "Phoenix Feather Mantle",
        """ItemDef(
    legacy_name: "Phoenix Feather Mantle",
    legacy_description: "A light mantle of phoenix feathers that never quite cools.",
    kind: Armor((
        kind: Back,
        stats: Direct((
            protection: Some(Normal(9.0)),
            poise_resilience: Some(Normal(5.5)),
            energy_max: Some(8.0),
            precision_power: Some(0.06),
            stealth: Some(0.05),
        )),
    )),
    quality: Legendary,
    tags: [],
)""",
    ),
    (
        "phoenix_ember_ring",
        "Phoenix Ember Ring",
        """ItemDef(
    legacy_name: "Phoenix Ember Ring",
    legacy_description: "A ring of red gold with a living ember caught in the setting.",
    kind: Consumable(
        kind: Charm,
        effects: All([
            Buff((
                kind: ProtectingWard,
                data: (
                    strength: 0.4,
                    duration: Some(44),
                    secondary_duration: Some(10),
                ),
                cat_ids: [RemoveOnAttack],
            )),
        ])
    ),
    quality: Legendary,
    tags: [Charm],
)""",
    ),
    (
        "titan_core_sigil",
        "Titan Core Sigil",
        """ItemDef(
    legacy_name: "Titan Core Sigil",
    legacy_description: "A stone sigil cut with a titan core. It steadies the ground under the wearer.",
    kind: Consumable(
        kind: Charm,
        effects: All([
            Buff((
                kind: ProtectingWard,
                data: (
                    strength: 0.52,
                    duration: Some(56),
                    secondary_duration: Some(12),
                ),
                cat_ids: [RemoveOnAttack],
            )),
        ])
    ),
    quality: Legendary,
    tags: [Charm],
)""",
    ),
    (
        "leviathan_tide_trident",
        "Leviathan Tide Trident",
        """ItemDef(
    legacy_name: "Leviathan Tide Trident",
    legacy_description: "A three-pronged trident of sea bone and blue steel. It pulls like a tide.",
    kind: Tool((
        kind: Spear,
        hands: Two,
        stats: (
            equip_time_secs: 0.32,
            power: 2.1,
            effect_power: 1.4,
            speed: 0.8,
            range: 1.35,
            energy_efficiency: 0.9,
            buff_strength: 1.1,
        ),
    )),
    quality: Legendary,
    tags: [],
    ability_spec: None,
)""",
    ),
    (
        "leviathan_scale_coat",
        "Leviathan Scale Coat",
        """ItemDef(
    legacy_name: "Leviathan Scale Coat",
    legacy_description: "A long coat of deep-sea plates that sheds water and blades alike.",
    kind: Armor((
        kind: Chest,
        stats: Direct((
            protection: Some(Normal(14.0)),
            poise_resilience: Some(Normal(9.0)),
            energy_max: Some(7.0),
            precision_power: Some(0.03),
            stealth: Some(0.02),
        )),
    )),
    quality: Legendary,
    tags: [],
)""",
    ),
    (
        "leviathan_pearl_amulet",
        "Leviathan Pearl Amulet",
        """ItemDef(
    legacy_name: "Leviathan Pearl Amulet",
    legacy_description: "A black pearl on a strand of sea silk. It carries the calm of deep water.",
    kind: Consumable(
        kind: Charm,
        effects: All([
            Buff((
                kind: ProtectingWard,
                data: (
                    strength: 0.44,
                    duration: Some(48),
                    secondary_duration: Some(11),
                ),
                cat_ids: [RemoveOnAttack],
            )),
        ])
    ),
    quality: Legendary,
    tags: [Charm],
)""",
    ),
]

for item_id, name, body in GEAR:
    write(f"assets/common/items/mythic/{item_id}.ron", body + "\n")

# Secret boss dedicated loot tables.
secret_tables = {
    "ashen_colossus": """[
    (1.0, All([
        Item("common.items.boss_drops.realm_shard_cinder"),
        Item("common.items.crafting_ing.animal_misc.crown_of_ash"),
        Item("common.items.mythic.drake_heart_charm"),
        MultiDrop(LootTable("common.loot_tables.armor.hide.rawhide"), 2, 3),
        MultiDrop(Item("common.items.consumable.potion_minor"), 2, 4),
        Item("common.items.crafting_ing.leather.thick_leather"),
    ])),
]
""",
    "starfall_herald": """[
    (1.0, All([
        Item("common.items.boss_drops.realm_shard_starfall"),
        Item("common.items.crafting_ing.animal_misc.starfall_sigil"),
        Item("common.items.mineral.gem.amethyst"),
        MultiDrop(LootTable("common.loot_tables.armor.hide.rawhide"), 4, 6),
        MultiDrop(Item("common.items.consumable.potion_minor"), 4, 6),
        Item("common.items.mineral.gem.diamond"),
    ])),
]
""",
}
for name, body in secret_tables.items():
    write(f"assets/common/loot_tables/creature/overworld/{name}.ron", body)

# Ripe crop and breakable block loot tables.
crops = [
    "beet",
    "cabbage",
    "carrot",
    "onion",
    "potato",
    "pumpkin",
    "tomato",
    "wheat",
]
crop_items = [f"common.items.overworld_library.crop_{c}_ripe" for c in crops]
for crop, item in zip(crops, crop_items):
    write(
        f"assets/common/loot_tables/crops/{crop}.ron",
        f"""[
    (1.0, All([
        MultiDrop(Item("{item}"), 1, 1),
    ])),
]
""",
    )

block_items = []
for path in sorted((ROOT / "assets/common/items/blocks").glob("*.ron")):
    stem = path.stem
    item = f"common.items.blocks.{stem}"
    block_items.append(item)
    write(
        f"assets/common/loot_tables/blocks/{stem}.ron",
        f"""[
    (1.0, All([
        MultiDrop(Item("{item}"), 1, 1),
    ])),
]
""",
    )

# Item i18n manifest and English strings for new items.
manifest_path = ROOT / "assets/common/item_i18n_manifest.ron"
manifest = manifest_path.read_text(encoding="utf-8")
entries = "".join(
    f'        Simple(\n            "common.items.mythic.{item_id}",\n        ): "mythic-mythic-{item_id.replace("_", "-")}",\n'
    for item_id, _, _ in GEAR
)
manifest = manifest.replace("map: {\n", "map: {\n" + entries, 1)
manifest_path.write_text(manifest, encoding="utf-8")

ftl_path = ROOT / "assets/voxygen/i18n/en/item/items/crafting.ftl"
ftl = ftl_path.read_text(encoding="utf-8")
if not ftl.endswith("\n"):
    ftl += "\n"
for item_id, name, _ in GEAR:
    key = f"mythic-mythic-{item_id.replace('_', '-')}"
    if f"{key} = " not in ftl:
        ftl += f"\n{key} = {name}\n    .desc = A mythic set piece made from the beast that guards it.\n"
ftl_path.write_text(ftl, encoding="utf-8")

# Add new loot items to trading coverage so every loot-table item has a price.
new_items = crop_items + block_items + [
    "common.items.mythic.drake_heart_charm",
    "common.items.mythic.griffin_talon_trinket",
]
trading_files = sorted((ROOT / "assets/common/trading").glob("*.ron"))
trading_text = "\n".join(p.read_text(encoding="utf-8") for p in trading_files)
unsellable_path = ROOT / "assets/common/trading/unsellable_materials.ron"
unsellable = unsellable_path.read_text(encoding="utf-8")
missing = [item for item in new_items if f'"{item}"' not in trading_text]
if missing:
    addition = "".join(f'    (1.0, Item("{item}")),\n' for item in missing)
    idx = unsellable.rfind("]")
    unsellable = unsellable[:idx] + addition + unsellable[idx:]
    unsellable_path.write_text(unsellable, encoding="utf-8")

# Entity configs point at the secret bosses' own loot tables.
for name, table in [
    ("ashen_colossus", "common.loot_tables.creature.overworld.ashen_colossus"),
    ("starfall_herald", "common.loot_tables.creature.overworld.starfall_herald"),
]:
    p = ROOT / f"assets/common/entity/bosses/{name}.ron"
    text = p.read_text(encoding="utf-8")
    import re
    text = re.sub(r'loot: LootTable\("[^"]+"\)', f'loot: LootTable("{table}")', text)
    p.write_text(text, encoding="utf-8")

print(f"gear={len(GEAR)} crops={len(crops)} blocks={len(block_items)} trading_added={len(missing)}")
