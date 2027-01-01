//! Headless checks for the gear tier system: tier caps, player level gating,
//! ore-driven refining, gem bonus rerolls and the ore role table.

use veloren_common::{
    comp::{
        Inventory,
        inventory::{
            item::{Item, ItemDesc, MaterialStatManifest, tool::AbilityMap},
            slot::InvSlotId,
        },
    },
    gear_tier::{
        self, GearBonus, GearGem, GearTier, OreRole, RefineError, RerollError,
        can_use_gear, can_use_item, ore_role, ore_tier, ores_for_tier,
        player_level_cap,
    },
    terrain::SpriteKind,
};

fn add_stack(inventory: &mut Inventory, asset: &str, amount: u32) {
    let mut item = Item::new_from_asset(asset).unwrap();
    item.set_amount(amount).unwrap();
    inventory.push(item).unwrap();
}

fn count_asset(inventory: &Inventory, asset: &str) -> u32 {
    inventory
        .slots_with_id()
        .filter_map(|(_, slot)| slot.as_ref())
        .filter(|item| item.item_definition_id().itemdef_id() == Some(asset))
        .map(Item::amount)
        .sum()
}

#[test]
fn six_tiers_have_the_expected_item_level_caps() {
    let caps: Vec<u16> = GearTier::ALL
        .iter()
        .map(|tier| tier.item_level_cap())
        .collect();
    assert_eq!(caps, vec![20, 40, 60, 80, 100, 120]);
    let names: Vec<&str> = GearTier::ALL.iter().map(|tier| tier.name()).collect();
    assert_eq!(
        names,
        vec!["Common", "Uncommon", "Rare", "Epic", "Legendary", "Mythic"]
    );
    for pair in GearTier::ALL.windows(2) {
        assert!(pair[1].stat_multiplier() > pair[0].stat_multiplier());
        assert!(pair[1].min_player_level() > pair[0].min_player_level());
    }
    assert_eq!(GearTier::Mythic.next(), None);
}

#[test]
fn player_level_gates_tier_and_item_level() {
    // A level 1 player can use Common at level 1, but not Common at level 20.
    assert!(can_use_gear(1, GearTier::Common, 1));
    assert!(!can_use_gear(1, GearTier::Common, 20));
    assert!(can_use_gear(20, GearTier::Common, 20));
    assert!(!can_use_gear(21, GearTier::Common, 21), "above tier cap");

    // Higher tiers need a higher player level.
    assert!(!can_use_gear(20, GearTier::Uncommon, 21));
    assert!(can_use_gear(21, GearTier::Uncommon, 21));
    assert!(!can_use_gear(40, GearTier::Rare, 41));
    assert!(can_use_gear(41, GearTier::Rare, 41));
    assert!(!can_use_gear(60, GearTier::Epic, 61));
    assert!(can_use_gear(61, GearTier::Epic, 61));
    assert!(!can_use_gear(80, GearTier::Legendary, 81));
    assert!(can_use_gear(81, GearTier::Legendary, 81));
    assert!(can_use_gear(100, GearTier::Legendary, 100));

    // Player cap is 100, then 120 when the top realm is in.
    assert_eq!(player_level_cap(false), 100);
    assert_eq!(player_level_cap(true), 120);
    assert!(!can_use_gear(100, GearTier::Mythic, 101));
    assert!(can_use_gear(101, GearTier::Mythic, 101));
    assert!(!can_use_gear(119, GearTier::Mythic, 120));
    assert!(can_use_gear(120, GearTier::Mythic, 120));

    let starter = Item::new_from_asset("common.items.weapons.sword.starter").unwrap();
    assert_eq!(starter.gear_tier(), GearTier::Common);
    assert_eq!(starter.gear_level(), 1);
    assert!(can_use_item(1, &starter));
    assert!(!can_use_item(0, &starter));
}

