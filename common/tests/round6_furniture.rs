//! Round 6 furniture checks: all 103 pieces are craftable from the crafting
//! list, placeable from the build page, breakable back into their own item,
//! and every functional bed, light and storage piece works.

use std::collections::HashSet;
use veloren_common::{
    comp::{
        Body, Health, Item,
        inventory::item::ItemKind,
    },
    overworld_blocks,
    overworld_round6_furniture::{
        BED_REST_HEAL_FRACTION, FurnitureCategory, FurnitureFunction, bed_rest_heal,
        decoration_pieces, functional_pieces, furniture_pieces, storage_tier_for_block,
        storage_tier_for_item,
    },
    player_storage::StorageTier,
    recipe::complete_recipe_book,
};

#[test]
fn furniture_pieces_cover_all_103_with_function_partition() {
    let pieces = furniture_pieces();
    assert_eq!(pieces.len(), 103, "expected all 103 furniture pieces");
    let mut ids = HashSet::new();
    let mut block_ids = HashSet::new();
    let mut item_ids = HashSet::new();
    for piece in pieces {
        assert!(ids.insert(piece.id), "duplicate furniture id {}", piece.id);
        assert!(
            block_ids.insert(piece.block_id),
            "duplicate block id {}",
            piece.block_id
        );
        assert!(
            item_ids.insert(piece.item_id),
            "duplicate item id {}",
            piece.item_id
        );
        let def = overworld_blocks::block_by_id(piece.block_id)
            .unwrap_or_else(|| panic!("missing block def {}", piece.block_id));
        assert_eq!(def.item_id.as_deref(), Some(piece.item_id));
        assert!(!piece.name.is_empty());
        assert!(
            Item::new_from_asset(piece.item_id).is_ok(),
            "missing item asset {}",
            piece.item_id
        );
        let block = overworld_blocks::block_placement_for_item(piece.item_id)
            .unwrap_or_else(|| panic!("piece {} has no block placement", piece.id));
        assert_eq!(
            overworld_blocks::id_for_block(block),
            Some(piece.block_id),
            "placement roundtrip for {}",
            piece.id
        );
    }
    let functional: Vec<_> = functional_pieces().collect();
    let decoration: Vec<_> = decoration_pieces().collect();
    assert_eq!(functional.len() + decoration.len(), 103);
    let rest = pieces
        .iter()
        .filter(|p| p.function == FurnitureFunction::Rest)
        .count();
    let light = pieces
        .iter()
        .filter(|p| p.function == FurnitureFunction::Light)
        .count();
    let storage = pieces
        .iter()
        .filter(|p| p.function == FurnitureFunction::Storage)
        .count();
    let deco = pieces
        .iter()
        .filter(|p| p.function == FurnitureFunction::Decoration)
        .count();
    assert_eq!(rest, 11, "8 beds + 3 camp cots");
    assert_eq!(light, 5, "5 metal lanterns");
    assert_eq!(storage, 24, "crates, barrels, shelves, bookshelves, wardrobes, dressers");
    assert_eq!(deco, 63);
    assert_eq!(functional.len(), rest + light + storage);
    assert_eq!(decoration.len(), deco);
}

#[test]
fn all_furniture_is_in_the_crafting_list_with_real_recipes() {
    let rbm = complete_recipe_book();
    let rbm = rbm.read();
    let group_item = Item::new_from_asset_expect(overworld_blocks::RECIPE_GROUP_ITEM);
    let group_recipes: Vec<String> = match &*group_item.kind() {
        ItemKind::RecipeGroup { recipes } => recipes.clone(),
        other => panic!("overworld library recipe item is not a RecipeGroup: {other:?}"),
    };
    assert!(!group_recipes.is_empty());
    for piece in furniture_pieces() {
        let (recipe_key, recipe) = rbm
            .iter()
            .find(|(_, recipe)| recipe.output.0.id() == piece.item_id)
            .unwrap_or_else(|| {
                panic!(
                    "furniture {} ({}) is missing from the crafting recipe book",
                    piece.id, piece.item_id
                )
            });
        assert!(
            recipe.output.1 >= 1,
            "furniture {} recipe outputs nothing",
            piece.id
        );
        assert!(
            recipe.inputs().len() > 0,
            "furniture {} recipe has no ingredients",
            piece.id
        );
        assert!(
            recipe.craft_sprite.is_some(),
            "furniture {} recipe has no crafting station",
            piece.id
        );
        assert!(
            group_recipes.iter().any(|key| key == recipe_key),
            "furniture {} recipe {} is not in the overworld library recipe group",
            piece.id,
            recipe_key
        );
    }
}

