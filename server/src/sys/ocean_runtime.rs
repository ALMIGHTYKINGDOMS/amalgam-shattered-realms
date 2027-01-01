//! Player-driven ocean runtime: fishing casts, net catches while sailing,
//! trench creature spawns, storm/tsunami weather, harbour tides and playable
//! city chest/vault use. Shared rules live in `common::ocean_*`.

use std::sync::Arc;

use common::{
    comp::{self, ChatType, Content, InventoryUpdateEvent, Item, Player},
    event::{CreateNpcEvent, EventBus},
    generation::EntityInfo,
    ocean::{self},
    ocean_depths,
    ocean_fishing::{self, Catch, CatchContext},
    ocean_round5,
    ocean_round6,
    ocean_round7,
    ocean_trench,
    ocean_weather::{self, SeaWeather, TsunamiFront},
    outcome::Outcome,
    resources::ProgramTime,
    terrain::{Block, BlockKind, TerrainGrid},
    uid::Uid,
    vol::ReadVol,
    weather::{WeatherGrid, WeatherKind},
};
use common_ecs::{Job, Origin, Phase, System};
use common_net::msg::ServerGeneral;
use common_state::BlockChange;
use rand::RngExt;
use specs::{
    Entities, Join, Read, ReadExpect, ReadStorage, WriteExpect, WriteStorage,
};
use vek::{Rgb, Vec2, Vec3};
use world::World;

use crate::{client::Client, sys::terrain::SpawnEntityData};

use super::ocean::{OceanState, TsunamiRuntime};

fn send(client: Option<&Client>, msg: String) {
    if let Some(client) = client {
        client.send_fallible(ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain(msg),
        ));
    }
}

fn sea_weather(weather: &common::weather::Weather) -> (SeaWeather, f32) {
    let kind = match weather.get_kind() {
        WeatherKind::Storm => SeaWeather::Storm,
        WeatherKind::Rain => SeaWeather::Rain,
        WeatherKind::Cloudy => SeaWeather::Fog,
        WeatherKind::Clear => SeaWeather::Clear,
    };
    let intensity = (weather.rain.max(weather.wind.magnitude() / 28.0)).clamp(0.2, 1.0);
    (kind, intensity)
}

fn give_item_and_message(
    entity: specs::Entity,
    item_id: &str,
    message: String,
    inventories: &mut WriteStorage<comp::Inventory>,
    buffers: &mut WriteStorage<comp::InventoryUpdateBuffer>,
    clients: &ReadStorage<Client>,
) -> bool {
    let Ok(item) = Item::new_from_asset(item_id) else {
        return false;
    };
    let Some(mut inventory) = inventories.get_mut(entity) else {
        return false;
    };
    if inventory.push(item).is_err() {
        send(clients.get(entity), "Your inventory is full.".to_string());
        return false;
    }
    if let Some(buf) = buffers.get_mut(entity) {
        buf.push(InventoryUpdateEvent::Craft);
    }
    send(clients.get(entity), message);
    true
}

