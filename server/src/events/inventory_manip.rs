use hashbrown::HashSet;
use rand::seq::IteratorRandom;
use specs::{
    DispatcherBuilder, Entities, Entity as EcsEntity, Read, ReadExpect, ReadStorage, SystemData,
    Write, WriteStorage, join::Join, shred,
};
use tracing::{debug, error, warn};
use vek::*;

use common::{
    comp::{
        self, LootOwner, PickupItem,
        group::members,
        inventory::seam::{SeamFusionError, fuse_inventory},
        item::{self, Lantern, MaterialStatManifest, flatten_counted_items, tool::AbilityMap},
        loot_owner::{LootOwnerKind, ONWERSHIP_TIMEOUT_FAST, ONWERSHIP_TIMEOUT_SLOW},
        slot::{self, Slot},
    },
    seamcraft::SeamError,
    consts::MAX_PICKUP_RANGE,
    event::{
        BuffEvent, ChangeBodyEvent, ChangeStanceEvent, CreateItemDropEvent, CreateObjectEvent,
        CreateShipEvent, DeleteEvent, EmitExt, HealthChangeEvent, InventoryManipEvent,
        PoiseChangeEvent, TamePetEvent,
    },
    event_emitters, match_some,
    mounting::VolumePos,
    outcome::Outcome,
    recipe::{self, RecipeBookManifest, default_component_recipe_book},
    resources::{ProgramTime, Time},
    terrain::{Block, SpriteKind},
    trade::Trades,
    uid::{IdMaps, Uid},
    util::find_dist::{self, FindDist},
    vol::ReadVol,
};
use comp::LightEmitter;

use crate::client::Client;
use common::comp::{
    Alignment, CollectFailedReason, Group, InventoryUpdateEvent, SkillSet,
    pet::is_tameable_art,
};
use crate::mythic_beasts::can_tame_with_collar;
use common_net::msg::ServerGeneral;

use super::{ServerEvent, entity_manipulation::emit_effect_events, event_dispatch};

pub(super) fn register_event_systems(builder: &mut DispatcherBuilder) {
    event_dispatch::<InventoryManipEvent>(builder, &[]);
}

/// Whether a collected block is one of the thin realm resource nodes.
fn is_realm_node_block(pos: Vec3<i32>, sprite: SpriteKind) -> bool {
    common::bosses::REALMS.iter().any(|realm| {
        realm.node.is_some_and(|node| {
            node.sprite == sprite
                && (pos.x - node.node_pos[0]).abs() <= 4
                && (pos.y - node.node_pos[1]).abs() <= 4
        })
    })
}

pub fn swap_lantern(
    storage: &mut WriteStorage<LightEmitter>,
    entity: EcsEntity,
    lantern_info: Lantern,
) {
    if let Some(mut light) = storage.get_mut(entity) {
        light.strength = lantern_info.strength();
        light.flicker = lantern_info.flicker();
        light.col = lantern_info.color();
        light.dir = lantern_info.dir;
    }
}

pub fn snuff_lantern(storage: &mut WriteStorage<LightEmitter>, entity: EcsEntity) {
    storage.remove(entity);
}

event_emitters! {
    struct Events[Emitters] {
        tame_pet: TamePetEvent,
        delete: DeleteEvent,
        create_item_drop: CreateItemDropEvent,
        create_object: CreateObjectEvent,
        health_change: HealthChangeEvent,
        poise_change: PoiseChangeEvent,
        buff: BuffEvent,
        change_body: ChangeBodyEvent,
        outcome: Outcome,
        stance: ChangeStanceEvent,
        create_ship: CreateShipEvent,
    }
}
#[derive(SystemData)]
pub struct InventoryManipData<'a> {
    entities: Entities<'a>,
    events: Events<'a>,
    block_change: Write<'a, common_state::BlockChange>,
    trades: Write<'a, Trades>,
    #[cfg(feature = "worldgen")]
    rtsim: specs::WriteExpect<'a, crate::rtsim::RtSim>,
    terrain: ReadExpect<'a, common::terrain::TerrainGrid>,
    id_maps: Read<'a, IdMaps>,
    time: Read<'a, Time>,
    #[cfg(feature = "worldgen")]
    world: ReadExpect<'a, std::sync::Arc<world::World>>,
    #[cfg(feature = "worldgen")]
    index: ReadExpect<'a, world::IndexOwned>,
    program_time: ReadExpect<'a, ProgramTime>,
    ability_map: ReadExpect<'a, AbilityMap>,
    msm: ReadExpect<'a, MaterialStatManifest>,
    rbm: ReadExpect<'a, RecipeBookManifest>,
    npc_events: Read<'a, common::event::EventBus<common::event::CreateNpcEvent>>,
    inventories: WriteStorage<'a, comp::Inventory>,
    items: WriteStorage<'a, comp::PickupItem>,
    inventory_update_buffers: WriteStorage<'a, comp::InventoryUpdateBuffer>,
    light_emitters: WriteStorage<'a, comp::LightEmitter>,
    positions: ReadStorage<'a, comp::Pos>,
    scales: ReadStorage<'a, comp::Scale>,
    colliders: ReadStorage<'a, comp::Collider>,
    character_states: ReadStorage<'a, comp::CharacterState>,
    healths: ReadStorage<'a, comp::Health>,
    uids: ReadStorage<'a, Uid>,
    loot_owners: ReadStorage<'a, comp::LootOwner>,
    alignments: ReadStorage<'a, comp::Alignment>,
    bodies: ReadStorage<'a, comp::Body>,
    players: ReadStorage<'a, comp::Player>,
    skill_sets: ReadStorage<'a, SkillSet>,
    groups: ReadStorage<'a, comp::Group>,
    stats: WriteStorage<'a, comp::Stats>,
    clients: ReadStorage<'a, Client>,
    orientations: ReadStorage<'a, comp::Ori>,
    agents: ReadStorage<'a, comp::Agent>,
    pets: ReadStorage<'a, comp::Pet>,
    masses: ReadStorage<'a, comp::Mass>,
    tech_eras: WriteStorage<'a, comp::TechEra>,
    races: ReadStorage<'a, comp::Race>,
    #[cfg(feature = "worldgen")]
    rtsim_actors: ReadStorage<'a, common::rtsim::ActorId>,
}

impl ServerEvent for InventoryManipEvent {
    type SystemData<'a> = InventoryManipData<'a>;

