use std::{f32::consts::PI, num::NonZeroU32, ops::Mul, time::Instant};

use common::{CachedSpatialGrid, comp::loot_owner::ONWERSHIP_TIMEOUT_FAST, rtsim::DialogueKind};
use common_state::{BlockChange, ScheduledBlockChange};
use common_state::{AreasContainer, BuildArea};
use common_net::msg::server::TerrainEditRejectReason;
use specs::{
    DispatcherBuilder, Join, Read, ReadExpect, ReadStorage, Write, WriteExpect, WriteStorage,
};
use tracing::error;
#[cfg(feature = "persistent_world")]
use tracing::warn;
use vek::*;

use common::{
    assets::{AssetCombined, AssetHandle, Ron},
    comp::{
        self, ChatType, Content, InventoryUpdateEvent, UnresolvedChatMsg,
        agent::{AgentEvent, Sound, SoundKind},
        inventory::slot::EquipSlot,
        item::{MaterialStatManifest, flatten_counted_items},
        loot_owner::LootOwnerKind,
        tool::AbilityMap,
    },
    consts::{
        MAX_INTERACT_RANGE, MAX_NPCINTERACT_RANGE, MAX_PICKUP_RANGE, SOUND_TRAVEL_DIST_PER_VOLUME,
    },
    event::{
        ChatEvent, CreateItemDropEvent, CreateSpriteEvent, DialogueEvent, EventBus, MineBlockEvent,
        NpcInteractEvent, PlaceBlockIntentEvent, SetLanternEvent, SetPetStayEvent, SoundEvent,
        TamePetEvent, ToggleSpriteLightEvent,
    },
    link::Is,
    mining,
    mounting::Mount,
    outcome::Outcome,
    resources::{ProgramTime, TimeOfDay},
    terrain::{self, Block, SpriteKind, TerrainGrid},
    uid::Uid,
    uuid::Uuid,
    util::Dir,
    vol::ReadVol,
};

use crate::{Server, ServerGeneral, Settings, Time, client::Client};

use crate::pet::tame_pet;
use crate::terrain_editing::{self, PlayerEditGuard};
use crate::kingdom::{
    KingdomManager, broadcast_kingdom_views, claim_error_to_reject_reason, send_war_notices,
};
use hashbrown::{HashMap, HashSet};
use lazy_static::lazy_static;

#[cfg(feature = "persistent_world")]
type TerrainStoreData<'a> = Option<Write<'a, crate::TerrainPersistence>>;
#[cfg(not(feature = "persistent_world"))]
type TerrainStoreData<'a> = core::marker::PhantomData<&'a mut ()>;

use super::{ServerEvent, event_dispatch, mounting::within_mounting_range};

/// Record an unauthorized claim edit as a claim attack, refresh every online
/// player's kingdom view, and tell the attacker how many defenders answered.
fn log_claim_attack(
    kingdoms: &mut KingdomManager,
    players: &ReadStorage<'_, comp::Player>,
    clients: &ReadStorage<'_, Client>,
    client: Option<&Client>,
    pos: Vec3<i32>,
    alias: Option<&str>,
    attacker_uuid: Option<Uuid>,
    reason: TerrainEditRejectReason,
    day: u64,
) {
    if reason != TerrainEditRejectReason::ClaimDenied {
        return;
    }
    let Some(attacker) = alias else {
        return;
    };
    let Some(defense) = attacker_uuid
        .and_then(|uuid| kingdoms.record_claim_attack_for(pos, attacker, uuid, day))
        .or_else(|| kingdoms.record_claim_attack(pos, attacker, day))
    else {
        return;
    };
    broadcast_kingdom_views(kingdoms, players, clients);
    if let Some(client) = client {
        client.send_fallible(ServerGeneral::server_msg(
            ChatType::CommandError,
            Content::localized_with_args("command-kingdom-claim-defended", [
                ("defenders", defense.defenders.to_string()),
                ("power", defense.defense_power.to_string()),
            ]),
        ));
    }
}

pub(super) fn register_event_systems(builder: &mut DispatcherBuilder) {
    event_dispatch::<SetLanternEvent>(builder, &[]);
    event_dispatch::<NpcInteractEvent>(builder, &[]);
    event_dispatch::<DialogueEvent>(builder, &[]);
    event_dispatch::<SetPetStayEvent>(builder, &[]);
    event_dispatch::<MineBlockEvent>(builder, &[]);
    event_dispatch::<PlaceBlockIntentEvent>(builder, &[]);
    event_dispatch::<SoundEvent>(builder, &[]);
    event_dispatch::<CreateSpriteEvent>(builder, &[]);
    event_dispatch::<ToggleSpriteLightEvent>(builder, &[]);
}

impl ServerEvent for SetLanternEvent {
    type SystemData<'a> = (
        WriteStorage<'a, comp::LightEmitter>,
        ReadStorage<'a, comp::Inventory>,
        ReadStorage<'a, comp::Health>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (mut light_emitters, inventories, healths): Self::SystemData<'_>,
    ) {
        for SetLanternEvent(entity, enable) in events {
            let lantern_exists = light_emitters
                .get(entity)
                .is_some_and(|light| light.strength > 0.0);

            if lantern_exists != enable {
                if !enable {
                    light_emitters.remove(entity);
                }
                // Only enable lantern if entity is alive
                else if healths.get(entity).is_none_or(|h| !h.is_dead) {
                    inventories
                        .get(entity)
                        .and_then(|inventory| inventory.equipped(EquipSlot::Lantern))
                        .map(|item| {
                            if let comp::item::ItemKind::Lantern(l) = &*item.kind() {
                                let _ = light_emitters.insert(entity, comp::LightEmitter {
                                    col: l.color(),
                                    strength: l.strength(),
                                    flicker: l.flicker(),
                                    animated: true,
                                    dir: l.dir,
                                });
                            }
                        });
                }
            }
        }
    }
}