fn record_catch(
    state: &mut OceanState,
    uid: Uid,
    entity: specs::Entity,
    catch: &Catch,
    now: f64,
    inventories: &mut WriteStorage<comp::Inventory>,
    buffers: &mut WriteStorage<comp::InventoryUpdateBuffer>,
    clients: &ReadStorage<Client>,
) -> bool {
    let name = catch
        .species
        .replace('_', " ")
        .split_whitespace()
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let msg = if catch.trophy {
        format!("Caught {} {:.1} kg - TROPHY CATCH!", name, catch.weight_kg)
    } else {
        format!("Caught {} {:.1} kg", name, catch.weight_kg)
    };
    if !give_item_and_message(entity, &catch.item_id, msg, inventories, buffers, clients) {
        return false;
    }
    let runtime = state.player_mut(uid);
    let new_record = runtime.trophies.record(catch);
    let best = runtime
        .trophies
        .best(&catch.species)
        .map(|c| c.weight_kg)
        .unwrap_or(catch.weight_kg);
    let levels = runtime.skill.add_xp(ocean_depths::catch_xp(catch));
    let new_level = runtime.skill.level;
    if new_record {
        send(
            clients.get(entity),
            format!("New trophy record for {}: {:.1} kg", name, best),
        );
    }
    if levels > 0 {
        send(
            clients.get(entity),
            format!("Fishing skill up! You are now level {}.", new_level),
        );
    }
    let rank = state
        .contest
        .record(&uid.0.to_string(), catch, now);
    if let Some(rank) = rank {
        send(
            clients.get(entity),
            format!("Contest catch recorded! Rank #{} for {} ({:.1} kg).", rank, name, catch.weight_kg),
        );
    }
    state.save();
    true
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        WriteExpect<'a, OceanState>,
        Entities<'a>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Uid>,
        ReadStorage<'a, comp::Pos>,
        WriteStorage<'a, comp::Vel>,
        ReadStorage<'a, comp::Stats>,
        ReadStorage<'a, Client>,
        WriteStorage<'a, comp::Inventory>,
        WriteStorage<'a, comp::InventoryUpdateBuffer>,
        WriteStorage<'a, comp::Health>,
        ReadExpect<'a, TerrainGrid>,
        ReadExpect<'a, WeatherGrid>,
        WriteExpect<'a, BlockChange>,
        ReadExpect<'a, ProgramTime>,
        ReadExpect<'a, Arc<World>>,
        Read<'a, EventBus<CreateNpcEvent>>,
        Read<'a, EventBus<Outcome>>,
    );

    const NAME: &'static str = "ocean_runtime";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            mut state,
            entities,
            players,
            uids,
            positions,
            mut velocities,
            stats,
            clients,
            mut inventories,
            mut buffers,
            mut healths,
            terrain,
            weather_grid,
            mut block_change,
            time,
            world,
            npc_bus,
            _outcomes,
        ): Self::SystemData,
    ) {
        let now = time.0;
        let dt = state
            .last_runtime_time
            .map_or(0.0, |last| (now - last).clamp(0.0, 0.25) as f32);
        state.last_runtime_time = Some(now);
        if dt <= 0.0 {
            return;
        }
        let state_ref = &mut *state;
        let sea_level = world::config::CONFIG.sea_level as f32;

        // Advance tsunami front once per tick.
        if let Some(mut tsunami) = state_ref.tsunami.take() {
            let first_target = (&positions, &players)
                .join()
                .next()
                .map(|(pos, _)| pos.0.xy())
                .unwrap_or(Vec2::zero());
            let step = tsunami.front.step(first_target, dt);
            let first_uid = (&uids, &players).join().next().map(|(uid, _)| *uid);
            let first_entity = (&entities, &uids, &players)
                .join()
                .next()
                .map(|(e, _, _)| e);
            if step.warned {
                for (entity, _, _) in (&entities, &players, &positions).join() {
                    send(
                        clients.get(entity),
                        format!(
                            "Tsunami warning! A wave is heading inland from {}. Move to high ground.",
                            tsunami.name
                        ),
                    );
                }
                tsunami.announced = true;
            }
            let damage = step.damage_per_sec * dt;
            if step.push != Vec3::zero() || damage > 0.0 {
                for (entity, _, pos) in (&entities, &players, &positions).join() {
                    let rel = pos.0.xy() - tsunami.front.coast;
                    let along = rel.dot(tsunami.front.dir);
                    let across = (rel - tsunami.front.dir * along).magnitude();
                    let in_front = (along - tsunami.front.travelled).abs() <= 8.0
                        && across <= 48.0
                        && along >= 0.0;
                    if in_front {
                        if let Some(vel) = velocities.get_mut(entity) {
                            vel.0 += step.push;
                        }
                        if damage > 0.0
                            && let Some(mut health) = healths.get_mut(entity)
                        {
                            health.change_by(comp::HealthChange {
                                amount: -damage,
                                by: None,
                                cause: None,
                                time: common::resources::Time(now),
                                precise: false,
                                instance: 0,
                            });
                        }
                    }
                }
            }
            let _ = (first_uid, first_entity);
            let finished =
                tsunami.front.warning_left <= 0.0 && tsunami.front.travelled >= tsunami.front.max_distance;
            if !finished {
                state_ref.tsunami = Some(tsunami);
            }
        }

        // Tsunami trigger: when a player is near a coast or fishing village.
        if state_ref.tsunami.is_none() {
            let villages = world.fishing_villages();
            let mut trigger: Option<TsunamiRuntime> = None;
            for (_, _, pos) in (&players, &uids, &positions).join() {
                let p = pos.0;
                let near_village = villages
                    .iter()
                    .any(|v| Vec2::new(v.wpos.x as f32, v.wpos.y as f32).distance(p.xy()) < 120.0);
                let near_coast = ocean_fishing::nearby_sea_water(&terrain, p).is_some();
                if !near_village && !near_coast {
                    continue;
                }
                // Find a dry block to push toward, so the wave goes inland.
                let bp = p.map(|e| e.floor() as i32);
                let mut land_dir = None;
                'scan: for dx in (-24..=24).step_by(6) {
                    for dy in (-24..=24).step_by(6) {
                        let q = bp + Vec3::new(dx, dy, 0);
                        if let Ok(block) = terrain.get(q) {
                            if !matches!(block.kind(), BlockKind::Water | BlockKind::Air) {
                                let d = Vec2::new(dx as f32, dy as f32);
                                if d.magnitude_squared() > 1.0 {
                                    land_dir = Some(d.normalized());
                                    break 'scan;
                                }
                            }
                        }
                    }
                }
                let dir = land_dir.unwrap_or(Vec2::new(1.0, 0.0));
                let name = if near_village {
                    "the harbour".to_string()
                } else {
                    "the coast".to_string()
                };
                trigger = Some(TsunamiRuntime {
                    front: TsunamiFront::new(p.xy(), dir, 7.0),
                    announced: false,
                    name,
                });
                break;
            }
            if let Some(t) = trigger {
                state_ref.tsunami = Some(t);
            }
        }

        // Per-player cast resolution, net tick, tide and trench spawns.
        for (entity, _, uid, pos) in (&entities, &players, &uids, &positions).join() {
            let uid = *uid;
            let p = pos.0;
            let weather = weather_grid.get_interpolated(p.xy());
            let (sea_w, intensity) = sea_weather(&weather);
            let tide = ocean_weather::tide_offset(now as f32);

            // Resolve a scheduled fishing cast.
            let cast = {
                let runtime = state_ref.player_mut(uid);
                if runtime
                    .cast
                    .as_ref()
                    .is_some_and(|c| c.ready_at <= now)
                {
                    runtime.cast.take()
                } else {
                    None
                }
            };
            if let Some(cast) = cast {
                let ctx = CatchContext {
                    zone: cast.zone,
                    depth: cast.depth,
                    weather: sea_w,
                    weather_intensity: intensity,
                    tide,
                };
                let skill = state_ref.player(uid).map(|p| p.skill).unwrap_or_default();
                let mut rng = rand::rng();
                if let Some(entry) = ocean_depths::roll_skill_catch(ctx, skill, cast.rod, cast.bait, rng.random()) {
                    let golden = ocean_round6::golden_catch_roll(rng.random(), cast.rod);
                    let catch = if golden {
                        send(
                            clients.get(entity),
                            "A golden shape circles the hook... the Golden Tide King bites!".to_string(),
                        );
                        ocean_round6::golden_catch()
                    } else {
                        ocean_fishing::make_catch(&entry, rng.random())
                    };
                    record_catch(
                        state_ref,
                        uid,
                        entity,
                        &catch,
                        now,
                        &mut inventories,
                        &mut buffers,
                        &clients,
                    );
                } else {
                    send(clients.get(entity), "The line came back empty.".to_string());
                }
            }

            // Tick a deployed net while the player or their boat moves.
            let near_water = ocean_fishing::nearby_sea_water(&terrain, p);
            let net = {
                let runtime = state_ref.player_mut(uid);
                if runtime.net.deployed {
                    if let Some((_, depth, zone)) = near_water {
                        let moved = velocities
                            .get(entity)
                            .is_some_and(|v| v.0.xy().magnitude() > 0.5);
                        let ctx = CatchContext {
                            zone,
                            depth,
                            weather: sea_w,
                            weather_intensity: intensity,
                            tide,
                        };
                        let mut rng = rand::rng();
                        runtime.net.tick(dt, ctx, moved, || rng.random())
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                }
            };
            for catch in net {
                record_catch(
                    state_ref,
                    uid,
                    entity,
                    &catch,
                    now,
                    &mut inventories,
                    &mut buffers,
                    &clients,
                );
            }

            // Tides move the water surface around harbours where the player is.
            if let Some((water_pos, _, _)) = near_water {
                let villages = world.fishing_villages();
                let near_village = villages.iter().any(|v| {
                    Vec2::new(v.wpos.x as f32, v.wpos.y as f32).distance(p.xy()) < 96.0
                });
                if near_village || (water_pos.z as f32 - sea_level).abs() <= 4.0 {
                    let target_z = ocean_weather::harbour_water_level(sea_level, now as f32).round() as i32;
                    let runtime = state_ref.player_mut(uid);
                    if runtime.tide_z != Some(target_z) {
                        runtime.tide_z = Some(target_z);
                        let base_z = sea_level.round() as i32;
                        let cx = p.x.floor() as i32;
                        let cy = p.y.floor() as i32;
                        for dx in -6..=6 {
                            for dy in -6..=6 {
                                let col = Vec3::new(cx + dx, cy + dy, 0);
                                let water_col = terrain
                                    .get(Vec3::new(col.x, col.y, base_z - 2))
                                    .ok()
                                    .is_some_and(|b| b.kind() == BlockKind::Water);
                                if !water_col {
                                    continue;
                                }
                                if target_z > base_z {
                                    for z in (base_z - 1)..=target_z {
                                        let q = Vec3::new(col.x, col.y, z);
                                        let air = terrain
                                            .get(q)
                                            .ok()
                                            .is_some_and(|b| b.kind() == BlockKind::Air);
                                        if air || z >= base_z {
                                            block_change.set(q, Block::new(BlockKind::Water, Rgb::new(0, 0, 0)));
                                        }
                                    }
                                } else if target_z < base_z {
                                    for z in (target_z + 1)..=(base_z - 1) {
                                        let q = Vec3::new(col.x, col.y, z);
                                        let water = terrain
                                            .get(q)
                                            .ok()
                                            .is_some_and(|b| b.kind() == BlockKind::Water);
                                        if water {
                                            block_change.set(q, Block::air(common::terrain::SpriteKind::Empty));
                                        }
                                    }
                                }
                            }
                        }
                        let msg = if target_z >= base_z {
                            "The tide is rising in the harbour.".to_string()
                        } else {
                            "The tide is falling in the harbour.".to_string()
                        };
                        send(clients.get(entity), msg);
                    }
                }
            }

            // Sea dangers: whirlpools, fog ghost lights, sirens and raid alarms.
            let wp_drag = ocean_depths::whirlpool_drag(p, now as f32);
            if wp_drag != Vec3::zero()
                && let Some(vel) = velocities.get_mut(entity)
            {
                vel.0 += wp_drag * dt;
            }
            let fog = ocean_depths::fog_bank_at(p.xy(), now as f32);
            let weather = weather_grid.get_interpolated(p.xy());
            let (sea_w, sea_intensity) = sea_weather(&weather);
            let mut rogue_warning = None;
            if let Some(wave) = ocean_round5::rogue_wave_at(p.xy(), now as f32, sea_w, sea_intensity)
                && let (push, dmg) = ocean_round5::rogue_wave_hit(&wave, p)
                && dmg > 0.0
            {
                if let Some(vel) = velocities.get_mut(entity) {
                    vel.0 += push * dt * 2.0;
                }
                if let Some(mut health) = healths.get_mut(entity) {
                    health.change_by(comp::HealthChange {
                        amount: -dmg * 0.35,
                        by: None,
                        cause: None,
                        time: common::resources::Time(now),
                        precise: false,
                        instance: 0,
                    });
                }
                rogue_warning = Some("A rogue wave slams into you! Small boats can be swamped.".to_string());
            }
            let siren = ocean_depths::siren_lure(p, now as f32);
            let resist_until = state_ref
                .player(uid)
                .map(|p| p.siren_resist_until)
                .unwrap_or(0.0);
            let resisting = now < resist_until;
            if let Some((dir, strength)) = siren
                && !resisting
                && let Some(vel) = velocities.get_mut(entity)
            {
                vel.0 += ocean_depths::apply_siren_lure(dir, strength, false, dt);
            }
            let day = ((now / 600.0).floor() as u32) + 1;
            let raid = ocean_depths::raid_for_day(day);
            let near_raid_village = raid.is_some_and(|r| {
                world.fishing_villages().iter().any(|v| {
                    v.village_index == r.village_index
                        && Vec2::new(v.wpos.x as f32, v.wpos.y as f32).distance(p.xy()) < 140.0
                })
            });
            let should_warn = state_ref
                .player(uid)
                .and_then(|p| p.last_fog_msg)
                .is_none_or(|t| now - t > 18.0);
            let warning = if let Some(msg) = rogue_warning {
                Some(msg)
            } else if let Some((_, strength)) = siren {
                if resisting {
                    Some(format!("You resist the siren song (strength {:.2}).", strength))
                } else {
                    Some("A siren song pulls you off course! Use /resist to fight it.".to_string())
                }
            } else if let Some(bank) = fog {
                let lights = ocean_depths::ghost_lights(&bank, now as f32);
                Some(format!(
                    "A fog bank closes in (density {:.2}). {} ghost lights dance near {:.0}, {:.0}.",
                    bank.density,
                    lights.len(),
                    lights[0].x,
                    lights[0].y
                ))
            } else if near_raid_village {
                let r = raid.expect("raid checked");
                Some(format!(
                    "Raiders are attacking the village! Wave {}. Use /defend to help.",
                    r.wave
                ))
            } else {
                None
            };
            if should_warn
                && let Some(msg) = warning
            {
                send(clients.get(entity), msg);
                state_ref.player_mut(uid).last_fog_msg = Some(now);
            }
            // Freight piracy and storm danger while sailing with cargo.
            {
                let runtime = state_ref.player_mut(uid);
                if runtime.freight.is_some() && now - runtime.last_pirate_check > 45.0 {
                    runtime.last_pirate_check = now;
                    let (risk, held) = runtime
                        .freight
                        .as_ref()
                        .map(|f| {
                            (
                                ocean_round6::freight_job(f.job_id).map_or(0.2, |j| j.risk),
                                f.cargo_held,
                            )
                        })
                        .unwrap_or((0.0, false));
                    let braced = now < runtime.freight_brace_until;
                    if held && sea_w == SeaWeather::Storm {
                        let mut rng = rand::rng();
                        if ocean_round7::storm_sinks_cargo(sea_w, sea_intensity, braced, rng.random()) {
                            if let Some(freight) = runtime.freight.as_mut() {
                                freight.cargo_held = false;
                                freight.last_event = "cargo ship sank in the storm".to_string();
                            }
                            send(
                                clients.get(entity),
                                "Storm waves swamp your cargo ship and the freight is lost! Use /trade brace next time.".to_string(),
                            );
                        } else if braced {
                            if let Some(freight) = runtime.freight.as_mut() {
                                freight.last_event = "crew braced the cargo ship through the storm".to_string();
                            }
                            send(
                                clients.get(entity),
                                "Your braced crew rides out the storm. Cargo is safe.".to_string(),
                            );
                        }
                    } else if held {
                        let mut rng = rand::rng();
                        match ocean_round6::pirate_event(rng.random(), risk) {
                            ocean_round6::PirateEvent::HitPlayerCargo => {
                                if let Some(freight) = runtime.freight.as_mut() {
                                    freight.cargo_held = false;
                                    freight.last_event = "pirates took the cargo".to_string();
                                }
                                send(
                                    clients.get(entity),
                                    "Pirates board your ship and take the freight cargo!".to_string(),
                                );
                            }
                            ocean_round6::PirateEvent::HitOtherTrader => {
                                if let Some(freight) = runtime.freight.as_mut() {
                                    freight.last_event = "pirates hit another trader nearby".to_string();
                                }
                                send(
                                    clients.get(entity),
                                    "Pirates hit another trader's ship nearby. Keep your cargo safe.".to_string(),
                                );
                            }
                            ocean_round6::PirateEvent::EmptySea => {}
                        }
                    }
                }
            }
            // Keep a dive marker position fresh for other systems.
            let runtime = state_ref.player_mut(uid);
            runtime.last_pos = Some(p);
        }

        // Port townsfolk walk around their town plaza using deterministic paths.
        for (entity, uid, pos, stats) in (&entities, &uids, &positions, &stats).join() {
            let Some(art) = stats.overworld_art.as_deref() else {
                continue;
            };
            let Some(rest) = art.strip_prefix("port_walker_") else {
                continue;
            };
            let mut parts = rest.split('_');
            let port_idx = parts.next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
            let walker = parts.next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
            let anchor = *state_ref
                .walker_anchors
                .entry(*uid)
                .or_insert(pos.0);
            let (dx, dy) = ocean_round6::walker_offset(port_idx, walker, now as f32);
            let target = Vec3::new(anchor.x + dx, anchor.y + dy, anchor.z);
            if let Some(vel) = velocities.get_mut(entity) {
                let to = target - pos.0;
                let flat = Vec2::new(to.x, to.y);
                let len = flat.magnitude();
                vel.0 = if len > 0.4 {
                    let speed = (len * 1.4).clamp(0.6, 2.2);
                    Vec3::new(flat.x / len * speed, flat.y / len * speed, vel.0.z * 0.5)
                } else {
                    Vec3::new(0.0, 0.0, vel.0.z * 0.5)
                };
            }
        }

        // Tide gates on carved cave mouths: open at high tide, closed with rock at low tide.
        {
            let mouth_open = ocean_round5::cave_mouth_open(now as f32);
            let gate = ocean::block_for_id("reef_rock")
                .unwrap_or(Block::new(BlockKind::Rock, Rgb::new(84, 118, 128)));
            let carved: Vec<(Uid, bool, Vec<Vec3<i32>>)> = state_ref
                .carved_caves
                .iter()
                .map(|(uid, plan)| {
                    (
                        *uid,
                        state_ref.cave_mouth_open.get(uid).copied().unwrap_or(mouth_open),
                        plan.mouth_blocks.clone(),
                    )
                })
                .collect();
            for (uid, was_open, mouth_blocks) in carved {
                if was_open != mouth_open {
                    for pos in mouth_blocks {
                        block_change.set(
                            pos,
                            if mouth_open {
                                Block::new(BlockKind::Water, Rgb::new(0, 0, 0))
                            } else {
                                gate
                            },
                        );
                    }
                    state_ref.cave_mouth_open.insert(uid, mouth_open);
                }
            }
        }

        // Dynamic trench and cave life: spawn from the shared life table.
        state_ref.trench_spawn_timer -= dt;
        if state_ref.trench_spawn_timer <= 0.0 {
            state_ref.trench_spawn_timer = 8.0;
            let player_data: Vec<(Vec3<f32>, Uid)> = (&players, &uids, &positions)
                .join()
                .map(|(_, uid, pos)| (pos.0, *uid))
                .collect();
            for (p, _) in player_data {
                let Some((water_pos, depth, zone)) = ocean_fishing::nearby_sea_water(&terrain, p) else {
                    continue;
                };
                let chunk_pos = Vec2::new(water_pos.x.div_euclid(32), water_pos.y.div_euclid(32));
                let temp = if zone == "polar" { -0.8 } else { 0.15 };
                let mut life_ids: Vec<&'static str> = if let Some(kind) = ocean_depths::cave_for_chunk(chunk_pos, depth, temp) {
                    kind.life().to_vec()
                } else if depth >= ocean_trench::TRENCH_MIN_DEPTH {
                    ocean_trench::trench_for_chunk(chunk_pos, depth, 0.2)
                        .map(|s| s.life)
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                // Seasonal migration adds species to open coastal water.
                if depth >= 4.0 {
                    let season = ocean_round6::season_for_time(now as f32);
                    for id in ocean_round6::seasonal_life(season) {
                        if !life_ids.contains(id) {
                            life_ids.push(id);
                        }
                    }
                }
                if life_ids.is_empty() {
                    continue;
                }
                let already: Vec<(String, Vec3<f32>)> = (&positions, &stats)
                    .join()
                    .filter_map(|(pos, stats)| {
                        stats
                            .overworld_art
                            .as_deref()
                            .filter(|id| {
                                ocean_trench::TRENCH_LIFE.contains(id)
                                    || ocean_depths::CaveKind::ALL.iter().any(|k| k.life().contains(id))
                            })
                            .map(|id| (id.to_owned(), pos.0))
                    })
                    .collect();
                let mut rng = rand::rng();
                for id in &life_ids {
                    if already
                        .iter()
                        .any(|(mid, mpos)| mid == id && mpos.distance(p) <= 48.0)
                    {
                        continue;
                    }
                    let Some(def) = common::ocean_life::life_def(id) else {
                        continue;
                    };
                    let out = Vec3::new(
                        water_pos.x as f32 + rng.random_range(-6.0..6.0),
                        water_pos.y as f32 + rng.random_range(-6.0..6.0),
                        (water_pos.z as f32 - depth * 0.5).max(1.0),
                    );
                    let info = EntityInfo::at(out)
                        .with_asset_expect(&def.entity, &mut rng, None)
                        .with_scale(def.scale);
                    if let SpawnEntityData::Npc(data) = SpawnEntityData::from_entity_info(info) {
                        let (npc, pos) = data.to_npc_builder();
                        npc_bus.emit_now(CreateNpcEvent {
                            pos,
                            ori: comp::Ori::default(),
                            npc,
                        });
                    }
                    break;
                }
            }
        }
    }
}
