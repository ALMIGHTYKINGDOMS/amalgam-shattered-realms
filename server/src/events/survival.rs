//! Garden bed planting, watering, harvesting, and cooking pot actions.

use std::num::NonZeroU32;

use common::{
    comp::{
        self, ChatType, Content, Player,
        inventory::item::{AbilityMap, MaterialStatManifest},
    },
    consts::MAX_INTERACT_RANGE,
    crops_food,
    event::{EventBus, SurvivalRequestEvent},
    overworld_round6_furniture,
    realm_blocks,
    outcome::{Outcome, SurvivalSfxKind},
    survival::{
        self, PlacedGarden, SurvivalAction, SurvivalStore,
    },
    terrain::{Block, SpriteKind, TerrainGrid},
    vol::ReadVol,
};
use common_net::msg::ServerGeneral;
use common_state::BlockChange;
use rand::RngExt;
use specs::{DispatcherBuilder, ReadExpect, ReadStorage, WriteExpect, WriteStorage};
use vek::Vec3;

use crate::client::Client;

use super::{ServerEvent, event_dispatch};

pub(super) fn register_event_systems(builder: &mut DispatcherBuilder) {
    event_dispatch::<SurvivalRequestEvent>(builder, &[]);
}

fn send_info(client: Option<&Client>, content: Content) {
    if let Some(client) = client {
        client.send_fallible(ServerGeneral::server_msg(ChatType::CommandInfo, content));
    }
}

