//! Smooth blends where rivers, caves and realm borders meet terrain.
//!
//! The world generator makes hard edges when two shapes touch. The helpers
//! here replace those hard cuts with smooth weights so the join is gradual.

/// Smooth Hermite step between `edge0` and `edge1`.
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() <= f32::EPSILON {
        return if x < edge0 { 0.0 } else { 1.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Blend two values with a smooth weight `t`.
pub fn blend(a: f32, b: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    a + (b - a) * t
}

/// Shape a river bank. `land` is the land height, `water` the river bed
/// height, and `dist` the distance from the river center in blocks.
/// `half_width` is the full-water half width, `bank` is the extra soft slope.
/// Inside `half_width` the result is close to the river bed, at
/// `half_width + bank` it is the land height, with no jump in between.
pub fn river_bank_height(land: f32, water: f32, dist: f32, half_width: f32, bank: f32) -> f32 {
    let t = smoothstep(half_width, half_width + bank.max(0.001), dist);
    // Ease the land toward the river bed so the bank meets the water cleanly.
    blend(water, land, t)
}

/// Soft weight for a cave mouth. `depth` is distance inside the cave from
/// its entrance (0 at the mouth), `softness` is the blend length. Returns 0
/// outside, 1 deep inside, smooth in between.
pub fn cave_mouth_weight(depth: f32, softness: f32) -> f32 {
    smoothstep(0.0, softness.max(0.001), depth)
}

/// Soft weight for a realm border. `bias` moves the border between the two
/// realms, `width` is the blend zone width in blocks, `signed_dist` is the
/// signed distance across the border (positive = realm B side).
pub fn realm_border_weight(signed_dist: f32, bias: f32, width: f32) -> f32 {
    let w = width.max(0.001);
    smoothstep(bias - w * 0.5, bias + w * 0.5, signed_dist)
}

/// Blend a terrain height and a block choice across a realm border so the
/// ground does not step. Returns (height, weight_b).
pub fn realm_border_blend(
    height_a: f32,
    height_b: f32,
    signed_dist: f32,
    bias: f32,
    width: f32,
) -> (f32, f32) {
    let w = realm_border_weight(signed_dist, bias, width);
    // Do not average heights when both sides already agree.
    let height = blend(height_a, height_b, w);
    (height, w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothstep_is_continuous_at_the_ends() {
        assert_eq!(smoothstep(0.0, 1.0, -1.0), 0.0);
        assert_eq!(smoothstep(0.0, 1.0, 0.0), 0.0);
        assert_eq!(smoothstep(0.0, 1.0, 1.0), 1.0);
        assert_eq!(smoothstep(0.0, 1.0, 2.0), 1.0);
        assert!((smoothstep(0.0, 1.0, 0.5) - 0.5).abs() < 1e-6);
        // Monotonic
        let mut last = -1.0;
        for i in 0..=100 {
            let v = smoothstep(0.0, 1.0, i as f32 / 100.0);
            assert!(v >= last);
            last = v;
        }
    }

    #[test]
    fn river_bank_has_no_hard_cut() {
        let half_width = 6.0;
        let bank = 8.0;
        let land = 20.0;
        let water = 10.0;
        // Center is at the river bed.
        assert!((river_bank_height(land, water, 0.0, half_width, bank) - water).abs() < 1e-4);
        // Far outside is land.
        assert!((river_bank_height(land, water, 30.0, half_width, bank) - land).abs() < 1e-4);
        // No sample step is bigger than a small slice of the height range.
        let mut prev = river_bank_height(land, water, 0.0, half_width, bank);
        for i in 1..=400 {
            let d = i as f32 * 0.1;
            let h = river_bank_height(land, water, d, half_width, bank);
            assert!(
                (h - prev).abs() < 0.5,
                "height jumped from {prev} to {h} at distance {d}"
            );
            prev = h;
        }
    }

    #[test]
    fn cave_mouth_fades_in_smoothly() {
        assert_eq!(cave_mouth_weight(-1.0, 4.0), 0.0);
        assert_eq!(cave_mouth_weight(0.0, 4.0), 0.0);
        assert!(cave_mouth_weight(2.0, 4.0) > 0.0);
        assert!(cave_mouth_weight(2.0, 4.0) < 1.0);
        assert_eq!(cave_mouth_weight(4.0, 4.0), 1.0);
        assert_eq!(cave_mouth_weight(50.0, 4.0), 1.0);
    }

    #[test]
    fn realm_border_blends_height_without_a_step() {
        let (h_a, w_a) = realm_border_blend(10.0, 30.0, -100.0, 0.0, 24.0);
        let (h_b, w_b) = realm_border_blend(10.0, 30.0, 100.0, 0.0, 24.0);
        assert!((h_a - 10.0).abs() < 1e-4);
        assert!(w_a < 0.001);
        assert!((h_b - 30.0).abs() < 1e-4);
        assert!(w_b > 0.999);
        // Middle of the border is halfway.
        let (h_mid, w_mid) = realm_border_blend(10.0, 30.0, 0.0, 0.0, 24.0);
        assert!((h_mid - 20.0).abs() < 1e-4);
        assert!((w_mid - 0.5).abs() < 1e-4);
        // Walking across the border gives no jump.
        let mut prev = realm_border_blend(10.0, 30.0, -30.0, 0.0, 24.0).0;
        for i in -300..=300 {
            let d = i as f32 * 0.1;
            let h = realm_border_blend(10.0, 30.0, d, 0.0, 24.0).0;
            assert!((h - prev).abs() < 1.0, "border height jumped at {d}");
            prev = h;
        }
    }

    #[test]
    fn border_bias_moves_the_join() {
        let without = realm_border_weight(0.0, 0.0, 10.0);
        let biased = realm_border_weight(0.0, 5.0, 10.0);
        assert!((without - 0.5).abs() < 1e-6);
        assert!(biased < without);
    }
}
