//! Server tick for ocean boats and the three ocean bosses.
//!
//! Boats: seats, oars, sail, rough-water hull damage, sinking and dock repair.
//! Bosses: Kraken wraps boats and damages hull and crew, Leviathan dives and
//! surfaces, Megalodon circles, bites and calls reef sharks when blood is in
//! the water.

use common::{
    comp::{self, Body, HealthChange, Player},
    event::{CreateNpcEvent, EventBus},
    mounting::VolumeRiders,
    ocean::{self, BoatHull, BoatInput},
    ocean_depths,
    ocean_round5,
    ocean_weather::{self, SeaWeather},
    weather::{WeatherGrid, WeatherKind},
    ocean_bosses::{
        self, BossEffectKind, BossEvent, GuardianState, KrakenState, LeviathanState,
        MegalodonState, SpawnContext,
    },
    outcome::Outcome,
    resources::ProgramTime,
    terrain::{BlockKind, TerrainGrid},
    uid::Uid,
    vol::ReadVol,
};
use common_ecs::{Job, Origin, Phase, System};
use rand::RngExt;
use specs::WriteExpect;
use specs::{Entities, Join, Read, ReadExpect, ReadStorage, WriteStorage};
use std::sync::Arc;
use vek::Vec3;
use world::World;

use super::ocean::OceanState;

/// Runtime ocean boss fight state kept per boss entity. Not saved.
pub enum OceanBossRuntime {
    Kraken(KrakenState),
    Leviathan(LeviathanState),
    Megalodon(MegalodonState),
    SanctumGuardian(GuardianState),
}

impl OceanBossRuntime {
    fn new(id: &str) -> Option<Self> {
        match id {
            "kraken" => Some(Self::Kraken(KrakenState::new())),
            "leviathan" => Some(Self::Leviathan(LeviathanState::new())),
            "megalodon" => Some(Self::Megalodon(MegalodonState::new())),
            "sanctum_guardian" => Some(Self::SanctumGuardian(GuardianState::new())),
            _ => None,
        }
    }
}

fn sound_path(boss_id: &str, kind: &str) -> String {
    let file = match (boss_id, kind) {
        ("kraken", "roar") => "kraken_roar",
        ("kraken", "splash") => "kraken_splash",
        ("kraken", "death") => "kraken_death",
        ("leviathan", "roar") => "leviathan_call",
        ("leviathan", "splash") => "leviathan_wake",
        ("leviathan", "death") => "leviathan_death",
        ("megalodon", "roar") => "megalodon_roar",
        ("megalodon", "splash") => "megalodon_bite",
        ("megalodon", "death") => "megalodon_death",
        ("sanctum_guardian", "roar") => "sanctum_guardian_call",
        ("sanctum_guardian", "splash") => "sanctum_guardian_slam",
        ("sanctum_guardian", "death") => "sanctum_guardian_death",
        _ => "kraken_roar",
    };
    format!("voxygen.audio.sfx.ocean_bosses.{file}")
}

fn emit_sfx(outcomes: &Read<EventBus<Outcome>>, pos: Vec3<f32>, sound: String) {
    outcomes.emit_now(Outcome::OceanBossSfx { pos, sound });
}

fn damage_health(
    health: &mut comp::Health,
    amount: f32,
    now: f64,
) {
    if amount <= 0.0 {
        return;
    }
    health.change_by(HealthChange {
        amount: -amount,
        by: None,
        cause: None,
        time: common::resources::Time(now),
        precise: false,
        instance: 0,
    });
}

/// Boat movement, hull damage, sinking and dock repair.
#[derive(Default)]
pub struct BoatSys;

impl<'a> System<'a> for BoatSys {
    type SystemData = (
        WriteExpect<'a, OceanState>,
        Entities<'a>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, comp::Body>,
        ReadStorage<'a, comp::Pos>,
        ReadStorage<'a, comp::Ori>,
        ReadStorage<'a, comp::Controller>,
        ReadStorage<'a, VolumeRiders>,
        WriteStorage<'a, comp::Vel>,
        WriteStorage<'a, comp::Health>,
        ReadExpect<'a, TerrainGrid>,
        ReadExpect<'a, ProgramTime>,
        ReadExpect<'a, WeatherGrid>,
    );

