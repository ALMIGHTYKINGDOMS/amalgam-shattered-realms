//! Deep ocean trenches, volcanic vents, hot plumes and trench-only life.
//!
//! Placement is deterministic per world chunk so the headless world test and
//! the live terrain layer agree on where every trench sits.

use crate::ocean::{BELL_MAX_DEPTH, PRESSURE_DAMAGE_PER_SEC, SAFE_DIVE_DEPTH};
use vek::Vec2;

pub const TRENCH_MIN_DEPTH: f32 = 22.0;
pub const PLUME_RADIUS: f32 = 3.5;
pub const PLUME_DAMAGE_PER_SEC: f32 = 9.0;

#[derive(Clone, Debug, PartialEq)]
pub struct VentDef {
    /// Local position in blocks inside the 32x32 chunk.
    pub pos: Vec2<i32>,
    pub plume_height: f32,
    pub heat_damage_per_sec: f32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChimneyDef {
    pub pos: Vec2<i32>,
    pub height: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrenchSite {
    pub id: String,
    pub local_center: Vec2<i32>,
    pub radius: f32,
    pub depth: f32,
    pub vents: Vec<VentDef>,
    pub chimneys: Vec<ChimneyDef>,
    /// Trench-only species ids from `ocean_life.ron`.
    pub life: Vec<&'static str>,
}

pub const TRENCH_LIFE: [&str; 3] = ["vent_worm", "blind_fish", "abyss_stalker"];

fn trench_rng(chunk_pos: Vec2<i32>) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for v in [chunk_pos.x as i64, chunk_pos.y as i64] {
        h ^= v as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h.max(1)
}

fn next_rand(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state >> 16
}

/// A deep trench sits only in cold-temperate or warm deep water (not under
/// polar ice) past `TRENCH_MIN_DEPTH`. About one in five deep chunks carries
/// a trench site.
pub fn trench_for_chunk(chunk_pos: Vec2<i32>, depth: f32, temp: f32) -> Option<TrenchSite> {
    if depth < TRENCH_MIN_DEPTH || temp < -0.1 {
        return None;
    }
    let mut rng = trench_rng(chunk_pos);
    if next_rand(&mut rng) % 5 != 0 {
        return None;
    }
    let cx = 6 + (next_rand(&mut rng) % 20) as i32;
    let cy = 6 + (next_rand(&mut rng) % 20) as i32;
    let vent_count = 1 + (next_rand(&mut rng) % 2) as usize;
    let mut vents = Vec::new();
    for _ in 0..vent_count {
        let vx = 4 + (next_rand(&mut rng) % 24) as i32;
        let vy = 4 + (next_rand(&mut rng) % 24) as i32;
        let plume_height = 8.0 + (next_rand(&mut rng) % 12) as f32;
        vents.push(VentDef {
            pos: Vec2::new(vx, vy),
            plume_height,
            heat_damage_per_sec: PLUME_DAMAGE_PER_SEC,
        });
    }
    let chimney_count = 2 + (next_rand(&mut rng) % 3) as usize;
    let mut chimneys = Vec::new();
    for _ in 0..chimney_count {
        let px = 3 + (next_rand(&mut rng) % 26) as i32;
        let py = 3 + (next_rand(&mut rng) % 26) as i32;
        let height = (3 + (next_rand(&mut rng) % 8) as u8).max(3);
        chimneys.push(ChimneyDef {
            pos: Vec2::new(px, py),
            height,
        });
    }
    Some(TrenchSite {
        id: format!("trench_{}_{}", chunk_pos.x, chunk_pos.y),
        local_center: Vec2::new(cx, cy),
        radius: 14.0,
        depth,
        vents,
        chimneys,
        life: TRENCH_LIFE.to_vec(),
    })
}

/// Damage per second from standing in a hot vent plume. A heat suit cuts the
/// damage to a quarter. The plume reaches from the vent up to `plume_height`.
pub fn plume_damage(
    vent: &VentDef,
    pos: Vec2<f32>,
    height_above_floor: f32,
    has_heat_gear: bool,
) -> f32 {
    if height_above_floor < 0.0 || height_above_floor > vent.plume_height {
        return 0.0;
    }
    if pos.distance(vent.pos.map(|e| e as f32)) > PLUME_RADIUS {
        return 0.0;
    }
    vent.heat_damage_per_sec * if has_heat_gear { 0.25 } else { 1.0 }
}

/// Pressure damage in trenches. The diving bell is good to `BELL_MAX_DEPTH`;
/// past that a reinforced suit is needed. Trench pressure hurts twice as fast
/// as ordinary deep water so dive gear matters.
pub fn trench_pressure_damage(
    depth: f32,
    has_diving_bell: bool,
    has_pressure_suit: bool,
    dt: f32,
) -> f32 {
    if depth <= SAFE_DIVE_DEPTH || has_pressure_suit || (has_diving_bell && depth <= BELL_MAX_DEPTH) {
        return 0.0;
    }
    let over = if has_diving_bell {
        depth - BELL_MAX_DEPTH
    } else {
        depth - SAFE_DIVE_DEPTH
    };
    PRESSURE_DAMAGE_PER_SEC * 2.0 * over.max(1.0) * dt.max(0.0)
}

/// Check that trench life ids exist in the shared ocean life table.
pub fn content_errors() -> Vec<String> {
    let mut errors = Vec::new();
    for id in TRENCH_LIFE {
        if crate::ocean_life::life_def(id).is_none() {
            errors.push(format!("missing trench life definition: {id}"));
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trenches_only_form_in_deep_non_polar_water_with_vents_chimneys_and_life() {
        assert!(trench_for_chunk(Vec2::new(4, 7), 12.0, 0.3).is_none());
        assert!(trench_for_chunk(Vec2::new(4, 7), 40.0, -0.5).is_none());
        let mut found = 0;
        for x in 0..40 {
            for y in 0..40 {
                if let Some(site) = trench_for_chunk(Vec2::new(x, y), 40.0, 0.3) {
                    found += 1;
                    assert!(site.depth >= TRENCH_MIN_DEPTH);
                    assert!(site.local_center.x >= 0 && site.local_center.x < 32);
                    assert!(!site.vents.is_empty(), "trench has volcanic vents");
                    assert!(site.chimneys.len() >= 2, "trench has chimney formations");
                    assert!(site.chimneys.iter().all(|c| c.height >= 3));
                    for id in &site.life {
                        assert!(TRENCH_LIFE.contains(id));
                    }
                    assert_eq!(site, trench_for_chunk(Vec2::new(x, y), 40.0, 0.3).unwrap());
                }
            }
        }
        assert!(found >= 20, "expected many trenches across deep chunks, got {found}");
        assert!(content_errors().is_empty(), "trench content errors: {:?}", content_errors());
    }

    #[test]
    fn vent_plumes_hurt_and_pressure_requires_dive_gear() {
        let vent = VentDef {
            pos: Vec2::new(4, 4),
            plume_height: 10.0,
            heat_damage_per_sec: PLUME_DAMAGE_PER_SEC,
        };
        let hot = plume_damage(&vent, Vec2::new(5.0, 4.0), 4.0, false);
        assert!(hot > 0.0);
        assert!(plume_damage(&vent, Vec2::new(5.0, 4.0), 4.0, true) < hot);
        assert_eq!(plume_damage(&vent, Vec2::new(20.0, 20.0), 4.0, false), 0.0);
        assert_eq!(plume_damage(&vent, Vec2::new(5.0, 4.0), 12.0, false), 0.0);
        let pressure = trench_pressure_damage(48.0, false, false, 0.5);
        assert!(pressure > 0.0);
        assert_eq!(trench_pressure_damage(48.0, false, true, 0.5), 0.0);
        assert!(trench_pressure_damage(72.0, true, false, 0.5) > 0.0);
        assert_eq!(trench_pressure_damage(48.0, true, false, 0.5), 0.0);
    }
}
