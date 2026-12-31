//! Inventory-level Seamcraft fusion (v0).
//!
//! The rules live in `crate::seamcraft`; this module checks the server-side
//! invariants for a real inventory slot pair, consumes both inputs only after
//! every check passes, and returns the fused item. Callers insert the returned
//! item; nothing is accepted from client-computed results.

use crate::{
    comp::{
        Item,
        inventory::{
            Inventory,
            item::{MaterialStatManifest, tool::AbilityMap},
        },
        slot::InvSlotId,
    },
    seamcraft::{
        SeamCharacterModifiers, SeamError, SeamTrait, Temper, fuse_traits,
    },
};
use std::fmt;

/// Why an inventory fusion was refused. Inventory and inputs are unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeamFusionError {
    Seam(SeamError),
    MissingItem,
    AlreadySeamed,
    StackedItem,
}

impl fmt::Display for SeamFusionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SeamFusionError::Seam(err) => write!(f, "{err}"),
            SeamFusionError::MissingItem => write!(f, "Choose two items in your inventory."),
            SeamFusionError::AlreadySeamed => write!(f, "An item can carry only one seam."),
            SeamFusionError::StackedItem => write!(f, "Split the stack before fusing."),
        }
    }
}

impl std::error::Error for SeamFusionError {}

/// Fuse two inventory items into one seamed item.
///
/// Every check runs before anything is removed, so a refused request leaves
/// the inventory unchanged. The first item is the base of the result; the
/// second item is consumed. The caller inserts the returned item.
pub fn fuse_inventory(
    inv: &mut Inventory,
    first_slot: InvSlotId,
    first_trait: SeamTrait,
    second_slot: InvSlotId,
    second_trait: SeamTrait,
    temper: Temper,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) -> Result<Item, SeamFusionError> {
    if first_slot == second_slot {
        return Err(SeamFusionError::Seam(SeamError::SameItem));
    }
    let first = inv.get(first_slot).ok_or(SeamFusionError::MissingItem)?;
    if first.seam().is_some() {
        return Err(SeamFusionError::AlreadySeamed);
    }
    if first.amount() > 1 {
        return Err(SeamFusionError::StackedItem);
    }
    let first_traits = first.base_seam_traits().to_vec();
    let second = inv.get(second_slot).ok_or(SeamFusionError::MissingItem)?;
    if second.seam().is_some() {
        return Err(SeamFusionError::AlreadySeamed);
    }
    if second.amount() > 1 {
        return Err(SeamFusionError::StackedItem);
    }
    let state = fuse_traits(
        &first_traits,
        first_trait,
        second.base_seam_traits(),
        second_trait,
        temper,
    )
    .map_err(SeamFusionError::Seam)?;

    let mut fused = inv
        .take(first_slot, ability_map, msm)
        .ok_or(SeamFusionError::MissingItem)?;
    let consumed = inv
        .take(second_slot, ability_map, msm)
        .ok_or(SeamFusionError::MissingItem)?;
    drop(consumed);
    fused.set_seam(state);
    // Rebuild the item's ability config so the seam changes combat stats.
    fused.update_item_state(ability_map, msm);
    Ok(fused)
}