    const NAME: &'static str = "ocean_boats";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            mut state,
            entities,
            uids,
            bodies,
            positions,
            oris,
            controllers,
            riders,
            mut velocities,
            mut healths,
            terrain,
            time,
            weather_grid,
        ): Self::SystemData,
    ) {
        let now = time.0;
        let dt = state
            .last_boat_time
            .map_or(0.0, |last| (now - last).clamp(0.0, 0.25) as f32);
        state.last_boat_time = Some(now);
        if dt <= 0.0 {
            return;
        }
        let state = &mut *state;
        for (entity, uid, body, pos) in (&entities, &uids, &bodies, &positions).join() {
            let Body::Ship(ship_body) = body else {
                continue;
            };
            let ship_pos = pos.0;
            let block_pos = ship_pos.map(|e| e.floor() as i32);
            let depth = ocean_water_depth(&terrain, block_pos);
            let salt = ocean::water_at(&terrain, block_pos)
                .is_some_and(|(_, salinity)| salinity == ocean::Salinity::Salt);
            let current = ocean::current_at(ship_pos, now as f32);
            let rough = if salt && depth > 0.0 {
                (current.magnitude() / 2.0 + depth / 90.0).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let near_dock = near_dock(&terrain, block_pos);
            let crewed = riders
                .get(entity)
                .is_some_and(|riders| riders.iter_riders().next().is_some());
            let (throttle, rudder) = controllers
                .get(entity)
                .map(|c| (c.inputs.move_dir.y, -c.inputs.move_dir.x))
                .unwrap_or((0.0, 0.0));
            let input = BoatInput {
                throttle,
                rudder,
                crewed,
                oars: true,
                sail: matches!(ship_body, common::comp::body::ship::Body::SailBoat),
            };
            let look = oris.get(entity).map(|ori| ori.look_vec()).unwrap_or(Vec3::unit_y());
            let flat = vek::Vec2::new(look.x, look.y);
            let len = flat.magnitude();
            let forward = if len > 0.001 { flat / len } else { vek::Vec2::new(0.0, 1.0) };
            let forward3 = Vec3::new(forward.x, forward.y, 0.0);
            let hull = state
                .boats
                .entry(*uid)
                .or_insert_with(|| BoatHull::for_ship(*ship_body));
            let weather = weather_grid.get_interpolated(ship_pos.xy());
            let sea_w = match weather.get_kind() {
                WeatherKind::Storm => SeaWeather::Storm,
                WeatherKind::Rain => SeaWeather::Rain,
                WeatherKind::Cloudy => SeaWeather::Fog,
                WeatherKind::Clear => SeaWeather::Clear,
            };
            let intensity = (weather.rain.max(weather.wind.magnitude() / 28.0)).clamp(0.2, 1.0);
            let step = ocean::step_boat(hull, input, current, forward3, rough, near_dock, dt);
            let weather_damage = ocean_weather::apply_weather_to_boat(hull, sea_w, intensity, dt);
            let mut rogue_push = Vec3::zero();
            let mut rogue_damage = 0.0;
            if let Some(wave) = ocean_round5::rogue_wave_at(ship_pos.xy(), now as f32, sea_w, intensity)
                && let (push, dmg) = ocean_round5::rogue_wave_hit(&wave, ship_pos)
                && dmg > 0.0
            {
                rogue_push = push;
                rogue_damage = dmg * 0.02;
                if matches!(ship_body, common::comp::body::ship::Body::Skiff)
                    && wave.swamp_small_boat
                {
                    // A rogue wave can swamp a rowboat: massive hull damage and flooding.
                    hull.damage(hull.max_hull * 0.55);
                    rogue_damage += hull.max_hull * 0.08;
                }
            }
            let wp_drag = ocean_depths::whirlpool_drag(ship_pos, now as f32);
            let hull_speed = velocities.get(entity).map(|v| v.0.xy().magnitude()).unwrap_or(0.0);
            let reef = terrain
                .get(block_pos - Vec3::new(0, 0, 1))
                .ok()
                .and_then(|b| ocean::mining_rule_for_block(*b))
                .is_some();
            let mut section_damage = 0.0;
            if reef && hull_speed > 2.5 {
                let dmg = ocean_depths::reef_collision_damage(hull_speed);
                hull.damage(dmg);
                section_damage += dmg;
            }
            if let Some(vel) = velocities.get_mut(entity) {
                if step.accel != 0.0 {
                    vel.0 += forward3 * step.accel * dt;
                }
                vel.0 += wp_drag * dt * 1.5;
                vel.0 += rogue_push * dt * 3.0;
                if let Some((dir, strength)) = ocean_depths::siren_lure(ship_pos, now as f32) {
                    vel.0 += ocean_depths::apply_siren_lure(dir, strength, false, dt);
                }
                if reef && hull_speed > 2.5 {
                    vel.0.x *= 0.2;
                    vel.0.y *= 0.2;
                }
            }
            let _ = step.turn;
            let hull_damage = step.hull_damage + weather_damage + section_damage + rogue_damage;
            if hull_damage > 0.0
                && let Some(mut health) = healths.get_mut(entity)
            {
                damage_health(&mut health, hull_damage, now);
            }
            if hull.is_sunk()
                && let Some(mut health) = healths.get_mut(entity)
            {
                // A sunk boat takes heavy damage until destroyed or towed to a dock.
                damage_health(&mut health, hull.max_hull * 0.05, now);
            }
        }
    }
}