#[test]
fn refining_raises_tier_with_ore_and_coins_and_keeps_abilities() {
    let ability_map_handle = AbilityMap::load();
    let ability_map = ability_map_handle.read();
    let msm_handle = MaterialStatManifest::load();
    let msm = msm_handle.read();
    let mut inventory = Inventory::with_empty();
    let mut sword = Item::new_from_asset("common.items.weapons.sword.starter").unwrap();
    sword.set_gear_tier_cap(Some(GearTier::Rare));
    let before_spec = format!("{:?}", sword.ability_spec());
    let before_power = sword.tool_stats(match &*sword.kind() {
        veloren_common::comp::inventory::item::ItemKind::Tool(tool) => tool,
        _ => unreachable!("starter sword is a tool"),
    });
    inventory.push(sword).unwrap();
    let sword_slot = InvSlotId::new(0, 0);
    add_stack(&mut inventory, "common.items.mineral.ore.iron", 2);
    add_stack(&mut inventory, "common.items.utility.coins", 200);

    // Wrong station is refused and changes nothing.
    assert_eq!(
        gear_tier::refine_at_smithing_station(
            &mut inventory,
            sword_slot,
            SpriteKind::CraftingBench,
            &ability_map,
            &msm,
        ),
        Err(RefineError::WrongStation)
    );
    assert_eq!(
        inventory.get(sword_slot).unwrap().gear_tier(),
        GearTier::Common
    );

    let receipt = gear_tier::refine_at_smithing_station(
        &mut inventory,
        sword_slot,
        SpriteKind::Anvil,
        &ability_map,
        &msm,
    )
    .expect("starter sword refines to Uncommon");
    assert_eq!(receipt.from, GearTier::Common);
    assert_eq!(receipt.to, GearTier::Uncommon);
    assert_eq!(receipt.ore_tier, GearTier::Uncommon);
    assert_eq!(receipt.ore_amount, 2);
    assert_eq!(receipt.coins, 50);
    assert_eq!(count_asset(&inventory, "common.items.mineral.ore.iron"), 0);
    assert_eq!(count_asset(&inventory, "common.items.utility.coins"), 150);

    let refined = inventory.get(sword_slot).unwrap();
    assert_eq!(refined.gear_tier(), GearTier::Uncommon);
    assert_eq!(refined.gear_level(), 21);
    assert_eq!(
        format!("{:?}", refined.ability_spec()),
        before_spec,
        "refining keeps the item's abilities"
    );
    let after_power = refined.tool_stats(match &*refined.kind() {
        veloren_common::comp::inventory::item::ItemKind::Tool(tool) => tool,
        _ => unreachable!("starter sword is a tool"),
    });
    assert!(after_power.power > before_power.power, "tier scales base power");

    // Refine Rare with cobalt, then the cap stops the next step.
    add_stack(&mut inventory, "common.items.mineral.ore.cobalt", 2);
    let rare = gear_tier::refine_at_smithing_station(
        &mut inventory,
        sword_slot,
        SpriteKind::Anvil,
        &ability_map,
        &msm,
    )
    .expect("starter sword refines to Rare");
    assert_eq!(rare.to, GearTier::Rare);
    assert_eq!(rare.coins, 100);
    assert_eq!(count_asset(&inventory, "common.items.utility.coins"), 50);

    add_stack(&mut inventory, "common.items.mineral.ore.velorite", 2);
    assert_eq!(
        gear_tier::refine_at_smithing_station(
            &mut inventory,
            sword_slot,
            SpriteKind::Anvil,
            &ability_map,
            &msm,
        ),
        Err(RefineError::TierCapReached {
            current: GearTier::Rare,
            cap: GearTier::Rare,
        })
    );
}

