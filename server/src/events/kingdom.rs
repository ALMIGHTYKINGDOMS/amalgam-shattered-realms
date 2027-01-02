//! Handles kingdom panel requests, villager recruitment, and unit recruitment.

use common::{
    assets::{AssetExt, Ron},
    comp::{
        self, ChatType, Content, Player,
        inventory::{
            item::Quality,
            slot::{ArmorSlot, EquipSlot, InvSlotId},
        },
        item::MaterialStatManifest,
        tool::AbilityMap,
    },
    event::{
        CreateKingdomCaravanEvent, CreateKingdomUnitEvent, CreateKingdomUnitSpawnEvent,
        CreateKingdomVillagerEvent, CreateKingdomWarHostEvent, CreateNpcEvent, EventBus,
        KingdomActionEvent, NpcBuilder,
    },
    generation::{EntityConfig, EntityInfo},
    kingdom::{
        KingdomAction, UnitKind, UnitTypeConfig, primary_ability_hit_damage, unit_armor_reduction,
        unit_damage_modifier_for_hit,
    },
    outcome::Outcome,
    overworld_round6_voice::{VoiceEvent, VoiceRole},
    resources::{Time, TimeOfDay},
    terrain::TerrainGrid,
    vol::ReadVol,
    uid::Uid,
};
use common_net::msg::ServerGeneral;
use common_state::BlockChange;
use rand::rng;
use specs::{DispatcherBuilder, Join, ReadExpect, ReadStorage, WorldExt, WriteExpect, WriteStorage};
use std::num::NonZeroU32;
use tracing::warn;
use vek::Vec3;

use crate::{
    Server,
    build_sites::BuildSiteManager,
    client::Client,
    events::entity_creation::handle_create_npc,
    kingdom::{KingdomManager, broadcast_kingdom_views, claim_error_message, send_war_notices},
    pet::tame_pet,
    sys::terrain::SpawnEntityData,
};

use super::{ServerEvent, event_dispatch};

pub(super) fn register_event_systems(builder: &mut DispatcherBuilder) {
    event_dispatch::<KingdomActionEvent>(builder, &[]);
}

fn send_info(client: Option<&Client>, content: Content) {
    if let Some(client) = client {
        client.send_fallible(ServerGeneral::server_msg(ChatType::CommandInfo, content));
    }
}

fn rare_gear_slot(inventory: &comp::Inventory) -> Option<(InvSlotId, String)> {
    inventory.slots_with_id().find_map(|(slot, item)| {
        let item = item.as_ref()?;
        if item.kingdom_enchantment().is_some() {
            return None;
        }
        matches!(
            item.quality(),
            Quality::High | Quality::Epic | Quality::Legendary | Quality::Artifact
        )
        .then(|| {
            item.item_definition_id()
                .itemdef_id()
                .map(|id| (slot, id.to_string()))
        })?
    })
}

fn count_inventory_item(inventory: &comp::Inventory, item_id: &str) -> u64 {
    inventory
        .slots()
        .flatten()
        .filter(|item| item.item_definition_id().itemdef_id() == Some(item_id))
        .map(|item| u64::from(item.amount()))
        .sum()
}

fn take_inventory_item(
    inventory: &mut comp::Inventory,
    item_id: &str,
    mut amount: u32,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) {
    if amount == 0 {
        return;
    }
    let slots: Vec<(InvSlotId, u32)> = inventory
        .slots_with_id()
        .filter_map(|(slot, item)| {
            let item = item.as_ref()?;
            (item.item_definition_id().itemdef_id() == Some(item_id))
                .then_some((slot, item.amount()))
        })
        .collect();
    for (slot, have) in slots {
        if amount == 0 {
            break;
        }
        let take = amount.min(have);
        if let Some(take) = NonZeroU32::new(take) {
            let _ = inventory.take_amount(slot, take, ability_map, msm);
            amount = amount.saturating_sub(take.get());
        }
    }
}

fn broadcast_build_sites(build_sites: &BuildSiteManager, clients: &ReadStorage<Client>) {
    for client in clients.join() {
        let _ = client.send_fallible(ServerGeneral::BuildSites(build_sites.snapshot()));
    }
}

fn refuse_build_site(
    build_sites: &mut BuildSiteManager,
    client: Option<&Client>,
    clients: &ReadStorage<Client>,
    message: String,
) {
    build_sites.message = Some(message.clone());
    send_info(client, Content::Plain(message));
    broadcast_build_sites(build_sites, clients);
}

