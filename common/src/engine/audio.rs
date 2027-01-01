//! Spatial sound helpers: distance falloff and left/right panning so a mob's
//! sound tells the player where it is.

use vek::{Quaternion, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct SpatialParams {
    /// Full volume inside this distance.
    pub min_distance: f32,
    /// Silent at and past this distance.
    pub max_distance: f32,
    /// Rolloff curve exponent. Higher falls off faster.
    pub rolloff: f32,
}

impl Default for SpatialParams {
    fn default() -> Self {
        Self {
            min_distance: 2.0,
            max_distance: 64.0,
            rolloff: 1.6,
        }
    }
}

/// Inverse distance gain with a smooth cut-off at `max_distance`.
/// Returns 0 at or past `max_distance` and 1 at or inside `min_distance`.
pub fn distance_gain(distance: f32, params: SpatialParams) -> f32 {
    let min = params.min_distance.max(0.01);
    let max = params.max_distance.max(min + 0.01);
    if distance <= min {
        return 1.0;
    }
    if distance >= max {
        return 0.0;
    }
    let d = distance / min;
    let raw = 1.0 / (1.0 + (d - 1.0).powf(params.rolloff.max(0.1)));
    let edge = (max - distance) / (max - min);
    // Fade the last part so the sound does not click off at the limit.
    raw * edge.clamp(0.0, 1.0).powf(1.5)
}

/// Quaternion for the audio listener when it faces `forward` in the game's
/// Z-up world. Kira's listener frame has right = +X, up = +Y, forward = -Z, so
/// the ears point along the listener's right vector and panning follows the
/// camera facing.
pub fn listener_orientation(forward: Vec3<f32>) -> Quaternion<f32> {
    let forward = if forward.magnitude_squared() > 1e-6 {
        forward.normalized()
    } else {
        Vec3::unit_x()
    };
    let right_raw = forward.cross(Vec3::unit_z());
    let right = if right_raw.magnitude_squared() > 1e-6 {
        right_raw.normalized()
    } else {
        Vec3::unit_y()
    };
    let up = right.cross(forward).normalized();
    let back = -forward;
    // Columns are the images of local +X, +Y and +Z in the world.
    let m00 = right.x;
    let m01 = up.x;
    let m02 = back.x;
    let m10 = right.y;
    let m11 = up.y;
    let m12 = back.y;
    let m20 = right.z;
    let m21 = up.z;
    let m22 = back.z;
    let trace = m00 + m11 + m22;
    let (x, y, z, w) = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        (
            (m21 - m12) / s,
            (m02 - m20) / s,
            (m10 - m01) / s,
            0.25 * s,
        )
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        (
            0.25 * s,
            (m01 + m10) / s,
            (m02 + m20) / s,
            (m21 - m12) / s,
        )
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        (
            (m01 + m10) / s,
            0.25 * s,
            (m12 + m21) / s,
            (m02 - m20) / s,
        )
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        (
            (m02 + m20) / s,
            (m12 + m21) / s,
            0.25 * s,
            (m10 - m01) / s,
        )
    };
    Quaternion::from_xyzw(x, y, z, w).normalized()
}

/// Stereo pan in [-1, 1] for an emitter relative to the listener.
/// `listener_right` is the listener's right vector, normalized.
pub fn stereo_pan(listener_pos: Vec3<f32>, listener_right: Vec3<f32>, emitter: Vec3<f32>) -> f32 {
    let to = emitter - listener_pos;
    let dist = to.magnitude();
    if dist <= f32::EPSILON {
        return 0.0;
    }
    let dir = to / dist;
    // Close to the listener, reduce panning so a sound at your feet stays
    // centered.
    let center_fade = (dist / 1.5).clamp(0.0, 1.0);
    (listener_right.dot(dir).clamp(-1.0, 1.0) * center_fade).clamp(-1.0, 1.0)
}

/// Full spatial result for one emitter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpatialSound {
    /// Linear volume 0..1.
    pub gain: f32,
    /// -1 hard left, 0 center, 1 hard right.
    pub pan: f32,
    /// Relative low-pass factor 0..1; lower when far away or below ground.
    pub clarity: f32,
}

