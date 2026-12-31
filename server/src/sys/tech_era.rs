//! Grants tech-era breakthroughs when a player helps defeat a named story boss.
//!
//! The boss table and boss combat system stay owned by the realm-boss work.
//! This system only observes boss identities (`Stats.name`), death and player
//! positions, and writes the character's `TechEra` component.

use common::{
    comp::{ChatType, Content, Health, Player, Pos, Stats, TechEra},
    tech_era::tech_era_data,
};
use common_ecs::{Job, Origin, Phase, System};
use common_net::msg::ServerGeneral;
use specs::{Entities, Join, ReadStorage, WriteStorage};
use tracing::warn;

use crate::client::Client;

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        ReadStorage<'a, common::uid::Uid>,
        ReadStorage<'a, Stats>,
        ReadStorage<'a, Health>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
        WriteStorage<'a, TechEra>,
    );

    const NAME: &'static str = "tech_era_breakthrough";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            entities,
            uids,
            stats_all,
            healths,
            positions,
            players,
            clients,
            mut tech_eras,
        ): Self::SystemData,
    ) {
        let data = tech_era_data();
        let mut dead_bosses = Vec::new();
        for (_entity, _uid, stats, health, pos) in
            (&entities, &uids, &stats_all, &healths, &positions).join()
        {
            if !(health.is_dead || health.current() <= 0.0) {
                continue;
            }
            // Realm table bosses give shared party breakthroughs in the boss
            // system, so skip them here to avoid paying players outside the party.
            if common::bosses::boss_for_content(&stats.name).is_some() {
                continue;
            }
            let Content::Plain(name) = &stats.name else {
                continue;
            };
            let Some(era_def) = data
                .eras
                .iter()
                .find(|def| def.boss_name.as_deref() == Some(name.as_str()))
            else {
                continue;
            };
            let Some(boss_id) = era_def.boss_id.clone() else {
                continue;
            };
            let boss_name = era_def.boss_name.clone().unwrap_or_else(|| name.clone());
            dead_bosses.push((pos.0, era_def.id, boss_id, boss_name));
        }

        for (boss_pos, era, boss_id, boss_name) in dead_bosses {
            for (player_entity, _, player_pos, _) in
                (&entities, &players, &positions, &healths).join()
            {
                let Some(health) = healths.get(player_entity) else {
                    continue;
                };
                if health.is_dead
                    || player_pos.0.distance_squared(boss_pos) > 60.0 * 60.0
                {
                    continue;
                }
                let Some(mut tech_era) = tech_eras.get_mut(player_entity) else {
                    continue;
                };
                if tech_era.record_breakthrough(&boss_id) {
                    warn!(
                        "Tech era breakthrough: {} opened {} for player {:?}",
                        boss_name,
                        era.name(),
                        player_entity
                    );
                    if let Some(client) = clients.get(player_entity) {
                        client.send_fallible(ServerGeneral::server_msg(
                            ChatType::CommandInfo,
                            Content::Plain(format!(
                                "Breakthrough! Defeating {} opens the {} era.",
                                boss_name,
                                era.name()
                            )),
                        ));
                    }
                }
            }
        }
    }
}
