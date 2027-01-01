//! Live server rules for the mythic beasts: fire weakness, troll
//! regeneration, troll rock throws, titan territory, breath attacks and hit
//! spells. The pure rules live in `common::mythic_beasts`; the adapters live in
//! `crate::mythic_beasts`.

use common::{
    combat::{DamageContributor, DamageSource},
    comp::{
        Agent, Alignment, Body, Buffs, ChatType, Content, Health, HealthChange, Inventory,
        MapMarker, MapMarkerChange, MapMarkerUpdate, Mass, Player, Pos, SkillSet, Stats, Vel,
        agent::Target,
        buff::{Buff, BuffData, BuffKind, BuffSource, DestInfo},
    },
    event::{EmitExt, EventBus, HealthChangeEvent, ShootEvent},
    event_emitters,
    outcome::{BossEventKind, Outcome},
    mythic_beasts::{
        AttackAction, AttackStep, BreathDef, DamageElement, MythicBeastDef, SECRET_BOSSES,
        SecretBossDef, TROLL_FIRE_REGEN_BLOCK_SECS, TROLL_ROCK_COOLDOWN_SECS, attack_cycle_secs,
        attack_step_at, combat_pattern, griffin_circling_velocity, phase_for_health,
        secret_arena_index, secret_arena_open, secret_boss_for_art, titan_is_hostile,
        weakness_damage_multiplier,
    },
    mythic_round7::trophy_buff_for,
    resources::{Secs, Time},
    uid::Uid,
    util::Dir,
};
use common_ecs::{Job, Origin, Phase, System};
use common_net::msg::ServerGeneral;
use hashbrown::{HashMap, HashSet};
use specs::{
    Entities, Entity as EcsEntity, Join, Read, ReadExpect, ReadStorage, Write, WriteStorage,
};
use std::sync::Arc;
use vek::{Vec2, Vec3};

use crate::{
    client::Client,
    hunt::HuntRuntime,
    mob_runtime::player_level_from_skills,
    mythic_beasts::{
        beast_for_stats, breath_affects, fire_weakness_correction, inventory_has_item,
        regeneration_heal, rock_object_body, rock_projectile, rock_throw_dir,
    },
};

fn secret_arena_marker(world: &world::World, def: &SecretBossDef) -> Option<Vec2<i32>> {
    let wanted = SECRET_BOSSES.iter().position(|d| d.id == def.id)?;
    world
        .civs()
        .sites()
        .filter(|site| site.kind == world::site::SiteKind::SecretArena)
        .find(|site| secret_arena_index(site.center) == wanted)
        .map(|site| site.center)
}

#[derive(Default)]
pub struct MythicRuntime {
    last_tick: Option<f64>,
    last_rock: HashMap<Uid, f64>,
    last_breath: HashMap<Uid, f64>,
    processed_hits: HashSet<(Uid, u64)>,
    phase: HashMap<Uid, u8>,
    cycle_start: HashMap<Uid, f64>,
    strike_done: HashMap<Uid, f64>,
}

event_emitters! {
    struct Events[Emitters] {
        health: HealthChangeEvent,
        shoot: ShootEvent,
    }
}

#[derive(Default)]
pub struct Sys;

