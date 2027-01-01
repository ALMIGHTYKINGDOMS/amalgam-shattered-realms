"""Generate mythic hunt gear, new parts, recipes and item text.

Run from the repository root:
    python scripts/generate_mythic_gear.py

Adds 3 hunt parts, 13 gear/food items and 14 recipes with real stats. Updates
loot tables, the item i18n manifest and English item text.
"""

from __future__ import annotations

from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ITEMS = ROOT / "assets" / "common" / "items"
MANIFEST = ROOT / "assets" / "common" / "item_i18n_manifest.ron"
RECIPES = ROOT / "assets" / "common" / "overworld_crafting_recipes.ron"
FTL = ROOT / "assets" / "voxygen" / "i18n" / "en" / "item" / "items" / "crafting.ftl"

INGREDIENTS = {
    "common.items.crafting_ing.animal_misc.hydra_scale": (
        "crafting_ing/animal_misc/hydra_scale.ron",
        "Hydra Scale",
        "A thick green-black scale from a swamp hydra. Cut heads cannot regrow from a burned scale wound.",
    ),
    "common.items.crafting_ing.animal_misc.phoenix_ember": (
        "crafting_ing/animal_misc/phoenix_ember.ron",
        "Phoenix Ember",
        "A live ember that fell from an ember phoenix. It stays warm for years.",
    ),
    "common.items.crafting_ing.animal_misc.titan_plate": (
        "crafting_ing/animal_misc/titan_plate.ron",
        "Titan Plate",
        "A slab of living stone armour broken from an ancient titan.",
    ),
}


def tool_item(item_id, path, name, desc, kind, quality, power, effect_power, speed, hands="One", energy=1.0, buff=1.0):
    text = f'''ItemDef(
    legacy_name: "{name}",
    legacy_description: "{desc}",
    kind: Tool((
        kind: {kind},
        hands: {hands},
        stats: (
            equip_time_secs: 0.3,
            power: {power},
            effect_power: {effect_power},
            speed: {speed},
            range: 1.0,
            energy_efficiency: {energy},
            buff_strength: {buff},
        ),
    )),
    quality: {quality},
    tags: [],
    ability_spec: None,
)
'''
    (ITEMS / path).write_text(text, encoding="utf-8", newline="\n")


def armor_item(item_id, path, name, desc, kind, quality, protection, poise, energy_max=0.0, precision=0.0, stealth=0.0):
    text = f'''ItemDef(
    legacy_name: "{name}",
    legacy_description: "{desc}",
    kind: Armor((
        kind: {kind},
        stats: Direct((
            protection: Some(Normal({protection})),
            poise_resilience: Some(Normal({poise})),
            energy_max: Some({energy_max}),
            precision_power: Some({precision}),
            stealth: Some({stealth}),
        )),
    )),
    seam_traits: [],
    quality: {quality},
    tags: [],
)
'''
    (ITEMS / path).write_text(text, encoding="utf-8", newline="\n")


def food_item(item_id, path, name, desc, kind, saturation, regen, quality):
    text = f'''ItemDef(
    legacy_name: "{name}",
    legacy_description: "{desc}",
    kind: Consumable(
        kind: {kind},
        effects: All([
            Buff((
                kind: Saturation,
                data: (
                    strength: {saturation},
                    duration: Some(12),
                ),
                cat_ids: [],
            )),
            Buff((
                kind: Regeneration,
                data: (
                    strength: {regen},
                    duration: Some(45),
                ),
                cat_ids: [],
            )),
        ])
    ),
    quality: {quality},
    tags: [Food],
)
'''
    (ITEMS / path).write_text(text, encoding="utf-8", newline="\n")


def charm_item(item_id, path, name, desc, kind, strength, quality, buff_kind="Flame"):
    text = f'''ItemDef(
    legacy_name: "{name}",
    legacy_description: "{desc}",
    kind: Consumable(
        kind: {kind},
        effects: All([
            Buff((
                kind: {buff_kind},
                data: (
                    strength: {strength},
                    duration: Some(40),
                    secondary_duration: Some(8),
                ),
                cat_ids: [RemoveOnAttack],
            )),
        ])
    ),
    quality: {quality},
    tags: [Charm],
)
'''
    (ITEMS / path).write_text(text, encoding="utf-8", newline="\n")


