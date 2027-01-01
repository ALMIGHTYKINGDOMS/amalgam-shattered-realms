//! Headless check that every gather source names a spawn that exists.
//!
//! Sprite spawns (`sprite:` and `cave_ore:`) are checked by the world crate
//! test `gather_sources`. Loot tables, trade lists, terrain blocks, survival
//! crops and fish are checked here.

use std::{fs, path::PathBuf};
use veloren_common::{
    comp::Item,
    crafting::{GatherSource, overworld_source_spawns, overworld_sources},
    crops_food,
    fishing::{self, WaterKind},
};

fn repo_root() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..") }

#[test]
fn every_source_names_a_real_spawn() {
    let sources = overworld_sources();
    let spawns = overworld_source_spawns();
    assert_eq!(sources.len(), spawns.len(), "every source needs a spawn id");
    assert!(!sources.is_empty());
    let root = repo_root();
    let mut errors = Vec::new();

    for (item_id, kind) in sources {
        let spawn = spawns
            .get(item_id)
            .unwrap_or_else(|| panic!("{item_id}: no spawn id"));
        assert!(
            Item::new_from_asset(item_id).is_ok(),
            "{item_id}: source lists a missing item"
        );
        if let Some(rest) = spawn.strip_prefix("loot:") {
            let path = root.join("assets/common/loot_tables").join(format!("{rest}.ron"));
            match fs::read_to_string(&path) {
                Ok(text) if text.contains(item_id) => {}
                Ok(_) => errors.push(format!("{item_id}: loot table {rest} does not list it")),
                Err(_) => errors.push(format!("{item_id}: missing loot table {rest}")),
            }
        } else if let Some(rest) = spawn.strip_prefix("trade:") {
            let path = root.join("assets/common").join(format!("{rest}.ron"));
            match fs::read_to_string(&path) {
                Ok(text) if text.contains(item_id) => {}
                Ok(_) => errors.push(format!("{item_id}: trade list {rest} does not list it")),
                Err(_) => errors.push(format!("{item_id}: missing trade list {rest}")),
            }
        } else if let Some(block) = spawn.strip_prefix("terrain:") {
            let text = fs::read_to_string(root.join("common/src/terrain/block.rs"))
                .expect("block.rs readable");
            let needle = format!("BlockKind::{}", capitalize(block));
            if !text.contains(&needle) {
                errors.push(format!("{item_id}: unknown terrain block {block}"));
            }
        } else if let Some(rest) = spawn.strip_prefix("seed:") {
            let (realm, crop) = split_crop(rest);
            match crops_food::data().realm(realm).and_then(|r| {
                r.crops.iter().find(|c| c.id == crop)
            }) {
                Some(crop_def) => {
                    use crops_food::SeedSource;
                    if !crop_def.seed_sources.contains(&SeedSource::GrassDrop)
                        && !crop_def.seed_sources.contains(&SeedSource::VillageFarmPlot)
                        && !crop_def.seed_sources.contains(&SeedSource::RealmNode)
                    {
                        errors.push(format!("{item_id}: crop {realm}/{crop} has no seed source"));
                    }
                }
                None => errors.push(format!("{item_id}: unknown survival crop {realm}/{crop}")),
            }
        } else if let Some(rest) = spawn.strip_prefix("crop:") {
            let (realm, crop) = split_crop(rest);
            if crops_food::data()
                .realm(realm)
                .and_then(|r| r.crops.iter().find(|c| c.id == crop))
                .is_none()
            {
                errors.push(format!("{item_id}: unknown survival crop {realm}/{crop}"));
            }
        } else if let Some(rest) = spawn.strip_prefix("fish:") {
            if rest == "any" {
                if fishing::all_fish().is_empty() {
                    errors.push(format!("{item_id}: no fish table"));
                }
            } else {
                match WaterKind::from_key(rest) {
                    Some(water) if !fishing::fish_for_water(water).is_empty() => {}
                    Some(_) => errors.push(format!("{item_id}: no fish in water {rest}")),
                    None => errors.push(format!("{item_id}: unknown water {rest}")),
                }
                if item_id.starts_with("common.items.food.fish.")
                    && fishing::fish_by_item_id(item_id).is_none()
                {
                    errors.push(format!("{item_id}: fish item is not in the fish table"));
                }
            }
        } else if spawn.starts_with("sprite:") || spawn.starts_with("cave_ore:") {
            // Checked by veloren-world's gather_sources test.
        } else {
            errors.push(format!("{item_id}: unknown spawn id {spawn}"));
        }
        let inferred = match kind {
            GatherSource::OreDeposit => "cave_ore:",
            GatherSource::Tree | GatherSource::WildPlant | GatherSource::Gather => "sprite:",
            GatherSource::LootDrop | GatherSource::AnimalDrop | GatherSource::ForageDrop => "loot:",
            GatherSource::Trade => "trade:",
            GatherSource::Terrain => "terrain:",
            GatherSource::FarmCrop => "",
            GatherSource::Fishing => "fish:",
        };
        if !inferred.is_empty() && !spawn.starts_with(inferred) {
            // FarmCrop can be seed or crop; Gnarling/Legoom are loot now.
            if !(matches!(kind, GatherSource::FarmCrop)
                && (spawn.starts_with("seed:") || spawn.starts_with("crop:")))
            {
                errors.push(format!("{item_id}: kind {kind:?} has spawn {spawn}"));
            }
        }
    }
    assert!(errors.is_empty(), "bad gather sources:\n{}", errors.join("\n"));
}

fn split_crop(rest: &str) -> (&str, &str) {
    rest.split_once('/').unwrap_or((rest, ""))
}

fn capitalize(s: &str) -> String {
    s.split('_')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<String>>()
        .concat()
}