fn sample_site_ground(
    terrain: &TerrainGrid,
    pos: Vec3<i32>,
    footprint: [i32; 2],
) -> Result<(i32, Vec<i32>, bool, bool), String> {
    let (x0, x1, y0, y1) = crate::build_sites::footprint_bounds(pos.into_array(), footprint);
    let mut heights = Vec::new();
    let mut water = false;
    let mut max_z = i32::MIN;
    for x in [x0, x1] {
        for y in [y0, y1] {
            let mut top = None;
            for z in (pos.z - 12)..=(pos.z + 12) {
                if let Ok(block) = terrain.get(Vec3::new(x, y, z)) {
                    if block.is_liquid() {
                        water = true;
                    }
                    if block.is_filled() {
                        top = Some(z);
                    }
                }
            }
            let Some(top) = top else {
                return Err("The ground is not loaded here. Move closer and try again.".to_string());
            };
            if terrain
                .get(Vec3::new(x, y, top + 1))
                .is_ok_and(|b| b.is_liquid())
            {
                water = true;
            }
            heights.push(top);
            max_z = max_z.max(top);
        }
    }
    let mut occupied = false;
    for x in x0..=x1 {
        for y in y0..=y1 {
            for z in (max_z + 1)..=(max_z + 4) {
                if terrain
                    .get(Vec3::new(x, y, z))
                    .is_ok_and(|b| b.is_filled() && !b.is_liquid())
                {
                    occupied = true;
                    break;
                }
            }
        }
    }
    Ok((max_z + 1, heights, water, occupied))
}

fn npc_builder_from_config(config_path: &str, pos: Vec3<f32>) -> Option<NpcBuilder> {
    let entity_config = match Ron::<EntityConfig>::load(config_path) {
        Ok(asset) => asset.read(),
        Err(error) => {
            warn!(?error, %config_path, "Kingdom entity config is unavailable");
            return None;
        },
    };
    let mut loadout_rng = rng();
    let entity_info = EntityInfo::at(pos).with_entity_config(
        entity_config.clone().into_inner(),
        Some(config_path),
        &mut loadout_rng,
        None,
    );
    match SpawnEntityData::from_entity_info(entity_info) {
        SpawnEntityData::Npc(data) => Some(data.to_npc_builder().0),
        SpawnEntityData::Special(_, _) => {
            warn!(%config_path, "Kingdom entity config did not spawn an NPC");
            None
        },
    }
}

/// Apply a kingdom unit's stat line to the spawned NPC so its live combat
/// numbers match the kingdom panel: exact health, armor reduction from defense,
/// and attack damage scaled from its attack stat. Equipment armor is removed so
/// it cannot stack on top of the configured defense.
pub fn apply_unit_stats(npc: &mut NpcBuilder, unit: &UnitTypeConfig) {
    let mut health = npc
        .health
        .take()
        .unwrap_or_else(|| comp::Health::new(npc.body));
    let base = health.base_max();
    let modifiers = comp::StatsModifier {
        add_mod: unit.health as f32 - base,
        mult_mod: 1.0,
    };
    if let Some(new_max) = health.needs_maximum_update(modifiers) {
        health.update_internal_integer_maximum(new_max);
    }
    // Keep the stat system on the same maximum every tick.
    npc.stats.max_health_modifiers = modifiers;
    // set_amount clamps against the unscaled float maximum in this engine,
    // so set the full fraction after updating the integer maximum.
    health.set_fraction(1.0);
    npc.health = Some(health);
    npc.stats.damage_reduction.pos_mod = unit_armor_reduction(unit.defense);
    npc.stats.damage_reduction.neg_mod = 0.0;
    // Scale the unit's attack against the base hit damage of the weapon it
    // actually spawned with, so one primary hit deals the panel's attack stat.
    let equipped_hit_damage = npc
        .inventory
        .equipped(EquipSlot::ActiveMainhand)
        .and_then(|item| item.item_config())
        .and_then(|config| config.abilities.primary(None, None, None, None, None))
        .and_then(|(ability, _)| primary_ability_hit_damage(&ability.ability));
    npc.stats.attack_damage_modifier = unit_damage_modifier_for_hit(
        unit.attack,
        equipped_hit_damage.unwrap_or(common::kingdom::UNIT_BASE_HIT_DAMAGE),
    );
    npc.skill_set = comp::SkillSet::default();
    for slot in [
        ArmorSlot::Head,
        ArmorSlot::Neck,
        ArmorSlot::Shoulders,
        ArmorSlot::Chest,
        ArmorSlot::Hands,
        ArmorSlot::Ring1,
        ArmorSlot::Ring2,
        ArmorSlot::Back,
        ArmorSlot::Belt,
        ArmorSlot::Legs,
        ArmorSlot::Feet,
        ArmorSlot::Tabard,
    ] {
        npc.inventory
            .replace_loadout_item(EquipSlot::Armor(slot), None, Time(0.0));
    }
}