    fn handle(events: impl ExactSizeIterator<Item = Self>, mut data: Self::SystemData<'_>) {
        let mut emitters = data.events.get_emitters();
        let get_cylinder = |entity| {
            data.positions.get(entity).map(|p| {
                find_dist::Cylinder::from_components(
                    p.0,
                    data.scales.get(entity).copied(),
                    data.colliders.get(entity),
                    data.character_states.get(entity),
                )
            })
        };
        let mut rng = rand::rng();

        let mut dropped_items = Vec::new();

        for InventoryManipEvent(entity, manip) in events {
            let uid = if let Some(uid) = data.uids.get(entity) {
                uid
            } else {
                warn!(
                    "Couldn't get uid for entity {:?} at start of handle_inventory",
                    entity
                );
                continue;
            };
            if data.trades.in_immutable_trade(uid) {
                // manipulating the inventory can mutate the trade
                continue;
            }

            if comp::is_downed_or_dead(data.healths.get(entity), data.character_states.get(entity))
            {
                // Can't manipulate the inventory while downed or dead.
                continue;
            }

            let mut inventory = if let Some(inventory) = data.inventories.get_mut(entity) {
                inventory
            } else {
                error!(
                    ?entity,
                    "Can't manipulate inventory, entity doesn't have one"
                );
                continue;
            };
            match manip {
                comp::InventoryManip::Pickup(pickup_uid) => {
                    let item_entity = if let Some(item_entity) = data.id_maps.uid_entity(pickup_uid)
                    {
                        item_entity
                    } else {
                        // Item entity could not be found - most likely because the entity
                        // attempted to pick up the same item very quickly before its deletion
                        // of the world from the first pickup
                        // attempt was processed.
                        debug!("Failed to get entity for item Uid: {}", pickup_uid);
                        continue;
                    };
                    let entity_cylinder = get_cylinder(entity);

                    // FIXME: Raycast so we can't pick up items through walls.
                    if !within_pickup_range(entity_cylinder, || get_cylinder(item_entity)) {
                        debug!(
                            ?entity_cylinder,
                            "Failed to pick up item as not within range, Uid: {}", pickup_uid
                        );
                        continue;
                    }

                    // If there's a loot owner for the item being picked up, then
                    // determine whether the pickup should be rejected.
                    let ownership_check_passed =
                        data.loot_owners.get(item_entity).is_none_or(|loot_owner| {
                            let can_pickup = loot_owner.can_pickup(
                                *uid,
                                data.groups.get(entity),
                                data.alignments.get(entity),
                                data.stats
                                    .get(entity)
                                    .map(|stats| &stats.original_body)
                                    .or_else(|| data.bodies.get(entity)),
                                data.players.get(entity),
                            );
                            if !can_pickup {
                                let event = InventoryUpdateEvent::EntityCollectFailed {
                                    entity: pickup_uid,
                                    reason: CollectFailedReason::LootOwned {
                                        owner: loot_owner.owner(),
                                        expiry_secs: loot_owner.time_until_expiration().as_secs(),
                                    },
                                };
                                if let Some(buf) = data.inventory_update_buffers.get_mut(entity) {
                                    buf.push(event);
                                }
                            }
                            can_pickup
                        });

                    if !ownership_check_passed {
                        continue;
                    }

                    // First, we remove the item, assuming picking it up will succeed (we do this to
                    // avoid cloning the item, as we should not call Item::clone and it
                    // may be removed!).
                    let item = if let Some(item) = data.items.remove(item_entity) {
                        item
                    } else {
                        // Item component could not be found - most likely because the entity
                        // attempted to pick up the same item very quickly before its deletion of
                        // the world from the first pickup attempt was
                        // processed.
                        debug!(
                            "Failed to delete item component for entity, Uid: {}",
                            pickup_uid
                        );
                        continue;
                    };

                    const ITEM_ENTITY_EXPECT_MESSAGE: &str = "We know item_entity still exist \
                                                              since we just successfully removed \
                                                              its PickupItem component.";

                    let (item, reinsert_item) = item.pick_up();

                    let mut item_msg = item.frontend_item(&data.ability_map, &data.msm);

                    // Next, we try to equip the picked up item
                    let event = match inventory.try_equip(item).or_else(|returned_item| {
                        // If we couldn't equip it (no empty slot for it or unequippable) then
                        // attempt to add the item to the entity's inventory
                        inventory.pickup_item(returned_item)
                    }) {
                        Err((returned_item, inserted)) => {
                            // If we had a `reinsert_item`, merge returned_item into it
                            let returned_item = if let Some(mut reinsert_item) = reinsert_item {
                                reinsert_item
                                    .try_merge(PickupItem::new(
                                        returned_item,
                                        *data.program_time,
                                        true,
                                    ))
                                    .expect(
                                        "We know this item must be mergeable since it is a \
                                         duplicate",
                                    );
                                reinsert_item
                            } else {
                                PickupItem::new(returned_item, *data.program_time, true)
                            };

                            // Inventory was full, so we need to put back the item (note that we
                            // know there was no old item component for
                            // this entity).
                            data.items
                                .insert(item_entity, returned_item)
                                .expect(ITEM_ENTITY_EXPECT_MESSAGE);

                            // If the item was partially picked up, send a loot annoucement.
                            if let Some(inserted) = inserted {
                                // Update the frontend item to the new amount
                                item_msg
                                    .set_amount(inserted.get())
                                    .expect("Inserted must be > 0 and <= item.max_amount()");

                                if let Some(group_id) = data.groups.get(entity) {
                                    announce_loot_to_group(
                                        group_id,
                                        entity,
                                        item_msg.duplicate(&data.ability_map, &data.msm),
                                        &data.clients,
                                        &data.uids,
                                        &data.groups,
                                        &data.alignments,
                                        &data.entities,
                                        &data.ability_map,
                                        &data.msm,
                                    );
                                }
                                InventoryUpdateEvent::Collected(item_msg)
                            } else {
                                InventoryUpdateEvent::EntityCollectFailed {
                                    entity: pickup_uid,
                                    reason: CollectFailedReason::InventoryFull,
                                }
                            }
                        },
                        Ok(_) => {
                            // We succeeded in picking up the item, so we may now delete its old
                            // entity entirely.
                            if let Some(reinsert_item) = reinsert_item {
                                data.items
                                    .insert(item_entity, reinsert_item)
                                    .expect(ITEM_ENTITY_EXPECT_MESSAGE);
                            } else {
                                emitters.emit(DeleteEvent(item_entity));
                            }

                            if let Some(group_id) = data.groups.get(entity) {
                                announce_loot_to_group(
                                    group_id,
                                    entity,
                                    item_msg.duplicate(&data.ability_map, &data.msm),
                                    &data.clients,
                                    &data.uids,
                                    &data.groups,
                                    &data.alignments,
                                    &data.entities,
                                    &data.ability_map,
                                    &data.msm,
                                );
                            }
                            InventoryUpdateEvent::Collected(item_msg)
                        },
                    };

                    if let Some(buf) = data.inventory_update_buffers.get_mut(entity) {
                        buf.push(event);
                    }
                },
                comp::InventoryManip::Collect {
                    sprite_pos,
                    required_item,
                } => {
                    let block = data.terrain.get(sprite_pos).ok().copied();
                    let mut drop_items = Vec::new();
                    let mut inventory_update_buffer = data.inventory_update_buffers.get_mut(entity);

                    if let Some(block) = block {
                        // If there are items to be reclaimed from the block, add it to the
                        // inventory
                        if block.is_directly_collectible()
                            && data.block_change.can_set_block(sprite_pos)
                        {
                            // Send event to rtsim if something was stolen.
                            #[cfg(feature = "worldgen")]
                            if block.is_owned()
                                && let Some(actor) = data.rtsim_actors.get(entity).copied()
                            {
                                data.rtsim.hook_pickup_owned_sprite(
                                    &data.world,
                                    data.index.as_index_ref(),
                                    block
                                        .get_sprite()
                                        .expect("If the block is owned, it is a sprite"),
                                    sprite_pos,
                                    actor,
                                );
                            }
                            // If an item was required to collect the sprite, consume it now
                            if let Some((inv_slot, true)) = required_item {
                                inventory.take(inv_slot, &data.ability_map, &data.msm);
                            }

                            let sprite_cfg = data.terrain.sprite_cfg_at(sprite_pos);
                            if let Some(mut items) =
                                comp::Item::try_reclaim_from_block(block, sprite_cfg)
                            {
                                use rand::RngExt;
                                let mut survival_rng = rand::rng();
                                let world_pos = vek::Vec2::new(
                                    sprite_pos.x as f32,
                                    sprite_pos.y as f32,
                                );
                                if matches!(
                                    block.get_sprite(),
                                    Some(
                                        SpriteKind::LongGrass
                                            | SpriteKind::MediumGrass
                                            | SpriteKind::ShortGrass
                                    )
                                ) {
                                    // Grass drops a common seed for the realm here.
                                    items.clear();
                                    let roll: f32 = survival_rng.random();
                                    if let Some(seed_id) =
                                        common::realm_blocks::common_seed_for_position(world_pos, roll)
                                            .or_else(|| {
                                                common::survival::common_seed_for_position(
                                                    world_pos, roll,
                                                )
                                            })
                                        && let Ok(seed) = comp::Item::new_from_asset(&seed_id)
                                    {
                                        items.push((1, seed));
                                    }
                                } else if block
                                    .get_sprite()
                                    .is_some_and(|sprite| is_realm_node_block(sprite_pos, sprite))
                                {
                                    // Thin realm nodes also drop a rare realm seed.
                                    let roll: f32 = survival_rng.random();
                                    if let Some(seed_id) =
                                        common::realm_blocks::rare_seed_for_position(world_pos, roll)
                                            .or_else(|| {
                                                common::survival::rare_seed_for_position(
                                                    world_pos, roll,
                                                )
                                            })
                                        && let Ok(seed) = comp::Item::new_from_asset(&seed_id)
                                    {
                                        items.push((1, seed));
                                    }
                                }
                                for item in
                                    flatten_counted_items(&items, &data.ability_map, &data.msm)
                                {
                                    let mut item_msg =
                                        item.frontend_item(&data.ability_map, &data.msm);
                                    let do_announce = match inventory.push(item) {
                                        Ok(_) => true,
                                        Err((item, inserted)) => {
                                            drop_items.push(item);
                                            if let Some(inserted) = inserted {
                                                // Update the amount of the frontend item
                                                item_msg.set_amount(inserted.get()).expect(
                                                    "Inserted must be > 0 and <= item.max_amount()",
                                                );
                                                true
                                            } else {
                                                false
                                            }
                                        },
                                    };

                                    if do_announce {
                                        if let Some(group_id) = data.groups.get(entity) {
                                            announce_loot_to_group(
                                                group_id,
                                                entity,
                                                item_msg.duplicate(&data.ability_map, &data.msm),
                                                &data.clients,
                                                &data.uids,
                                                &data.groups,
                                                &data.alignments,
                                                &data.entities,
                                                &data.ability_map,
                                                &data.msm,
                                            );
                                        }
                                        if let Some(ref mut buf) = inventory_update_buffer {
                                            buf.push(InventoryUpdateEvent::Collected(item_msg));
                                        }
                                    }
                                }
                            }

                            // We made sure earlier the block was not already modified this tick
                            data.block_change.set(sprite_pos, block.into_collected());

                            // If the block was a keyhole, remove nearby door blocks
                            // TODO: Abstract this code into a generalised way to do block updates?
                            if let Some(kind_to_destroy) = match block.get_sprite() {
                                Some(SpriteKind::Keyhole) => Some(SpriteKind::KeyDoor),
                                Some(SpriteKind::BoneKeyhole) => Some(SpriteKind::BoneKeyDoor),
                                Some(SpriteKind::HaniwaKeyhole) => Some(SpriteKind::HaniwaKeyDoor),
                                Some(SpriteKind::SahaginKeyhole) => {
                                    Some(SpriteKind::SahaginKeyDoor)
                                },
                                Some(SpriteKind::GlassKeyhole) => Some(SpriteKind::GlassBarrier),
                                Some(SpriteKind::KeyholeBars) => Some(SpriteKind::DoorBars),
                                Some(SpriteKind::TerracottaKeyhole) => {
                                    Some(SpriteKind::TerracottaKeyDoor)
                                },
                                Some(SpriteKind::VampireKeyhole) => {
                                    Some(SpriteKind::VampireKeyDoor)
                                },
                                Some(SpriteKind::MyrmidonKeyhole | SpriteKind::MinotaurKeyhole) => {
                                    Some(SpriteKind::MyrmidonKeyDoor)
                                },
                                _ => None,
                            } {
                                let dirs = [
                                    Vec3::unit_x(),
                                    -Vec3::unit_x(),
                                    Vec3::unit_y(),
                                    -Vec3::unit_y(),
                                    Vec3::unit_z(),
                                    -Vec3::unit_z(),
                                ];
                                let mut destroyed = HashSet::<Vec3<i32>>::default();
                                let mut pending = dirs
                                    .into_iter()
                                    .map(|dir| sprite_pos + dir)
                                    .collect::<HashSet<_>>();
                                // TODO: Replace with `entry` eventually
                                while destroyed.len() < 450 {
                                    if let Some(pos) = pending.iter().next().copied() {
                                        pending.remove(&pos);

                                        if !destroyed.contains(&pos)
                                            && data
                                                .terrain
                                                .get(pos)
                                                .ok()
                                                .and_then(|b| b.get_sprite())
                                                == Some(kind_to_destroy)
                                        {
                                            data.block_change.try_set(pos, Block::empty());
                                            destroyed.insert(pos);
                                            pending.extend(dirs.into_iter().map(|dir| pos + dir));
                                        }
                                    } else {
                                        break;
                                    }
                                }
                            }
                        } else {
                            debug!(
                                "Can't reclaim item from block at pos={}: block is not \
                                 collectable or was already set this tick.",
                                sprite_pos
                            );
                        }
                    }
                    if !drop_items.is_empty()
                        && let Some(ref mut buf) = inventory_update_buffer
                    {
                        buf.push(InventoryUpdateEvent::BlockCollectFailed {
                            pos: sprite_pos,
                            reason: CollectFailedReason::InventoryFull,
                        })
                    }

                    for item in drop_items {
                        emitters.emit(CreateItemDropEvent {
                            pos: comp::Pos(
                                Vec3::new(
                                    sprite_pos.x as f32,
                                    sprite_pos.y as f32,
                                    sprite_pos.z as f32,
                                ) + Vec3::one().with_z(0.0) * 0.5,
                            ),
                            vel: comp::Vel(Vec3::zero()),
                            ori: data.orientations.get(entity).copied().unwrap_or_default(),
                            item: PickupItem::new(item, *data.program_time, true),
                            loot_owner: Some(LootOwner::new(
                                LootOwnerKind::Player(*uid),
                                false,
                                ONWERSHIP_TIMEOUT_FAST,
                            )),
                        });
                    }
                },
                comp::InventoryManip::Use(slot) => {
                    let mut maybe_effect = None;

                    let event = match slot {
                        Slot::Inventory(slot) => {
                            use item::ItemKind;

                            let (is_equippable, lantern_info) =
                                inventory.get(slot).map_or((false, None), |i| {
                                    let kind = i.kind();
                                    let is_equippable = kind.is_equippable();
                                    let lantern_info =
                                        match_some!(&*kind, ItemKind::Lantern(l) => *l);
                                    (is_equippable, lantern_info)
                                });
                            if is_equippable {
                                if let Some(lantern_info) = lantern_info {
                                    swap_lantern(&mut data.light_emitters, entity, lantern_info);
                                }
                                if let Some(pos) = data.positions.get(entity)
                                    && let Ok(Some(unloaded_items)) = inventory.equip(
                                        slot,
                                        *data.time,
                                        &data.ability_map,
                                        &data.msm,
                                    )
                                {
                                    dropped_items.extend(unloaded_items.into_iter().map(|item| {
                                        (
                                            *pos,
                                            data.orientations
                                                .get(entity)
                                                .copied()
                                                .unwrap_or_default(),
                                            PickupItem::new(item, *data.program_time, true),
                                            *uid,
                                        )
                                    }));
                                }
                                Some(InventoryUpdateEvent::Used)
                            } else if let Some(pos) = data.positions.get(entity).map(|p| p.0)
                                && inventory.get(slot).is_some_and(|i| i.item_definition_id().itemdef_id() == Some("common.items.utility.farm_saddle"))
                                && let Some(horse) = (
                                    &data.entities,
                                    &data.bodies,
                                    &data.positions,
                                    &data.alignments,
                                    &data.stats,
                                )
                                    .join()
                                    .filter(|(_, body, p, a, st)| {
                                        **a == Alignment::Owned(*uid)
                                            && common::animals::kind_for_body(body) == Some(common::animals::AnimalKind::Horse)
                                            && !st.animal_saddled
                                            && p.0.distance_squared(pos) < 4.0f32.powi(2)
                                    })
                                    .map(|(e, _, _, _, _)| e)
                                    .next()
                                && let Some(mut st) = data.stats.get_mut(horse)
                            {
                                st.animal_saddled = true;
                                let _ = inventory.take_amount(slot, std::num::NonZeroU32::new(1).unwrap(), &data.ability_map, &data.msm);
                                Some(InventoryUpdateEvent::Used)
                            } else if let Some(pos) = data.positions.get(entity).map(|p| p.0)
                                && {
                                    let held = inventory.get(slot).and_then(|i| i.item_definition_id().itemdef_id().map(|s| s.to_owned())).unwrap_or_default();
                                    common::animals::feed_adult(&held)
                                }
                                && let Some((target, kind, body, target_pos)) = (
                                    &data.entities,
                                    &data.bodies,
                                    &data.positions,
                                    &data.alignments,
                                    &data.stats,
                                )
                                    .join()
                                    .filter(|(_, _, p, a, _)| {
                                        **a == Alignment::Wild
                                            && p.0.distance_squared(pos) < 4.0f32.powi(2)
                                    })
                                    .filter_map(|(e, body, p, _, st)| {
                                        let adult = st.animal_age.is_none_or(|a| a.is_adult());
                                        if !adult || st.animal_fed { return None; }
                                        common::animals::kind_for_body(body).map(|k| {
                                            (e, k, body.clone(), (p.0.distance_squared(pos) * 100.0) as i32)
                                        })
                                    })
                                    .min_by_key(|x: &(EcsEntity, common::animals::AnimalKind, comp::Body, i32)| x.3)
                                    .map(|(e, k, b, _)| (e, k, b, data.positions.get(e).map(|p| p.0).unwrap_or(pos)))
                            {
                                if let Some(mut st) = data.stats.get_mut(target) {
                                    st.animal_fed = true;
                                }
                                let _ = inventory.take_amount(
                                    slot,
                                    std::num::NonZeroU32::new(1).unwrap(),
                                    &data.ability_map,
                                    &data.msm,
                                );
                                if kind == common::animals::AnimalKind::Horse {
                                    emitters.emit(TamePetEvent { owner_entity: entity, pet_entity: target });
                                }
                                let second = if kind == common::animals::AnimalKind::Horse { None } else {
                                    (
                                    &data.entities,
                                    &data.positions,
                                    &data.alignments,
                                    &data.stats,
                                    &data.bodies,
                                )
                                    .join()
                                    .filter(|(e, p, a, st, b)| {
                                        *e != target
                                            && **a == Alignment::Wild
                                            && st.animal_fed
                                            && common::animals::kind_for_body(b) == Some(kind)
                                            && p.0.distance_squared(target_pos) < 8.0f32.powi(2)
                                    })
                                    .map(|(e, _, _, _, _)| e)
                                    .next() };
                                if let Some(other) = second
                                    && let Some(age) = common::animals::breed_baby(kind, kind, true, true)
                                {
                                    if let Some(mut st) = data.stats.get_mut(target) { st.animal_fed = false; }
                                    if let Some(mut st) = data.stats.get_mut(other) { st.animal_fed = false; }
                                    let mut baby_stats = comp::Stats::new(
                                        common::comp::Content::Plain(format!("{} Baby", kind.name())),
                                        body.clone(),
                                    );
                                    baby_stats.animal_age = Some(age);
                                    data.npc_events.emit_now(common::event::CreateNpcEvent {
                                        pos: comp::Pos(target_pos + Vec3::new(0.9, 0.0, 0.0)),
                                        ori: comp::Ori::default(),
                                        npc: common::event::NpcBuilder::new(
                                            baby_stats,
                                            body.clone(),
                                            Alignment::Wild,
                                        )
                                        .with_scale(comp::Scale(0.6)),
                                    });
                                }
                                Some(InventoryUpdateEvent::Used)
                            } else if let Some(pos) = data.positions.get(entity).map(|p| p.0)
                                && let Some((target, hand, output, target_pos)) = (
                                    &data.entities,
                                    &data.bodies,
                                    &data.positions,
                                    &data.alignments,
                                    &data.stats,
                                )
                                    .join()
                                    .filter(|(_, _, p, a, _)| {
                                        **a == Alignment::Wild
                                            && p.0.distance_squared(pos) < 4.0f32.powi(2)
                                    })
                                    .filter_map(|(e, body, p, _, st)| {
                                        let held = inventory.get(slot).and_then(|i| i.item_definition_id().itemdef_id().map(|s| s.to_owned())).unwrap_or_default();
                                        common::animals::produce_offer(body, &held).map(|(h, o)| {
                                            (e, h, o, (p.0.distance_squared(pos) * 100.0) as i32, st.animal_produce_ready)
                                        })
                                    })
                                    .min_by_key(|x| x.3)
                                    .map(|(e, h, o, _, ready)| (e, h, o, ready))
                                && data.program_time.0 >= target_pos
                                && let Ok(new_item) = comp::Item::new_from_asset(output)
                                && inventory.push(new_item).is_ok()
                            {
                                if hand == "common.items.utility.farm_bucket" {
                                    let _ = inventory.take(slot, &data.ability_map, &data.msm);
                                }
                                if let Some(mut st) = data.stats.get_mut(target) {
                                    st.animal_produce_ready = data.program_time.0 + 3.0;
                                }
                                Some(InventoryUpdateEvent::Used)
                            } else if let Some(pos) = data.positions.get(entity).map(|p| p.0)
                                && let Some(item_id) = inventory.get(slot).and_then(|i| {
                                    i.item_definition_id().itemdef_id().map(str::to_owned)
                                })
                                && common::overworld_round6_pets::is_round5_taming_item(&item_id)
                                && (&data.alignments, &data.agents, data.pets.mask())
                                    .join()
                                    .filter(|(alignment, _, _)| {
                                        alignment == &&comp::Alignment::Owned(*uid)
                                    })
                                    .count()
                                    < crate::overworld_pets::MAX_OWNED_PETS
                                && let Some((target, pet_id)) = {
                                    let candidates = (
                                        &data.entities,
                                        &data.positions,
                                        &data.alignments,
                                        &data.stats,
                                    )
                                        .join()
                                        .map(|(entity, position, alignment, stats)| {
                                            crate::overworld_pets::TameCandidate {
                                                entity,
                                                pos: position.0,
                                                alignment: *alignment,
                                                overworld_art: stats.overworld_art.clone(),
                                            }
                                        })
                                        .collect::<Vec<_>>();
                                    crate::overworld_pets::pick_tame_target(
                                        pos,
                                        &item_id,
                                        &candidates,
                                    )
                                }
                            {
                                // Round 5 pets are tamed by using their exact
                                // food item on the wild pet. One item is eaten.
                                let consumed = crate::overworld_pets::consume_taming_item(
                                    &mut *inventory,
                                    slot,
                                    &item_id,
                                    &data.ability_map,
                                    &data.msm,
                                );
                                if consumed {
                                    emitters.emit(TamePetEvent {
                                        owner_entity: entity,
                                        pet_entity: target,
                                    });
                                    let sound_pos = data
                                        .positions
                                        .get(target)
                                        .map(|p| p.0)
                                        .unwrap_or(pos);
                                    if let Some(file) =
                                        common::overworld_round6_pets::tame_sound_asset(pet_id)
                                    {
                                        emitters.emit(Outcome::OverworldSfx {
                                            pos: sound_pos,
                                            file,
                                            volume: 1.0,
                                        });
                                    }
                                }
                                Some(InventoryUpdateEvent::Used)
                            } else if let Some(item) =
                                inventory.take(slot, &data.ability_map, &data.msm)
                            {
                                match &*item.kind() {
                                    ItemKind::Consumable {
                                        effects, container, ..
                                    } => {
                                        maybe_effect = Some(effects.clone());

                                        if let Some(container) = container
                                            && let Ok(container_item) =
                                                comp::Item::new_from_item_definition_id(
                                                    container.as_ref(),
                                                    &data.ability_map,
                                                    &data.msm,
                                                )
                                        {
                                            let is_pet = matches!(
                                                data.alignments.get(entity),
                                                Some(comp::Alignment::Owned(owner_id)) if owner_id != uid
                                            );
                                            let result = if is_pet {
                                                Err((container_item, None))
                                            } else {
                                                inventory.push(container_item)
                                            };

                                            if let Err((overflow_item, _)) = result
                                                && let Some(pos) = data.positions.get(entity)
                                            {
                                                dropped_items.push((
                                                    *pos,
                                                    data.orientations
                                                        .get(entity)
                                                        .copied()
                                                        .unwrap_or_default(),
                                                    PickupItem::new(
                                                        overflow_item,
                                                        *data.program_time,
                                                        true,
                                                    ),
                                                    *uid,
                                                ));
                                            }
                                        }

                                        Some(InventoryUpdateEvent::Consumed((&item).into()))
                                    },
                                    ItemKind::Utility {
                                        kind: item::Utility::Boat,
                                        ..
                                    } => {
                                        let boat = item
                                            .item_definition_id()
                                            .itemdef_id()
                                            .and_then(common::ocean::boat_by_item_id);
                                        let placed = boat.and_then(|boat| {
                                            let pos = data.positions.get(entity)?.0;
                                            let below = pos.map(|e| e.floor() as i32);
                                            let in_water = data
                                                .terrain
                                                .get(below)
                                                .ok()
                                                .is_some_and(|block| {
                                                    block.kind() == common::terrain::BlockKind::Water
                                                });
                                            if !in_water {
                                                return None;
                                            }
                                            common::ocean::place_boat(
                                                boat.item_id.as_str(),
                                                pos + Vec3::unit_z(),
                                                4.0,
                                            )
                                        });
                                        if let Some(placed) = placed {
                                            emitters.emit(CreateShipEvent {
                                                pos: comp::Pos(placed.pos),
                                                ori: placed.ori,
                                                ship: placed.ship,
                                                rtsim_actor: None,
                                                driver: None,
                                            });
                                            Some(InventoryUpdateEvent::Consumed((&item).into()))
                                        } else {
                                            let _ = inventory.insert_or_stack_at(slot, item);
                                            Some(InventoryUpdateEvent::Used)
                                        }
                                    },
                                    ItemKind::Utility {
                                        kind: item::Utility::Collar,
                                        ..
                                    } => {
                                        const MAX_PETS: usize = 3;
                                        let reinsert = if let Some(pos) = data.positions.get(entity)
                                        {
                                            if (&data.alignments, &data.agents, data.pets.mask())
                                                .join()
                                                .filter(|(alignment, _, _)| {
                                                    alignment == &&comp::Alignment::Owned(*uid)
                                                })
                                                .count()
                                                >= MAX_PETS
                                            {
                                                true
                                            } else if let Some(tameable_entity) = {
                                                (
                                                    &data.entities,
                                                    &data.bodies,
                                                    &data.positions,
                                                    &data.alignments,
                                                    &data.stats,
                                                )
                                                    .join()
                                                    .filter(|(_, _, wild_pos, _, _)| {
                                                        wild_pos.0.distance_squared(pos.0)
                                                            < 5.0f32.powi(2)
                                                    })
                                                    .filter(|(_, body, _, alignment, stats)| {
                                                        alignment == &&Alignment::Wild
                                                            && is_tameable_art(
                                                                body,
                                                                stats.overworld_art.as_deref(),
                                                            )
                                                    })
                                                    .filter(|(_, _, _, _, stats)| {
                                                        let level = data
                                                            .skill_sets
                                                            .get(entity)
                                                            .map(|skills| {
                                                                crate::mob_runtime::player_level_from_skills(skills)
                                                            })
                                                            .unwrap_or(1);
                                                        can_tame_with_collar(
                                                            level,
                                                            stats.overworld_art.as_deref(),
                                                        )
                                                    })
                                                    .min_by_key(|(_, _, wild_pos, _, _)| {
                                                        (wild_pos.0.distance_squared(pos.0) * 100.0)
                                                            as i32
                                                    })
                                                    .map(|(entity, _, _, _, _)| entity)
                                            } {
                                                emitters.emit(TamePetEvent {
                                                    owner_entity: entity,
                                                    pet_entity: tameable_entity,
                                                });
                                                false
                                            } else {
                                                true
                                            }
                                        } else {
                                            true
                                        };

                                        if reinsert {
                                            let _ = inventory.insert_or_stack_at(slot, item);
                                        }

                                        Some(InventoryUpdateEvent::Used)
                                    },
                                    ItemKind::RecipeGroup { .. } => {
                                        match inventory.push_recipe_group(item) {
                                            Ok(()) => {
                                                if let Some(client) = data.clients.get(entity) {
                                                    client.send_fallible(
                                                        ServerGeneral::UpdateRecipes,
                                                    );
                                                }
                                                Some(InventoryUpdateEvent::Used)
                                            },
                                            Err(item) => {
                                                inventory.insert_or_stack_at(slot, item).expect(
                                                    "slot was just vacated of item, so it \
                                                     definitely fits there.",
                                                );
                                                None
                                            },
                                        }
                                    },
                                    _ => {
                                        inventory.insert_or_stack_at(slot, item).expect(
                                            "slot was just vacated of item, so it definitely fits \
                                             there.",
                                        );
                                        None
                                    },
                                }
                            } else {
                                None
                            }
                        },
                        Slot::Equip(slot) => {
                            if slot == slot::EquipSlot::Lantern {
                                snuff_lantern(&mut data.light_emitters, entity);
                            }

                            if let Some(pos) = data.positions.get(entity) {
                                // Unequip the item, any items that no longer fit within the
                                // inventory (due to unequipping a
                                // bag for example) will be dropped on the floor
                                if let Ok(Some(leftover_items)) =
                                    inventory.unequip(slot, *data.time)
                                {
                                    dropped_items.extend(leftover_items.into_iter().map(|item| {
                                        (
                                            *pos,
                                            data.orientations
                                                .get(entity)
                                                .copied()
                                                .unwrap_or_default(),
                                            PickupItem::new(item, *data.program_time, true),
                                            *uid,
                                        )
                                    }));
                                }
                            }
                            Some(InventoryUpdateEvent::Used)
                        },
                        // Items in overflow slots cannot be used
                        Slot::Overflow(_) => None,
                    };

                    if let Some(effects) = maybe_effect {
                        match effects {
                            item::Effects::Any(effects) => {
                                if let Some(effect) = effects.into_iter().choose(&mut rng) {
                                    emit_effect_events(
                                        &mut emitters,
                                        *data.time,
                                        entity,
                                        effect,
                                        None,
                                        data.inventories.get(entity),
                                        &data.msm,
                                        data.character_states.get(entity),
                                        data.stats.get(entity),
                                        data.masses.get(entity),
                                        None,
                                        data.bodies.get(entity),
                                        data.positions.get(entity),
                                    );
                                }
                            },
                            item::Effects::All(effects) => {
                                for effect in effects {
                                    emit_effect_events(
                                        &mut emitters,
                                        *data.time,
                                        entity,
                                        effect,
                                        None,
                                        data.inventories.get(entity),
                                        &data.msm,
                                        data.character_states.get(entity),
                                        data.stats.get(entity),
                                        data.masses.get(entity),
                                        None,
                                        data.bodies.get(entity),
                                        data.positions.get(entity),
                                    );
                                }
                            },
                            item::Effects::One(effect) => {
                                emit_effect_events(
                                    &mut emitters,
                                    *data.time,
                                    entity,
                                    effect,
                                    None,
                                    data.inventories.get(entity),
                                    &data.msm,
                                    data.character_states.get(entity),
                                    data.stats.get(entity),
                                    data.masses.get(entity),
                                    None,
                                    data.bodies.get(entity),
                                    data.positions.get(entity),
                                );
                            },
                        }
                    }
                    if let Some(event) = event
                        && let Some(buf) = data.inventory_update_buffers.get_mut(entity)
                    {
                        buf.push(event);
                    }
                },
                comp::InventoryManip::Swap(a, b) => {
                    use item::ItemKind;

                    if let Some(lantern_info) = match (a, b) {
                        // Only current possible lantern swap is between Slot::Inventory and
                        // Slot::Equip add more cases if needed
                        (Slot::Equip(slot::EquipSlot::Lantern), Slot::Inventory(slot))
                        | (Slot::Inventory(slot), Slot::Equip(slot::EquipSlot::Lantern)) => {
                            inventory
                                .get(slot)
                                .and_then(|i| match_some!(&*i.kind(), ItemKind::Lantern(l) => *l))
                        },
                        _ => None,
                    } {
                        swap_lantern(&mut data.light_emitters, entity, lantern_info);
                    }

                    if let Some(pos) = data.positions.get(entity) {
                        let mut merged_stacks = false;

                        // If both slots have items and we're attempting to drag from one stack
                        // into another, stack the items.
                        if let (Slot::Inventory(slot_a), Slot::Inventory(slot_b)) = (a, b) {
                            merged_stacks |= inventory.merge_stack_into(slot_a, slot_b);
                        }

                        // If the stacks weren't mergable carry out a swap.
                        if !merged_stacks {
                            dropped_items.extend(inventory.swap(a, b, *data.time).into_iter().map(
                                |item| {
                                    (
                                        *pos,
                                        data.orientations.get(entity).copied().unwrap_or_default(),
                                        PickupItem::new(item, *data.program_time, true),
                                        *uid,
                                    )
                                },
                            ));
                        }
                    }

                    if let Some(buf) = data.inventory_update_buffers.get_mut(entity) {
                        buf.push(InventoryUpdateEvent::Swapped);
                    }
                },
                comp::InventoryManip::SplitSwap(slot, target) => {
                    // If both slots have items and we're attempting to split from one stack
                    // into another, ensure that they are the same type of item. If they are
                    // the same type do nothing, as you don't want to overwrite the existing item.

                    if let (
                        Slot::Inventory(source_inv_slot_id),
                        Slot::Inventory(target_inv_slot_id),
                    ) = (slot, target)
                        && let Some(source_item) = inventory.get(source_inv_slot_id)
                        && let Some(target_item) = inventory.get(target_inv_slot_id)
                        && source_item != target_item
                    {
                        continue;
                    }

                    let item = match slot {
                        Slot::Inventory(slot) => {
                            inventory.take_half(slot, &data.ability_map, &data.msm)
                        },
                        Slot::Equip(_) => None,
                        Slot::Overflow(_) => None,
                    };

                    if let Some(item) = item
                        && let Slot::Inventory(target) = target
                    {
                        inventory.insert_or_stack_at(target, item).ok();
                    }

                    if let Some(buf) = data.inventory_update_buffers.get_mut(entity) {
                        buf.push(InventoryUpdateEvent::Swapped);
                    }
                },
                comp::InventoryManip::Drop(slot) => {
                    let item = match slot {
                        Slot::Inventory(slot) => inventory.remove(slot),
                        Slot::Equip(slot) => inventory.replace_loadout_item(slot, None, *data.time),
                        Slot::Overflow(slot) => inventory.overflow_remove(slot),
                    };

                    // FIXME: We should really require the drop and write to be atomic!
                    if let (Some(mut item), Some(pos)) = (item, data.positions.get(entity)) {
                        item.put_in_world();
                        dropped_items.push((
                            *pos,
                            data.orientations.get(entity).copied().unwrap_or_default(),
                            PickupItem::new(item, *data.program_time, true),
                            *uid,
                        ));
                    }
                    if let Some(buf) = data.inventory_update_buffers.get_mut(entity) {
                        buf.push(InventoryUpdateEvent::Dropped);
                    }
                },
                comp::InventoryManip::SplitDrop(slot) => {
                    let item = match slot {
                        Slot::Inventory(slot) => {
                            inventory.take_half(slot, &data.ability_map, &data.msm)
                        },
                        Slot::Equip(_) => None,
                        Slot::Overflow(o) => {
                            inventory.overflow_take_half(o, &data.ability_map, &data.msm)
                        },
                    };

                    // FIXME: We should really require the drop and write to be atomic!
                    if let (Some(mut item), Some(pos)) = (item, data.positions.get(entity)) {
                        item.put_in_world();
                        dropped_items.push((
                            *pos,
                            data.orientations.get(entity).copied().unwrap_or_default(),
                            PickupItem::new(item, *data.program_time, true),
                            *uid,
                        ));
                    }
                    if let Some(buf) = data.inventory_update_buffers.get_mut(entity) {
                        buf.push(InventoryUpdateEvent::Dropped);
                    }
                },
                comp::InventoryManip::CraftRecipe {
                    craft_event,
                    craft_sprite,
                } => {
                    use comp::controller::CraftEvent;
                    use recipe::ComponentKey;

                    let get_craft_sprite = |sprite_pos: Option<VolumePos>| {
                        sprite_pos
                            .filter(|pos| {
                                let entity_cylinder = get_cylinder(entity);
                                let in_range = within_pickup_range(entity_cylinder, || {
                                    pos.get_block_and_transform(
                                        &data.terrain,
                                        &data.id_maps,
                                        |e| {
                                            data.positions
                                                .get(e)
                                                .copied()
                                                .zip(data.orientations.get(e).copied())
                                        },
                                        &data.colliders,
                                    )
                                    .map(|(mat, _)| mat.mul_point(Vec3::broadcast(0.5)))
                                });
                                if !in_range {
                                    debug!(
                                        ?entity_cylinder,
                                        "Failed to craft recipe as not within range of required \
                                         sprite, sprite pos: {:?}",
                                        pos
                                    );
                                }
                                in_range
                            })
                            .and_then(|pos| {
                                pos.get_block(&data.terrain, &data.id_maps, &data.colliders)
                            })
                            .and_then(|block| block.get_sprite())
                    };

                    let current_era = data
                        .tech_eras
                        .get(entity)
                        .map(|era| era.current)
                        .unwrap_or_default();
                    let race_id = data
                        .races
                        .get(entity)
                        .and_then(|race| race.race.clone());
                    let crafted_items = match craft_event {
                        CraftEvent::Simple {
                            recipe,
                            slots,
                            amount,
                        } => {
                            let filtered_recipe = inventory
                                .get_recipe(&recipe, &data.rbm)
                                .cloned()
                                .filter(|r| {
                                    common::tech_era::can_use_recipe(
                                        &recipe,
                                        r.era,
                                        current_era,
                                        race_id.as_deref(),
                                    ) && if let Some(needed_sprite) = r.craft_sprite {
                                        let sprite = get_craft_sprite(craft_sprite);
                                        Some(needed_sprite) == sprite
                                    } else {
                                        true
                                    }
                                });
                            if let Some(recipe) = filtered_recipe {
                                let items = (0..amount)
                                    .filter_map(|_| {
                                        recipe
                                            .craft_simple(
                                                &mut inventory,
                                                slots.clone(),
                                                &data.ability_map,
                                                &data.msm,
                                            )
                                            .ok()
                                    })
                                    .flatten()
                                    .collect::<Vec<_>>();

                                if items.is_empty() { None } else { Some(items) }
                            } else {
                                None
                            }
                        },
                        CraftEvent::SeamFuse {
                            first_slot,
                            first_trait,
                            second_slot,
                            second_trait,
                            temper,
                        } => {
                            let sprite = get_craft_sprite(craft_sprite);
                            match seam_fuse_at_station(
                                sprite,
                                &mut inventory,
                                first_slot,
                                first_trait,
                                second_slot,
                                second_trait,
                                temper,
                                &data.ability_map,
                                &data.msm,
                            ) {
                                Ok(item) => Some(vec![item]),
                                Err(reject) => {
                                    if let Some(client) = data.clients.get(entity) {
                                        client.send_fallible(ServerGeneral::server_msg(
                                            comp::ChatType::CommandError,
                                            seam_fuse_reject_content(reject),
                                        ));
                                    }
                                    None
                                },
                            }
                        },
                        CraftEvent::Salvage(slot) => {
                            let sprite = get_craft_sprite(craft_sprite);
                            if matches!(sprite, Some(SpriteKind::DismantlingBench)) {
                                recipe::try_salvage(
                                    &mut inventory,
                                    slot,
                                    &data.ability_map,
                                    &data.msm,
                                )
                                .ok()
                            } else {
                                None
                            }
                        },
                        CraftEvent::ModularWeapon {
                            primary_component,
                            secondary_component,
                        } => {
                            let sprite = get_craft_sprite(craft_sprite);
                            if matches!(sprite, Some(SpriteKind::CraftingBench)) {
                                recipe::modular_weapon(
                                    &mut inventory,
                                    primary_component,
                                    secondary_component,
                                    &data.ability_map,
                                    &data.msm,
                                )
                                .ok()
                                .map(|item| vec![item])
                            } else {
                                None
                            }
                        },
                        CraftEvent::ModularWeaponPrimaryComponent {
                            toolkind,
                            material,
                            modifier,
                            slots,
                        } => {
                            let component_recipes = default_component_recipe_book().read();
                            let item_id = |slot| {
                                inventory.get(slot).and_then(|item| {
                                    item.item_definition_id().itemdef_id().map(String::from)
                                })
                            };
                            if let Some(material_item_id) = item_id(material) {
                                component_recipes
                                    .get(&ComponentKey {
                                        toolkind,
                                        material: material_item_id,
                                        modifier: modifier.and_then(item_id),
                                    })
                                    .filter(|r| {
                                        let sprite = if let Some(needed_sprite) = r.craft_sprite {
                                            let sprite = get_craft_sprite(craft_sprite);
                                            Some(needed_sprite) == sprite
                                        } else {
                                            true
                                        };
                                        let known = inventory.recipe_is_known(&r.recipe_book_key);
                                        sprite && known
                                    })
                                    .and_then(|r| {
                                        r.craft_component(
                                            &mut inventory,
                                            material,
                                            modifier,
                                            slots,
                                            &data.ability_map,
                                            &data.msm,
                                        )
                                        .ok()
                                    })
                            } else {
                                None
                            }
                        },
                        CraftEvent::Repair(item) => {
                            let sprite = get_craft_sprite(craft_sprite);
                            if matches!(sprite, Some(SpriteKind::RepairBench)) {
                                inventory.repair_item_at_slot(item, &data.ability_map, &data.msm);
                            } else if matches!(sprite, Some(SpriteKind::Anvil))
                                && let comp::inventory::slot::Slot::Inventory(inv_slot) = item
                            {
                                // Anvil repair costs bars based on durability lost.
                                let _ = common::smithing::repair_at_anvil(
                                    &mut inventory,
                                    inv_slot,
                                    &data.ability_map,
                                    &data.msm,
                                );
                            }
                            None
                        },
                        CraftEvent::ResearchEra => {
                            let sprite = get_craft_sprite(craft_sprite);
                            if !matches!(sprite, Some(SpriteKind::Seamforge)) {
                                if let Some(client) = data.clients.get(entity) {
                                    client.send_fallible(ServerGeneral::server_msg(
                                        comp::ChatType::CommandError,
                                        comp::Content::localized(
                                            "hud-tech_era-research-rejected-no-station",
                                        ),
                                    ));
                                }
                                None
                            } else if let Some(mut tech_era) = data.tech_eras.get_mut(entity) {
                                match research_era_at_seamforge(
                                    &mut inventory,
                                    &mut tech_era,
                                    &data.ability_map,
                                    &data.msm,
                                ) {
                                    Ok(era) => {
                                        if let Some(buf) =
                                            data.inventory_update_buffers.get_mut(entity)
                                        {
                                            buf.push(InventoryUpdateEvent::Craft);
                                        }
                                        if let Some(client) = data.clients.get(entity) {
                                            client.send_fallible(ServerGeneral::server_msg(
                                                comp::ChatType::CommandInfo,
                                                comp::Content::Plain(format!(
                                                    "Research complete: {}. You can now craft {} recipes.",
                                                    era.name(),
                                                    era.name(),
                                                )),
                                            ));
                                        }
                                    },
                                    Err(reject) => {
                                        if let Some(client) = data.clients.get(entity) {
                                            client.send_fallible(ServerGeneral::server_msg(
                                                comp::ChatType::CommandError,
                                                comp::Content::localized(reject.key()),
                                            ));
                                        }
                                    },
                                }
                                None
                            } else {
                                None
                            }
                        },
                    };

                    // Attempt to insert items into inventory, dropping them if there is not enough
                    // space
                    let items_were_crafted = if let Some(crafted_items) = crafted_items {
                        let mut dropped: Vec<PickupItem> = Vec::new();
                        for item in crafted_items {
                            if let Err((item, _inserted)) = inventory.push(item) {
                                let item = PickupItem::new(item, *data.program_time, true);
                                if let Some(can_merge) =
                                    dropped.iter_mut().find(|other| other.can_merge(&item))
                                {
                                    can_merge
                                        .try_merge(item)
                                        .expect("We know these items can be merged");
                                } else {
                                    dropped.push(item);
                                }
                            }
                        }

                        if !dropped.is_empty()
                            && let Some(pos) = data.positions.get(entity)
                        {
                            for item in dropped {
                                dropped_items.push((
                                    *pos,
                                    data.orientations.get(entity).copied().unwrap_or_default(),
                                    item,
                                    *uid,
                                ));
                            }
                        }

                        true
                    } else {
                        false
                    };

                    // FIXME: We should really require the drop and write to be atomic!
                    if items_were_crafted
                        && let Some(buf) = data.inventory_update_buffers.get_mut(entity)
                    {
                        buf.push(InventoryUpdateEvent::Craft);
                    }
                },
                comp::InventoryManip::Sort(sort_order) => {
                    inventory.sort(sort_order);
                },
                comp::InventoryManip::SwapEquippedWeapons => {
                    inventory.swap_equipped_weapons(*data.time);
                },
                comp::InventoryManip::Delete(slot, amount) => {
                    let _ = inventory.take_amount(slot, amount, &data.ability_map, &data.msm);
                },
            }
            if data.trades.in_mutable_trade(uid) {
                // manipulating the inventory mutated the trade, so reset the accept flags
                data.trades.implicit_mutation_occurred(uid);
            }
        }

        // Drop items, Debug items should simply disappear when dropped
        for (pos, ori, mut item, owner) in dropped_items
            .into_iter()
            .filter(|(_, _, i, _)| !matches!(i.item().quality(), item::Quality::Debug))
        {
            item.remove_debug_items();

            emitters.emit(CreateItemDropEvent {
                pos,
                vel: comp::Vel::default(),
                ori,
                item,
                loot_owner: Some(LootOwner::new(
                    LootOwnerKind::Player(owner),
                    true,
                    ONWERSHIP_TIMEOUT_SLOW,
                )),
            })
        }
    }
}

