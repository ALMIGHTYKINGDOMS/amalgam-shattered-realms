//! Weather on the water: wave height and boat damage, tsunami warning and
//! inland push, and tides that move harbour water up and down.

use crate::ocean::{BoatHull, ROUGH_WATER_THRESHOLD};
use std::f32::consts::TAU;
use vek::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeaWeather {
    Clear,
    Fog,
    Rain,
    Storm,
}

impl SeaWeather {
    pub const ALL: [Self; 4] = [Self::Clear, Self::Fog, Self::Rain, Self::Storm];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::Fog => "Fog",
            Self::Rain => "Rain",
            Self::Storm => "Storm",
        }
    }

    /// Wave height in blocks for an intensity in `0..1`.
    pub fn wave_height(self, intensity: f32) -> f32 {
        let i = intensity.clamp(0.0, 1.0);
        match self {
            Self::Clear => 0.25 + i * 0.25,
            Self::Fog => 0.35 + i * 0.3,
            Self::Rain => 0.9 + i * 0.8,
            Self::Storm => 2.2 + i * 2.6,
        }
    }

    /// Roughness fed into `BoatHull::rough_water`.
    pub fn roughness(self, intensity: f32) -> f32 {
        let i = intensity.clamp(0.0, 1.0);
        match self {
            Self::Clear => 0.15 + i * 0.15,
            Self::Fog => 0.25 + i * 0.2,
            Self::Rain => 0.5 + i * 0.25,
            Self::Storm => 0.9 + i * 0.35,
        }
    }

    /// True when the water is rough enough to hurt small boats.
    pub fn hurts_small_boats(self, intensity: f32) -> bool {
        self.roughness(intensity) > ROUGH_WATER_THRESHOLD
    }
}

/// Step wave damage on a boat for `dt` seconds in the given weather.
/// Returns the hull damage dealt.
pub fn apply_weather_to_boat(
    hull: &mut BoatHull,
    weather: SeaWeather,
    intensity: f32,
    dt: f32,
) -> f32 {
    let roughness = weather.roughness(intensity);
    let damage = hull.rough_water(roughness, dt);
    if matches!(weather, SeaWeather::Storm) && hull.has_sail && !hull.sinking {
        // Big waves hit a tall sail boat harder than a low rowboat.
        let extra = 0.5 * roughness * dt.max(0.0);
        hull.damage(extra);
        damage + extra
    } else {
        damage
    }
}

/// A tsunami front that starts at a coastline, warns for a while, then moves
/// inland and pushes/damages anything in its path.
#[derive(Clone, Debug, PartialEq)]
pub struct TsunamiFront {
    /// Coast line point in world blocks (x, y).
    pub coast: Vec2<f32>,
    /// Unit direction toward land.
    pub dir: Vec2<f32>,
    pub speed: f32,
    pub travelled: f32,
    pub max_distance: f32,
    pub height: f32,
    pub warning_left: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TsunamiStep {
    pub warned: bool,
    pub active: bool,
    /// Push applied to entities this step.
    pub push: Vec3<f32>,
    /// Damage per second inside the front.
    pub damage_per_sec: f32,
}

impl TsunamiFront {
    pub fn new(coast: Vec2<f32>, dir: Vec2<f32>, warning_secs: f32) -> Self {
        let dir = if dir.magnitude_squared() > 0.0 {
            dir.normalized()
        } else {
            Vec2::new(1.0, 0.0)
        };
        Self {
            coast,
            dir,
            speed: 9.0,
            travelled: 0.0,
            max_distance: 160.0,
            height: 7.0,
            warning_left: warning_secs.max(0.0),
        }
    }

    pub fn is_warning(&self) -> bool { self.warning_left > 0.0 }

    pub fn is_active(&self) -> bool {
        self.warning_left <= 0.0 && self.travelled < self.max_distance
    }

    /// Front line distance from the coast at the current time.
    pub fn front_distance(&self) -> f32 { self.travelled }

