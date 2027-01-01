//! Living-land hazard simulations that sit on top of the weather system:
//! forest fires, tornadoes, tsunamis and volcanoes, plus the gameplay effects
//! they and the forecast conditions cause.
//!
//! Everything here is deterministic for a seed and works on small plain grids
//! through traits, so it runs headless in tests and in the server on the real
//! world and block data.

use vek::*;

use super::forecast::{ForecastRng, WeatherCondition, mix_seed};
use crate::terrain::BiomeKind;

/// Maximum fire spread distance between two cells, in blocks (1 = neighbours).
const FIRE_REGROW_SECS: f32 = 120.0;

/// What a fire cell is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FuelKind {
    /// Stone, sand or other non-burnable ground.
    None,
    Grass,
    Tree,
    /// Wood, thatch or other player built blocks.
    Building,
    /// Rivers, lakes and oceans. Water is a firebreak.
    Water,
}

impl FuelKind {
    pub fn is_burnable(self) -> bool {
        matches!(self, FuelKind::Grass | FuelKind::Tree | FuelKind::Building)
    }

    fn burn_secs(self) -> f32 {
        match self {
            FuelKind::Grass => 4.0,
            FuelKind::Tree => 10.0,
            FuelKind::Building => 8.0,
            _ => 0.0,
        }
    }

    fn spread_rate(self) -> f32 {
        match self {
            FuelKind::Grass => 1.3,
            FuelKind::Tree => 0.55,
            FuelKind::Building => 0.45,
            _ => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum FireCell {
    Unburned(FuelKind),
    Burning { fuel: FuelKind, remaining: f32, spread_timer: f32 },
    Charred { fuel: FuelKind, regrow: f32 },
}

/// Events a fire simulation reports so the server can change real blocks,
/// damage mobs and buildings, and play sounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FireEvent {
    Ignited { pos: Vec2<i32> },
    Spread { from: Vec2<i32>, to: Vec2<i32> },
    Charred { pos: Vec2<i32>, fuel: FuelKind },
    Regrown { pos: Vec2<i32>, fuel: FuelKind },
}

/// Deterministic forest fire on a 2D grid.
///
/// Fire spreads only to burnable neighbour cells, faster downwind, and never
/// crosses water. Burned cells become charred blocks and regrow after a delay.
pub struct FireSim {
    size: Vec2<i32>,
    cells: Vec<FireCell>,
    rng: ForecastRng,
    pub burned_total: u32,
    pub regrown_total: u32,
}

impl FireSim {
    pub fn new(size: Vec2<i32>, fuel: &[FuelKind], seed: u64) -> Self {
        let count = (size.x.max(0) * size.y.max(0)) as usize;
        let mut cells = Vec::with_capacity(count);
        for i in 0..count {
            cells.push(FireCell::Unburned(fuel.get(i).copied().unwrap_or(FuelKind::None)));
        }
        Self {
            size,
            cells,
            rng: ForecastRng::new(seed),
            burned_total: 0,
            regrown_total: 0,
        }
    }

    pub fn size(&self) -> Vec2<i32> { self.size }

    fn idx(&self, pos: Vec2<i32>) -> Option<usize> {
        (0..self.size.x)
            .contains(&pos.x)
            .then_some(())
            .and_then(|()| (0..self.size.y).contains(&pos.y).then_some(()))
            .map(|()| (pos.y * self.size.x + pos.x) as usize)
    }

    pub fn fuel_at(&self, pos: Vec2<i32>) -> Option<FuelKind> {
        let idx = self.idx(pos)?;
        Some(match self.cells[idx] {
            FireCell::Unburned(f) | FireCell::Burning { fuel: f, .. } | FireCell::Charred { fuel: f, .. } => f,
        })
    }

    pub fn is_burning(&self, pos: Vec2<i32>) -> bool {
        self.idx(pos)
            .is_some_and(|i| matches!(self.cells[i], FireCell::Burning { .. }))
    }

    pub fn is_charred(&self, pos: Vec2<i32>) -> bool {
        self.idx(pos)
            .is_some_and(|i| matches!(self.cells[i], FireCell::Charred { .. }))
    }

    pub fn burning_count(&self) -> usize {
        self.cells
            .iter()
            .filter(|c| matches!(c, FireCell::Burning { .. }))
            .count()
    }

    pub fn charred_count(&self) -> usize {
        self.cells
            .iter()
            .filter(|c| matches!(c, FireCell::Charred { .. }))
            .count()
    }

    /// Start a fire at a cell. Fails on water, stone, charred or burning cells.
    pub fn ignite(&mut self, pos: Vec2<i32>) -> bool {
        let Some(idx) = self.idx(pos) else { return false };
        match self.cells[idx] {
            FireCell::Unburned(fuel) if fuel.is_burnable() => {
                self.cells[idx] = FireCell::Burning {
                    fuel,
                    remaining: fuel.burn_secs(),
                    spread_timer: 0.0,
                };
                true
            },
            _ => false,
        }
    }

    /// Advance the fire by `dt` seconds. `wind` is the local wind velocity.
    pub fn step(&mut self, dt: f32, wind: Vec2<f32>) -> Vec<FireEvent> {
        let mut events = Vec::new();
        let wind_speed = wind.magnitude();
        let wind_dir = if wind_speed > 0.01 { wind / wind_speed } else { Vec2::zero() };
        let wind_bonus = (wind_speed / 20.0).min(1.0);

        // Collect burning cells first so newly lit cells start burning next tick.
        let mut burning = Vec::new();
        for y in 0..self.size.y {
            for x in 0..self.size.x {
                let pos = Vec2::new(x, y);
                let idx = (y * self.size.x + x) as usize;
                if matches!(self.cells[idx], FireCell::Burning { .. }) {
                    burning.push((pos, idx));
                }
            }
        }

        for (pos, idx) in burning {
            let FireCell::Burning { fuel, .. } = self.cells[idx] else { continue };
            let rate = fuel.spread_rate();
            let mut charred = false;
            let mut spread_attempts: Vec<Vec2<i32>> = Vec::new();

            if let FireCell::Burning { remaining, spread_timer, .. } = &mut self.cells[idx] {
                *remaining -= dt;
                *spread_timer += dt * rate * (1.0 + wind_bonus * 0.8);
                if *remaining <= 0.0 {
                    charred = true;
                } else if *spread_timer >= 1.0 {
                    *spread_timer -= 1.0;
                    // Pick a downwind-biased direction. 8 neighbours in a fixed
                    // order keeps this deterministic.
                    const DIRS: [(i32, i32); 8] = [
                        (1, 0),
                        (1, 1),
                        (0, 1),
                        (-1, 1),
                        (-1, 0),
                        (-1, -1),
                        (0, -1),
                        (1, -1),
                    ];
                    let mut total = 0.0;
                    let mut weights = [0.0f32; 8];
                    for (i, (dx, dy)) in DIRS.iter().enumerate() {
                        let dir = Vec2::new(*dx as f32, *dy as f32).normalized();
                        let align = dir.dot(wind_dir).max(0.0);
                        let weight = 0.12 + align * (0.6 + wind_bonus * 1.2);
                        weights[i] = weight;
                        total += weight;
                    }
                    let mut roll = self.rng.next_f32() * total;
                    for (i, weight) in weights.iter().enumerate() {
                        roll -= *weight;
                        if roll <= 0.0 {
                            spread_attempts
                                .push(pos + Vec2::new(DIRS[i].0, DIRS[i].1));
                            break;
                        }
                    }
                }
            }

            if charred {
                // Charred trees turn into charred blocks. Grass also burns to
                // charred ground so the fire leaves a clear scar.
                self.cells[idx] = FireCell::Charred {
                    fuel,
                    regrow: FIRE_REGROW_SECS,
                };
                self.burned_total += 1;
                events.push(FireEvent::Charred { pos, fuel });
            }

            for target in spread_attempts {
                if let Some(tidx) = self.idx(target) {
                    if let FireCell::Unburned(tfuel) = self.cells[tidx] {
                        if tfuel.is_burnable() {
                            self.cells[tidx] = FireCell::Burning {
                                fuel: tfuel,
                                remaining: tfuel.burn_secs(),
                                spread_timer: 0.0,
                            };
                            events.push(FireEvent::Spread { from: pos, to: target });
                        }
                    }
                }
            }
        }

        // Regrow charred cells over time.
        for y in 0..self.size.y {
            for x in 0..self.size.x {
                let idx = (y * self.size.x + x) as usize;
                let regrow = match &mut self.cells[idx] {
                    FireCell::Charred { fuel, regrow } => {
                        *regrow -= dt;
                        Some(*fuel)
                    },
                    _ => None,
                };
                if let Some(fuel) = regrow {
                    let ready = matches!(self.cells[idx], FireCell::Charred { regrow, .. } if regrow <= 0.0);
                    if ready {
                        self.cells[idx] = FireCell::Unburned(fuel);
                        self.regrown_total += 1;
                        events.push(FireEvent::Regrown {
                            pos: Vec2::new(x, y),
                            fuel,
                        });
                    }
                }
            }
        }

        events
    }
}

// ---------------------------------------------------------------------------
// Tornado
// ---------------------------------------------------------------------------

/// A tornado in the world. Rare, forms on flat grassland during storms.
#[derive(Clone, Debug, PartialEq)]
pub struct Tornado {
    pub pos: Vec2<f32>,
    pub vel: Vec2<f32>,
    /// 0..1 strength. Controls funnel width, suck power and roar volume.
    pub strength: f32,
    pub radius: f32,
    pub height: f32,
    pub age: f32,
    pub ttl: f32,
    pub spin: f32,
    suck_timer: f32,
    roar_timer: f32,
}

impl Tornado {
    /// Geometry of the visible funnel for the renderer.
    pub fn funnel(&self) -> FunnelGeometry {
        let sway = Vec2::new(
            (self.age * 0.7 + self.spin).sin(),
            (self.age * 0.5 + self.spin).cos(),
        ) * (self.radius * 0.4 * self.strength);
        let base = Vec3::new(self.pos.x, self.pos.y, 0.0);
        FunnelGeometry {
            base,
            top: Vec3::new(self.pos.x + sway.x, self.pos.y + sway.y, self.height),
            base_radius: self.radius * 0.28,
            top_radius: self.radius * 1.1,
            height: self.height,
            spin: self.spin + self.age * 6.0,
        }
    }

    /// Is the funnel still alive for the given lifetime envelope?
    fn intensity(&self) -> f32 {
        let fade_in = (self.age / 6.0).clamp(0.2, 1.0);
        let fade_out = ((self.ttl - self.age) / 12.0).clamp(0.0, 1.0);
        self.strength * fade_in.min(fade_out)
    }
}

/// Visible funnel data for particles and geometry rendering.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FunnelGeometry {
    pub base: Vec3<f32>,
    pub top: Vec3<f32>,
    pub base_radius: f32,
    pub top_radius: f32,
    pub height: f32,
    pub spin: f32,
}

/// 3D audio for the tornado roar. The server sends this with the tornado
/// state; the client positions the sound at `pos` and scales volume with gain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TornadoAudio {
    pub pos: Vec3<f32>,
    pub gain: f32,
    pub pitch: f32,
}

