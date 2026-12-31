use super::*;
use crate::comp::{
    Item,
    inventory::{slot::ArmorSlot, test_helpers::get_test_bag},
    item::ItemDefinitionId,
};
use lazy_static::lazy_static;
use std::borrow::Cow;
lazy_static! {
    static ref TEST_ITEMS: Vec<Item> = vec![Item::new_from_asset_expect(
        "common.items.debug.admin_stick"
    ),];
}

/// Attempting to push into a full inventory should return the same item.
#[test]
fn push_full() {
    let msm = &MaterialStatManifest::load().read();
    let ability_map = &AbilityMap::load().read();
    let mut inv = Inventory {
        slots: TEST_ITEMS
            .iter()
            .map(|a| Some(a.duplicate(ability_map, msm)))
            .collect(),
        loadout: LoadoutBuilder::empty().build(),
        overflow_items: vec![],
        recipe_book: RecipeBook::default(),
    };
    assert_eq!(
        inv.push(TEST_ITEMS[0].duplicate(ability_map, msm))
            .unwrap_err(),
        (TEST_ITEMS[0].duplicate(ability_map, msm), None)
    )
}

/// Attempting to push a series into a full inventory should return them all.
#[test]
fn push_all_full() {
    let msm = &MaterialStatManifest::load().read();
    let ability_map = &AbilityMap::load().read();
    let mut inv = Inventory {
        slots: TEST_ITEMS
            .iter()
            .map(|a| Some(a.duplicate(ability_map, msm)))
            .collect(),
        loadout: LoadoutBuilder::empty().build(),
        overflow_items: vec![],
        recipe_book: RecipeBook::default(),
    };
    let Error::Full(leftovers) = inv
        .push_all(
            TEST_ITEMS
                .iter()
                .map(|item| item.duplicate(ability_map, msm)),
        )
        .expect_err("Pushing into a full inventory somehow worked!");
    assert_eq!(
        leftovers,
        TEST_ITEMS
            .iter()
            .map(|item| item.duplicate(ability_map, msm))
            .collect::<Vec<_>>()
    )
}

/// Attempting to push uniquely into an inventory containing all the items
/// should work fine.
#[test]
fn push_unique_all_full() {
    let msm = &MaterialStatManifest::load().read();
    let ability_map = &AbilityMap::load().read();
    let mut inv = Inventory {
        slots: TEST_ITEMS
            .iter()
            .map(|a| Some(a.duplicate(ability_map, msm)))
            .collect(),
        loadout: LoadoutBuilder::empty().build(),
        overflow_items: vec![],
        recipe_book: RecipeBook::default(),
    };
    inv.push_all_unique(
        TEST_ITEMS
            .iter()
            .map(|item| item.duplicate(ability_map, msm)),
    )
    .expect("Pushing unique items into an inventory that already contains them didn't work!");
}

/// Attempting to push uniquely into an inventory containing all the items
/// should work fine.
#[test]
fn push_all_empty() {
    let msm = &MaterialStatManifest::load().read();
    let ability_map = &AbilityMap::load().read();
    let mut inv = Inventory {
        slots: vec![None, None],
        loadout: LoadoutBuilder::empty().build(),
        overflow_items: vec![],
        recipe_book: RecipeBook::default(),
    };
    inv.push_all(
        TEST_ITEMS
            .iter()
            .map(|item| item.duplicate(ability_map, msm)),
    )
    .expect("Pushing items into an empty inventory didn't work!");
}

/// Attempting to push uniquely into an inventory containing all the items
/// should work fine.
#[test]
fn push_all_unique_empty() {
    let msm = &MaterialStatManifest::load().read();
    let ability_map = &AbilityMap::load().read();
    let mut inv = Inventory {
        slots: vec![None, None],
        loadout: LoadoutBuilder::empty().build(),
        overflow_items: vec![],
        recipe_book: RecipeBook::default(),
    };
    inv.push_all_unique(
        TEST_ITEMS
            .iter()
            .map(|item| item.duplicate(ability_map, msm)),
    )
    .expect("Pushing unique items into an empty inventory that didn't contain them didn't work!");
}

