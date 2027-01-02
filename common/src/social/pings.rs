//! World pings: a spot, "help" and "come here", shared with the party and
//! shown on the map with a colour and a distance.

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vek::Vec3;

/// True when all three components are finite numbers.
fn vec3_finite(v: Vec3<f32>) -> bool { v.x.is_finite() && v.y.is_finite() && v.z.is_finite() }

/// Furthest a ping can be placed from the player, in blocks.
pub const PING_MAX_RANGE: f32 = 96.0;
/// Distance used when the aim ray does not hit terrain.
pub const PING_FALLBACK_DISTANCE: f32 = 32.0;
/// How long a ping stays on the map, in seconds.
pub const PING_LIFETIME_SECS: f32 = 12.0;

/// Kind of ping.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PingKind {
    /// Mark the spot the player looks at.
    Spot,
    /// Ask the party for help.
    Help,
    /// Ask the party to come to this spot.
    ComeHere,
}

impl PingKind {
    pub const ALL: [Self; 3] = [Self::Spot, Self::Help, Self::ComeHere];

    pub fn name_key(self) -> &'static str {
        match self {
            Self::Spot => "hud-social-ping-spot",
            Self::Help => "hud-social-ping-help",
            Self::ComeHere => "hud-social-ping-come_here",
        }
    }

    /// Short label used in chat notices and map tooltips.
    pub fn label(self) -> &'static str {
        match self {
            Self::Spot => "Spot",
            Self::Help => "Help",
            Self::ComeHere => "Come here",
        }
    }

    /// Marker colour (amber for spot, red for help, teal for come here).
    pub fn color(self) -> [f32; 4] {
        match self {
            Self::Spot => [0.95, 0.74, 0.41, 1.0],
            Self::Help => [0.95, 0.30, 0.26, 1.0],
            Self::ComeHere => [0.18, 0.85, 0.78, 1.0],
        }
    }

    /// Default keybind name shown in the social page.
    pub fn key_hint(self) -> &'static str {
        match self {
            Self::Spot => "[",
            Self::Help => "?",
            Self::ComeHere => "!",
        }
    }
}

/// Where the client was looking when the ping key was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PingAim {
    pub origin: Vec3<f32>,
    pub dir: Vec3<f32>,
}

impl PingAim {
    /// Reject non-finite values and normalize the direction.
    pub fn sanitized(self) -> Option<Self> {
        if !vec3_finite(self.origin) || !vec3_finite(self.dir) {
            return None;
        }
        let len = self.dir.magnitude();
        if !len.is_finite() || len < 1e-4 {
            return None;
        }
        Some(Self {
            origin: self.origin,
            dir: self.dir / len,
        })
    }
}

/// Pick the ping position from a sanitized aim and an optional terrain hit
/// distance. The result is always within [`PING_MAX_RANGE`] of the origin.
pub fn ping_from_aim(aim: PingAim, terrain_hit: Option<f32>) -> Option<Vec3<f32>> {
    let aim = aim.sanitized()?;
    let distance = match terrain_hit {
        Some(d) if d.is_finite() && d > 0.0 => d.min(PING_MAX_RANGE),
        _ => PING_FALLBACK_DISTANCE,
    };
    let pos = aim.origin + aim.dir * distance;
    vec3_finite(pos).then_some(pos)
}

/// Clamp a target position into the allowed ping range from `origin`.
pub fn clamp_ping_pos(origin: Vec3<f32>, target: Vec3<f32>) -> Option<Vec3<f32>> {
    if !vec3_finite(origin) || !vec3_finite(target) {
        return None;
    }
    let delta = target - origin;
    let dist = delta.magnitude();
    if !dist.is_finite() {
        return None;
    }
    if dist <= PING_MAX_RANGE {
        Some(target)
    } else {
        Some(origin + delta / dist * PING_MAX_RANGE)
    }
}

/// A world ping ready to send to players.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ping {
    pub kind: PingKind,
    pub from: Uuid,
    pub from_name: String,
    pub world: String,
    pub pos: Vec3<f32>,
}

impl Ping {
    pub fn new(
        kind: PingKind,
        from: Uuid,
        from_name: impl Into<String>,
        world: impl Into<String>,
        pos: Vec3<f32>,
    ) -> Self {
        Self {
            kind,
            from,
            from_name: from_name.into(),
            world: world.into(),
            pos,
        }
    }

    pub fn color(&self) -> [f32; 4] {
        self.kind.color()
    }

    /// Distance from a receiver position in blocks.
    pub fn distance_from(&self, at: Vec3<f32>) -> f32 {
        self.pos.distance(at)
    }

    /// Text shown on the map marker: kind and rounded distance.
    pub fn map_label(&self, at: Vec3<f32>) -> String {
        format!(
            "{} ({}) {}m",
            self.kind.label(),
            self.from_name,
            self.distance_from(at).round() as i32
        )
    }

    /// Chat notice text for receivers.
    pub fn notice(&self, at: Vec3<f32>) -> String {
        format!(
            "{} ping from {} - {}m",
            self.kind.label(),
            self.from_name,
            self.distance_from(at).round() as i32
        )
    }
}

/// Active pings on the client, with expiry.
#[derive(Clone, Debug, Default)]
pub struct PingBook {
    entries: Vec<(Ping, f32)>,
}