impl ServerEvent for NpcInteractEvent {
    type SystemData<'a> = (
        WriteStorage<'a, comp::Agent>,
        WriteStorage<'a, comp::Alignment>,
        ReadStorage<'a, comp::Stats>,
        WriteStorage<'a, comp::Inventory>,
        WriteStorage<'a, comp::InventoryUpdateBuffer>,
        ReadExpect<'a, AbilityMap>,
        ReadExpect<'a, MaterialStatManifest>,
        ReadStorage<'a, comp::Pos>,
        ReadStorage<'a, Uid>,
        WriteExpect<'a, crate::sys::villagers::VillagerStore>,
        WriteExpect<'a, crate::sys::hearthwake_story::HearthwakeStoryStore>,
        Read<'a, EventBus<ChatEvent>>,
        Write<'a, crate::sys::sky_caves::SkyCaveState>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (
            mut agents,
            mut alignments,
            stats,
            mut inventories,
            mut inventory_update_buffers,
            ability_map,
            msm,
            positions,
            uids,
            mut villagers,
            mut story,
            chat_events,
            mut sky_state,
        ): Self::SystemData<'_>,
    ) {
        for NpcInteractEvent(interactor, npc_entity) in events {
            let within_range = {
                positions
                    .get(interactor)
                    .zip(positions.get(npc_entity))
                    .is_some_and(|(interactor_pos, npc_pos)| {
                        interactor_pos.0.distance_squared(npc_pos.0)
                            <= MAX_NPCINTERACT_RANGE.powi(2)
                    })
            };

            // Bridge trolls ask a toll in dialogue. Payment lets the player
            // cross in peace; refusal turns the troll hostile.
            let troll_line = if within_range
                && stats
                    .get(npc_entity)
                    .and_then(|stats| stats.overworld_art.as_deref())
                    == Some("bridge_troll")
            {
                let can_pay = inventories.get(interactor).is_some_and(|inv| {
                    inv.slots_with_id()
                        .filter_map(|(_, slot)| slot.as_ref())
                        .filter(|item| {
                            item.item_definition_id().itemdef_id()
                                == Some(common::mythic_beasts::TROLL_TOLL_ITEM)
                        })
                        .map(|item| item.amount())
                        .sum::<u32>()
                        >= common::mythic_beasts::TROLL_TOLL_AMOUNT
                });
                let mut paid = false;
                if can_pay && let Some(mut inv) = inventories.get_mut(interactor) {
                    let slots: Vec<_> = inv
                        .slots_with_id()
                        .filter(|(_, slot)| {
                            slot.as_ref().is_some_and(|item| {
                                item.item_definition_id().itemdef_id()
                                    == Some(common::mythic_beasts::TROLL_TOLL_ITEM)
                            })
                        })
                        .map(|(id, _)| id)
                        .collect();
                    let mut left = common::mythic_beasts::TROLL_TOLL_AMOUNT;
                    for slot in slots {
                        while left > 0 {
                            let Some(item) = inv.take_amount(
                                slot,
                                NonZeroU32::new(1).expect("1 is non-zero"),
                                &ability_map,
                                &msm,
                            ) else {
                                break;
                            };
                            if let Some(buf) = inventory_update_buffers.get_mut(interactor) {
                                buf.push(InventoryUpdateEvent::Consumed((&item).into()));
                            }
                            left -= 1;
                        }
                        if left == 0 {
                            break;
                        }
                    }
                    paid = left == 0;
                }
                if paid {
                    if let Some(mut alignment) = alignments.get_mut(npc_entity) {
                        *alignment = comp::Alignment::Wild;
                    }
                    if let Some(agent) = agents.get_mut(npc_entity) {
                        agent.target = None;
                    }
                } else {
                    if let Some(mut alignment) = alignments.get_mut(npc_entity) {
                        *alignment = comp::Alignment::Enemy;
                    }
                    if let Some(agent) = agents.get_mut(npc_entity) {
                        agent.awareness.set_maximally_aware();
                    }
                }
                Some(common::mythic_beasts::troll_toll_dialogue(paid, can_pay).to_string())
            } else {
                None
            };

            if within_range
                && let Some(npc_uid) = uids.get(npc_entity).copied()
                && let Some(default_line) = villagers.talk_line(npc_entity)
            {
                let mut line = if let Some(line) = troll_line {
                    line
                } else if let Some(villager) = villagers.villager_for_entity(npc_entity)
                    && villager.realm == common::villagers::RealmStyle::Hearthwake
                    && let Some(interactor_uid) = uids.get(interactor).copied()
                {
                    // Hearthwake givers speak their chapter line, advance the
                    // twelve-chapter chain and hand over the chapter reward.
                    let required_item = common::hearthwake_story::required_delivery_item(
                        story.stage(interactor_uid),
                    );
                    let has_item = required_item.is_some_and(|item_id| {
                        inventories.get(interactor).is_some_and(|inventory| {
                            inventory.slots().any(|slot| {
                                slot.as_ref().is_some_and(|item| {
                                    item.item_definition_id().itemdef_id() == Some(item_id)
                                })
                            })
                        })
                    });
                    let result = story.talk(
                        interactor_uid,
                        villager.job,
                        &villager.place_id,
                        has_item,
                    );
                    if let Some(reward) = result.reward
                        && let Some(mut inventory) = inventories.get_mut(interactor)
                    {
                        for (item_id, amount) in reward.items {
                            if let Ok(mut item) = comp::Item::new_from_asset(item_id) {
                                let _ = item.set_amount(*amount);
                                let frontend = item.frontend_item(&ability_map, &msm);
                                if inventory.push(item).is_ok()
                                    && let Some(buffer) =
                                        inventory_update_buffers.get_mut(interactor)
                                {
                                    buffer.push(InventoryUpdateEvent::Collected(frontend));
                                }
                            }
                        }
                    }
                    let mut line = result.message;
                    let side_progress = story.side_progress(interactor_uid);
                    let stage = story.stage(interactor_uid);
                    let reached = match stage {
                        common::hearthwake_story::StoryStage::NotStarted => 0,
                        common::hearthwake_story::StoryStage::Completed => {
                            common::hearthwake_story::CHAPTER_COUNT
                        }
                        _ => stage.chapter().map(|chapter| chapter.number).unwrap_or(0),
                    };
                    if let Some(side_def) = common::hearthwake_sidequests::available_side_quest(
                        villager.job,
                        &villager.place_id,
                        reached,
                        &side_progress,
                    ) {
                        let has_item = side_def.task.required_item().is_some_and(|(item_id, amount)| {
                            inventories.get(interactor).is_some_and(|inventory| {
                                let count: u32 = inventory
                                    .slots()
                                    .filter_map(|slot| slot.as_ref())
                                    .filter(|item| {
                                        item.item_definition_id().itemdef_id() == Some(item_id)
                                    })
                                    .map(|item| item.amount())
                                    .sum();
                                count >= amount
                            })
                        });
                        if let Some(side) = story.side_quest_talk(
                            interactor_uid,
                            villager.job,
                            &villager.place_id,
                            has_item,
                        ) {
                            if let Some(reward) = side.reward
                                && let Some(mut inventory) = inventories.get_mut(interactor)
                            {
                                for (item_id, amount) in reward.items {
                                    if let Ok(mut item) = comp::Item::new_from_asset(item_id) {
                                        let _ = item.set_amount(*amount);
                                        let frontend = item.frontend_item(&ability_map, &msm);
                                        if inventory.push(item).is_ok()
                                            && let Some(buffer) =
                                                inventory_update_buffers.get_mut(interactor)
                                        {
                                            buffer.push(InventoryUpdateEvent::Collected(frontend));
                                        }
                                    }
                                }
                            }
                            line.push(' ');
                            line.push_str(&side.message);
                        }
                    }
                    line
                } else {
                    default_line
                };
                // Hearthwake taverns and hearth kitchens buy cooked realm meals.
                if let Some(mut inventory) = inventories.get_mut(interactor) {
                    if let Some((sold, coins)) = villagers.sell_cooked_meals_to_player(
                        npc_entity,
                        &mut inventory,
                        &ability_map,
                        &msm,
                    ) {
                        line = format!(
                            "{line} I bought {sold} cooked meals for {coins} coins."
                        );
                        if let Some(buffer) = inventory_update_buffers.get_mut(interactor) {
                            buffer.push(InventoryUpdateEvent::Swapped);
                        }
                    }
                }
                let mut emitter = chat_events.emitter();
                emitter.emit(ChatEvent {
                    msg: UnresolvedChatMsg::npc_say(npc_uid, Content::Plain(line)),
                    from_client: false,
                });
            }

            // Foreman Harel takes hand-ins for the mine forge and pays rewards.
            if within_range
                && let Some(npc_uid) = uids.get(npc_entity).copied()
                && stats
                    .get(npc_entity)
                    .and_then(|stats| stats.overworld_art.as_deref())
                    == Some("mine_foreman")
            {
                use common::{
                    assets::AssetExt,
                    comp::{InventoryUpdateEvent, Item, item::ItemDef},
                };
                use std::sync::Arc;
                let mut emitter = chat_events.emitter();
                let mut paid = false;
                for job in &common::sky_caves::FOREMAN_HANDINS {
                    let need = Arc::<ItemDef>::load_expect_cloned(job.gather_item);
                    let have = inventories
                        .get(interactor)
                        .map(|inv| inv.item_count(&need))
                        .unwrap_or(0);
                    if have < u64::from(job.gather_count) {
                        continue;
                    }
                    let removed = inventories.get_mut(interactor).and_then(|mut inv| {
                        inv.remove_item_amount(&need, job.gather_count, &ability_map, &msm)
                    });
                    if let Some(removed) = removed {
                        let mut buffer = inventory_update_buffers.get_mut(interactor);
                        for item in removed {
                            if let Some(buf) = buffer.as_deref_mut() {
                                buf.push(InventoryUpdateEvent::Consumed((&item).into()));
                            }
                        }
                        if let Ok(reward) = Item::new_from_asset(job.reward_item) {
                            for _ in 0..job.reward_count {
                                if let Some(mut inv) = inventories.get_mut(interactor)
                                    && inv.push(reward.clone()).is_ok()
                                {
                                    if let Some(buf) = inventory_update_buffers.get_mut(interactor) {
                                        buf.push(InventoryUpdateEvent::Collected(
                                            reward.frontend_item(&ability_map, &msm),
                                        ));
                                    }
                                }
                            }
                            emitter.emit(ChatEvent {
                                msg: UnresolvedChatMsg::npc_say(
                                    npc_uid,
                                    Content::Plain(format!(
                                        "Foreman Harel: {} done! Here are {} for your {}.",
                                        job.title, job.reward_count, job.gather_count
                                    )),
                                ),
                                from_client: false,
                            });
                            paid = true;
                        }
                    }
                    break;
                }
                if !paid {
                    let jobs = common::sky_caves::FOREMAN_HANDINS
                        .iter()
                        .map(|j| {
                            format!(
                                "{}: {} x{} -> {} x{}",
                                j.title, j.gather_count, j.gather_item, j.reward_count, j.reward_item
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("; ");
                    emitter.emit(ChatEvent {
                        msg: UnresolvedChatMsg::npc_say(
                            npc_uid,
                            Content::Plain(format!("Foreman Harel: Hand-in jobs: {jobs}")),
                        ),
                        from_client: false,
                    });
                }
            }

            // Windwright village: worker trade and the three-quest giver.
            if within_range
                && let Some(npc_uid) = uids.get(npc_entity).copied()
                && let Some(art) = stats
                    .get(npc_entity)
                    .and_then(|stats| stats.overworld_art.as_deref())
            {
                use common::{
                    assets::AssetExt,
                    comp::{InventoryUpdateEvent, Item, item::ItemDef},
                };
                use std::sync::Arc;
                if let Some(worker) = common::sky_caves::windwright_worker(art) {
                    // Late Windwright chain from Corin (final choice path B) and breach seal.
                    if worker.id == common::sky_caves::CORIN_QUEST_GIVER {
                        let near_breach = positions.get(interactor).is_some_and(|p| {
                            let bp = common::sky_caves::breach_pos();
                            let dx = p.0.x - bp[0] as f32;
                            let dy = p.0.y - bp[1] as f32;
                            dx * dx + dy * dy <= 20.0 * 20.0
                        });
                        if near_breach
                            && sky_state.invasion.stage == common::sky_caves::InvasionStage::Vulnerable
                        {
                            let seal = Arc::<ItemDef>::load_expect_cloned(
                                common::sky_caves::BREACH_INVASION.seal_item,
                            );
                            let have = inventories
                                .get(interactor)
                                .map(|inv| inv.item_count(&seal))
                                .unwrap_or(0);
                            let mut emitter = chat_events.emitter();
                            if sky_state.invasion.try_seal(have as u32) {
                                let removed = inventories.get_mut(interactor).and_then(|mut inv| {
                                    inv.remove_item_amount(
                                        &seal,
                                        common::sky_caves::BREACH_INVASION.seal_count,
                                        &ability_map,
                                        &msm,
                                    )
                                });
                                if let Some(removed) = removed {
                                    let mut buffer = inventory_update_buffers.get_mut(interactor);
                                    for item in removed {
                                        if let Some(buf) = buffer.as_deref_mut() {
                                            buf.push(InventoryUpdateEvent::Consumed((&item).into()));
                                        }
                                    }
                                }
                                emitter.emit(ChatEvent {
                                    msg: UnresolvedChatMsg::npc_say(
                                        npc_uid,
                                        Content::Plain(
                                            "Corin Beamwright: The breach is sealed! The deep stays below.".to_owned(),
                                        ),
                                    ),
                                    from_client: false,
                                });
                            } else {
                                emitter.emit(ChatEvent {
                                    msg: UnresolvedChatMsg::npc_say(
                                        npc_uid,
                                        Content::Plain(format!(
                                            "Corin Beamwright: Bring {} cobalt ore to seal the breach. You have {}.",
                                            common::sky_caves::BREACH_INVASION.seal_count, have
                                        )),
                                    ),
                                    from_client: false,
                                });
                            }
                            continue;
                        }
                        let first_done = sky_state
                            .quest_logs
                            .get(&interactor)
                            .is_some_and(|log| log.is_complete());
                        if first_done {
                            let late = sky_state.late_quest_logs.entry(interactor).or_default();
                            let can_act = late.current().is_some_and(|q| {
                                q.giver == worker.id || late.at_choice_point()
                            });
                            if can_act {
                                let quest = *late.current().unwrap();
                                let obj = Arc::<ItemDef>::load_expect_cloned(quest.objective_item);
                                let have = inventories
                                    .get(interactor)
                                    .map(|inv| inv.item_count(&obj))
                                    .unwrap_or(0);
                                let mut emitter = chat_events.emitter();
                                if late.can_turn_in(have as u32) {
                                    let removed = inventories.get_mut(interactor).and_then(|mut inv| {
                                        inv.remove_item_amount(&obj, quest.objective_count, &ability_map, &msm)
                                    });
                                    if removed.is_some() {
                                        let reward = if late.at_choice_point() {
                                            late.turn_in_choice(have as u32, 1)
                                        } else {
                                            late.turn_in(have as u32)
                                        };
                                        if let Some((reward_item, reward_count)) = reward {
                                            if let Ok(item) = Item::new_from_asset(reward_item) {
                                                for _ in 0..reward_count {
                                                    if let Some(mut inv) = inventories.get_mut(interactor)
                                                        && inv.push(item.clone()).is_ok()
                                                    {
                                                        if let Some(buf) = inventory_update_buffers.get_mut(interactor) {
                                                            buf.push(InventoryUpdateEvent::Collected(
                                                                item.frontend_item(&ability_map, &msm),
                                                            ));
                                                        }
                                                    }
                                                }
                                            }
                                            emitter.emit(ChatEvent {
                                                msg: UnresolvedChatMsg::npc_say(
                                                    npc_uid,
                                                    Content::Plain(format!(
                                                        "Corin Beamwright: {} done! Take {} x{}.",
                                                        quest.title, reward_count, reward_item
                                                    )),
                                                ),
                                                from_client: false,
                                            });
                                        }
                                    }
                                } else {
                                    emitter.emit(ChatEvent {
                                        msg: UnresolvedChatMsg::npc_say(
                                            npc_uid,
                                            Content::Plain(format!(
                                                "Corin Beamwright: {} ({}/{}). Bring {} x{}.",
                                                quest.title, have, quest.objective_count,
                                                quest.objective_item, quest.objective_count
                                            )),
                                        ),
                                        from_client: false,
                                    });
                                }
                                continue;
                            }
                        }
                    }
                    // The carpenter builds the merchant airship dock on Duskhollow.
                    if worker.id == "windwright_carpenter"
                        && !sky_state.docks_built.contains(common::sky_caves::AIRSHIP_DOCK_ISLAND)
                    {
                        let near_dock = positions.get(interactor).is_some_and(|p| {
                            common::sky_caves::airship_dock_site().is_some_and(|site| {
                                let dx = p.0.x - site[0] as f32;
                                let dy = p.0.y - site[1] as f32;
                                dx * dx + dy * dy <= 32.0 * 32.0
                            })
                        });
                        if near_dock {
                            let mut emitter = chat_events.emitter();
                            let mut can_build = true;
                            for (cost_item, cost_count) in common::sky_caves::AIRSHIP_DOCK_COST {
                                let def = Arc::<ItemDef>::load_expect_cloned(cost_item);
                                let have = inventories
                                    .get(interactor)
                                    .map(|inv| inv.item_count(&def))
                                    .unwrap_or(0);
                                if have < u64::from(cost_count) {
                                    can_build = false;
                                }
                            }
                            if can_build {
                                for (cost_item, cost_count) in common::sky_caves::AIRSHIP_DOCK_COST {
                                    let def = Arc::<ItemDef>::load_expect_cloned(cost_item);
                                    let removed = inventories.get_mut(interactor).and_then(|mut inv| {
                                        inv.remove_item_amount(&def, cost_count, &ability_map, &msm)
                                    });
                                    if let Some(removed) = removed {
                                        let mut buffer = inventory_update_buffers.get_mut(interactor);
                                        for item in removed {
                                            if let Some(buf) = buffer.as_deref_mut() {
                                                buf.push(InventoryUpdateEvent::Consumed((&item).into()));
                                            }
                                        }
                                    }
                                }
                                sky_state
                                    .docks_built
                                    .insert(common::sky_caves::AIRSHIP_DOCK_ISLAND);
                                emitter.emit(ChatEvent {
                                    msg: UnresolvedChatMsg::npc_say(
                                        npc_uid,
                                        Content::Plain(
                                            "Corin Beamwright: The airship dock is built! Trade can start.".to_owned(),
                                        ),
                                    ),
                                    from_client: false,
                                });
                            } else {
                                emitter.emit(ChatEvent {
                                    msg: UnresolvedChatMsg::npc_say(
                                        npc_uid,
                                        Content::Plain(
                                            "Corin Beamwright: To build the airship dock, bring 8 wood and 4 linen.".to_owned(),
                                        ),
                                    ),
                                    from_client: false,
                                });
                            }
                            continue;
                        }
                    }
                    let wants = Arc::<ItemDef>::load_expect_cloned(worker.wants_item);
                    let have = inventories
                        .get(interactor)
                        .map(|inv| inv.item_count(&wants))
                        .unwrap_or(0);
                    let mut emitter = chat_events.emitter();
                    if have >= u64::from(worker.wants_count) {
                        let removed = inventories.get_mut(interactor).and_then(|mut inv| {
                            inv.remove_item_amount(&wants, worker.wants_count, &ability_map, &msm)
                        });
                        if let Some(removed) = removed {
                            let mut buffer = inventory_update_buffers.get_mut(interactor);
                            for item in removed {
                                if let Some(buf) = buffer.as_deref_mut() {
                                    buf.push(InventoryUpdateEvent::Consumed((&item).into()));
                                }
                            }
                            if let Ok(give) = Item::new_from_asset(worker.gives_item) {
                                for _ in 0..worker.gives_count {
                                    if let Some(mut inv) = inventories.get_mut(interactor)
                                        && inv.push(give.clone()).is_ok()
                                    {
                                        if let Some(buf) = inventory_update_buffers.get_mut(interactor) {
                                            buf.push(InventoryUpdateEvent::Collected(
                                                give.frontend_item(&ability_map, &msm),
                                            ));
                                        }
                                    }
                                }
                                emitter.emit(ChatEvent {
                                    msg: UnresolvedChatMsg::npc_say(
                                        npc_uid,
                                        Content::Plain(format!(
                                            "{} ({}): A fair trade. {} for your {}.",
                                            worker.name, worker.role, worker.gives_count, worker.wants_count
                                        )),
                                    ),
                                    from_client: false,
                                });
                            }
                        }
                    } else {
                        emitter.emit(ChatEvent {
                            msg: UnresolvedChatMsg::npc_say(
                                npc_uid,
                                Content::Plain(format!(
                                    "{} ({}): Bring me {} x{} and I will give {} x{}. You have {}.",
                                    worker.name, worker.role, worker.wants_item, worker.wants_count,
                                    worker.gives_item, worker.gives_count, have
                                )),
                            ),
                            from_client: false,
                        });
                    }
                } else if art == common::sky_caves::WINDWRIGHT_QUEST_GIVER {
                    let log = sky_state.quest_logs.entry(interactor).or_default();
                    let mut emitter = chat_events.emitter();
                    if let Some(quest) = log.current() {
                        let objective = Arc::<ItemDef>::load_expect_cloned(quest.objective_item);
                        let have = inventories
                            .get(interactor)
                            .map(|inv| inv.item_count(&objective))
                            .unwrap_or(0);
                        if log.can_turn_in(have as u32) {
                            let removed = inventories.get_mut(interactor).and_then(|mut inv| {
                                inv.remove_item_amount(
                                    &objective,
                                    quest.objective_count,
                                    &ability_map,
                                    &msm,
                                )
                            });
                            if let Some(removed) = removed {
                                let mut buffer = inventory_update_buffers.get_mut(interactor);
                                for item in removed {
                                    if let Some(buf) = buffer.as_deref_mut() {
                                        buf.push(InventoryUpdateEvent::Consumed((&item).into()));
                                    }
                                }
                                if let Some((reward_item, reward_count)) = log.turn_in(have as u32) {
                                    if let Ok(reward) = Item::new_from_asset(reward_item) {
                                        for _ in 0..reward_count {
                                            if let Some(mut inv) = inventories.get_mut(interactor)
                                                && inv.push(reward.clone()).is_ok()
                                            {
                                                if let Some(buf) = inventory_update_buffers.get_mut(interactor) {
                                                    buf.push(InventoryUpdateEvent::Collected(
                                                        reward.frontend_item(&ability_map, &msm),
                                                    ));
                                                }
                                            }
                                        }
                                    }
                                    let next_line = match log.current() {
                                        Some(next) => format!(
                                            " Next: {} ({} x{}).",
                                            next.title, next.objective_count, next.objective_item
                                        ),
                                        None => " The village owes you thanks.".to_owned(),
                                    };
                                    emitter.emit(ChatEvent {
                                        msg: UnresolvedChatMsg::npc_say(
                                            npc_uid,
                                            Content::Plain(format!(
                                                "Elder Windrose: {} is done! Take {} x{}.{}",
                                                quest.title, reward_count, reward_item, next_line
                                            )),
                                        ),
                                        from_client: false,
                                    });
                                }
                            }
                        } else {
                            emitter.emit(ChatEvent {
                                msg: UnresolvedChatMsg::npc_say(
                                    npc_uid,
                                    Content::Plain(format!(
                                        "Elder Windrose: {} ({}/{}). Bring me {} x{}. You have {}.",
                                        quest.title, 0, quest.objective_count, quest.objective_item,
                                        quest.objective_count, have
                                    )),
                                ),
                                from_client: false,
                            });
                        }
                    } else {
                        emitter.emit(ChatEvent {
                            msg: UnresolvedChatMsg::npc_say(
                                npc_uid,
                                Content::Plain(
                                    "Elder Windrose: You have finished all three quests. The windwrights are grateful.".to_owned(),
                                ),
                            ),
                            from_client: false,
                        });
                    }
                    // Late Windwright chain from Elder Windrose, including the final choice (path A).
                    let late = sky_state.late_quest_logs.entry(interactor).or_default();
                    if let Some(quest) = late.current().copied()
                        && (quest.giver == common::sky_caves::WINDWRIGHT_QUEST_GIVER || late.at_choice_point())
                    {
                        let obj = Arc::<ItemDef>::load_expect_cloned(quest.objective_item);
                        let have = inventories
                            .get(interactor)
                            .map(|inv| inv.item_count(&obj))
                            .unwrap_or(0);
                        if late.can_turn_in(have as u32) {
                            let removed = inventories.get_mut(interactor).and_then(|mut inv| {
                                inv.remove_item_amount(&obj, quest.objective_count, &ability_map, &msm)
                            });
                            if removed.is_some() {
                                let reward = if late.at_choice_point() {
                                    late.turn_in_choice(have as u32, 0)
                                } else {
                                    late.turn_in(have as u32)
                                };
                                if let Some((reward_item, reward_count)) = reward {
                                    if let Ok(item) = Item::new_from_asset(reward_item) {
                                        for _ in 0..reward_count {
                                            if let Some(mut inv) = inventories.get_mut(interactor)
                                                && inv.push(item.clone()).is_ok()
                                            {
                                                if let Some(buf) = inventory_update_buffers.get_mut(interactor) {
                                                    buf.push(InventoryUpdateEvent::Collected(
                                                        item.frontend_item(&ability_map, &msm),
                                                    ));
                                                }
                                            }
                                        }
                                    }
                                    emitter.emit(ChatEvent {
                                        msg: UnresolvedChatMsg::npc_say(
                                            npc_uid,
                                            Content::Plain(format!(
                                                "Elder Windrose: {} done! Take {} x{}.",
                                                quest.title, reward_count, reward_item
                                            )),
                                        ),
                                        from_client: false,
                                    });
                                }
                            }
                        } else {
                            emitter.emit(ChatEvent {
                                msg: UnresolvedChatMsg::npc_say(
                                    npc_uid,
                                    Content::Plain(format!(
                                        "Elder Windrose: {} ({}/{}). Bring {} x{}.",
                                        quest.title, have, quest.objective_count,
                                        quest.objective_item, quest.objective_count
                                    )),
                                ),
                                from_client: false,
                            });
                        }
                    }
                    // Each talk also reads the next sky bestiary entry.
                    let idx = sky_state.lore_index.entry(interactor).or_insert(0);
                    let entry = &common::sky_caves::SKY_BESTIARY
                        [*idx % common::sky_caves::SKY_BESTIARY.len()];
                    *idx += 1;
                    emitter.emit(ChatEvent {
                        msg: UnresolvedChatMsg::npc_say(
                            npc_uid,
                            Content::Plain(format!(
                                "Elder Windrose's lore: {} ({}): {}. {}. First find: {}",
                                entry.name, entry.kind, entry.look, entry.behavior, entry.first_find
                            )),
                        ),
                        from_client: false,
                    });
                }
            }

            // Round 8 use-key interactions: skydrifter, airship, shipwright, cave plants.
            if let Some(art) = stats
                .get(npc_entity)
                .and_then(|stats| stats.overworld_art.as_deref())
                && let Some(npc_uid) = uids.get(npc_entity).copied()
            {
                use common::{
                    assets::AssetExt,
                    comp::{InventoryUpdateEvent, Item, item::ItemDef},
                };
                use std::sync::Arc;
                let mut emitter = chat_events.emitter();
                let dist = positions
                    .get(interactor)
                    .zip(positions.get(npc_entity))
                    .map(|(a, b)| a.0.distance(b.0))
                    .unwrap_or(f32::MAX);
                match art {
                    "sky_drifter" if within_range => {
                        let food = Arc::<ItemDef>::load_expect_cloned(
                            common::sky_caves::TAME_MOUNT_ITEM,
                        );
                        let have = inventories
                            .get(interactor)
                            .map(|inv| inv.item_count(&food) > 0)
                            .unwrap_or(false);
                        let tame = sky_state.tame_logs.entry(npc_entity).or_default();
                        let result = common::sky_caves::use_feed_skydrifter(
                            tame,
                            art,
                            have,
                            dist,
                        );
                        match result {
                            common::sky_caves::SkyUseResult::Fed
                            | common::sky_caves::SkyUseResult::Tamed => {
                                if let Some(removed) = inventories
                                    .get_mut(interactor)
                                    .and_then(|mut inv| inv.remove_item_amount(&food, 1, &ability_map, &msm))
                                {
                                    if let Some(buf) = inventory_update_buffers.get_mut(interactor) {
                                        for item in removed {
                                            buf.push(InventoryUpdateEvent::Consumed((&item).into()));
                                        }
                                    }
                                }
                                if result == common::sky_caves::SkyUseResult::Tamed
                                    && let Some(uid) = uids.get(interactor)
                                {
                                    let _ = alignments.insert(
                                        npc_entity,
                                        common::comp::Alignment::Owned(*uid),
                                    );
                                }
                                emitter.emit(ChatEvent {
                                    msg: UnresolvedChatMsg::npc_say(
                                        npc_uid,
                                        Content::Plain(if result == common::sky_caves::SkyUseResult::Tamed {
                                            "Manta Drifter: The skydrifter is tamed and can be your mount!".to_owned()
                                        } else {
                                            "Manta Drifter: The skydrifter eats and trusts you more.".to_owned()
                                        }),
                                    ),
                                    from_client: false,
                                });
                            }
                            common::sky_caves::SkyUseResult::MissingItem => {
                                emitter.emit(ChatEvent {
                                    msg: UnresolvedChatMsg::npc_say(
                                        npc_uid,
                                        Content::Plain("Manta Drifter: Bring raw bird meat to feed it.".to_owned()),
                                    ),
                                    from_client: false,
                                });
                            }
                            _ => {}
                        }
                    }
                    "sky_airship" => {
                        if let Some(mut ship) = sky_state.airship.take() {
                            let ship_pos = Vec3::new(ship.pos[0], ship.pos[1], ship.pos[2]);
                            let d = positions
                                .get(interactor)
                                .map(|p| p.0.distance(ship_pos))
                                .unwrap_or(f32::MAX);
                            let aboard = sky_state.airship_riders.contains(&interactor);
                            let result = if aboard {
                                let r = common::sky_caves::use_leave_airship(&mut ship, d);
                                if r == common::sky_caves::SkyUseResult::Left {
                                    sky_state.airship_riders.remove(&interactor);
                                }
                                r
                            } else {
                                let r = common::sky_caves::use_board_airship(&mut ship, d);
                                if r == common::sky_caves::SkyUseResult::Boarded {
                                    sky_state.airship_riders.insert(interactor);
                                }
                                r
                            };
                            sky_state.airship = Some(ship);
                            let line = match result {
                                common::sky_caves::SkyUseResult::Boarded => {
                                    "You board the airship. Use it again to leave.".to_owned()
                                }
                                common::sky_caves::SkyUseResult::Left => "You leave the airship.".to_owned(),
                                common::sky_caves::SkyUseResult::NotReady => {
                                    "The airship cannot take you now.".to_owned()
                                }
                                common::sky_caves::SkyUseResult::NoRoom => {
                                    "The airship is full.".to_owned()
                                }
                                _ => "Walk next to the airship and use it.".to_owned(),
                            };
                            emitter.emit(ChatEvent {
                                msg: ChatType::Meta.into_msg(Content::Plain(line)),
                                from_client: false,
                            });
                        }
                    }
                    "windwright_shipwright" if within_range => {
                        let mut acted = false;
                        if let Some(ship) = sky_state.airship.as_mut() {
                            for upg in common::sky_caves::AIRSHIP_UPGRADES {
                                let owned = match upg.id {
                                    "bigger_hold" => ship.hold,
                                    "better_lift" => ship.lift,
                                    "storm_lantern" => ship.lantern,
                                    "sky_harpoon" => ship.harpoon,
                                    _ => true,
                                };
                                if owned {
                                    continue;
                                }
                                let cost = Arc::<ItemDef>::load_expect_cloned(upg.cost_item);
                                let have = inventories
                                    .get(interactor)
                                    .map(|inv| inv.item_count(&cost) >= u64::from(upg.cost_count))
                                    .unwrap_or(false);
                                if have {
                                    if let Some(removed) = inventories
                                        .get_mut(interactor)
                                        .and_then(|mut inv| inv.remove_item_amount(&cost, upg.cost_count, &ability_map, &msm))
                                    {
                                        if let Some(buf) = inventory_update_buffers.get_mut(interactor) {
                                            for item in removed {
                                                buf.push(InventoryUpdateEvent::Consumed((&item).into()));
                                            }
                                        }
                                        if ship.purchase_upgrade(upg.id) {
                                            emitter.emit(ChatEvent {
                                                msg: UnresolvedChatMsg::npc_say(
                                                    npc_uid,
                                                    Content::Plain(format!(
                                                        "Doran Keelwright: {} fitted to the airship!",
                                                        upg.name
                                                    )),
                                                ),
                                                from_client: false,
                                            });
                                            acted = true;
                                        }
                                    }
                                    break;
                                }
                            }
                        }
                        if !acted
                            && let Some(pos) = positions.get(interactor)
                        {
                            let near_island = common::sky_caves::SKY_ISLANDS.iter().find(|isl| {
                                let dx = pos.0.x - isl.center[0] as f32;
                                let dy = pos.0.y - isl.center[1] as f32;
                                dx * dx + dy * dy <= (isl.radius + 12) as f32 * (isl.radius + 12) as f32
                            });
                            if let Some(island) = near_island {
                                let home = sky_state.homes.entry(interactor).or_default();
                                let stage: Option<(&str, &[(&str, u32)])> = if !home.claimed {
                                    Some(("claim", &common::sky_caves::HOME_CLAIM_COST[..]))
                                } else if !home.chest {
                                    Some(("chest", &common::sky_caves::HOME_CHEST_COST[..]))
                                } else if !home.bed {
                                    Some(("bed", &common::sky_caves::HOME_BED_COST[..]))
                                } else if !home.waystone {
                                    Some(("waystone", &common::sky_caves::HOME_WAYSTONE_COST[..]))
                                } else {
                                    None
                                };
                                if let Some((stage_name, costs)) = stage {
                                    let can = costs.iter().all(|(item, count)| {
                                        let def = Arc::<ItemDef>::load_expect_cloned(item);
                                        inventories
                                            .get(interactor)
                                            .map(|inv| inv.item_count(&def) >= u64::from(*count))
                                            .unwrap_or(false)
                                    });
                                    if can {
                                        for (item, count) in costs {
                                            let def = Arc::<ItemDef>::load_expect_cloned(item);
                                            if let Some(removed) = inventories
                                                .get_mut(interactor)
                                                .and_then(|mut inv| inv.remove_item_amount(&def, *count, &ability_map, &msm))
                                            {
                                                if let Some(buf) = inventory_update_buffers.get_mut(interactor) {
                                                    for it in removed {
                                                        buf.push(InventoryUpdateEvent::Consumed((&it).into()));
                                                    }
                                                }
                                            }
                                        }
                                        let done = match stage_name {
                                            "claim" => home.claim(),
                                            "chest" => home.build_chest(),
                                            "bed" => home.build_bed(),
                                            _ => home.build_waystone(),
                                        };
                                        emitter.emit(ChatEvent {
                                            msg: UnresolvedChatMsg::npc_say(
                                                npc_uid,
                                                Content::Plain(format!(
                                                    "Doran Keelwright: {} at your {} home plot!",
                                                    if done { stage_name } else { "Cannot build" },
                                                    island.name
                                                )),
                                            ),
                                            from_client: false,
                                        });
                                        let _ = island;
                                    }
                                }
                            }
                        }
                    }
                    "cave_plant_patch" if within_range => {
                        if let Some(pos) = positions.get(npc_entity)
                            && let Some(plant) = common::sky_caves::CAVE_PLANTS.iter().find(|plant| {
                                common::sky_caves::cave_theme(plant.cave_id).is_some_and(|cave| {
                                    let dx = pos.0.x - cave.center[0] as f32;
                                    let dy = pos.0.y - cave.center[1] as f32;
                                    dx * dx + dy * dy <= (cave.radius + 20) as f32 * (cave.radius + 20) as f32
                                })
                            })
                        {
                            let age = sky_state.plants.entry(npc_entity).or_insert(None);
                            let harvest = common::sky_caves::use_harvest_cave(plant, age, dist);
                            if let common::sky_caves::SkyUseResult::Harvested(item_id) = harvest {
                                if let Ok(item) = Item::new_from_asset(item_id) {
                                    if let Some(mut inv) = inventories.get_mut(interactor)
                                        && inv.push(item.clone()).is_ok()
                                    {
                                        if let Some(buf) = inventory_update_buffers.get_mut(interactor) {
                                            buf.push(InventoryUpdateEvent::Collected(
                                                item.frontend_item(&ability_map, &msm),
                                            ));
                                        }
                                    }
                                }
                                emitter.emit(ChatEvent {
                                    msg: UnresolvedChatMsg::npc_say(
                                        npc_uid,
                                        Content::Plain(format!("Harvested {}!", plant.name)),
                                    ),
                                    from_client: false,
                                });
                            } else {
                                let seed = Arc::<ItemDef>::load_expect_cloned(plant.seed_item);
                                let have = inventories
                                    .get(interactor)
                                    .map(|inv| inv.item_count(&seed) > 0)
                                    .unwrap_or(false);
                                let planted = common::sky_caves::use_plant_cave(plant, age, have, dist);
                                if planted == common::sky_caves::SkyUseResult::Planted {
                                    if let Some(removed) = inventories
                                        .get_mut(interactor)
                                        .and_then(|mut inv| inv.remove_item_amount(&seed, 1, &ability_map, &msm))
                                    {
                                        if let Some(buf) = inventory_update_buffers.get_mut(interactor) {
                                            for it in removed {
                                                buf.push(InventoryUpdateEvent::Consumed((&it).into()));
                                            }
                                        }
                                    }
                                    emitter.emit(ChatEvent {
                                        msg: UnresolvedChatMsg::npc_say(
                                            npc_uid,
                                            Content::Plain(format!("Planted {}! Come back when it is ripe.", plant.name)),
                                        ),
                                        from_client: false,
                                    });
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }

            if within_range
                && let Some(agent) = agents.get_mut(npc_entity)
                && agent.target.is_none()
                && let Some(interactor_uid) = uids.get(interactor)
            {
                agent.inbox.push_back(AgentEvent::Talk(*interactor_uid));
            }
        }
    }
}

impl ServerEvent for DialogueEvent {
    type SystemData<'a> = (
        ReadStorage<'a, Uid>,
        ReadStorage<'a, comp::Pos>,
        ReadStorage<'a, Client>,
        ReadStorage<'a, common::rtsim::ActorId>,
        WriteStorage<'a, comp::Agent>,
        WriteStorage<'a, comp::Inventory>,
        ReadExpect<'a, AbilityMap>,
        ReadExpect<'a, MaterialStatManifest>,
        WriteStorage<'a, comp::InventoryUpdateBuffer>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (
            uids,
            positions,
            clients,
            actors,
            mut agents,
            mut inventories,
            ability_map,
            msm,
            mut inventory_update_buffers,
        ): Self::SystemData<'_>,
    ) {
        for DialogueEvent(sender, target, dialogue) in events {
            // Both have to be actors to perform dialogs.
            if !(actors.get(sender).is_some() && actors.get(target).is_some()) {
                continue;
            }

            // TODO: We check this because there's currently no way on the client to start
            // a dialog, but a modified client could technically send a dialog message which
            // comes with a bunch of issues and possible exploits.

            // Both can't be players to perform dialogs.
            if clients.get(sender).is_some() && clients.get(target).is_some() {
                continue;
            }

            let within_range = positions
                .get(sender)
                .zip(positions.get(target))
                .is_some_and(|(sender_pos, target_pos)| {
                    sender_pos.0.distance_squared(target_pos.0) <= MAX_NPCINTERACT_RANGE.powi(2)
                });

            if within_range && let Some(sender_uid) = uids.get(sender) {
                // Perform item transfer, if required
                let given_item = match &dialogue.kind {
                    DialogueKind::Start
                    | DialogueKind::End
                    | DialogueKind::Question { .. }
                    | DialogueKind::Marker { .. }
                    | DialogueKind::Ack { .. } => None,
                    DialogueKind::Statement { given_item, .. } => given_item.as_ref(),
                    DialogueKind::Response { response, .. } => response.given_item.as_ref(),
                };
                // If the response requires an item to be given, perform exchange (or exit)
                if let Some((item_def, amount)) = given_item {
                    // Check that the target's inventory has enough space for the item
                    if let Some(target_inv) = inventories.get(target)
                        && target_inv.has_space_for(item_def, *amount)
                        // Check that the sender has enough of the item
                        && let Some(mut sender_inv) = inventories.get_mut(sender)
                        && sender_inv.item_count(item_def) >= *amount as u64
                        // First, remove the item from the sender's inventory
                        && let Some(items) = sender_inv.remove_item_amount(item_def, *amount, &ability_map, &msm)
                        && let Some(mut target_inv) = inventories.get_mut(target)
                    {
                        for item in items {
                            let item_event = InventoryUpdateEvent::Collected(
                                item.frontend_item(&ability_map, &msm),
                            );
                            // Push the items to the target's inventory
                            if target_inv.push(item).is_err() {
                                error!(
                                    "Failed to insert dialogue given item despite target \
                                     inventory claiming to have space, dropping remaining items..."
                                );
                                break;
                            } else if let Some(buf) = inventory_update_buffers.get_mut(target) {
                                buf.push(item_event);
                            }
                        }
                    } else {
                        // TODO: Respond with error message on failure?
                        continue;
                    }
                }

                let dialogue = dialogue.into_validated_unchecked();

                if let Some(agent) = agents.get_mut(target) {
                    agent
                        .inbox
                        .push_back(AgentEvent::Dialogue(*sender_uid, dialogue.clone()));
                }

                if let Some(client) = clients.get(target) {
                    client.send_fallible(ServerGeneral::Dialogue(*sender_uid, dialogue));
                }
            }
        }
    }
}

impl ServerEvent for SetPetStayEvent {
    type SystemData<'a> = (
        WriteStorage<'a, comp::Agent>,
        WriteStorage<'a, comp::CharacterActivity>,
        ReadStorage<'a, comp::Pos>,
        ReadStorage<'a, comp::Alignment>,
        ReadStorage<'a, Is<Mount>>,
        ReadStorage<'a, Uid>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (mut agents, mut character_activities, positions, alignments, is_mounts, uids): Self::SystemData<'_>,
    ) {
        for SetPetStayEvent(command_giver, pet, stay) in events {
            let is_owner = uids.get(command_giver).is_some_and(|owner_uid| {
                matches!(
                    alignments.get(pet),
                    Some(comp::Alignment::Owned(pet_owner)) if *pet_owner == *owner_uid,
                )
            });

            let current_pet_position = positions.get(pet).copied();
            let stay = stay && current_pet_position.is_some();
            if is_owner
                && within_mounting_range(positions.get(command_giver), positions.get(pet))
                && is_mounts.get(pet).is_none()
            {
                character_activities
                    .get_mut(pet)
                    .map(|mut activity| activity.is_pet_staying = stay);
                agents
                    .get_mut(pet)
                    .map(|s| s.stay_pos = current_pet_position.filter(|_| stay));
            }
        }
    }
}

lazy_static! {
    static ref RESOURCE_EXPERIENCE_MANIFEST: AssetHandle<Ron<HashMap<String, u32>>> =
        Ron::load_expect_combined_static("server.manifests.resource_experience_manifest");
}

impl ServerEvent for MineBlockEvent {
    type SystemData<'a> = (
        WriteExpect<'a, BlockChange>,
        ReadExpect<'a, TerrainGrid>,
        ReadExpect<'a, MaterialStatManifest>,
        ReadExpect<'a, AbilityMap>,
        ReadExpect<'a, EventBus<CreateItemDropEvent>>,
        ReadExpect<'a, EventBus<SoundEvent>>,
        ReadExpect<'a, EventBus<Outcome>>,
        ReadExpect<'a, ProgramTime>,
        ReadExpect<'a, Time>,
        ReadExpect<'a, TimeOfDay>,
        WriteStorage<'a, comp::SkillSet>,
        ReadStorage<'a, Uid>,
        (
            Read<'a, Settings>,
            ReadExpect<'a, AreasContainer<BuildArea>>,
            Write<'a, PlayerEditGuard>,
            WriteExpect<'a, KingdomManager>,
        ),
        (
            TerrainStoreData<'a>,
            ReadExpect<'a, CachedSpatialGrid>,
            ReadExpect<'a, std::sync::Arc<world::World>>,
        ),
        (
            ReadStorage<'a, comp::Player>,
            ReadStorage<'a, comp::Presence>,
            ReadStorage<'a, comp::CanBuild>,
            ReadStorage<'a, comp::Pos>,
            ReadStorage<'a, comp::Body>,
            ReadStorage<'a, comp::Scale>,
            ReadStorage<'a, Client>,
        ),
        (
            WriteStorage<'a, comp::Inventory>,
            WriteStorage<'a, comp::InventoryUpdateBuffer>,
        ),
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (
            mut block_change,
            terrain,
            msm,
            ability_map,
            create_item_drop_events,
            sound_events,
            outcomes,
            program_time,
            time,
            time_of_day,
            mut skill_sets,
            uids,
            (settings, build_areas, mut edit_guard, mut kingdoms),
            (mut terrain_persistence, spatial_grid, world),
            (players, presences, can_builds, positions, bodies, scales, clients),
            (mut inventories, mut inventory_update_buffers),
        ): Self::SystemData<'_>,
    ) {
        let _ = &spatial_grid;
        use rand::RngExt;
        let mut rng = rand::rng();
        let mut create_item_drop_emitter = create_item_drop_events.emitter();
        let mut sound_event_emitter = sound_events.emitter();
        let mut outcome_emitter = outcomes.emitter();
        for ev in events {
            if !block_change.can_set_block(ev.pos) {
                continue;
            }
            let Some(block_before) = terrain.get(ev.pos).ok().copied() else {
                continue;
            };
            if block_before.mine_tool().is_none() {
                continue;
            }
            if !can_reach_block(ev.entity, ev.pos, &positions, &bodies, &scales) {
                continue;
            }
            let now = Instant::now();
            let day = (time_of_day.0 / 86_400.0).floor().max(0.0) as u64;
            let player = players.get(ev.entity);
            let presence = presences.get(ev.entity);
            let character_id = presence.and_then(|presence| presence.kind.character_id());
            let alias = player.map(|player| player.alias.as_str());
            let player_uuid = player.map(|player| player.uuid());
            let client = clients.get(ev.entity);
            let sieging = player_uuid.is_some_and(|uuid| kingdoms.is_sieging_claim(uuid, ev.pos));
            let siege_extra_hits = player_uuid
                .map(|uuid| kingdoms.siege_mining_extra_hits(uuid, ev.pos))
                .unwrap_or(0);
            if presence.is_some() {
                let Some(character_id) = character_id else {
                    continue;
                };
                // Town, dungeon and kingdom structure blocks are protected; blocks
                // the player placed themselves stay breakable.
                #[cfg(feature = "persistent_world")]
                let player_placed = terrain_persistence
                    .as_ref()
                    .is_some_and(|store| store.was_player_placed(ev.pos, block_before));
                #[cfg(not(feature = "persistent_world"))]
                let player_placed = false;
                if terrain_editing::structure_mining_forbidden(
                    &world,
                    &kingdoms,
                    block_before,
                    ev.pos,
                    player_placed,
                ) {
                    terrain_editing::notify_mining_refusal(
                        client,
                        character_id.0,
                        ev.pos,
                        alias,
                        TerrainEditRejectReason::ProtectedRegion,
                        &mut edit_guard,
                        now,
                    );
                    continue;
                }
                if let Err(reason) = terrain_editing::check_edit_permission(
                    settings.gameplay.player_edit_policy,
                    can_builds.get(ev.entity),
                    &build_areas,
                    &kingdoms,
                    player_uuid,
                    ev.pos,
                ) {
                    // War attackers may break blocks in the enemy war claim;
                    // they cannot place blocks there.
                    if !(sieging
                        && reason == TerrainEditRejectReason::ClaimDenied)
                    {
                        log_claim_attack(
                            &mut kingdoms,
                            &players,
                            &clients,
                            client,
                            ev.pos,
                            alias,
                            player_uuid,
                            reason,
                            day,
                        );
                        terrain_editing::notify_mining_refusal(
                            client,
                            character_id.0,
                            ev.pos,
                            alias,
                            reason,
                            &mut edit_guard,
                            now,
                        );
                        continue;
                    }
                }
                if !edit_guard.allow_rate(
                    character_id.0,
                    settings.gameplay.player_edit_limits.max_edits_per_second,
                    now,
                ) {
                    terrain_editing::notify_mining_refusal(
                        client,
                        character_id.0,
                        ev.pos,
                        alias,
                        TerrainEditRejectReason::RateLimited,
                        &mut edit_guard,
                        now,
                    );
                    continue;
                }
            }
            let actor = terrain_editing::actor_for(player, ev.entity);
            let record_character_id = character_id.map(|character_id| character_id.0);
            let active_quality = inventories
                .get(ev.entity)
                .and_then(|inventory| inventory.equipped(EquipSlot::ActiveMainhand))
                .map(|item| item.quality());

            if let Some(rule) = block_before.mining_rule() {
                let profile = mining::profile_for_block(&block_before);
                let damage = edit_guard.mining_hit(ev.entity, ev.pos, block_before, time.0);
                let required_hits = mining::required_hits(
                    rule.required_hits,
                    &profile,
                    ev.tool,
                    active_quality,
                )
                .saturating_add(siege_extra_hits);
                if damage < required_hits {
                    outcome_emitter.emit(Outcome::DamagedBlock {
                        pos: ev.pos,
                        stage_changed: true,
                        tool: ev.tool,
                    });
                    sound_event_emitter.emit(SoundEvent {
                        sound: Sound::new(SoundKind::Mine, ev.pos.as_(), 20.0, time.0),
                    });
                    continue;
                }
                let new_block = block_before.into_vacant();
                let kingdom_config = kingdoms.config().clone();
                let claimed_farm = block_before == kingdom_config.farm_plot_block
                    && kingdoms
                        .claim_at(ev.pos)
                        .is_some_and(|kingdom| kingdom.contains_farm(ev.pos));
                let drop_definition = if block_before == kingdom_config.banner_block {
                    Some(kingdom_config.banner_item.as_str())
                } else if claimed_farm {
                    Some(kingdom_config.farm_plot_item.as_str())
                } else if block_before == kingdom_config.town_hall_block {
                    Some(kingdom_config.town_hall_item.as_str())
                } else if block_before == kingdom_config.barracks_block {
                    Some(kingdom_config.barracks_item.as_str())
                } else if block_before == kingdom_config.storehouse_upgrade_block {
                    Some(kingdom_config.storehouse_upgrade_item.as_str())
                } else if block_before == kingdom_config.mine_block {
                    Some(kingdom_config.mine_item.as_str())
                } else if block_before == kingdom_config.sawmill_block {
                    Some(kingdom_config.sawmill_item.as_str())
                } else if block_before == kingdom_config.quarry_block {
                    Some(kingdom_config.quarry_item.as_str())
                } else if block_before == kingdom_config.tavern_block {
                    Some(kingdom_config.tavern_item.as_str())
                } else if block_before == kingdom_config.wall_segment_block {
                    Some(kingdom_config.wall_segment_item.as_str())
                } else if block_before == kingdom_config.gate_block {
                    Some(kingdom_config.gate_item.as_str())
                } else if let Some(kind) = common::kingdom::TownBuildingKind::from_block(block_before) {
                    Some(kind.item_id())
                } else {
                    rule.drop
                };
                let drop_item =
                    drop_definition
                        .and_then(|definition| match comp::Item::new_from_asset(definition) {
                            Ok(item) => Some(item),
                            Err(error) => {
                                error!(?error, definition, "Mining drop item is invalid");
                                None
                            },
                        });
                let inventory_slot = drop_item.as_ref().and_then(|item| {
                    let inventory = inventories.get(ev.entity)?;
                    let slot = terrain_editing::find_inventory_push_slot(inventory, item)?;
                    let definition = item.item_definition_id().itemdef_id()?.to_owned();
                    Some((slot, definition))
                });
                #[cfg(feature = "persistent_world")]
                let commit_result = {
                    let inventory_delta = inventory_slot.as_ref().map(|(slot, definition)| {
                        crate::terrain_persistence::InventoryDelta {
                            slot: slot.idx(),
                            item_definition: definition.clone(),
                            amount: 1,
                        }
                    });
                    if presence.is_some()
                        && terrain_persistence.as_ref().is_some_and(|store| {
                            store.record_count()
                                >= settings.gameplay.player_edit_limits.max_stored_edits
                        })
                    {
                        Err(TerrainEditRejectReason::EditLimitReached)
                    } else if let Some(store) = terrain_persistence.as_mut() {
                        store
                            .commit(crate::terrain_persistence::TerrainEditRecord {
                                world_id: common::uuid::Uuid::nil(),
                                sequence: 0,
                                actor,
                                character_id: record_character_id,
                                timestamp_millis: 0,
                                blocks: vec![crate::terrain_persistence::BlockMutation {
                                    pos: ev.pos,
                                    before: block_before,
                                    after: new_block,
                                }],
                                inventory_delta,
                            })
                            .map(|_| ())
                            .map_err(|error| {
                                warn!(?error, ?ev.pos, "Could not persist terrain mining edit");
                                TerrainEditRejectReason::StorageUnavailable
                            })
                    } else {
                        Err(TerrainEditRejectReason::StorageUnavailable)
                    }
                };
                #[cfg(feature = "persistent_world")]
                if let Err(reason) = commit_result {
                    if let Some(character_id) = character_id {
                        terrain_editing::notify_mining_refusal(
                            client,
                            character_id.0,
                            ev.pos,
                            alias,
                            reason,
                            &mut edit_guard,
                            now,
                        );
                    } else {
                        warn!(?reason, ?ev.pos, "Refused terrain mining edit");
                    }
                    continue;
                }
                #[cfg(not(feature = "persistent_world"))]
                let _ = (&mut terrain_persistence, &actor, record_character_id);
                edit_guard.clear_mining(ev.entity, ev.pos);
                block_change.set(ev.pos, new_block);
                let mut kingdom_changed = false;
                if sieging {
                    if let (Some(uuid), Some(alias)) = (player_uuid, alias)
                        && kingdoms
                            .record_siege_block(uuid, alias, ev.pos, day)
                            .is_some()
                    {
                        kingdom_changed = true;
                    }
                    if block_before == kingdom_config.banner_block {
                        // A war claim is captured by siege score, not by
                        // breaking the founding banner.
                    } else if block_before == kingdom_config.farm_plot_block
                        && kingdoms.remove_farm_at(ev.pos).is_some()
                    {
                        kingdom_changed = true;
                    } else if kingdoms.remove_building_at(ev.pos).is_some() {
                        kingdom_changed = true;
                    }
                } else if block_before == kingdom_config.banner_block {
                    if let Some(disbanded) = kingdoms.disband_at_banner(ev.pos) {
                        kingdom_changed = true;
                        if let Some(client) = client {
                            client.send_fallible(ServerGeneral::server_msg(
                                ChatType::CommandInfo,
                                Content::localized_with_args("command-kingdom-disbanded", [
                                    ("name", disbanded.name),
                                ]),
                            ));
                        }
                    }
                } else if block_before == kingdom_config.farm_plot_block
                    && kingdoms.remove_farm_at(ev.pos).is_some()
                {
                    kingdom_changed = true;
                } else if kingdoms.remove_building_at(ev.pos).is_some() {
                    kingdom_changed = true;
                }
                let mut contract_changed = false;
                if let Some(uuid) = player_uuid
                    && kingdoms
                        .record_contract_action(uuid, common::kingdom::ContractKind::MineNode, day)
                        .is_some()
                {
                    contract_changed = true;
                }
                if kingdom_changed || contract_changed {
                    send_war_notices(&mut kingdoms, &players, &clients);
                    broadcast_kingdom_views(&kingdoms, &players, &clients);
                }
                let bonus_drop = mining::bonus_drop_roll(
                    &profile,
                    ev.tool,
                    active_quality,
                    rng.random::<f32>(),
                );
                let drop_items: Vec<_> = drop_item
                    .into_iter()
                    .flat_map(|item| {
                        if bonus_drop {
                            vec![item.clone(), item]
                        } else {
                            vec![item]
                        }
                    })
                    .collect();
                for item in drop_items {
                    let mut spill_item = None;
                    if inventory_slot.is_some() {
                        let frontend = item.frontend_item(&ability_map, &msm);
                        if let Some(mut inventory) = inventories.get_mut(ev.entity) {
                            match inventory.push(item) {
                                Ok(()) => {
                                    if let Some(buffer) =
                                        inventory_update_buffers.get_mut(ev.entity)
                                    {
                                        buffer.push(InventoryUpdateEvent::Collected(frontend));
                                    }
                                },
                                Err((leftover, _)) => spill_item = Some(leftover),
                            }
                        } else {
                            spill_item = Some(item);
                        }
                    } else {
                        spill_item = Some(item);
                    }
                    if let Some(spill) = spill_item {
                        let loot_owner = uids
                            .get(ev.entity)
                            .copied()
                            .map(LootOwnerKind::Player)
                            .map(|owner| {
                                comp::LootOwner::new(owner, false, ONWERSHIP_TIMEOUT_FAST)
                            });
                        create_item_drop_emitter.emit(CreateItemDropEvent {
                            pos: comp::Pos(ev.pos.map(|e| e as f32) + Vec3::broadcast(0.5)),
                            vel: comp::Vel(
                                Vec2::unit_x()
                                    .rotated_z(rng.random::<f32>() * PI * 2.0)
                                    .mul(4.0)
                                    .with_z(rng.random_range(5.0..10.0)),
                            ),
                            ori: comp::Ori::from(Dir::random_2d(&mut rng)),
                            item: comp::PickupItem::new(spill, *program_time, false),
                            loot_owner,
                        });
                    }
                }
                outcome_emitter.emit(Outcome::BreakBlock {
                    pos: ev.pos,
                    tool: ev.tool,
                    color: block_before.get_color(),
                });
                sound_event_emitter.emit(SoundEvent {
                    sound: Sound::new(SoundKind::Mine, ev.pos.as_(), 20.0, time.0),
                });
                continue;
            }

            let profile = mining::profile_for_block(&block_before);
            let mut block = block_before;
            // Attempt to increase the resource's damage
                    let damage = if let Ok(damage) = block.get_attr::<terrain::sprite::Damage>() {
                        let updated_damage = damage
                            .0
                            .saturating_add(1u8.saturating_add(siege_extra_hits));
                        block
                            .set_attr(terrain::sprite::Damage(updated_damage))
                            .expect(
                                "We just read the Damage attribute from the block, writing should \
                                 be possible too",
                            );

                        Some(updated_damage)
                    } else {
                        None
                    };

                    let sprite = block.get_sprite();

                    // Maximum damage has reached, destroy the block
                    let is_broken = damage
                        .and_then(|damage| Some((sprite?.required_mine_damage(), damage)))
                        .is_some_and(|(required_damage, damage)| {
                            required_damage.is_none_or(|required| {
                                let required = mining::required_hits(
                                    required,
                                    &profile,
                                    ev.tool,
                                    active_quality,
                                );
                                damage >= required
                            })
                        });

                    // Stage changes happen in damage interval of `mine_drop_intevral`
                    let stage_changed = damage
                        .and_then(|damage| Some((sprite?.mine_drop_interval(), damage)))
                        .is_some_and(|(interval, damage)| damage % interval == 0);

                    // Persist a completed sprite break before granting drops or
                    // broadcasting the outcome.
                    if is_broken {
                        #[cfg(feature = "persistent_world")]
                        let commit_result = if presence.is_some()
                            && terrain_persistence.as_ref().is_some_and(|store| {
                                store.record_count()
                                    >= settings.gameplay.player_edit_limits.max_stored_edits
                            })
                        {
                            Err(TerrainEditRejectReason::EditLimitReached)
                        } else if let Some(store) = terrain_persistence.as_mut() {
                            store
                                .commit(crate::terrain_persistence::TerrainEditRecord {
                                    world_id: common::uuid::Uuid::nil(),
                                    sequence: 0,
                                    actor,
                                    character_id: record_character_id,
                                    timestamp_millis: 0,
                                    blocks: vec![crate::terrain_persistence::BlockMutation {
                                        pos: ev.pos,
                                        before: block_before,
                                        after: block.into_vacant(),
                                    }],
                                    inventory_delta: None,
                                })
                                .map(|_| ())
                                .map_err(|error| {
                                    warn!(
                                        ?error,
                                        ?ev.pos,
                                        "Could not persist terrain mining edit"
                                    );
                                    TerrainEditRejectReason::StorageUnavailable
                                })
                        } else {
                            Err(TerrainEditRejectReason::StorageUnavailable)
                        };
                        #[cfg(feature = "persistent_world")]
                        if let Err(reason) = commit_result {
                            if let Some(character_id) = character_id {
                                terrain_editing::notify_mining_refusal(
                                    client,
                                    character_id.0,
                                    ev.pos,
                                    alias,
                                    reason,
                                    &mut edit_guard,
                                    now,
                                );
                            } else {
                                warn!(?reason, ?ev.pos, "Refused terrain mining edit");
                            }
                            continue;
                        }
                        #[cfg(not(feature = "persistent_world"))]
                        let _ = (&mut terrain_persistence, &actor, record_character_id);
                    }

                    let sprite_cfg = terrain.sprite_cfg_at(ev.pos);
                    if (stage_changed || is_broken)
                        && let Some(items) = comp::Item::try_reclaim_from_block(block, sprite_cfg)
                    {
                        let mut items: Vec<_> =
                            flatten_counted_items(&items, &ability_map, &msm).collect();
                        if is_broken
                            && mining::bonus_drop_roll(
                                &profile,
                                ev.tool,
                                active_quality,
                                rng.random::<f32>(),
                            )
                            && let Some(extra) = items.first().cloned()
                        {
                            items.push(extra);
                        }
                        let maybe_uid = uids.get(ev.entity).copied();

                        if let Some(mut skillset) = skill_sets.get_mut(ev.entity) {
                            use common::comp::skills::{MiningSkill, SKILL_MODIFIERS, Skill};

                            if is_broken
                                && let (Some(tool), Some(uid), exp_reward @ 1..) = (
                                    ev.tool,
                                    maybe_uid,
                                    items
                                        .iter()
                                        .filter_map(|item| {
                                            item.item_definition_id().itemdef_id().and_then(|id| {
                                                RESOURCE_EXPERIENCE_MANIFEST
                                                    .read()
                                                    .0
                                                    .get(id)
                                                    .copied()
                                            })
                                        })
                                        .sum(),
                                )
                            {
                                let skill_group = comp::SkillGroupKind::Weapon(tool);
                                if let Some(level_outcome) =
                                    skillset.add_experience(skill_group, exp_reward)
                                {
                                    outcome_emitter.emit(Outcome::SkillPointGain {
                                        uid,
                                        skill_tree: skill_group,
                                        total_points: level_outcome,
                                    });
                                }
                                outcome_emitter.emit(Outcome::ExpChange {
                                    uid,
                                    exp: exp_reward,
                                    xp_pools: HashSet::from([skill_group]),
                                });
                            }

                            let stage_ore_chance = || {
                                let chance_mod = f64::from(SKILL_MODIFIERS.mining_tree.ore_gain);
                                let skill_level = skillset
                                    .skill_level(Skill::Pick(MiningSkill::OreGain))
                                    .unwrap_or(0);

                                chance_mod * f64::from(skill_level)
                            };
                            let stage_gem_chance = || {
                                let chance_mod = f64::from(SKILL_MODIFIERS.mining_tree.gem_gain);
                                let skill_level = skillset
                                    .skill_level(Skill::Pick(MiningSkill::GemGain))
                                    .unwrap_or(0);

                                chance_mod * f64::from(skill_level)
                            };

                            // If the resource hasn't been fully broken, only drop certain resources
                            // with a chance
                            if !is_broken {
                                items.retain(|item| {
                                    rng.random_bool(
                                        0.5 + item
                                            .item_definition_id()
                                            .itemdef_id()
                                            .map(|id| {
                                                if id.contains("mineral.ore.") {
                                                    stage_ore_chance()
                                                } else if id.contains("mineral.gem.") {
                                                    stage_gem_chance()
                                                } else {
                                                    0.0
                                                }
                                            })
                                            .unwrap_or(0.0),
                                    )
                                });
                            }
                        }
                        for item in items {
                            let loot_owner = maybe_uid.map(LootOwnerKind::Player).map(|owner| {
                                comp::LootOwner::new(owner, false, ONWERSHIP_TIMEOUT_FAST)
                            });
                            create_item_drop_emitter.emit(CreateItemDropEvent {
                                pos: comp::Pos(ev.pos.map(|e| e as f32) + Vec3::broadcast(0.5)),
                                vel: comp::Vel(
                                    Vec2::unit_x()
                                        .rotated_z(rng.random::<f32>() * PI * 2.0)
                                        .mul(4.0)
                                        .with_z(rng.random_range(5.0..10.0)),
                                ),
                                ori: comp::Ori::from(Dir::random_2d(&mut rng)),
                                item: comp::PickupItem::new(item, *program_time, false),
                                loot_owner,
                            });
                        }
                    }

                    if damage.is_some() && !is_broken {
                        block_change.set(ev.pos, block);
                    } else {
                        block_change.set(ev.pos, block.into_vacant());
                    }
                    outcome_emitter.emit(if is_broken {
                        Outcome::BreakBlock {
                            pos: ev.pos,
                            tool: ev.tool,
                            color: block.get_color(),
                        }
                    } else {
                        Outcome::DamagedBlock {
                            pos: ev.pos,
                            stage_changed,
                            tool: ev.tool,
                        }
                    });

                    // Emit mining sound
                    sound_event_emitter.emit(SoundEvent {
                        sound: Sound::new(SoundKind::Mine, ev.pos.as_(), 20.0, time.0),
                    });
                    let mut contract_changed = false;
                    if is_broken
                        && let Some(uuid) = player_uuid
                        && kingdoms
                            .record_contract_action(uuid, common::kingdom::ContractKind::MineNode, day)
                            .is_some()
                    {
                        contract_changed = true;
                    }
                    if is_broken
                        && sieging
                        && let (Some(uuid), Some(alias)) = (player_uuid, alias)
                        && kingdoms
                            .record_siege_block(uuid, alias, ev.pos, day)
                            .is_some()
                    {
                        contract_changed = true;
                    }
                    if contract_changed {
                        send_war_notices(&mut kingdoms, &players, &clients);
                        broadcast_kingdom_views(&kingdoms, &players, &clients);
                    }
        }
    }
}

/// Returns `true` when the entity's eye is within mining reach of the cell.
fn can_reach_block(
    entity: specs::Entity,
    pos: Vec3<i32>,
    positions: &ReadStorage<'_, comp::Pos>,
    bodies: &ReadStorage<'_, comp::Body>,
    scales: &ReadStorage<'_, comp::Scale>,
) -> bool {
    let Some(position) = positions.get(entity) else {
        return true;
    };
    let scale = scales.get(entity).map_or(1.0, |scale| scale.0);
    let eye_height = bodies.get(entity).map_or(1.6, |body| body.eye_height(scale));
    let eye = position.0 + Vec3::unit_z() * eye_height;
    let center = pos.map(|e| e as f32 + 0.5);
    eye.distance_squared(center) <= MAX_PICKUP_RANGE.powi(2) + f32::EPSILON
}

impl ServerEvent for PlaceBlockIntentEvent {
    type SystemData<'a> = (
        WriteExpect<'a, BlockChange>,
        ReadExpect<'a, TerrainGrid>,
        ReadExpect<'a, MaterialStatManifest>,
        ReadExpect<'a, AbilityMap>,
        ReadExpect<'a, CachedSpatialGrid>,
        (
            Read<'a, Settings>,
            ReadExpect<'a, AreasContainer<BuildArea>>,
            Write<'a, PlayerEditGuard>,
            ReadExpect<'a, TimeOfDay>,
            WriteExpect<'a, KingdomManager>,
        ),
        TerrainStoreData<'a>,
        (
            ReadStorage<'a, comp::Pos>,
            ReadStorage<'a, comp::Body>,
            ReadStorage<'a, comp::Scale>,
            ReadStorage<'a, comp::Health>,
            ReadStorage<'a, comp::CanBuild>,
            ReadStorage<'a, comp::PickupItem>,
            ReadStorage<'a, comp::Player>,
            ReadStorage<'a, comp::Presence>,
            ReadStorage<'a, Client>,
        ),
        (
            WriteStorage<'a, comp::Inventory>,
            WriteStorage<'a, comp::InventoryUpdateBuffer>,
        ),
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (
            mut block_change,
            terrain,
            msm,
            ability_map,
            spatial_grid,
            (
                settings,
                build_areas,
                mut edit_guard,
                time_of_day,
                mut kingdoms,
            ),
            mut terrain_persistence,
            (
                positions,
                bodies,
                scales,
                healths,
                can_builds,
                pickups,
                players,
                presences,
                clients,
            ),
            (mut inventories, mut inventory_update_buffers),
        ): Self::SystemData<'_>,
    ) {
        for ev in events {
            let now = Instant::now();
            let player = players.get(ev.entity);
            let presence = presences.get(ev.entity);
            let character_id = presence.and_then(|presence| presence.kind.character_id());
            let alias = player.map(|player| player.alias.as_str());
            let client = clients.get(ev.entity);
            let reject_character_id = character_id.map(|character_id| character_id.0);
            macro_rules! reject {
                ($reason:expr) => {{
                    terrain_editing::send_edit_rejection(
                        client,
                        ev.request_id,
                        ev.pos,
                        $reason,
                        reject_character_id,
                        alias,
                        &mut edit_guard,
                        now,
                    );
                    continue;
                }};
            }
            if !block_change.can_set_block(ev.pos) {
                reject!(TerrainEditRejectReason::InvalidTarget);
            }
            let Some(character_id) = character_id else {
                reject!(TerrainEditRejectReason::NoPermission);
            };
            if healths.get(ev.entity).is_some_and(|health| health.is_dead) {
                reject!(TerrainEditRejectReason::NoPermission);
            }
            if edit_guard.is_duplicate_request(character_id.0, ev.request_id) {
                reject!(TerrainEditRejectReason::DuplicateRequest);
            }
            let placing_definition = inventories
                .get(ev.entity)
                .and_then(|inventory| inventory.get(ev.slot))
                .and_then(|item| {
                    item.item_definition_id()
                        .itemdef_id()
                        .map(str::to_owned)
                });
            let placing_banner = placing_definition.as_deref()
                == Some(kingdoms.config().banner_item.as_str());
            let placing_farm = placing_definition.as_deref()
                == Some(kingdoms.config().farm_plot_item.as_str());
            let placing_town_hall = placing_definition.as_deref()
                == Some(kingdoms.config().town_hall_item.as_str());
            let placing_barracks = placing_definition.as_deref()
                == Some(kingdoms.config().barracks_item.as_str());
            let placing_storehouse_upgrade = placing_definition.as_deref()
                == Some(kingdoms.config().storehouse_upgrade_item.as_str());
            let placing_structure = [
                kingdoms.config().mine_item.as_str(),
                kingdoms.config().sawmill_item.as_str(),
                kingdoms.config().quarry_item.as_str(),
                kingdoms.config().tavern_item.as_str(),
                kingdoms.config().wall_segment_item.as_str(),
                kingdoms.config().gate_item.as_str(),
            ]
            .contains(&placing_definition.as_deref().unwrap_or(""));
            let placing_town_building = placing_definition
                .as_deref()
                .and_then(common::kingdom::TownBuildingKind::from_item);
            let placing_claim_building = placing_banner
                || placing_farm
                || placing_town_hall
                || placing_barracks
                || placing_storehouse_upgrade
                || placing_structure
                || placing_town_building.is_some();
            if let Err(reason) = terrain_editing::check_edit_permission(
                settings.gameplay.player_edit_policy,
                can_builds.get(ev.entity),
                &build_areas,
                &kingdoms,
                player.map(|player| player.uuid()),
                ev.pos,
            ) {
                // Claim buildings are checked by the kingdom rules below even
                // when the server edit policy is restrictive; the claim rules
                // still reject banners inside another kingdom's land.
                if !(placing_claim_building
                    && matches!(
                        reason,
                        TerrainEditRejectReason::NoPermission
                            | TerrainEditRejectReason::ProtectedRegion
                    ))
                {
                    let day = (time_of_day.0 / 86_400.0).floor().max(0.0) as u64;
                    log_claim_attack(
                        &mut kingdoms,
                        &players,
                        &clients,
                        client,
                        ev.pos,
                        alias,
                        player.map(|player| player.uuid()),
                        reason,
                        day,
                    );
                    reject!(reason);
                }
            }
            if !edit_guard.allow_rate(
                character_id.0,
                settings.gameplay.player_edit_limits.max_edits_per_second,
                now,
            ) {
                reject!(TerrainEditRejectReason::RateLimited);
            }
            let Some(old_block) = terrain.get(ev.pos).ok().copied() else {
                reject!(TerrainEditRejectReason::InvalidTarget);
            };
            // Only air and plain liquids without sprites can be replaced.
            if old_block.into_vacant() != old_block {
                reject!(TerrainEditRejectReason::InvalidTarget);
            }
            if terrain_editing::cell_occupied(
                ev.pos,
                &positions,
                &bodies,
                &scales,
                &pickups,
                &spatial_grid,
            ) {
                reject!(TerrainEditRejectReason::InvalidTarget);
            }
            let (Some(player_pos), Some(body)) = (positions.get(ev.entity), bodies.get(ev.entity))
            else {
                reject!(TerrainEditRejectReason::NoPermission);
            };
            let scale = scales.get(ev.entity).map_or(1.0, |scale| scale.0);
            let eye = player_pos.0 + Vec3::unit_z() * body.eye_height(scale);
            let target_center = ev.pos.map(|e| e as f32 + 0.5);
            if eye.distance(target_center) > MAX_INTERACT_RANGE {
                reject!(TerrainEditRejectReason::OutOfReach);
            }
            let (mut new_block, item_definition) = {
                let Some(inventory) = inventories.get(ev.entity) else {
                    reject!(TerrainEditRejectReason::InsufficientItems);
                };
                let Some(item) = inventory.get(ev.slot) else {
                    reject!(TerrainEditRejectReason::InsufficientItems);
                };
                let Some(new_block) = item.block_placement() else {
                    reject!(TerrainEditRejectReason::InvalidItem);
                };
                let Some(definition) = item.item_definition_id().itemdef_id().map(str::to_owned)
                else {
                    reject!(TerrainEditRejectReason::InvalidItem);
                };
                (new_block, definition)
            };
            let kingdom_config = kingdoms.config().clone();
            let is_banner = item_definition == kingdom_config.banner_item;
            let is_farm = item_definition == kingdom_config.farm_plot_item;
            let is_town_hall = item_definition == kingdom_config.town_hall_item;
            let is_barracks = item_definition == kingdom_config.barracks_item;
            let is_storehouse_upgrade =
                item_definition == kingdom_config.storehouse_upgrade_item;
            let is_structure = item_definition == kingdom_config.mine_item
                || item_definition == kingdom_config.sawmill_item
                || item_definition == kingdom_config.quarry_item
                || item_definition == kingdom_config.tavern_item
                || item_definition == kingdom_config.wall_segment_item
                || item_definition == kingdom_config.gate_item;
            let town_building_kind = common::kingdom::TownBuildingKind::from_item(&item_definition);
            let is_town_building = town_building_kind.is_some();
            if is_town_building {
                new_block = common::kingdom::TownBuildingKind::scaffold_block();
            }
            let day = (time_of_day.0 / 86_400.0).floor().max(0.0) as u64;
            let mut founded_name = None;
            let mut farm_kingdom_name = None;
            let mut town_hall_info = None;
            let mut barracks_kingdom_name = None;
            let mut storehouse_kingdom_name = None;
            let mut structure_kingdom_name = None;
            let mut town_building_kingdom_name = None;
            if is_banner {
                let Some(uuid) = player.map(|player| player.uuid()) else {
                    reject!(TerrainEditRejectReason::NoPermission);
                };
                if let Err(error) = kingdoms.validate_new_claim(
                    uuid,
                    ev.pos,
                    kingdom_config.claim_half_extent,
                ) {
                    reject!(claim_error_to_reject_reason(error));
                }
                match kingdoms.found_kingdom(
                    uuid,
                    alias.unwrap_or("Player").to_string(),
                    ev.pos,
                    kingdom_config.claim_half_extent,
                    day,
                ) {
                    Ok(kingdom) => founded_name = Some(kingdom.name),
                    Err(error) => reject!(claim_error_to_reject_reason(error)),
                }
            } else if is_farm {
                let Some(uuid) = player.map(|player| player.uuid()) else {
                    reject!(TerrainEditRejectReason::NoPermission);
                };
                let Some(claim_kingdom) = kingdoms.claim_at(ev.pos) else {
                    reject!(TerrainEditRejectReason::ClaimRequired);
                };
                if !claim_kingdom.can_build(uuid) {
                    reject!(TerrainEditRejectReason::ClaimDenied);
                }
                let claim_name = claim_kingdom.name.clone();
                if let Err(error) = kingdoms.add_farm(uuid, ev.pos) {
                    reject!(claim_error_to_reject_reason(error));
                }
                farm_kingdom_name = Some(claim_name);
            } else if is_town_hall {
                let Some(uuid) = player.map(|player| player.uuid()) else {
                    reject!(TerrainEditRejectReason::NoPermission);
                };
                match kingdoms.add_town_hall(uuid, ev.pos, day) {
                    Ok((_, leveled_up, level)) => {
                        let name = kingdoms
                            .kingdom_of(uuid)
                            .map(|kingdom| kingdom.name.clone())
                            .unwrap_or_default();
                        town_hall_info = Some((name, leveled_up, level));
                    },
                    Err(error) => reject!(claim_error_to_reject_reason(error)),
                }
            } else if is_barracks {
                let Some(uuid) = player.map(|player| player.uuid()) else {
                    reject!(TerrainEditRejectReason::NoPermission);
                };
                if let Err(error) = kingdoms.add_barracks(uuid, ev.pos) {
                    reject!(claim_error_to_reject_reason(error));
                }
                barracks_kingdom_name = kingdoms
                    .kingdom_of(uuid)
                    .map(|kingdom| kingdom.name.clone());
            } else if is_storehouse_upgrade {
                let Some(uuid) = player.map(|player| player.uuid()) else {
                    reject!(TerrainEditRejectReason::NoPermission);
                };
                if let Err(error) = kingdoms.add_storehouse_upgrade(uuid, ev.pos) {
                    reject!(claim_error_to_reject_reason(error));
                }
                storehouse_kingdom_name = kingdoms
                    .kingdom_of(uuid)
                    .map(|kingdom| kingdom.name.clone());
            } else if let Some(kind) = town_building_kind {
                let Some(uuid) = player.map(|player| player.uuid()) else {
                    reject!(TerrainEditRejectReason::NoPermission);
                };
                if let Err(error) = kingdoms.place_build_plan(uuid, ev.pos, kind, day) {
                    reject!(claim_error_to_reject_reason(error));
                }
                town_building_kingdom_name = kingdoms
                    .kingdom_of(uuid)
                    .map(|kingdom| kingdom.name.clone());
            } else if is_structure {
                let Some(uuid) = player.map(|player| player.uuid()) else {
                    reject!(TerrainEditRejectReason::NoPermission);
                };
                if let Err(error) = kingdoms.add_claim_structure(uuid, ev.pos, &item_definition) {
                    reject!(claim_error_to_reject_reason(error));
                }
                structure_kingdom_name = kingdoms
                    .kingdom_of(uuid)
                    .map(|kingdom| kingdom.name.clone());
            }
            #[cfg(feature = "persistent_world")]
            let commit_result = if terrain_persistence.as_ref().is_some_and(|store| {
                store.record_count() >= settings.gameplay.player_edit_limits.max_stored_edits
            }) {
                Err(TerrainEditRejectReason::EditLimitReached)
            } else if let Some(store) = terrain_persistence.as_mut() {
                store
                    .commit(crate::terrain_persistence::TerrainEditRecord {
                        world_id: common::uuid::Uuid::nil(),
                        sequence: 0,
                        actor: terrain_editing::actor_for(player, ev.entity),
                        character_id: Some(character_id.0),
                        timestamp_millis: 0,
                        blocks: vec![crate::terrain_persistence::BlockMutation {
                            pos: ev.pos,
                            before: old_block,
                            after: new_block,
                        }],
                        inventory_delta: Some(crate::terrain_persistence::InventoryDelta {
                            slot: ev.slot.idx(),
                            item_definition,
                            amount: -1,
                        }),
                    })
                    .map_err(|error| {
                        warn!(?error, ?ev.pos, "Could not persist terrain placement edit");
                        TerrainEditRejectReason::StorageUnavailable
                    })
            } else {
                Err(TerrainEditRejectReason::StorageUnavailable)
            };
            #[cfg(feature = "persistent_world")]
            let sequence = match commit_result {
                Ok(sequence) => sequence,
                Err(reason) => {
                    if is_banner {
                        kingdoms.disband_at_banner(ev.pos);
                    }
                    if is_farm {
                        kingdoms.remove_farm_at(ev.pos);
                    }
                    if is_town_building {
                        kingdoms.remove_build_job_or_building_at(ev.pos);
                    }
                    if is_town_hall || is_barracks || is_storehouse_upgrade || is_structure {
                        kingdoms.remove_building_at(ev.pos);
                    }
                    reject!(reason);
                },
            };
            #[cfg(not(feature = "persistent_world"))]
            let sequence = {
                let _ = (&mut terrain_persistence, item_definition);
                0_u64
            };
            edit_guard.clear_cell(ev.pos);
            block_change.set(ev.pos, new_block);
            let consumed = inventories.get_mut(ev.entity).and_then(|mut inventory| {
                inventory.take_amount(
                    ev.slot,
                    NonZeroU32::new(1).expect("1 is non-zero"),
                    &ability_map,
                    &msm,
                )
            });
            match consumed {
                Some(item) => {
                    if let Some(buffer) = inventory_update_buffers.get_mut(ev.entity) {
                        buffer.push(InventoryUpdateEvent::Consumed((&item).into()));
                    }
                },
                None => {
                    error!(?ev.pos, "Inventory item vanished before placement consumption");
                },
            }
            if is_banner {
                if let Some(name) = founded_name {
                    let size = kingdom_config
                        .claim_half_extent
                        .saturating_mul(2)
                        .saturating_add(1);
                    if let Some(client) = client {
                        client.send_fallible(ServerGeneral::server_msg(
                            ChatType::CommandInfo,
                            Content::localized_with_args("command-kingdom-founded", [
                                ("name", name),
                                ("size", size.to_string()),
                            ]),
                        ));
                    }
                    broadcast_kingdom_views(&kingdoms, &players, &clients);
                }
            } else if is_farm {
                if let Some(name) = farm_kingdom_name {
                    if let Some(client) = client {
                        client.send_fallible(ServerGeneral::server_msg(
                            ChatType::CommandInfo,
                            Content::localized_with_args(
                                "command-kingdom-farm-placed",
                                [("kingdom", name)],
                            ),
                        ));
                    }
                    broadcast_kingdom_views(&kingdoms, &players, &clients);
                }
            } else if is_town_hall {
                if let Some((name, leveled_up, level)) = town_hall_info {
                    if let Some(client) = client {
                        client.send_fallible(ServerGeneral::server_msg(
                            ChatType::CommandInfo,
                            Content::localized_with_args(
                                "command-kingdom-capital-set",
                                [("kingdom", name)],
                            ),
                        ));
                        if leveled_up {
                            client.send_fallible(ServerGeneral::server_msg(
                                ChatType::CommandInfo,
                                Content::localized_with_args(
                                    "command-kingdom-level-up",
                                    [("level", level.to_string())],
                                ),
                            ));
                        }
                    }
                    broadcast_kingdom_views(&kingdoms, &players, &clients);
                }
            } else if is_barracks {
                if let Some(name) = barracks_kingdom_name {
                    if let Some(client) = client {
                        client.send_fallible(ServerGeneral::server_msg(
                            ChatType::CommandInfo,
                            Content::localized_with_args(
                                "command-kingdom-barracks-built",
                                [("kingdom", name)],
                            ),
                        ));
                    }
                    broadcast_kingdom_views(&kingdoms, &players, &clients);
                }
            } else if is_storehouse_upgrade {
                if let Some(name) = storehouse_kingdom_name {
                    if let Some(client) = client {
                        client.send_fallible(ServerGeneral::server_msg(
                            ChatType::CommandInfo,
                            Content::localized_with_args(
                                "command-kingdom-storehouse-upgraded",
                                [("kingdom", name)],
                            ),
                        ));
                    }
                    broadcast_kingdom_views(&kingdoms, &players, &clients);
                }
            } else if is_town_building {
                if let Some(name) = town_building_kingdom_name {
                    if let Some(client) = client {
                        client.send_fallible(ServerGeneral::server_msg(
                            ChatType::CommandInfo,
                            Content::localized_with_args(
                                "command-kingdom-build-plan-placed",
                                [("kingdom", name)],
                            ),
                        ));
                    }
                    broadcast_kingdom_views(&kingdoms, &players, &clients);
                }
            } else if is_structure {
                if let Some(name) = structure_kingdom_name {
                    if let Some(client) = client {
                        client.send_fallible(ServerGeneral::server_msg(
                            ChatType::CommandInfo,
                            Content::localized_with_args(
                                "command-kingdom-structure-built",
                                [("kingdom", name)],
                            ),
                        ));
                    }
                    broadcast_kingdom_views(&kingdoms, &players, &clients);
                }
            }
            if let Some(client) = client {
                client.send_fallible(ServerGeneral::TerrainEditResult {
                    request_id: ev.request_id,
                    result: Ok(sequence),
                });
            }
        }
    }
}

impl ServerEvent for SoundEvent {
    type SystemData<'a> = (
        ReadExpect<'a, EventBus<Outcome>>,
        WriteStorage<'a, comp::Agent>,
        ReadStorage<'a, comp::Pos>,
        ReadStorage<'a, comp::Stats>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (outcomes, mut agents, positions, stats): Self::SystemData<'_>,
    ) {
        let mut outcome_emitter = outcomes.emitter();
        for SoundEvent { sound } in events {
            // TODO: Reduce the complexity of this problem by using spatial partitioning
            // system
            for (agent, agent_pos) in (&mut agents, &positions).join() {
                // TODO: Use pathfinding for more dropoff around obstacles
                let agent_dist_sqrd = agent_pos.0.distance_squared(sound.pos);
                let sound_travel_dist_sqrd = (sound.vol * SOUND_TRAVEL_DIST_PER_VOLUME).powi(2);

                let vol_dropoff = agent_dist_sqrd / sound_travel_dist_sqrd * sound.vol;
                let propagated_sound = sound.with_new_vol(sound.vol - vol_dropoff);

                let can_hear_sound = propagated_sound.vol > 0.00;
                let should_hear_sound = agent_dist_sqrd < agent.psyche.listen_dist.powi(2);

                if can_hear_sound && should_hear_sound {
                    agent
                        .inbox
                        .push_back(AgentEvent::ServerSound(propagated_sound));
                }
            }

            // Attempt to turn this sound into an outcome to be received by frontends.
            if let Some(outcome) = match sound.kind {
                SoundKind::Utterance(kind, body) => {
                    let art = (&positions, &stats).join().find_map(|(pos, stats)| {
                        (pos.0.distance_squared(sound.pos) < 1.0)
                            .then(|| stats.overworld_art.clone())
                            .flatten()
                    });
                    Some(Outcome::Utterance {
                        kind,
                        pos: sound.pos,
                        body,
                        art,
                    })
                },
                _ => None,
            } {
                outcome_emitter.emit(outcome);
            }
        }
    }
}

impl ServerEvent for CreateSpriteEvent {
    type SystemData<'a> = (
        WriteExpect<'a, BlockChange>,
        WriteExpect<'a, ScheduledBlockChange>,
        ReadExpect<'a, TerrainGrid>,
        ReadExpect<'a, Time>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (mut block_change, mut scheduled_block_change, terrain, time): Self::SystemData<'_>,
    ) {
        for ev in events {
            if block_change.can_set_block(ev.pos) {
                let block = terrain.get(ev.pos).ok().copied();
                if block.is_some_and(|b| (*b).is_fluid()) {
                    let old_block = block.unwrap_or_else(|| Block::air(SpriteKind::Empty));
                    let new_block = old_block.with_sprite(ev.sprite);
                    block_change.set(ev.pos, new_block);
                    // Remove sprite after del_timeout and offset if specified
                    if let Some((timeout, del_offset)) = ev.del_timeout {
                        use rand::RngExt;
                        let mut rng = rand::rng();
                        let offset = rng.random_range(0.0..del_offset);
                        let current_time: f64 = time.0;
                        let replace_time = current_time + (timeout + offset) as f64;
                        if old_block != new_block {
                            scheduled_block_change.set(ev.pos, old_block, replace_time);
                            scheduled_block_change.outcome_set(ev.pos, new_block, replace_time);
                        }
                    }
                }
            }
        }
    }
}

impl ServerEvent for ToggleSpriteLightEvent {
    type SystemData<'a> = (
        WriteExpect<'a, BlockChange>,
        ReadExpect<'a, TerrainGrid>,
        ReadStorage<'a, comp::Pos>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (mut block_change, terrain, positions): Self::SystemData<'_>,
    ) {
        for ev in events.into_iter() {
            if let Some(entity_pos) = positions.get(ev.entity)
                && entity_pos.0.distance_squared(ev.pos.as_()) < MAX_INTERACT_RANGE.powi(2)
                && block_change.can_set_block(ev.pos)
                && let Some(new_block) = terrain
                    .get(ev.pos)
                    .ok()
                    .and_then(|block| block.with_toggle_light(ev.enable))
            {
                block_change.set(ev.pos, new_block);
                // TODO: Emit outcome
            }
        }
    }
}

pub fn handle_tame_pet(server: &mut Server, ev: TamePetEvent) {
    // TODO: Raise outcome to send to clients to play sound/render an indicator
    // showing taming success?
    tame_pet(server.state.ecs(), ev.pet_entity, ev.owner_entity);
}