impl ServerEvent for KingdomActionEvent {
    type SystemData<'a> = (
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
        WriteExpect<'a, KingdomManager>,
        ReadExpect<'a, EventBus<CreateKingdomVillagerEvent>>,
        ReadExpect<'a, EventBus<CreateKingdomUnitEvent>>,
        ReadExpect<'a, TimeOfDay>,
        ReadStorage<'a, comp::Pos>,
        WriteStorage<'a, comp::Inventory>,
        ReadExpect<'a, AbilityMap>,
        ReadExpect<'a, MaterialStatManifest>,
        ReadExpect<'a, crate::navy::NavyManager>,
        WriteExpect<'a, BuildSiteManager>,
        ReadExpect<'a, TerrainGrid>,
        WriteExpect<'a, BlockChange>,
        (ReadExpect<'a, EventBus<Outcome>>, ReadExpect<'a, Time>),
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (
            players,
            clients,
            mut kingdoms,
            create_villager_events,
            create_unit_events,
            time_of_day,
            positions,
            mut inventories,
            ability_map,
            msm,
            navy,
            mut build_sites,
            terrain,
            mut block_change,
            (outcomes, time),
        ): Self::SystemData<'_>,
    ) {
        let day = (time_of_day.0 / 86_400.0).floor().max(0.0) as u64;
        for event in events {
            let Some(player) = players.get(event.entity) else {
                continue;
            };
            let uuid = player.uuid();
            let client = clients.get(event.entity);
            match event.action {
                KingdomAction::Request => {
                    if let Some(client) = client {
                        let mut view = kingdoms.view_for(uuid);
                        if let (Some(view), Some(kingdom)) =
                            (view.as_mut(), kingdoms.kingdom_of(uuid))
                        {
                            view.fleet_size = navy.state.kingdom_fleet_size(kingdom.id);
                        }
                        client.send_fallible(ServerGeneral::KingdomUpdate(view));
                    }
                }
                KingdomAction::RequestAt(pos) => {
                    if let Some(client) = client {
                        let mut view = kingdoms
                            .view_at_for(uuid, pos)
                            .or_else(|| kingdoms.view_for(uuid));
                        if let (Some(view), Some(kingdom)) =
                            (view.as_mut(), kingdoms.kingdom_of(uuid))
                        {
                            view.fleet_size = navy.state.kingdom_fleet_size(kingdom.id);
                        }
                        client.send_fallible(ServerGeneral::KingdomUpdate(view));
                    }
                },
                KingdomAction::RecruitVillager => {
                    match kingdoms.recruit_villager(uuid) {
                        Ok((center, count)) => {
                            let pos = center.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0);
                            if let Some(kingdom_id) =
                                kingdoms.kingdom_of(uuid).map(|kingdom| kingdom.id)
                            {
                                let role = kingdoms.next_villager_role_for_spawn(kingdom_id);
                                create_villager_events.emit_now(CreateKingdomVillagerEvent {
                                    pos: comp::Pos(pos),
                                    ori: comp::Ori::default(),
                                    kingdom_id,
                                    role,
                                });
                            }
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "command-kingdom-recruit-success",
                                    [
                                        ("count", count.to_string()),
                                        ("max", kingdoms.config().max_villagers.to_string()),
                                    ],
                                ),
                            );
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        },
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                },
                KingdomAction::DeclareWar(target) => match kingdoms.declare_war(uuid, target, day) {
                    Ok(_) => {
                        send_war_notices(&mut kingdoms, &players, &clients);
                        broadcast_kingdom_views(&kingdoms, &players, &clients);
                    },
                    Err(error) => send_info(client, claim_error_message(error)),
                },
                KingdomAction::MakePeace => match kingdoms.make_peace(uuid, day) {
                    Ok(_) => {
                        send_war_notices(&mut kingdoms, &players, &clients);
                        broadcast_kingdom_views(&kingdoms, &players, &clients);
                    },
                    Err(error) => send_info(client, claim_error_message(error)),
                },
                KingdomAction::OfferTradePact(target) => {
                    match kingdoms.offer_trade_pact(uuid, target, day) {
                        Ok(_) => {
                            send_info(
                                client,
                                Content::localized("command-kingdom-trade-offer-sent"),
                            );
                            send_war_notices(&mut kingdoms, &players, &clients);
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        },
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                },
                KingdomAction::AcceptTradePact(offer) => {
                    match kingdoms.accept_trade_pact(uuid, offer, day) {
                        Ok(_) => {
                            send_war_notices(&mut kingdoms, &players, &clients);
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        },
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                },
                KingdomAction::CancelTradePact(pact) => {
                    match kingdoms.cancel_trade_pact(uuid, pact) {
                        Ok(_) => {
                            send_war_notices(&mut kingdoms, &players, &clients);
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        },
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                },
                KingdomAction::SetHeir(heir) => match kingdoms.set_heir(uuid, heir, day) {
                    Ok(alias) => {
                        send_info(
                            client,
                            Content::localized_with_args(
                                "command-kingdom-heir-set",
                                [("heir", alias)],
                            ),
                        );
                        broadcast_kingdom_views(&kingdoms, &players, &clients);
                    }
                    Err(error) => send_info(client, claim_error_message(error)),
                },
                KingdomAction::Abdicate => match kingdoms.abdicate(uuid, day) {
                    Ok(_) => {
                        send_war_notices(&mut kingdoms, &players, &clients);
                        broadcast_kingdom_views(&kingdoms, &players, &clients);
                    }
                    Err(error) => send_info(client, claim_error_message(error)),
                },
                KingdomAction::SetTaxRate(rate) => match kingdoms.set_tax_rate(uuid, rate) {
                    Ok(rate) => {
                        send_info(
                            client,
                            Content::localized_with_args(
                                "command-kingdom-tax-set",
                                [("rate", rate.to_string())],
                            ),
                        );
                        broadcast_kingdom_views(&kingdoms, &players, &clients);
                    }
                    Err(error) => send_info(client, claim_error_message(error)),
                },
                KingdomAction::DeliverContract(contract) => {
                    match kingdoms.deliver_contract(uuid, contract, day) {
                        Ok(_) => {
                            send_war_notices(&mut kingdoms, &players, &clients);
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        }
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
                KingdomAction::UpgradeBuilding(kind) => {
                    match kingdoms.upgrade_building(uuid, kind) {
                        Ok(report) => {
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "command-kingdom-upgrade-done",
                                    [
                                        ("building", kind.id().to_string()),
                                        ("level", report.new_level.to_string()),
                                        ("coins", report.cost_coins.to_string()),
                                        ("goods", report.cost_goods.to_string()),
                                    ],
                                ),
                            );
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        }
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
                KingdomAction::FoundKingdom(name) => {
                    let Some(center) = positions.get(event.entity).map(|pos| {
                        pos.0.map(|value| value.floor() as i32)
                    }) else {
                        send_info(
                            client,
                            Content::localized("command-kingdom-error-no_claim"),
                        );
                        continue;
                    };
                    let goods_item = kingdoms.config().founding_goods_item.clone();
                    let (available_coins, available_goods) = inventories
                        .get(event.entity)
                        .map(|inventory| {
                            (
                                count_inventory_item(inventory, "common.items.utility.coins"),
                                count_inventory_item(inventory, &goods_item),
                            )
                        })
                        .unwrap_or((0, 0));
                    match kingdoms.found_kingdom_from_panel(
                        uuid,
                        player.alias.clone(),
                        &name,
                        center,
                        day,
                        available_coins,
                        available_goods,
                    ) {
                        Ok(founded) => {
                            if let Some(mut inventory) = inventories.get_mut(event.entity) {
                                take_inventory_item(
                                    &mut inventory,
                                    "common.items.utility.coins",
                                    founded.cost_coins.min(u64::from(u32::MAX)) as u32,
                                    &ability_map,
                                    &msm,
                                );
                                take_inventory_item(
                                    &mut inventory,
                                    &goods_item,
                                    founded.cost_goods.min(u64::from(u32::MAX)) as u32,
                                    &ability_map,
                                    &msm,
                                );
                            }
                            let size = kingdoms
                                .config()
                                .claim_half_extent
                                .saturating_mul(2)
                                .saturating_add(1);
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "command-kingdom-founded",
                                    [
                                        ("name", founded.name),
                                        ("size", size.to_string()),
                                    ],
                                ),
                            );
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        }
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
                KingdomAction::StartExpansion => {
                    match kingdoms.start_expansion(uuid, day) {
                        Ok(job) => {
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "command-kingdom-expansion-started",
                                    [
                                        (
                                            "size",
                                            (job.target_half_extent.saturating_mul(2).saturating_add(1))
                                                .to_string(),
                                        ),
                                        ("work", job.required_work.to_string()),
                                    ],
                                ),
                            );
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        }
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
                KingdomAction::CancelBuildJob(job_id) => {
                    match kingdoms.cancel_build_job(uuid, job_id) {
                        Ok(report) => {
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "command-kingdom-job-cancelled",
                                    [
                                        ("coins", report.refund_coins.to_string()),
                                        ("goods", report.refund_goods.to_string()),
                                    ],
                                ),
                            );
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        }
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
                KingdomAction::UpgradeTownBuilding(pos) => {
                    match kingdoms.start_town_upgrade(uuid, pos, day) {
                        Ok(job) => {
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "command-kingdom-upgrade-started",
                                    [
                                        ("level", job.target_level.to_string()),
                                        ("work", job.required_work.to_string()),
                                    ],
                                ),
                            );
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        }
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
                KingdomAction::PutOnPlay => {
                    match kingdoms.put_on_play(uuid, day) {
                        Ok(report) => {
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "command-kingdom-drama-played",
                                    [
                                        ("event", report.event),
                                        ("boost", report.boost.to_string()),
                                    ],
                                ),
                            );
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        }
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
                KingdomAction::HoldFestival => {
                    match kingdoms.hold_festival(uuid, day) {
                        Ok(report) => {
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "command-kingdom-festival-held",
                                    [
                                        ("cost", report.cost_coins.to_string()),
                                        ("boost", report.boost.to_string()),
                                        ("settlers", report.settlers.to_string()),
                                    ],
                                ),
                            );
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                            let speaker_pos = positions
                                .get(event.entity)
                                .map(|pos| pos.0)
                                .unwrap_or_else(Vec3::zero);
                            let town_id = crate::overworld_voice::place_key(speaker_pos);
                            let listeners = (&positions, &clients)
                                .join()
                                .map(|(pos, _)| pos.0)
                                .collect::<Vec<_>>();
                            if let Some(cue) = crate::overworld_voice::trigger_voice(
                                VoiceEvent::Festival,
                                VoiceRole::Villager,
                                &town_id,
                                &format!("festival_{}_{}", event.entity.id(), day),
                                speaker_pos,
                                &listeners,
                                time.0,
                            ) {
                                let mut outcome_emitter = outcomes.emitter();
                                crate::overworld_voice::emit_cue(&mut outcome_emitter, &cue);
                            }
                        }
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
                KingdomAction::EnchantGear => {
                    let gear_slot = inventories
                        .get(event.entity)
                        .and_then(rare_gear_slot);
                    let Some((gear_slot, gear)) = gear_slot else {
                        send_info(
                            client,
                            claim_error_message(common::kingdom::ClaimError::NotRareGear),
                        );
                        continue;
                    };
                    let material_item = kingdoms.config().enchant_material_item.clone();
                    let material_ok = inventories
                        .get(event.entity)
                        .map(|inventory| count_inventory_item(inventory, &material_item) >= 1)
                        .unwrap_or(false);
                    match kingdoms.enchant_gear(uuid, &gear, material_ok, day) {
                        Ok(report) => {
                            if let Some(mut inventory) = inventories.get_mut(event.entity) {
                                if let Some(Some(item)) = inventory.slot_mut(gear_slot) {
                                    item.set_kingdom_enchantment(Some(report.ability.clone()));
                                }
                                take_inventory_item(
                                    &mut inventory,
                                    &material_item,
                                    1,
                                    &ability_map,
                                    &msm,
                                );
                            }
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "command-kingdom-enchanted",
                                    [
                                        ("item", report.item),
                                        ("ability", report.ability),
                                        ("coins", report.cost_coins.to_string()),
                                    ],
                                ),
                            );
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        }
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
                KingdomAction::AssignOffice(office, holder) => {
                    match kingdoms.assign_office(uuid, office, holder) {
                        Ok(alias) => {
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "command-kingdom-office-assigned",
                                    [
                                        ("office", office.id().to_string()),
                                        ("holder", alias),
                                    ],
                                ),
                            );
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        }
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
                KingdomAction::UnassignOffice(office) => {
                    match kingdoms.unassign_office(uuid, office) {
                        Ok(()) => {
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "command-kingdom-office-unassigned",
                                    [("office", office.id().to_string())],
                                ),
                            );
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        }
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
                KingdomAction::FocusNeed(need) => {
                    match kingdoms.focus_need(uuid, need) {
                        Ok(target) => {
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "command-kingdom-need-focused",
                                    [
                                        ("x", target.pos.x.to_string()),
                                        ("y", target.pos.y.to_string()),
                                        ("z", target.pos.z.to_string()),
                                    ],
                                ),
                            );
                            if let Some(client) = client {
                                client.send_fallible(ServerGeneral::KingdomUpdate(
                                    kingdoms.view_for(uuid),
                                ));
                            }
                        }
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
                KingdomAction::RallyArmy => {
                    let Some(war) = kingdoms
                        .kingdom_of(uuid)
                        .and_then(|kingdom| kingdoms.active_war_for(kingdom.id))
                        .cloned()
                    else {
                        send_info(client, claim_error_message(common::kingdom::ClaimError::NotAtWar));
                        continue;
                    };
                    let kingdom_id = kingdoms.kingdom_of(uuid).map(|kingdom| kingdom.id);
                    let target = if Some(war.attacker_id) == kingdom_id {
                        war.defender_id
                    } else {
                        war.attacker_id
                    };
                    match kingdoms.rally_army(uuid, target, day) {
                        Ok(_) => {
                            send_war_notices(&mut kingdoms, &players, &clients);
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        },
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
                KingdomAction::RecruitUnit(kind) => {
                    let Some(unit_config) = kingdoms.config().unit_config(kind).cloned() else {
                        send_info(
                            client,
                            Content::localized("command-kingdom-error-unknown_unit"),
                        );
                        continue;
                    };
                    // Spawn the NPC with the unit config so the stats match the
                    // configured type. Position comes from the barracks.
                    let Some(mut npc_builder) =
                        npc_builder_from_config(&unit_config.entity_config, Vec3::zero())
                    else {
                        send_info(
                            client,
                            Content::localized("command-kingdom-unit-unavailable"),
                        );
                        continue;
                    };
                    apply_unit_stats(&mut npc_builder, &unit_config);
                    match kingdoms.recruit_unit(uuid, kind, day) {
                        Ok(recruited) => {
                            let pos = recruited.spawn_pos.map(|e| e as f32)
                                + Vec3::new(0.5, 0.5, 1.0);
                            create_unit_events.emit_now(CreateKingdomUnitEvent {
                                pos: comp::Pos(pos),
                                ori: comp::Ori::default(),
                                npc: npc_builder,
                                owner: event.entity,
                                unit: kind,
                            });
                            send_info(
                                client,
                                Content::localized_with_args(
                                    "command-kingdom-unit-recruited",
                                    [
                                        ("cost", recruited.cost.to_string()),
                                        ("upkeep", recruited.unit.upkeep.to_string()),
                                        ("count", recruited.unit_count.to_string()),
                                        ("max", recruited.max_units.to_string()),
                                    ],
                                ),
                            );
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        },
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                },
                KingdomAction::RequestBuildSites => {
                    if let Some(client) = client {
                        client.send_fallible(ServerGeneral::BuildSites(build_sites.snapshot()));
                    }
                }
                KingdomAction::PlaceBuildSite {
                    kind,
                    level,
                    rotation,
                    pos,
                    assignee,
                } => {
                    let player_pos = positions
                        .get(event.entity)
                        .map(|p| p.0)
                        .unwrap_or_else(Vec3::zero);
                    let level = level.clamp(1, 5);
                    let bp = common::building_plan::blueprint_for(kind, level);
                    let footprint = common::building_plan::blueprint_footprint(kind, level);
                    let (base_z, heights, water, occupied) =
                        match sample_site_ground(&terrain, pos, footprint) {
                            Ok(sample) => sample,
                            Err(message) => {
                                refuse_build_site(
                                    &mut build_sites,
                                    client,
                                    &clients,
                                    message,
                                );
                                continue;
                            }
                        };
                    if let Err(error) = build_sites.validate_spot(
                        [player_pos.x, player_pos.y, player_pos.z],
                        [pos.x, pos.y, base_z],
                        footprint,
                        &heights,
                        water,
                        occupied,
                    ) {
                        refuse_build_site(
                            &mut build_sites,
                            client,
                            &clients,
                            error.to_string(),
                        );
                        continue;
                    }
                    let total_blocks = bp.total_blocks();
                    let wage = match &assignee {
                        common::building_plan::BuildAssignee::HiredBuilder {
                            wage_per_block, ..
                        } => wage_per_block.saturating_mul(total_blocks),
                        common::building_plan::BuildAssignee::Kingdom { .. } => 0,
                    };
                    let inventory = inventories.get(event.entity);
                    let materials_ok = inventory.is_some_and(|inv| {
                        bp.materials.iter().all(|m| {
                            count_inventory_item(inv, &m.item) >= u64::from(m.count)
                        })
                    });
                    if !materials_ok {
                        refuse_build_site(
                            &mut build_sites,
                            client,
                            &clients,
                            "You do not have all the materials for this order.".to_string(),
                        );
                        continue;
                    }
                    let pay_ok = inventory.is_some_and(|inv| {
                        count_inventory_item(inv, "common.items.utility.coins") >= u64::from(wage)
                    });
                    if !pay_ok {
                        refuse_build_site(
                            &mut build_sites,
                            client,
                            &clients,
                            format!("You need {wage} coins to pay the hired builder."),
                        );
                        continue;
                    }
                    let kingdom = kingdoms.kingdom_of(uuid);
                    let kingdom_id = kingdom.map(|k| k.id);
                    let settlement = kingdom
                        .map(|k| k.name.clone())
                        .unwrap_or_else(|| "Your settlement".to_string());
                    let worker_start = match &assignee {
                        common::building_plan::BuildAssignee::HiredBuilder { .. } => player_pos,
                        common::building_plan::BuildAssignee::Kingdom { .. } => {
                            let center = kingdom
                                .map(|k| k.capital.unwrap_or(k.claim.center))
                                .unwrap_or(Vec3::new(pos.x + 5, pos.y + 5, base_z));
                            Vec3::new(center.x as f32 + 0.5, center.y as f32 + 0.5, base_z as f32)
                        },
                    };
                    let (site, changes) = build_sites.create_site(
                        uuid,
                        kingdom_id,
                        kind,
                        level,
                        rotation,
                        Vec3::new(pos.x, pos.y, base_z),
                        assignee,
                        worker_start,
                        "Bram the builder".to_string(),
                        settlement,
                    );
                    if let Some(mut inv) = inventories.get_mut(event.entity) {
                        for m in &bp.materials {
                            take_inventory_item(
                                &mut inv,
                                &m.item,
                                m.count,
                                &ability_map,
                                &msm,
                            );
                        }
                        if wage > 0 {
                            take_inventory_item(
                                &mut inv,
                                "common.items.utility.coins",
                                wage,
                                &ability_map,
                                &msm,
                            );
                        }
                    }
                    for (change_pos, block) in changes {
                        block_change.set(change_pos, block);
                    }
                    build_sites.message = Some(format!(
                        "Site #{} placed: {} (level {}).",
                        site.id,
                        site.kind.display_name(),
                        site.level
                    ));
                    send_info(
                        client,
                        Content::Plain(format!(
                            "Build site #{} started for {} (level {}). {}",
                            site.id,
                            site.kind.display_name(),
                            site.level,
                            site.assignee.label()
                        )),
                    );
                    broadcast_build_sites(&build_sites, &clients);
                }
                KingdomAction::CancelBuildSite(id) => {
                    match build_sites.cancel_site(uuid, id) {
                        Ok((refund, pay, changes)) => {
                            if let Some(mut inv) = inventories.get_mut(event.entity) {
                                for m in refund {
                                    if let Ok(mut item) = comp::Item::new_from_asset(&m.item) {
                                        let _ = item.set_amount(m.count);
                                        let _ = inv.push(item);
                                    }
                                }
                                if pay > 0 {
                                    if let Ok(mut coins) =
                                        comp::Item::new_from_asset("common.items.utility.coins")
                                    {
                                        let _ = coins.set_amount(pay);
                                        let _ = inv.push(coins);
                                    }
                                }
                            }
                            for (change_pos, block) in changes {
                                block_change.set(change_pos, block);
                            }
                            build_sites.message =
                                Some(format!("Site #{id} cancelled; materials returned."));
                            send_info(
                                client,
                                Content::Plain(format!(
                                    "Build site #{id} cancelled. Materials and pay returned."
                                )),
                            );
                            broadcast_build_sites(&build_sites, &clients);
                        },
                        Err(message) => {
                            refuse_build_site(&mut build_sites, client, &clients, message);
                        },
                    }
                }
                KingdomAction::RaiseWarHost(realm_arg) => {
                    match kingdoms.raise_realm_war_host(uuid, &realm_arg, day) {
                        Ok(_) => {
                            send_war_notices(&mut kingdoms, &players, &clients);
                            broadcast_kingdom_views(&kingdoms, &players, &clients);
                        }
                        Err(error) => send_info(client, claim_error_message(error)),
                    }
                }
            }
        }
    }
}

/// Spawn a recruited unit and make it a pet of the recruiting player so it
/// follows the player in a small squad and defends the claim when attacked.
pub fn handle_create_kingdom_unit(server: &mut Server, ev: CreateKingdomUnitEvent) {
    let entity = handle_create_npc(
        server,
        CreateNpcEvent {
            pos: ev.pos,
            ori: ev.ori,
            npc: ev.npc,
        },
    );
    tame_pet(server.state.ecs(), entity, ev.owner);
    let uid = server
        .state
        .ecs()
        .read_storage::<Uid>()
        .get(entity)
        .copied();
    let owner_uuid = server
        .state
        .ecs()
        .read_storage::<Player>()
        .get(ev.owner)
        .map(|player| player.uuid());
    if let (Some(uid), Some(owner_uuid)) = (uid, owner_uuid) {
        let mut kingdoms = server.state.ecs().write_resource::<KingdomManager>();
        if let Some(kingdom_id) = kingdoms.kingdom_of(owner_uuid).map(|kingdom| kingdom.id) {
            kingdoms.register_unit_entity(uid, kingdom_id, ev.unit, owner_uuid);
        }
    }
}

/// Spawn a real army unit NPC for a persisted or restored kingdom unit.
pub fn handle_create_kingdom_unit_spawn(server: &mut Server, ev: CreateKingdomUnitSpawnEvent) {
    let config = server
        .state
        .ecs()
        .read_resource::<KingdomManager>()
        .config()
        .clone();
    let Some(unit_config) = config.unit_config(ev.kind).cloned() else {
        warn!("Could not restore kingdom unit: unknown unit kind");
        return;
    };
    let Some(mut npc_builder) = npc_builder_from_config(&unit_config.entity_config, Vec3::zero())
    else {
        warn!(
            %unit_config.entity_config,
            "Could not spawn kingdom unit because its entity config is unavailable"
        );
        return;
    };
    apply_unit_stats(&mut npc_builder, &unit_config);
    let entity = handle_create_npc(
        server,
        CreateNpcEvent {
            pos: ev.pos,
            ori: ev.ori,
            npc: npc_builder,
        },
    );
    let owner_entity = {
        let ecs = server.state.ecs();
        let entities = ecs.entities();
        let players = ecs.read_storage::<Player>();
        (&entities, &players)
            .join()
            .find(|(_, player)| player.uuid() == ev.owner)
            .map(|(entity, _)| entity)
    };
    if let Some(owner_entity) = owner_entity {
        tame_pet(server.state.ecs(), entity, owner_entity);
    }
    let uid = server
        .state
        .ecs()
        .read_storage::<Uid>()
        .get(entity)
        .copied();
    if let Some(uid) = uid {
        server
            .state
            .ecs()
            .write_resource::<KingdomManager>()
            .register_unit_entity(uid, ev.kingdom_id, ev.kind, ev.owner);
    }
}

/// Spawn a caravan NPC and track its Uid so the kingdom system can walk it
/// along the trade route and pay out on arrival.
pub fn handle_create_kingdom_caravan(server: &mut Server, ev: CreateKingdomCaravanEvent) {
    let config_path = server
        .state
        .ecs()
        .read_resource::<KingdomManager>()
        .config()
        .caravan_entity_config
        .clone();
    let Some(npc_builder) = npc_builder_from_config(&config_path, Vec3::zero()) else {
        warn!(
            %config_path,
            "Could not spawn kingdom caravan because its entity config is unavailable"
        );
        server
            .state
            .ecs()
            .write_resource::<KingdomManager>()
            .abandon_caravan(ev.caravan_id);
        return;
    };
    let _ = (ev.goods_item, ev.goods_amount);
    let entity = handle_create_npc(
        server,
        CreateNpcEvent {
            pos: ev.pos,
            ori: ev.ori,
            npc: npc_builder,
        },
    );
    let uid = server
        .state
        .ecs()
        .read_storage::<Uid>()
        .get(entity)
        .copied();
    let mut kingdoms = server.state.ecs().write_resource::<KingdomManager>();
    if let Some(uid) = uid {
        kingdoms.register_caravan_entity(uid, ev.caravan_id);
    } else {
        kingdoms.abandon_caravan(ev.caravan_id);
    }
}

/// Spawn a real villager NPC for a kingdom and track its Uid so death lowers
/// the villager count.
pub fn handle_create_kingdom_villager(server: &mut Server, ev: CreateKingdomVillagerEvent) {
    let config_path = {
        let kingdoms = server.state.ecs().read_resource::<KingdomManager>();
        match ev.role {
            Some(role) => role.entity_config(kingdoms.config()).to_string(),
            None => kingdoms.config().villager_entity_config.clone(),
        }
    };
    let Some(npc_builder) = npc_builder_from_config(&config_path, Vec3::zero()) else {
        warn!(
            %config_path,
            "Could not spawn kingdom villager because its entity config is unavailable"
        );
        return;
    };
    let entity = handle_create_npc(
        server,
        CreateNpcEvent {
            pos: ev.pos,
            ori: ev.ori,
            npc: npc_builder,
        },
    );
    let uid = server
        .state
        .ecs()
        .read_storage::<Uid>()
        .get(entity)
        .copied();
    if let Some(uid) = uid {
        server
            .state
            .ecs()
            .write_resource::<KingdomManager>()
            .register_villager_entity(uid, ev.kingdom_id);
    }
}

/// Spawn a war host captain NPC and track it so the kingdom system can move
/// it with the host and remove it when the host ends.
pub fn handle_create_kingdom_war_host(server: &mut Server, ev: CreateKingdomWarHostEvent) {
    let config = server
        .state
        .ecs()
        .read_resource::<KingdomManager>()
        .config()
        .clone();
    let Some(unit_config) = config.unit_config(UnitKind::Knight).cloned() else {
        warn!("Could not spawn war host captain: knight unit config is missing");
        return;
    };
    let Some(mut npc_builder) = npc_builder_from_config(&unit_config.entity_config, Vec3::zero())
    else {
        warn!(
            %unit_config.entity_config,
            "Could not spawn war host captain because its entity config is unavailable"
        );
        return;
    };
    apply_unit_stats(&mut npc_builder, &unit_config);
    let entity = handle_create_npc(
        server,
        CreateNpcEvent {
            pos: ev.pos,
            ori: ev.ori,
            npc: npc_builder,
        },
    );
    let uid = server
        .state
        .ecs()
        .read_storage::<Uid>()
        .get(entity)
        .copied();
    if let Some(uid) = uid {
        server
            .state
            .ecs()
            .write_resource::<KingdomManager>()
            .register_war_host_entity(ev.host_id, uid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::{
        comp::{Alignment, Body, Stats, object::Body as ObjectBody},
        kingdom::{KingdomConfig, UNIT_BASE_HIT_DAMAGE, UnitKind},
    };

    #[test]
    fn live_unit_stats_match_panel_stat_line() {
        let config = KingdomConfig::default();
        let body = Body::Object(ObjectBody::TrainingDummy);
        for kind in UnitKind::ALL {
            let unit = config.unit_config(kind).unwrap().clone();
            let stats = Stats::new(Content::localized("name-custom-village-dummy"), body);
            let mut npc = NpcBuilder::new(stats, body, Alignment::Npc);
            apply_unit_stats(&mut npc, &unit);
            let health = npc.health.as_ref().unwrap();
            assert_eq!(health.maximum(), unit.health as f32, "{kind:?} max health");
            assert_eq!(health.current(), unit.health as f32, "{kind:?} current health");
            let base = common::comp::Health::new(body).base_max();
            assert!(
                (npc.stats.max_health_modifiers.compute_maximum(base) - unit.health as f32).abs()
                    < 0.001,
                "{kind:?} max health modifier"
            );
            assert!(
                health.needs_maximum_update(npc.stats.max_health_modifiers).is_none(),
                "{kind:?} health maximum stays stable"
            );
            let live_hit = npc.stats.attack_damage_modifier * UNIT_BASE_HIT_DAMAGE;
            assert!((live_hit - unit.attack as f32).abs() < 0.001, "{kind:?} attack");
            let expected_armor = unit.defense as f32 / (60.0 + unit.defense as f32);
            assert!(
                (npc.stats.damage_reduction.pos_mod - expected_armor).abs() < 0.0001,
                "{kind:?} armor"
            );
            assert_eq!(npc.skill_set, comp::SkillSet::default());
        }
    }
}