/// Ground sample for tornado formation and movement checks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundSample {
    pub biome: BiomeKind,
    pub alt: f32,
}

pub trait TornadoGround {
    fn sample(&self, pos: Vec2<f32>) -> GroundSample;
}

pub trait CoastGround {
    fn alt(&self, x: i32, y: i32) -> Option<f32>;
    fn biome(&self, x: i32, y: i32) -> Option<BiomeKind>;
    fn sea_level(&self) -> f32;
    /// Current water surface level at a cell.
    fn water(&self, x: i32, y: i32) -> f32;
    fn set_water(&mut self, x: i32, y: i32, level: f32);
}

/// Events the tornado simulation emits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TornadoEvent {
    /// A funnel touched down.
    Formed { pos: Vec2<f32>, strength: f32 },
    /// Warning roar before touch down.
    Warning { pos: Vec2<f32> },
    /// A block was torn up at `pos` (block position in world coords).
    SuckedBlock { pos: Vec3<i32> },
    /// A loose item was pulled into the funnel.
    SuckedItem { pos: Vec3<f32>, ordinal: u32 },
    /// Roar for 3D audio.
    Roar { pos: Vec3<f32>, intensity: f32 },
    /// Funnel died out.
    Dissipated { pos: Vec2<f32> },
}

/// Tornado simulation. At most one funnel is active at a time; formation is
/// rare and deterministic for a seed and day.
pub struct TornadoSim {
    rng: ForecastRng,
    seed: u64,
    pub active: Option<Tornado>,
    pub formed_count: u32,
    pub dispersed_count: u32,
    item_ordinal: u32,
}

impl TornadoSim {
    pub fn new(seed: u64) -> Self {
        let rng = ForecastRng::new(seed ^ 0x70A7_0A4D_0);
        Self {
            rng,
            seed,
            active: None,
            formed_count: 0,
            dispersed_count: 0,
            item_ordinal: 0,
        }
    }

    /// Deterministic roll for a storm cell on a day. Returns a tornado if the
    /// cell is flat grassland and the rare roll succeeds.
    pub fn maybe_form(
        &mut self,
        day: u32,
        cell: Vec2<i32>,
        ground: &dyn TornadoGround,
    ) -> Option<TornadoEvent> {
        if self.active.is_some() {
            return None;
        }
        let mut roll = ForecastRng::new(mix_seed(self.seed, day, 0x70A).wrapping_add(cell.x as u64))
            .wrapping_next();
        // 6% of storm rolls in flat grassland produce a tornado.
        if !roll.chance(0.06) {
            return None;
        }
        let center = cell.as_::<f32>() * 2560.0 + 1280.0;
        // Flat grassland: every sample within 48 blocks must be grassland and
        // the height spread must be under 2 blocks.
        let mut min_alt = f32::INFINITY;
        let mut max_alt = f32::NEG_INFINITY;
        for (dx, dy) in [(0.0, 0.0), (-48.0, 0.0), (48.0, 0.0), (0.0, -48.0), (0.0, 48.0)] {
            let sample = ground.sample(center + Vec2::new(dx, dy));
            if sample.biome != BiomeKind::Grassland {
                return None;
            }
            min_alt = min_alt.min(sample.alt);
            max_alt = max_alt.max(sample.alt);
        }
        if max_alt - min_alt > 2.0 {
            return None;
        }
        let strength = roll.range(0.55, 1.0);
        let radius = 10.0 + strength * 14.0;
        let height = 140.0 + strength * 110.0;
        let ttl = roll.range(90.0, 180.0);
        let angle = roll.range(0.0, std::f32::consts::TAU);
        let speed = 4.0 + strength * 5.0;
        let tornado = Tornado {
            pos: center,
            vel: Vec2::new(angle.cos(), angle.sin()) * speed,
            strength,
            radius,
            height,
            age: 0.0,
            ttl,
            spin: roll.range(0.0, std::f32::consts::TAU),
            suck_timer: 0.4,
            roar_timer: 0.0,
        };
        let pos = tornado.pos;
        self.active = Some(tornado);
        self.formed_count += 1;
        Some(TornadoEvent::Formed { pos, strength })
    }