/// Combined character stat modifiers from every equipped item with a seam.
pub fn equipped_seam_character_modifiers(inv: &Inventory) -> SeamCharacterModifiers {
    let mut modifiers = SeamCharacterModifiers::default();
    for item in inv.equipped_items() {
        if let Some(seam) = item.seam() {
            modifiers.combine(seam.character_modifiers());
        }
    }
    modifiers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        LoadoutBuilder,
        comp::inventory::{
            item::{ItemDefinitionId, ItemDesc, ItemKind},
            recipe_book::RecipeBook,
        },
        seamcraft::{SeamKind, SeamSide, SeamState},
    };
    use std::{
        borrow::Cow,
        collections::hash_map::DefaultHasher,
        hash::{Hash, Hasher},
    };

    fn rule_hash(item: &Item) -> u64 {
        let mut hasher = DefaultHasher::new();
        item.hash(&mut hasher);
        hasher.finish()
    }

    const SWORD: &str = "common.items.weapons.sword_1h.starter";
    const AXE: &str = "common.items.weapons.axe.starter_axe";
    const STAFF: &str = "common.items.weapons.staff.starter_staff";
    const SCEPTRE: &str = "common.items.weapons.sceptre.starter_sceptre";

    fn item(path: &str) -> Item { Item::new_from_asset_expect(path) }

    fn inventory(items: Vec<Item>) -> Inventory {
        Inventory {
            slots: items.into_iter().map(Some).collect(),
            loadout: LoadoutBuilder::empty().build(),
            overflow_items: vec![],
            recipe_book: RecipeBook::default(),
        }
    }

    #[test]
    fn fuses_two_tagged_weapons_and_consumes_both() {
        let msm = MaterialStatManifest::load().read();
        let ability_map = AbilityMap::load().read();
        let mut inv = inventory(vec![item(SWORD), item(AXE)]);
        let first = InvSlotId::new(0, 0);
        let second = InvSlotId::new(0, 1);
        let fused = fuse_inventory(
            &mut inv,
            first,
            SeamTrait::Keen,
            second,
            SeamTrait::Relentless,
            Temper::Stable,
            &ability_map,
            &msm,
        )
        .expect("valid fusion");
        assert_eq!(
            fused.seam(),
            Some(&SeamState {
                traits: [SeamTrait::Keen, SeamTrait::Relentless],
                kind: SeamKind::Stable,
            })
        );
        assert_eq!(
            fused.item_definition_id(),
            ItemDefinitionId::Simple(Cow::Borrowed(SWORD))
        );
        assert_eq!(fused.item_hash(), rule_hash(&fused));
        assert_ne!(fused.item_hash(), item(SWORD).item_hash());
        assert!(inv.get(first).is_none());
        assert!(inv.get(second).is_none());
    }

    #[test]
    fn fused_item_changes_combat_stats_and_abilities() {
        let msm = MaterialStatManifest::load().read();
        let ability_map = AbilityMap::load().read();
        let mut inv = inventory(vec![item(SWORD), item(AXE)]);
        let fused = fuse_inventory(
            &mut inv,
            InvSlotId::new(0, 0),
            SeamTrait::Keen,
            InvSlotId::new(0, 1),
            SeamTrait::Relentless,
            Temper::Stable,
            &ability_map,
            &msm,
        )
        .expect("valid fusion");
        let base = item(SWORD);
        let (ItemKind::Tool(base_tool), ItemKind::Tool(fused_tool)) =
            (&*base.kind(), &*fused.kind())
        else {
            panic!("starter sword is a tool");
        };
        let base_stats = base.tool_stats(base_tool);
        let fused_stats = fused.tool_stats(fused_tool);
        assert!(fused_stats.power > base_stats.power);
        assert!(fused_stats.effect_power > base_stats.effect_power);
        assert_eq!(fused_stats.speed, base_stats.speed);

        // The cached ability config must be rebuilt after the seam is set so
        // server combat and client prediction use the new stats.
        let base_config = ron::to_string(base.item_config().expect("base item config"))
            .expect("serialize base config");
        let fused_config = ron::to_string(fused.item_config().expect("fused item config"))
            .expect("serialize fused config");
        assert_ne!(base_config, fused_config);
    }

    #[test]
    fn seamforge_station_item_places_and_mines_back_to_the_same_item() {
        use crate::comp::inventory::item::tool::ToolKind;

        let station = item("common.items.blocks.seamforge");
        let block = station.block_placement().expect("seamforge block item");
        assert_eq!(block.get_sprite(), Some(crate::terrain::SpriteKind::Seamforge));
        assert_eq!(block.mine_tool(), Some(ToolKind::Pick));
        let rule = block.mining_rule().expect("seamforge mining rule");
        assert_eq!(rule.tool, ToolKind::Pick);
        assert_eq!(rule.required_hits, 2);
        assert_eq!(rule.drop, Some("common.items.blocks.seamforge"));
    }

    #[test]
    fn durability_drain_tradeoff_changes_real_durability_loss() {
        let msm = MaterialStatManifest::load().read();
        let ability_map = AbilityMap::load().read();
        let plain = item(SWORD);
        let mut seamed = item(SWORD);
        seamed.set_seam(
            SeamState::new([SeamTrait::Hollowbound, SeamTrait::Keen], SeamKind::Stable)
                .expect("valid seam"),
        );
        let mut plain = plain;
        for _ in 0..5 {
            plain.increment_damage(&ability_map, &msm);
            seamed.increment_damage(&ability_map, &msm);
        }
        assert_eq!(plain.durability_lost(), Some(5));
        // Hollowbound adds +20% drain, so five deaths remove six durability.
        assert_eq!(seamed.durability_lost(), Some(6));
        assert!(seamed.durability_lost() > plain.durability_lost());
    }

    #[test]
    fn cached_hash_tracks_seams_and_duplicates() {
        let msm = MaterialStatManifest::load().read();
        let ability_map = AbilityMap::load().read();
        let plain = item(SWORD);
        let plain_hash = plain.item_hash();

        let mut keen_relentless = plain.clone();
        keen_relentless.set_seam(
            SeamState::new([SeamTrait::Keen, SeamTrait::Relentless], SeamKind::Stable)
                .expect("valid seam"),
        );
        assert_eq!(keen_relentless.item_hash(), rule_hash(&keen_relentless));
        assert_ne!(keen_relentless.item_hash(), plain_hash);

        let mut keen_storm = plain.clone();
        keen_storm.set_seam(
            SeamState::new([SeamTrait::Keen, SeamTrait::Stormcalled], SeamKind::Stable)
                .expect("valid seam"),
        );
        assert_ne!(keen_storm.item_hash(), keen_relentless.item_hash());

        let duplicate = keen_relentless.duplicate(&ability_map, &msm);
        assert_eq!(duplicate.seam(), keen_relentless.seam());
        assert_eq!(duplicate.item_hash(), rule_hash(&duplicate));
        assert_eq!(duplicate.item_hash(), keen_relentless.item_hash());

        // A state refresh must not change the hash once the seam is set.
        let mut refreshed = keen_relentless.clone();
        refreshed.update_item_state(&ability_map, &msm);
        assert_eq!(refreshed.item_hash(), keen_relentless.item_hash());
    }

    #[test]
    fn rejects_conflicting_traits_without_changing_inventory() {
        let msm = MaterialStatManifest::load().read();
        let ability_map = AbilityMap::load().read();
        let mut inv = inventory(vec![item(STAFF), item(SCEPTRE)]);
        let first = InvSlotId::new(0, 0);
        let second = InvSlotId::new(0, 1);
        let err = fuse_inventory(
            &mut inv,
            first,
            SeamTrait::Emberbound,
            second,
            SeamTrait::Tidetouched,
            Temper::Stable,
            &ability_map,
            &msm,
        )
        .unwrap_err();
        assert_eq!(
            err,
            SeamFusionError::Seam(SeamError::ConflictingTraits(
                SeamTrait::Emberbound,
                SeamTrait::Tidetouched,
            ))
        );
        assert!(inv.get(first).is_some());
        assert!(inv.get(second).is_some());
    }

    #[test]
    fn rejects_bad_slots_traits_and_seamed_items() {
        let msm = MaterialStatManifest::load().read();
        let ability_map = AbilityMap::load().read();
        let mut inv = inventory(vec![item(SWORD), item(AXE)]);
        let first = InvSlotId::new(0, 0);
        let second = InvSlotId::new(0, 1);
        let missing = InvSlotId::new(0, 5);
        assert_eq!(
            fuse_inventory(
                &mut inv,
                first,
                SeamTrait::Keen,
                first,
                SeamTrait::Relentless,
                Temper::Stable,
                &ability_map,
                &msm,
            ),
            Err(SeamFusionError::Seam(SeamError::SameItem))
        );
        assert_eq!(
            fuse_inventory(
                &mut inv,
                first,
                SeamTrait::Keen,
                missing,
                SeamTrait::Relentless,
                Temper::Stable,
                &ability_map,
                &msm,
            ),
            Err(SeamFusionError::MissingItem)
        );
        assert_eq!(
            fuse_inventory(
                &mut inv,
                first,
                SeamTrait::Emberbound,
                second,
                SeamTrait::Relentless,
                Temper::Stable,
                &ability_map,
                &msm,
            ),
            Err(SeamFusionError::Seam(SeamError::TraitNotOnItem {
                side: SeamSide::First,
                trait_: SeamTrait::Emberbound,
            }))
        );
        assert!(inv.get(first).is_some());
        assert!(inv.get(second).is_some());

        let fused = fuse_inventory(
            &mut inv,
            first,
            SeamTrait::Keen,
            second,
            SeamTrait::Relentless,
            Temper::Overcharge,
            &ability_map,
            &msm,
        )
        .expect("valid fusion");
        assert_eq!(
            fused.seam().map(|seam| seam.kind),
            Some(SeamKind::Overcharged)
        );
        assert_eq!(fused.seam().map(|seam| seam.tradeoffs().len()), Some(3));

        // Put the fused item back next to a fresh axe and refuse a second seam.
        *inv.slot_mut(first).unwrap() = Some(fused);
        *inv.slot_mut(second).unwrap() = Some(item(AXE));
        assert_eq!(
            fuse_inventory(
                &mut inv,
                first,
                SeamTrait::Keen,
                second,
                SeamTrait::Relentless,
                Temper::Stable,
                &ability_map,
                &msm,
            ),
            Err(SeamFusionError::AlreadySeamed)
        );
        assert!(inv.get(first).is_some());
        assert!(inv.get(second).is_some());
    }
}
