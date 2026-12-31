//! Handles kingdom panel requests and villager recruitment.

use common::{
    assets::{AssetExt, Ron},
    comp::{self, ChatType, Content, Player},
    event::{CreateNpcEvent, EventBus, KingdomActionEvent},
    generation::{EntityConfig, EntityInfo},
    kingdom::KingdomAction,
};
use common_net::msg::ServerGeneral;
use rand::rng;
use specs::{DispatcherBuilder, ReadExpect, ReadStorage, WriteExpect};
use tracing::warn;
use vek::Vec3;

use crate::{
    client::Client,
    kingdom::{KingdomManager, broadcast_kingdom_views, claim_error_message},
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

impl ServerEvent for KingdomActionEvent {
    type SystemData<'a> = (
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
        WriteExpect<'a, KingdomManager>,
        ReadExpect<'a, EventBus<CreateNpcEvent>>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (players, clients, mut kingdoms, create_npc_events): Self::SystemData<'_>,
    ) {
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
                    let villager_config = match Ron::<EntityConfig>::load(&config_path) {
                        Ok(asset) => asset.read(),
                        Err(error) => {
                            warn!(?error, %config_path, "Villager entity config is unavailable");
                            send_info(
                                client,
                                Content::localized("command-kingdom-recruit-unavailable"),
                            );
                            continue;
                        },
                    };
                    match kingdoms.recruit_villager(uuid) {
                        Ok((center, count)) => {
                            let pos = center.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0);
                            let mut loadout_rng = rng();
                            let entity_info = EntityInfo::at(pos).with_entity_config(
                                villager_config.clone().into_inner(),
                                Some(&config_path),
                                &mut loadout_rng,
                                None,
                            );
                            match SpawnEntityData::from_entity_info(entity_info) {
                                SpawnEntityData::Npc(data) => {
                                    let (npc_builder, _) = data.to_npc_builder();
                                    create_npc_events.emit_now(CreateNpcEvent {
                                        pos: comp::Pos(pos),
                                        ori: comp::Ori::default(),
                                        npc: npc_builder,
                                    });
                                },
                                SpawnEntityData::Special(_, _) => {
                                    warn!(
                                        %config_path,
                                        "Villager entity config did not spawn an NPC"
                                    );
                                },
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
            }
        }
    }
}