    /// Advance the active tornado by `dt` seconds.
    pub fn step(&mut self, dt: f32, ground: &dyn TornadoGround) -> Vec<TornadoEvent> {
        let mut events = Vec::new();
        let Some(mut tornado) = self.active.take() else { return events };
        tornado.age += dt;

        // Steer gently along stronger wind over open ground.
        let sample = ground.sample(tornado.pos);
        let steer = Vec2::new((tornado.age * 0.13).sin(), (tornado.age * 0.17).cos()) * 0.6;
        let speed = tornado.vel.magnitude();
        tornado.vel = if speed > 0.01 {
            (tornado.vel / speed + steer * dt).normalized() * speed
        } else {
            tornado.vel
        };
        tornado.pos += tornado.vel * dt;

        // Roar, louder as the funnel intensifies. This drives 3D audio.
        tornado.roar_timer -= dt;
        if tornado.roar_timer <= 0.0 {
            tornado.roar_timer = 0.75;
            let intensity = tornado.intensity();
            events.push(TornadoEvent::Roar {
                pos: Vec3::new(tornado.pos.x, tornado.pos.y, sample.alt + 10.0),
                intensity,
            });
        }

        // Suck up blocks and loose items inside the funnel radius.
        tornado.suck_timer -= dt;
        if tornado.suck_timer <= 0.0 {
            tornado.suck_timer = 0.35;
            let radius = tornado.radius * tornado.strength;
            let angle = self.rng.range(0.0, std::f32::consts::TAU);
            let dist = self.rng.range(0.0, radius);
            let offset = Vec2::new(angle.cos(), angle.sin()) * dist;
            let target = tornado.pos + offset;
            let alt = ground.sample(target).alt;
            let block_pos = Vec3::new(target.x.floor() as i32, target.y.floor() as i32, (alt - 1.0).floor() as i32);
            events.push(TornadoEvent::SuckedBlock { pos: block_pos });
            if self.rng.chance(0.35) {
                self.item_ordinal += 1;
                events.push(TornadoEvent::SuckedItem {
                    pos: Vec3::new(target.x, target.y, alt + 1.0),
                    ordinal: self.item_ordinal,
                });
            }
        }

        if tornado.age >= tornado.ttl {
            self.active = None;
            self.dispersed_count += 1;
            events.push(TornadoEvent::Dissipated { pos: tornado.pos });
        } else {
            self.active = Some(tornado);
        }
        events
    }

    /// 3D audio state for the active funnel, if any.
    pub fn audio(&self) -> Option<TornadoAudio> {
        let tornado = self.active.as_ref()?;
        let gain = tornado.intensity();
        Some(TornadoAudio {
            pos: Vec3::new(tornado.pos.x, tornado.pos.y, 20.0 + tornado.height * 0.3),
            gain,
            pitch: 0.8 + gain * 0.4,
        })
    }

    /// Funnel geometry for rendering, if a tornado is active.
    pub fn funnel(&self) -> Option<FunnelGeometry> { self.active.as_ref().map(Tornado::funnel) }
}

impl ForecastRng {
    fn wrapping_next(mut self) -> Self {
        self.next_u64();
        self
    }
}

// ---------------------------------------------------------------------------
// Tsunami
// ---------------------------------------------------------------------------

/// Phase of a tsunami. A tsunami starts with a warning roar, rolls to the
/// coast, floods low land, then retreats and lowers the water again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TsunamiPhase {
    Warning,
    Rolling,
    Flooding,
    Retreating,
    Finished,
}

