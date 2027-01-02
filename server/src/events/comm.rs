//! Handles proximity/party/kingdom/friends text, voice routing and emotes.
//!
//! Text is filtered before it is relayed. Voice state and frames are only
//! forwarded to listeners that the channel routing allows.

use common::{
    comp::{self, CharacterState, ChatType, Content, Player, group::GroupManager},
    event::CommRequestEvent,
    player_comm::{self, CommAction, CommChannel, VoiceContext},
    social::{SocialNotice, filter_chat_text},
    uid::Uid,
};
use common_net::msg::{ServerGeneral, ServerGeneral::Social};
use specs::{DispatcherBuilder, Entities, Join, ReadExpect, ReadStorage, WriteStorage};
use vek::Vec3;

use crate::{client::Client, kingdom::KingdomManager, social::SocialManager};

use super::{ServerEvent, event_dispatch};

pub(super) fn register_event_systems(builder: &mut DispatcherBuilder) {
    event_dispatch::<CommRequestEvent>(builder, &[]);
}

fn send_error(client: &Client, key: &str) {
    client.send_fallible(ServerGeneral::ChatMsg(
        ChatType::CommandError.into_msg(Content::localized(key)),
    ));
}

fn social_notice(client: &Client, notice: SocialNotice) {
    client.send_fallible(Social(common::social::SocialServerMsg::Notice(notice)));
}

impl ServerEvent for CommRequestEvent {
    type SystemData<'a> = (
        Entities<'a>,
        ReadExpect<'a, GroupManager>,
        ReadExpect<'a, KingdomManager>,
        ReadExpect<'a, SocialManager>,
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
            social,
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
            let sender_social_party = social.party_of(sender_uuid).cloned();
            let sender_pos = positions.get(ev.entity).map_or(Vec3::zero(), |p| p.0);
            let sender_kingdom = kingdom_manager.kingdom_of(sender_uuid).map(|k| k.id);
            let sender_kingdom_name = kingdom_manager
                .kingdom_of(sender_uuid)
                .map(|k| k.name.clone());

            let listener_context = |entity: specs::Entity| -> VoiceContext {
                let listener_group = groups.get(entity).copied();
                let listener_uuid = players.get(entity).map(|p| p.uuid());
                let listener_party = listener_uuid.and_then(|u| social.party_of(u).map(|p| p.id));
                let listener_kingdom = listener_uuid
                    .and_then(|u| kingdom_manager.kingdom_of(u))
                    .map(|k| k.id);
                VoiceContext {
                    in_party: (sender_group.is_some() && sender_group == listener_group)
                        || sender_social_party
                            .as_ref()
                            .is_some_and(|p| listener_party == Some(p.id)),
                    in_kingdom: sender_kingdom.is_some() && sender_kingdom == listener_kingdom,
                    in_friends: listener_uuid
                        .is_some_and(|u| social.are_friends(sender_uuid, u)),
                }
            };

            match &ev.action {
                CommAction::Chat { channel, text } => {
                    let text = text.trim();
                    if text.is_empty() {
                        continue;
                    }
                    let text = match filter_chat_text(text) {
                        Ok(text) => text,
                        Err(reject) => {
                            if let Some(client) = clients.get(ev.entity) {
                                social_notice(client, SocialNotice::blocked(reject.notice()));
                            }
                            continue;
                        }
                    };
                    let content = Content::Plain(text);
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
                            if sender_group.is_none() && sender_social_party.is_none() {
                                if let Some(client) = clients.get(ev.entity) {
                                    send_error(client, "hud-comm-no-party");
                                }
                                continue;
                            }
                            let group_name = sender_group
                                .and_then(|g| group_manager.group_info(g))
                                .map_or_else(|| "Party".to_string(), |i| i.name.clone());
                            let msg =
                                ChatType::Group(sender_uid, group_name).into_msg(content);
                            let party_members: Vec<common::uuid::Uuid> = sender_social_party
                                .as_ref()
                                .map(|p| p.members.iter().map(|m| m.uuid).collect())
                                .unwrap_or_default();
                            for (entity, client) in (&entities, &clients).join() {
                                let same_group = sender_group.is_some()
                                    && groups.get(entity).copied() == sender_group;
                                let same_party = players
                                    .get(entity)
                                    .is_some_and(|p| party_members.contains(&p.uuid()));
                                if entity == ev.entity || same_group || same_party {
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
                        CommChannel::Friends => {
                            let friends = social.online_mutual_friends(sender_uuid);
                            if friends.is_empty() {
                                if let Some(client) = clients.get(ev.entity) {
                                    social_notice(
                                        client,
                                        SocialNotice::error("None of your friends are online."),
                                    );
                                }
                                continue;
                            }
                            let msg = ChatType::Friends(sender_uid).into_msg(content);
                            for (entity, client) in (&entities, &clients).join() {
                                if entity == ev.entity
                                    || players
                                        .get(entity)
                                        .is_some_and(|p| friends.contains(&p.uuid()))
                                {
                                    client.send_fallible(ServerGeneral::ChatMsg(msg.clone()));
                                }
                            }
                        },
                    }
                },
                CommAction::VoiceState { channel, talking } => {
                    match channel {
                        CommChannel::Party
                            if sender_group.is_none() && sender_social_party.is_none() =>
                        {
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
                        CommChannel::Friends
                            if social.online_mutual_friends(sender_uuid).is_empty() =>
                        {
                            if *talking
                                && let Some(client) = clients.get(ev.entity)
                            {
                                social_notice(
                                    client,
                                    SocialNotice::error("None of your friends are online."),
                                );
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
                        CommChannel::Party
                            if sender_group.is_none() && sender_social_party.is_none() =>
                        {
                            continue;
                        },
                        CommChannel::Kingdom if sender_kingdom.is_none() => continue,
                        CommChannel::Friends
                            if social.online_mutual_friends(sender_uuid).is_empty() =>
                        {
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
                    // Show the emote text line to nearby players and the party.
                    let msg = ChatType::Emote(sender_uid, *emote).into_msg(Content::Plain(String::new()));
                    for (entity, client, pos) in (&entities, &clients, &positions).join() {
                        let nearby = pos.0.distance_squared(sender_pos)
                            <= comp::ChatMsg::SAY_DISTANCE.powi(2);
                        let same_party = players
                            .get(entity)
                            .is_some_and(|p| social.same_party(sender_uuid, p.uuid()));
                        if entity == ev.entity || nearby || same_party {
                            client.send_fallible(ServerGeneral::ChatMsg(msg.clone()));
                        }
                    }
                },
            }
        }
    }
}