/// Why the server refused a Seamcraft fusion request. The inventory is
/// unchanged for every rejection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SeamFuseReject {
    NotAtSeamforge,
    Fusion(SeamFusionError),
}

/// Validate the Seamforge station and fuse two inventory items on the server.
/// Returns the fused item without inserting it; the caller pushes it into the
/// inventory and marks the craft event.
fn seam_fuse_at_station(
    station: Option<SpriteKind>,
    inventory: &mut comp::Inventory,
    first_slot: slot::InvSlotId,
    first_trait: common::seamcraft::SeamTrait,
    second_slot: slot::InvSlotId,
    second_trait: common::seamcraft::SeamTrait,
    temper: common::seamcraft::Temper,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) -> Result<comp::Item, SeamFuseReject> {
    if !matches!(station, Some(SpriteKind::Seamforge)) {
        return Err(SeamFuseReject::NotAtSeamforge);
    }
    fuse_inventory(
        inventory,
        first_slot,
        first_trait,
        second_slot,
        second_trait,
        temper,
        ability_map,
        msm,
    )
    .map_err(SeamFuseReject::Fusion)
}

/// Why the server refused a tech-era research request. The inventory is
/// unchanged for every rejection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResearchEraReject {
    MaxEra,
    MissingMaterials,
}

