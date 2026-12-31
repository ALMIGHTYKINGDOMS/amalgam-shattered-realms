//! Kingdom daily tick, live villager jobs, death reconciliation, and defense.

use std::collections::{HashMap, HashSet};

use common::{
    comp::{
        Agent, Health, Player, Pos,
        agent::Target,
    },
    event::{CreateKingdomVillagerEvent, EventBus},
    resources::{Time, TimeOfDay},
    rtsim::NpcActivity,
    uid::Uid,
};
use common_ecs::{Job, Origin, Phase, System};
use specs::{Entities, Entity as EcsEntity, Join, ReadExpect, ReadStorage, WriteExpect, WriteStorage};
use vek::Vec3;

use crate::{
    client::Client,
    kingdom::{KingdomManager, broadcast_kingdom_views},
};

const DAY_SECONDS: f64 = 86_400.0;

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        WriteExpect<'a, KingdomManager>,
        ReadExpect<'a, TimeOfDay>,
        ReadExpect<'a, Time>,
        ReadExpect<'a, EventBus<CreateKingdomVillagerEvent>>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, Health>,
        ReadStorage<'a, Pos>,
        WriteStorage<'a, Agent>,
        Entities<'a>,
    );

    const NAME: &'static str = "kingdom";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            mut kingdoms,
            time_of_day,
            time,
            create_villager_events,
            players,
            clients,
            uids,
            healths,
            positions,
            mut agents,
            entities,
        ): Self::SystemData,
    ) {
        let day = (time_of_day.0 / DAY_SECONDS).floor().max(0.0) as u64;
        let (advanced, _reports) = kingdoms.process_day(day);
        if advanced {
            broadcast_kingdom_views(&kingdoms, &players, &clients);
        }

        // Emit events for villagers grown on the day boundary or restored after
        // a restart, so counters turn into real NPCs.
        for spawn in kingdoms.take_pending_villager_spawns() {
            let pos = spawn.pos.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0);
            create_villager_events.emit_now(CreateKingdomVillagerEvent {
                pos: Pos(pos),
                ori: common::comp::Ori::default(),
                kingdom_id: spawn.kingdom_id,
            });
        }

        let entity_by_uid: HashMap<Uid, EcsEntity> = (&entities, &uids)
            .join()
            .map(|(entity, uid)| (*uid, entity))
            .collect();
        let alive: HashSet<Uid> = (&entities, &uids)
            .join()
            .filter_map(|(entity, uid)| {
                let dead = healths
                    .get(entity)
                    .is_some_and(|health| health.is_dead || health.current() <= 0.0);
                (!dead).then_some(*uid)
            })
            .collect();

        // Reconcile deaths: villagers lower the count, units leave the roster.
        let reconciled = kingdoms.reconcile_entities(&alive);
        if reconciled.changed() {
            broadcast_kingdom_views(&kingdoms, &players, &clients);
        }

        // An outside player hitting a villager counts as a claim attack and
        // calls the nearest units just like a claim-block attack.
        let mut villager_alerts = Vec::new();
        for (villager_uid, _kingdom_id) in kingdoms.tracked_villagers() {
            let Some(entity) = entity_by_uid.get(&villager_uid).copied() else {
                continue;
            };
            let Some(health) = healths.get(entity) else {
                continue;
            };
            if health.last_change.amount >= 0.0 {
                continue;
            }
            let Some(contributor) = health.last_change.damage_by() else {
                continue;
            };
            let attacker_uid = contributor.uid();
            let Some(attacker_entity) = entity_by_uid.get(&attacker_uid).copied() else {
                continue;
            };
            let Some(attacker_player) = players.get(attacker_entity) else {
                continue;
            };
            villager_alerts.push((
                villager_uid,
                attacker_player.uuid(),
                attacker_player.alias.clone(),
                health.last_change.instance,
            ));
        }
        let mut alerted = false;
        for (villager_uid, attacker_uuid, alias, instance) in villager_alerts {
            if kingdoms
                .note_villager_attack(villager_uid, attacker_uuid, &alias, day, instance)
                .is_some()
            {
                alerted = true;
            }
        }
        if alerted {
            broadcast_kingdom_views(&kingdoms, &players, &clients);
        }

        // Send the nearest units after an attacker.
        let pending_defenses = kingdoms.take_pending_defenses();
        if !pending_defenses.is_empty() {
            let max_defenders = kingdoms.config().max_defenders_per_attack.max(1) as usize;
            let tracked_units = kingdoms.tracked_units();
            for defense in pending_defenses {
                let Some((attacker_entity, attacker_pos)) = (&entities, &players, &positions)
                    .join()
                    .find(|(_, player, _)| player.uuid() == defense.attacker)
                    .map(|(entity, _, pos)| (entity, pos.0))
                else {
                    continue;
                };
                if healths
                    .get(attacker_entity)
                    .is_some_and(|health| health.is_dead || health.current() <= 0.0)
                {
                    continue;
                }
                let mut candidates: Vec<(f32, Uid)> = tracked_units
                    .iter()
                    .filter(|(_, kingdom_id, _)| *kingdom_id == defense.kingdom_id)
                    .filter_map(|(uid, _, _)| {
                        let entity = entity_by_uid.get(uid)?;
                        if healths
                            .get(*entity)
                            .is_some_and(|health| health.is_dead || health.current() <= 0.0)
                        {
                            return None;
                        }
                        let pos = positions.get(*entity)?;
                        Some((pos.0.distance_squared(defense.pos), *uid))
                    })
                    .collect();
                candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (_, uid) in candidates.into_iter().take(max_defenders) {
                    let Some(entity) = entity_by_uid.get(&uid).copied() else {
                        continue;
                    };
                    if let Some(agent) = agents.get_mut(entity) {
                        agent.target = Some(Target::new(
                            attacker_entity,
                            true,
                            time.0,
                            true,
                            Some(attacker_pos),
                        ));
                        agent.awareness.set_maximally_aware();
                        agent.rtsim_controller.activity = None;
                    }
                }
            }
        }

        // Walk every living villager to its job: farm plot, well, or storehouse.
        for (villager_uid, _kingdom_id) in kingdoms.tracked_villagers() {
            let Some((_job, target)) = kingdoms.villager_job_target(villager_uid) else {
                continue;
            };
            let Some(entity) = entity_by_uid.get(&villager_uid).copied() else {
                continue;
            };
            if healths
                .get(entity)
                .is_some_and(|health| health.is_dead || health.current() <= 0.0)
            {
                continue;
            }
            if let Some(agent) = agents.get_mut(entity) {
                if agent.target.is_some() {
                    continue;
                }
                let already_going = matches!(
                    agent.rtsim_controller.activity,
                    Some(NpcActivity::Goto(existing, _)) if existing.distance_squared(target) < 0.01
                );
                if !already_going {
                    agent.rtsim_controller.activity = Some(NpcActivity::Goto(target, 0.5));
                }
            }
        }
    }
}
