//! Server side of the living land: drives the hazard simulations from
//! `common::weather::hazards` on the real world, biome and block data, changes
//! blocks through the normal `BlockChange` path, and applies the weather
//! gameplay effects as buffs.

use std::{collections::HashMap, sync::Arc};

use common::{
    comp,
    comp::buff::{Buff, BuffChange, BuffData, BuffKind, BuffSource, DestInfo},
    event::{BuffEvent, EventBus},
    resources::{DeltaTime, Secs, Time, TimeOfDay},
    terrain::{BiomeKind, Block, BlockKind, SpriteKind, TerrainGrid},
    uid::Uid,
    vol::ReadVol,
    weather::{
        self, Forecast, WeatherCondition,
        hazards::{
            CoastGround, FireEvent, FireSim, FuelKind, GroundSample, TornadoEvent, TornadoGround,
            TornadoSim, TsunamiEvent, TsunamiSim, Vent, VolcanoGround, VolcanoSim, VolcanoSurface,
            survival_effects,
        },
    },
};
use common_ecs::{Origin, Phase, System};
use common_state::BlockChange;
use specs::{Entities, Join, Read, ReadExpect, ReadStorage, Write, WriteExpect};
use vek::*;
use world::World;

/// Local fire grid size in blocks around the player.
const FIRE_SIZE: i32 = 24;
const FIRE_CHAR: Rgb<u8> = Rgb::new(22, 19, 17);

/// Resource holding all active living-land hazard state.
pub struct WorldHazards {
    pub seed: u64,
    fire: LocalFire,
    tornado: TornadoSim,
    tsunami: TsunamiSim,
    volcano: VolcanoSim,
    volcano_overlay: HashMap<Vec2<i32>, f32>,
    #[allow(dead_code)]
    volcano_surface: HashMap<Vec2<i32>, VolcanoSurface>,
    flooded: HashMap<Vec2<i32>, f32>,
    tornado_day: u32,
    tsunami_day: u32,
    day: u32,
    accum: f32,
    initialized: bool,
    tornado_events: u32,
}

impl Default for WorldHazards {
    fn default() -> Self {
        Self {
            seed: 0,
            fire: LocalFire::empty(),
            tornado: TornadoSim::new(0),
            tsunami: TsunamiSim::new(0),
            volcano: VolcanoSim::new(0, Vec::new()),
            volcano_overlay: HashMap::new(),
            volcano_surface: HashMap::new(),
            flooded: HashMap::new(),
            tornado_day: u32::MAX,
            tsunami_day: u32::MAX,
            day: u32::MAX,
            accum: 0.0,
            initialized: false,
            tornado_events: 0,
        }
    }
}

impl WorldHazards {
    pub fn tornado_active(&self) -> bool { self.tornado.active.is_some() }

    pub fn tornado_events(&self) -> u32 { self.tornado_events }

    fn init(&mut self, world: &World) {
        let seed = world.sim().seed as u64;
        self.seed = seed;
        self.tornado = TornadoSim::new(seed);
        self.tsunami = TsunamiSim::new(seed);

        // Find one land volcano (Volcano biome) and one subsea volcano (deep
        // ocean) from the generated world. Both are deterministic for the world.
        let size = world.sim().get_size();
        let mut vents = Vec::new();
        let mut land_vent = None;
        let mut sea_vent = None;
        let step = 4u32;
        let mut cy = 0;
        while cy < size.y {
            let mut cx = 0;
            while cx < size.x {
                if let Some(chunk) = world.sim().get(Vec2::new(cx as i32, cy as i32)) {
                    let biome = chunk.get_biome();
                    let wpos = Vec2::new(cx as i32 * 32 + 16, cy as i32 * 32 + 16);
                    if land_vent.is_none() && biome == BiomeKind::Volcano {
                        land_vent = Some((wpos, chunk.alt));
                    }
                    if sea_vent.is_none()
                        && biome == BiomeKind::Ocean
                        && chunk.alt < world::CONFIG.sea_level as f32 - 12.0
                    {
                        sea_vent = Some((wpos, chunk.alt));
                    }
                }
                cx += step;
            }
            cy += step;
        }
        if let Some((pos, alt)) = land_vent {
            vents.push(Vent::new(pos, alt));
        }
        if let Some((pos, alt)) = sea_vent {
            vents.push(Vent::subsea(pos, alt));
        }
        self.volcano = VolcanoSim::new(seed, vents);
        self.initialized = true;
    }
}

