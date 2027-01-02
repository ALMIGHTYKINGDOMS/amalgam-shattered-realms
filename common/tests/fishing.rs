//! Headless checks for fishing: 15 fish, rarity by water type, cast/bite/reel,
//! cooking at the cooking pot, and an item, icon and text for every fish.

use std::{collections::HashSet, fs, path::PathBuf};
use veloren_common::{
    comp::Item,
    fishing::{
        self, Catch, FishRarity, FishingPhase, FishingSession, ReelOutcome, WaterKind,
    },
    recipe::complete_recipe_book,
    terrain::SpriteKind,
};

fn root() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..") }

#[test]
fn fifteen_fish_with_rarity_by_water_type() {
    let fish = fishing::all_fish();
    assert_eq!(fish.len(), 15, "expected 15 fish");
    let ids: HashSet<_> = fish.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids.len(), 15, "fish ids must be unique");

    for water in WaterKind::ALL {
        let pool = fishing::fish_for_water(water);
        assert!(!pool.is_empty(), "{water:?}: no fish");
        let rarities: HashSet<FishRarity> = pool.iter().map(|f| f.rarity).collect();
        assert!(
            rarities.len() >= 2,
            "{water:?}: fish must have more than one rarity"
        );
    }
    // Each rarity appears in the required water types.
    assert!(fish_for(WaterKind::River, FishRarity::Rare));
    assert!(fish_for(WaterKind::Lake, FishRarity::Rare));
    assert!(fish_for(WaterKind::Sea, FishRarity::Epic));
    assert!(fish_for(WaterKind::CavePool, FishRarity::Epic));
    for fish in fish {
        assert!(fish.raw_saturation > 0.0);
        assert!(fish.cooked_saturation > fish.raw_saturation);
    }
}

fn fish_for(water: WaterKind, rarity: FishRarity) -> bool {
    fishing::all_fish()
        .iter()
        .any(|f| f.water == water && f.rarity == rarity)
}

#[test]
fn every_fish_has_item_icon_and_text() {
    let root = root();
    let image_manifest =
        fs::read_to_string(root.join("assets/voxygen/item_image_manifest.ron")).unwrap();
    let i18n_manifest =
        fs::read_to_string(root.join("assets/common/item_i18n_manifest.ron")).unwrap();
    let en_text =
        fs::read_to_string(root.join("assets/voxygen/i18n/en/item/items/fishing.ftl")).unwrap();
    for fish in fishing::all_fish() {
        for cooked in [false, true] {
            let item_id = fishing::fish_item_id(&fish.id, cooked);
            assert!(
                Item::new_from_asset(&item_id).is_ok(),
                "{item_id}: item asset missing"
            );
            let label = if cooked {
                format!("{}_cooked", fish.id)
            } else {
                fish.id.clone()
            };
            let vox_path = root.join(format!(
                "assets/voxygen/voxel/item/food/fish/{label}.vox"
            ));
            assert!(vox_path.is_file(), "{item_id}: icon file missing");
            assert!(
                image_manifest.contains(&format!("\"{item_id}\"")),
                "{item_id}: no item image manifest entry"
            );
            let key = format!("fish-{label}");
            assert!(
                i18n_manifest.contains(&format!("Simple(\"{item_id}\"): \"{key}\"")),
                "{item_id}: no i18n manifest entry"
            );
            assert!(en_text.contains(&format!("{key} = ")), "{key}: no name text");
            assert!(
                en_text
                    .lines()
                    .zip(en_text.lines().skip(1))
                    .any(|(name, desc)| name.starts_with(&format!("{key} = "))
                        && desc.starts_with("    .desc = ")),
                "{key}: no description"
            );
        }
        let (found, cooked) = fishing::fish_by_item_id(&fishing::fish_item_id(&fish.id, true))
            .expect("cooked fish lookup");
        assert_eq!(found.id, fish.id);
        assert!(cooked);
    }
}

#[test]
fn cast_bite_and_short_reel() {
    let session = FishingSession::cast(WaterKind::River, 10.0, 2.5).unwrap();
    assert_eq!(session.phase_at(10.5), FishingPhase::Waiting);
    assert!(!session.is_biting(10.5));
    // Reel too early spooks the fish.
    let (done, outcome) = session.reel(11.0, 0.5);
    assert_eq!(outcome, ReelOutcome::TooEarly);
    assert_eq!(done.phase, FishingPhase::Done);
    let (_, again) = done.reel(12.5, 0.5);
    assert_eq!(again, ReelOutcome::Ended);

    // Wait for the bite, then reel inside the short window.
    let session = FishingSession::cast(WaterKind::Lake, 10.0, 2.5).unwrap();
    assert_eq!(session.phase_at(12.5), FishingPhase::Biting);
    assert!(session.is_biting(13.0));
    assert!(!session.is_biting(15.0));
    let (_, outcome) = session.reel(13.0, 0.5);
    let catch = match outcome {
        ReelOutcome::Catch(catch) => catch,
        other => panic!("expected a catch, got {other:?}"),
    };
    assert!(Item::new_from_asset(catch.item_id()).is_ok());
    // After the window the fish gets away.
    let (_, outcome) = session.reel(15.0, 0.5);
    assert_eq!(outcome, ReelOutcome::TooLate);
}

#[test]
fn water_type_changes_the_catch_table() {
    let mut river = HashSet::new();
    let mut sea = HashSet::new();
    for i in 0..100 {
        let roll = (i as f32 + 0.5) / 100.0;
        for water in WaterKind::ALL {
            let catch = fishing::pick_catch(water, roll);
            if let Catch::Fish(id) = catch {
                let fish = fishing::fish(id).expect("fish exists");
                assert_eq!(fish.water, water, "{id} caught in wrong water {water:?}");
                if water == WaterKind::River {
                    river.insert(id);
                }
                if water == WaterKind::Sea {
                    sea.insert(id);
                }
            }
        }
    }
    assert!(river.contains("river_pike"));
    assert!(sea.contains("storm_marlin"));
    assert!(!sea.contains("river_pike"));
    // Bycatch gives generic raw fish meat.
    assert_eq!(
        fishing::pick_catch(WaterKind::River, 0.05).item_id(),
        fishing::BYCATCH_ITEM
    );
}

#[test]
fn raw_fish_cook_at_the_cooking_pot() {
    let rbm = complete_recipe_book();
    let rbm = rbm.read();
    for fish in fishing::all_fish() {
        let raw = fishing::fish_item_id(&fish.id, false);
        let cooked = fishing::fish_item_id(&fish.id, true);
        let mut found = false;
        for (key, recipe) in rbm.iter() {
            if recipe.output.0.id() == cooked {
                if key.starts_with("ocean_life_") {
                    // Ocean cooking recipes turn boss drops into cooked fish.
                    continue;
                }
                assert_eq!(
                    recipe.craft_sprite,
                    Some(SpriteKind::CookingPot),
                    "{key}: fish must cook at the cooking pot"
                );
                assert_eq!(recipe.output.1, 1, "{key}: one cooked fish");
                assert!(
                    recipe
                        .inputs
                        .iter()
                        .any(|(input, amount, _)| {
                            matches!(input, veloren_common::recipe::RecipeInput::Item(def) if def.id() == raw)
                                && *amount == 1
                        }),
                    "{key}: must use raw fish {raw}"
                );
                found = true;
            }
        }
        assert!(found, "{cooked}: no cooking pot recipe");
    }
    // The fishing rod is craftable.
    assert!(
        rbm.iter().any(|(_, r)| r.output.0.id() == "common.items.weapons.tool.fishing_rod"),
        "fishing rod has no recipe"
    );
}