#[test]
fn reroll_replaces_one_bonus_slot_with_gem_and_coins() {
    let ability_map_handle = AbilityMap::load();
    let ability_map = ability_map_handle.read();
    let msm_handle = MaterialStatManifest::load();
    let msm = msm_handle.read();
    let mut inventory = Inventory::with_empty();
    let mut sword = Item::new_from_asset("common.items.weapons.sword.starter").unwrap();
    sword.set_gear_tier(GearTier::Legendary);
    let base_power = sword.tool_stats(match &*sword.kind() {
        veloren_common::comp::inventory::item::ItemKind::Tool(tool) => tool,
        _ => unreachable!("starter sword is a tool"),
    });
    inventory.push(sword).unwrap();
    let sword_slot = InvSlotId::new(0, 0);
    add_stack(&mut inventory, "common.items.utility.coins", 500);
    add_stack(&mut inventory, "common.items.mineral.gem.ruby", 1);
    add_stack(&mut inventory, "common.items.mineral.gem.diamond", 1);
    add_stack(&mut inventory, "common.items.mineral.gem.amethyst", 1);

    // Legendary gear has three bonus slots.
    assert_eq!(inventory.get(sword_slot).unwrap().gear_bonus_slots(), 3);

    let receipt = gear_tier::reroll_bonus_at_smithing_station(
        &mut inventory,
        sword_slot,
        0,
        GearGem::Ruby,
        0.5,
        SpriteKind::Anvil,
        &ability_map,
        &msm,
    )
    .expect("ruby rerolls a damage bonus");
    assert_eq!(receipt.bonus_slot, 0);
    assert_eq!(receipt.roll.bonus, GearBonus::Damage);
    assert!(receipt.roll.value > 0.0);
    assert_eq!(receipt.coins, 125);
    assert_eq!(count_asset(&inventory, "common.items.mineral.gem.ruby"), 0);
    assert_eq!(count_asset(&inventory, "common.items.utility.coins"), 375);

    let sword = inventory.get(sword_slot).unwrap();
    assert_eq!(
        sword.gear_bonus(0).unwrap().bonus,
        GearBonus::Damage
    );
    assert!(sword.gear_bonus(1).is_none());
    let boosted_power = sword.tool_stats(match &*sword.kind() {
        veloren_common::comp::inventory::item::ItemKind::Tool(tool) => tool,
        _ => unreachable!("starter sword is a tool"),
    });
    assert!(boosted_power.power > base_power.power);

    // Slot 2 accepts a diamond defence bonus and keeps slot 0.
    let second = gear_tier::reroll_bonus_at_smithing_station(
        &mut inventory,
        sword_slot,
        2,
        GearGem::Diamond,
        0.2,
        SpriteKind::Anvil,
        &ability_map,
        &msm,
    )
    .expect("diamond rerolls a defence bonus");
    assert_eq!(second.roll.bonus, GearBonus::Defence);
    assert_eq!(second.coins, 145);
    let sword = inventory.get(sword_slot).unwrap();
    assert_eq!(sword.gear_bonus(0).unwrap().bonus, GearBonus::Damage);
    assert_eq!(sword.gear_bonus(2).unwrap().bonus, GearBonus::Defence);
    assert_eq!(count_asset(&inventory, "common.items.utility.coins"), 230);

    // Slot 3 does not exist. The attempt is refused without spending.
    let coins_before = count_asset(&inventory, "common.items.utility.coins");
    assert_eq!(
        gear_tier::reroll_bonus_at_smithing_station(
            &mut inventory,
            sword_slot,
            3,
            GearGem::Amethyst,
            0.5,
            SpriteKind::Anvil,
            &ability_map,
            &msm,
        ),
        Err(RerollError::NoSuchBonusSlot { slot: 3, max: 3 })
    );
    assert_eq!(count_asset(&inventory, "common.items.utility.coins"), coins_before);
    assert_eq!(count_asset(&inventory, "common.items.mineral.gem.amethyst"), 1);

    // Every gem maps to a distinct bonus.
    let mut bonuses: Vec<GearBonus> = GearGem::ALL.iter().map(|gem| gem.bonus()).collect();
    bonuses.sort_by_key(|bonus| bonus.name());
    bonuses.dedup();
    assert_eq!(bonuses.len(), GearBonus::ALL.len());
}

#[test]
fn each_ore_and_bar_has_its_role_and_tier() {
    for tier in GearTier::ALL {
        let ores = ores_for_tier(tier);
        assert!(!ores.is_empty(), "{} has ore", tier.name());
        for ore in ores {
            assert_eq!(ore_tier(ore), Some(tier), "{ore} is {}", tier.name());
        }
    }

    assert_eq!(
        ore_role("common.items.mineral.ore.copper"),
        Some(OreRole::Tier(GearTier::Common))
    );
    assert_eq!(
        ore_role("common.items.mineral.ore.tin"),
        Some(OreRole::Tier(GearTier::Common))
    );
    assert_eq!(
        ore_role("common.items.mineral.ore.iron"),
        Some(OreRole::Tier(GearTier::Uncommon))
    );
    assert_eq!(
        ore_role("common.items.mineral.ingot.steel"),
        Some(OreRole::Tier(GearTier::Uncommon))
    );
    assert_eq!(
        ore_role("common.items.mineral.ore.cobalt"),
        Some(OreRole::Tier(GearTier::Rare))
    );
    assert_eq!(
        ore_role("common.items.mineral.ore.silver"),
        Some(OreRole::Tier(GearTier::Rare))
    );
    assert_eq!(
        ore_role("common.items.mineral.ore.velorite"),
        Some(OreRole::Tier(GearTier::Epic))
    );
    assert_eq!(
        ore_role("common.items.mineral.ore.lodestone"),
        Some(OreRole::Tier(GearTier::Legendary))
    );
    assert_eq!(
        ore_role("common.items.mineral.ore.bloodstone"),
        Some(OreRole::Tier(GearTier::Mythic))
    );
    assert_eq!(
        ore_role("common.items.mineral.ore.gold"),
        Some(OreRole::Magic)
    );
    assert_eq!(
        ore_role("common.items.mineral.ore.coal"),
        Some(OreRole::Fuel)
    );
    // Gold and coal are not tier ores.
    assert_eq!(ore_tier("common.items.mineral.ore.gold"), None);
    assert_eq!(ore_tier("common.items.mineral.ore.coal"), None);
}