impl ResearchEraReject {
    fn key(self) -> &'static str {
        match self {
            Self::MaxEra => "hud-tech_era-research-rejected-max-era",
            Self::MissingMaterials => "hud-tech_era-research-rejected-materials",
        }
    }
}

/// Validate and consume the next era's research materials at a Seamforge, then
/// advance the character's saved tech era.
fn research_era_at_seamforge(
    inventory: &mut comp::Inventory,
    tech_era: &mut common::comp::TechEra,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) -> Result<common::tech_era::EraId, ResearchEraReject> {
    let Some(next_def) = common::tech_era::next_research(tech_era.current) else {
        return Err(ResearchEraReject::MaxEra);
    };
    let available = |inventory: &comp::Inventory, item_id: &str| -> u32 {
        inventory
            .slots_with_id()
            .filter_map(|(_, slot)| slot.as_ref())
            .filter(|item| item.item_definition_id().itemdef_id() == Some(item_id))
            .map(|item| item.amount())
            .sum()
    };
    for cost in &next_def.research_cost {
        if available(inventory, &cost.item) < cost.amount {
            return Err(ResearchEraReject::MissingMaterials);
        }
    }
    for cost in &next_def.research_cost {
        let mut remaining = cost.amount;
        while remaining > 0 {
            let slot = inventory.slots_with_id().find_map(|(slot_id, slot)| {
                let item = slot.as_ref()?;
                (item.item_definition_id().itemdef_id() == Some(cost.item.as_str()))
                    .then_some((slot_id, item.amount()))
            });
            let Some((slot_id, amount)) = slot else {
                return Err(ResearchEraReject::MissingMaterials);
            };
            let take = remaining.min(amount).max(1);
            let _ = inventory.take_amount(
                slot_id,
                std::num::NonZeroU32::new(take).expect("take is non-zero"),
                ability_map,
                msm,
            );
            remaining -= take;
        }
    }
    let era = next_def.id;
    if tech_era.unlock_era(era) {
        Ok(era)
    } else {
        Err(ResearchEraReject::MaxEra)
    }
}