#[derive(Clone, Debug)]
pub struct Tsunami {
    pub origin: Vec2<f32>,
    /// Unit vector from the offshore quake toward the coast.
    pub direction: Vec2<f32>,
    pub wave_height: f32,
    pub phase: TsunamiPhase,
    pub age: f32,
    pub front: f32,
    pub coast_distance: f32,
    pub coast_center: Vec2<i32>,
    /// Cells flooded so far, with their original water level.
    raised: Vec<(Vec2<i32>, f32)>,
    /// Candidates to flood, in order from the coast inland.
    pending: Vec<(Vec2<i32>, f32)>,
    width: i32,
    sea_level: f32,
    sound_timer: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TsunamiEvent {
    /// Offshore sea quake started the wave.
    Quake { pos: Vec2<f32> },
    /// Long warning roar before the wave lands.
    WarningRoar { pos: Vec3<f32> },
    /// Rolling wave sound for 3D audio.
    WaveSound { pos: Vec3<f32>, gain: f32 },
    /// A cell is raised by flood water.
    Flood { pos: Vec2<i32>, water_level: f32 },
    /// Flood water lowers back at a cell.
    Retreat { pos: Vec2<i32>, water_level: f32 },
    /// The tsunami is over.
    Finished,
}

/// Tsunami simulation. Triggered by an offshore sea quake.
pub struct TsunamiSim {
    seed: u64,
    pub active: Option<Tsunami>,
    pub triggered_count: u32,
    pub finished_count: u32,
}

impl TsunamiSim {
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            active: None,
            triggered_count: 0,
            finished_count: 0,
        }
    }

    /// Deterministic rare roll for an offshore sea quake on a day.
    pub fn maybe_trigger(
        &mut self,
        day: u32,
        origin: Vec2<f32>,
        ground: &dyn CoastGround,
    ) -> Option<TsunamiEvent> {
        if self.active.is_some() {
            return None;
        }
        let mut rng = ForecastRng::new(mix_seed(self.seed, day, 0x75A));
        if !rng.chance(0.03) {
            return None;
        }
        self.trigger(origin, ground)
    }

    /// Start a tsunami from an offshore sea quake at `origin`. The wave rolls
    /// toward the nearest coast.
    pub fn trigger(&mut self, origin: Vec2<f32>, ground: &dyn CoastGround) -> Option<TsunamiEvent> {
        if self.active.is_some() {
            return None;
        }
        let ox = origin.x.floor() as i32;
        let oy = origin.y.floor() as i32;
        let sea_level = ground.sea_level();
        let origin_alt = ground.alt(ox, oy)?;
        // The quake must be offshore: under water and in an ocean or lake.
        if origin_alt >= sea_level {
            return None;
        }
        if !matches!(ground.biome(ox, oy), Some(BiomeKind::Ocean | BiomeKind::Lake)) {
            return None;
        }

        // Find the nearest coast by probing in eight directions. A tsunami
        // rolls from the offshore quake toward that coast.
        let mut direction = Vec2::unit_x();
        let mut coast: Option<(f32, Vec2<i32>)> = None;
        const PROBE_DIRS: [(f32, f32); 8] = [
            (1.0, 0.0),
            (-1.0, 0.0),
            (0.0, 1.0),
            (0.0, -1.0),
            (0.7071, 0.7071),
            (-0.7071, 0.7071),
            (0.7071, -0.7071),
            (-0.7071, -0.7071),
        ];
        for (dx, dy) in PROBE_DIRS {
            let dir = Vec2::new(dx, dy);
            for step in 1..256 {
                let dist = step as f32 * 2.0;
                let probe = origin + dir * dist;
                let px = probe.x.floor() as i32;
                let py = probe.y.floor() as i32;
                let Some(alt) = ground.alt(px, py) else { break };
                if alt >= sea_level {
                    if coast.is_none_or(|(best, _)| dist < best) {
                        coast = Some((dist, Vec2::new(px, py)));
                        direction = dir;
                    }
                    break;
                }
            }
        }
        let (coast_distance, coast_center) = coast?;

        let wave_height = rng_height(self.seed, day_from_origin(ox, oy));
        let width = 14;
        let perpendicular = Vec2::new(-direction.y, direction.x);

        // Collect low land cells along the coast that the wave can flood.
        let mut pending: Vec<(Vec2<i32>, f32)> = Vec::new();
        let inland_limit = 12;
        for along in 0..=inland_limit {
            for lateral in -width..=width {
                let p = coast_center.as_::<f32>()
                    + direction * along as f32
                    + perpendicular * lateral as f32;
                let cx = p.x.floor() as i32;
                let cy = p.y.floor() as i32;
                let Some(alt) = ground.alt(cx, cy) else { continue };
                if alt >= sea_level + wave_height {
                    continue;
                }
                // Water cells are part of the wave, not flooded land, but we
                // still raise their surface so the wave rolls up the coast.
                let depth = (sea_level + wave_height - alt).max(0.0);
                let taper = 1.0 - (along as f32 / (inland_limit as f32 + 1.0)) * 0.7;
                let level = (sea_level - 0.5).max(alt) + depth * taper;
                pending.push((Vec2::new(cx, cy), level));
            }
        }
        if pending.is_empty() {
            return None;
        }

        self.triggered_count += 1;
        self.active = Some(Tsunami {
            origin,
            direction,
            wave_height,
            phase: TsunamiPhase::Warning,
            age: 0.0,
            front: 0.0,
            coast_distance,
            coast_center,
            raised: Vec::new(),
            pending,
            width,
            sea_level,
            sound_timer: 0.0,
        });
        Some(TsunamiEvent::Quake { pos: origin })
    }

    pub fn step(&mut self, dt: f32, ground: &mut dyn CoastGround) -> Vec<TsunamiEvent> {
        let mut events = Vec::new();
        let Some(mut wave) = self.active.take() else { return events };
        wave.age += dt;
        wave.sound_timer -= dt;

        match wave.phase {
            TsunamiPhase::Warning => {
                if wave.age <= dt + 0.0001 {
                    events.push(TsunamiEvent::WarningRoar {
                        pos: Vec3::new(wave.origin.x, wave.origin.y, ground.sea_level() + 4.0),
                    });
                }
                if wave.age >= 5.0 {
                    wave.phase = TsunamiPhase::Rolling;
                }
            },
            TsunamiPhase::Rolling => {
                let speed = 18.0;
                wave.front += speed * dt;
                if wave.sound_timer <= 0.0 {
                    wave.sound_timer = 1.0;
                    let p = wave.origin + wave.direction * wave.front.min(wave.coast_distance);
                    let gain = (0.4 + wave.wave_height * 0.1).min(1.0);
                    events.push(TsunamiEvent::WaveSound {
                        pos: Vec3::new(p.x, p.y, ground.sea_level() + 1.0),
                        gain,
                    });
                }
                if wave.front >= wave.coast_distance {
                    wave.phase = TsunamiPhase::Flooding;
                }
            },
            TsunamiPhase::Flooding => {
                // Raise a band of cells each step, from the coast inland.
                let per_step = 6usize;
                let take = per_step.min(wave.pending.len());
                for _ in 0..take {
                    if let Some((pos, level)) = wave.pending.pop() {
                        // pop gives the farthest cells first; reverse order
                        // does not matter for flooding.
                        let before = ground.water(pos.x, pos.y);
                        let raised_level = level.max(before);
                        ground.set_water(pos.x, pos.y, raised_level);
                        wave.raised.push((pos, before));
                        events.push(TsunamiEvent::Flood {
                            pos,
                            water_level: raised_level,
                        });
                    }
                }
                if wave.pending.is_empty() {
                    wave.phase = TsunamiPhase::Retreating;
                    wave.age = 0.0;
                }
            },
            TsunamiPhase::Retreating => {
                // Lower the water back to its original level over 10 seconds.
                let per_step = 6usize;
                let take = per_step.min(wave.raised.len());
                for _ in 0..take {
                    if let Some((pos, original)) = wave.raised.pop() {
                        let current = ground.water(pos.x, pos.y);
                        let next = (current - 0.35).max(original);
                        ground.set_water(pos.x, pos.y, next);
                        if next <= original + 0.001 {
                            events.push(TsunamiEvent::Retreat {
                                pos,
                                water_level: next,
                            });
                        } else {
                            // Keep lowering on the next step.
                            wave.raised.insert(0, (pos, original));
                        }
                    }
                }
                if wave.raised.is_empty() {
                    wave.phase = TsunamiPhase::Finished;
                }
            },
            TsunamiPhase::Finished => {
                self.finished_count += 1;
                events.push(TsunamiEvent::Finished);
                return events;
            },
        }

        self.active = Some(wave);
        events
    }

    /// Current wave surface height at the coast (for rendering), if active.
    pub fn wave_surface(&self) -> Option<(Vec2<f32>, f32)> {
        let wave = self.active.as_ref()?;
        let at = wave.origin + wave.direction * wave.front.min(wave.coast_distance);
        Some((at, wave.sea_level + wave.wave_height))
    }
}

fn day_from_origin(x: i32, y: i32) -> u32 { (x.unsigned_abs().wrapping_mul(31) ^ y.unsigned_abs()) % 97 }

fn rng_height(seed: u64, day: u32) -> f32 {
    let mut rng = ForecastRng::new(mix_seed(seed, day, 0x1157));
    rng.range(4.0, 14.0)
}

// ---------------------------------------------------------------------------
// Volcano
// ---------------------------------------------------------------------------

/// What a volcano leaves on the surface of a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolcanoSurface {
    Lava,
    CooledRock,
    /// New land that rose above the sea.
    NewLand,
}

/// A volcanic vent. Vents build a cone, erupt and send lava downhill.
#[derive(Clone, Debug, PartialEq)]
pub struct Vent {
    pub pos: Vec2<i32>,
    pub base_alt: f32,
    pub cone_height: f32,
    /// 0..1 pressure. Eruption happens when it reaches 1.
    pub magma: f32,
    pub is_subsea: bool,
    pub eruption_count: u32,
    pub magma_rate: f32,
}

impl Vent {
    pub fn new(pos: Vec2<i32>, base_alt: f32) -> Self {
        Self {
            pos,
            base_alt,
            cone_height: 0.0,
            magma: 0.2,
            is_subsea: false,
            eruption_count: 0,
            magma_rate: 0.02,
        }
    }

    pub fn subsea(pos: Vec2<i32>, base_alt: f32) -> Self {
        Self {
            is_subsea: true,
            ..Self::new(pos, base_alt)
        }
    }

    /// Current summit height.
    pub fn summit_alt(&self) -> f32 { self.base_alt + self.cone_height }
}