#[test]
fn free_slots_minus_equipped_item_items_only_present_in_equipped_bag_slots() {
    let msm = &MaterialStatManifest::load().read();
    let ability_map = &AbilityMap::load().read();
    let mut inv = Inventory::with_empty();

    let bag = get_test_bag(18);
    let bag1_slot = EquipSlot::Armor(ArmorSlot::Bag1);
    inv.loadout
        .swap(bag1_slot, Some(bag.duplicate(ability_map, msm)), Time(0.0));

    assert!(inv.insert_at(InvSlotId::new(15, 0), bag).unwrap().is_none());

    let result = inv.free_slots_minus_equipped_item(bag1_slot);

    // All of the base inventory slots are empty and the equipped bag slots are
    // ignored
    assert_eq!(36, result);
}

#[test]
fn free_slots_minus_equipped_item() {
    let msm = &MaterialStatManifest::load().read();
    let ability_map = &AbilityMap::load().read();
    let mut inv = Inventory::with_empty();

    let bag = get_test_bag(18);
    let bag1_slot = EquipSlot::Armor(ArmorSlot::Bag1);
    inv.loadout
        .swap(bag1_slot, Some(bag.duplicate(ability_map, msm)), Time(0.0));
    inv.loadout.swap(
        EquipSlot::Armor(ArmorSlot::Bag2),
        Some(bag.duplicate(ability_map, msm)),
        Time(0.0),
    );

    assert!(inv.insert_at(InvSlotId::new(16, 0), bag).unwrap().is_none());

    let result = inv.free_slots_minus_equipped_item(bag1_slot);

    // All of the base 36 inventory slots are empty, the first equipped bag is
    // ignored, and the second equipped bag has 17 free slots (so, 36 + 17)
    assert_eq!(53, result);
}

#[test]
fn get_slot_range_for_equip_slot() {
    let mut inv = Inventory::with_empty();
    let bag = get_test_bag(18);
    let bag1_slot = EquipSlot::Armor(ArmorSlot::Bag1);
    inv.loadout.swap(bag1_slot, Some(bag), Time(0.0));

    let result = inv.get_slot_range_for_equip_slot(bag1_slot).unwrap();

    assert_eq!(36..54, result);
}

#[test]
fn can_swap_equipped_bag_into_empty_inv_slot_1_free_slot() {
    can_swap_equipped_bag_into_empty_inv_slot(1, InvSlotId::new(0, 17), true);
}

#[test]
fn can_swap_equipped_bag_into_empty_inv_slot_0_free_slots() {
    can_swap_equipped_bag_into_empty_inv_slot(0, InvSlotId::new(0, 17), false);
}

#[test]
fn can_swap_equipped_bag_into_empty_inv_slot_provided_by_equipped_bag() {
    can_swap_equipped_bag_into_empty_inv_slot(1, InvSlotId::new(15, 0), true);
}

fn can_swap_equipped_bag_into_empty_inv_slot(
    free_slots: u16,
    inv_slot_id: InvSlotId,
    expected_result: bool,
) {
    let mut inv = Inventory::with_empty();

    inv.replace_loadout_item(
        EquipSlot::Armor(ArmorSlot::Bag1),
        Some(get_test_bag(18)),
        Time(0.0),
    );

    fill_inv_slots(&mut inv, 18 - free_slots);

    let result = inv.can_swap(inv_slot_id, EquipSlot::Armor(ArmorSlot::Bag1));

    assert_eq!(expected_result, result);
}

#[test]
fn can_swap_equipped_bag_into_only_empty_slot_provided_by_itself_should_return_true() {
    let mut inv = Inventory::with_empty();

    inv.replace_loadout_item(
        EquipSlot::Armor(ArmorSlot::Bag1),
        Some(get_test_bag(18)),
        Time(0.0),
    );

    fill_inv_slots(&mut inv, 35);

    let result = inv.can_swap(InvSlotId::new(15, 17), EquipSlot::Armor(ArmorSlot::Bag1));

    assert!(result);
}

