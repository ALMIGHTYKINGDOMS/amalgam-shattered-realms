//! Round 6 living ocean rules: port town layout, drowned-city air pockets and
//! cave entry, diving gear and depth tiers, sea freight, seasons, contests and
//! the golden catch. World building and server commands use these rules.

use crate::fishing::FishRarity;
use crate::ocean_depths::RodTier;
use crate::ocean_fishing::Catch;
use crate::ocean_round5::{PortRole, PORTS};
use serde::{Deserialize, Serialize};
use vek::{Vec2, Vec3};

fn hash2(x: i32, y: i32, seed: u64) -> u64 {
    let mut h = seed ^ 0x9E37_79B9_7F4A_7C15;
    h ^= (x as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = h.rotate_left(27).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= (y as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h.rotate_left(31)
}

// ---------------------------------------------------------------------------
// 1. Port towns and walkers
// ---------------------------------------------------------------------------

pub const WALKERS_PER_PORT: usize = 8;

/// Name and role for each port town walker.
pub fn port_walkers(port_idx: usize) -> Vec<(String, &'static str)> {
    let port = PORTS.get(port_idx).unwrap_or(&PORTS[0]);
    let family = [
        "Alder", "Brine", "Cove", "Dune", "Ember", "Finch", "Gale", "Harbor",
    ];
    (0..WALKERS_PER_PORT)
        .map(|i| {
            let role = match i % 4 {
                0 => "Dock Worker",
                1 => "Net Mender",
                2 => "Trader",
                _ => "Sailor",
            };
            (format!("{} {}", family[i % family.len()], port.name), role)
        })
        .collect()
}

/// Deterministic walking offset around a port plaza. Walkers move back and
/// forth and around small loops, so a player sees a living town.
pub fn walker_offset(port_idx: usize, walker: usize, time: f32) -> (f32, f32) {
    let seed = hash2(port_idx as i32, walker as i32, 0x60A7_u64);
    let phase = (seed % 1000) as f32 / 1000.0 * std::f32::consts::TAU;
    let speed = 0.35 + ((seed >> 10) % 40) as f32 / 100.0;
    let rx = 6.0 + ((seed >> 16) % 8) as f32;
    let ry = 4.0 + ((seed >> 24) % 6) as f32;
    let t = time * speed + phase;
    // Lissajous path keeps walkers inside the plaza and street grid.
    ((t.cos() * rx + 10.0).round(), (t.sin() * ry * 0.7 - 2.0).round())
}

/// Port town part kinds that must exist in a port site.
pub fn port_requirements() -> &'static [&'static str] {
    &[
        "dock",
        "warehouse",
        "market_stall",
        "guild_hall",
        "shipwright_yard",
        "house",
    ]
}

// ---------------------------------------------------------------------------
// 2. Drowned city: air pockets and cave entry
// ---------------------------------------------------------------------------

pub struct AirPocket {
    pub center: Vec3<i32>,
    pub radius: i32,
}

/// Air pockets hang near the ceiling of selected city rooms. The world plot
/// carves them out of the water fill so divers can breathe inside.
pub fn room_air_pocket(origin: Vec3<i32>, size: Vec3<i32>) -> AirPocket {
    let radius = (size.x.min(size.y) / 3).clamp(2, 4);
    let center = Vec3::new(
        origin.x + size.x / 2,
        origin.y + size.y / 2,
        origin.z + size.z - 2,
    );
    AirPocket { center, radius }
}

/// True when a block cell is inside the air pocket sphere.
pub fn in_air_pocket(pocket: &AirPocket, pos: Vec3<i32>) -> bool {
    let d = pos - pocket.center;
    d.x * d.x + d.y * d.y + d.z * d.z <= pocket.radius * pocket.radius
}

/// A lit entry passage from a carved cave mouth toward the nearest drowned
/// city. Returns air/light tunnel cells, capped at `max_steps` blocks.
pub fn cave_to_city_passage(mouth: Vec3<i32>, city: Vec2<f32>, max_steps: i32) -> Vec<Vec3<i32>> {
    let start = Vec2::new(mouth.x as f32, mouth.y as f32);
    let delta = city - start;
    let dist = delta.magnitude();
    let steps = dist.min(max_steps as f32).round() as i32;
    if steps <= 0 {
        return Vec::new();
    }
    let dir = delta / dist;
    let mut out = Vec::new();
    for i in 1..=steps {
        let x = mouth.x + (dir.x * i as f32).round() as i32;
        let y = mouth.y + (dir.y * i as f32).round() as i32;
        let z = mouth.z - (i / 8);
        out.push(Vec3::new(x, y, z));
    }
    out
}

pub fn city_gate_marker(city_center: Vec2<f32>, bounds: Vec3<i32>) -> Vec3<i32> {
    Vec3::new(
        city_center.x.round() as i32 - bounds.x / 2 + 4,
        city_center.y.round() as i32 - bounds.y / 2 + 2,
        2,
    )
}

// ---------------------------------------------------------------------------
// 3. Diving gear, breath and depth tiers
// ---------------------------------------------------------------------------

pub const MASK_ITEM: &str = "common.items.ocean.tools.diving_mask";
pub const FINS_ITEM: &str = "common.items.ocean.tools.diving_fins";
pub const LANTERN_ITEM: &str = "common.items.ocean.tools.diving_lantern";
pub const BLADDER_ITEM: &str = "common.items.ocean.tools.air_bladder";
pub const SUIT_ITEM: &str = "common.items.ocean.tools.pressure_suit";
pub const HEAT_ITEM: &str = "common.items.ocean.tools.heat_suit";
pub const BELL_ITEM: &str = "common.items.ocean.tools.diving_bell";

pub const BREATH_BASE: f32 = 45.0;
pub const BREATH_MASK_BONUS: f32 = 45.0;
pub const BREATH_BLADDER_BONUS: f32 = 60.0;
pub const REEF_DEPTH: f32 = 14.0;
pub const DEEP_DEPTH: f32 = 32.0;
pub const ABYSS_DEPTH: f32 = 64.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DivingGear {
    pub mask: bool,
    pub fins: bool,
    pub lantern: bool,
    pub air_bladder: bool,
    pub pressure_suit: bool,
    pub heat_suit: bool,
    pub diving_bell: bool,
}

impl DivingGear {
    pub fn has_item(&self, item_id: &str) -> bool {
        match item_id {
            MASK_ITEM => self.mask,
            FINS_ITEM => self.fins,
            LANTERN_ITEM => self.lantern,
            BLADDER_ITEM => self.air_bladder,
            SUIT_ITEM => self.pressure_suit,
            HEAT_ITEM => self.heat_suit,
            BELL_ITEM => self.diving_bell,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DepthTier {
    Shallow,
    Reef,
    Deep,
    Abyss,
}

impl DepthTier {
    pub const ALL: [Self; 4] = [Self::Shallow, Self::Reef, Self::Deep, Self::Abyss];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Shallow => "Shallow",
            Self::Reef => "Reef",
            Self::Deep => "Deep",
            Self::Abyss => "Abyss",
        }
    }

    pub const fn max_safe_depth(self) -> f32 {
        match self {
            Self::Shallow => REEF_DEPTH,
            Self::Reef => DEEP_DEPTH,
            Self::Deep => ABYSS_DEPTH,
            Self::Abyss => 128.0,
        }
    }
}

pub fn depth_tier(depth: f32) -> DepthTier {
    if depth <= REEF_DEPTH {
        DepthTier::Shallow
    } else if depth <= DEEP_DEPTH {
        DepthTier::Reef
    } else if depth <= ABYSS_DEPTH {
        DepthTier::Deep
    } else {
        DepthTier::Abyss
    }
}

/// Total breath seconds a diver gets from gear.
pub fn breath_capacity(gear: &DivingGear) -> f32 {
    let mut total = BREATH_BASE;
    if gear.mask {
        total += BREATH_MASK_BONUS;
    }
    if gear.air_bladder {
        total += BREATH_BLADDER_BONUS;
    }
    if gear.diving_bell {
        total += 120.0;
    }
    total
}

/// Swimming speed multiplier. Fins make a diver faster.
pub fn swim_speed(gear: &DivingGear) -> f32 {
    if gear.fins { 1.35 } else { 1.0 }
}

/// Health damage per second past the gear's safe tier. Missing mask or
/// pressure suit hurts in reef and deep water; the abyss needs a suit and
/// an air bladder.
pub fn depth_damage(depth: f32, gear: &DivingGear, dt: f32) -> f32 {
    let dt = dt.clamp(0.0, 1.0);
    match depth_tier(depth) {
        DepthTier::Shallow => 0.0,
        DepthTier::Reef => {
            if gear.mask || gear.diving_bell {
                0.0
            } else {
                2.0 * (depth - REEF_DEPTH).min(18.0) * dt
            }
        }
        DepthTier::Deep => {
            if !gear.pressure_suit {
                5.0 * (depth - DEEP_DEPTH).min(32.0) * dt
            } else if !gear.mask && !gear.diving_bell {
                1.5 * (depth - DEEP_DEPTH).min(32.0) * dt
            } else {
                0.0
            }
        }
        DepthTier::Abyss => {
            if !gear.pressure_suit {
                9.0 * (depth - ABYSS_DEPTH).min(64.0) * dt
            } else if !gear.air_bladder || (!gear.mask && !gear.diving_bell) {
                3.0 * (depth - ABYSS_DEPTH).min(64.0) * dt
            } else {
                0.0
            }
        }
    }
}

/// The best pearls and ore only appear in deep water (32+ blocks).
pub fn deep_loot(depth: f32) -> Option<&'static str> {
    if depth >= ABYSS_DEPTH {
        Some("common.items.ocean.drops.brine_crystal")
    } else if depth >= DEEP_DEPTH {
        Some("common.items.ocean.drops.clam_pearl")
    } else {
        None
    }
}

/// Light radius for a diving lantern; zero without one.
pub fn lantern_radius(gear: &DivingGear) -> f32 {
    if gear.lantern { 14.0 } else { 0.0 }
}

// ---------------------------------------------------------------------------
// 4. Sea freight and pirates
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreightJob {
    pub id: &'static str,
    pub from_port: usize,
    pub to_port: usize,
    pub cargo_item: &'static str,
    pub qty: u32,
    pub reward_coins: u32,
    pub risk: f32,
}

pub const FREIGHT_JOBS: [FreightJob; 3] = [
    FreightJob {
        id: "salt_fish_run",
        from_port: 0,
        to_port: 1,
        cargo_item: "common.items.food.fish.sea_sprat",
        qty: 4,
        reward_coins: 65,
        risk: 0.25,
    },
    FreightJob {
        id: "reef_goods_run",
        from_port: 1,
        to_port: 2,
        cargo_item: "common.items.ocean.drops.crab_shell",
        qty: 3,
        reward_coins: 85,
        risk: 0.35,
    },
    FreightJob {
        id: "north_ice_run",
        from_port: 2,
        to_port: 0,
        cargo_item: "common.items.food.fish.ice_cod",
        qty: 2,
        reward_coins: 110,
        risk: 0.45,
    },
];

pub fn freight_jobs() -> &'static [FreightJob] {
    &FREIGHT_JOBS
}