fn ocean_water_depth(terrain: &TerrainGrid, block_pos: Vec3<i32>) -> f32 {
    let mut depth = 0.0;
    for dz in 0..=64 {
        let sample = block_pos + Vec3::unit_z() * dz;
        match terrain.get(sample).ok().map(|block| block.kind()) {
            Some(BlockKind::Water) => depth += 1.0,
            _ => break,
        }
    }
    depth
}

fn near_dock(terrain: &TerrainGrid, block_pos: Vec3<i32>) -> bool {
    let r = ocean::DOCK_REPAIR_RANGE as i32;
    for dz in -2..=3 {
        for dy in -r..=r {
            for dx in -r..=r {
                let sample = block_pos + Vec3::new(dx, dy, dz);
                let Ok(block) = terrain.get(sample) else {
                    continue;
                };
                if block.kind() == BlockKind::Wood
                    || block.get_sprite().is_some_and(|sprite| {
                        format!("{sprite:?}").to_lowercase().contains("dock")
                    })
                {
                    return true;
                }
            }
        }
    }
    false
}

/// Ocean boss combat tick and dynamic spawning.
#[derive(Default)]
pub struct BossSys;

impl<'a> System<'a> for BossSys {
    type SystemData = (
        WriteExpect<'a, OceanState>,
        Entities<'a>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, comp::Body>,
        ReadStorage<'a, comp::Pos>,
        ReadStorage<'a, comp::Stats>,
        ReadStorage<'a, comp::Player>,
        WriteStorage<'a, comp::Health>,
        ReadExpect<'a, TerrainGrid>,
        ReadExpect<'a, ProgramTime>,
        Read<'a, EventBus<Outcome>>,
        Read<'a, EventBus<CreateNpcEvent>>,
        ReadExpect<'a, Arc<World>>,
    );