#[test]
fn unequip_items_both_hands() {
    let msm = &MaterialStatManifest::load().read();
    let ability_map = &AbilityMap::load().read();
    let mut inv = Inventory::with_empty();

    let sword = Item::new_from_asset_expect("common.items.weapons.sword.starter");

    inv.replace_loadout_item(
        EquipSlot::ActiveMainhand,
        Some(sword.duplicate(ability_map, msm)),
        Time(0.0),
    );
    inv.replace_loadout_item(
        EquipSlot::InactiveMainhand,
        Some(sword.duplicate(ability_map, msm)),
        Time(0.0),
    );

    // Fill all inventory slots except one
    fill_inv_slots(&mut inv, 35);

    let result = inv.unequip(EquipSlot::ActiveMainhand, Time(0.0));
    // We have space in the inventory, so this should have unequipped
    assert_eq!(None, inv.equipped(EquipSlot::ActiveMainhand));
    assert_eq!(36, inv.populated_slots());
    assert!(result.is_ok());

    let result = inv
        .unequip(EquipSlot::InactiveMainhand, Time(0.0))
        .unwrap_err();
    assert_eq!(SlotError::InventoryFull, result);

    // There is no more space in the inventory, so this should still be equipped
    assert_eq!(&sword, inv.equipped(EquipSlot::InactiveMainhand).unwrap());

    // Verify inventory
    assert_eq!(inv.slots[35], Some(sword));
    assert_eq!(inv.free_slots(), 0);
}

#[test]
fn equip_replace_already_equipped_item() {
    let msm = &MaterialStatManifest::load().read();
    let ability_map = &AbilityMap::load().read();
    let boots = Item::new_from_asset_expect("common.items.testing.test_boots");

    let starting_sandles = Some(Item::new_from_asset_expect(
        "common.items.armor.misc.foot.sandals",
    ));

    let mut inv = Inventory::with_empty();
    inv.push(boots.duplicate(ability_map, msm)).unwrap();
    inv.replace_loadout_item(
        EquipSlot::Armor(ArmorSlot::Feet),
        starting_sandles
            .as_ref()
            .map(|item| item.duplicate(ability_map, msm)),
        Time(0.0),
    );

    let _ = inv.equip(InvSlotId::new(0, 0), Time(0.0), ability_map, msm);

    // We should now have the testing boots equipped
    assert_eq!(
        &boots,
        inv.equipped(EquipSlot::Armor(ArmorSlot::Feet)).unwrap()
    );

    // Verify inventory
    assert_eq!(&inv.slots[0], &starting_sandles,);
    assert_eq!(inv.populated_slots(), 1);
}

/// Regression test for a panic that occurred when swapping an equipped bag
/// for a bag that exists in an inventory slot that will no longer exist
/// after equipping it (because the equipped bag is larger)
#[test]
fn equip_equipping_smaller_bag_from_last_slot_of_big_bag() {
    let mut inv = Inventory::with_empty();

    const LARGE_BAG_ID: &str = "common.items.testing.test_bag_18_slot";
    let small_bag = get_test_bag(9);
    let large_bag = Item::new_from_asset_expect(LARGE_BAG_ID);

    assert!(
        inv.loadout
            .swap(
                EquipSlot::Armor(ArmorSlot::Bag1),
                Some(large_bag),
                Time(0.0)
            )
            .is_none()
    );

    inv.insert_at(InvSlotId::new(15, 15), small_bag).unwrap();

    let result = inv.swap(
        Slot::Equip(EquipSlot::Armor(ArmorSlot::Bag1)),
        Slot::Inventory(InvSlotId::new(15, 15)),
        Time(0.0),
    );

    assert_eq!(
        inv.get(InvSlotId::new(0, 0)).unwrap().item_definition_id(),
        ItemDefinitionId::Simple(Cow::Borrowed(LARGE_BAG_ID))
    );
    assert!(result.is_empty());
}

#[test]
fn unequip_unequipping_bag_into_its_own_slot_with_no_other_free_slots_returns_one_item() {
    let mut inv = Inventory::with_empty();
    let bag = get_test_bag(9);

    assert!(
        inv.loadout
            .swap(EquipSlot::Armor(ArmorSlot::Bag1), Some(bag), Time(0.0))
            .is_none()
    );

    // Fill all inventory built-in slots
    fill_inv_slots(&mut inv, 36);

    let result = inv.swap_inventory_loadout(
        InvSlotId::new(15, 0),
        EquipSlot::Armor(ArmorSlot::Bag1),
        Time(0.0),
    );

    assert_eq!(result.len(), 1);
    // Because the slot the bag was swapped with no longer exists as it was provided
    // by itself, the bag is returned to the caller
    assert_eq!(
        result[0].item_definition_id(),
        ItemDefinitionId::Simple(Cow::Borrowed("common.items.testing.test_bag"))
    );
}

