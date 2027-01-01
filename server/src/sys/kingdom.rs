//! Kingdom daily tick, live villager jobs, death reconciliation, and defense.

use std::collections::{HashMap, HashSet};

use common::{
    comp::{
        Agent, Energy, Health, Inventory, Player, Pos,
        agent::Target,
    },
    event::{
        CreateKingdomCaravanEvent, CreateKingdomUnitSpawnEvent, CreateKingdomVillagerEvent,
        EventBus,
    },
    kingdom::{ArmyPhase, TownWorkerKind, WorkerPhase, nearest_tree_block},
    resources::{DeltaTime, Time, TimeOfDay},
    rtsim::NpcActivity,
    terrain::{Block, BlockKind, TerrainGrid},
    uid::Uid,
    vol::ReadVol,
};
use common_ecs::{Job, Origin, Phase, System};
use common_state::BlockChange;
use specs::{
    Entities, Entity as EcsEntity, Join, Read, ReadExpect, ReadStorage, WriteExpect, WriteStorage,
};
use vek::Vec3;

use crate::{
    client::Client,
    kingdom::{KingdomManager, broadcast_kingdom_views, send_war_notices},
};

const DAY_SECONDS: f64 = 86_400.0;
/// Player distance within which an NPC's chunk is expected to stay loaded.
const PRESENCE_RADIUS: f32 = 512.0;

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        WriteExpect<'a, KingdomManager>,
        ReadExpect<'a, TimeOfDay>,
        ReadExpect<'a, Time>,
        ReadExpect<'a, EventBus<CreateKingdomVillagerEvent>>,
        ReadExpect<'a, EventBus<CreateKingdomUnitSpawnEvent>>,
        ReadExpect<'a, EventBus<CreateKingdomCaravanEvent>>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
        ReadStorage<'a, Uid>,
        WriteStorage<'a, Health>,
        WriteStorage<'a, Energy>,
        ReadStorage<'a, Inventory>,
        ReadStorage<'a, Pos>,
        WriteStorage<'a, Agent>,
        WriteExpect<'a, BlockChange>,
        ReadExpect<'a, TerrainGrid>,
        Read<'a, DeltaTime>,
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
            create_unit_events,
            create_caravan_events,
            players,
            clients,
            uids,
            mut healths,
            mut energies,
            inventories,
            positions,
            mut agents,
            mut block_change,
            terrain,
            time_delta,
            entities,
        ): Self::SystemData,
    ) {
        let day = (time_of_day.0 / DAY_SECONDS).floor().max(0.0) as u64;
        let online_rulers: HashSet<common::uuid::Uuid> =
            (&players).join().map(|player| player.uuid()).collect();
        kingdoms.note_rulers_seen(&online_rulers, day);
        let (advanced, _reports) = kingdoms.process_day(day);
        let built = kingdoms.advance_build_time(f64::from(time_delta.0), day);
        kingdoms.tick_worker_cycles(day);
        let world_changes = kingdoms.take_world_block_changes();
        let had_world_changes = !world_changes.is_empty();
        for (pos, block) in world_changes {
            block_change.set(pos, block);
        }
        for (entity, _player, inventory) in (&entities, &players, &inventories).join() {
            let Some(mut health) = healths.get_mut(entity) else {
                continue;
            };
            let Some(mut energy) = energies.get_mut(entity) else {
                continue;
            };
            crate::kingdom::apply_enchant_combat_tick(inventory, &mut health, &mut energy, *time);
        }
        send_war_notices(&mut kingdoms, &players, &clients);
        if advanced || built || had_world_changes {
            broadcast_kingdom_views(&kingdoms, &players, &clients);
        }

        let entity_by_uid: HashMap<Uid, EcsEntity> = (&entities, &uids)
            .join()
            .map(|(entity, uid)| (*uid, entity))
            .collect();
        let player_pos_by_uuid: HashMap<common::uuid::Uuid, Vec3<f32>> =
            (&entities, &players, &positions)
                .join()
                .map(|(_, player, pos)| (player.uuid(), pos.0))
                .collect();
        let player_positions: Vec<Vec3<f32>> = player_pos_by_uuid.values().copied().collect();
        let near_player = |pos: Vec3<f32>| {
            let radius_sq = PRESENCE_RADIUS * PRESENCE_RADIUS;
            player_positions
                .iter()
                .any(|player_pos| player_pos.distance_squared(pos) <= radius_sq)
        };
        let center_pos = |center: Vec3<i32>| {
            center.map(|e| e as f32) + Vec3::new(0.5, 0.5, 0.5)
        };

        // An outside player hitting a villager counts as a claim attack and
        // calls the nearest units. Check alerts before death reconciliation so
        // a lethal hit still logs and retaliates while the villager is tracked.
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
            let Some(villager_pos) = positions.get(entity).map(|pos| pos.0) else {
                continue;
            };
            villager_alerts.push((
                villager_uid,
                attacker_player.uuid(),
                attacker_player.alias.clone(),
                health.last_change.instance,
                villager_pos,
            ));
        }
        let mut alerted = false;
        for (villager_uid, attacker_uuid, alias, instance, villager_pos) in villager_alerts {
            if kingdoms
                .note_villager_attack(
                    villager_uid,
                    attacker_uuid,
                    &alias,
                    day,
                    instance,
                    villager_pos,
                )
                .is_some()
            {
                alerted = true;
            }
        }
        if alerted {
            broadcast_kingdom_views(&kingdoms, &players, &clients);
        }

        // A player at war with either caravan kingdom may hit the caravan
        // and take part of its goods. The owners are told via notices.
        let mut caravan_raided = false;
        for (caravan_uid, caravan_id) in kingdoms.tracked_caravans() {
            let Some(entity) = entity_by_uid.get(&caravan_uid).copied() else {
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
            let Some(attacker_entity) = entity_by_uid.get(&contributor.uid()).copied() else {
                continue;
            };
            let Some(attacker_player) = players.get(attacker_entity) else {
                continue;
            };
            if kingdoms
                .raid_caravan(
                    caravan_id,
                    attacker_player.uuid(),
                    &attacker_player.alias,
                    day,
                )
                .is_ok()
            {
                caravan_raided = true;
            }
        }
        if caravan_raided {
            send_war_notices(&mut kingdoms, &players, &clients);
            broadcast_kingdom_views(&kingdoms, &players, &clients);
        }

        // Confirmed dead entities are tracked NPCs whose health is gone.
        let mut dead: HashSet<Uid> = (&entities, &uids)
            .join()
            .filter_map(|(entity, uid)| {
                healths
                    .get(entity)
                    .is_some_and(|health| health.is_dead || health.current() <= 0.0)
                    .then_some(*uid)
            })
            .collect();

        // A tracked NPC missing from the ECS was unloaded (chunk or owner
        // gone) unless its chunk/owner is still active. Unloaded NPCs keep
        // their counters and are queued to respawn when a player returns.
        let mut unloaded_villagers = HashSet::new();
        for (uid, kingdom_id) in kingdoms.tracked_villagers() {
            if entity_by_uid.contains_key(&uid) || dead.contains(&uid) {
                continue;
            }
            let center = kingdoms
                .kingdom_by_id(kingdom_id)
                .map(|kingdom| kingdom.claim.center)
                .unwrap_or_else(Vec3::zero);
            if near_player(center_pos(center)) {
                dead.insert(uid);
            } else {
                unloaded_villagers.insert(uid);
            }
        }
        let mut unloaded_units = HashSet::new();
        for (uid, _kingdom_id, _kind) in kingdoms.tracked_units() {
            if entity_by_uid.contains_key(&uid) || dead.contains(&uid) {
                continue;
            }
            let owner_online = kingdoms
                .tracked_unit_owner(uid)
                .is_some_and(|owner| player_pos_by_uuid.contains_key(&owner));
            if owner_online {
                dead.insert(uid);
            } else {
                unloaded_units.insert(uid);
            }
        }
        let reconciled =
            kingdoms.reconcile_deaths_and_unloads(&dead, &unloaded_villagers, &unloaded_units);
        if reconciled.changed() {
            broadcast_kingdom_views(&kingdoms, &players, &clients);
        }

        // Emit events for pending spawns only while a player is near enough
        // for the NPC's chunk to stay loaded. Others wait in the queue.
        let mut deferred_villagers = Vec::new();
        for spawn in kingdoms.take_pending_villager_spawns() {
            let pos = spawn.pos.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0);
            if near_player(pos) {
                create_villager_events.emit_now(CreateKingdomVillagerEvent {
                    pos: Pos(pos),
                    ori: common::comp::Ori::default(),
                    kingdom_id: spawn.kingdom_id,
                    role: kingdoms.next_villager_role_for_spawn(spawn.kingdom_id),
                    worker: kingdoms.next_worker_for_spawn(spawn.kingdom_id),
                });
            } else {
                deferred_villagers.push(spawn);
            }
        }
        for spawn in deferred_villagers {
            kingdoms.push_pending_villager_spawn(spawn);
        }
        let mut deferred_units = Vec::new();
        for spawn in kingdoms.take_pending_unit_spawns() {
            let pos = spawn.pos.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0);
            if near_player(pos) {
                create_unit_events.emit_now(CreateKingdomUnitSpawnEvent {
                    pos: Pos(pos),
                    ori: common::comp::Ori::default(),
                    kingdom_id: spawn.kingdom_id,
                    kind: spawn.kind,
                    owner: spawn.owner,
                });
            } else {
                deferred_units.push(spawn);
            }
        }
        for spawn in deferred_units {
            kingdoms.push_pending_unit_spawn(spawn);
        }
        for spawn in kingdoms.take_pending_caravan_spawns() {
            let pos = spawn.from.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0);
            create_caravan_events.emit_now(CreateKingdomCaravanEvent {
                pos: Pos(pos),
                ori: common::comp::Ori::default(),
                caravan_id: spawn.caravan_id,
                goods_item: spawn.goods_item.clone(),
                goods_amount: spawn.goods_amount,
            });
        }

        // Send the nearest units after an attacker.
        let pending_defenses = kingdoms.take_pending_defenses();
        if !pending_defenses.is_empty() {
            let config = kingdoms.config();
            let max_defenders = config.max_defenders_per_attack.max(1) as usize;
            let radius = config.claim_defense_radius.max(1) as f32;
            let radius_sq = radius * radius;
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
                        let distance_sq = pos.0.distance_squared(defense.pos);
                        (distance_sq <= radius_sq).then_some((distance_sq, *uid))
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

        // Rally at the town hall first, then march as a group on foot to the
        // enemy war claim. Units keep hostile combat targets from defense.
        let tracked_units = kingdoms.tracked_units();
        let mut unit_positions = HashMap::new();
        for (uid, _, _) in &tracked_units {
            if let Some(entity) = entity_by_uid.get(uid)
                && let Some(pos) = positions.get(*entity)
            {
                unit_positions.insert(*uid, pos.0);
            }
        }
        kingdoms.advance_army_orders(&unit_positions);
        for (uid, kingdom_id, _) in &tracked_units {
            let Some(entity) = entity_by_uid.get(uid).copied() else {
                continue;
            };
            let Some(order) = kingdoms.army_order(*kingdom_id) else {
                // Restore the normal pet follow distance once the army stops.
                if let Some(agent) = agents.get_mut(entity)
                    && agent.psyche.idle_wander_factor > 0.25
                {
                    agent.psyche.idle_wander_factor = 0.25;
                }
                continue;
            };
            if healths
                .get(entity)
                .is_some_and(|health| health.is_dead || health.current() <= 0.0)
            {
                continue;
            }
            let destination = if order.phase == ArmyPhase::Rally {
                order.rally_pos
            } else {
                order.target_pos
            };
            let target = destination.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0);
            if let Some(agent) = agents.get_mut(entity) {
                // Tamed pets follow their owner whenever they are far from
                // them. Raise the follow distance while the army has an order
                // so the walking move order is not overridden.
                agent.psyche.idle_wander_factor = 1000.0;
                if agent.target.is_some_and(|target| !target.hostile) {
                    agent.target = None;
                }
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

        // Walk every living villager to its job and run the production worker
        // daily loops: walk to tree, mine, or quarry; work; haul to stockpile;
        // deposit into the town storehouse.
        let mut worker_deposited = false;
        for (villager_uid, _kingdom_id) in kingdoms.tracked_villagers() {
            let Some(entity) = entity_by_uid.get(&villager_uid).copied() else {
                continue;
            };
            if healths
                .get(entity)
                .is_some_and(|health| health.is_dead || health.current() <= 0.0)
            {
                continue;
            }
            let villager_pos = positions.get(entity).map(|pos| pos.0);
            let target = if let Some(runtime) = kingdoms.worker_for_villager(villager_uid) {
                match runtime.phase {
                    WorkerPhase::Working => match runtime.kind {
                        TownWorkerKind::Lumberjack => {
                            let tree = runtime
                                .work_pos
                                .filter(|pos| {
                                    terrain
                                        .get(*pos)
                                        .is_ok_and(|block| block.kind() == BlockKind::Wood)
                                })
                                .or_else(|| {
                                    let chosen = nearest_tree_block(
                                        runtime.workplace,
                                        2,
                                        24,
                                        &HashSet::new(),
                                        |pos| terrain.get(pos).ok().copied(),
                                    );
                                    if let Some(pos) = chosen {
                                        kingdoms.worker_set_work_pos(villager_uid, pos, day);
                                    }
                                    chosen
                                });
                            let Some(tree) = tree else {
                                continue;
                            };
                            let target = tree.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0);
                            if villager_pos
                                .is_some_and(|pos| pos.distance_squared(target) <= 16.0)
                            {
                                // Chop the trunk column so the tree is gone.
                                for z in tree.z..=(tree.z + 8) {
                                    let pos = Vec3::new(tree.x, tree.y, z);
                                    if terrain
                                        .get(pos)
                                        .is_ok_and(|block| block.kind() == BlockKind::Wood)
                                    {
                                        block_change.set(pos, Block::empty());
                                    }
                                }
                                kingdoms.worker_finish_work(villager_uid, day);
                                continue;
                            }
                            target
                        },
                        _ => {
                            let target =
                                runtime.workplace.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0);
                            if villager_pos
                                .is_some_and(|pos| pos.distance_squared(target) <= 16.0)
                            {
                                kingdoms.worker_finish_work(villager_uid, day);
                                continue;
                            }
                            target
                        },
                    },
                    WorkerPhase::Hauling => {
                        let target =
                            runtime.stockpile.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0);
                        if villager_pos.is_some_and(|pos| pos.distance_squared(target) <= 16.0) {
                            if kingdoms.worker_deposit(villager_uid, day) > 0 {
                                worker_deposited = true;
                            }
                            continue;
                        }
                        target
                    },
                    WorkerPhase::Done => {
                        runtime.stockpile.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0)
                    },
                }
            } else {
                let Some((_job, target)) = kingdoms.villager_job_target(villager_uid) else {
                    continue;
                };
                target
            };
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
        if worker_deposited {
            broadcast_kingdom_views(&kingdoms, &players, &clients);
        }

        // Walk caravans to the partner capital and pay out on arrival.
        let caravan_targets: HashMap<common::uuid::Uuid, Vec3<i32>> = kingdoms
            .active_caravans()
            .iter()
            .map(|caravan| (caravan.id, caravan.to))
            .collect();
        for (caravan_uid, caravan_id) in kingdoms.tracked_caravans() {
            let Some(entity) = entity_by_uid.get(&caravan_uid).copied() else {
                kingdoms.abandon_caravan(caravan_id);
                continue;
            };
            if healths
                .get(entity)
                .is_some_and(|health| health.is_dead || health.current() <= 0.0)
            {
                kingdoms.abandon_caravan(caravan_id);
                continue;
            }
            let Some(to) = caravan_targets.get(&caravan_id).copied() else {
                kingdoms.abandon_caravan(caravan_id);
                continue;
            };
            let target = to.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0);
            let arrived = positions
                .get(entity)
                .is_some_and(|pos| pos.0.distance_squared(target) <= 16.0);
            if arrived {
                if let Some(arrival) = kingdoms.complete_caravan_arrival(caravan_id, day) {
                    if let Some(uid) = arrival.entity_uid
                        && let Some(arrival_entity) = entity_by_uid.get(&uid).copied()
                    {
                        let _ = entities.delete(arrival_entity);
                    }
                    send_war_notices(&mut kingdoms, &players, &clients);
                    broadcast_kingdom_views(&kingdoms, &players, &clients);
                }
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