    const NAME: &'static str = "ocean_bosses";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            mut state,
            entities,
            uids,
            bodies,
            positions,
            stats,
            players,
            mut healths,
            terrain,
            time,
            outcomes,
            npc_bus,
            world,
        ): Self::SystemData,
    ) {
        let now = time.0;
        let dt = state
            .last_boss_time
            .map_or(0.0, |last| (now - last).clamp(0.0, 0.25) as f32);
        state.last_boss_time = Some(now);
        if dt <= 0.0 {
            return;
        }
        let carved_mouths: Vec<Vec3<f32>> = state
            .carved_caves
            .values()
            .map(|plan| plan.underwater_entrance.map(|v| v as f32))
            .collect();
        let state = &mut *state;
        let player_positions: Vec<Vec3<f32>> = (&positions, &players)
            .join()
            .map(|(pos, _)| pos.0)
            .collect();
        let boat_positions: Vec<Vec3<f32>> = (&positions, &bodies)
            .join()
            .filter_map(|(pos, body)| matches!(body, Body::Ship(_)).then_some(pos.0))
            .collect();

        for (entity, uid, pos, stats) in (&entities, &uids, &positions, &stats).join() {
            let Some(id) = stats
                .overworld_art
                .as_deref()
                .filter(|id| ocean_bosses::is_ocean_boss(id))
                .map(|id| id.to_owned())
            else {
                continue;
            };
            let boss_pos = pos.0;
            let runtime = state
                .bosses
                .entry(*uid)
                .or_insert_with(|| OceanBossRuntime::new(&id).expect("known ocean boss"));
            let events = match runtime {
                OceanBossRuntime::Kraken(kraken) => {
                    let boat = boat_positions
                        .iter()
                        .copied()
                        .filter(|pos| pos.distance(boss_pos) <= 40.0)
                        .min_by(|a, b| {
                            a.distance(boss_pos)
                                .partial_cmp(&b.distance(boss_pos))
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                        .unwrap_or(boss_pos);
                    if !kraken.is_wrapped() && player_positions.iter().any(|p| p.distance(boss_pos) <= 10.0) {
                        // Crew members close to the beak keep cutting tentacles.
                        kraken.cut_tentacle(16.0 * dt);
                    }
                    kraken.tick(
                        dt,
                        boss_pos,
                        boat,
                        &sound_path("kraken", "splash"),
                    )
                },
                OceanBossRuntime::Leviathan(leviathan) => {
                    let can_surface = can_surface(&terrain, boss_pos);
                    leviathan.tick(
                        dt,
                        boss_pos,
                        can_surface,
                        &sound_path("leviathan", "splash"),
                        &sound_path("leviathan", "splash"),
                    )
                },
                OceanBossRuntime::Megalodon(megalodon) => {
                    let target = player_positions
                        .iter()
                        .copied()
                        .chain(boat_positions.iter().copied())
                        .filter(|pos| pos.distance(boss_pos) <= 48.0)
                        .min_by(|a, b| {
                            a.distance(boss_pos)
                                .partial_cmp(&b.distance(boss_pos))
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                        .unwrap_or(boss_pos);
                    megalodon.tick(dt, boss_pos, target, &sound_path("megalodon", "splash"))
                },
                OceanBossRuntime::SanctumGuardian(guardian) => {
                    guardian.tick(dt, boss_pos, &sound_path("sanctum_guardian", "splash"))
                },
            };
            // Apply player/boat damage from the events. The helper only needs
            // the entity uid to reach a player's health component.
            for event in events {
                match event {
                    BossEvent::Sound(sound) => emit_sfx(&outcomes, boss_pos, sound),
                    BossEvent::DamagePlayer { amount, radius } => {
                        for (p_entity, p_uid, p_pos) in (&entities, &uids, &positions).join() {
                            let _ = p_uid;
                            if p_pos.0.distance(boss_pos) <= radius
                                && let Some(mut health) = healths.get_mut(p_entity)
                            {
                                damage_health(&mut health, amount, now);
                            }
                        }
                    },
                    BossEvent::DamageBoat { amount, radius } => {
                        for (b_uid, b_pos, b_body) in (&uids, &positions, &bodies).join() {
                            if let Body::Ship(ship_body) = b_body
                                && b_pos.0.distance(boss_pos) <= radius
                            {
                                let hull = state
                                    .boats
                                    .entry(*b_uid)
                                    .or_insert_with(|| BoatHull::for_ship(*ship_body));
                                hull.damage(amount);
                            }
                        }
                    },
                    BossEvent::AttractedShark => {
                        let Some(mob) = ocean::all_mobs().iter().find(|mob| mob.id.contains("shark")) else {
                            continue;
                        };
                        let mut rng = rand::rng();
                        let offset = Vec3::new(rng.random_range(-6.0..6.0), rng.random_range(-6.0..6.0), 0.0);
                        let info = common::generation::EntityInfo::at(boss_pos + offset)
                            .with_asset_expect(&mob.entity, &mut rng, None)
                            .with_scale(mob.scale);
                        if let crate::sys::terrain::SpawnEntityData::Npc(data) =
                            crate::sys::terrain::SpawnEntityData::from_entity_info(info)
                        {
                            let (npc, pos) = data.to_npc_builder();
                            npc_bus.emit_now(CreateNpcEvent {
                                pos,
                                ori: comp::Ori::default(),
                                npc,
                            });
                        }
                    },
                    BossEvent::Effect(effect) => {
                        if let Some(sound) = effect.sound {
                            emit_sfx(&outcomes, boss_pos, sound);
                        }
                    },
                    _ => {},
                }
            }
        }

        // Dynamic spawn rules: Kraken near boats in open salt sea, Megalodon in
        // shallow reefs/bays when blood is in the water, Leviathan in flooded
        // caves and deep drowned places.
        state.boss_spawn_timer -= dt;
        if state.boss_spawn_timer <= 0.0 {
            state.boss_spawn_timer = 3.0;
            let existing: Vec<(String, Vec3<f32>)> = (&positions, &stats)
                .join()
                .filter_map(|(pos, stats)| {
                    stats
                        .overworld_art
                        .as_deref()
                        .filter(|id| ocean_bosses::is_ocean_boss(id))
                        .map(|id| (id.to_owned(), pos.0))
                })
                .collect();
            let candidates: Vec<Vec3<f32>> = player_positions
                .iter()
                .copied()
                .chain(boat_positions.iter().copied())
                .collect();
            for pos in candidates {
                let block_pos = pos.map(|e| e.floor() as i32);
                let depth = ocean_water_depth(&terrain, block_pos);
                let salt = ocean::water_at(&terrain, block_pos)
                    .is_some_and(|(_, salinity)| salinity == ocean::Salinity::Salt);
                let boat_near = boat_positions
                    .iter()
                    .any(|boat| boat.distance(pos) <= 28.0);
                let sunken_city = world.ocean_cities().iter().any(|city| {
                    city.city_id == "abyssal_city"
                        && vek::Vec2::new(city.wpos.x as f32, city.wpos.y as f32)
                            .distance(pos.xy())
                            < 180.0
                });
                let flooded_cave = carved_mouths
                    .iter()
                    .any(|m| m.xy().distance(pos.xy()) < 120.0);
                let ctx = SpawnContext {
                    salt_water: salt,
                    water_depth: depth,
                    flooded_cave,
                    sunken_city,
                    reef_or_bay: (3.0..=20.0).contains(&depth),
                    boat_near,
                    blood: 0.3,
                    sanctum_open: state.vaults.values().any(|v| v.open),
                };
                let mut rng = rand::rng();
                let Some(boss) = ocean_bosses::pick_spawn(&ctx, rng.random()) else {
                    continue;
                };
                if existing
                    .iter()
                    .any(|(id, other)| id == &boss.id && other.distance(pos) <= 64.0)
                {
                    continue;
                }
                let spawn_pos = pos + Vec3::new(0.0, 0.0, -2.0);
                let info = common::generation::EntityInfo::at(spawn_pos)
                    .with_asset_expect(&boss.entity, &mut rng, None)
                    .with_scale(boss.scale);
                if let crate::sys::terrain::SpawnEntityData::Npc(data) =
                    crate::sys::terrain::SpawnEntityData::from_entity_info(info)
                {
                    let (npc, pos) = data.to_npc_builder();
                    npc_bus.emit_now(CreateNpcEvent {
                        pos,
                        ori: comp::Ori::default(),
                        npc,
                    });
                    emit_sfx(&outcomes, spawn_pos, boss.roar_sound.clone());
                }
                break;
            }
        }
    }
}

fn can_surface(terrain: &TerrainGrid, pos: Vec3<f32>) -> bool {
    let block_pos = pos.map(|e| e.floor() as i32);
    for dz in 1..=24 {
        let sample = block_pos + Vec3::unit_z() * dz;
        match terrain.get(sample).ok().map(|block| block.kind()) {
            Some(BlockKind::Air) => return true,
            Some(BlockKind::Water) => continue,
            Some(_) => return false,
            None => return false,
        }
    }
    false
}