#[test]
fn equip_one_bag_equipped_equip_second_bag() {
    let msm = &MaterialStatManifest::load().read();
    let ability_map = &AbilityMap::load().read();
    let mut inv = Inventory::with_empty();

    let bag = get_test_bag(9);
    assert!(
        inv.loadout
            .swap(
                EquipSlot::Armor(ArmorSlot::Bag1),
                Some(bag.duplicate(ability_map, msm)),
                Time(0.0)
            )
            .is_none()
    );

    inv.push(bag).unwrap();

    let _ = inv.equip(InvSlotId::new(0, 0), Time(0.0), ability_map, msm);

    assert!(inv.equipped(EquipSlot::Armor(ArmorSlot::Bag2)).is_some());
}

#[test]
fn free_after_swap_equipped_item_has_more_slots() {
    let mut inv = Inventory::with_empty();

    let bag = get_test_bag(18);
    assert!(
        inv.loadout
            .swap(EquipSlot::Armor(ArmorSlot::Bag1), Some(bag), Time(0.0))
            .is_none()
    );

    let small_bag = get_test_bag(9);
    inv.push(small_bag).unwrap();

    // Fill all remaining slots
    fill_inv_slots(&mut inv, 35);

    let result = inv.free_after_swap(EquipSlot::Armor(ArmorSlot::Bag1), InvSlotId::new(0, 0));

    // 36 inv slots + 9 bag slots - 36 used slots -
    assert_eq!(9, result);
}

#[test]
fn free_after_swap_equipped_item_has_less_slots() {
    let mut inv = Inventory::with_empty();

    let bag = get_test_bag(9);
    assert!(
        inv.loadout
            .swap(EquipSlot::Armor(ArmorSlot::Bag1), Some(bag), Time(0.0))
            .is_none()
    );

    let small_bag = get_test_bag(18);
    inv.push(small_bag).unwrap();

    // Fill all slots except the last one
    fill_inv_slots(&mut inv, 26);

    let result = inv.free_after_swap(EquipSlot::Armor(ArmorSlot::Bag1), InvSlotId::new(0, 0));

    // 36 inv slots + 18 bag slots - 27 used slots
    assert_eq!(27, result);
}

#[test]
fn free_after_swap_equipped_item_with_slots_swapped_with_empty_inv_slot() {
    let mut inv = Inventory::with_empty();

    let bag = get_test_bag(9);
    assert!(
        inv.loadout
            .swap(EquipSlot::Armor(ArmorSlot::Bag1), Some(bag), Time(0.0))
            .is_none()
    );

    // Add 5 items to the inventory
    fill_inv_slots(&mut inv, 5);

    let result = inv.free_after_swap(EquipSlot::Armor(ArmorSlot::Bag1), InvSlotId::new(0, 10));

    // 36 inv slots - 5 used slots - 1 slot for unequipped item
    assert_eq!(30, result);
}

#[test]
fn free_after_swap_inv_item_with_slots_swapped_with_empty_equip_slot() {
    let mut inv = Inventory::with_empty();

    inv.push(get_test_bag(9)).unwrap();

    // Add 5 items to the inventory
    fill_inv_slots(&mut inv, 5);

    let result = inv.free_after_swap(EquipSlot::Armor(ArmorSlot::Bag1), InvSlotId::new(0, 0));

    // 36 inv slots + 9 bag slots - 5 used slots
    assert_eq!(40, result);
}

#[test]
fn free_after_swap_inv_item_without_slots_swapped_with_empty_equip_slot() {
    let mut inv = Inventory::with_empty();

    let boots = Item::new_from_asset_expect("common.items.testing.test_boots");
    inv.push(boots).unwrap();

    // Add 5 items to the inventory
    fill_inv_slots(&mut inv, 5);

    let result = inv.free_after_swap(EquipSlot::Armor(ArmorSlot::Feet), InvSlotId::new(0, 0));

    // 36 inv slots - 5 used slots
    assert_eq!(31, result);
}