#[test]
fn all_furniture_places_and_breaks_back_into_its_own_item() {
    for piece in furniture_pieces() {
        let block = overworld_blocks::block_placement_for_item(piece.item_id)
            .unwrap_or_else(|| panic!("{} cannot be placed from its item", piece.id));
        assert_eq!(
            overworld_blocks::id_for_block(block),
            Some(piece.block_id),
            "{} placed block does not identify as its block id",
            piece.id
        );
        let rule = block
            .mining_rule()
            .unwrap_or_else(|| panic!("{} placed block cannot be mined", piece.id));
        assert_eq!(
            rule.drop,
            Some(piece.item_id),
            "{} must break back into its own item",
            piece.id
        );
        assert!(rule.required_hits >= 1);
        let direct = overworld_blocks::mining_rule_for_block(block)
            .unwrap_or_else(|| panic!("{} missing library mining rule", piece.id));
        assert_eq!(direct.drop, Some(piece.item_id));
    }
}

#[test]
fn furniture_light_pieces_glow_and_other_pieces_do_not() {
    for piece in furniture_pieces() {
        let block = overworld_blocks::block_placement_for_item(piece.item_id).expect("block");
        if piece.function == FurnitureFunction::Light {
            assert_eq!(
                overworld_blocks::glow_for_block(block),
                Some(overworld_blocks::GLOW_LEVEL),
                "light furniture {} does not glow",
                piece.id
            );
            assert_eq!(
                block.get_glow(),
                Some(overworld_blocks::GLOW_LEVEL),
                "placed block for {} has no detected light",
                piece.id
            );
        } else {
            assert_eq!(
                overworld_blocks::glow_for_block(block),
                None,
                "non-light furniture {} should not glow",
                piece.id
            );
            assert_eq!(block.get_glow(), None, "{}", piece.id);
        }
    }
}

#[test]
fn furniture_storage_pieces_open_real_storage_and_others_do_not() {
    let mut storage_count = 0;
    for piece in furniture_pieces() {
        let block = overworld_blocks::block_placement_for_item(piece.item_id).expect("block");
        let tier = storage_tier_for_item(piece.item_id);
        if piece.function == FurnitureFunction::Storage {
            storage_count += 1;
            let tier = tier.unwrap_or_else(|| panic!("storage piece {} has no tier", piece.id));
            assert_eq!(
                StorageTier::from_block(block),
                Some(tier),
                "storage piece {} is not recognized by StorageTier::from_block",
                piece.id
            );
            assert_eq!(storage_tier_for_block(block), Some(tier));
            assert!(tier.capacity() >= 12);
            if piece.category == FurnitureCategory::Crate
                || piece.category == FurnitureCategory::Barrel
            {
                assert_eq!(tier, StorageTier::SmallCrate, "{}", piece.id);
            } else {
                assert_eq!(tier, StorageTier::Locker, "{}", piece.id);
            }
        } else {
            assert_eq!(tier, None, "{} is not storage", piece.id);
            assert_eq!(
                StorageTier::from_block(block),
                None,
                "{} must not open storage",
                piece.id
            );
        }
    }
    assert_eq!(storage_count, 24);
}

#[test]
fn furniture_bed_rest_heals_and_other_pieces_do_not() {
    let mut health = Health::new(Body::default());
    let max = health.maximum();
    assert!(max > 0.0);
    for piece in furniture_pieces() {
        let block = overworld_blocks::block_placement_for_item(piece.item_id).expect("block");
        health.set_fraction(0.25);
        if piece.function == FurnitureFunction::Rest {
            let before = health.current();
            let healed = bed_rest_heal(block, &mut health)
                .unwrap_or_else(|| panic!("bed {} does not heal", piece.id));
            assert!(healed > 0.0, "bed {} healed nothing", piece.id);
            assert!(
                (health.current() - before - healed).abs() < 0.01,
                "bed {} returned the wrong healed amount",
                piece.id
            );
            let expected = (max * 0.25 + max * BED_REST_HEAL_FRACTION).min(max);
            assert!((health.current() - expected).abs() < 1.0, "{}", piece.id);
            // Already at full health: resting succeeds but heals 0.
            health.set_fraction(1.0);
            assert_eq!(bed_rest_heal(block, &mut health), Some(0.0), "{}", piece.id);
        } else {
            assert_eq!(
                bed_rest_heal(block, &mut health),
                None,
                "{} is not a bed and must not heal",
                piece.id
            );
        }
    }
    // A dead entity does not heal from a bed.
    let bed = overworld_blocks::block_placement_for_item(
        "common.items.overworld_library.bed_blue",
    )
    .expect("bed");
    let mut dead = Health::new(Body::default());
    dead.is_dead = true;
    assert_eq!(bed_rest_heal(bed, &mut dead), None);
}
