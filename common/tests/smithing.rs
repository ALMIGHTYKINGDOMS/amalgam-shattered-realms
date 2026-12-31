//! Headless checks for smithing: ore to bar at the furnace, bar to tool or
//! weapon at the anvil, anvil repair with a material cost, and heat/quench
//! quality that raises a blade's power.

use veloren_common::{
    comp::{
        Inventory,
        inventory::item::{
            self, Item, ItemDesc, ItemKind, MaterialStatManifest, tool::AbilityMap, tool::ToolKind,
        },
    },
    recipe::{RecipeInput, complete_recipe_book},
    smithing::{
        self, BladeQuality, RepairError,
    },
};
use veloren_common::comp::inventory::slot::InvSlotId;


#[test]
fn furnace_smelts_ore_to_bars_and_anvil_forges_gear() {
    let rbm = complete_recipe_book();
    let rbm = rbm.read();
    let forge_recipes: Vec<_> = rbm
        .iter()
        .filter(|(_, r)| {
            r.craft_sprite == Some(veloren_common::terrain::SpriteKind::Forge)
                && r.output.0.id().starts_with("common.items.mineral.ingot.")
        })
        .collect();
    assert!(!forge_recipes.is_empty(), "no furnace bar recipes");
    // Every bar recipe takes ore or another bar, never nothing.
    for (key, recipe) in &forge_recipes {
        assert!(
            recipe
                .inputs
                .iter()
                .all(|(input, amount, _)| *amount > 0 && !matches!(input, RecipeInput::Tag(_))),
            "{key}: bad bar input"
        );
    }
    // Bars feed anvil recipes for tools and weapons.
    let anvil_gear: Vec<_> = rbm
        .iter()
        .filter(|(_, r)| {
            r.craft_sprite == Some(veloren_common::terrain::SpriteKind::Anvil)
                && (r.output.0.id().contains(".weapons.") || r.output.0.id().contains(".tool."))
        })
        .collect();
    assert!(!anvil_gear.is_empty(), "no anvil weapon or tool recipes");
    for (key, recipe) in &anvil_gear {
        assert!(
            recipe.inputs.iter().any(|(input, _, _)| match input {
                RecipeInput::Item(def) => def.id().starts_with("common.items.mineral.ingot.")
                    || def.id().contains(".ingot."),
                RecipeInput::ListSameItem(defs) => defs
                    .first()
                    .is_some_and(|def| def.id().starts_with("common.items.mineral.ingot.")),
                _ => false,
            }),
            "{key}: anvil gear recipe has no bar input"
        );
    }
    // At least one iron bar recipe uses iron ore.
    assert!(
        rbm.iter().any(|(_, r)| {
            r.output.0.id() == "common.items.mineral.ingot.iron"
                && r.inputs.iter().any(|(input, _, _)| {
                    matches!(input, RecipeInput::Item(def) if def.id() == "common.items.mineral.ore.iron")
                })
        }),
        "no iron ore to iron bar recipe"
    );
}

#[test]
fn heat_and_quench_makes_a_good_blade_hit_harder() {
    assert_eq!(smithing::judge_blade(0.85, 0.4), BladeQuality::Master);
    assert_eq!(smithing::judge_blade(0.5, 1.8), BladeQuality::Good);
    assert_eq!(smithing::judge_blade(0.2, 0.5), BladeQuality::Poor);
    assert_eq!(smithing::judge_blade(0.85, 5.0), BladeQuality::Poor);
    assert!(BladeQuality::Master.power_multiplier() > BladeQuality::Good.power_multiplier());
    assert!(BladeQuality::Good.power_multiplier() > BladeQuality::Poor.power_multiplier());

    let ability_map_handle = AbilityMap::load();
    let ability_map = ability_map_handle.read();
    let msm_handle = MaterialStatManifest::load();
    let msm = msm_handle.read();
    let make = |quality: Option<(f32, f32)>| {
        let mut item = Item::new_from_asset("common.items.weapons.sword.starter").unwrap();
        let base = match &*item.kind() {
            ItemKind::Tool(tool) => item.tool_stats(tool).power,
            _ => panic!("starter sword is a tool"),
        };
        if let Some((heat, quench)) = quality {
            let q = smithing::quench_blade(&mut item, heat, quench, &ability_map, &msm)
                .expect("blade can be quenched");
            assert_eq!(Some(q), item.smith_quality());
        }
        let power = match &*item.kind() {
            ItemKind::Tool(tool) => item.tool_stats(tool).power,
            _ => unreachable!(),
        };
        (item, base, power)
    };
    let (_, base, plain) = make(None);
    let (poor_item, _, poor) = make(Some((0.1, 5.0)));
    let (master_item, _, master) = make(Some((0.9, 0.3)));
    assert_eq!(poor_item.smith_quality(), Some(BladeQuality::Poor));
    assert_eq!(master_item.smith_quality(), Some(BladeQuality::Master));
    assert!((plain - base).abs() < 1e-6);
    assert!(poor < plain, "poor blade hits weaker");
    assert!(master > plain, "master blade hits harder");
    // Non-tools cannot be quenched.
    let mut apple = Item::new_from_asset("common.items.food.apple").unwrap();
    assert!(smithing::quench_blade(&mut apple, 0.9, 0.2, &ability_map, &msm).is_none());
}