// This test is a regression test for a bug that crashed the server when
// swapping an equipped item providing slots with an item that does not
// provide slots.
#[test]
fn backpack_crash() {
    let mut inv = Inventory::with_empty();

    let backpack = Item::new_from_asset_expect("common.items.armor.misc.back.backpack");
    inv.loadout
        .swap(EquipSlot::Armor(ArmorSlot::Back), Some(backpack), Time(0.0));

    fill_inv_slots(&mut inv, 53);

    let cape = Item::new_from_asset_expect("common.items.armor.misc.back.admin");
    assert!(inv.push(cape).is_ok());

    let returned_items = inv.swap_inventory_loadout(
        InvSlotId::new(9, 17),
        EquipSlot::Armor(ArmorSlot::Back),
        Time(0.0),
    );
    assert_eq!(18, returned_items.len());
    assert_eq!(
        ItemDefinitionId::Simple(Cow::Borrowed("common.items.armor.misc.back.backpack")),
        returned_items[0].item_definition_id()
    );
}

fn item_count_by_def(inv: &Inventory, def_id: &str) -> u64 {
    inv.slots()
        .flatten()
        .filter(|item| item.item_definition_id().itemdef_id() == Some(def_id))
        .map(|item| u64::from(item.amount()))
        .sum()
}

fn equipped_def_id(inv: &Inventory, equip_slot: EquipSlot) -> Option<String> {
    inv.equipped(equip_slot)
        .and_then(|item| item.item_definition_id().itemdef_id().map(str::to_owned))
}

fn block_mine_succeeds(block: crate::terrain::Block, tool: Option<crate::comp::inventory::item::tool::ToolKind>) -> bool {
    block.mine_tool().is_some_and(|required| Some(required) == tool)
        && block
            .mining_rule()
            .is_some_and(|rule| Some(rule.tool) == tool)
}

fn grant_block_drop(block: crate::terrain::Block, inv: &mut Inventory) -> Option<String> {
    let drop = block.mining_rule()?.drop?;
    let item = Item::new_from_asset_expect(drop);
    inv.push(item).ok()?;
    Some(drop.to_owned())
}

#[test]
fn hotbar_pickaxe_becomes_active_mainhand_against_two_handed_bow() {
    use crate::comp::inventory::slot::EquipSlot;

    let msm = &MaterialStatManifest::load().read();
    let ability_map = &AbilityMap::load().read();
    let mut inv = Inventory::with_empty();
    let bow = Item::new_from_asset_expect("common.items.weapons.bow.starter");
    inv.replace_loadout_item(
        EquipSlot::ActiveMainhand,
        Some(bow.duplicate(ability_map, msm)),
        Time(0.0),
    );
    inv.push(Item::new_from_asset_expect("common.items.tool.pickaxe_stone"))
        .unwrap();

    let _ = inv.equip(InvSlotId::new(0, 0), Time(0.0), ability_map, msm);

    assert_eq!(
        equipped_def_id(&inv, EquipSlot::ActiveMainhand).as_deref(),
        Some("common.items.tool.pickaxe_stone")
    );
    assert_eq!(
        equipped_def_id(&inv, EquipSlot::InactiveMainhand).as_deref(),
        Some("common.items.weapons.bow.starter")
    );

}

#[test]
fn hotbar_pickaxe_becomes_active_mainhand_from_dual_wield() {
    use crate::comp::inventory::slot::EquipSlot;

    let msm = &MaterialStatManifest::load().read();
    let ability_map = &AbilityMap::load().read();
    let mut inv = Inventory::with_empty();
    let sword = Item::new_from_asset_expect("common.items.weapons.sword_1h.starter");
    inv.replace_loadout_item(
        EquipSlot::ActiveMainhand,
        Some(sword.duplicate(ability_map, msm)),
        Time(0.0),
    );
    inv.replace_loadout_item(
        EquipSlot::ActiveOffhand,
        Some(sword.duplicate(ability_map, msm)),
        Time(0.0),
    );
    inv.push(Item::new_from_asset_expect("common.items.tool.pickaxe_stone"))
        .unwrap();

    let _ = inv.equip(InvSlotId::new(0, 0), Time(0.0), ability_map, msm);

    assert_eq!(
        equipped_def_id(&inv, EquipSlot::ActiveMainhand).as_deref(),
        Some("common.items.tool.pickaxe_stone")
    );
    assert!(inv.equipped(EquipSlot::ActiveOffhand).is_none());
    assert!(inv.equipped(EquipSlot::InactiveMainhand).is_some());
    assert!(inv.equipped(EquipSlot::InactiveOffhand).is_some());
}

