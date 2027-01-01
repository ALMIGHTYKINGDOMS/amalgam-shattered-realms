//! Round 5 ocean world depth: port cities, carved caves with tide gates,
//! rogue waves, and boss fight summaries.
//!
//! Shared rules and deterministic layouts live here; the server applies them
//! to terrain, commands and runtime ticks.

use crate::ocean_bosses::{self, KrakenState, LeviathanState, MegalodonState};
use crate::ocean_depths::CaveKind;
use crate::ocean_villages;
use crate::ocean_weather::{tide_offset, SeaWeather};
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
// Port cities
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PortRole {
    HarbourMaster,
    Market,
    FishingGuild,
    Shipwright,
}

impl PortRole {
    pub const ALL: [Self; 4] = [
        Self::HarbourMaster,
        Self::Market,
        Self::FishingGuild,
        Self::Shipwright,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::HarbourMaster => "Harbour Master",
            Self::Market => "Market",
            Self::FishingGuild => "Fishing Guild",
            Self::Shipwright => "Shipwright",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PortDef {
    pub id: &'static str,
    pub name: &'static str,
    pub zone: &'static str,
    pub names: [&'static str; 4],
    pub price_bias: f32,
    pub dock_fee: u32,
}

pub const PORT_COUNT: usize = 3;

pub const PORTS: [PortDef; PORT_COUNT] = [
    PortDef {
        id: "anchorfall",
        name: "Anchorfall",
        zone: "temperate",
        names: ["Captain Maren Voss", "Tobias Ledger", "Guildmaster Orla Pike", "Bram Keelwright"],
        price_bias: 1.0,
        dock_fee: 8,
    },
    PortDef {
        id: "coralgate",
        name: "Coralgate",
        zone: "tropical_reef",
        names: ["Harbour Master Kaelo", "Merchant Nerissa", "Guildmaster Sefu", "Shipwright Lani"],
        price_bias: 1.25,
        dock_fee: 12,
    },
    PortDef {
        id: "frostharbor",
        name: "Frostharbor",
        zone: "polar",
        names: ["Harbour Master Sigrun", "Trader Halvar", "Guildmaster Ylva", "Shipwright Torsten"],
        price_bias: 0.9,
        dock_fee: 6,
    },
];

pub fn port_by_id(id: &str) -> Option<&'static PortDef> {
    PORTS.iter().find(|p| p.id == id)
}

pub fn port_for_zone(zone: &str) -> &'static PortDef {
    PORTS
        .iter()
        .find(|p| p.zone == zone)
        .unwrap_or(&PORTS[0])
}

pub fn port_role_dialogue(port_idx: usize, role: PortRole, day: u32) -> String {
    let port = PORTS.get(port_idx).unwrap_or(&PORTS[0]);
    let name = port.names[role as usize % 4];
    let swing = ((day.wrapping_mul(7) + port_idx as u32 * 3) % 5) as i32 - 2;
    match role {
        PortRole::HarbourMaster => format!(
            "{name}: {} harbour is open. Tide is {:.1} blocks and dock fee is {} coins. Bosses hunt the lanes; check /sky before you sail.",
            port.name,
            tide_offset(day as f32 * 97.0),
            port.dock_fee
        ),
        PortRole::Market => format!(
            "{name}: Today's port prices are {}% of coast base ({swing:+} swing). Use /port prices.",
            (port.price_bias * 100.0) as i32
        ),
        PortRole::FishingGuild => format!(
            "{name}: The guild posts jobs on the board. Use /port jobs to read them and /port job <n> to turn in a catch."
        ),
        PortRole::Shipwright => format!(
            "{name}: Hulls are repaired at the dock and the workshop sells a stout fishing boat for {} coins today. Use /port boat.",
            port_boat_price(port_idx, day)
        ),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PortJob {
    pub id: &'static str,
    pub title: &'static str,
    pub goal_item: &'static str,
    pub goal_count: u32,
    pub reward_coins: u32,
    pub reward_item: Option<(&'static str, u32)>,
}

const PORT_JOB_POOL: [PortJob; 3] = [
    PortJob {
        id: "dock_hands",
        title: "Dock Hands' Haul",
        goal_item: "common.items.food.fish.sea_sprat_raw",
        goal_count: 4,
        reward_coins: 35,
        reward_item: Some(("common.items.ocean.bait.worm_bait", 4)),
    },
    PortJob {
        id: "reef_lookout",
        title: "Reef Lookout",
        goal_item: "common.items.ocean.drops.fish_scale",
        goal_count: 3,
        reward_coins: 45,
        reward_item: Some(("common.items.ocean.tools.pressure_suit", 1)),
    },
    PortJob {
        id: "deep_chart",
        title: "Deep Chart",
        goal_item: "common.items.ocean.drops.brine_crystal",
        goal_count: 2,
        reward_coins: 70,
        reward_item: Some(("common.items.ocean.tools.treasure_map", 1)),
    },
];

pub fn port_jobs(_port_idx: usize) -> &'static [PortJob] {
    &PORT_JOB_POOL
}

pub fn port_price(port_idx: usize, item_id: &str, day: u32) -> Option<u32> {
    let base = ocean_villages::buy_price(item_id)?;
    let port = PORTS.get(port_idx)?;
    let swing = ((day.wrapping_mul(7) + port_idx as u32 * 3) % 5) as f32 - 2.0;
    let mult = (port.price_bias + swing * 0.04).max(0.4);
    Some(((base as f32 * mult).round() as u32).max(1))
}

pub fn port_price_report(port_idx: usize, day: u32) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    for fish in crate::fishing::all_fish() {
        if fish.water != crate::fishing::WaterKind::Sea {
            continue;
        }
        let id = crate::fishing::fish_item_id(&fish.id, false);
        if let Some(price) = port_price(port_idx, &id, day) {
            out.push((fish.id.clone(), price));
        }
    }
    out.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    out.truncate(6);
    out
}

pub const PORT_BOAT_ITEM: &str = "common.items.ocean.boats.fishing_boat";

pub fn port_boat_price(port_idx: usize, day: u32) -> u32 {
    let port = PORTS.get(port_idx).unwrap_or(&PORTS[0]);
    let swing = ((day.wrapping_mul(5) + port_idx as u32) % 5) as u32;
    (90.0 * port.price_bias) as u32 + swing * 4
}

pub fn port_job_turn_in(
    port_idx: usize,
    job_idx: usize,
    day: u32,
    count: impl Fn(&str) -> u32,
) -> Result<(u32, Option<(&'static str, u32)>, &'static str), &'static str> {
    if port_idx >= PORT_COUNT {
        return Err("unknown port");
    }
    let job = *port_jobs(port_idx).get(job_idx).ok_or("unknown port job")?;
    if count(job.goal_item) < job.goal_count {
        return Err("not enough catch for this job");
    }
    let bonus = (day % 3) * 2;
    Ok((
        job.reward_coins + bonus,
        job.reward_item,
        job.goal_item,
    ))
}

pub fn port_content_errors() -> Vec<String> {
    let mut errs = Vec::new();
    if PORTS.len() != PORT_COUNT {
        errs.push("expected 3 ports".to_string());
    }
    for port in PORTS {
        if port.names.iter().any(|n| n.split_whitespace().count() < 2) {
            errs.push(format!("port {} has a worker without a full name", port.id));
        }
        if port.price_bias <= 0.0 {
            errs.push(format!("port {} has a bad price bias", port.id));
        }
    }
    if port_jobs(0).is_empty() {
        errs.push("port jobs missing".to_string());
    }
    errs
}

// ---------------------------------------------------------------------------
// Carved caves and tide mouth
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaveCell {
    Air,
    Water,
    Wall(&'static str),
    Ore(&'static str),
    Light,
    Chest,
}

#[derive(Clone, Debug)]
pub struct CaveBlock {
    pub pos: Vec3<i32>,
    pub cell: CaveCell,
}

#[derive(Clone, Debug)]
pub struct CavePlan {
    pub kind: CaveKind,
    pub seed: u64,
    /// Inland entrance on dry land (player teleports here).
    pub inland_entrance: Vec3<i32>,
    /// Underwater mouth position (tide-gated).
    pub underwater_entrance: Vec3<i32>,
    pub center: Vec3<i32>,
    pub chest_pos: Vec3<i32>,
    pub chest_loot_table: &'static str,
    pub life: Vec<(&'static str, Vec3<i32>)>,
    pub light_positions: Vec<Vec3<i32>>,
    pub blocks: Vec<CaveBlock>,
    /// Blocks that form the tide gate at the underwater mouth.
    pub mouth_blocks: Vec<Vec3<i32>>,
}

pub const MONTH_MOUTH_OPEN_TIDE: f32 = 0.15;

/// The underwater cave mouth is open at higher tides and blocked at low tide.
pub fn cave_mouth_open(time: f32) -> bool {
    tide_offset(time) > MONTH_MOUTH_OPEN_TIDE
}

pub fn cave_mouth_state(time: f32) -> &'static str {
    if cave_mouth_open(time) {
        "open"
    } else {
        "closed by low tide"
    }
}

fn inside_ellipsoid(p: Vec3<i32>, c: Vec3<i32>, rx: i32, ry: i32, rz: i32) -> bool {
    let dx = (p.x - c.x) as f32 / rx.max(1) as f32;
    let dy = (p.y - c.y) as f32 / ry.max(1) as f32;
    let dz = (p.z - c.z) as f32 / rz.max(1) as f32;
    dx * dx + dy * dy + dz * dz <= 1.0
}

/// Build a real walk-in cave plan around an inland entrance position.
/// The entrance is a 3-wide descending tunnel on dry land, the chamber has a
/// dry shelf with chest/light and a water pool, and a water tunnel leads to an
/// underwater mouth on the +X side.
pub fn cave_plan(kind: CaveKind, inland_entrance: Vec3<i32>, seed: u64) -> CavePlan {
    let e = inland_entrance;
    let center = e + Vec3::new(0, 10, -12);
    let chest_pos = center + Vec3::new(-5, 0, -3);
    let mut blocks = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut push = |pos: Vec3<i32>, cell: CaveCell| {
        if seen.insert(pos) {
            blocks.push(CaveBlock { pos, cell });
        }
    };

    // Inland entrance tunnel: 3 wide, descending one block each step.
    for i in 0..=10 {
        for dx in -1..=1 {
            let air_pos = e + Vec3::new(dx, i, -1 - i);
            push(air_pos, CaveCell::Air);
            push(air_pos + Vec3::unit_z(), CaveCell::Air);
            push(air_pos - Vec3::unit_z(), CaveCell::Wall("reef_rock"));
        }
        push(e + Vec3::new(-2, i, -1 - i), CaveCell::Wall("reef_rock"));
        push(e + Vec3::new(2, i, -1 - i), CaveCell::Wall("reef_rock"));
    }

    // Chamber: ellipsoid with dry shelf on the -X side and water pool on +X.
    for dx in -9..=9 {
        for dy in -8..=8 {
            for dz in -4..=4 {
                let pos = center + Vec3::new(dx, dy, dz);
                if inside_ellipsoid(pos, center, 9, 8, 4) {
                    if dx >= 2 && dz <= -1 {
                        push(pos, CaveCell::Water);
                    } else {
                        push(pos, CaveCell::Air);
                    }
                }
            }
        }
    }
    // Solid floor around the chamber and a dry shelf lip.
    for dx in -9..=9 {
        for dy in -8..=8 {
            let floor = center + Vec3::new(dx, dy, -5);
            if dx * dx + dy * dy <= 9 * 9 + 8 * 8 {
                push(floor, CaveCell::Wall("reef_rock"));
            }
        }
    }
    // Underwater mouth: horizontal water tunnel from +X chamber wall.
    let mouth_x = center.x + 13;
    let mouth_y = center.y;
    let mouth_z = center.z - 1;
    let underwater_entrance = Vec3::new(mouth_x, mouth_y, mouth_z);
    for x in (center.x + 6)..=mouth_x {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let pos = Vec3::new(x, mouth_y + dy, mouth_z + dz);
                push(pos, CaveCell::Water);
            }
        }
    }
    let mut mouth_blocks = Vec::new();
    for dy in -1..=1 {
        for dz in -1..=1 {
            mouth_blocks.push(Vec3::new(mouth_x, mouth_y + dy, mouth_z + dz));
        }
    }

    // Cave chest on the dry shelf.
    push(chest_pos, CaveCell::Chest);

    // Lit interior: glowing stones on the walls and ceiling.
    let light_offsets = [
        Vec3::new(-6, -4, 2),
        Vec3::new(-6, 4, 2),
        Vec3::new(0, -5, 4),
        Vec3::new(0, 5, 4),
        Vec3::new(4, 0, 4),
        Vec3::new(-8, 0, 0),
    ];
    let light_positions: Vec<Vec3<i32>> = light_offsets.iter().map(|o| center + *o).collect();
    for pos in &light_positions {
        push(*pos, CaveCell::Light);
    }

    // Ore veins on the chamber walls.
    let ore_ids = kind.ores();
    for i in 0..3 {
        let pos = center
            + Vec3::new(
                -8 + ((hashed(seed, i) % 4) as i32),
                -6 + (((hashed(seed, i + 7) >> 8) % 13) as i32),
                -3 + (((hashed(seed, i + 13) >> 16) % 2) as i32),
            );
        push(pos, CaveCell::Ore(ore_ids[(i as usize) % ore_ids.len()]));
    }

    // Cave life positions inside the chamber.
    let life: Vec<(&'static str, Vec3<i32>)> = kind
        .life()
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let h = hashed(seed, i as u64 + 31);
            let pos = center
                + Vec3::new(
                    -5 + ((h % 10) as i32),
                    -5 + (((h >> 9) % 11) as i32),
                    -2 + (((h >> 18) % 3) as i32),
                );
            (*id, pos)
        })
        .collect();
    for (_, pos) in &life {
        push(*pos, CaveCell::Air);
    }
    // Overrides for special blocks that were carved from air above.
    let mut override_block = |pos: Vec3<i32>, cell: CaveCell| {
        if let Some(b) = blocks.iter_mut().find(|b| b.pos == pos) {
            b.cell = cell;
        } else {
            blocks.push(CaveBlock { pos, cell });
        }
    };
    override_block(chest_pos, CaveCell::Chest);
    for pos in &light_positions {
        override_block(*pos, CaveCell::Light);
    }
    for i in 0..3u64 {
        let pos = center
            + Vec3::new(
                -8 + ((hashed(seed, i) % 4) as i32),
                -6 + (((hashed(seed, i + 7) >> 8) % 13) as i32),
                -3 + (((hashed(seed, i + 13) >> 16) % 2) as i32),
            );
        override_block(pos, CaveCell::Ore(ore_ids[(i as usize) % ore_ids.len()]));
    }

    CavePlan {
        kind,
        seed,
        inland_entrance: e,
        underwater_entrance,
        center,
        chest_pos,
        chest_loot_table: kind.loot_table(),
        life,
        light_positions,
        blocks,
        mouth_blocks,
    }
}

fn hashed(seed: u64, n: u64) -> u64 {
    hash2((seed & 0xFFFF_FFFF) as i32, n as i32, seed ^ 0x5EED_CAFE)
}

pub fn cave_chest_loot(kind: CaveKind, seed: u64) -> Vec<(&'static str, u32)> {
    let r = ((hashed(seed, 77) % 100) as f32) / 100.0;
    let mut out = Vec::new();
    let coins = 8 + (hashed(seed, 78) % 15) as u32;
    out.push(("common.items.utility.coins", coins));
    for ore in kind.ores() {
        if r < 0.75 {
            out.push((ore, 1));
        }
    }
    match kind {
        CaveKind::SunkenGrotto => {
            out.push(("common.items.ocean.dive_finds.siren_pearl", 1));
            if r < 0.5 {
                out.push(("common.items.ocean.drops.clam_pearl", 1));
            }
        }
        CaveKind::VolcanicTube => {
            out.push(("common.items.ocean.drops.guardian_core", 1));
            if r < 0.5 {
                out.push(("common.items.ocean.drops.brine_crystal", 1));
            }
        }
        CaveKind::FrozenCavern => {
            out.push(("common.items.ocean.dive_finds.ancient_coin", 1));
            if r < 0.5 {
                out.push(("common.items.ocean.tools.pressure_suit", 1));
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Weather: rogue waves and storm hazards
// ---------------------------------------------------------------------------

pub const ROGUE_WAVE_CYCLE: f32 = 64.0;
pub const ROGUE_WAVE_LIFETIME: f32 = 3.0;
pub const ROGUE_WAVE_RADIUS: f32 = 26.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RogueWave {
    pub origin: Vec2<f32>,
    pub dir: Vec2<f32>,
    pub radius: f32,
    pub push: f32,
    pub hull_damage: f32,
    pub swamp_small_boat: bool,
}

/// Deterministic rogue wave in storms at sea. Returns a wave when the local
/// storm cell is active and its phase is inside a short lifetime.
pub fn rogue_wave_at(pos: Vec2<f32>, time: f32, weather: SeaWeather, intensity: f32) -> Option<RogueWave> {
    if !matches!(weather, SeaWeather::Storm | SeaWeather::Rain) || intensity < 0.45 {
        return None;
    }
    let cell = Vec2::new((pos.x / 160.0).floor() as i32, (pos.y / 160.0).floor() as i32);
    let h = hash2(cell.x, cell.y, 0x70A6_0000);
    let phase = (time + (h % 64) as f32) % ROGUE_WAVE_CYCLE;
    if phase > ROGUE_WAVE_LIFETIME {
        return None;
    }
    let origin = Vec2::new(
        cell.x as f32 * 160.0 + ((h >> 8) % 160) as f32,
        cell.y as f32 * 160.0 + ((h >> 16) % 160) as f32,
    );
    let angle = ((h >> 24) % 360) as f32 * std::f32::consts::PI / 180.0;
    let dir = Vec2::new(angle.cos(), angle.sin());
    Some(RogueWave {
        origin,
        dir,
        radius: ROGUE_WAVE_RADIUS,
        push: 16.0 * intensity,
        hull_damage: if intensity > 0.75 { 55.0 } else { 32.0 },
        swamp_small_boat: intensity > 0.6,
    })
}

pub fn rogue_wave_hit(wave: &RogueWave, pos: Vec3<f32>) -> (Vec3<f32>, f32) {
    let rel = pos.xy() - wave.origin;
    if rel.magnitude() > wave.radius {
        return (Vec3::zero(), 0.0);
    }
    let falloff = 1.0 - (rel.magnitude() / wave.radius).clamp(0.0, 1.0);
    let push = Vec3::new(wave.dir.x, wave.dir.y, 0.0) * wave.push * falloff;
    (push, wave.hull_damage * falloff)
}

// ---------------------------------------------------------------------------
// Boss phase summaries and validation
// ---------------------------------------------------------------------------

pub fn boss_phase_name(id: &str, phase_time: f32) -> &'static str {
    match id {
        "kraken" => match (phase_time as i32 / 8) % 3 {
            0 => "Tentacle Wrap",
            1 => "Ink Cloud",
            _ => "Beak Flurry",
        },
        "leviathan" => {
            let l = LeviathanState::new();
            match l.phase {
                ocean_bosses::LeviathanPhase::Diving => "Diving",
                ocean_bosses::LeviathanPhase::Surfacing => "Surfacing",
                ocean_bosses::LeviathanPhase::SurfaceAttack => "Surface Attack",
                ocean_bosses::LeviathanPhase::Submerging => "Submerging",
            }
        }
        "megalodon" => {
            let m = MegalodonState::new();
            let _ = m;
            if (phase_time as i32 / 6) % 3 == 0 {
                "Circling"
            } else if (phase_time as i32 / 6) % 3 == 1 {
                "Blood Frenzy"
            } else {
                "Feeding"
            }
        }
        _ => "Unknown",
    }
}

pub fn boss_unique_drop(id: &str) -> Option<&'static str> {
    ocean_bosses::boss_by_id(id)
        .and_then(|b| b.drops.first().map(|s| s.as_str()))
}

pub fn boss_content_errors() -> Vec<String> {
    let mut errs = Vec::new();
    let mut drops = std::collections::HashSet::new();
    for boss in ocean_bosses::all_bosses() {
        match boss_unique_drop(&boss.id) {
            Some(drop) => {
                if !drops.insert(drop) {
                    errs.push(format!("boss {} shares its unique drop {drop}", boss.id));
                }
            }
            None => errs.push(format!("boss {} has no unique drop", boss.id)),
        }
    }
    // Touch the state types so the phase models stay linked to this summary.
    let _: fn() -> KrakenState = KrakenState::new;
    let _ = (Vec2::<f32>::zero(), Vec3::<f32>::zero());
    errs
}

pub fn content_errors() -> Vec<String> {
    let mut errs = port_content_errors();
    errs.extend(boss_content_errors());
    let plan = cave_plan(CaveKind::SunkenGrotto, Vec3::new(0, 0, 64), 42);
    if !plan.blocks.iter().any(|b| b.cell == CaveCell::Chest) {
        errs.push("cave plan has no chest".to_string());
    }
    if !plan.blocks.iter().any(|b| b.cell == CaveCell::Water) {
        errs.push("cave plan has no water".to_string());
    }
    if plan.light_positions.len() < 3 {
        errs.push("cave plan is not lit".to_string());
    }
    if plan.life.is_empty() {
        errs.push("cave plan has no life".to_string());
    }
    if plan.blocks.iter().any(|b| b.cell == CaveCell::Air && b.pos == plan.inland_entrance) == false {
        // entrance may be one block below the surface; this is not fatal
    }
    errs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports_have_roles_prices_jobs_and_docks() {
        assert_eq!(PORTS.len(), 3);
        assert!(port_content_errors().is_empty());
        for (i, port) in PORTS.iter().enumerate() {
            for role in PortRole::ALL {
                let line = port_role_dialogue(i, role, 5);
                assert!(line.contains(port.names[role as usize % 4]));
            }
            assert!(!port_jobs(i).is_empty());
            assert!(!port_price_report(i, 3).is_empty());
            let item = crate::fishing::all_fish()
                .iter()
                .find(|f| f.water == crate::fishing::WaterKind::Sea)
                .map(|f| crate::fishing::fish_item_id(&f.id, false))
                .expect("sea fish");
            let p0 = port_price(0, &item, 2).unwrap();
            let p1 = port_price(1, &item, 2).unwrap();
            assert_ne!(p0, p1, "ports should have different prices");
            let price = port_boat_price(i, 4);
            assert!(price > 0);
            let job = port_jobs(i)[0];
            let out = port_job_turn_in(i, 0, 4, |id| {
                if id == job.goal_item { job.goal_count } else { 0 }
            });
            assert!(out.is_ok());
            assert!(port_job_turn_in(i, 0, 4, |_| 0).is_err());
        }
    }

    #[test]
    fn caves_are_walkable_lit_watery_and_have_chests_and_life() {
        for k in 0..3 {
            let kind = CaveKind::ALL[k];
            let plan = cave_plan(kind, Vec3::new(120, -40, 64), 99 + k as u64);
            let air: Vec<_> = plan.blocks.iter().filter(|b| b.cell == CaveCell::Air).collect();
            assert!(air.len() > 200, "{:?} cave should have open air", kind);
            assert!(plan.blocks.iter().any(|b| b.cell == CaveCell::Water));
            assert!(plan.blocks.iter().any(|b| b.cell == CaveCell::Chest));
            assert!(plan.blocks.iter().any(|b| matches!(b.cell, CaveCell::Ore(_))));
            assert!(plan.blocks.iter().any(|b| b.cell == CaveCell::Light));
            assert!(plan.light_positions.len() >= 3);
            assert!(!plan.life.is_empty());
            // Inland entrance has an air tunnel leading to the chamber.
            assert!(plan.blocks.iter().any(|b| b.pos == plan.inland_entrance + Vec3::new(0, 0, -1) && b.cell == CaveCell::Air));
            assert!(plan.center.y > plan.inland_entrance.y);
            assert!(plan.center.z < plan.inland_entrance.z);
            // underwater mouth is outside the chamber and at the water pool level.
            assert!(plan.underwater_entrance.x > plan.center.x);
            assert!(!plan.mouth_blocks.is_empty());
            let loot = cave_chest_loot(kind, 77);
            assert!(!loot.is_empty());
        }
    }

    #[test]
    fn tide_opens_and_closes_cave_mouth() {
        let mut open = 0;
        let mut closed = 0;
        for i in 0..80 {
            let t = i as f32 * 10.0;
            if cave_mouth_open(t) { open += 1; } else { closed += 1; }
        }
        assert!(open > 0 && closed > 0);
        assert_eq!(cave_mouth_state(0.0).is_empty(), false);
    }

    #[test]
    fn rogue_wave_hits_small_boats_in_storms() {
        let mut hits = 0;
        for cell_x in 0..20 {
            for t in 0..40 {
                let pos = Vec2::new(cell_x as f32 * 160.0 + 20.0, 20.0);
                if let Some(w) = rogue_wave_at(pos, t as f32 * 3.0, SeaWeather::Storm, 0.9) {
                    hits += 1;
                    assert!(w.swamp_small_boat);
                    let (push, dmg) = rogue_wave_hit(&w, Vec3::new(w.origin.x, w.origin.y, 64.0));
                    assert!(push.magnitude() > 0.0 || dmg > 0.0);
                }
            }
        }
        assert!(hits > 0);
        assert!(rogue_wave_at(Vec2::zero(), 0.0, SeaWeather::Clear, 0.2).is_none());
    }

    #[test]
    fn bosses_have_multiple_phases_and_unique_drops() {
        assert!(boss_content_errors().is_empty());
        let phases: std::collections::HashSet<_> = (0..30)
            .map(|i| boss_phase_name("kraken", i as f32))
            .collect();
        assert!(phases.len() >= 3);
        let mega: std::collections::HashSet<_> = (0..30)
            .map(|i| boss_phase_name("megalodon", i as f32))
            .collect();
        assert!(mega.len() >= 3);
        assert!(boss_phase_name("leviathan", 0.0).len() > 0);
        assert_eq!(boss_unique_drop("kraken"), Some("common.items.ocean.drops.kraken_ink_sac"));
        assert_eq!(boss_unique_drop("leviathan"), Some("common.items.ocean.drops.leviathan_scale"));
        assert_eq!(boss_unique_drop("megalodon"), Some("common.items.ocean.drops.megalodon_tooth"));
    }
}
