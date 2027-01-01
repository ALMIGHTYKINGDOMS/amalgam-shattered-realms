//! Live server rules for the mythic beasts: fire weakness, troll
//! regeneration, troll rock throws, titan territory, breath attacks and hit
//! spells. The pure rules live in `common::mythic_beasts`; the adapters live in
//! `crate::mythic_beasts`.

use common::{
    combat::{DamageContributor, DamageSource},
    comp::{
        Agent, Alignment, Body, Buffs, Health, HealthChange, Mass, Player, Pos, Stats,
        agent::Target,
        buff::{Buff, BuffData, BuffKind, BuffSource, DestInfo},
    },
    event::{EmitExt, EventBus, HealthChangeEvent, ShootEvent},
    event_emitters,
    outcome::Outcome,
    mythic_beasts::{
        BreathDef, DamageElement, MythicBeastDef, TROLL_FIRE_REGEN_BLOCK_SECS,
        TROLL_ROCK_COOLDOWN_SECS, titan_is_hostile,
    },
    resources::{Secs, Time},
    uid::Uid,
    util::Dir,
};
use common_ecs::{Job, Origin, Phase, System};
use hashbrown::{HashMap, HashSet};
use specs::{Entities, Entity as EcsEntity, Join, Read, ReadStorage, Write, WriteStorage};
use vek::Vec3;

use crate::mythic_beasts::{
    beast_for_stats, breath_affects, fire_weakness_correction, regeneration_heal,
    rock_object_body, rock_projectile, rock_throw_dir,
};

#[derive(Default)]
pub struct MythicRuntime {
    last_tick: Option<f64>,
    last_rock: HashMap<Uid, f64>,
    last_breath: HashMap<Uid, f64>,
    processed_hits: HashSet<(Uid, u64)>,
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
        ReadStorage<'a, Mass>,
        WriteStorage<'a, Agent>,
        WriteStorage<'a, Alignment>,
        WriteStorage<'a, Buffs>,
        Write<'a, MythicRuntime>,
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
            masses,
            mut agents,
            mut alignments,
            mut buffs_storage,
            mut runtime,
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
        if beasts.is_empty() {
            return;
        }
        let player_targets: Vec<(EcsEntity, Uid, Vec3<f32>)> =
            (&entities, &uids, &positions, &players)
                .join()
                .map(|(entity, uid, pos, _)| (entity, *uid, pos.0))
                .collect();
        if player_targets.is_empty() {
            return;
        }

        for (entity, uid, def, pos) in &beasts {
            let Some(health) = healths.get(*entity) else {
                continue;
            };
            if health.current() <= 0.0 {
                continue;
            }
            let burning = buffs_storage
                .get(*entity)
                .is_some_and(|buffs| buffs.contains(BuffKind::Burning));

            // Fire weakness and resistance on fresh hits.
            let change = health.last_change;
            if change.amount < -0.1
                && now - change.time.0 <= 0.6
                && runtime.processed_hits.insert((*uid, change.instance))
            {
                let base = -change.amount;
                let correction = fire_weakness_correction(
                    def,
                    base,
                    change.cause.as_ref(),
                    burning,
                );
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
        let _ = TROLL_FIRE_REGEN_BLOCK_SECS;
    }
}