fn in_reach(
    pos: Vec3<i32>,
    player_pos: Option<&comp::Pos>,
    body: Option<&comp::Body>,
    scale: Option<&comp::Scale>,
) -> bool {
    let Some(player_pos) = player_pos else {
        return false;
    };
    let scale = scale.map_or(1.0, |scale| scale.0);
    let eye = player_pos.0 + Vec3::unit_z() * body.map_or(1.6, |b| b.eye_height(scale));
    let center = pos.map(|e| e as f32 + 0.5);
    eye.distance(center) <= MAX_INTERACT_RANGE + 2.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RestError {
    TooFar,
    NotBed,
}

/// Apply a rest request against the looked-at block. Shared by the event
/// handler and its unit test so the server check is the tested code path.
fn rest_near_bed(
    block: Option<Block>,
    near: bool,
    health: &mut comp::Health,
) -> Result<f32, RestError> {
    if !near {
        return Err(RestError::TooFar);
    }
    let block = block.ok_or(RestError::NotBed)?;
    overworld_round6_furniture::bed_rest_heal(block, health).ok_or(RestError::NotBed)
}

fn send_snapshot(client: Option<&Client>, store: &SurvivalStore, now: f64) {
    if let Some(client) = client {
        client.send_fallible(ServerGeneral::SurvivalUpdate(store.snapshot(now)));
    }
}

fn set_crop_sprite(
    block_change: &mut BlockChange,
    terrain: &TerrainGrid,
    bed_pos: Vec3<i32>,
    sprite: SpriteKind,
) {
    let above = bed_pos + Vec3::unit_z();
    let can_replace = terrain.get(above).ok().copied().map_or(true, |block| {
        block.is_air() || block.get_sprite().is_some_and(crops_food::is_survival_crop_sprite)
    });
    if can_replace {
        block_change.set(above, Block::air(sprite));
    }
}

fn clear_crop_sprite(block_change: &mut BlockChange, terrain: &TerrainGrid, bed_pos: Vec3<i32>) {
    let above = bed_pos + Vec3::unit_z();
    if terrain
        .get(above)
        .ok()
        .and_then(|block| block.get_sprite())
        .is_some_and(crops_food::is_survival_crop_sprite)
    {
        block_change.set(above, Block::air(SpriteKind::Empty));
    }
}

fn count_item(inventory: &comp::Inventory, item_id: &str) -> u32 {
    inventory
        .slots_with_id()
        .filter_map(|(_, slot)| slot.as_ref())
        .filter(|item| item.item_definition_id().itemdef_id() == Some(item_id))
        .map(|item| item.amount())
        .sum()
}

fn make_item(item_id: &str, amount: u32) -> Option<comp::Item> {
    let mut item = comp::Item::new_from_asset(item_id).ok()?;
    if amount > 1 {
        item.set_amount(amount).ok()?;
    }
    Some(item)
}

/// Take `amount` of an item id from any inventory slot. Returns false when the
/// inventory does not hold enough.
fn consume_item(
    inventory: &mut comp::Inventory,
    item_id: &str,
    amount: u32,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) -> bool {
    if count_item(inventory, item_id) < amount {
        return false;
    }
    let mut remaining = amount;
    let slots: Vec<_> = inventory
        .slots_with_id()
        .filter_map(|(slot_id, slot)| {
            slot.as_ref()
                .filter(|item| item.item_definition_id().itemdef_id() == Some(item_id))
                .map(|item| (slot_id, item.amount()))
        })
        .collect();
    for (slot_id, have) in slots {
        if remaining == 0 {
            break;
        }
        let take = remaining.min(have);
        if let Some(nonzero) = NonZeroU32::new(take) {
            let _ = inventory.take_amount(slot_id, nonzero, ability_map, msm);
            remaining -= take;
        }
    }
    remaining == 0
}

impl ServerEvent for SurvivalRequestEvent {
    type SystemData<'a> = (
        ReadExpect<'a, TerrainGrid>,
        WriteExpect<'a, SurvivalStore>,
        ReadStorage<'a, comp::Pos>,
        ReadStorage<'a, comp::Body>,
        ReadStorage<'a, comp::Scale>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
        WriteStorage<'a, comp::Health>,
        WriteStorage<'a, comp::Inventory>,
        WriteStorage<'a, comp::InventoryUpdateBuffer>,
        ReadExpect<'a, AbilityMap>,
        ReadExpect<'a, MaterialStatManifest>,
        WriteExpect<'a, BlockChange>,
        ReadExpect<'a, EventBus<Outcome>>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (
            terrain,
            mut store,
            positions,
            bodies,
            scales,
            players,
            clients,
            mut healths,
            mut inventories,
            mut inventory_update_buffers,
            ability_map,
            msm,
            mut block_change,
            outcomes,
        ): Self::SystemData<'_>,
    ) {
        let now = survival::now_unix_secs();
        let mut rng = rand::rng();
        let mut outcome_emitter = outcomes.emitter();

        for ev in events {
            let Some(player) = players.get(ev.entity) else {
                continue;
            };
            let uuid = player.uuid();
            let owner_name = player.alias.clone();
            let client = clients.get(ev.entity);
            let player_pos = positions.get(ev.entity);
            let body = bodies.get(ev.entity);
            let scale = scales.get(ev.entity);

            match ev.action {
                SurvivalAction::Rest { pos } => {
                    let block = terrain.get(pos).ok().copied();
                    let near = in_reach(pos, player_pos, body, scale);
                    let Some(mut health) = healths.get_mut(ev.entity) else {
                        continue;
                    };
                    match rest_near_bed(block, near, &mut health) {
                        Ok(healed) => {
                            if healed > 0.0 {
                                send_info(
                                    client,
                                    Content::Plain(format!(
                                        "You rest in the bed and recover {healed:.0} health."
                                    )),
                                );
                            } else {
                                send_info(
                                    client,
                                    Content::Plain(
                                        "You rest in the bed. Your health is already full."
                                            .to_string(),
                                    ),
                                );
                            }
                        },
                        Err(RestError::TooFar) => {
                            send_info(client, Content::Plain("Move closer to the bed.".to_string()));
                        },
                        Err(RestError::NotBed) => send_info(
                            client,
                            Content::Plain("That block is not a bed.".to_string()),
                        ),
                    }
                },
                SurvivalAction::PlantSeed { pos, slot } => {
                    if !in_reach(pos, player_pos, body, scale) {
                        send_info(client, Content::localized("hud-survival-garden-too-far"));
                        continue;
                    }
                    let is_bed = terrain
                        .get(pos)
                        .ok()
                        .copied()
                        .is_some_and(survival::is_garden_bed_block);
                    if !is_bed {
                        send_info(client, Content::localized("hud-survival-garden-bed-empty"));
                        continue;
                    }
                    if let Some(existing) = store.bed(pos) {
                        if existing.owner != uuid {
                            let owner_name = existing.owner_name.clone();
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "hud-survival-garden-not-owner",
                                    [("owner", owner_name.as_str())],
                                ),
                            );
                        } else {
                            send_info(client, Content::localized("hud-survival-garden-bed-empty"));
                        }
                        continue;
                    }
                    let Some(mut inventory) = inventories.get_mut(ev.entity) else {
                        continue;
                    };
                    let seed_item_id = inventory
                        .slots_with_id()
                        .find_map(|(slot_id, inv_slot)| {
                            (slot_id == slot)
                                .then_some(inv_slot.as_ref())
                                .flatten()
                                .filter(|item| {
                                    item.item_definition_id()
                                        .itemdef_id()
                                        .is_some_and(realm_blocks::is_any_seed_item_id)
                                })
                                .map(|item| {
                                    item.item_definition_id()
                                        .itemdef_id()
                                        .unwrap_or_default()
                                        .to_string()
                                })
                        });
                    let Some(seed_item_id) = seed_item_id else {
                        send_info(client, Content::localized("hud-survival-garden-no-seed"));
                        continue;
                    };
                    let Some((realm_id, crop_id, crop_item_id)) = (if let Some((realm_id, crop)) =
                        realm_blocks::crop_for_seed_item(&seed_item_id)
                    {
                        Some((
                            realm_id,
                            crop.id.clone(),
                            crop.harvest_item_id.clone(),
                        ))
                    } else {
                        survival::crop_for_seed_item(&seed_item_id).map(|(realm_id, crop)| {
                            (
                                realm_id,
                                crop.id.clone(),
                                crops_food::crop_item_id(realm_id, &crop.id),
                            )
                        })
                    }) else {
                        send_info(client, Content::localized("hud-survival-garden-no-seed"));
                        continue;
                    };
                    let _ = inventory.take_amount(
                        slot,
                        NonZeroU32::new(1).expect("one is nonzero"),
                        &ability_map,
                        &msm,
                    );
                    let plot = PlacedGarden {
                        owner: uuid,
                        owner_name: owner_name.clone(),
                        realm_id: realm_id.to_string(),
                        crop_id,
                        seed_item_id: seed_item_id.clone(),
                        crop_item_id,
                        planted_at: now,
                        watered: false,
                    };
                    if !store.plant(pos, plot) {
                        send_info(client, Content::localized("hud-survival-garden-bed-empty"));
                        continue;
                    }
                    if let Some(sprite) = store
                        .bed(pos)
                        .and_then(|plot| survival::plot_sprite_for(plot, now))
                    {
                        set_crop_sprite(&mut block_change, &terrain, pos, sprite);
                    }
                    outcome_emitter.emit(Outcome::SurvivalSfx {
                        pos: pos.map(|e| e as f32 + 0.5),
                        kind: SurvivalSfxKind::Plant,
                    });
                    if let Some(buf) = inventory_update_buffers.get_mut(ev.entity) {
                        buf.push(comp::InventoryUpdateEvent::Swapped);
                    }
                    send_info(client, Content::localized("hud-survival-garden-planted-ok"));
                    let _ = store.flush();
                    send_snapshot(client, &store, now);
                },
                SurvivalAction::Water { pos } => {
                    if !in_reach(pos, player_pos, body, scale) {
                        send_info(client, Content::localized("hud-survival-garden-too-far"));
                        continue;
                    }
                    let Some(plot) = store.bed(pos) else {
                        send_info(client, Content::localized("hud-survival-garden-bed-empty"));
                        continue;
                    };
                    if plot.owner != uuid {
                        let owner_name = plot.owner_name.clone();
                        send_info(
                            client,
                            Content::localized_with_args(
                                "hud-survival-garden-not-owner",
                                [("owner", owner_name.as_str())],
                            ),
                        );
                        continue;
                    }
                    if store.bed(pos).is_some_and(|plot| plot.ready(now)) {
                        send_info(client, Content::localized("hud-survival-garden-ready"));
                        continue;
                    }
                    let watered = store.bed_mut(pos).is_some_and(|plot| plot.water(now));
                    if watered {
                        if let Some(sprite) = store
                            .bed(pos)
                            .and_then(|plot| survival::plot_sprite_for(plot, now))
                        {
                            set_crop_sprite(&mut block_change, &terrain, pos, sprite);
                        }
                        outcome_emitter.emit(Outcome::SurvivalSfx {
                            pos: pos.map(|e| e as f32 + 0.5),
                            kind: SurvivalSfxKind::Water,
                        });
                        if let Some(buf) = inventory_update_buffers.get_mut(ev.entity) {
                            buf.push(comp::InventoryUpdateEvent::Swapped);
                        }
                        send_info(client, Content::localized("hud-survival-garden-watered-ok"));
                        let _ = store.flush();
                        send_snapshot(client, &store, now);
                    } else {
                        send_info(
                            client,
                            Content::localized("hud-survival-garden-already-watered"),
                        );
                    }
                },
                SurvivalAction::Harvest { pos } => {
                    if !in_reach(pos, player_pos, body, scale) {
                        send_info(client, Content::localized("hud-survival-garden-too-far"));
                        continue;
                    }
                    let Some(plot) = store.bed(pos) else {
                        send_info(client, Content::localized("hud-survival-garden-bed-empty"));
                        continue;
                    };
                    if plot.owner != uuid {
                        let owner_name = plot.owner_name.clone();
                        send_info(
                            client,
                            Content::localized_with_args(
                                "hud-survival-garden-not-owner",
                                [("owner", owner_name.as_str())],
                            ),
                        );
                        continue;
                    }
                    if !plot.ready(now) {
                        send_info(client, Content::localized("hud-survival-garden-not-ready"));
                        continue;
                    }
                    let Some(crop) = plot.crop() else {
                        clear_crop_sprite(&mut block_change, &terrain, pos);
                        store.remove_plot_at(pos);
                        let _ = store.flush();
                        send_snapshot(client, &store, now);
                        continue;
                    };
                    let crop_item_id = plot.crop_item_id.clone();
                    let crop_id = plot.crop_id.clone();
                    let seed_item_id = plot.seed_item_id.clone();
                    let roll: f32 = rng.random();
                    let (produce, spare_seeds) = survival::harvest_yield(crop, roll);
                    let mut harvested = common::overworld_round5::roll_crop_harvest(
                        &crop_id,
                        &crop_item_id,
                        (roll * 65535.0) as u32,
                    );
                    if harvested.is_empty() {
                        if let Some(item) = make_item(&crop_item_id, produce) {
                            harvested.push((produce, item));
                        }
                    }
                    let Some(mut inventory) = inventories.get_mut(ev.entity) else {
                        continue;
                    };
                    let Some(seed_item) = make_item(&seed_item_id, spare_seeds) else {
                        send_info(client, Content::localized("hud-survival-garden-bag-full"));
                        continue;
                    };
                    let mut all_pushed = true;
                    for (_, item) in harvested {
                        if inventory.push(item).is_err() {
                            all_pushed = false;
                            break;
                        }
                    }
                    if !all_pushed {
                        send_info(client, Content::localized("hud-survival-garden-bag-full"));
                        continue;
                    }
                    let seeds_added = inventory.push(seed_item).is_ok();
                    clear_crop_sprite(&mut block_change, &terrain, pos);
                    outcome_emitter.emit(Outcome::SurvivalSfx {
                        pos: pos.map(|e| e as f32 + 0.5),
                        kind: SurvivalSfxKind::Harvest,
                    });
                    store.remove_plot_at(pos);
                    if let Some(buf) = inventory_update_buffers.get_mut(ev.entity) {
                        buf.push(comp::InventoryUpdateEvent::Swapped);
                    }
                    if seeds_added {
                        send_info(client, Content::localized("hud-survival-garden-harvested-ok"));
                    } else {
                        send_info(client, Content::localized("hud-survival-garden-bag-full"));
                    }
                    let _ = store.flush();
                    send_snapshot(client, &store, now);
                },
                SurvivalAction::Cook { pos, recipe_key } => {
                    if !in_reach(pos, player_pos, body, scale) {
                        send_info(client, Content::localized("hud-survival-cooking-too-far"));
                        continue;
                    }
                    let is_pot = terrain
                        .get(pos)
                        .ok()
                        .and_then(|block| block.get_sprite())
                        == Some(SpriteKind::CookingPot);
                    if !is_pot {
                        send_info(client, Content::localized("hud-survival-cooking-not-pot"));
                        continue;
                    }
                    let Some(recipe) = survival::cooking_recipe(&recipe_key)
                        .or_else(|| realm_blocks::cooking_recipe(&recipe_key))
                    else {
                        send_info(
                            client,
                            Content::localized("hud-survival-cooking-no-ingredients"),
                        );
                        continue;
                    };
                    if store.job_at(pos).is_some() {
                        send_info(client, Content::localized("hud-survival-cooking-busy"));
                        continue;
                    }
                    let Some(mut inventory) = inventories.get_mut(ev.entity) else {
                        continue;
                    };
                    let can_cook = recipe
                        .inputs
                        .iter()
                        .all(|(item_id, amount)| count_item(&inventory, item_id) >= *amount);
                    if !can_cook {
                        send_info(
                            client,
                            Content::localized("hud-survival-cooking-no-ingredients"),
                        );
                        continue;
                    }
                    for (item_id, amount) in &recipe.inputs {
                        if !consume_item(&mut inventory, item_id, *amount, &ability_map, &msm) {
                            break;
                        }
                    }
                    if !store.start_cooking(
                        pos,
                        uuid,
                        owner_name.clone(),
                        recipe.key.clone(),
                        recipe.output_item_id.clone(),
                        now,
                    ) {
                        send_info(client, Content::localized("hud-survival-cooking-busy"));
                        continue;
                    }
                    outcome_emitter.emit(Outcome::SurvivalSfx {
                        pos: pos.map(|e| e as f32 + 0.5),
                        kind: SurvivalSfxKind::CookingLoop,
                    });
                    if let Some(buf) = inventory_update_buffers.get_mut(ev.entity) {
                        buf.push(comp::InventoryUpdateEvent::Swapped);
                    }
                    send_info(client, Content::localized("hud-survival-cooking-started"));
                    let _ = store.flush();
                    send_snapshot(client, &store, now);
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::overworld_blocks;

    #[test]
    fn rest_action_heals_near_furniture_bed_only() {
        let bed = overworld_blocks::block_placement_for_item(
            "common.items.overworld_library.bed_red",
        )
        .expect("bed block");
        let mut health = comp::Health::new(comp::Body::default());
        let max = health.maximum();
        health.set_fraction(0.25);
        assert_eq!(
            rest_near_bed(Some(bed), false, &mut health),
            Err(RestError::TooFar)
        );
        assert!((health.fraction() - 0.25).abs() < 0.01);
        let healed = rest_near_bed(Some(bed), true, &mut health).expect("bed rest heals");
        assert!(healed > 0.0);
        assert!((health.current() - (max * 0.75).min(max)).abs() < 1.0);

        let chair = overworld_blocks::block_placement_for_item(
            "common.items.overworld_library.chair_oak",
        )
        .expect("chair block");
        let before = health.current();
        assert_eq!(
            rest_near_bed(Some(chair), true, &mut health),
            Err(RestError::NotBed)
        );
        assert_eq!(health.current(), before);

        // Cots are beds too.
        let cot = overworld_blocks::block_placement_for_item(
            "common.items.overworld_library.cot_oak",
        )
        .expect("cot block");
        health.set_fraction(0.5);
        assert!(rest_near_bed(Some(cot), true, &mut health).is_ok());
    }
}