    /// Step the tsunami. During the warning it does not move. After the
    /// warning it advances along `dir`, pushing and hurting targets near the
    /// front. `target` is the world position of a player or boat.
    pub fn step(&mut self, target: Vec2<f32>, dt: f32) -> TsunamiStep {
        let dt = dt.max(0.0);
        if self.warning_left > 0.0 {
            self.warning_left = (self.warning_left - dt).max(0.0);
            return TsunamiStep {
                warned: self.warning_left > 0.0,
                active: false,
                push: Vec3::zero(),
                damage_per_sec: 0.0,
            };
        }
        if self.travelled >= self.max_distance {
            return TsunamiStep {
                warned: false,
                active: false,
                push: Vec3::zero(),
                damage_per_sec: 0.0,
            };
        }
        self.travelled = (self.travelled + self.speed * dt).min(self.max_distance);
        let rel = target - self.coast;
        let along = rel.dot(self.dir);
        let across = (rel - self.dir * along).magnitude();
        let in_front = (along - self.travelled).abs() <= 6.0 + self.speed * dt
            && across <= 48.0
            && along >= 0.0
            && along <= self.max_distance;
        if in_front {
            TsunamiStep {
                warned: false,
                active: true,
                push: Vec3::new(self.dir.x, self.dir.y, 0.0) * 5.0 * dt + Vec3::new(0.0, 0.0, 0.8),
                damage_per_sec: 6.0 + self.height,
            }
        } else {
            TsunamiStep {
                warned: false,
                active: true,
                push: Vec3::zero(),
                damage_per_sec: 0.0,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tides
// ---------------------------------------------------------------------------

pub const TIDE_PERIOD_SECONDS: f32 = 720.0;
/// Half the height difference between low and high tide, in blocks.
pub const TIDE_RANGE: f32 = 1.6;

/// Tide height offset in blocks for a time in seconds. Positive is high tide.
pub fn tide_offset(time: f32) -> f32 {
    (time * TAU / TIDE_PERIOD_SECONDS).sin() * TIDE_RANGE
}

/// Water level at a harbour for a base level and time.
pub fn harbour_water_level(base_level: f32, time: f32) -> f32 {
    base_level + tide_offset(time)
}

/// Docks stay usable while the tide is not at extreme low water.
pub fn dock_usable(water_level: f32, dock_deck_level: f32) -> bool {
    (dock_deck_level - water_level).abs() <= 3.2
}

/// Shallow coral is readable (close enough to the surface to see) at low and
/// mid tide; at high tide some shallow heads are deeper but still visible with
/// a dive light. Returns the water depth over a coral head at `base_depth`.
pub fn coral_depth_at_tide(base_depth: f32, time: f32) -> f32 {
    base_depth - tide_offset(time)
}

pub fn coral_readable(base_depth: f32, time: f32, has_dive_light: bool) -> bool {
    let depth = coral_depth_at_tide(base_depth, time);
    depth <= if has_dive_light { 16.0 } else { 8.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocean::{all_boats, BoatHull};

    #[test]
    fn storms_raise_waves_and_hurt_small_boats() {
        let clear = SeaWeather::Clear;
        let storm = SeaWeather::Storm;
        assert!(storm.wave_height(0.8) > clear.wave_height(0.8) * 4.0);
        assert!(clear.roughness(0.5) < ROUGH_WATER_THRESHOLD);
        assert!(storm.roughness(0.5) > ROUGH_WATER_THRESHOLD);
        assert!(storm.hurts_small_boats(0.8));
        let def = all_boats().iter().find(|b| !b.sail).expect("rowboat");
        let mut hull = BoatHull::new(def);
        let calm = apply_weather_to_boat(&mut hull, clear, 0.3, 2.0);
        assert_eq!(calm, 0.0);
        let damaged = apply_weather_to_boat(&mut hull, storm, 0.8, 2.0);
        assert!(damaged > 0.0);
        assert!(hull.hull < hull.max_hull);
    }

    #[test]
    fn tsunami_warns_then_pushes_inland() {
        let mut wave = TsunamiFront::new(Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), 5.0);
        let target = Vec2::new(30.0, 0.0);
        let first = wave.step(target, 4.0);
        assert!(first.warned, "tsunami warns before it arrives");
        assert!(!first.active);
        assert_eq!(first.push, Vec3::zero());
        assert!(wave.is_warning());
        // Finish the warning; the front is still at the coast.
        let warn_end = wave.step(target, 2.0);
        assert!(!warn_end.warned);
        assert_eq!(wave.front_distance(), 0.0);
        // Move until the front reaches the inland target.
        let mut pushed = Vec3::<f32>::zero();
        let mut hurt = 0.0;
        for _ in 0..40 {
            let step = wave.step(target, 0.2);
            pushed += step.push;
            hurt += step.damage_per_sec;
        }
        assert!(pushed.x > 0.0, "tsunami pushes inland");
        assert!(hurt > 0.0, "tsunami hurts inside the front");
        assert!(wave.front_distance() > 10.0);
    }

    #[test]
    fn tides_move_harbour_water_and_shallow_coral_is_readable() {
        let base = 140.0;
        let high = harbour_water_level(base, 180.0);
        let low = harbour_water_level(base, 540.0);
        assert!(high > base + 1.0);
        assert!(low < base - 1.0);
        assert!(high - low > 2.5);
        assert!(dock_usable(base, 141.0));
        assert!(!dock_usable(high + 4.0, 141.0), "extreme high tide can close a low dock");
        assert!(coral_depth_at_tide(6.0, 540.0) > coral_depth_at_tide(6.0, 180.0));
        assert!(coral_readable(7.0, 180.0, false));
        assert!(!coral_readable(15.0, 180.0, false));
        assert!(coral_readable(15.0, 180.0, true));
    }
}
