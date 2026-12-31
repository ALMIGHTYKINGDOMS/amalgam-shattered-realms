//! Hit detection that matches what the player sees for melee and projectiles.
//!
//! Melee tests the closest point of the target capsule against the weapon arc.
//! Projectiles use a swept segment from the previous to the next position, so
//! a fast arrow cannot pass through a target between two ticks.

use vek::Vec3;

/// Closest distance from point `p` to the vertical capsule at `base`..`top`
/// with `radius`, together with the point on the capsule axis.
pub fn point_capsule(p: Vec3<f32>, base: Vec3<f32>, top: Vec3<f32>, radius: f32) -> (f32, Vec3<f32>) {
    let axis = top - base;
    let len_sq = axis.magnitude_squared();
    let t = if len_sq <= f32::EPSILON {
        0.0
    } else {
        ((p - base).dot(axis) / len_sq).clamp(0.0, 1.0)
    };
    let nearest = base + axis * t;
    ((p - nearest).magnitude() - radius, nearest)
}

/// Distance from a segment `a`..`b` to a point `p`.
pub fn segment_point_distance(a: Vec3<f32>, b: Vec3<f32>, p: Vec3<f32>) -> f32 {
    let ab = b - a;
    let len_sq = ab.magnitude_squared();
    let t = if len_sq <= f32::EPSILON {
        0.0
    } else {
        ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0)
    };
    (p - (a + ab * t)).magnitude()
}

/// Melee hit in a cone. `forward` must be normalized. The target is a capsule
/// from `base` to `top`. The target is hit when the closest point of the
/// target is inside `range + target_radius` and inside the weapon arc, where
/// the arc gives the target extra angular width from its radius.
pub fn melee_hits_capsule(
    attacker_eye: Vec3<f32>,
    forward: Vec3<f32>,
    range: f32,
    max_angle_rad: f32,
    base: Vec3<f32>,
    top: Vec3<f32>,
    target_radius: f32,
) -> bool {
    // Pick the capsule point closest to the attacker, not just the axis point
    // used for the radius check.
    let to_base = (base - attacker_eye).magnitude();
    let to_top = (top - attacker_eye).magnitude();
    let axis_point = if to_base <= to_top { base } else { top };
    let to_target = axis_point - attacker_eye;
    let dist = to_target.magnitude();
    if dist > range + target_radius {
        return false;
    }
    if dist <= target_radius {
        return true;
    }
    let dir = to_target / dist;
    let cos_angle = forward.dot(dir).clamp(-1.0, 1.0);
    let angle = cos_angle.acos();
    // Give the target extra angular reach based on its radius.
    let angular_radius = (target_radius / dist).asin().min(std::f32::consts::FRAC_PI_2);
    // Also check the middle of the capsule so a tall target is not missed when
    // the attacker looks at its chest.
    let middle = (base + top) * 0.5;
    let to_mid = middle - attacker_eye;
    let mid_dist = to_mid.magnitude();
    let mid_angle = if mid_dist > f32::EPSILON {
        forward.dot(to_mid / mid_dist).clamp(-1.0, 1.0).acos()
    } else {
        0.0
    };
    let mid_hit = mid_dist <= range + target_radius
        && mid_angle <= max_angle_rad
            + (target_radius / mid_dist.max(f32::EPSILON))
                .asin()
                .min(std::f32::consts::FRAC_PI_2);
    let edge_hit = angle <= max_angle_rad + angular_radius;
    edge_hit || mid_hit
}

/// Swept projectile hit from `from` to `to` against a target capsule.
pub fn projectile_hits_capsule(
    from: Vec3<f32>,
    to: Vec3<f32>,
    base: Vec3<f32>,
    top: Vec3<f32>,
    target_radius: f32,
    projectile_radius: f32,
) -> bool {
    let axis = top - base;
    let len = axis.magnitude();
    let steps = if len <= f32::EPSILON {
        1
    } else {
        (len / (target_radius.max(0.25))).ceil().max(1.0) as i32
    };
    let reach = target_radius + projectile_radius;
    for i in 0..=steps {
        let t = if steps == 0 { 0.0 } else { i as f32 / steps as f32 };
        let p = base + axis * t;
        if segment_point_distance(from, to, p) <= reach {
            return true;
        }
    }
    false
}

