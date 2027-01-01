//! Server systems for the sky islands and the mines.
//!
//! - Lighthouse lamp: lit at night with a turning light beam entity, dark by
//!   day. At night the beam gently steers nearby gliders and ships toward the
//!   lighthouse harbour.
//! - Shrine blessing claim: a player who walks to an island shrine receives the
//!   island blessing (a timed regeneration buff and a chat message).
//! - Mine carts: a cart rolls along the mine rail when a player pushes it or
//!   rides it, and stops at the rail ends or from friction.
//! - Ore veins: mined mine ore blocks come back slowly, one block at a time.
//! - Sky predator: the sky stalker dives at gliding players above the clouds
//!   and hits them when it gets close.
//! - Mine crew: delver miners in the active mine swing at the tunnel wall with
//!   mining sound and block hit feedback on a timer.

use common::{
    combat::DamageSource,
    comp::{
        Body, BuffChange, Buffs, CharacterState, ChatType, Content, HealthChange, LightEmitter,
        Mass, Ori, Pos, Stats, Vel,
        agent::{Sound, SoundKind},
        buff::{Buff, BuffData, BuffKind, BuffSource, DestInfo},
        item::ToolKind,
    },
    event::{
        BuffEvent, ChatEvent, EventBus, HealthChangeEvent, KnockbackEvent, SoundEvent,
    },
    outcome::Outcome,
    resources::{DeltaTime, Secs, Time, TimeOfDay},
    sky_caves::{
        self, CAVE_THEMES, ISLAND_CHAINS, IslandFeatureKind, MINES, MINE_RAILS,
        SKY_LIFE_RULES, SKY_ISLANDS, SkyLifeRole, feature_pos, island_blessing,
    },
    terrain::{Block, BlockKind, TerrainGrid},
    vol::ReadVol,
};
use common_ecs::{Job, Origin, Phase, System};
use common_state::BlockChange;
use hashbrown::HashMap;
use specs::{
    Builder, Entities, Entity, Join, LazyUpdate, Read, ReadExpect, ReadStorage, WriteExpect,
    WriteStorage,
};
use vek::{Rgb, Vec3};