pub fn freight_job(id: &str) -> Option<&'static FreightJob> {
    FREIGHT_JOBS.iter().find(|j| j.id == id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PirateEvent {
    HitPlayerCargo,
    HitOtherTrader,
    EmptySea,
}

/// Resolve a piracy roll while a player carries freight cargo. A hit on the
/// player's cargo loses it; a hit on another trader is only reported.
pub fn pirate_event(roll: f32, risk: f32) -> PirateEvent {
    if roll < risk * 0.5 {
        PirateEvent::HitPlayerCargo
    } else if roll < risk {
        PirateEvent::HitOtherTrader
    } else {
        PirateEvent::EmptySea
    }
}

/// Payment for a delivered freight job. Cargo lost means no pay.
pub fn freight_payout(job: &FreightJob, at_port: usize, cargo_held: bool) -> Result<u32, &'static str> {
    if !cargo_held {
        return Err("cargo was lost");
    }
    if at_port != job.to_port {
        return Err("wrong port");
    }
    Ok(job.reward_coins)
}

// ---------------------------------------------------------------------------
// 5. Living sea: seasons, contest, golden catch
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub const ALL: [Self; 4] = [Self::Spring, Self::Summer, Self::Autumn, Self::Winter];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Spring => "Spring",
            Self::Summer => "Summer",
            Self::Autumn => "Autumn",
            Self::Winter => "Winter",
        }
    }
}

