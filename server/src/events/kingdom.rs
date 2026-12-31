//! Handles kingdom panel requests, villager recruitment, and unit recruitment.

use common::{
    assets::{AssetExt, Ron},
    comp::{self, ChatType, Content, Player},
    event::{
        CreateKingdomUnitEvent, CreateNpcEvent, EventBus, KingdomActionEvent, NpcBuilder,
    },
    generation::{EntityConfig, EntityInfo},
    kingdom::{KingdomAction, UnitKind},
    resources::TimeOfDay,
};
use common_net::msg::ServerGeneral;
use rand::rng;
use specs::{DispatcherBuilder, ReadExpect, ReadStorage, WriteExpect};
use tracing::warn;
use vek::Vec3;

use crate::{
    Server,
    client::Client,
    events::entity_creation::handle_create_npc,
    kingdom::{KingdomManager, broadcast_kingdom_views, claim_error_message},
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

impl ServerEvent for KingdomActionEvent {
    type SystemData<'a> = (
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
        WriteExpect<'a, KingdomManager>,
        ReadExpect<'a, EventBus<CreateNpcEvent>>,
        ReadExpect<'a, EventBus<CreateKingdomUnitEvent>>,
        ReadExpect<'a, TimeOfDay>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (
            players,
            clients,
            mut kingdoms,
            create_npc_events,
            create_unit_events,
            time_of_day,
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
                        client.send_fallible(ServerGeneral::KingdomUpdate(
                            kingdoms.view_for(uuid),
                        ));
                    }
                },
                KingdomAction::RecruitVillager => {
                    let config_path = kingdoms.config().villager_entity_config.clone();
                    let Some(npc_builder) = npc_builder_from_config(&config_path, Vec3::zero())
                    else {
                        send_info(
                            client,
                            Content::localized("command-kingdom-recruit-unavailable"),
                        );
                        continue;
                    };
                    match kingdoms.recruit_villager(uuid) {
                        Ok((center, count)) => {
                            let pos = center.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0);
                            create_npc_events.emit_now(CreateNpcEvent {
                                pos: comp::Pos(pos),
                                ori: comp::Ori::default(),
                                npc: npc_builder,
                            });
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
                    let Some(npc_builder) = npc_builder_from_config(
                        &unit_config.entity_config,
                        Vec3::zero(),
                    ) else {
                        send_info(
                            client,
                            Content::localized("command-kingdom-unit-unavailable"),
                        );
                        continue;
                    };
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
            }
        }
    }
}

/// Spawn a recruited unit and make it a pet of the recruiting player so it
/// follows the player in a small squad and defends the claim when attacked.
pub fn handle_create_kingdom_unit(server: &mut Server, ev: CreateKingdomUnitEvent) {
    let _unit: UnitKind = ev.unit;
    let entity = handle_create_npc(
        server,
        CreateNpcEvent {
            pos: ev.pos,
            ori: ev.ori,
            npc: ev.npc,
        },
    );
    tame_pet(server.state.ecs(), entity, ev.owner);
}