/// Localized chat message content for a refused fusion request.
fn seam_fuse_reject_content(reject: SeamFuseReject) -> comp::Content {
    let key = match reject {
        SeamFuseReject::NotAtSeamforge => "hud-crafting-seamcraft-rejected-no-station",
        SeamFuseReject::Fusion(SeamFusionError::MissingItem) => {
            "hud-crafting-seamcraft-rejected-missing-item"
        },
        SeamFuseReject::Fusion(SeamFusionError::AlreadySeamed) => {
            "hud-crafting-seamcraft-rejected-already-seamed"
        },
        SeamFuseReject::Fusion(SeamFusionError::StackedItem) => {
            "hud-crafting-seamcraft-rejected-stacked"
        },
        SeamFuseReject::Fusion(SeamFusionError::Seam(SeamError::SameItem)) => {
            "hud-crafting-seamcraft-rejected-same-item"
        },
        SeamFuseReject::Fusion(SeamFusionError::Seam(SeamError::TraitNotOnItem { .. })) => {
            "hud-crafting-seamcraft-rejected-trait-not-on-item"
        },
        SeamFuseReject::Fusion(SeamFusionError::Seam(SeamError::DuplicateTrait(_))) => {
            "hud-crafting-seamcraft-rejected-duplicate"
        },
        SeamFuseReject::Fusion(SeamFusionError::Seam(SeamError::ConflictingTraits(..))) => {
            "hud-crafting-seamcraft-rejected-conflict"
        },
    };
    comp::Content::localized(key)
}