#[test]
fn anvil_repair_costs_bars_and_restores_durability() {
    let ability_map_handle = AbilityMap::load();
    let ability_map = ability_map_handle.read();
    let msm_handle = MaterialStatManifest::load();
    let msm = msm_handle.read();
    let mut inventory = Inventory::with_empty();
    let mut sword = Item::new_from_asset("common.items.weapons.sword.starter").unwrap();
    assert!(sword.has_durability());
    for _ in 0..6 {
        sword.increment_damage(&ability_map, &msm);
    }
    let lost = sword.durability_lost().unwrap();
    assert_eq!(lost, 6);
    let cost = smithing::repair_cost(&sword).expect("worn sword has a repair cost");
    assert_eq!(cost.material, "common.items.mineral.ingot.iron");
    assert_eq!(cost.amount, 2, "6 lost durability costs 2 bars");

    let slot = InvSlotId::new(0, 0);
    inventory.push(sword).unwrap();
    // No bars yet: repair fails and leaves durability alone.
    assert!(matches!(
        smithing::repair_at_anvil(&mut inventory, slot, &ability_map, &msm),
        Err(RepairError::MissingMaterial { needed: 2, have: 0, .. })
    ));
    assert_eq!(inventory.get(slot).unwrap().durability_lost(), Some(6));

    // Add one bar only: still not enough.
    let mut bar = Item::new_from_asset("common.items.mineral.ingot.iron").unwrap();
    bar.set_amount(1).unwrap();
    inventory.push(bar).unwrap();
    assert!(matches!(
        smithing::repair_at_anvil(&mut inventory, slot, &ability_map, &msm),
        Err(RepairError::MissingMaterial { needed: 2, have: 1, .. })
    ));

    // Add two more bars: repair succeeds and consumes exactly two.
    let mut bars = Item::new_from_asset("common.items.mineral.ingot.iron").unwrap();
    bars.set_amount(2).unwrap();
    inventory.push(bars).unwrap();
    let receipt = smithing::repair_at_anvil(&mut inventory, slot, &ability_map, &msm).unwrap();
    assert_eq!(receipt, cost);
    assert_eq!(inventory.get(slot).unwrap().durability_lost(), Some(0));
    let remaining: u32 = inventory
        .slots_with_id()
        .filter_map(|(_, slot)| slot.as_ref())
        .filter(|item| item.item_definition_id().itemdef_id() == Some(cost.material))
        .map(|item| item.amount())
        .sum();
    assert_eq!(remaining, 1, "three bars minus two cost = one left");

    // A fresh tool does not need repair.
    let mut fresh_inv = Inventory::with_empty();
    fresh_inv
        .push(Item::new_from_asset("common.items.weapons.sword.starter").unwrap())
        .unwrap();
    assert_eq!(
        smithing::repair_at_anvil(&mut fresh_inv, slot, &ability_map, &msm),
        Err(RepairError::NotDamaged)
    );
    // A non-repairable item is refused.
    let mut food_inv = Inventory::with_empty();
    food_inv
        .push(Item::new_from_asset("common.items.food.apple").unwrap())
        .unwrap();
    assert_eq!(
        smithing::repair_at_anvil(&mut food_inv, slot, &ability_map, &msm),
        Err(RepairError::NotRepairable)
    );
}

#[test]
fn tool_kind_check_is_sane() {
    // Guard against the helper accidentally accepting non-tool items.
    let item = Item::new_from_asset("common.items.weapons.tool.fishing_rod").unwrap();
    assert!(smithing::is_blade(&item));
    let tool_kind = item.tool_info().unwrap();
    assert_eq!(tool_kind, ToolKind::Farming);
}
