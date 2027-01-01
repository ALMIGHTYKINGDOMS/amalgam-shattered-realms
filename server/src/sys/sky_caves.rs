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
        Body, Buffs, CharacterState, ChatType, Content, Health, HealthChange, LightEmitter, Mass,
        Ori, Player, Pos, Stats, Vel,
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
        self, CAVE_THEMES, ISLAND_CHAINS, InvasionStage, IslandFeatureKind, MINES, MINE_RAILS,
        SKY_LIFE_RULES, SKY_ISLANDS, SkyLifeRole, sky_island, cache_plug_blocks,
        cache_puzzle_pillars, cache_puzzle_solved, cave_boss,
        cave_hazard_hurts, feature_pos, island_blessing, island_feature,
        mine_gas_damage_at,
    },
    terrain::{Block, BlockKind, TerrainGrid},
    vol::ReadVol,
};
use common_ecs::{Job, Origin, Phase, System};
use common_state::BlockChange;
use hashbrown::{HashMap, HashSet};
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
    /// Quest progress for each player at the windwright quest giver.
    pub quest_logs: HashMap<Entity, sky_caves::IslandQuestLog>,
    /// Wind rune order already touched by each player at a treasure cache.
    pub cache_order: HashMap<Entity, Vec<u8>>,
    /// Players who already opened a treasure cache.
    pub cache_done: HashSet<Entity>,
    gas_next_hit: HashMap<Entity, f64>,
    hazard_next_hit: HashMap<Entity, f64>,
    boss_next_hit: HashMap<Entity, f64>,
    boss_phase: HashMap<Entity, usize>,
    next_lightning: f64,
    cloud_warned: HashSet<Entity>,
    /// Merchant airship docks the player has built.
    pub docks_built: HashSet<&'static str>,
    /// Lore entry each player reads next from Elder Windrose.
    pub lore_index: HashMap<Entity, usize>,
    /// Late Windwright quest chain progress per player.
    pub late_quest_logs: HashMap<Entity, sky_caves::LateQuestLog>,
    /// The built airship and its route state.
    pub airship: Option<sky_caves::AirshipState>,
    airship_target: usize,
    airship_next_lightning: f64,
    /// Deep Abyss breach invasion state.
    pub invasion: sky_caves::InvasionState,
    invasion_started: bool,
    lava_next_hit: HashMap<Entity, f64>,
    /// Players who used the airship and are aboard.
    pub airship_riders: HashSet<Entity>,
    /// Tame progress for each skydrifter.
    pub tame_logs: HashMap<Entity, sky_caves::TameState>,
    /// Planted cave patch growth timers keyed by the use marker entity.
    pub plants: HashMap<Entity, Option<f32>>,
    /// Player sky home claim and buildings.
    pub homes: HashMap<Entity, sky_caves::HomeState>,
    /// Docks whose finished airship blocks are already placed.
    dock_blocks_placed: HashSet<&'static str>,
    /// Sky pirate ships that hunt the trade routes.
    pub pirates: HashMap<&'static str, sky_caves::SkyPirateState>,
    /// The scheduled trade run the player airship is on.
    pub trade_run: Option<sky_caves::TradeRunState>,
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
        ReadStorage<'a, Health>,
        WriteStorage<'a, Pos>,
        ReadStorage<'a, Body>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Mass>,
        ReadStorage<'a, CharacterState>,
        WriteStorage<'a, Vel>,
        WriteStorage<'a, LightEmitter>,
        WriteStorage<'a, Buffs>,
        WriteStorage<'a, common::comp::Inventory>,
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
            _buff_events,
            health_events,
            knockback_events,
            terrain,
            mut block_change,
            stats,
            health,
            mut positions,
            bodies,
            players,
            masses,
            character_states,
            mut velocities,
            mut light_emitters,
            mut buffs_storage,
            mut inventories,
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
            if let Some(mut emitter) = light_emitters.get_mut(light_entity) {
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
        for (entity, pos, _player) in (&entities, &positions, &players).join() {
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
            if let Some(mut buffs) = buffs_storage.get_mut(entity) {
                buffs.insert(buff, *time);
            }
        }
        state
            .shrine_claimed
            .retain(|entity, _| entities.is_alive(*entity));

        // Sky weather: gust winds and the void wind push gliders and walkers;
        // lightning strikes the highest point of a storm island; a cloud bank
        // hides the landing and warns once per entry.
        let mut weather_chat = chat_events.emitter();
        let mut weather_damage = Vec::new();
        for (entity, pos, _player) in (&entities, &positions, &players).join() {
            let gliding = character_states
                .get(entity)
                .is_some_and(|state| state.is_glide() || state.is_glide_wielded());
            if pos.0.z > sky_caves::CLOUD_ALTITUDE as f32 - 20.0 {
                let push = sky_caves::sky_weather_push(pos.0, time.0);
                if push != Vec3::zero()
                    && let Some(vel) = velocities.get_mut(entity)
                {
                    // Gusts can throw a walker off a bridge; gliders feel the full push.
                    let scale = if gliding { 1.0 } else { 0.55 };
                    vel.0 += push * dt.0 as f32 * scale;
                }
            }
            let mut in_cloud = false;
            for island in &SKY_ISLANDS {
                if sky_caves::cloud_bank_covers(island, pos.0) {
                    in_cloud = true;
                    break;
                }
            }
            if in_cloud {
                if state.cloud_warned.insert(entity) {
                    weather_chat.emit(ChatEvent {
                        msg: ChatType::Meta.into_msg(Content::Plain(
                            "A cloud bank hides the landing. Watch your step.".to_owned(),
                        )),
                        from_client: false,
                    });
                }
            } else {
                state.cloud_warned.remove(&entity);
            }
        }
        state.cloud_warned.retain(|e| entities.is_alive(*e));
        // Lightning strikes the highest point of an active storm island.
        if time.0 >= state.next_lightning {
            for island in &SKY_ISLANDS {
                if !sky_caves::lightning_strike_due(island, time.0, 6.0) {
                    continue;
                }
                let top = Vec3::new(
                    island.center[0] as f32 + 0.5,
                    island.center[1] as f32 + 0.5,
                    (island.altitude + 9) as f32,
                );
                for (pe, ppos, _player) in (&entities, &positions, &players).join() {
                    let dx = ppos.0.x - top.x;
                    let dy = ppos.0.y - top.y;
                    if dx * dx + dy * dy <= 9.0 && ppos.0.z >= island.altitude as f32 - 1.0 {
                        weather_damage.push(pe);
                    }
                }
                weather_chat.emit(ChatEvent {
                    msg: ChatType::Meta.into_msg(Content::Plain(format!(
                        "Lightning strikes the highest point of {}!",
                        island.name
                    ))),
                    from_client: false,
                });
                state.next_lightning = time.0 + 6.0;
                break;
            }
        }

        // Mine carts: roll along the rail when a player pushes or rides them.
        let cart_block = Block::new(BlockKind::Minecart, Rgb::new(152, 112, 70));
        for rail in &MINE_RAILS {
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
            let mut rider: Option<Entity> = None;
            for (entity, pos, _player) in (&entities, &positions, &players).join() {
                let dx = pos.0.x - cart_w.x;
                let dy = pos.0.y - cart_w.y;
                let d2 = dx * dx + dy * dy;
                if d2 > 2.6 || (pos.0.z - floor_y as f32).abs() > 2.6 {
                    continue;
                }
                if d2 < 0.9 {
                    // Riding: the cart rolls toward the end it faces and carries the rider.
                    let dir = if speed < 0.0 { -1.0 } else { 1.0 };
                    new_speed = sky_caves::cart_ride_speed(dir);
                    rider = Some(entity);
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
                    if let Some(rider_entity) = rider {
                        let cur = sky_caves::rail_pos_at(rail, along);
                        let step = dt.0.max(0.001) as f32;
                        if let Some(vel) = velocities.get_mut(rider_entity) {
                            vel.0.x = (np[0] - cur[0]) as f32 / step;
                            vel.0.y = (np[1] - cur[1]) as f32 / step;
                            vel.0.z = 0.0;
                        }
                    }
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

        let mut health_emitter = health_events.emitter();
        let mut knockback_emitter = knockback_events.emitter();
        let mut misc_chat = chat_events.emitter();

        for pe in weather_damage {
            health_emitter.emit(HealthChangeEvent {
                entity: pe,
                change: HealthChange {
                    amount: -sky_caves::LIGHTNING_DAMAGE,
                    by: None,
                    cause: Some(DamageSource::Other),
                    time: *time,
                    precise: false,
                    instance: 0,
                },
            });
        }
        // Built airship docks: place the finished airship beside the dock mast.
        for island in &SKY_ISLANDS {
            if !state.docks_built.contains(island.id) || state.dock_blocks_placed.contains(island.id) {
                continue;
            }
            let Some(feature) = island_feature(island.id, IslandFeatureKind::AirshipDock) else {
                continue;
            };
            let fp = feature_pos(island, feature);
            for (dx, dy, dz, kind, color) in sky_caves::AIRSHIP_SHIP_BLOCKS {
                block_change.set(
                    Vec3::new(fp[0] + dx + 3, fp[1] + dy, island.altitude + dz),
                    Block::new(kind, Rgb::new(color[0], color[1], color[2])),
                );
            }
            state.dock_blocks_placed.insert(island.id);
        }

        // Real airship: after the dock is built the airship boards nearby
        // players, steers between the six islands, and takes weather damage.
        if state.docks_built.contains(sky_caves::AIRSHIP_DOCK_ISLAND)
            && state.airship.is_none()
            && let Some(home) = sky_island(sky_caves::AIRSHIP_DOCK_ISLAND)
        {
            state.airship = Some(sky_caves::AirshipState::new(home));
        }
        if let Some(mut ship) = state.airship.take() {
            let mut target_idx = state.airship_target;
            let mut next_lightning = state.airship_next_lightning;
            if !ship.wrecked {
                let spos = Vec3::new(ship.pos[0], ship.pos[1], ship.pos[2]);
                let mut aboard = 0u32;
                for (_pe, ppos, _player) in (&entities, &positions, &players).join() {
                    if ppos.0.distance(spos) <= 6.0 {
                        aboard += 1;
                    }
                }
                if aboard > 0 && ship.passengers == 0 {
                    for _ in 0..aboard.min(sky_caves::AIRSHIP.passenger_cap) {
                        ship.board();
                    }
                    if ship.cargo == 0 {
                        ship.load_cargo(8);
                    }
                }
                if aboard == 0 {
                    while ship.passengers > 0 {
                        ship.leave();
                    }
                }
                if aboard > 0 && ship.docked_at.is_some() {
                    target_idx = (target_idx + 1) % SKY_ISLANDS.len();
                }
                let target = if aboard > 0 {
                    Some(&SKY_ISLANDS[target_idx])
                } else {
                    None
                };
                ship.tick(target, dt.0 as f32);
                // Moving air also pushes the airship up or down.
                let wind = sky_caves::vertical_wind_at(Vec3::new(ship.pos[0], ship.pos[1], ship.pos[2]));
                ship.pos[2] += wind.z * dt.0 as f32;
                // Sky pirates attack the airship when it flies near their route.
                let ship_now = Vec3::new(ship.pos[0], ship.pos[1], ship.pos[2]);
                let mut pirate_damage = 0.0;
                for def in sky_caves::SKY_PIRATES {
                    let pirate = state
                        .pirates
                        .entry(def.id)
                        .or_insert_with(|| sky_caves::sky_pirate_state(&def));
                    let spawn = sky_caves::sky_pirate_spawn_pos(&def);
                    let near_route = (ship_now - Vec3::from(spawn)).magnitude() < 110.0;
                    pirate_damage += sky_caves::sky_pirate_tick(
                        &def,
                        pirate,
                        near_route.then_some(ship_now),
                        dt.0 as f32,
                    );
                }
                if pirate_damage > 0.0 && !ship.wrecked {
                    ship.hull = (ship.hull - pirate_damage).max(0.0);
                    if ship.hull <= 0.0 {
                        ship.wrecked = true;
                        misc_chat.emit(ChatEvent {
                            msg: ChatType::Meta.into_msg(Content::Plain(
                                "Sky pirates wrecked the airship!".to_owned(),
                            )),
                            from_client: false,
                        });
                    }
                }
                // Weather hits the airship: gusts hurt over time, lightning strikes hard.
                if let Some(hit) = sky_caves::airship_weather_hit(spos, time.0) {
                    match hit {
                        sky_caves::SkyWeatherKind::Gust => {
                            ship.apply_weather(hit, dt.0 as f32);
                        }
                        sky_caves::SkyWeatherKind::LightningStorm => {
                            if time.0 >= next_lightning {
                                next_lightning = time.0 + 6.0;
                                ship.apply_weather(hit, dt.0 as f32);
                                misc_chat.emit(ChatEvent {
                                    msg: ChatType::Meta.into_msg(Content::Plain(
                                        "Lightning strikes the airship! Hull damaged.".to_owned(),
                                    )),
                                    from_client: false,
                                });
                            }
                        }
                        sky_caves::SkyWeatherKind::CloudBank => {}
                    }
                    if ship.wrecked {
                        misc_chat.emit(ChatEvent {
                            msg: ChatType::Meta.into_msg(Content::Plain(
                                "The airship is wrecked!".to_owned(),
                            )),
                            from_client: false,
                        });
                    }
                }
                // Passengers are carried along with the hull.
                let spos = Vec3::new(ship.pos[0], ship.pos[1], ship.pos[2]);
                for (pe, ppos, _player) in (&entities, &positions, &players).join() {
                    if ppos.0.distance(spos) <= 7.0
                        && let Some(vel) = velocities.get_mut(pe)
                    {
                        let to = spos - ppos.0;
                        vel.0 += to * (dt.0 as f32) * 2.2;
                    }
                }
            }
            // Move the use-key airship marker to the real airship position.
            let spos = Vec3::new(ship.pos[0], ship.pos[1], ship.pos[2]);
            for (_e, art, pos) in (&entities, &stats, &mut positions).join() {
                if art.overworld_art.as_deref() == Some("sky_airship") {
                    pos.0 = spos;
                }
            }
            // Sky harpoon hits a hostile sky or cave mob within range.
            if ship.harpoon && !ship.wrecked && time.0 >= ship.harpoon_ready_at {
                let mut target = None;
                for (e, art, hp, pos) in (&entities, &stats, &health, &positions).join() {
                    let Some(art_id) = art.overworld_art.as_deref() else { continue };
                    let is_hostile = sky_caves::sky_mob(art_id)
                        .is_some_and(|m| !matches!(
                            m.kind,
                            sky_caves::SkyMobKind::Village
                                | sky_caves::SkyMobKind::SkyLife
                                | sky_caves::SkyMobKind::Guardian
                        ));
                    if is_hostile && !hp.is_dead && spos.distance(pos.0) <= sky_caves::AIRSHIP_HARPOON_RANGE {
                        target = Some((e, pos.0));
                        break;
                    }
                }
                if let Some((te, tpos)) = target && ship.fire_harpoon(spos, tpos, time.0) {
                    health_emitter.emit(HealthChangeEvent {
                        entity: te,
                        change: HealthChange {
                            amount: -sky_caves::AIRSHIP_HARPOON_DAMAGE,
                            by: None,
                            cause: Some(DamageSource::Other),
                            time: *time,
                            precise: false,
                            instance: 0,
                        },
                    });
                    misc_chat.emit(ChatEvent {
                        msg: ChatType::Meta.into_msg(Content::Plain(
                            "The sky harpoon hits a target!".to_owned(),
                        )),
                        from_client: false,
                    });
                }
            }
            state.airship_target = target_idx;
            state.airship_next_lightning = next_lightning;
            state.airship = Some(ship);
        }
        // Scheduled trade run: pay the crew when the airship reaches the destination.
        if let Some(mut run) = state.trade_run {
            if let Some(coins) = sky_caves::collect_trade_run_pay(&mut run, time.0) {
                for (pe, _ppos, _player) in (&entities, &positions, &players).join() {
                    if let Some(mut inv) = inventories.get_mut(pe)
                        && let Ok(mut item) = common::comp::Item::new_from_asset("common.items.utility.coins")
                    {
                        let _ = item.set_amount(coins);
                        let _ = inv.push(item);
                    }
                }
                misc_chat.emit(ChatEvent {
                    msg: ChatType::Meta.into_msg(Content::Plain(format!(
                        "Trade run {} arrived! Paid {} coins.",
                        run.route_id, coins
                    ))),
                    from_client: false,
                });
            }
            state.trade_run = Some(run);
        }
        // Sky life group behaviour: scatter from the airship and panic at lightning.
        {
            let ship_pos = state.airship.map(|sh| Vec3::new(sh.pos[0], sh.pos[1], sh.pos[2]));
            for (e, art, pos, vel) in (&entities, &stats, &positions, &mut velocities).join() {
                let Some(art_id) = art.overworld_art.as_deref() else { continue };
                let Some(group) = sky_caves::sky_group(art_id) else { continue };
                if let Some(sp) = ship_pos
                    && let Some(push) = sky_caves::sky_group_scatter(group, pos.0, sp)
                {
                    vel.0 += push * dt.0;
                }
                if let Some(lightning) = sky_caves::SKY_WEATHER.iter().find(|w| {
                    w.kind == sky_caves::SkyWeatherKind::LightningStorm
                        && sky_caves::sky_weather_active(w, time.0)
                }) && let Some(island) = sky_island(lightning.island)
                    && sky_caves::sky_group_panic(
                        group,
                        pos.0,
                        Vec3::new(island.center[0] as f32, island.center[1] as f32, pos.0.z),
                    ).is_some()
                {
                    vel.0 += Vec3::new(0.0, 0.0, 6.0) * dt.0;
                }
                let _ = e;
            }
        }
        // Deep Abyss breach: the invasion starts when a player walks to the
        // breach landing, advances in waves and can be sealed by players.
        let bpos = sky_caves::breach_pos();
        let breach_w = Vec3::new(bpos[0] as f32 + 0.5, bpos[1] as f32 + 0.5, 0.0);
        if !state.invasion_started {
            for (_pe, ppos, _player) in (&entities, &positions, &players).join() {
                let dx = ppos.0.x - breach_w.x;
                let dy = ppos.0.y - breach_w.y;
                if dx * dx + dy * dy <= 20.0 * 20.0 {
                    if state.invasion.start() {
                        state.invasion_started = true;
                        misc_chat.emit(ChatEvent {
                            msg: ChatType::Meta.into_msg(Content::Plain(format!(
                                "{}: wave 1 climbs from the deep!",
                                sky_caves::BREACH_INVASION.name
                            ))),
                            from_client: false,
                        });
                    }
                    break;
                }
            }
        }
        if state.invasion.is_open() {
            let defenders = (&entities, &stats, &positions)
                .join()
                .any(|(_e, s, p)| {
                    let dx = p.0.x - breach_w.x;
                    let dy = p.0.y - breach_w.y;
                    dx * dx + dy * dy <= 20.0 * 20.0
                        && s.overworld_art
                            .as_deref()
                            .and_then(sky_caves::sky_mob)
                            .is_some()
                });
            if let Some(stage) = state.invasion.tick(dt.0 as f32, defenders) {
                let line = match stage {
                    sky_caves::InvasionStage::Wave(n) => {
                        format!("{}: wave {} climbs from the deep!", sky_caves::BREACH_INVASION.name, n)
                    }
                    sky_caves::InvasionStage::Vulnerable => {
                        format!("{}: all waves beaten! Bring cobalt ore to seal the breach.", sky_caves::BREACH_INVASION.name)
                    }
                    sky_caves::InvasionStage::Sealed => {
                        format!("{}: the breach is sealed.", sky_caves::BREACH_INVASION.name)
                    }
                    sky_caves::InvasionStage::Dormant => String::new(),
                };
                if !line.is_empty() {
                    misc_chat.emit(ChatEvent {
                        msg: ChatType::Meta.into_msg(Content::Plain(line)),
                        from_client: false,
                    });
                }
            }
            if let InvasionStage::Wave(_) = state.invasion.stage {
                for (pe, ppos, _player) in (&entities, &positions, &players).join() {
                    let dx = ppos.0.x - breach_w.x;
                    let dy = ppos.0.y - breach_w.y;
                    if dx * dx + dy * dy <= 10.0 * 10.0 {
                        let next = state.lava_next_hit.entry(pe).or_insert(0.0);
                        if time.0 >= *next {
                            *next = time.0 + 1.5;
                            health_emitter.emit(HealthChangeEvent {
                                entity: pe,
                                change: HealthChange {
                                    amount: -6.0,
                                    by: None,
                                    cause: Some(DamageSource::Other),
                                    time: *time,
                                    precise: false,
                                    instance: 0,
                                },
                            });
                        }
                    }
                }
            }
        }
        state.lava_next_hit.retain(|e, _| entities.is_alive(*e));

        // Mine gas pockets and depth-level hazards hurt a player who stands in them once per second.
        for (entity, pos, _player) in (&entities, &positions, &players).join() {
            for mine in &MINES {
                let dps = mine_gas_damage_at(mine, pos.0).or_else(|| {
                    sky_caves::mine_level_hazard_at(mine, pos.0).map(|level| level.hazard_damage)
                });
                let Some(dps) = dps else {
                    continue;
                };
                let next = state.gas_next_hit.entry(entity).or_insert(0.0);
                if time.0 < *next {
                    continue;
                }
                *next = time.0 + 1.0;
                health_emitter.emit(HealthChangeEvent {
                    entity,
                    change: HealthChange {
                        amount: -dps,
                        by: None,
                        cause: Some(DamageSource::Other),
                        time: *time,
                        precise: false,
                        instance: 0,
                    },
                });
                break;
            }
        }
        state.gas_next_hit.retain(|e, _| entities.is_alive(*e));

        // Cave theme hazards hurt a player who steps into the hazard cluster.
        for (entity, pos, _player) in (&entities, &positions, &players).join() {
            for cave in &CAVE_THEMES {
                let Some(hazard) = cave_hazard_hurts(cave, pos.0) else {
                    continue;
                };
                let next = state.hazard_next_hit.entry(entity).or_insert(0.0);
                if time.0 < *next {
                    continue;
                }
                *next = time.0 + 1.5;
                health_emitter.emit(HealthChangeEvent {
                    entity,
                    change: HealthChange {
                        amount: -hazard.damage,
                        by: None,
                        cause: Some(DamageSource::Other),
                        time: *time,
                        precise: false,
                        instance: 0,
                    },
                });
                misc_chat.emit(ChatEvent {
                    msg: ChatType::Meta.into_msg(Content::Plain(format!(
                        "{}: {} ({})",
                        hazard.name, hazard.effect, -hazard.damage
                    ))),
                    from_client: false,
                });
                break;
            }
        }
        state.hazard_next_hit.retain(|e, _| entities.is_alive(*e));

        // Wind rune treasure cache: touch the three runes in order to open the vault.
        for island in &SKY_ISLANDS {
            let Some(feature) = island_feature(island.id, IslandFeatureKind::TreasureCache) else {
                continue;
            };
            let pillars = cache_puzzle_pillars(island, feature);
            for (entity, pos, _player) in (&entities, &positions, &players).join() {
                if state.cache_done.contains(&entity) {
                    continue;
                }
                if (pos.0.z - (island.altitude + 1) as f32).abs() > 3.0 {
                    continue;
                }
                let touched = pillars.iter().position(|p| {
                    let dx = pos.0.x - (p[0] as f32 + 0.5);
                    let dy = pos.0.y - (p[1] as f32 + 0.5);
                    dx * dx + dy * dy <= 4.0
                });
                let Some(index) = touched else {
                    continue;
                };
                let index = index as u8;
                let solved = {
                    let order = state.cache_order.entry(entity).or_default();
                    if order.last().copied() == Some(index) {
                        continue;
                    }
                    if order.len() <= index as usize {
                        order.push(index);
                    } else {
                        order.clear();
                        if index == 0 {
                            order.push(0);
                        }
                    }
                    cache_puzzle_solved(order)
                };
                if solved {
                    for plug in cache_plug_blocks(island, feature) {
                        block_change.set(Vec3::new(plug[0], plug[1], plug[2]), Block::empty());
                    }
                    state.cache_done.insert(entity);
                    state.cache_order.remove(&entity);
                    misc_chat.emit(ChatEvent {
                        msg: ChatType::Meta.into_msg(Content::Plain(format!(
                            "The {} unlocks. The treasure vault is open.", feature.name
                        ))),
                        from_client: false,
                    });
                }
            }
        }
        state.cache_order.retain(|e, _| entities.is_alive(*e));
        state.cache_done.retain(|e| entities.is_alive(*e));

        // Three-phase cave bosses: announce phase changes and strike nearby players.
        for (entity, stats_row, health_row, pos) in (&entities, &stats, &health, &positions).join() {
            let art = stats_row.overworld_art.as_deref();
            let (boss_name, phases) = if let Some(boss) = art.and_then(cave_boss) {
                (boss.name, &boss.phases)
            } else if let Some(boss) = art.and_then(sky_caves::sky_boss) {
                (boss.name, &boss.phases)
            } else {
                continue;
            };
            let phase = if health_row.fraction() > phases[0].health_above {
                0
            } else if health_row.fraction() > phases[1].health_above {
                1
            } else {
                2
            };
            let last = state.boss_phase.entry(entity).or_insert(phase);
            if *last != phase {
                *last = phase;
                misc_chat.emit(ChatEvent {
                    msg: ChatType::Meta.into_msg(Content::Plain(format!(
                        "{} enters phase {}: {}!",
                        boss_name,
                        phase + 1,
                        phases[phase].name
                    ))),
                    from_client: false,
                });
            }
            let next = state.boss_next_hit.entry(entity).or_insert(0.0);
            if time.0 < *next {
                continue;
            }
            let mut target = None;
            for (pe, ppos, _player) in (&entities, &positions, &players).join() {
                let d = (ppos.0 - pos.0).magnitude();
                if d <= 9.0 && target.is_none() {
                    target = Some((pe, ppos.0, d));
                }
            }
            if let Some((pe, ppos, _d)) = target {
                *next = time.0 + 2.5;
                let to = ppos - pos.0;
                health_emitter.emit(HealthChangeEvent {
                    entity: pe,
                    change: HealthChange {
                        amount: -phases[phase].damage,
                        by: None,
                        cause: Some(DamageSource::Other),
                        time: *time,
                        precise: false,
                        instance: 0,
                    },
                });
                if let Some(dir) = to.try_normalized() {
                    knockback_emitter.emit(KnockbackEvent {
                        entity: pe,
                        impulse: dir * 5.0,
                    });
                }
            }
        }
        state.boss_next_hit.retain(|e, _| entities.is_alive(*e));
        state.boss_phase.retain(|e, _| entities.is_alive(*e));

        // Sky predator: the sky stalker dives at gliding players above the
        // clouds and hits them when it gets close.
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
                for (pe, ppos, _player) in (&entities, &positions, &players).join() {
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
                    if let Some(vdir) = vel.0.try_normalized()
                        && vel.0.magnitude() > 26.0
                    {
                        vel.0 = vdir * 26.0;
                    }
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