fn breath_buff(breath: BreathDef) -> Option<(BuffKind, f32)> {
    if breath.burns {
        Some((BuffKind::Burning, 4.0))
    } else {
        match breath.element {
            DamageElement::Frost => Some((BuffKind::Chilled, 4.0)),
            DamageElement::Poison => Some((BuffKind::Poisoned, 4.0)),
            DamageElement::Fire => Some((BuffKind::Burning, 4.0)),
            DamageElement::Physical => None,
        }
    }
}

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        Events<'a>,
        Read<'a, Time>,
        Read<'a, EventBus<Outcome>>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Stats>,
        ReadStorage<'a, Health>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Inventory>,
        ReadStorage<'a, Mass>,
        ReadStorage<'a, SkillSet>,
        ReadStorage<'a, Client>,
        ReadExpect<'a, Arc<world::World>>,
        WriteStorage<'a, Agent>,
        WriteStorage<'a, Alignment>,
        WriteStorage<'a, Buffs>,
        WriteStorage<'a, Vel>,
        WriteStorage<'a, MapMarker>,
        Write<'a, MythicRuntime>,
        Write<'a, HuntRuntime>,
    );

    const NAME: &'static str = "mythic_beasts";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            entities,
            events,
            time,
            outcome_bus,
            uids,
            positions,
            stats_storage,
            healths,
            players,
            inventories,
            masses,
            skill_sets,
            clients,
            world,
            mut agents,
            mut alignments,
            mut buffs_storage,
            mut velocities,
            mut map_markers,
            mut runtime,
            mut hunt_runtime,
        ): Self::SystemData,
    ) {
        let now = time.0;
        let dt = runtime
            .last_tick
            .map_or(0.0, |last| (now - last).clamp(0.0, 0.25) as f32);
        runtime.last_tick = Some(now);
        let mut emitters = events.get_emitters();

        let beasts: Vec<(EcsEntity, Uid, &'static MythicBeastDef, Vec3<f32>)> =
            (&entities, &uids, &positions, &stats_storage)
                .join()
                .filter_map(|(entity, uid, pos, stats)| {
                    beast_for_stats(stats).map(|def| (entity, *uid, def, pos.0))
                })
                .collect();
        let player_targets: Vec<(EcsEntity, Uid, Vec3<f32>)> =
            (&entities, &uids, &positions, &players)
                .join()
                .map(|(entity, uid, pos, _)| (entity, *uid, pos.0))
                .collect();
        if player_targets.is_empty() {
            return;
        }
        // Round 7 placeable trophies: a placed trophy grants a small real buff
        // inside its territory. Placing both titan trophies unlocks the
        // permanent Titanbound edge while it stays unlocked.
        for (player_entity, player_uid, player_pos) in &player_targets {
            let Some(state) = hunt_runtime.sessions.get(player_uid) else {
                continue;
            };
            let trophy_buff = trophy_buff_for(&state.placed_trophies, *player_pos);
            let titan_unlocked = state.titan_unlocked;
            let Some(mut target_buffs) = buffs_storage.get_mut(*player_entity) else {
                continue;
            };
            if let Some(buff) = trophy_buff {
                if !target_buffs.contains(BuffKind::Reckless) {
                    let b = Buff::new(
                        BuffKind::Reckless,
                        BuffData::new((buff.damage_mult - 1.0).max(0.01), Some(Secs(4.0))),
                        Vec::new(),
                        BuffSource::Character { by: *player_uid, tool_kind: None },
                        Time(now),
                        DestInfo {
                            stats: stats_storage.get(*player_entity),
                            mass: masses.get(*player_entity),
                        },
                        None,
                        Some(*player_uid),
                    );
                    target_buffs.insert(b, Time(now));
                }
                if !target_buffs.contains(BuffKind::ProtectingWard) {
                    let b = Buff::new(
                        BuffKind::ProtectingWard,
                        BuffData::new((buff.armour_bonus * 0.05).max(0.02), Some(Secs(4.0))),
                        Vec::new(),
                        BuffSource::Character { by: *player_uid, tool_kind: None },
                        Time(now),
                        DestInfo {
                            stats: stats_storage.get(*player_entity),
                            mass: masses.get(*player_entity),
                        },
                        None,
                        Some(*player_uid),
                    );
                    target_buffs.insert(b, Time(now));
                }
            }
            if titan_unlocked && !target_buffs.contains(BuffKind::Reckless) {
                let b = Buff::new(
                    BuffKind::Reckless,
                    BuffData::new(0.05, Some(Secs(4.0))),
                    Vec::new(),
                    BuffSource::Character { by: *player_uid, tool_kind: None },
                    Time(now),
                    DestInfo {
                        stats: stats_storage.get(*player_entity),
                        mass: masses.get(*player_entity),
                    },
                    None,
                    Some(*player_uid),
                );
                target_buffs.insert(b, Time(now));
            }
        }
        if beasts.is_empty() {
            return;
        }

        for (entity, uid, def, pos) in &beasts {
            let Some(health) = healths.get(*entity) else {
                continue;
            };
            if health.current() <= 0.0 {
                hunt_runtime.record_carcass(*uid, def.id, *pos);
                continue;
            }
            let burning = buffs_storage
                .get(*entity)
                .is_some_and(|buffs| buffs.contains(BuffKind::Burning));

            let pattern = combat_pattern(def.id);
            let health_fraction = health.current() / health.maximum().max(1.0);
            let phase_def = pattern.map(|p| phase_for_health(p, health_fraction));
            runtime.cycle_start.entry(*uid).or_insert(now);
            if let Some(pd) = phase_def {
                let previous_phase = runtime.phase.insert(*uid, pd.phase);
                if previous_phase.is_some_and(|previous| previous != pd.phase) {
                    runtime.cycle_start.insert(*uid, now);
                    runtime.strike_done.remove(uid);
                    outcome_bus.emit_now(Outcome::BossEvent {
                        pos: *pos,
                        kind: BossEventKind::PhaseChange {
                            name: def.name.to_owned(),
                            phase: u32::from(pd.phase),
                        },
                    });
                    if let Some(stats) = stats_storage.get(*entity) {
                        outcome_bus.emit_now(Outcome::Utterance {
                            pos: *pos,
                            body: stats.original_body,
                            kind: common::comp::UtteranceKind::Angry,
                            art: stats
                                .overworld_art
                                .clone()
                                .or_else(|| Some(def.id.to_owned())),
                        });
                    }
                }
            }

            // Secret bosses stay passive unless a player with the clue comes
            // near. A carried clue sets the map marker to the matching arena,
            // and entering the arena wakes the boss into phase 1.
            if let Some(secret) = stats_storage
                .get(*entity)
                .and_then(|stats| stats.overworld_art.as_deref())
                .and_then(secret_boss_for_art)
            {
                let nearest_player = player_targets.iter().min_by(|(_, _, a), (_, _, b)| {
                    pos.distance_squared(*a).total_cmp(&pos.distance_squared(*b))
                });
                let Some((player_entity, player_uid, player_pos)) = nearest_player else {
                    continue;
                };
                let has_clue = inventories
                    .get(*player_entity)
                    .is_some_and(|inv| inventory_has_item(inv, secret.clue_item));
                let player_level = skill_sets
                    .get(*player_entity)
                    .map_or(1, player_level_from_skills);
                if !secret_arena_open(secret, has_clue, player_level) {
                    if let Some(mut alignment) = alignments.get_mut(*entity) {
                        *alignment = Alignment::Wild;
                    }
                    if let Some(agent) = agents.get_mut(*entity) {
                        agent.target = None;
                    }
                    continue;
                }
                // Set the arena marker once when the clue is first carried.
                if !hunt_runtime.marker_sent.contains(player_uid)
                    && let Some(marker) = secret_arena_marker(&world, secret)
                {
                    hunt_runtime.marker_sent.insert(*player_uid);
                    let _ = map_markers.insert(*player_entity, MapMarker(marker));
                    if let Some(client) = clients.get(*player_entity) {
                        let _ = client.send_fallible(ServerGeneral::MapMarker(
                            MapMarkerUpdate::Owned(MapMarkerChange::Update(marker)),
                        ));
                        let _ = client.send_fallible(ServerGeneral::server_msg(
                            ChatType::CommandInfo,
                            Content::Plain(format!(
                                "{} points to {} arena at ({}, {}).",
                                match secret.clue_kind {
                                    common::mythic_beasts::ClueKind::MapFragment => "The Ashen Map Fragment",
                                    common::mythic_beasts::ClueKind::Book => "The Book of Falling Stars",
                                },
                                secret.name,
                                marker.x,
                                marker.y
                            )),
                        ));
                    }
                }
                let already_awake = hunt_runtime.secret_awake.contains(uid);
                let near_arena = pos.distance(*player_pos) <= 70.0;
                if already_awake || near_arena {
                    if let Some(mut alignment) = alignments.get_mut(*entity) {
                        *alignment = Alignment::Enemy;
                    }
                    let awake_now = hunt_runtime.secret_awake.insert(*uid);
                    if let Some(agent) = agents.get_mut(*entity) {
                        agent.target = Some(Target::new(
                            *player_entity,
                            true,
                            now,
                            true,
                            Some(*player_pos),
                        ));
                        agent.awareness.set_maximally_aware();
                    }
                    if awake_now {
                        runtime.phase.remove(uid);
                        runtime.cycle_start.insert(*uid, now);
                        if let Some(client) = clients.get(*player_entity) {
                            let _ = client.send_fallible(ServerGeneral::server_msg(
                                ChatType::CommandInfo,
                                Content::Plain(format!(
                                    "The arena wakes! {} rises in the first of three phases.",
                                    secret.name
                                )),
                            ));
                        }
                        if let Some(stats) = stats_storage.get(*entity) {
                            outcome_bus.emit_now(Outcome::Utterance {
                                pos: *pos,
                                body: stats.original_body,
                                kind: common::comp::UtteranceKind::Angry,
                                art: stats.overworld_art.clone(),
                            });
                        }
                    }
                } else {
                    if let Some(mut alignment) = alignments.get_mut(*entity) {
                        *alignment = Alignment::Wild;
                    }
                    if let Some(agent) = agents.get_mut(*entity) {
                        agent.target = None;
                    }
                    continue;
                }
            }

            // Griffin air behaviour: circle the nearest player on the wing, then
            // dive straight at them when the dive-grab strike is due.
            if def.id == "griffin"
                && let Some((player_entity, _, player_pos)) = player_targets
                    .iter()
                    .min_by(|(_, _, a), (_, _, b)| {
                        pos.distance_squared(*a).total_cmp(&pos.distance_squared(*b))
                    })
                && pos.distance(*player_pos) <= 80.0
            {
                let start = runtime.cycle_start.get(uid).copied().unwrap_or(now);
                let diving = pattern.zip(phase_def).is_some_and(|(p, pd)| {
                    attack_step_at(pd, (now - start) as f32) == AttackStep::Strike
                        || attack_step_at(pd, (now - start) as f32) == AttackStep::Telegraph
                });
                if let Some(mut vel) = velocities.get_mut(*entity) {
                    vel.0 = griffin_circling_velocity(*pos, *player_pos, now as f32, diving);
                }
                if let Some(agent) = agents.get_mut(*entity) {
                    if agent.target.is_none() {
                        agent.target = Some(Target::new(
                            *player_entity,
                            true,
                            now,
                            true,
                            Some(*player_pos),
                        ));
                        agent.awareness.set_maximally_aware();
                    }
                }
            }

            // Fire weakness, resistance and weakness-window bonus on fresh hits.
            let change = health.last_change;
            if change.amount < -0.1
                && now - change.time.0 <= 0.6
                && runtime.processed_hits.insert((*uid, change.instance))
            {
                let base = -change.amount;
                if let Some(stats) = stats_storage.get(*entity) {
                    outcome_bus.emit_now(Outcome::Utterance {
                        pos: *pos,
                        body: stats.original_body,
                        kind: common::comp::UtteranceKind::Hurt,
                        art: stats
                            .overworld_art
                            .clone()
                            .or_else(|| Some(def.id.to_owned())),
                    });
                }
                let step_now = pattern.zip(phase_def).map(|(_, pd)| {
                    let start = runtime.cycle_start.get(uid).copied().unwrap_or(now);
                    attack_step_at(pd, (now - start) as f32)
                });
                let weakness_extra = step_now
                    .map(weakness_damage_multiplier)
                    .map(|mult| (base * (mult - 1.0)).max(0.0))
                    .unwrap_or(0.0);
                let correction = fire_weakness_correction(
                    def,
                    base,
                    change.cause.as_ref(),
                    burning,
                ) + weakness_extra;
                if correction.abs() > 0.01 {
                    EmitExt::<HealthChangeEvent>::emit(
                        &mut emitters,
                        HealthChangeEvent {
                            entity: *entity,
                            change: HealthChange {
                                amount: -correction,
                                by: change.by,
                                cause: Some(DamageSource::Other),
                                time: Time(now),
                                precise: false,
                                instance: rand::random(),
                            },
                        },
                    );
                }
            }

            // Regeneration (trolls regrow only while not burning).
            if def.regen_per_sec > 0.0 && dt > 0.0 && health.current() < health.maximum() {
                let heal = regeneration_heal(
                    def,
                    health.current(),
                    health.maximum(),
                    burning,
                    dt,
                );
                if heal > 0.001 {
                    EmitExt::<HealthChangeEvent>::emit(
                        &mut emitters,
                        HealthChangeEvent {
                            entity: *entity,
                            change: HealthChange {
                                amount: heal,
                                by: None,
                                cause: None,
                                time: Time(now),
                                precise: false,
                                instance: rand::random(),
                            },
                        },
                    );
                }
            }

            // Ancient titan: neutral outside its land, hostile inside it.
            if def.territory_radius > 0.0
                && let Some((player_entity, _, player_pos)) = player_targets
                    .iter()
                    .min_by(|(_, _, a), (_, _, b)| {
                        pos.distance_squared(*a).total_cmp(&pos.distance_squared(*b))
                    })
            {
                let hostile = titan_is_hostile(def, pos.distance(*player_pos));
                if let Some(mut alignment) = alignments.get_mut(*entity) {
                    let wanted = if hostile { Alignment::Enemy } else { Alignment::Wild };
                    if *alignment != wanted {
                        *alignment = wanted;
                    }
                }
                if let Some(agent) = agents.get_mut(*entity) {
                    if hostile {
                        agent.target = Some(Target::new(
                            *player_entity,
                            true,
                            now,
                            true,
                            Some(*player_pos),
                        ));
                        agent.awareness.set_maximally_aware();
                    } else if agent
                        .target
                        .as_ref()
                        .is_some_and(|target| {
                            player_targets.iter().any(|(e, _, _)| *e == target.target)
                        })
                    {
                        agent.target = None;
                    }
                }
            }

            // Special phase strike: dive and grab, regrow burst, rebirth,
            // wake and dive, and the titan ground slam with stagger window.
            if let Some(pd) = phase_def {
                let mut start = runtime.cycle_start.get(uid).copied().unwrap_or(now);
                if now - start >= f64::from(attack_cycle_secs(pd)) {
                    start = now;
                    runtime.cycle_start.insert(*uid, start);
                    runtime.strike_done.remove(uid);
                }
                let step = attack_step_at(pd, (now - start) as f32);
                let special = matches!(
                    pd.action,
                    AttackAction::GriffinDiveGrab
                        | AttackAction::HydraHeadRegrow
                        | AttackAction::PhoenixRebirth
                        | AttackAction::LeviathanWakeDive
                        | AttackAction::TitanGroundSlam
                        | AttackAction::AshenFlameNova
                        | AttackAction::StarfallJudgement
                );
                if special
                    && step == AttackStep::Strike
                    && runtime.strike_done.get(uid).copied() != Some(start)
                {
                    runtime.strike_done.insert(*uid, start);
                    let buff_kind = match pd.action {
                        AttackAction::HydraHeadRegrow => Some(BuffKind::Poisoned),
                        AttackAction::PhoenixRebirth => Some(BuffKind::Burning),
                        AttackAction::LeviathanWakeDive => Some(BuffKind::Chilled),
                        AttackAction::AshenFlameNova => Some(BuffKind::Burning),
                        AttackAction::StarfallJudgement => Some(BuffKind::Chilled),
                        _ => None,
                    };
                    for (player_entity, player_uid, player_pos) in &player_targets {
                        let dist = pos.distance(*player_pos);
                        let in_range = match pd.action {
                            AttackAction::GriffinDiveGrab => {
                                common::mythic_beasts::griffin_can_dive(dist) || dist <= pd.radius
                            },
                            _ => dist <= pd.radius,
                        };
                        if !in_range {
                            continue;
                        }
                        EmitExt::<HealthChangeEvent>::emit(
                            &mut emitters,
                            HealthChangeEvent {
                                entity: *player_entity,
                                change: HealthChange {
                                    amount: -pd.damage,
                                    by: Some(DamageContributor::Solo(*uid)),
                                    cause: Some(common::combat::AttackSource::Beam.into()),
                                    time: Time(now),
                                    precise: false,
                                    instance: rand::random(),
                                },
                            },
                        );
                        if let Some(kind) = buff_kind
                            && let Some(mut target_buffs) = buffs_storage.get_mut(*player_entity)
                        {
                            let buff = Buff::new(
                                kind,
                                BuffData::new(1.0, Some(Secs(4.0))),
                                Vec::new(),
                                BuffSource::Character {
                                    by: *uid,
                                    tool_kind: None,
                                },
                                Time(now),
                                DestInfo {
                                    stats: stats_storage.get(*player_entity),
                                    mass: masses.get(*player_entity),
                                },
                                None,
                                Some(*player_uid),
                            );
                            target_buffs.insert(buff, Time(now));
                        }
                        // Dive-grab: the griffin hauls the caught player toward it.
                        if pd.action == AttackAction::GriffinDiveGrab
                            && let Some(mut player_vel) = velocities.get_mut(*player_entity)
                        {
                            let pull = (*pos - *player_pos).try_normalized().unwrap_or(Vec3::zero());
                            player_vel.0 = pull * 16.0;
                        }
                        outcome_bus.emit_now(Outcome::HitFeedback {
                            pos: *player_pos,
                            target: *player_uid,
                            sound: if pd.action == AttackAction::GriffinDiveGrab {
                                "griffin_grab".to_owned()
                            } else {
                                "hit_fire".to_owned()
                            },
                            effect: None,
                        });
                    }
                }
            }

            // Rock throw for trolls (and any other rock-throwing beast).
            if def.throws_rocks {
                let ready = runtime.last_rock.get(uid).copied().unwrap_or(f64::NEG_INFINITY) <= now;
                if ready {
                    let nearest = player_targets.iter().min_by(|(_, _, a), (_, _, b)| {
                        pos.distance_squared(*a).total_cmp(&pos.distance_squared(*b))
                    });
                    if let Some((_, _, target_pos)) = nearest
                        && let Some(dir) = rock_throw_dir(def, *pos, *target_pos, 0.0)
                    {
                        runtime
                            .last_rock
                            .insert(*uid, now + f64::from(TROLL_ROCK_COOLDOWN_SECS));
                        let stats = stats_storage.get(*entity);
                        let (projectile, marker) = rock_projectile()
                            .create_projectile(Some(*uid), 1.0, None, stats);
                        EmitExt::<ShootEvent>::emit(
                            &mut emitters,
                            ShootEvent {
                                entity: Some(*entity),
                                source_vel: None,
                                pos: Pos(*pos + Vec3::new(0.0, 0.0, 1.2)),
                                dir,
                                body: Body::Object(rock_object_body()),
                                light: None,
                                projectile,
                                speed: 18.0,
                                object: None,
                                marker,
                            },
                        );
                    }
                }
            }

            // Breath attack for dragons, the hydra and the phoenix.
            if def.has_breath.is_some() {
                let ready =
                    runtime.last_breath.get(uid).copied().unwrap_or(f64::NEG_INFINITY) <= now;
                if ready {
                    let nearest = player_targets.iter().min_by(|(_, _, a), (_, _, b)| {
                        pos.distance_squared(*a).total_cmp(&pos.distance_squared(*b))
                    });
                    if let Some((_, _, target_pos)) = nearest {
                        let facing: Vec3<f32> = *target_pos - *pos;
                        if let Some(breath) = breath_affects(def, *pos, facing, *target_pos) {
                            runtime
                                .last_breath
                                .insert(*uid, now + f64::from(breath.cooldown_secs));
                            let buff = breath_buff(breath);
                            for (player_entity, player_uid, player_pos) in &player_targets {
                                if breath_affects(def, *pos, facing, *player_pos).is_none() {
                                    continue;
                                }
                                EmitExt::<HealthChangeEvent>::emit(
                                    &mut emitters,
                                    HealthChangeEvent {
                                        entity: *player_entity,
                                        change: HealthChange {
                                            amount: -breath.damage,
                                            by: Some(DamageContributor::Solo(*uid)),
                                            cause: Some(
                                                common::combat::AttackSource::Beam.into(),
                                            ),
                                            time: Time(now),
                                            precise: false,
                                            instance: rand::random(),
                                        },
                                    },
                                );
                                if let Some((kind, dur)) = buff
                                    && let Some(mut target_buffs) =
                                        buffs_storage.get_mut(*player_entity)
                                {
                                    let buff = Buff::new(
                                        kind,
                                        BuffData::new(1.0, Some(Secs(f64::from(dur)))),
                                        Vec::new(),
                                        BuffSource::Character {
                                            by: *uid,
                                            tool_kind: None,
                                        },
                                        Time(now),
                                        DestInfo {
                                            stats: stats_storage.get(*player_entity),
                                            mass: masses.get(*player_entity),
                                        },
                                        None,
                                        Some(*player_uid),
                                    );
                                    target_buffs.insert(buff, Time(now));
                                }
                                outcome_bus.emit_now(Outcome::HitFeedback {
                                    pos: *player_pos,
                                    target: *player_uid,
                                    sound: "hit_fire".to_owned(),
                                    effect: None,
                                });
                            }
                        }
                    }
                }
            }
            let _ = Dir::default();
        }

        if runtime.processed_hits.len() > 4096 {
            runtime.processed_hits.clear();
        }
        if runtime.last_rock.len() > 512 {
            runtime.last_rock.clear();
        }
        if runtime.last_breath.len() > 512 {
            runtime.last_breath.clear();
        }
        if runtime.phase.len() > 512 {
            runtime.phase.clear();
            runtime.cycle_start.clear();
            runtime.strike_done.clear();
        }
        let _ = TROLL_FIRE_REGEN_BLOCK_SECS;
    }
}