struct SimGround<'a> {
    world: &'a World,
}

impl TornadoGround for SimGround<'_> {
    fn sample(&self, pos: Vec2<f32>) -> GroundSample {
        let wpos = Vec2::new(pos.x.floor() as i32, pos.y.floor() as i32);
        match self.world.sim().get_wpos(wpos) {
            Some(chunk) => GroundSample {
                biome: chunk.get_biome(),
                alt: chunk.alt,
            },
            None => GroundSample {
                biome: BiomeKind::Void,
                alt: 0.0,
            },
        }
    }
}

struct LocalFire {
    center: Vec2<i32>,
    sim: Option<FireSim>,
    originals: Vec<Block>,
    tops: Vec<i32>,
    origin: Vec2<i32>,
}

impl LocalFire {
    fn empty() -> Self {
        Self {
            center: Vec2::zero(),
            sim: None,
            originals: Vec::new(),
            tops: Vec::new(),
            origin: Vec2::zero(),
        }
    }

    fn origin(&self) -> Vec2<i32> { self.origin }

    fn rebuild(&mut self, center: Vec2<i32>, world: &World, terrain: &TerrainGrid, seed: u64) {
        let size = FIRE_SIZE;
        let origin = center - Vec2::new(size / 2, size / 2);
        let mut fuel = Vec::with_capacity((size * size) as usize);
        let mut originals = Vec::with_capacity((size * size) as usize);
        let mut tops = Vec::with_capacity((size * size) as usize);
        for cy in 0..size {
            for cx in 0..size {
                let x = origin.x + cx;
                let y = origin.y + cy;
                let approx = world
                    .sim()
                    .get_wpos(Vec2::new(x, y))
                    .map(|c| c.alt.round() as i32)
                    .unwrap_or(0);
                let mut top_z = approx;
                let mut found = Block::empty();
                let mut kind = FuelKind::None;
                for z in (approx - 10..=approx + 24).rev() {
                    if let Ok(block) = terrain.get(Vec3::new(x, y, z)) {
                        if !block.kind().is_air() {
                            found = *block;
                            top_z = z;
                            kind = match block.kind() {
                                BlockKind::Water => FuelKind::Water,
                                BlockKind::Leaves | BlockKind::Wood | BlockKind::ArtLeaves => {
                                    FuelKind::Tree
                                },
                                BlockKind::Grass => FuelKind::Grass,
                                BlockKind::Misc
                                | BlockKind::RealmBlock
                                | BlockKind::GlowingRealmBlock => FuelKind::Building,
                                _ => FuelKind::None,
                            };
                            if block.get_sprite() == Some(SpriteKind::BonfireMLit) {
                                kind = FuelKind::Building;
                            }
                            break;
                        }
                    }
                }
                fuel.push(kind);
                originals.push(found);
                tops.push(top_z);
            }
        }
        self.center = center;
        self.origin = origin;
        self.originals = originals;
        self.tops = tops;
        self.sim = Some(FireSim::new(Vec2::new(size, size), &fuel, seed ^ 0xF1AE));
    }

    fn index(&self, cell: Vec2<i32>) -> Option<usize> {
        (0..FIRE_SIZE)
            .contains(&cell.x)
            .then_some(())
            .and_then(|()| (0..FIRE_SIZE).contains(&cell.y).then_some(()))
            .map(|()| (cell.y * FIRE_SIZE + cell.x) as usize)
    }

    /// Apply fire events to real blocks. Burned fuel becomes a charred block;
    /// regrown fuel gets its original block back.
    fn apply(&mut self, events: &[FireEvent], changes: &mut BlockChange) {
        let origin = self.origin;
        for event in events {
            match event {
                FireEvent::Charred { pos, fuel } if fuel.is_burnable() => {
                    if let Some(i) = self.index(*pos) {
                        let w = origin + *pos;
                        let z = self.tops[i];
                        changes.try_set(Vec3::new(w.x, w.y, z), Block::new(BlockKind::Rock, FIRE_CHAR));
                    }
                },
                FireEvent::Regrown { pos, .. } => {
                    if let Some(i) = self.index(*pos) {
                        let w = origin + *pos;
                        let z = self.tops[i];
                        if self.originals[i] != Block::empty() {
                            changes.try_set(Vec3::new(w.x, w.y, z), self.originals[i]);
                        }
                    }
                },
                _ => {},
            }
        }
    }
}

struct TerrainCoast<'a> {
    world: &'a World,
    changes: &'a mut BlockChange,
    flooded: &'a mut HashMap<Vec2<i32>, f32>,
}