fn within_pickup_range<S: FindDist<find_dist::Cylinder>>(
    entity_cylinder: Option<find_dist::Cylinder>,
    shape_fn: impl FnOnce() -> Option<S>,
) -> bool {
    entity_cylinder
        .and_then(|entity_cylinder| {
            shape_fn().map(|shape| shape.min_distance(entity_cylinder) < MAX_PICKUP_RANGE)
        })
        .unwrap_or(false)
}

fn announce_loot_to_group(
    group_id: &Group,
    entity: EcsEntity,
    item: comp::FrontendItem,
    clients: &ReadStorage<Client>,
    uids: &ReadStorage<Uid>,
    groups: &ReadStorage<comp::Group>,
    alignments: &ReadStorage<comp::Alignment>,
    entities: &Entities,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) {
    if let Some(uid) = uids.get(entity) {
        members(*group_id, groups, entities, alignments, uids)
            .filter(|(member_e, _)| member_e != &entity)
            .for_each(|(e, _)| {
                clients.get(e).map(|c| {
                    c.send_fallible(ServerGeneral::GroupInventoryUpdate(
                        item.duplicate(ability_map, msm),
                        *uid,
                    ));
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use vek::Vec3;

    use common::comp::Pos;
    use find_dist::*;

    use super::*;

    // Helper function
    fn test_cylinder(pos: Pos) -> Option<Cylinder> {
        Some(Cylinder::from_components(pos.0, None, None, None))
    }

    #[test]
    fn pickup_distance_within_range() {
        let position = Pos(Vec3::zero());
        let item_position = Pos(Vec3::one());

        assert!(within_pickup_range(test_cylinder(position), || {
            test_cylinder(item_position)
        },),);
    }

    #[test]
    fn pickup_distance_not_within_range() {
        let position = Pos(Vec3::zero());
        let item_position = Pos(Vec3::one() * 500.0);

        assert!(!within_pickup_range(test_cylinder(position), || {
            test_cylinder(item_position)
        },),);
    }

    fn localized_content_key(content: comp::Content) -> Option<String> {
        match content {
            comp::Content::Localized { key, .. } => Some(key),
            _ => None,
        }
    }

    fn seam_fuse_test_inventory(items: &[&str]) -> comp::Inventory {
        let mut inventory = comp::Inventory::with_empty();
        for item in items {
            inventory
                .push(comp::Item::new_from_asset_expect(item))
                .expect("test inventory has room");
        }
        inventory
    }

    fn seam_fuse_test_inputs() -> (
        &'static str,
        &'static str,
        slot::InvSlotId,
        slot::InvSlotId,
    ) {
        // Staff carries Emberbound/Frostbound/Venombound; sceptre carries
        // Tidetouched/Runebound/Seamweaver.
        (
            "common.items.weapons.staff.starter_staff",
            "common.items.weapons.sceptre.starter_sceptre",
            slot::InvSlotId::new(0, 0),
            slot::InvSlotId::new(0, 1),
        )
    }

    #[test]
    fn seam_fuse_server_flow_rolls_traits_and_charges_second_item() {
        use common::seamcraft::{SeamKind, SeamTrait, Temper};

        let (first_item, second_item, first_slot, second_slot) = seam_fuse_test_inputs();
        let mut inventory = seam_fuse_test_inventory(&[first_item, second_item]);
        let ability_map = AbilityMap::load().read();
        let msm = MaterialStatManifest::load().read();
        let fused = seam_fuse_at_station(
            Some(SpriteKind::Seamforge),
            &mut inventory,
            first_slot,
            SeamTrait::Emberbound,
            second_slot,
            SeamTrait::Runebound,
            Temper::Overcharge,
            &ability_map,
            &msm,
        )
        .expect("valid fusion at a Seamforge");
        assert_eq!(fused.seam().map(|seam| seam.traits), Some([SeamTrait::Emberbound, SeamTrait::Runebound]));
        assert_eq!(fused.seam().map(|seam| seam.kind), Some(SeamKind::Overcharged));
        assert!(inventory.get(first_slot).is_none());
        assert!(inventory.get(second_slot).is_none());
        inventory.push(fused).expect("fused item fits after taking both");
        assert_eq!(inventory.slots().filter(|slot| slot.is_some()).count(), 1);
    }

    #[test]
    fn seam_fuse_server_flow_rejects_conflict_and_keeps_items() {
        use common::seamcraft::{SeamTrait, Temper};

        let (first_item, second_item, first_slot, second_slot) = seam_fuse_test_inputs();
        let mut inventory = seam_fuse_test_inventory(&[first_item, second_item]);
        let ability_map = AbilityMap::load().read();
        let msm = MaterialStatManifest::load().read();
        let reject = seam_fuse_at_station(
            Some(SpriteKind::Seamforge),
            &mut inventory,
            first_slot,
            SeamTrait::Emberbound,
            second_slot,
            SeamTrait::Tidetouched,
            Temper::Stable,
            &ability_map,
            &msm,
        )
        .expect_err("opposite traits must be rejected");
        assert_eq!(
            reject,
            SeamFuseReject::Fusion(SeamFusionError::Seam(SeamError::ConflictingTraits(
                SeamTrait::Emberbound,
                SeamTrait::Tidetouched
            )))
        );
        assert_eq!(
            localized_content_key(seam_fuse_reject_content(reject)),
            Some("hud-crafting-seamcraft-rejected-conflict".to_owned())
        );
        assert!(inventory.get(first_slot).is_some());
        assert!(inventory.get(second_slot).is_some());
        assert!(inventory.get(first_slot).unwrap().seam().is_none());
    }

    #[test]
    fn seam_fuse_server_flow_requires_a_seamforge() {
        use common::seamcraft::{SeamTrait, Temper};

        let (first_item, second_item, first_slot, second_slot) = seam_fuse_test_inputs();
        let mut inventory = seam_fuse_test_inventory(&[first_item, second_item]);
        let ability_map = AbilityMap::load().read();
        let msm = MaterialStatManifest::load().read();
        for station in [None, Some(SpriteKind::Anvil), Some(SpriteKind::CraftingBench)] {
            let reject = seam_fuse_at_station(
                station,
                &mut inventory,
                first_slot,
                SeamTrait::Emberbound,
                second_slot,
                SeamTrait::Runebound,
                Temper::Stable,
                &ability_map,
                &msm,
            )
            .expect_err("fusion needs a Seamforge");
            assert_eq!(reject, SeamFuseReject::NotAtSeamforge);
            assert_eq!(
                localized_content_key(seam_fuse_reject_content(reject)),
                Some("hud-crafting-seamcraft-rejected-no-station".to_owned())
            );
        }
        assert!(inventory.get(first_slot).is_some());
        assert!(inventory.get(second_slot).is_some());
    }
}
