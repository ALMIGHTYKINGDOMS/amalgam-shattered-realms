//! Headless check that every sprite gather source names a spawn that world
//! generation can place.

use common::crafting::{overworld_source_spawns, overworld_sources};
use common::terrain::SpriteKind;
use veloren_world::layer::gather_spawn_sprites;

fn sprite_by_name(name: &str) -> Option<SpriteKind> {
    gather_spawn_sprites()
        .into_iter()
        .find(|sprite| format!("{sprite:?}") == name)
}

#[test]
fn every_sprite_gather_source_is_placed_by_world_generation() {
    let sources = overworld_sources();
    let spawns = overworld_source_spawns();
    let mut errors = Vec::new();
    for (item_id, _kind) in sources {
        let spawn = &spawns[item_id];
        let name = if let Some(name) = spawn.strip_prefix("cave_ore:") {
            if !spawn_matches(&format!("cave_ore:{name}"), &spawn) {
                errors.push(format!("{item_id}: bad spawn {spawn}"));
                continue;
            }
            name
        } else if let Some(name) = spawn.strip_prefix("sprite:") {
            name
        } else {
            continue;
        };
        if sprite_by_name(name).is_none() {
            errors.push(format!(
                "{item_id}: spawn {spawn} does not name a sprite placed by world generation"
            ));
        }
    }
    assert!(errors.is_empty(), "unplaced sprite sources:\n{}", errors.join("\n"));
}

fn spawn_matches(a: &str, b: &str) -> bool { a == b }

#[test]
fn cave_ores_and_cave_mushrooms_are_real_drops() {
    use common::comp::Item;
    // Every ore and gem item must come from a cave ore sprite.
    let spawns = overworld_source_spawns();
    for ore in [
        "iron", "copper", "tin", "coal", "cobalt", "silver", "gold", "bloodstone",
    ] {
        let item = format!("common.items.mineral.ore.{ore}");
        let spawn = spawns
            .get(&item)
            .unwrap_or_else(|| panic!("{item}: no source"));
        assert!(
            spawn.starts_with("cave_ore:"),
            "{item}: expected a cave ore spawn, got {spawn}"
        );
    }
    for gem in ["amethyst", "ruby", "sapphire", "emerald", "topaz", "diamond"] {
        let item = format!("common.items.mineral.gem.{gem}");
        let spawn = spawns
            .get(&item)
            .unwrap_or_else(|| panic!("{item}: no source"));
        assert!(
            spawn.starts_with("cave_ore:"),
            "{item}: expected a cave ore spawn, got {spawn}"
        );
    }
    // Cave mushroom sprites must give the mushroom item; the old cave plants
    // (glow mushroom) had no loot spec before.
    for sprite in [
        SpriteKind::GlowMushroom,
        SpriteKind::CaveMushroom,
        SpriteKind::CeilingMushroom,
        SpriteKind::LushMushroom,
    ] {
        let spec = sprite
            .default_loot_spec()
            .unwrap_or_else(|| panic!("{sprite:?}: collectable"))
            .unwrap_or_else(|| panic!("{sprite:?}: has loot"));
        let _ = &spec;
        let items = spec.to_items().expect("valid loot spec");
        assert!(
            items.iter().any(|(_, item)| {
                use common::comp::inventory::item::ItemDesc;
                item.item_definition_id().itemdef_id() == Some("common.items.food.mushroom")
            }),
            "{sprite:?}: does not drop a mushroom"
        );
    }
    let mushroom = Item::new_from_asset("common.items.food.mushroom").unwrap();
    assert!(mushroom.item_definition_id().itemdef_id().is_some());
}

#[test]
fn overworld_logs_and_plants_have_world_spawns() {
    let spawns = overworld_source_spawns();
    for item in [
        "common.items.log.wood",
        "common.items.log.hardwood",
        "common.items.log.ironwood",
        "common.items.log.frostwood",
        "common.items.log.eldwood",
        "common.items.log.bamboo",
    ] {
        let spawn = spawns
            .get(item)
            .unwrap_or_else(|| panic!("{item}: no source"));
        let name = spawn.strip_prefix("sprite:").unwrap_or(spawn);
        assert!(
            sprite_by_name(name).is_some(),
            "{item}: spawn {spawn} not placed by world generation"
        );
    }
}