pub trait VolcanoGround {
    fn alt(&self, x: i32, y: i32) -> Option<f32>;
    fn set_alt(&mut self, x: i32, y: i32, alt: f32);
    fn biome(&self, x: i32, y: i32) -> Option<BiomeKind>;
    fn sea_level(&self) -> f32;
    fn is_water(&self, x: i32, y: i32) -> bool;
    fn set_surface(&mut self, x: i32, y: i32, surface: VolcanoSurface);
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LavaCell {
    pos: Vec2<i32>,
    remaining: f32,
    altitude: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct AshCloud {
    pos: Vec2<i32>,
    radius: f32,
    remaining: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VolcanoEvent {
    Eruption { pos: Vec2<i32>, power: f32 },
    LavaFlow { from: Vec2<i32>, to: Vec2<i32>, altitude: f32 },
    AshFall { pos: Vec2<i32>, radius: f32 },
    /// Lava cooled in water and made new land above the sea.
    NewLand { pos: Vec2<i32>, altitude: f32 },
    Cooled { pos: Vec2<i32> },
}

/// Volcano simulation for one or more vents, including one subsea volcano.
pub struct VolcanoSim {
    seed: u64,
    rng: ForecastRng,
    pub vents: Vec<Vent>,
    lava: Vec<LavaCell>,
    ash: Vec<AshCloud>,
    pub land_added: u32,
    pub eruptions: u32,
}

impl VolcanoSim {
    pub fn new(seed: u64, vents: Vec<Vent>) -> Self {
        Self {
            seed,
            rng: ForecastRng::new(seed ^ 0x0A5A),
            vents,
            lava: Vec::new(),
            ash: Vec::new(),
            land_added: 0,
            eruptions: 0,
        }
    }

    pub fn is_ash_at(&self, pos: Vec2<f32>) -> bool {
        self.ash.iter().any(|cloud| {
            (pos - cloud.pos.as_::<f32>()).magnitude_squared() <= cloud.radius * cloud.radius
        })
    }

    pub fn ash_radius(&self) -> f32 {
        self.ash.iter().map(|c| c.radius).fold(0.0, f32::max)
    }

    pub fn lava_cells(&self) -> Vec<Vec2<i32>> { self.lava.iter().map(|c| c.pos).collect() }

    pub fn lava_count(&self) -> usize { self.lava.len() }

    /// Force the next vent (or a given vent) to erupt on its next step.
    pub fn force_erupt(&mut self, vent_index: usize) -> bool {
        if let Some(vent) = self.vents.get_mut(vent_index) {
            vent.magma = 1.0;
            true
        } else {
            false
        }
    }

    /// Advance vents, lava and ash by `dt` seconds.
    pub fn step(&mut self, dt: f32, ground: &mut dyn VolcanoGround) -> Vec<VolcanoEvent> {
        let mut events = Vec::new();

        // Vents build pressure and erupt.
        for i in 0..self.vents.len() {
            let vent = self.vents[i].clone();
            let mut magma = vent.magma + vent.magma_rate * dt;
            if magma >= 1.0 {
                magma = 0.0;
                self.vents[i].magma = magma;
                self.vents[i].eruption_count += 1;
                let pos = vent.pos;
                let base_alt = self.vents[i].summit_alt().max(vent.base_alt);
                let growth = 2.5 + vent.cone_height * 0.05;
                let cone_radius = 5.0 + vent.cone_height * 0.35;
                self.vents[i].cone_height += growth;
                self.eruptions += 1;

                // Grow the cone around the vent. This is how the land changes:
                // every cell inside the cone profile rises, and a subsea cone
                // breaches the surface to make new land.
                let sea_level = ground.sea_level();
                let r = cone_radius.ceil() as i32;
                for dy in -r..=r {
                    for dx in -r..=r {
                        let dist = ((dx * dx + dy * dy) as f32).sqrt();
                        if dist > cone_radius {
                            continue;
                        }
                        let x = pos.x + dx;
                        let y = pos.y + dy;
                        let Some(alt) = ground.alt(x, y) else { continue };
                        let profile = (1.0 - dist / cone_radius).powi(2) * growth;
                        if profile <= 0.0 {
                            continue;
                        }
                        let new_alt = alt + profile;
                        ground.set_alt(x, y, new_alt);
                        if vent.is_subsea && alt <= sea_level && new_alt > sea_level {
                            ground.set_surface(x, y, VolcanoSurface::NewLand);
                            self.land_added += 1;
                            events.push(VolcanoEvent::NewLand {
                                pos: Vec2::new(x, y),
                                altitude: new_alt,
                            });
                        }
                    }
                }

                // Lava bursts from the summit and flows downhill.
                let summit = ground
                    .alt(pos.x, pos.y)
                    .unwrap_or(base_alt)
                    .max(self.vents[i].summit_alt());
                let flow_len = 18;
                self.emit_lava_flow(pos, summit, flow_len, ground, &mut events);

                // Ash falls around the vent.
                let radius = 20.0 + self.vents[i].cone_height;
                self.ash.push(AshCloud {
                    pos,
                    radius,
                    remaining: 30.0,
                });
                events.push(VolcanoEvent::AshFall { pos, radius });
                events.push(VolcanoEvent::Eruption {
                    pos,
                    power: self.vents[i].cone_height,
                });
                self.vents[i].magma = magma;
            } else {
                self.vents[i].magma = magma;
            }
        }

        // Existing lava cools and creeps further downhill.
        let mut next_lava: Vec<LavaCell> = Vec::with_capacity(self.lava.len());
        let mut extensions: Vec<(Vec2<i32>, Vec2<i32>)> = Vec::new();
        let old_lava = std::mem::take(&mut self.lava);
        for lava in old_lava {
            if lava.remaining <= 0.0 {
                ground.set_surface(lava.pos.x, lava.pos.y, VolcanoSurface::CooledRock);
                events.push(VolcanoEvent::Cooled { pos: lava.pos });
                continue;
            }
            if let Some(next) = self.downhill(lava.pos, lava.altitude, ground) {
                // Lava only creeps if the neighbour is lower.
                if self.rng.chance(0.18 * dt * 60.0) {
                    extensions.push((lava.pos, next));
                }
            }
            next_lava.push(LavaCell {
                pos: lava.pos,
                remaining: lava.remaining - dt,
                altitude: ground.alt(lava.pos.x, lava.pos.y).unwrap_or(lava.altitude),
            });
        }
        for (from, pos) in extensions {
            if next_lava.len() >= 512 {
                break;
            }
            if let Some(alt) = ground.alt(pos.x, pos.y) {
                if ground.is_water(pos.x, pos.y) {
                    // Lava entering water cools into new land.
                    let sea_level = ground.sea_level();
                    let new_alt = alt.max(sea_level + 0.5);
                    ground.set_alt(pos.x, pos.y, new_alt);
                    ground.set_surface(pos.x, pos.y, VolcanoSurface::NewLand);
                    self.land_added += 1;
                    events.push(VolcanoEvent::NewLand {
                        pos,
                        altitude: new_alt,
                    });
                } else {
                    ground.set_surface(pos.x, pos.y, VolcanoSurface::Lava);
                    next_lava.push(LavaCell {
                        pos,
                        remaining: 10.0,
                        altitude: alt,
                    });
                    events.push(VolcanoEvent::LavaFlow {
                        from,
                        to: pos,
                        altitude: alt,
                    });
                }
            }
        }
        self.lava = next_lava;

        // Ash clouds spread out and fade.
        for cloud in &mut self.ash {
            cloud.remaining -= dt;
            cloud.radius += dt * 0.6;
        }
        self.ash.retain(|c| c.remaining > 0.0);
        let _ = self.seed;
        events
    }

    fn emit_lava_flow(
        &mut self,
        start: Vec2<i32>,
        mut altitude: f32,
        steps: u32,
        ground: &mut dyn VolcanoGround,
        events: &mut Vec<VolcanoEvent>,
    ) {
        let mut current = start;
        let sea_level = ground.sea_level();
        for _ in 0..steps {
            let Some(next) = self.downhill(current, altitude, ground) else { break };
            let Some(next_alt) = ground.alt(next.x, next.y) else { break };
            if ground.is_water(next.x, next.y) {
                let new_alt = next_alt.max(sea_level + 0.5);
                ground.set_alt(next.x, next.y, new_alt);
                ground.set_surface(next.x, next.y, VolcanoSurface::NewLand);
                self.land_added += 1;
                events.push(VolcanoEvent::NewLand {
                    pos: next,
                    altitude: new_alt,
                });
                break;
            }
            if next_alt >= altitude {
                break;
            }
            ground.set_surface(next.x, next.y, VolcanoSurface::Lava);
            self.lava.push(LavaCell {
                pos: next,
                remaining: 12.0,
                altitude: next_alt,
            });
            events.push(VolcanoEvent::LavaFlow {
                from: current,
                to: next,
                altitude: next_alt,
            });
            current = next;
            altitude = next_alt;
        }
    }

    /// Lowest neighbour of a cell. Lava follows the steepest descent.
    fn downhill(
        &self,
        pos: Vec2<i32>,
        altitude: f32,
        ground: &dyn VolcanoGround,
    ) -> Option<Vec2<i32>> {
        const DIRS: [(i32, i32); 8] = [
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
            (0, -1),
            (1, -1),
        ];
        let mut best: Option<(Vec2<i32>, f32)> = None;
        for (dx, dy) in DIRS {
            let p = pos + Vec2::new(dx, dy);
            let Some(alt) = ground.alt(p.x, p.y) else { continue };
            if alt < altitude && best.is_none_or(|(_, b)| alt < b) {
                best = Some((p, alt));
            }
        }
        best.map(|(p, _)| p)
    }
}

// ---------------------------------------------------------------------------
// Gameplay effects
// ---------------------------------------------------------------------------

/// What the weather and hazards do to a creature this moment. The server turns
/// these into buffs, health loss and energy (water) loss.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct SurvivalEffects {
    /// Clothes and body are wet: friction drops, fire immunity from Wet buff.
    pub wet: bool,
    /// Cold from rain/blizzard: chilled, can catch a cold.
    pub chilled: bool,
    /// Water/energy drained per second by heat.
    pub heat_drain_per_sec: f32,
    /// Damage per second from standing in fire.
    pub fire_dps: f32,
    /// Movement slow from falling ash, 0..0.5.
    pub ash_slow: f32,
    /// Wave flooding: wet and slowed.
    pub flooded: bool,
    /// Wind push in blocks per second.
    pub wind_push: Vec2<f32>,
}

/// Compute gameplay effects from weather, fire and flooding at a position.
/// `sheltered` is true indoors or under a roof.
pub fn survival_effects(
    condition: WeatherCondition,
    temperature_c: f32,
    sheltered: bool,
    in_ash: bool,
    in_fire: bool,
    flooded: bool,
) -> SurvivalEffects {
    let mut fx = SurvivalEffects::default();
    if !sheltered {
        if condition.is_wet() {
            fx.wet = true;
            if matches!(condition, WeatherCondition::Blizzard) || temperature_c <= 12.0 {
                fx.chilled = true;
            }
        }
        if temperature_c <= 0.0 {
            fx.chilled = true;
        }
        if condition.is_hot() || temperature_c >= 38.0 {
            fx.heat_drain_per_sec += 0.35 + ((temperature_c - 38.0) / 40.0).clamp(0.0, 0.4);
        }
        if matches!(condition, WeatherCondition::DustStorm | WeatherCondition::Blizzard) {
            fx.ash_slow = fx.ash_slow.max(0.25);
        }
        if condition == WeatherCondition::AshFall {
            fx.ash_slow = fx.ash_slow.max(0.2);
        }
    }
    if in_ash {
        fx.ash_slow = fx.ash_slow.max(0.35);
    }
    if in_fire {
        fx.fire_dps += 12.0;
    }
    if flooded {
        fx.wet = true;
        fx.flooded = true;
        fx.ash_slow = fx.ash_slow.max(0.2);
    }
    fx
}

/// A test/plain ground implementation for tsunamis and volcanoes.
#[derive(Clone, Debug)]
pub struct GridGround {
    pub size: Vec2<i32>,
    pub alt: Vec<f32>,
    pub biome: Vec<BiomeKind>,
    pub water_level: Vec<f32>,
    pub surface: Vec<Option<VolcanoSurface>>,
    pub sea_level: f32,
}

impl GridGround {
    pub fn new(
        size: Vec2<i32>,
        alt: Vec<f32>,
        biome: Vec<BiomeKind>,
        water_level: Vec<f32>,
        sea_level: f32,
    ) -> Self {
        let surface = vec![None; (size.x * size.y) as usize];
        Self {
            size,
            alt,
            biome,
            water_level,
            surface,
            sea_level,
        }
    }

    fn idx(&self, x: i32, y: i32) -> Option<usize> {
        (0..self.size.x)
            .contains(&x)
            .then_some(())
            .and_then(|()| (0..self.size.y).contains(&y).then_some(()))
            .map(|()| (y * self.size.x + x) as usize)
    }

    pub fn alt(&self, x: i32, y: i32) -> Option<f32> { self.idx(x, y).map(|i| self.alt[i]) }

    pub fn biome(&self, x: i32, y: i32) -> Option<BiomeKind> { self.idx(x, y).map(|i| self.biome[i]) }

    pub fn sea_level(&self) -> f32 { self.sea_level }

    pub fn is_water(&self, x: i32, y: i32) -> bool {
        self.idx(x, y)
            .is_some_and(|i| self.biome[i] == BiomeKind::Ocean || self.alt[i] < self.sea_level)
    }
}

impl CoastGround for GridGround {
    fn alt(&self, x: i32, y: i32) -> Option<f32> { self.idx(x, y).map(|i| self.alt[i]) }

    fn biome(&self, x: i32, y: i32) -> Option<BiomeKind> { self.idx(x, y).map(|i| self.biome[i]) }

    fn sea_level(&self) -> f32 { self.sea_level }

    fn water(&self, x: i32, y: i32) -> f32 {
        self.idx(x, y).map(|i| self.water_level[i]).unwrap_or(self.sea_level)
    }

    fn set_water(&mut self, x: i32, y: i32, level: f32) {
        if let Some(i) = self.idx(x, y) {
            self.water_level[i] = level;
        }
    }
}

impl VolcanoGround for GridGround {
    fn alt(&self, x: i32, y: i32) -> Option<f32> { self.idx(x, y).map(|i| self.alt[i]) }

    fn set_alt(&mut self, x: i32, y: i32, alt: f32) {
        if let Some(i) = self.idx(x, y) {
            self.alt[i] = alt;
        }
    }

    fn biome(&self, x: i32, y: i32) -> Option<BiomeKind> { self.idx(x, y).map(|i| self.biome[i]) }

    fn sea_level(&self) -> f32 { self.sea_level }

    fn is_water(&self, x: i32, y: i32) -> bool {
        self.idx(x, y)
            .is_some_and(|i| self.biome[i] == BiomeKind::Ocean || self.alt[i] < self.sea_level)
    }

    fn set_surface(&mut self, x: i32, y: i32, surface: VolcanoSurface) {
        if let Some(i) = self.idx(x, y) {
            self.surface[i] = Some(surface);
        }
    }
}

/// Flat grassland ground for tornado tests and simple server checks.
pub struct FlatGround {
    pub biome: BiomeKind,
    pub alt: f32,
}

impl TornadoGround for FlatGround {
    fn sample(&self, _pos: Vec2<f32>) -> GroundSample {
        GroundSample {
            biome: self.biome,
            alt: self.alt,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_grassland() -> FlatGround {
        FlatGround {
            biome: BiomeKind::Grassland,
            alt: 40.0,
        }
    }

    #[test]
    fn fire_spreads_and_stops_at_rivers() {
        let size = Vec2::new(15, 5);
        let mut fuel = vec![FuelKind::Grass; (size.x * size.y) as usize];
        // River column at x = 7 is a firebreak.
        for y in 0..size.y {
            fuel[(y * size.x + 7) as usize] = FuelKind::Water;
        }
        // Trees on both banks so the test has tree fuel too.
        for y in 0..size.y {
            fuel[(y * size.x + 3) as usize] = FuelKind::Tree;
            fuel[(y * size.x + 9) as usize] = FuelKind::Tree;
        }
        let mut fire = FireSim::new(size, &fuel, 7);
        assert!(fire.ignite(Vec2::new(3, 2)));
        assert!(!fire.ignite(Vec2::new(7, 2)), "water cannot burn");

        let wind = Vec2::new(20.0, 0.0);
        let mut reached_bank = false;
        let mut crossed_river = false;
        for _ in 0..400 {
            fire.step(0.25, wind);
            if fire.is_charred(Vec2::new(6, 2)) {
                reached_bank = true;
            }
            for x in 8..size.x {
                if fire.is_burning(Vec2::new(x, 2)) || fire.is_charred(Vec2::new(x, 2)) {
                    crossed_river = true;
                }
            }
        }

        // Fire burned the left bank and reached the river bank.
        assert!(reached_bank, "fire should reach the river bank");
        assert!(fire.burned_total > 10, "fire should spread through dry grass");
        assert!(!crossed_river, "fire must not cross the river");
        // The river never burns and the far bank stays green.
        assert!(!fire.is_burning(Vec2::new(7, 2)));
        assert!(!fire.is_burning(Vec2::new(8, 2)));
        assert_eq!(fire.fuel_at(Vec2::new(9, 2)), Some(FuelKind::Tree));

        // Charred blocks regrow over time.
        let burned_before = fire.burned_total;
        let mut regrown = false;
        for _ in 0..3000 {
            if fire.step(0.25, wind).iter().any(|e| matches!(e, FireEvent::Regrown { .. })) {
                regrown = true;
                break;
            }
        }
        assert!(regrown, "charred blocks must regrow");
        assert!(fire.regrown_total > 0 && fire.burned_total == burned_before);
    }

    #[test]
    fn fire_is_deterministic_per_seed() {
        let size = Vec2::new(12, 12);
        let fuel = vec![FuelKind::Grass; (size.x * size.y) as usize];
        let run = |seed: u64| {
            let mut fire = FireSim::new(size, &fuel, seed);
            fire.ignite(Vec2::new(6, 6));
            let mut events = 0;
            for _ in 0..200 {
                events += fire.step(0.2, Vec2::new(8.0, 3.0)).len();
            }
            (events, fire.burned_total)
        };
        assert_eq!(run(11), run(11));
    }

    #[test]
    fn tornado_forms_in_flat_grassland_and_disperses() {
        let ground = flat_grassland();
        let mut sim = TornadoSim::new(1234);
        let mut formed = None;
        for day in 0..2000u32 {
            if let Some(ev @ TornadoEvent::Formed { .. }) =
                sim.maybe_form(day, Vec2::new(3, 4), &ground)
            {
                formed = Some(ev);
                break;
            }
        }
        assert!(formed.is_some(), "a tornado must form in flat grassland over time");
        assert!(sim.active.is_some());
        assert_eq!(sim.formed_count, 1);
        let geometry = sim.funnel().expect("funnel visible while active");
        assert!(geometry.height > 100.0 && geometry.top_radius > geometry.base_radius);
        assert!(sim.audio().is_some(), "tornado must have 3D audio");

        // A second tornado cannot form while one is active.
        assert!(sim.maybe_form(2001, Vec2::new(9, 9), &ground).is_none());

        // Step until the funnel dies out.
        let mut sucked_blocks = 0;
        let mut sucked_items = 0;
        let mut roars = 0;
        let mut dissipated = false;
        for _ in 0..2000 {
            for event in sim.step(0.5, &ground) {
                match event {
                    TornadoEvent::SuckedBlock { .. } => sucked_blocks += 1,
                    TornadoEvent::SuckedItem { .. } => sucked_items += 1,
                    TornadoEvent::Roar { .. } => roars += 1,
                    TornadoEvent::Dissipated { .. } => dissipated = true,
                    _ => {},
                }
            }
            if dissipated {
                break;
            }
        }
        assert!(dissipated, "tornado must die out over time");
        assert!(sim.active.is_none());
        assert_eq!(sim.dispersed_count, 1);
        assert!(sucked_blocks > 0, "tornado must suck up blocks");
        assert!(sucked_items > 0, "tornado must suck up loose items");
        assert!(roars > 0, "tornado must roar for 3D audio");
        assert!(sim.audio().is_none());
    }

    #[test]
    fn tornado_does_not_form_over_water_or_hills() {
        let water = FlatGround {
            biome: BiomeKind::Ocean,
            alt: 40.0,
        };
        let mut sim = TornadoSim::new(99);
        for day in 0..500 {
            assert!(sim.maybe_form(day, Vec2::new(1, 1), &water).is_none());
        }
        assert_eq!(sim.formed_count, 0);

        struct Hills;
        impl TornadoGround for Hills {
            fn sample(&self, pos: Vec2<f32>) -> GroundSample {
                GroundSample {
                    biome: BiomeKind::Grassland,
                    alt: pos.x * 0.5,
                }
            }
        }
        let mut sim = TornadoSim::new(99);
        for day in 0..500 {
            assert!(sim.maybe_form(day, Vec2::new(1, 1), &Hills).is_none());
        }
    }

    fn coast_ground() -> GridGround {
        // 40x20 grid: sea at x < 16, coast at x = 16, low land x 16..28,
        // hills at x >= 28. Sea to the west, land to the east.
        let size = Vec2::new(48, 20);
        let mut alt = Vec::with_capacity((size.x * size.y) as usize);
        let mut biome = Vec::with_capacity((size.x * size.y) as usize);
        for y in 0..size.y {
            for x in 0..size.x {
                if x < 16 {
                    alt.push(-4.0 - (y as f32 * 0.01));
                    biome.push(BiomeKind::Ocean);
                } else if x < 28 {
                    // Low coastal land, gently rising from 1 to 3 blocks.
                    alt.push(1.0 + (x - 16) as f32 * 0.15);
                    biome.push(BiomeKind::Grassland);
                } else {
                    alt.push(20.0);
                    biome.push(BiomeKind::Grassland);
                }
            }
        }
        let water = vec![-0.5; (size.x * size.y) as usize];
        GridGround::new(size, alt, biome, water, -0.5)
    }

    #[test]
    fn tsunami_raises_and_lowers_the_coast() {
        let mut ground = coast_ground();
        let sea_level = ground.sea_level();
        let coast_cell = Vec2::new(17, 10);
        let before = ground.water(coast_cell.x, coast_cell.y);
        let land_alt = ground.alt(coast_cell.x, coast_cell.y).unwrap();

        let mut sim = TsunamiSim::new(5);
        // A quake on dry land is rejected.
        let mut wrong = coast_ground();
        assert!(sim.trigger(Vec2::new(20.0, 10.0), &wrong).is_none());
        let _ = &mut wrong;

        // Offshore quake triggers the tsunami.
        let event = sim
            .trigger(Vec2::new(4.0, 10.0), &ground)
            .expect("offshore quake must start a tsunami");
        assert!(matches!(event, TsunamiEvent::Quake { .. }));
        assert_eq!(sim.active.as_ref().unwrap().phase, TsunamiPhase::Warning);

        let mut roar = false;
        let mut wave_sounds = 0;
        let mut flooded = false;
        let mut retreated = false;
        let mut finished = false;
        let mut max_water = before;
        let mut raised_seen = false;
        let mut lowered_after_flood = false;

        for _ in 0..4000 {
            let events = sim.step(0.25, &mut ground);
            for event in events {
                match event {
                    TsunamiEvent::WarningRoar { .. } => roar = true,
                    TsunamiEvent::WaveSound { .. } => wave_sounds += 1,
                    TsunamiEvent::Flood { pos, water_level } => {
                        flooded = true;
                        if pos == coast_cell {
                            max_water = max_water.max(water_level);
                            if water_level > land_alt {
                                raised_seen = true;
                            }
                        }
                    },
                    TsunamiEvent::Retreat { pos, .. } => {
                        if pos == coast_cell {
                            retreated = true;
                        }
                    },
                    TsunamiEvent::Finished => finished = true,
                    _ => {},
                }
            }
            if flooded && sim.active.as_ref().map(|t| t.phase) == Some(TsunamiPhase::Retreating) {
                let current = ground.water(coast_cell.x, coast_cell.y);
                if current < max_water {
                    lowered_after_flood = true;
                }
            }
            if finished {
                break;
            }
        }

        assert!(roar, "tsunami must start with a warning roar");
        assert!(wave_sounds > 0, "tsunami must make a wave sound while rolling");
        assert!(flooded && raised_seen, "wave must flood and raise the low coast");
        assert!(max_water > before + 1.0, "coast water must rise");
        assert!(lowered_after_flood, "flood water must lower again");
        assert!(retreated, "coast must be marked retreated");
        assert!(finished && sim.active.is_none());
        assert_eq!(sim.finished_count, 1);
        // Coast is back to its original water level, not above it.
        let after = ground.water(coast_cell.x, coast_cell.y);
        assert!(
            (after - before).abs() < 0.01,
            "coast water must return to {before}, is {after}"
        );
        let _ = sea_level;
    }

    fn volcano_ground(vent_water: bool) -> GridGround {
        let size = Vec2::new(32, 24);
        let mut alt = Vec::with_capacity((size.x * size.y) as usize);
        let mut biome = Vec::with_capacity((size.x * size.y) as usize);
        for y in 0..size.y {
            for x in 0..size.x {
                if vent_water && y < 14 {
                    // Ocean floor north of the shore.
                    alt.push(-8.0);
                    biome.push(BiomeKind::Ocean);
                } else if vent_water {
                    alt.push(2.0);
                    biome.push(BiomeKind::Grassland);
                } else {
                    // A mountain ridge at (14, 12) that falls away to the east.
                    let dx = (x as f32 - 14.0).abs();
                    let dy = (y as f32 - 12.0).abs();
                    let h: f32 = 60.0 - dx * 2.2 - dy * 1.5;
                    alt.push(h.max(1.0));
                    biome.push(BiomeKind::Volcano);
                }
            }
        }
        let water = vec![-0.5; (size.x * size.y) as usize];
        GridGround::new(size, alt, biome, water, -0.5)
    }

    #[test]
    fn volcano_lava_flows_downhill() {
        let mut ground = volcano_ground(false);
        let vent_pos = Vec2::new(14, 12);
        let vent_alt = ground.alt(vent_pos.x, vent_pos.y).unwrap();
        let mut sim = VolcanoSim::new(21, vec![Vent::new(vent_pos, vent_alt)]);
        assert!(sim.force_erupt(0));

        let mut flows: Vec<(Vec2<i32>, Vec2<i32>, f32)> = Vec::new();
        for _ in 0..200 {
            for event in sim.step(0.25, &mut ground) {
                if let VolcanoEvent::LavaFlow { from, to, altitude } = event {
                    flows.push((from, to, altitude));
                }
            }
        }
        assert!(!flows.is_empty(), "volcano must send lava down the slope");
        assert!(sim.eruptions > 0, "vent must erupt");
        assert!(sim.cone_height() > 0.0, "eruption must grow the cone");

        // Every flow step goes to a cell that is no higher than where it came from,
        // and the first flow starts at the summit.
        let mut prev_alt = vent_alt;
        for (from, to, altitude) in &flows {
            let from_alt = ground.alt(from.x, from.y).unwrap();
            let to_alt = ground.alt(to.x, to.y).unwrap();
            assert!(
                to_alt <= from_alt + 0.001,
                "lava flowed uphill from {from:?} ({from_alt}) to {to:?} ({to_alt})"
            );
            assert!(*altitude <= from_alt + 0.001);
            prev_alt = *altitude;
            // Lava cells lie downslope (to the east) from the vent.
            assert!(to.x >= vent_pos.x, "lava should flow down the east slope");
        }
        assert!(ground.surface.iter().flatten().any(|s| *s == VolcanoSurface::Lava));

        // Lava cools into rock after a while.
        let mut cooled = false;
        for _ in 0..2000 {
            if sim.step(0.25, &mut ground).iter().any(|e| matches!(e, VolcanoEvent::Cooled { .. })) {
                cooled = true;
                break;
            }
        }
        assert!(cooled, "lava must cool over time");
    }

    #[test]
    fn subsea_volcano_adds_land() {
        let mut ground = volcano_ground(true);
        let vent_pos = Vec2::new(14, 6);
        let vent_alt = ground.alt(vent_pos.x, vent_pos.y).unwrap();
        assert!(vent_alt < ground.sea_level());
        let mut sim = VolcanoSim::new(33, vec![Vent::subsea(vent_pos, vent_alt)]);
        let sea_level = ground.sea_level();

        let mut new_land = 0;
        for _ in 0..80 {
            sim.force_erupt(0);
            for event in sim.step(0.5, &mut ground) {
                if let VolcanoEvent::NewLand { pos, altitude } = event {
                    assert!(altitude > sea_level);
                    assert!(ground.alt(pos.x, pos.y).unwrap() > sea_level);
                    new_land += 1;
                }
            }
        }
        assert!(new_land > 0, "subsea volcano must raise new land above the sea");
        assert!(sim.land_added > 0);
        // The new land is higher than the sea on the map now.
        assert!(
            (0..ground.size.x)
                .flat_map(|x| (0..ground.size.y).map(move |y| (x, y)))
                .any(|(x, y)| ground.alt(x, y).unwrap() > sea_level
                    && VolcanoGround::biome(&ground, x, y).unwrap() == BiomeKind::Ocean),
            "an ocean cell must now be above sea level"
        );
    }

    #[test]
    fn weather_affects_gameplay() {
        use WeatherCondition::*;
        let rainy = survival_effects(Rain, 10.0, false, false, false, false);
        assert!(rainy.wet && rainy.chilled, "rain and cold wet clothes cause a cold");
        let sheltered = survival_effects(Rain, 10.0, true, false, false, false);
        assert!(!sheltered.wet && !sheltered.chilled);
        let heat = survival_effects(HeatWave, 40.0, false, false, false, false);
        assert!(heat.heat_drain_per_sec > 0.0, "heat must drain water");
        let ash = survival_effects(AshFall, 25.0, false, true, false, false);
        assert!(ash.ash_slow > 0.0, "ash must slow");
        let fire = survival_effects(Clear, 20.0, false, false, true, false);
        assert!(fire.fire_dps > 0.0, "fire must damage");
        let flood = survival_effects(Storm, 15.0, false, false, false, true);
        assert!(flood.flooded && flood.wet);
    }
}

impl VolcanoSim {
    /// Highest cone above the vent base, for tests and HUD display.
    pub fn cone_height(&self) -> f32 {
        self.vents.iter().map(|v| v.cone_height).fold(0.0, f32::max)
    }
}