pub fn spatialize(
    listener_pos: Vec3<f32>,
    listener_right: Vec3<f32>,
    emitter: Vec3<f32>,
    params: SpatialParams,
) -> SpatialSound {
    let to = emitter - listener_pos;
    let dist = to.magnitude();
    let gain = distance_gain(dist, params);
    let pan = stereo_pan(listener_pos, listener_right, emitter);
    let max = params.max_distance.max(1.0);
    // Far sounds get duller, which helps the player judge distance.
    let clarity = (1.0 - (dist / max).clamp(0.0, 1.0) * 0.6).clamp(0.0, 1.0);
    SpatialSound { gain, pan, clarity }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_is_full_close_and_zero_far() {
        let p = SpatialParams::default();
        assert_eq!(distance_gain(0.0, p), 1.0);
        assert_eq!(distance_gain(1.0, p), 1.0);
        assert_eq!(distance_gain(64.0, p), 0.0);
        assert_eq!(distance_gain(200.0, p), 0.0);
        assert!(distance_gain(8.0, p) > distance_gain(20.0, p));
        assert!(distance_gain(20.0, p) > distance_gain(50.0, p));
    }

    #[test]
    fn gain_drops_without_jumps() {
        let p = SpatialParams::default();
        let mut prev = distance_gain(0.0, p);
        for i in 1..=1000 {
            let d = i as f32 * 0.1;
            let g = distance_gain(d, p);
            assert!(g <= prev + 1e-4, "gain rose at {d}");
            assert!((g - prev).abs() < 0.1, "gain jumped at {d}: {prev} -> {g}");
            prev = g;
        }
    }

    #[test]
    fn pan_points_left_and_right() {
        let listener = Vec3::zero();
        let right = Vec3::unit_x();
        assert!(stereo_pan(listener, right, Vec3::new(-10.0, 0.0, 0.0)) < -0.9);
        assert!(stereo_pan(listener, right, Vec3::new(10.0, 0.0, 0.0)) > 0.9);
        assert!(stereo_pan(listener, right, Vec3::new(0.0, 0.0, 10.0)).abs() < 1e-4);
        // At the listener's feet the sound is centered.
        assert!(stereo_pan(listener, right, Vec3::new(0.05, 0.0, 0.0)).abs() < 0.1);
    }

    #[test]
    fn spatialize_tells_direction_and_distance() {
        let p = SpatialParams::default();
        let listener = Vec3::zero();
        let right = Vec3::unit_x();
        let near_left = spatialize(listener, right, Vec3::new(-3.0, 0.0, 2.0), p);
        let far_right = spatialize(listener, right, Vec3::new(30.0, 0.0, 20.0), p);
        assert!(near_left.gain > far_right.gain);
        assert!(near_left.pan < 0.0 && far_right.pan > 0.0);
        assert!(near_left.clarity > far_right.clarity);
    }

    #[test]
    fn listener_orientation_faces_forward_and_pans_right() {
        let q = listener_orientation(Vec3::unit_x());
        let right = q * Vec3::unit_x();
        let back = q * Vec3::unit_z();
        assert!(right.dot(Vec3::new(0.0, -1.0, 0.0)) > 0.99, "{right:?}");
        assert!(back.dot(Vec3::new(-1.0, 0.0, 0.0)) > 0.99, "{back:?}");
        assert!((q * Vec3::unit_y()).dot(Vec3::unit_z()) > 0.99);
        let q = listener_orientation(Vec3::unit_y());
        let right = q * Vec3::unit_x();
        assert!(right.dot(Vec3::unit_x()) > 0.99, "{right:?}");
    }

    #[test]
    fn height_counts_toward_distance() {
        let p = SpatialParams::default();
        let flat = distance_gain(10.0, p);
        let up = distance_gain(Vec3::new(0.0, 10.0, 0.0).magnitude(), p);
        assert!((flat - up).abs() < 1e-6);
        let s = spatialize(
            Vec3::zero(),
            Vec3::unit_x(),
            Vec3::new(0.0, 20.0, 0.0),
            p,
        );
        assert!((s.pan).abs() < 0.01);
    }
}
