//! Handles proximity/party/kingdom text and voice routing and emote states.

use common::{
    comp::{self, CharacterState, ChatType, Content, Player, group::GroupManager},
    event::CommRequestEvent,
    player_comm::{self, CommAction, CommChannel, VoiceContext},
    uid::Uid,
};
use common_net::msg::ServerGeneral;
use specs::{DispatcherBuilder, Entities, Join, ReadExpect, ReadStorage, WriteStorage};
use vek::Vec3;

use crate::{client::Client, kingdom::KingdomManager};

use super::{ServerEvent, event_dispatch};

pub(super) fn register_event_systems(builder: &mut DispatcherBuilder) {
    event_dispatch::<CommRequestEvent>(builder, &[]);
}

fn send_error(client: &Client, key: &str) {
    client.send_fallible(ServerGeneral::ChatMsg(
        ChatType::CommandError.into_msg(Content::localized(key)),
    ));
}

impl ServerEvent for CommRequestEvent {
    type SystemData<'a> = (
        Entities<'a>,
        ReadExpect<'a, GroupManager>,
        ReadExpect<'a, KingdomManager>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, comp::Pos>,
        ReadStorage<'a, comp::Group>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
        WriteStorage<'a, CharacterState>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (
            entities,
            group_manager,
            kingdom_manager,
            uids,
            positions,
            groups,
            players,
            clients,
            mut character_states,
        ): Self::SystemData<'_>,
    ) {
        for ev in events {
            let Some(sender_uid) = uids.get(ev.entity).copied() else {
                continue;
            };
            let Some(sender_player) = players.get(ev.entity) else {
                continue;
            };
            let sender_alias = sender_player.alias.clone();
            let sender_uuid = sender_player.uuid();
            let sender_group = groups.get(ev.entity).copied();
            let sender_pos = positions.get(ev.entity).map_or(Vec3::zero(), |p| p.0);
            let sender_kingdom = kingdom_manager.kingdom_of(sender_uuid).map(|k| k.id);
            let sender_kingdom_name = kingdom_manager
                .kingdom_of(sender_uuid)
                .map(|k| k.name.clone());

            let listener_context = |entity: specs::Entity| -> VoiceContext {
                let listener_group = groups.get(entity).copied();
                let listener_kingdom = players
                    .get(entity)
                    .and_then(|player| kingdom_manager.kingdom_of(player.uuid()))
                    .map(|k| k.id);
                VoiceContext {
                    in_party: sender_group.is_some() && sender_group == listener_group,
                    in_kingdom: sender_kingdom.is_some() && sender_kingdom == listener_kingdom,
                }
            };

            match &ev.action {
                CommAction::Chat { channel, text } => {
                    let text = text.trim();
                    if text.is_empty() {
                        continue;
                    }
                    let content = Content::Plain(text.to_string());
                    match channel {
                        CommChannel::Proximity => {
                            let msg = ChatType::Say(sender_uid).into_msg(content);
                            for (entity, client, _) in
                                (&entities, &clients, &positions).join()
                            {
                                if entity == ev.entity {
                                    client.send_fallible(ServerGeneral::ChatMsg(msg.clone()));
                                    continue;
                                }
                                let Some(pos) = positions.get(entity) else {
                                    continue;
                                };
                                if pos.0.distance_squared(sender_pos)
                                    <= comp::ChatMsg::SAY_DISTANCE.powi(2)
                                {
                                    client.send_fallible(ServerGeneral::ChatMsg(msg.clone()));
                                }
                            }
                        },
                        CommChannel::Party => {
                            let Some(group) = sender_group else {
                                if let Some(client) = clients.get(ev.entity) {
                                    send_error(client, "hud-comm-no-party");
                                }
                                continue;
                            };
                            let group_name = group_manager
                                .group_info(group)
                                .map_or_else(|| "Party".to_string(), |i| i.name.clone());
                            let msg =
                                ChatType::Group(sender_uid, group_name).into_msg(content);
                            for (entity, client) in (&entities, &clients).join() {
                                if entity == ev.entity || groups.get(entity).copied() == Some(group)
                                {
                                    client.send_fallible(ServerGeneral::ChatMsg(msg.clone()));
                                }
                            }
                        },
                        CommChannel::Kingdom => {
                            let Some(kingdom_name) = sender_kingdom_name.clone() else {
                                if let Some(client) = clients.get(ev.entity) {
                                    send_error(client, "hud-comm-no-kingdom");
                                }
                                continue;
                            };
                            let msg = ChatType::Faction(sender_uid, kingdom_name).into_msg(content);
                            for (entity, client) in (&entities, &clients).join() {
                                if entity == ev.entity
                                    || listener_context(entity).in_kingdom
                                {
                                    client.send_fallible(ServerGeneral::ChatMsg(msg.clone()));
                                }
                            }
                        },
                    }
                },
                CommAction::VoiceState { channel, talking } => {
                    match channel {
                        CommChannel::Party if sender_group.is_none() => {
                            if *talking
                                && let Some(client) = clients.get(ev.entity)
                            {
                                send_error(client, "hud-comm-no-party");
                            }
                            continue;
                        },
                        CommChannel::Kingdom if sender_kingdom.is_none() => {
                            if *talking
                                && let Some(client) = clients.get(ev.entity)
                            {
                                send_error(client, "hud-comm-no-kingdom");
                            }
                            continue;
                        },
                        _ => {},
                    }
                    for (entity, client) in (&entities, &clients).join() {
                        if entity == ev.entity {
                            continue;
                        }
                        let distance = positions
                            .get(entity)
                            .map_or(f32::INFINITY, |p| p.0.distance(sender_pos));
                        if player_comm::route_voice(
                            *channel,
                            listener_context(entity),
                            distance,
                        )
                        .is_some()
                        {
                            client.send_fallible(ServerGeneral::VoiceState {
                                from: sender_uid,
                                from_name: sender_alias.clone(),
                                channel: *channel,
                                talking: *talking,
                            });
                        }
                    }
                },
                CommAction::VoiceFrame { channel, samples } => {
                    if samples.is_empty() {
                        continue;
                    }
                    let samples = samples.iter().copied().take(9600).collect::<Vec<_>>();
                    match channel {
                        CommChannel::Party if sender_group.is_none() => continue,
                        CommChannel::Kingdom if sender_kingdom.is_none() => continue,
                        _ => {},
                    }
                    for (entity, client) in (&entities, &clients).join() {
                        if entity == ev.entity {
                            continue;
                        }
                        let distance = positions
                            .get(entity)
                            .map_or(f32::INFINITY, |p| p.0.distance(sender_pos));
                        if let Some(gain) = player_comm::route_voice(
                            *channel,
                            listener_context(entity),
                            distance,
                        ) {
                            client.send_fallible(ServerGeneral::VoiceFrame {
                                from: sender_uid,
                                from_name: sender_alias.clone(),
                                channel: *channel,
                                samples: samples.clone(),
                                gain,
                            });
                        }
                    }
                },
                CommAction::Emote(emote) => {
                    if let Some(mut state) = character_states.get_mut(ev.entity) {
                        *state = CharacterState::Emote(common::states::emote::Data::new(*emote));
                    }
                },
            }
        }
    }
}
