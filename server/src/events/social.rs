//! Applies validated social requests and routes social chat.
//!
//! Every request is checked here (or in `SocialManager`) against server side
//! state. Nothing sent by the client is trusted, including ping positions and
//! sender names.

use common::{
    comp::{ChatType, Content, Health, Player, Pos},
    event::{EventBus, SocialChatEvent, SocialRequestEvent, TeleportToPositionEvent},
    ray::Ray,
    social::*,
    uid::Uid,
    uuid::Uuid,
};
use common_net::msg::{ServerGeneral, ServerGeneral::Social};
use specs::{
    DispatcherBuilder, Entities, Join, Read, ReadExpect, ReadStorage, WriteExpect,
};
use vek::Vec3;

use crate::{
    client::Client,
    events::{ServerEvent, event_dispatch},
    social::SocialManager,
    sys::terrain::TerrainGrid,
};

pub(super) fn register_event_systems(builder: &mut DispatcherBuilder) {
    event_dispatch::<SocialRequestEvent>(builder, &[]);
    event_dispatch::<SocialChatEvent>(builder, &[]);
}

fn notice(client: &Client, notice: SocialNotice) {
    client.send_fallible(Social(common::social::SocialServerMsg::Notice(notice)));
}

impl ServerEvent for SocialRequestEvent {
    type SystemData<'a> = (
        Entities<'a>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Health>,
        ReadStorage<'a, Client>,
        ReadExpect<'a, TerrainGrid>,
        WriteExpect<'a, SocialManager>,
        Read<'a, EventBus<TeleportToPositionEvent>>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (
            _entities,
            uids,
            players,
            positions,
            _healths,
            clients,
            terrain,
            mut social,
            teleport_bus,
        ): Self::SystemData<'_>,
    ) {
        for ev in events {
            let Some(sender_uid) = uids.get(ev.entity).copied() else {
                continue;
            };
            let Some(player) = players.get(ev.entity) else {
                continue;
            };
            let me = player.uuid();
            let me_name = player.alias.clone();
            let my_pos = positions.get(ev.entity).map_or(Vec3::zero(), |p| p.0);
            let mut notices: Vec<SocialNotice> = Vec::new();
            let mut teleport_to: Option<Vec3<f32>> = None;

            let find_pos = |uuid: Uuid| -> Option<Vec3<f32>> {
                (&players, &positions)
                    .join()
                    .find(|(p, _)| p.uuid() == uuid)
                    .map(|(_, pos)| pos.0)
            };

            match ev.msg {
                SocialClientMsg::Refresh => {
                    social.mark_dirty(me);
                }
                SocialClientMsg::SendFriendRequest { name } => {
                    match social.send_friend_request(me, &me_name, &name) {
                        Ok(()) => notices.push(SocialNotice::info(format!(
                            "Friend request sent to {}.",
                            name.trim()
                        ))),
                        Err(err) => notices.push(SocialNotice::error(err)),
                    }
                }
                SocialClientMsg::AcceptFriend { uuid } => {
                    match social.accept_friend(me, &me_name, uuid) {
                        Ok(friend) => notices.push(SocialNotice::info(format!(
                            "You are now friends with {}.",
                            friend.name
                        ))),
                        Err(err) => notices.push(SocialNotice::error(err)),
                    }
                }
                SocialClientMsg::DeclineFriend { uuid } => {
                    match social.decline_friend(me, &me_name, uuid) {
                        Ok(()) => notices.push(SocialNotice::info("Friend request declined.")),
                        Err(err) => notices.push(SocialNotice::error(err)),
                    }
                }
                SocialClientMsg::RemoveFriend { uuid } => {
                    social.remove_friend(me, &me_name, uuid);
                    notices.push(SocialNotice::info("Friend removed."));
                }
                SocialClientMsg::Block { uuid } => match social.block(me, &me_name, uuid) {
                    Ok(()) => notices.push(SocialNotice::info("Player blocked.")),
                    Err(err) => notices.push(SocialNotice::error(err)),
                },
                SocialClientMsg::Unblock { uuid } => {
                    social.unblock(me, &me_name, uuid);
                    notices.push(SocialNotice::info("Player unblocked."));
                }
                SocialClientMsg::Ignore { uuid } => {
                    social.ignore(me, &me_name, uuid);
                    notices.push(SocialNotice::info("Player ignored. Their chat is hidden."));
                }
                SocialClientMsg::Unignore { uuid } => {
                    social.unignore(me, &me_name, uuid);
                    notices.push(SocialNotice::info("Player no longer ignored."));
                }
                SocialClientMsg::Report { uuid, reason } => {
                    match social.report(me, &me_name, uuid, &reason) {
                        Ok(()) => notices.push(SocialNotice::info("Report saved to the local log.")),
                        Err(err) => notices.push(SocialNotice::error(err)),
                    }
                }
                SocialClientMsg::PartyInvite { uuid } => {
                    match social.party_invite(me, &me_name, uuid, OVERWORLD_WORLD) {
                        Ok(()) => notices.push(SocialNotice::info("Party invite sent.")),
                        Err(err) => notices.push(SocialNotice::error(err)),
                    }
                }
                SocialClientMsg::AcceptPartyInvite => {
                    match social.accept_party_invite(me, &me_name, OVERWORLD_WORLD) {
                        Ok(party) => {
                            notices.push(SocialNotice::info("You joined the party."));
                            if let Some(leader_pos) = find_pos(party.leader) {
                                // Spawn together with the party leader.
                                teleport_to = Some(leader_pos + Vec3::new(1.5, 0.0, 0.0));
                            }
                        }
                        Err(err) => notices.push(SocialNotice::error(err)),
                    }
                }
                SocialClientMsg::DeclinePartyInvite => match social.decline_party_invite(me) {
                    Ok(()) => notices.push(SocialNotice::info("Party invite declined.")),
                    Err(err) => notices.push(SocialNotice::error(err)),
                },
                SocialClientMsg::LeaveParty => match social.leave_party(me) {
                    Ok(()) => notices.push(SocialNotice::info("You left the party.")),
                    Err(err) => notices.push(SocialNotice::error(err)),
                },
                SocialClientMsg::KickPartyMember { uuid } => {
                    match social.kick_party_member(me, uuid) {
                        Ok(()) => notices.push(SocialNotice::info("Party member removed.")),
                        Err(err) => notices.push(SocialNotice::error(err)),
                    }
                }
                SocialClientMsg::PromotePartyLeader { uuid } => {
                    match social.promote_party_leader(me, uuid) {
                        Ok(()) => notices.push(SocialNotice::info("New party leader set.")),
                        Err(err) => notices.push(SocialNotice::error(err)),
                    }
                }
                SocialClientMsg::JoinPartyCode { code } => {
                    match social.join_party_code(me, &me_name, &code, OVERWORLD_WORLD) {
                        Ok(party) => {
                            notices.push(SocialNotice::info("You joined the party."));
                            if let Some(leader_pos) = find_pos(party.leader) {
                                teleport_to = Some(leader_pos + Vec3::new(1.5, 0.0, 0.0));
                            }
                        }
                        Err(err) => notices.push(SocialNotice::error(err)),
                    }
                }
                SocialClientMsg::JoinFriend { uuid } => {
                    match social.join_friend_target(me, uuid) {
                        Ok(target) => {
                            if let Some(pos) = find_pos(target.uuid) {
                                teleport_to = Some(pos + Vec3::new(1.5, 0.0, 0.0));
                                notices.push(SocialNotice::info(format!("Joining {}.", target.name)));
                            } else {
                                notices.push(SocialNotice::error(format!(
                                    "{} is not in game right now.",
                                    target.name
                                )));
                            }
                        }
                        Err(err) => notices.push(SocialNotice::error(err)),
                    }
                }
                SocialClientMsg::Ping { kind, aim } => {
                    let pos = match kind {
                        PingKind::Spot => {
                            let target = aim.and_then(|aim| {
                                let aim = aim.sanitized()?;
                                let to = aim.origin + aim.dir * PING_MAX_RANGE;
                                let (dist, hit) = Ray::new(
                                    &*terrain,
                                    aim.origin,
                                    to,
                                    |b| !b.is_transparent(),
                                )
                                .ignore_error()
                                .cast();
                                let hit_dist = matches!(hit, Ok(Some(_))).then_some(dist);
                                ping_from_aim(aim, hit_dist)
                            });
                            target
                                .and_then(|p| clamp_ping_pos(my_pos, p))
                                .unwrap_or(my_pos)
                        }
                        PingKind::Help | PingKind::ComeHere => my_pos,
                    };
                    let ping = Ping::new(kind, me, &me_name, OVERWORLD_WORLD, pos);
                    let recipients = social.ping_recipients(me);
                    for uuid in recipients {
                        if let Some((_, client)) = (&players, &clients)
                            .join()
                            .find(|(p, _)| p.uuid() == uuid)
                        {
                            client.send_fallible(Social(common::social::SocialServerMsg::Ping(
                                ping.clone(),
                            )));
                        }
                    }
                }
            }

            if let Some(client) = clients.get(ev.entity) {
                for n in notices {
                    notice(client, n);
                }
            }
            if let Some(position) = teleport_to {
                teleport_bus.emit_now(TeleportToPositionEvent {
                    entity: ev.entity,
                    position,
                });
            }
            let _ = sender_uid;
        }
    }
}