pub const SEASON_SECONDS: f32 = 900.0;

pub fn season_for_time(time: f32) -> Season {
    let idx = (time.max(0.0) / SEASON_SECONDS).floor() as u32 % 4;
    Season::ALL[idx as usize]
}

/// Species that migrate into fishing waters each season.
pub fn migrating_species(season: Season) -> &'static [&'static str] {
    match season {
        Season::Spring => &["clown_reef_fish", "sea_sprat"],
        Season::Summer => &["parrot_wrasse", "storm_marlin"],
        Season::Autumn => &["blue_mackerel", "coral_grouper"],
        Season::Winter => &["ice_cod", "frost_capelin"],
    }
}

/// Seasonal life added to open sea spawn tables.
pub fn seasonal_life(season: Season) -> &'static [&'static str] {
    match season {
        Season::Spring => &["silver_herring", "moon_jellyfish"],
        Season::Summer => &["clown_reef_fish", "parrot_wrasse"],
        Season::Autumn => &["lantern_jellyfish", "grey_whale"],
        Season::Winter => &["ice_cod", "frost_capelin"],
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContestEntry {
    pub name: String,
    pub species: String,
    pub weight_kg: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContestState {
    pub active: bool,
    pub start: f64,
    pub ends_at: f64,
    pub target_species: String,
    pub entries: Vec<ContestEntry>,
    pub board: Vec<ContestEntry>,
}

impl Default for ContestState {
    fn default() -> Self {
        Self {
            active: false,
            start: 0.0,
            ends_at: 0.0,
            target_species: String::new(),
            entries: Vec::new(),
            board: Vec::new(),
        }
    }
}

pub const CONTEST_SECONDS: f64 = 600.0;
pub const CONTEST_BOARD_MAX: usize = 8;

pub fn contest_target(day: u32) -> &'static str {
    match day % 4 {
        0 => "sea_sprat",
        1 => "coral_grouper",
        2 => "blue_mackerel",
        _ => "storm_marlin",
    }
}

impl ContestState {
    pub fn start(&mut self, now: f64, day: u32) {
        self.active = true;
        self.start = now;
        self.ends_at = now + CONTEST_SECONDS;
        self.target_species = contest_target(day).to_string();
        self.entries.clear();
    }

    pub fn is_active(&self, now: f64) -> bool {
        self.active && now < self.ends_at
    }

    pub fn seconds_left(&self, now: f64) -> f64 {
        if !self.active {
            0.0
        } else {
            (self.ends_at - now).max(0.0)
        }
    }

    /// Record a catch during the contest. Returns the rank (1-based) if it
    /// made the top list.
    pub fn record(&mut self, name: &str, catch: &Catch, now: f64) -> Option<usize> {
        if !self.is_active(now) {
            if self.active {
                self.active = false;
            }
            return None;
        }
        let entry = ContestEntry {
            name: name.to_string(),
            species: catch.species.clone(),
            weight_kg: catch.weight_kg,
        };
        self.entries.push(entry.clone());
        self.entries.sort_by(|a, b| {
            b.weight_kg
                .partial_cmp(&a.weight_kg)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        self.entries.truncate(CONTEST_BOARD_MAX);
        self.board.extend([entry]);
        self.board.sort_by(|a, b| {
            b.weight_kg
                .partial_cmp(&a.weight_kg)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        self.board.truncate(CONTEST_BOARD_MAX);
        self.entries.iter().position(|e| e.weight_kg == catch.weight_kg && e.species == catch.species).map(|i| i + 1)
    }
}

/// Golden catch roll. It is very rare, and better rods help a little.
pub fn golden_catch_roll(roll: f32, rod: RodTier) -> bool {
    let chance = match rod {
        RodTier::Basic => 0.0015,
        RodTier::Reinforced => 0.003,
        RodTier::Master => 0.006,
        RodTier::Legendary => 0.012,
    };
    roll < chance
}

pub fn golden_catch() -> Catch {
    Catch {
        item_id: "common.items.food.fish.golden_carp".to_string(),
        species: "golden_tide_king".to_string(),
        rarity: FishRarity::Epic,
        weight_kg: 21.4,
        trophy: true,
    }
}

// ---------------------------------------------------------------------------
// Content checks
// ---------------------------------------------------------------------------

pub fn content_errors() -> Vec<String> {
    let mut errs = Vec::new();
    for port in 0..PORTS.len() {
        if port_walkers(port).len() != WALKERS_PER_PORT {
            errs.push(format!("port {port} walker count wrong"));
        }
    }
    for job in freight_jobs() {
        if job.from_port == job.to_port || job.to_port >= PORTS.len() {
            errs.push(format!("freight job {} has bad route", job.id));
        }
        if job.reward_coins == 0 || job.qty == 0 {
            errs.push(format!("freight job {} has no reward or cargo", job.id));
        }
    }
    for season in Season::ALL {
        if migrating_species(season).is_empty() || seasonal_life(season).is_empty() {
            errs.push(format!("season {} has no migration", season.name()));
        }
    }
    if deep_loot(DEEP_DEPTH + 1.0).is_none() {
        errs.push("no deep-only loot".to_string());
    }
    errs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports_have_walkers_and_required_buildings() {
        assert!(content_errors().is_empty());
        for port in 0..PORTS.len() {
            let walkers = port_walkers(port);
            assert_eq!(walkers.len(), WALKERS_PER_PORT);
            assert!(walkers.iter().all(|(n, r)| !n.is_empty() && !r.is_empty()));
            let a = walker_offset(port, 0, 0.0);
            let b = walker_offset(port, 0, 4.0);
            assert_ne!(a, b, "walker should move");
        }
        let req = port_requirements();
        for needed in ["dock", "warehouse", "market_stall", "guild_hall", "shipwright_yard", "house"] {
            assert!(req.contains(&needed));
        }
    }

    #[test]
    fn drowned_city_has_air_pockets_and_cave_entry() {
        let pocket = room_air_pocket(Vec3::new(10, 20, 4), Vec3::new(12, 9, 6));
        assert!(in_air_pocket(&pocket, pocket.center));
        assert!(!in_air_pocket(&pocket, pocket.center + Vec3::new(20, 0, 0)));
        let passage = cave_to_city_passage(Vec3::new(0, 0, 50), Vec2::new(30.0, 0.0), 48);
        assert_eq!(passage.len(), 30);
        assert!(passage.last().unwrap().x > 20);
        let gate = city_gate_marker(Vec2::new(100.0, 200.0), Vec3::new(40, 40, 20));
        assert!(gate.x < 100 && gate.y < 200);
    }

    #[test]
    fn dive_gear_sets_breath_and_depth_hurts_past_tier() {
        let none = DivingGear::default();
        let full = DivingGear {
            mask: true,
            fins: true,
            lantern: true,
            air_bladder: true,
            pressure_suit: true,
            heat_suit: true,
            diving_bell: false,
        };
        assert_eq!(breath_capacity(&none), BREATH_BASE);
        assert!(breath_capacity(&full) > breath_capacity(&none) + 100.0);
        assert!(swim_speed(&full) > swim_speed(&none));
        assert_eq!(lantern_radius(&none), 0.0);
        assert!(lantern_radius(&full) > 0.0);
        assert!(depth_damage(20.0, &none, 1.0) > 0.0);
        assert_eq!(depth_damage(20.0, &DivingGear { mask: true, ..full }, 1.0), 0.0);
        assert!(depth_damage(40.0, &DivingGear { mask: true, ..none }, 1.0) > 0.0);
        assert_eq!(depth_damage(40.0, &full, 1.0), 0.0);
        assert!(depth_damage(80.0, &DivingGear { pressure_suit: true, mask: true, ..none }, 1.0) > 0.0);
        assert_eq!(depth_damage(80.0, &full, 1.0), 0.0);
        assert_eq!(depth_tier(5.0), DepthTier::Shallow);
        assert_eq!(depth_tier(25.0), DepthTier::Reef);
        assert_eq!(depth_tier(50.0), DepthTier::Deep);
        assert_eq!(depth_tier(80.0), DepthTier::Abyss);
        assert!(deep_loot(10.0).is_none());
        assert!(deep_loot(40.0).is_some());
        assert!(deep_loot(70.0).is_some());
    }

    #[test]
    fn freight_pays_at_destination_and_pirates_can_lose_cargo() {
        let jobs = freight_jobs();
        assert_eq!(jobs.len(), 3);
        let job = &jobs[0];
        assert_eq!(freight_payout(job, job.to_port, true), Ok(job.reward_coins));
        assert!(freight_payout(job, job.to_port, false).is_err());
        assert!(freight_payout(job, job.from_port, true).is_err());
        assert_eq!(pirate_event(0.0, 0.4), PirateEvent::HitPlayerCargo);
        assert_eq!(pirate_event(0.3, 0.4), PirateEvent::HitOtherTrader);
        assert_eq!(pirate_event(0.9, 0.4), PirateEvent::EmptySea);
    }

    #[test]
    fn seasons_migrate_contest_records_and_golden_catch_is_rare() {
        let seasons: std::collections::HashSet<_> = (0..14)
            .map(|i| season_for_time(i as f32 * 300.0))
            .collect();
        assert_eq!(seasons.len(), 4);
        assert!(!migrating_species(Season::Spring).is_empty());
        assert_ne!(migrating_species(Season::Spring), migrating_species(Season::Winter));
        let mut contest = ContestState::default();
        contest.start(100.0, 1);
        assert!(contest.is_active(150.0));
        let c1 = Catch {
            item_id: "x".into(),
            species: "coral_grouper".into(),
            rarity: FishRarity::Common,
            weight_kg: 3.0,
            trophy: false,
        };
        let c2 = Catch { weight_kg: 5.0, ..c1.clone() };
        assert_eq!(contest.record("A", &c1, 150.0), Some(1));
        assert_eq!(contest.record("B", &c2, 160.0), Some(1));
        assert_eq!(contest.board.len(), 2);
        assert_eq!(contest.board[0].name, "B");
        assert!(contest.record("C", &c1, 9000.0).is_none());
        assert!(!golden_catch_roll(0.5, RodTier::Legendary));
        assert!(golden_catch_roll(0.0, RodTier::Basic));
        let golden = golden_catch();
        assert!(golden.trophy && golden.rarity == FishRarity::Epic);
        assert_eq!(golden.item_id, "common.items.food.fish.golden_carp");
    }
}