impl CoastGround for TerrainCoast<'_> {
    fn alt(&self, x: i32, y: i32) -> Option<f32> {
        self.world.sim().get_wpos(Vec2::new(x, y)).map(|c| c.alt)
    }

    fn biome(&self, x: i32, y: i32) -> Option<BiomeKind> {
        self.world
            .sim()
            .get_wpos(Vec2::new(x, y))
            .map(|c| c.get_biome())
    }

    fn sea_level(&self) -> f32 { world::CONFIG.sea_level as f32 }

    fn water(&self, x: i32, y: i32) -> f32 {
        self.flooded
            .get(&Vec2::new(x, y))
            .copied()
            .unwrap_or(self.sea_level())
    }

    fn set_water(&mut self, x: i32, y: i32, level: f32) {
        let key = Vec2::new(x, y);
        let previous = self.water(x, y);
        self.flooded.insert(key, level);
        let sea = self.sea_level();
        let z = level.floor() as i32;
        if level > sea + 0.4 {
            // Flood water block above the coast surface.
            self.changes
                .try_set(Vec3::new(x, y, z.max(1)), Block::water(SpriteKind::Empty));
        } else if previous > sea + 0.4 {
            // Retreat: remove the block the wave put there.
            self.changes
                .try_set(Vec3::new(x, y, previous.floor() as i32), Block::air(SpriteKind::Empty));
        }
    }
}

struct TerrainVolcano<'a> {
    world: &'a World,
    changes: &'a mut BlockChange,
    overlay: &'a mut HashMap<Vec2<i32>, f32>,
    surfaces: &'a mut HashMap<Vec2<i32>, VolcanoSurface>,
}

impl TerrainVolcano<'_> {
    fn surface_block(surface: VolcanoSurface) -> Block {
        match surface {
            VolcanoSurface::Lava => Block::new(BlockKind::Lava, Rgb::new(255, 90, 0)),
            VolcanoSurface::CooledRock => Block::new(BlockKind::Rock, Rgb::new(30, 28, 27)),
            VolcanoSurface::NewLand => Block::new(BlockKind::Rock, Rgb::new(74, 66, 58)),
        }
    }
}

