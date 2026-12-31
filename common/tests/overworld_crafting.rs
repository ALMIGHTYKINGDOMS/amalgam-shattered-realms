//! Headless checks for overworld crafting.
//!
//! Fails if a recipe has a bad input or output, if an ingredient has no way to
//! be gathered or crafted, if a block cannot be made or gathered, or if one of
//! the requested stations has no recipes of its own.

use std::collections::HashSet;
use veloren_common::{
    comp::{
        Item,
        item::ItemDefinitionIdOwned,
    },
    crafting::{
        CraftingStation, RecipeCategory, entries_for_category, entries_for_station,
        is_realm_item, overworld_sources, recipe_book_entries, source_for_item,
        RECIPE_GROUP_ITEM,
    },
    recipe::{RecipeBookManifest, RecipeInput, complete_recipe_book},
};

fn input_item_id(input: &RecipeInput) -> Option<String> {
    match input {
        RecipeInput::Item(def) => Some(def.id().to_owned()),
        RecipeInput::ListSameItem(defs) => defs.first().map(|def| def.id().to_owned()),
        RecipeInput::Tag(_) | RecipeInput::TagSameItem(_) => None,
    }
}

fn recipe_outputs(rbm: &RecipeBookManifest) -> HashSet<String> {
    rbm.iter()
        .map(|(_, recipe)| recipe.output.0.id().to_owned())
        .collect()
}

#[test]
fn every_recipe_has_valid_output_and_inputs() {
    let rbm = complete_recipe_book();
    let rbm = rbm.read();
    assert!(rbm.iter().count() > 400, "recipe book failed to load");
    for (key, recipe) in rbm.iter() {
        let output = recipe.output.0.id();
        assert!(recipe.output.1 > 0, "{key}: output quantity must be positive");
        assert!(
            Item::new_from_asset(output).is_ok(),
            "{key}: missing output item {output}"
        );
        assert!(!recipe.inputs.is_empty(), "{key}: recipe has no inputs");
        for (input, _amount, _is_component) in recipe.inputs() {
            let input_id = input_item_id(input)
                .unwrap_or_else(|| panic!("{key}: non-item recipe input"));
            assert!(
                Item::new_from_asset(&input_id).is_ok(),
                "{key}: missing input item {input_id}"
            );
        }
        if let Some(sprite) = recipe.craft_sprite {
            assert!(
                CraftingStation::from_sprite(sprite).is_some(),
                "{key}: unknown station sprite {sprite:?}"
            );
        }
    }
}

#[test]
fn every_recipe_ingredient_can_be_gathered_or_crafted() {
    let rbm = complete_recipe_book();
    let rbm = rbm.read();
    let outputs = recipe_outputs(&rbm);
    let sources = overworld_sources();
    assert!(!sources.is_empty(), "source table is empty");

    for item_id in sources.keys() {
        assert!(
            Item::new_from_asset(item_id).is_ok(),
            "source table lists missing item {item_id}"
        );
    }

    let mut missing = Vec::new();
    for (key, recipe) in rbm.iter() {
        for (input, _, _) in recipe.inputs() {
            let Some(input_id) = input_item_id(input) else {
                continue;
            };
            if outputs.contains(&input_id)
                || sources.contains_key(&input_id)
                || is_realm_item(&input_id)
            {
                continue;
            }
            missing.push((key.clone(), input_id));
        }
    }
    assert!(
        missing.is_empty(),
        "ingredients with no source: {missing:?}"
    );
}

#[test]
fn every_overworld_block_is_craftable_or_gatherable() {
    let rbm = complete_recipe_book();
    let rbm = rbm.read();
    let outputs = recipe_outputs(&rbm);
    let sources = overworld_sources();
    let blocks =
        Item::new_from_asset_glob("common.items.blocks.*").expect("block items directory");
    assert!(!blocks.is_empty(), "no block items found");
    for item in blocks {
        let ItemDefinitionIdOwned::Simple(id) = item.item_definition_id().to_owned() else {
            panic!("block item must have a simple id");
        };
        assert!(
            outputs.contains(&id) || sources.contains_key(&id),
            "block {id} has no recipe and no gathering source"
        );
    }
}

#[test]
fn every_requested_station_has_its_own_recipes() {
    let rbm = complete_recipe_book();
    let rbm = rbm.read();
    let mut sprites = HashSet::new();
    for station in CraftingStation::OVERWORLD {
        assert!(
            sprites.insert(station.sprite()),
            "station {} shares a sprite with another station",
            station.name()
        );
        let entries = entries_for_station(&rbm, station);
        assert!(
            !entries.is_empty(),
            "station {} has no recipes",
            station.name()
        );
        for entry in entries {
            assert_eq!(entry.station, Some(station));
            assert!(!entry.ingredients.is_empty());
        }
    }
}

#[test]
fn recipe_book_has_every_browse_category() {
    let rbm = complete_recipe_book();
    let rbm = rbm.read();
    for category in RecipeCategory::BROWSE {
        let entries = entries_for_category(&rbm, category);
        assert!(
            !entries.is_empty(),
            "recipe book category {} is empty",
            category.name()
        );
    }
    let entries = recipe_book_entries(&rbm);
    assert_eq!(
        entries.len(),
        rbm.iter().count(),
        "recipe book must list every recipe once"
    );
}

#[test]
fn overworld_recipe_group_teaches_all_new_recipes() {
    let group = Item::new_from_asset_expect(RECIPE_GROUP_ITEM);
    let veloren_common::comp::item::ItemKind::RecipeGroup { recipes } = &*group.kind() else {
        panic!("overworld recipe item must be a recipe group");
    };
    let rbm = complete_recipe_book();
    let rbm = rbm.read();
    assert!(!recipes.is_empty());
    for key in recipes {
        let recipe = rbm
            .get(key)
            .unwrap_or_else(|| panic!("group lists unknown recipe {key}"));
        assert!(
            recipe
                .craft_sprite
                .and_then(CraftingStation::from_sprite)
                .is_some(),
            "{key} has no station"
        );
    }
}

#[test]
fn source_lookup_works_for_raw_materials() {
    assert!(source_for_item("common.items.mineral.ore.iron").is_some());
    assert!(source_for_item("common.items.log.wood").is_some());
    assert!(source_for_item("common.items.flowers.blue").is_some());
    assert!(source_for_item("common.items.food.sage").is_some());
    assert!(source_for_item("common.items.blocks.ice").is_some());
}