#[test]
fn normal_block_needs_proper_tool_and_drop_enters_inventory() {
    use crate::comp::inventory::item::tool::ToolKind;
    use crate::terrain::{Block, BlockKind};
    use vek::Rgb;

    let block = Block::new(BlockKind::Rock, Rgb::new(128, 128, 128));
    assert!(block_mine_succeeds(block, Some(ToolKind::Pick)));
    assert!(!block_mine_succeeds(block, None));
    assert!(!block_mine_succeeds(block, Some(ToolKind::Axe)));

    let mut inv = Inventory::with_empty();
    assert_eq!(
        grant_block_drop(block, &mut inv).as_deref(),
        Some("common.items.crafting_ing.stones")
    );
    assert_eq!(item_count_by_def(&inv, "common.items.crafting_ing.stones"), 1);
    assert_ne!(block.into_vacant(), block);
}

#[test]
fn realm_blocks_need_pick_empty_hand_fails_and_drop_enters_inventory() {
    use crate::comp::inventory::item::tool::ToolKind;
    use crate::realm_blocks;

    let mut dropped = None;
    for realm in realm_blocks::all_realms() {
        for def in &realm.blocks.blocks {
            let block = realm_blocks::block_from_def(def);
            assert!(block_mine_succeeds(block, Some(ToolKind::Pick)), "{}", def.id);
            assert!(!block_mine_succeeds(block, None), "{}", def.id);
            let expected = realm_blocks::block_item_id(realm.id, &def.id);
            assert_eq!(
                block.mining_rule().and_then(|rule| rule.drop.map(str::to_owned)),
                Some(expected)
            );
            if dropped.is_none() {
                dropped = Some(block);
            }
        }
    }
    let block = dropped.expect("at least one realm block");
    let drop = block.mining_rule().and_then(|rule| rule.drop).unwrap();
    let mut inv = Inventory::with_empty();
    assert_eq!(grant_block_drop(block, &mut inv).as_deref(), Some(drop));
    assert_eq!(item_count_by_def(&inv, drop), 1);
}

#[test]
fn storage_sprites_are_pick_mineable_empty_hand_fails_and_drop_enters_inventory() {
    use crate::comp::inventory::item::tool::ToolKind;
    use crate::terrain::{Block, SpriteKind};

    for (sprite, drop) in [
        (SpriteKind::Seamforge, "common.items.blocks.seamforge"),
        (SpriteKind::SmallCrate, "common.items.blocks.small_crate"),
        (SpriteKind::Locker, "common.items.blocks.locker"),
        (SpriteKind::Vault, "common.items.blocks.vault"),
    ] {
        let block = Block::air(sprite);
        assert!(block_mine_succeeds(block, Some(ToolKind::Pick)), "{sprite:?}");
        assert!(!block_mine_succeeds(block, None), "{sprite:?}");
        let mut inv = Inventory::with_empty();
        assert_eq!(grant_block_drop(block, &mut inv).as_deref(), Some(drop));
        assert_eq!(item_count_by_def(&inv, drop), 1);
    }
}

#[test]
fn crop_is_collected_with_empty_hand_and_drop_enters_inventory() {
    use crate::terrain::{Block, SpriteKind};

    let crop = Block::air(SpriteKind::Lettuce);
    assert!(crop.is_directly_collectible());
    assert!(crop.mine_tool().is_none());
    assert!(crop.mining_rule().is_none());

    let mut inv = Inventory::with_empty();
    let mut items = Item::try_reclaim_from_block(crop, None)
        .expect("crop must give a collection drop");
    let (amount, item) = items.pop().expect("crop drop");
    let drop = item.item_definition_id().itemdef_id().unwrap().to_owned();
    assert_eq!(drop, "common.items.food.lettuce");
    inv.push(item).unwrap();
    assert_eq!(item_count_by_def(&inv, &drop), u64::from(amount));
}

fn fill_inv_slots(inv: &mut Inventory, items: u16) {
    let msm = &MaterialStatManifest::load().read();
    let ability_map = &AbilityMap::load().read();
    let boots = Item::new_from_asset_expect("common.items.testing.test_boots");
    for _ in 0..items {
        inv.push(boots.duplicate(ability_map, msm)).unwrap();
    }
}