/// Runtime state for the sky/cave server system.
#[derive(Default)]
pub struct SkyCaveState {
    lights: HashMap<&'static str, Entity>,
    lamp_heights: HashMap<&'static str, f32>,
    last_height_scan: f64,
    miner_next_swing: HashMap<Entity, f64>,
    shrine_claimed: HashMap<Entity, f64>,
    /// Rail cart runtime: (distance along rail, speed, floor z).
    carts: HashMap<&'static str, (i32, f32, i32)>,
    /// Current terrain column of each cart.
    cart_blocks: HashMap<&'static str, Vec3<i32>>,
    /// Refilling ore vein per block position.
    ore_veins: HashMap<Vec3<i32>, sky_caves::OreVein>,
    ore_scanned: bool,
    predator_next_hit: HashMap<Entity, f64>,
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        Read<'a, DeltaTime>,
        Read<'a, Time>,
        Read<'a, TimeOfDay>,
        Read<'a, LazyUpdate>,
        Read<'a, EventBus<SoundEvent>>,
        Read<'a, EventBus<Outcome>>,
        Read<'a, EventBus<ChatEvent>>,
        Read<'a, EventBus<BuffEvent>>,
        Read<'a, EventBus<HealthChangeEvent>>,
        Read<'a, EventBus<KnockbackEvent>>,
        ReadExpect<'a, TerrainGrid>,
        WriteExpect<'a, BlockChange>,
        ReadStorage<'a, Stats>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Body>,
        ReadStorage<'a, Mass>,
        ReadStorage<'a, CharacterState>,
        WriteStorage<'a, Vel>,
        WriteStorage<'a, LightEmitter>,
        WriteStorage<'a, Buffs>,
        WriteExpect<'a, SkyCaveState>,
    );

    const NAME: &'static str = "sky_caves";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (
            entities,
            dt,
            time,
            time_of_day,
            lazy,
            sound_events,
            outcome_events,
            chat_events,
            buff_events,
            health_events,
            knockback_events,
            terrain,
            mut block_change,
            stats,
            positions,
            bodies,
            masses,
            character_states,
            mut velocities,
            mut light_emitters,
            mut buffs_storage,
            mut state,
        ): Self::SystemData,
    ) {
        let hour = (time_of_day.day() / 3600.0) as f32;
        let lamp_strength = sky_caves::lighthouse_lamp_strength(hour);
        let night = lamp_strength > 0.0;

        // Lighthouse lamp position and beam.
        if state.last_height_scan == 0.0 || time.0 - state.last_height_scan > 2.0 {
            state.last_height_scan = time.0;
            for chain in &ISLAND_CHAINS {
                let [x, y] = chain.lighthouse.position;
                if state.lamp_heights.contains_key(chain.id) {
                    continue;
                }
                let mut found = None;
                for z in (1..=260).rev() {
                    if let Ok(block) = terrain.get(Vec3::new(x, y, z))
                        && block.is_solid()
                    {
                        found = Some(z as f32);
                        break;
                    }
                }
                if let Some(ground) = found {
                    let lamp_y = ground + 1.0 + chain.lighthouse.height as f32 + 1.5;
                    state.lamp_heights.insert(chain.id, lamp_y);
                }
            }
        }

        for chain in &ISLAND_CHAINS {
            let Some(&lamp_y) = state.lamp_heights.get(chain.id) else {
                continue;
            };
            let lamp_pos = Vec3::new(
                chain.lighthouse.position[0] as f32 + 0.5,
                chain.lighthouse.position[1] as f32 + 0.5,
                lamp_y,
            );
            let angle = (time.0 * std::f64::consts::TAU / 12.0) as f32;
            let beam_dir = sky_caves::lighthouse_beam_dir(angle);
            let beam = (beam_dir, 0.82_f32);
            let light_entity = *state.lights.entry(chain.id).or_insert_with(|| {
                let builder = lazy.create_entity(&entities);
                let entity = builder.entity;
                let _ = builder
                    .with(Pos(lamp_pos))
                    .with(Vel(Vec3::zero()))
                    .with(Ori::default())
                    .with(LightEmitter {
                        col: Rgb::new(1.0, 0.88, 0.55),
                        strength: 0.0,
                        flicker: 0.15,
                        animated: true,
                        dir: Some(beam),
                    });
                entity
            });
            if let Some(emitter) = light_emitters.get_mut(light_entity) {
                emitter.strength = lamp_strength;
                emitter.dir = Some(beam);
            }
        }

        // At night the lighthouse beam guides nearby gliders and ships toward
        // the lighthouse harbour.
        if night {
            for (entity, pos, vel) in (&entities, &positions, &mut velocities).join() {
                let gliding = character_states
                    .get(entity)
                    .is_some_and(|state| state.is_glide() || state.is_glide_wielded());
                let ship = matches!(bodies.get(entity), Some(Body::Ship(_)));
                if !gliding && !ship {
                    continue;
                }
                for chain in &ISLAND_CHAINS {
                    if !sky_caves::lighthouse_guides(chain, pos.0, hour) {
                        continue;
                    }
                    let to = Vec3::new(
                        chain.lighthouse.position[0] as f32 + 0.5 - pos.0.x,
                        chain.lighthouse.position[1] as f32 + 0.5 - pos.0.y,
                        0.0,
                    );
                    if to.magnitude_squared() > 36.0
                        && let Some(dir) = to.try_normalized()
                    {
                        vel.0 += dir * 2.2 * dt.0;
                    }
                    break;
                }
            }
        }

        // Shrine blessing claim: a player standing at an island shrine gets the
        // island's blessing once per blessing duration.
        let mut chat_emitter = chat_events.emitter();
        for (entity, body, pos) in (&entities, &bodies, &positions).join() {
            if !matches!(body, Body::Player) {
                continue;
            }
            let mut claim: Option<&'static sky_caves::BlessingDef> = None;
            'islands: for island in &SKY_ISLANDS {
                for feature in sky_caves::island_features(island.id) {
                    if feature.kind != IslandFeatureKind::Shrine {
                        continue;
                    }
                    let fp = feature_pos(island, feature);
                    let dx = pos.0.x - fp[0] as f32;
                    let dy = pos.0.y - fp[1] as f32;
                    let dz = pos.0.z - (island.altitude as f32 + 2.0);
                    if dx * dx + dy * dy <= 16.0 && dz.abs() <= 3.0 {
                        claim = Some(island_blessing(island));
                        break 'islands;
                    }
                }
            }
            let Some(blessing) = claim else {
                continue;
            };
            let last = state.shrine_claimed.get(&entity).copied().unwrap_or(-1.0e9);
            if time.0 - last < blessing.duration_secs as f64 {
                continue;
            }
            state.shrine_claimed.insert(entity, time.0);
            chat_emitter.emit(ChatEvent {
                msg: ChatType::Meta.into_msg(Content::Plain(format!(
                    "You receive the {}: {}",
                    blessing.name, blessing.description
                ))),
                from_client: false,
            });
            let buff = Buff::new(
                BuffKind::Regeneration,
                BuffData::new(0.02, Some(Secs(blessing.duration_secs as f64))),
                Vec::new(),
                BuffSource::World,
                *time,
                DestInfo {
                    stats: stats.get(entity),
                    mass: masses.get(entity),
                },
                None,
                None,
            );
            if let Some(buffs) = buffs_storage.get_mut(entity) {
                buffs.insert(buff, *time);
            }
        }
        state
            .shrine_claimed
            .retain(|entity, _| entities.is_alive(*entity));

        // Mine carts: roll along the rail when a player pushes or rides them.
        let cart_block = Block::new(BlockKind::Minecart, Rgb::new(152, 112, 70));
        for rail in MINE_RAILS {
            if !state.carts.contains_key(rail.mine_id) {
                // Find the cart block on the rail to get the floor height.
                let mut found = None;
                for z in 1..=300 {
                    if let Ok(block) = terrain.get(Vec3::new(rail.cart_start[0], rail.cart_start[1], z))
                        && block.kind() == BlockKind::Minecart
                    {
                        found = Some(z);
                        break;
                    }
                }
                if let Some(z) = found {
                    let along = sky_caves::rail_distance_of(rail, rail.cart_start).unwrap_or(0);
                    state.carts.insert(rail.mine_id, (along, 0.0, z));
                    state.cart_blocks.insert(
                        rail.mine_id,
                        Vec3::new(rail.cart_start[0], rail.cart_start[1], z),
                    );
                } else {
                    continue;
                }
            }
            let Some(&(along, speed, floor_y)) = state.carts.get(rail.mine_id) else {
                continue;
            };
            let cart_xy = sky_caves::rail_pos_at(rail, along);
            let cart_w = Vec3::new(cart_xy[0] as f32 + 0.5, cart_xy[1] as f32 + 0.5, floor_y as f32);
            let mut new_speed = speed;
            for (entity, body, pos) in (&entities, &bodies, &positions).join() {
                if !matches!(body, Body::Player) {
                    continue;
                }
                let dx = pos.0.x - cart_w.x;
                let dy = pos.0.y - cart_w.y;
                let d2 = dx * dx + dy * dy;
                if d2 > 2.6 || (pos.0.z - floor_y as f32).abs() > 2.6 {
                    continue;
                }
                if d2 < 0.9 {
                    // Riding: the cart rolls toward the end it faces.
                    let dir = if speed < 0.0 { -1.0 } else { 1.0 };
                    new_speed = sky_caves::cart_ride_speed(dir);
                } else {
                    // Pushing: shove the cart away from the player along the rail.
                    let dir = if speed.abs() < 0.1 { 1.0 } else { speed.signum() };
                    new_speed = sky_caves::cart_push(speed, dir);
                }
                let _ = entity;
                break;
            }
            let (next_along, next_speed) =
                sky_caves::cart_step(rail, along, new_speed, dt.0 as f32);
            if next_along != along || next_speed != speed {
                state.carts.insert(rail.mine_id, (next_along, next_speed, floor_y));
                if next_along != along {
                    if let Some(old) = state.cart_blocks.get(rail.mine_id).copied() {
                        block_change.try_set(old, Block::empty());
                    }
                    let np = sky_caves::rail_pos_at(rail, next_along);
                    let new_pos = Vec3::new(np[0], np[1], floor_y);
                    block_change.set(new_pos, cart_block);
                    state.cart_blocks.insert(rail.mine_id, new_pos);
                }
            }
        }

        // Ore vein refill: find the mine ore blocks once, then bring mined
        // blocks back slowly one at a time.
        if !state.ore_scanned {
            state.ore_scanned = true;
            for mine in &MINES {
                for dx in -mine.tunnel_length..=mine.tunnel_length {
                    for dy in -2..=2 {
                        let x = mine.center[0] + dx;
                        let y = mine.center[1] + dy;
                        for z in 1..=300 {
                            if let Ok(block) = terrain.get(Vec3::new(x, y, z))
                                && block.kind() == BlockKind::MineOre
                            {
                                state.ore_veins.insert(
                                    Vec3::new(x, y, z),
                                    sky_caves::OreVein::new(
                                        BlockKind::MineOre,
                                        "common.items.mineral.ore.iron",
                                        1,
                                    ),
                                );
                            }
                        }
                    }
                }
            }
        }
        let ore_block = Block::new(BlockKind::MineOre, Rgb::new(184, 152, 96));
        for (pos, vein) in state.ore_veins.iter_mut() {
            let present = terrain
                .get(*pos)
                .map(|block| block.kind() == BlockKind::MineOre)
                .unwrap_or(false);
            if !present && vein.remaining > 0 {
                vein.mine_one();
            }
            if vein.tick(dt.0 as f32) {
                block_change.set(*pos, ore_block);
            }
        }

        // Sky predator: the sky stalker dives at gliding players above the
        // clouds and hits them when it gets close.
        let mut health_emitter = health_events.emitter();
        let mut knockback_emitter = knockback_events.emitter();
        let predator_rule = SKY_LIFE_RULES
            .iter()
            .find(|rule| rule.role == SkyLifeRole::Predator && rule.hunts_gliders);
        if let Some(rule) = predator_rule {
            for (entity, stats_row, pos, vel) in
                (&entities, &stats, &positions, &mut velocities).join()
            {
                if stats_row.overworld_art.as_deref() != Some(rule.mob_id) {
                    continue;
                }
                let mut target = None;
                for (pe, body, ppos) in (&entities, &bodies, &positions).join() {
                    if !matches!(body, Body::Player) {
                        continue;
                    }
                    let gliding = character_states.get(pe).is_some_and(|state| {
                        state.is_glide() || state.is_glide_wielded()
                    });
                    if gliding && sky_caves::sky_life_hunts_glider(rule, pos.0, ppos.0) {
                        target = Some((pe, ppos.0));
                        break;
                    }
                }
                let Some((target_entity, target_pos)) = target else {
                    continue;
                };
                let to = target_pos - pos.0;
                let dist = to.magnitude();
                if let Some(dir) = to.try_normalized() {
                    vel.0 += dir * 18.0 * dt.0;
                    vel.0 = vel.0.clamp_length_max(26.0);
                }
                let next = state.predator_next_hit.entry(entity).or_insert(0.0);
                if dist <= 6.0 && time.0 >= *next {
                    *next = time.0 + 2.0;
                    health_emitter.emit(HealthChangeEvent {
                        entity: target_entity,
                        change: HealthChange {
                            amount: -14.0,
                            by: None,
                            cause: Some(DamageSource::Other),
                            time: *time,
                            precise: false,
                            instance: 0,
                        },
                    });
                    if let Some(dir) = to.try_normalized() {
                        knockback_emitter.emit(KnockbackEvent {
                            entity: target_entity,
                            impulse: dir * 5.0,
                        });
                    }
                }
            }
            state
                .predator_next_hit
                .retain(|entity, _| entities.is_alive(*entity));
        }

        // Miners in the active mine swing at the tunnel wall on a timer.
        let Some(active_mine) = MINES.iter().find(|mine| mine.is_active()) else {
            return;
        };
        let mut sound_emitter = sound_events.emitter();
        let mut outcome_emitter = outcome_events.emitter();
        let reach = (active_mine.tunnel_length + active_mine.radius) as f32;
        for (entity, stats_row, pos) in (&entities, &stats, &positions).join() {
            if stats_row.overworld_art.as_deref() != Some("delver_miner") {
                continue;
            }
            let dx = pos.0.x - active_mine.center[0] as f32;
            let dy = pos.0.y - active_mine.center[1] as f32;
            if dx * dx + dy * dy > reach * reach {
                continue;
            }
            let next = state.miner_next_swing.entry(entity).or_insert(0.0);
            if time.0 < *next {
                continue;
            }
            *next = time.0 + 2.4;
            let dist = (dx * dx + dy * dy).sqrt().max(0.001);
            let face = Vec3::new(
                (pos.0.x + dx / dist) as i32,
                (pos.0.y + dy / dist) as i32,
                (pos.0.z + 0.4) as i32,
            );
            outcome_emitter.emit(Outcome::DamagedBlock {
                pos: face,
                tool: Some(ToolKind::Pick),
                stage_changed: false,
            });
            sound_emitter.emit(SoundEvent {
                sound: Sound::new(SoundKind::Mine, face.map(|e| e as f32), 6.0, time.0),
            });
        }
        state
            .miner_next_swing
            .retain(|entity, _| entities.is_alive(*entity));
        let _ = CAVE_THEMES;
    }
}