def main():
    (ITEMS / "mythic").mkdir(parents=True, exist_ok=True)
    new_items = {}

    # New hunt parts.
    for item_id, (path, name, desc) in INGREDIENTS.items():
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
        (ITEMS / path).write_text(text, encoding="utf-8", newline="\n")
        new_items[item_id] = ("ingredient", name, desc)

    # Weapons and armour made from the hunt.
    gear = [
        ("common.items.mythic.griffin_greatsword", "tool", "Griffin Greatsword", "A two-handed blade fletched with griffin wing feathers. It cuts with the speed of a dive.", "Sword", "Epic", 2.05, 1.15, 0.78, "Two", 0.9, 1.1),
        ("common.items.mythic.hydra_spear", "tool", "Hydrasbane Spear", "A long spear tipped with hydra scale. The venom on the edge burns deep.", "Spear", "Epic", 1.85, 1.2, 0.85, "Two", 0.95, 1.15),
        ("common.items.mythic.phoenix_blade", "tool", "Phoenix Ember Blade", "A sword quenched in phoenix embers. It stays hot long after the strike.", "Sword", "Legendary", 2.25, 1.35, 0.8, "One", 0.9, 1.2),
        ("common.items.mythic.dragonfire_maul", "tool", "Dragonfire Maul", "A heavy maul forged from dragonfire ingots and titan plate.", "Hammer", "Legendary", 2.55, 1.4, 0.66, "Two", 0.8, 1.25),
        ("common.items.mythic.titan_breaker", "tool", "Titanbreaker Maul", "A world-shaking hammer built from a titan's own armour plate.", "Hammer", "Legendary", 2.7, 1.45, 0.62, "Two", 0.8, 1.3),
        ("common.items.mythic.starfall_staff", "tool", "Starfall Staff", "A staff crowned with the Starfall Herald's sigil. It calls cold starlight.", "Staff", "Legendary", 2.1, 1.6, 1.05, "Two", 1.1, 1.25),
    ]
    for item_id, _kind, name, desc, tool_kind, quality, power, effect, speed, hands, energy, buff in gear:
        path = "mythic/" + item_id.rsplit(".", 1)[1] + ".ron"
        tool_item(item_id, path, name, desc, tool_kind, quality, power, effect, speed, hands, energy, buff)
        new_items[item_id] = ("tool", name, desc)

    armor = [
        ("common.items.mythic.griffin_chestguard", "Griffin Chestguard", "Light storm-grey feather armour. It turns claws and arrows aside.", "Chest", "Epic", 11.0, 7.5, 4.0, 0.05, 0.03),
        ("common.items.mythic.hydra_leggings", "Hydra Scale Leggings", "Overlapping hydra scales that shed poison and blade alike.", "Pants", "Epic", 8.0, 6.0, 2.0, 0.0, 0.0),
        ("common.items.mythic.dragonfire_cuirass", "Dragonfire Cuirass", "A cuirass of dragonfire ingot and elder dragon scale. It glows at the seams.", "Chest", "Legendary", 17.0, 12.0, 3.0, 0.0, -0.01),
        ("common.items.mythic.titan_plate_chest", "Titan Plate Chestplate", "Living stone plate from an ancient titan. Very heavy, very hard to break.", "Chest", "Legendary", 21.0, 16.0, 2.0, 0.0, -0.02),
        ("common.items.mythic.warden_pauldrons", "Bridge Warden Pauldrons", "Heavy iron ward stones bound into shoulder armour. River magic keeps them cool.", "Shoulder", "Legendary", 7.0, 5.5, 1.0, 0.0, 0.0),
        ("common.items.mythic.ashen_crown", "Crown of Ash", "A crown reforged from the Ashen Colossus's broken crest. Embers drift from it.", "Head", "Legendary", 5.5, 4.0, 5.0, 0.03, 0.0),
        ("common.items.mythic.starfall_ring", "Starfall Signet", "A pale ring cut from the Starfall Sigil. It sharpens aim and stores starlight.", "Ring", "Legendary", 0.0, 0.0, 8.0, 0.12, 0.02),
    ]
    for item_id, name, desc, kind, quality, prot, poise, emax, prec, stealth in armor:
        path = "mythic/" + item_id.rsplit(".", 1)[1] + ".ron"
        armor_item(item_id, path, name, desc, kind, quality, prot, poise, emax, prec, stealth)
        new_items[item_id] = ("armor", name, desc)

    # Food and charms.
    food = [
        ("common.items.mythic.phoenix_ration", "Phoenix Ember Skewer", "Roasted meat basted in phoenix ember. It heals and feeds for a long march.", "ComplexFood", 9.0, 1.2, "Epic"),
        ("common.items.mythic.dragon_egg_feast", "Dragon Egg Feast", "A lair egg cooked with herbs. Royal food with a strong healing warmth.", "ComplexFood", 14.0, 1.8, "Legendary"),
    ]
    for item_id, name, desc, kind, sat, regen, quality in food:
        path = "mythic/" + item_id.rsplit(".", 1)[1] + ".ron"
        food_item(item_id, path, name, desc, kind, sat, regen, quality)
        new_items[item_id] = ("food", name, desc)

    charm_item("common.items.mythic.warden_charm", "mythic/warden_charm.ron", "Bridge Warden Charm", "A ward stone on a cord. It guards the wearer against river and rock.", "Charm", 0.35, "Legendary", "ProtectingWard")
    new_items["common.items.mythic.warden_charm"] = ("charm", "Bridge Warden Charm", "A ward stone on a cord. It guards the wearer against river and rock.")

    # Dragonfire ingot intermediate item and recipe.
    ingot_text = '''ItemDef(
    legacy_name: "Dragonfire Ingot",
    legacy_description: "A glowing ingot smelted from dragonfire ore and phoenix ember.",
    kind: Ingredient(
        descriptor: "Dragonfire Ingot",
    ),
    quality: Legendary,
    tags: [MaterialKind(Metal)],
)
'''
    (ITEMS / "mythic" / "dragonfire_ingot.ron").write_text(ingot_text, encoding="utf-8", newline="\n")
    new_items["common.items.mythic.dragonfire_ingot"] = ("ingredient", "Dragonfire Ingot", "A glowing ingot smelted from dragonfire ore and phoenix ember.")

    # 14 recipes with real inputs and a recipe era.
    recipes = [
        ("mythic_griffin_greatsword", "common.items.mythic.griffin_greatsword", [("common.items.crafting_ing.animal_misc.griffin_feather", 4), ("common.items.crafting_ing.animal_misc.griffin_talon", 2), ("common.items.mineral.ingot.steel", 2)], "Iron", "Anvil"),
        ("mythic_griffin_chestguard", "common.items.mythic.griffin_chestguard", [("common.items.crafting_ing.animal_misc.griffin_feather", 6), ("common.items.crafting_ing.leather.thick_leather", 3)], "Iron", "Loom"),
        ("mythic_hydra_leggings", "common.items.mythic.hydra_leggings", [("common.items.crafting_ing.animal_misc.hydra_scale", 5), ("common.items.crafting_ing.leather.thick_leather", 2)], "Iron", "Loom"),
        ("mythic_hydra_spear", "common.items.mythic.hydra_spear", [("common.items.crafting_ing.animal_misc.hydra_scale", 3), ("common.items.crafting_ing.animal_misc.hydra_venom", 2), ("common.items.mineral.ingot.iron", 2)], "Iron", "Anvil"),
        ("mythic_phoenix_blade", "common.items.mythic.phoenix_blade", [("common.items.crafting_ing.animal_misc.phoenix_ember", 3), ("common.items.mineral.ingot.steel", 2)], "Steel", "Anvil"),
        ("mythic_phoenix_ration", "common.items.mythic.phoenix_ration", [("common.items.crafting_ing.animal_misc.phoenix_ember", 1), ("common.items.food.meat.tough_raw", 1)], "Iron", "CookingPot"),
        ("mythic_dragonfire_ingot", "common.items.mythic.dragonfire_ingot", [("common.items.mineral.ore.dragonfire", 2), ("common.items.crafting_ing.animal_misc.phoenix_ember", 1)], "Steel", "Anvil"),
        ("mythic_dragonfire_cuirass", "common.items.mythic.dragonfire_cuirass", [("common.items.mythic.dragonfire_ingot", 3), ("common.items.crafting_ing.hide.dragon_scale", 4)], "Steel", "Anvil"),
        ("mythic_dragonfire_maul", "common.items.mythic.dragonfire_maul", [("common.items.mythic.dragonfire_ingot", 4), ("common.items.crafting_ing.animal_misc.titan_plate", 1)], "Steel", "Anvil"),
        ("mythic_dragon_egg_feast", "common.items.mythic.dragon_egg_feast", [("common.items.crafting_ing.animal_misc.dragon_egg", 1), ("common.items.food.egg", 2)], "Steel", "CookingPot"),
        ("mythic_titan_plate_chest", "common.items.mythic.titan_plate_chest", [("common.items.crafting_ing.animal_misc.titan_plate", 4), ("common.items.crafting_ing.leather.thick_leather", 2)], "Arcane", "Anvil"),
        ("mythic_titan_breaker", "common.items.mythic.titan_breaker", [("common.items.crafting_ing.animal_misc.titan_plate", 3), ("common.items.crafting_ing.animal_misc.titan_core", 1)], "Arcane", "Anvil"),
        ("mythic_warden_pauldrons", "common.items.mythic.warden_pauldrons", [("common.items.crafting_ing.animal_misc.bridge_warden", 1), ("common.items.crafting_ing.hide.rugged_hide", 1), ("common.items.mineral.ingot.iron", 2)], "Iron", "Anvil"),
        ("mythic_warden_charm", "common.items.mythic.warden_charm", [("common.items.crafting_ing.animal_misc.bridge_warden", 1), ("common.items.crafting_ing.animal_misc.bone", 2)], "Iron", "CraftingBench"),
        ("mythic_ashen_crown", "common.items.mythic.ashen_crown", [("common.items.crafting_ing.animal_misc.crown_of_ash", 1), ("common.items.mythic.dragonfire_ingot", 2)], "Arcane", "Anvil"),
        ("mythic_starfall_ring", "common.items.mythic.starfall_ring", [("common.items.crafting_ing.animal_misc.starfall_sigil", 1), ("common.items.mythic.dragonfire_ingot", 2)], "Arcane", "Anvil"),
        ("mythic_starfall_staff", "common.items.mythic.starfall_staff", [("common.items.crafting_ing.animal_misc.starfall_sigil", 1), ("common.items.crafting_ing.animal_misc.titan_core", 1)], "Arcane", "Anvil"),
    ]
    rtext = RECIPES.read_text(encoding="utf-8")
    if "mythic_griffin_greatsword" not in rtext:
        block = []
        for key, output, inputs, era, sprite in recipes:
            block += [
                f'    "{key}": (',
                f'        output: ("{output}", 1),',
                "        inputs: [",
            ]
            for item, amount in inputs:
                block.append(f'            (Item("{item}"), {amount}, false),')
            block += [
                "        ],",
                f"        era: {era},",
                f"        craft_sprite: Some({sprite}),",
                "    ),",
            ]
        assert rtext.rstrip().endswith("}")
        rtext = rtext.rstrip()[:-1] + "\n".join(block) + "\n}\n"
        RECIPES.write_text(rtext, encoding="utf-8", newline="\n")

    # Item i18n manifest entries.
    mtext = MANIFEST.read_text(encoding="utf-8")
    added = []
    for item_id, (_kind, name, _desc) in new_items.items():
        if f'"{item_id}"' in mtext:
            continue
        key = "mythic-" + item_id.replace("common.items.", "").replace("_", "-").replace(".", "-")
        added += [
            "        Simple(",
            f'            "{item_id}",',
            f'        ): "{key}",',
        ]
    if added:
        marker = "map: {"
        idx = mtext.find(marker)
        assert idx != -1
        idx += len(marker)
        mtext = mtext[:idx] + "\n" + "\n".join(added) + mtext[idx:]
        MANIFEST.write_text(mtext, encoding="utf-8", newline="\n")

    # English item names and descriptions.
    ftext = FTL.read_text(encoding="utf-8")
    fadd = []
    for item_id, (_kind, name, desc) in new_items.items():
        key = "mythic-" + item_id.replace("common.items.", "").replace("_", "-").replace(".", "-")
        if f"{key} = " in ftext:
            continue
        fadd += [f"{key} = {name}", f"    .desc = {desc}", ""]
    if fadd:
        FTL.write_text(ftext.rstrip() + "\n\n" + "\n".join(fadd), encoding="utf-8", newline="\n")

    # Drop the new parts from their beasts.
    loot_updates = {
        "assets/common/loot_tables/creature/overworld/swamp_hydra.ron": ("hydra_venom", '        MultiDrop(Item("common.items.crafting_ing.animal_misc.hydra_scale"), 1, 2),\n'),
        "assets/common/loot_tables/creature/overworld/ember_phoenix.ron": ("phoenix_ash", '        MultiDrop(Item("common.items.crafting_ing.animal_misc.phoenix_ember"), 1, 2),\n'),
        "assets/common/loot_tables/creature/overworld/ancient_titan.ron": ("titan_core", '        MultiDrop(Item("common.items.crafting_ing.animal_misc.titan_plate"), 1, 2),\n'),
    }
    for rel, (anchor, line) in loot_updates.items():
        p = ROOT / rel
        t = p.read_text(encoding="utf-8")
        if "hydra_scale" in t or "phoenix_ember" in t or "titan_plate" in t:
            continue
        lines = t.splitlines(keepends=True)
        out = []
        for ln in lines:
            out.append(ln)
            if anchor in ln:
                out.append(line)
        p.write_text("".join(out), encoding="utf-8", newline="\n")

    print(f"Wrote {len(new_items)} items and {len(recipes)} recipes.")


if __name__ == "__main__":
    main()