/// Split a fast step into substeps no longer than `max_step` so a swept test
/// can catch targets in between.
pub fn substeps(from: Vec3<f32>, to: Vec3<f32>, max_step: f32) -> Vec<Vec3<f32>> {
    let dist = (to - from).magnitude();
    let max_step = max_step.max(0.01);
    let n = (dist / max_step).ceil().max(1.0) as usize;
    (0..=n).map(|i| from + (to - from) * (i as f32 / n as f32)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_4;

    fn hits(at: Vec3<f32>, forward: Vec3<f32>, range: f32, angle: f32) -> bool {
        let base = at;
        let top = at + Vec3::new(0.0, 1.8, 0.0);
        melee_hits_capsule(Vec3::zero(), forward, range, angle, base, top, 0.4)
    }

    #[test]
    fn melee_hits_target_in_front_and_misses_behind() {
        assert!(hits(Vec3::new(0.0, 0.0, 2.0), Vec3::unit_z(), 3.0, FRAC_PI_4));
        assert!(!hits(Vec3::new(0.0, 0.0, -2.0), Vec3::unit_z(), 3.0, FRAC_PI_4));
        assert!(!hits(Vec3::new(0.0, 0.0, 4.0), Vec3::unit_z(), 3.0, FRAC_PI_4));
    }

    #[test]
    fn target_radius_extends_the_reach_a_little() {
        // Center is out of range but the body edge is in range.
        let at = Vec3::new(0.0, 0.0, 3.2);
        assert!(hits(at, Vec3::unit_z(), 3.0, FRAC_PI_4));
        let at = Vec3::new(0.0, 0.0, 3.8);
        assert!(!hits(at, Vec3::unit_z(), 3.0, FRAC_PI_4));
    }

    #[test]
    fn melee_arc_matches_the_visual_cone() {
        // 45 degree half angle: a target 40 degrees off in front is hit.
        let dir = Vec3::new(40f32.to_radians().sin(), 0.0, 40f32.to_radians().cos());
        assert!(hits(dir * 2.0, Vec3::unit_z(), 3.0, FRAC_PI_4));
        // 90 degrees off is outside the cone.
        let side = Vec3::new(2.0, 0.0, 0.2);
        assert!(!hits(side, Vec3::unit_z(), 3.0, FRAC_PI_4));
    }

    #[test]
    fn fast_projectile_cannot_tunnel_through_a_target() {
        // Tick from 0 to 100 passes a target at 50.
        let from = Vec3::new(0.0, 1.0, 0.0);
        let to = Vec3::new(100.0, 1.0, 0.0);
        let base = Vec3::new(50.0, 0.0, 0.0);
        let top = Vec3::new(50.0, 1.8, 0.0);
        assert!(projectile_hits_capsule(from, to, base, top, 0.5, 0.1));
    }

    #[test]
    fn projectile_misses_when_the_shot_is_off() {
        let from = Vec3::new(0.0, 1.0, 0.0);
        let to = Vec3::new(100.0, 1.0, 0.0);
        let base = Vec3::new(50.0, 0.0, 3.0);
        let top = Vec3::new(50.0, 1.8, 3.0);
        assert!(!projectile_hits_capsule(from, to, base, top, 0.5, 0.1));
    }

    #[test]
    fn projectile_hits_the_head_and_feet() {
        let base = Vec3::new(10.0, 0.0, 0.0);
        let top = Vec3::new(10.0, 1.8, 0.0);
        // Head height.
        assert!(projectile_hits_capsule(
            Vec3::new(0.0, 1.7, 0.0),
            Vec3::new(20.0, 1.7, 0.0),
            base,
            top,
            0.3,
            0.05
        ));
        // Feet height.
        assert!(projectile_hits_capsule(
            Vec3::new(0.0, 0.1, 0.0),
            Vec3::new(20.0, 0.1, 0.0),
            base,
            top,
            0.3,
            0.05
        ));
    }

    #[test]
    fn substeps_split_fast_steps() {
        let pts = substeps(Vec3::zero(), Vec3::new(10.0, 0.0, 0.0), 1.0);
        assert_eq!(pts.len(), 11);
        for w in pts.windows(2) {
            assert!((w[1] - w[0]).magnitude() <= 1.0 + 1e-4);
        }
    }
}