impl VolcanoGround for TerrainVolcano<'_> {
    fn alt(&self, x: i32, y: i32) -> Option<f32> {
        let base = self.world.sim().get_wpos(Vec2::new(x, y)).map(|c| c.alt)?;
        Some(base + self.overlay.get(&Vec2::new(x, y)).copied().unwrap_or(0.0))
    }

    fn set_alt(&mut self, x: i32, y: i32, alt: f32) {
        let Some(chunk) = self.world.sim().get_wpos(Vec2::new(x, y)) else { return };
        let delta = alt - chunk.alt;
        if delta > 0.0 {
            self.overlay.insert(Vec2::new(x, y), delta);
            let z = alt.floor() as i32;
            self.changes
                .try_set(Vec3::new(x, y, z), Block::new(BlockKind::Rock, Rgb::new(48, 42, 39)));
        }
    }

    fn biome(&self, x: i32, y: i32) -> Option<BiomeKind> {
        self.world
            .sim()
            .get_wpos(Vec2::new(x, y))
            .map(|c| c.get_biome())
    }

    fn sea_level(&self) -> f32 { world::CONFIG.sea_level as f32 }

    fn is_water(&self, x: i32, y: i32) -> bool {
        let Some(chunk) = self.world.sim().get_wpos(Vec2::new(x, y)) else { return false };
        matches!(chunk.get_biome(), BiomeKind::Ocean | BiomeKind::Lake)
            || chunk.alt < world::CONFIG.sea_level as f32
    }

    fn set_surface(&mut self, x: i32, y: i32, surface: VolcanoSurface) {
        self.surfaces.insert(Vec2::new(x, y), surface);
        let alt = self.alt(x, y).unwrap_or(0.0);
        let z = alt.floor() as i32;
        self.changes
            .try_set(Vec3::new(x, y, z.max(1)), Self::surface_block(surface));
    }
}

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        Read<'a, TimeOfDay>,
        Read<'a, Time>,
        Read<'a, DeltaTime>,
        ReadExpect<'a, Arc<World>>,
        ReadExpect<'a, TerrainGrid>,
        Write<'a, BlockChange>,
        WriteExpect<'a, WorldHazards>,
        Read<'a, EventBus<BuffEvent>>,
        ReadStorage<'a, comp::Pos>,
        ReadStorage<'a, comp::Stats>,
        ReadStorage<'a, comp::Mass>,
        ReadStorage<'a, Uid>,
    );

    const NAME: &'static str = "weather::hazards";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    #[allow(clippy::too_many_arguments)]
    fn run(
        _job: &mut common_ecs::Job<Self>,
        (
            entities,
            time_of_day,
            time,
            delta_time,
            world,
            terrain,
            mut block_change,
            mut hazards,
            buff_bus,
            positions,
            stats,
            masses,
            uids,
        ): Self::SystemData,
    ) {
        let dt = delta_time.0.clamp(0.0, 0.25);
        if dt <= 0.0 {
            return;
        }
        if !hazards.initialized {
            hazards.init(&world);
        }
        let seed = hazards.seed;
        let now = time_of_day.0;

        // Pick a reference position (first player/entity with a position).
        let reference = (&positions).join().next().map(|p| p.0);
        let Some(reference) = reference else { return };
        let ref_wpos = reference.xy().as_::<i32>();

        let sim_chunk = world.sim().get_wpos(ref_wpos);
        let biome = sim_chunk.map(|c| c.get_biome()).unwrap_or(BiomeKind::Void);
        let altitude = sim_chunk.map(|c| c.alt).unwrap_or(0.0);
        let forecast = Forecast::at_time(seed, biome, altitude, now, 1);
        let today = forecast
            .entries
            .first()
            .cloned()
            .unwrap_or_else(|| Forecast::for_place(seed, 0, biome, altitude, 1).entries[0].clone());
        let condition = today.condition;
        let day = today.day;

        // Per-day rare hazard rolls: tornado and tsunami.
        let ground = SimGround { world: &world };

        if day != hazards.tornado_day {
            hazards.tornado_day = day;
            if condition == WeatherCondition::Storm && biome == BiomeKind::Grassland {
                let cell = Vec2::new(
                    ref_wpos.x / weather::CELL_SIZE as i32,
                    ref_wpos.y / weather::CELL_SIZE as i32,
                );
                let _ = hazards.tornado.maybe_form(day, cell, &ground);
            }
        }
        if hazards.tornado.active.is_some() {
            for event in hazards.tornado.step(dt, &ground) {
                match event {
                    TornadoEvent::SuckedBlock { pos } => {
                        if let Ok(block) = terrain.get(pos) {
                            if block.kind().is_filled() {
                                block_change.try_set(pos, Block::air(SpriteKind::Empty));
                            }
                        }
                    },
                    TornadoEvent::Formed { .. } | TornadoEvent::Dissipated { .. } => {
                        hazards.tornado_events += 1;
                    },
                    _ => {},
                }
            }
        }

        if day != hazards.tsunami_day {
            hazards.tsunami_day = day;
            if condition == WeatherCondition::Storm {
                // Look for a nearby offshore quake origin around the player.
                let sea = world::CONFIG.sea_level as f32;
                let mut origin = None;
                'search: for ring in 1..=8 {
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1)] {
                        let p = ref_wpos + Vec2::new(dx, dy) * ring * 8;
                        if let Some(chunk) = world.sim().get_wpos(p) {
                            if matches!(chunk.get_biome(), BiomeKind::Ocean | BiomeKind::Lake)
                                && chunk.alt < sea
                            {
                                origin = Some(p.as_::<f32>());
                                break 'search;
                            }
                        }
                    }
                }
                if let Some(origin) = origin {
                    let mut coast = TerrainCoast {
                        world: &world,
                        changes: &mut block_change,
                        flooded: &mut hazards.flooded,
                    };
                    let _ = hazards.tsunami.maybe_trigger(day, origin, &coast);
                }
            }
        }
        if hazards.tsunami.active.is_some() {
            let mut coast = TerrainCoast {
                world: &world,
                changes: &mut block_change,
                flooded: &mut hazards.flooded,
            };
            for event in hazards.tsunami.step(dt, &mut coast) {
                if let TsunamiEvent::Finished = event {
                    hazards.flooded.clear();
                }
            }
        }

        // Slow one-second update: fire, volcano and gameplay buffs.
        hazards.accum += dt;
        if hazards.accum < 1.0 {
            return;
        }
        let step_dt = hazards.accum;
        hazards.accum = 0.0;

        // Local fire grid around the player.
        let rebuild = {
            let far = hazards.fire.sim.is_none()
                || (ref_wpos - hazards.fire.center).magnitude_squared() > 64;
            if far {
                hazards.fire.rebuild(ref_wpos, &world, &terrain, seed);
                true
            } else {
                false
            }
        };
        let _ = rebuild;

        let wind = today.to_weather().wind;
        if let Some(sim) = hazards.fire.sim.as_mut() {
            // Lightning and campfires start fires in dry, risky weather.
            let risk = today.fire_risk();
            if risk && sim.burning_count() == 0 {
                let mut target = None;
                for cy in 0..FIRE_SIZE {
                    for cx in 0..FIRE_SIZE {
                        let cell = Vec2::new(cx, cy);
                        let Some(fuel) = sim.fuel_at(cell) else { continue };
                        if fuel == FuelKind::Grass || fuel == FuelKind::Tree {
                            // Deterministic pick from day and position.
                            let hash = (cx as u64).wrapping_mul(73856093)
                                ^ (cy as u64).wrapping_mul(19349663)
                                ^ (day as u64).wrapping_mul(83492791);
                            if hash % 97 == 0 {
                                target = Some(cell);
                                break;
                            }
                        }
                    }
                    if target.is_some() {
                        break;
                    }
                }
                if let Some(cell) = target {
                    let _ = sim.ignite(cell);
                }
            }
            let events = sim.step(step_dt.min(0.5), wind);
            let mut fire = std::mem::replace(&mut hazards.fire, LocalFire::empty());
            fire.apply(&events, &mut block_change);
            hazards.fire = fire;
        }

        // Volcano step and terrain changes (cone growth, lava, new land, ash).
        if !hazards.volcano.vents.is_empty() {
            let mut volcano = std::mem::replace(&mut hazards.volcano, VolcanoSim::new(seed, Vec::new()));
            {
                let mut ground = TerrainVolcano {
                    world: &world,
                    changes: &mut block_change,
                    overlay: &mut hazards.volcano_overlay,
                    surfaces: &mut hazards.volcano_surface,
                };
                let _ = volcano.step(step_dt.min(1.0), &mut ground);
            }
            hazards.volcano = volcano;
        }

        // Gameplay effects for every creature: wet clothes and colds, heat that
        // drains water, fire damage and ash that slows.
        let mut buff_emitter = buff_bus.emitter();
        for (entity, pos, stats, mass, uid) in
            (&entities, &positions, &stats, &masses, uids.maybe()).join()
        {
            let wpos = pos.0.xy().as_::<i32>();
            let Some(chunk) = world.sim().get_wpos(wpos) else { continue };
            let biome = chunk.get_biome();
            let altitude = chunk.alt;
            let forecast = Forecast::at_time(seed, biome, altitude, now, 1);
            let entry = match forecast.entries.first() {
                Some(e) => e,
                None => continue,
            };
            let condition = entry.condition;
            let temperature = entry.temperature_c;

            let in_ash = hazards.volcano.is_ash_at(pos.0.xy());
            let feet = Vec3::new(pos.0.x.floor() as i32, pos.0.y.floor() as i32, pos.0.z.floor() as i32);
            let in_fire = terrain
                .get(feet)
                .ok()
                .is_some_and(|b| b.kind() == BlockKind::Lava);
            let flooded = terrain
                .get(feet)
                .ok()
                .is_some_and(|b| b.kind() == BlockKind::Water)
                || hazards
                    .flooded
                    .get(&wpos)
                    .is_some_and(|level| *level > pos.0.z);

            let fx = survival_effects(condition, temperature, false, in_ash, in_fire, flooded);
            let dest_info = DestInfo {
                stats: Some(stats),
                mass: Some(mass),
            };
            let mut add = |kind: BuffKind, strength: f32| {
                buff_emitter.emit(BuffEvent {
                    entity,
                    buff_change: BuffChange::Add(Buff::new(
                        kind,
                        BuffData::new(strength, Some(Secs(6.0))),
                        Vec::new(),
                        BuffSource::World,
                        *time,
                        dest_info,
                        None,
                        uid.copied(),
                    )),
                });
            };
            if fx.wet {
                add(BuffKind::Wet, 0.5);
            }
            if fx.chilled {
                add(BuffKind::Chilled, 0.35);
            }
            if fx.heat_drain_per_sec > 0.0 {
                add(BuffKind::Heatstroke, 0.5);
            }
            if fx.fire_dps > 0.0 {
                add(BuffKind::Burning, fx.fire_dps);
            }
            if fx.ash_slow > 0.0 {
                add(BuffKind::Winded, 0.4);
            }
        }
    }
}
