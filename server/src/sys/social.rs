//! Periodically syncs online presence into the social manager and sends
//! snapshots and pending notices to players.

use common::{
    comp::{Health, Player, Pos},
    uid::Uid,
};
use common_ecs::{Job, Origin, Phase, System};
use common_net::msg::ServerGeneral::Social;
use hashbrown::HashMap;
use specs::{Entities, Join, ReadStorage, WriteExpect};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use common::uuid::Uuid;

use crate::{
    client::Client,
    social::{PlayerPresence, SocialManager},
};

/// Full refresh period so health and status never go stale.
const REFRESH_PERIOD: Duration = Duration::from_secs(1);

/// Last time the periodic full refresh ran. `System::run` is a static
/// function, so the timestamp lives in a process-wide slot.
static LAST_REFRESH: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Health>,
        ReadStorage<'a, Client>,
        WriteExpect<'a, SocialManager>,
    );

    const NAME: &'static str = "social";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Apply;

    fn run(
        _job: &mut Job<Self>,
        (entities, uids, players, positions, healths, clients, mut social): Self::SystemData,
    ) {
        let mut presences = Vec::new();
        let mut clients_by_uuid: HashMap<Uuid, &Client> = HashMap::new();
        let mut health_by_uuid: HashMap<Uuid, f32> = HashMap::new();
        for (entity, _uid, player, _pos, client) in
            (&entities, &uids, &players, &positions, &clients).join()
        {
            let uuid = player.uuid();
            presences.push(PlayerPresence {
                uuid,
                name: player.alias.clone(),
                in_game: true,
            });
            clients_by_uuid.insert(uuid, client);
            if let Some(health) = healths.get(entity) {
                let max = health.base_max().max(health.maximum()).max(1.0);
                health_by_uuid.insert(uuid, (health.current() / max).clamp(0.0, 1.0));
            }
        }

        social.sync_presence(&presences);

        let now = Instant::now();
        let periodic = {
            let mut last_refresh = LAST_REFRESH.lock().unwrap_or_else(|e| e.into_inner());
            let due = last_refresh
                .is_none_or(|last| now.duration_since(last) >= REFRESH_PERIOD);
            if due {
                *last_refresh = Some(now);
            }
            due
        };
        if periodic {
            social.mark_all_online_dirty();
        }

        // Notices are delivered to every online player, dirty or not.
        for presence in &presences {
            if let Some(client) = clients_by_uuid.get(&presence.uuid) {
                for notice in social.take_notices(presence.uuid) {
                    client.send_fallible(Social(common::social::SocialServerMsg::Notice(notice)));
                }
            }
        }

        let dirty = social.take_dirty();
        for uuid in dirty {
            let Some(client) = clients_by_uuid.get(&uuid) else {
                continue;
            };
            let Some(name) = presences
                .iter()
                .find(|p| p.uuid == uuid)
                .map(|p| p.name.clone())
            else {
                continue;
            };
            let snapshot = social.build_snapshot(uuid, &name, |u| health_by_uuid.get(&u).copied());
            client.send_fallible(Social(common::social::SocialServerMsg::Snapshot(snapshot)));
        }
    }
}