impl PingBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a ping. The newest ping replaces an older ping of the same kind
    /// from the same player so the map does not fill with stale markers.
    pub fn push(&mut self, ping: Ping) {
        self.entries
            .retain(|(p, _)| !(p.from == ping.from && p.kind == ping.kind));
        self.entries.push((ping, PING_LIFETIME_SECS));
    }

    /// Age the pings by `dt` seconds and drop expired ones.
    pub fn tick(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.entries.retain_mut(|(_, remaining)| {
            *remaining -= dt;
            *remaining > 0.0
        });
    }

    pub fn active(&self) -> impl Iterator<Item = &Ping> {
        self.entries.iter().map(|(ping, _)| ping)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn origin() -> Vec3<f32> {
        Vec3::new(10.0, 20.0, 30.0)
    }

    #[test]
    fn ping_kinds_have_distinct_colours_and_labels() {
        assert_eq!(PingKind::ALL.len(), 3);
        let colors: Vec<_> = PingKind::ALL.iter().map(|k| k.color()).collect();
        for (i, a) in colors.iter().enumerate() {
            for b in colors.iter().skip(i + 1) {
                assert_ne!(a, b);
            }
            assert_eq!(a[3], 1.0);
        }
        assert_eq!(PingKind::Spot.color(), [0.95, 0.74, 0.41, 1.0]); // amber
        assert_eq!(PingKind::ComeHere.color(), [0.18, 0.85, 0.78, 1.0]); // teal
        assert!(!PingKind::Help.label().is_empty());
    }

    #[test]
    fn aim_is_sanitized_and_clamped_to_max_range() {
        assert!(PingAim { origin: origin(), dir: Vec3::zero() }.sanitized().is_none());
        assert!(
            PingAim {
                origin: Vec3::new(f32::NAN, 0.0, 0.0),
                dir: Vec3::unit_x()
            }
            .sanitized()
            .is_none()
        );
        let aim = PingAim { origin: origin(), dir: Vec3::new(2.0, 0.0, 0.0) };
        let clean = aim.sanitized().unwrap();
        assert!((clean.dir - Vec3::unit_x()).magnitude() < 1e-5);

        let hit = ping_from_aim(aim, Some(15.0)).unwrap();
        assert!((hit - (origin() + Vec3::unit_x() * 15.0)).magnitude() < 1e-4);
        let capped = ping_from_aim(aim, Some(500.0)).unwrap();
        assert!((capped.distance(origin()) - PING_MAX_RANGE).abs() < 1e-3);
        let fallback = ping_from_aim(aim, None).unwrap();
        assert!((fallback.distance(origin()) - PING_FALLBACK_DISTANCE).abs() < 1e-3);
        // Negative or non-finite hit distances fall back to the default.
        assert_eq!(ping_from_aim(aim, Some(f32::NAN)), ping_from_aim(aim, None));
        assert_eq!(ping_from_aim(aim, Some(-4.0)), ping_from_aim(aim, None));
    }

    #[test]
    fn clamp_ping_pos_rejects_bad_values_and_clamps_far_points() {
        assert!(clamp_ping_pos(origin(), Vec3::new(f32::INFINITY, 0.0, 0.0)).is_none());
        let close = origin() + Vec3::new(3.0, 0.0, 0.0);
        assert_eq!(clamp_ping_pos(origin(), close), Some(close));
        let far = clamp_ping_pos(origin(), origin() + Vec3::new(500.0, 0.0, 0.0)).unwrap();
        assert!((far.distance(origin()) - PING_MAX_RANGE).abs() < 1e-3);
    }

    #[test]
    fn ping_carries_colour_distance_and_labels() {
        let at = origin();
        let pos = at + Vec3::new(30.0, 40.0, 0.0); // distance 50
        let ping = Ping::new(
            PingKind::Help,
            Uuid::from_u128(7),
            "Alice",
            "Overworld",
            pos,
        );
        assert_eq!(ping.color(), PingKind::Help.color());
        assert!((ping.distance_from(at) - 50.0).abs() < 1e-3);
        let label = ping.map_label(at);
        assert!(label.contains("Help") && label.contains("Alice") && label.contains("50m"));
        assert!(ping.notice(at).contains("Help") && ping.notice(at).contains("50m"));
    }

    #[test]
    fn ping_book_expires_old_pings_and_replaces_same_kind() {
        let mut book = PingBook::new();
        let alice = Uuid::from_u128(1);
        let bob = Uuid::from_u128(2);
        let ping = |from, name, kind, x| {
            Ping::new(kind, from, name, "Overworld", Vec3::new(x, 0.0, 0.0))
        };
        book.push(ping(alice, "Alice", PingKind::Spot, 1.0));
        book.push(ping(alice, "Alice", PingKind::Spot, 5.0));
        book.push(ping(bob, "Bob", PingKind::Help, 2.0));
        assert_eq!(book.len(), 2);
        let spot = book
            .active()
            .find(|p| p.kind == PingKind::Spot)
            .unwrap();
        assert_eq!(spot.pos.x, 5.0);

        book.tick(PING_LIFETIME_SECS - 1.0);
        assert_eq!(book.len(), 2);
        book.tick(2.0);
        assert!(book.is_empty());
        book.tick(f32::NAN);
        assert!(book.is_empty());
    }
}