impl ServerEvent for SocialChatEvent {
    type SystemData<'a> = (
        ReadStorage<'a, Uid>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Client>,
        WriteExpect<'a, SocialManager>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (uids, players, positions, clients, mut social): Self::SystemData<'_>,
    ) {
        for ev in events {
            let Some(sender_uid) = uids.get(ev.entity).copied() else {
                continue;
            };
            let Some(player) = players.get(ev.entity) else {
                continue;
            };
            let Some(sender_client) = clients.get(ev.entity) else {
                continue;
            };
            let me = player.uuid();
            let my_pos = positions.get(ev.entity).map_or(Vec3::zero(), |p| p.0);

            let text = match filter_chat_text(&ev.text) {
                Ok(text) => text,
                Err(reject) => {
                    notice(sender_client, SocialNotice::blocked(reject.notice()));
                    continue;
                }
            };
            if let Err(reject) = social.check_chat_rate(me) {
                notice(sender_client, SocialNotice::blocked(reject.notice()));
                continue;
            }

            let recipients: Vec<(Uuid, &Client, Vec3<f32>)> = (&players, &clients, &positions)
                .join()
                .map(|(p, c, pos)| (p.uuid(), c, pos.0))
                .collect();
            let send_to = |client: &Client, chat_type: ChatType<String>| {
                client.send_fallible(ServerGeneral::ChatMsg(
                    chat_type.into_msg(Content::Plain(text.clone())),
                ));
            };

            match ev.channel {
                SocialChannel::Local => {
                    let chat_type = ChatType::Say(sender_uid);
                    for (uuid, client, pos) in &recipients {
                        if *uuid == me
                            || (local_chat_reaches(my_pos, *pos)
                                && social.chat_visible_between(*uuid, me))
                        {
                            send_to(client, chat_type.clone());
                        }
                    }
                }
                SocialChannel::Party => {
                    let Some(party) = social.party_of(me).cloned() else {
                        notice(
                            sender_client,
                            SocialNotice::error("You are not in a party."),
                        );
                        continue;
                    };
                    let chat_type = ChatType::Group(sender_uid, "Party".to_string());
                    for member in &party.members {
                        if let Some((_, client, _)) =
                            recipients.iter().find(|(u, _, _)| *u == member.uuid)
                            && (member.uuid == me || social.chat_visible_between(member.uuid, me))
                        {
                            send_to(client, chat_type.clone());
                        }
                    }
                }
                SocialChannel::Friends => {
                    let friends = social.online_mutual_friends(me);
                    if friends.is_empty() {
                        notice(
                            sender_client,
                            SocialNotice::error("None of your friends are online."),
                        );
                        continue;
                    }
                    let chat_type = ChatType::Friends(sender_uid);
                    for (uuid, client, _) in &recipients {
                        if *uuid == me || friends.contains(uuid) {
                            send_to(client, chat_type.clone());
                        }
                    }
                }
                SocialChannel::World | SocialChannel::Trade => {
                    let chat_type = if ev.channel == SocialChannel::World {
                        ChatType::World(sender_uid)
                    } else {
                        ChatType::Trade(sender_uid)
                    };
                    for (uuid, client, _) in &recipients {
                        if *uuid == me || social.chat_visible_between(*uuid, me) {
                            send_to(client, chat_type.clone());
                        }
                    }
                }
            }
        }
    }
}
