//! Improved lighting maths: soft directional sun, sky ambient, ambient
//! occlusion and soft shadow edges. The renderer can use these values to set
//! its light uniforms; the functions are pure so they are tested headless.

use vek::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightingQuality {
    /// Sun brightness.
    pub sun_intensity: f32,
    /// Sky ambient brightness.
    pub sky_intensity: f32,
    /// Minimum ambient so shadows never go pure black.
    pub ambient_floor: f32,
    /// 0 = hard shadow, 1 = fully soft edge.
    pub shadow_softness: f32,
    /// Strength of ambient occlusion in crevices, 0..1.
    pub ao_strength: f32,
    /// How much the sun warms/cools with its height, 0..1.
    pub warm_sun: f32,
}

impl Default for LightingQuality {
    fn default() -> Self {
        Self {
            sun_intensity: 1.15,
            sky_intensity: 0.55,
            ambient_floor: 0.06,
            shadow_softness: 0.75,
            ao_strength: 0.6,
            warm_sun: 0.4,
        }
    }
}

impl LightingQuality {
    /// Low preset for integrated graphics: cheaper, softer, still readable.
    pub fn low() -> Self {
        Self {
            sun_intensity: 1.05,
            sky_intensity: 0.5,
            ambient_floor: 0.08,
            shadow_softness: 0.5,
            ao_strength: 0.35,
            warm_sun: 0.25,
        }
    }

    pub fn high() -> Self {
        Self {
            sun_intensity: 1.2,
            sky_intensity: 0.6,
            ambient_floor: 0.05,
            shadow_softness: 0.85,
            ao_strength: 0.75,
            warm_sun: 0.55,
        }
    }

    /// Warm the sun colour when it is low in the sky (sunset and sunrise).
    pub fn sun_color(&self, sun_height: f32) -> Vec3<f32> {
        let t = 1.0 - sun_height.clamp(0.0, 1.0);
        let warmth = (t * t * self.warm_sun).clamp(0.0, 1.0);
        Vec3::new(1.0, 1.0 - 0.35 * warmth, 1.0 - 0.7 * warmth) * self.sun_intensity
    }
}

/// Soft shadow factor for a tap at `depth`. `depth` is how far the shading
/// point is from the shadow map depth (positive = in shadow). With softness 0
/// this is a hard step; higher values give a gradual edge.
pub fn shadow_factor(depth: f32, softness: f32) -> f32 {
    let s = softness.max(0.0001) * 0.05;
    let t = ((depth + s) / (2.0 * s)).clamp(0.0, 1.0);
    // 1 = lit, 0 = fully shadowed.
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// One lit surface sample.
pub fn shade(
    normal: Vec3<f32>,
    sun_dir: Vec3<f32>,
    sun_color: Vec3<f32>,
    sky_color: Vec3<f32>,
    ao: f32,
    shadow_depth: f32,
    quality: LightingQuality,
) -> Vec3<f32> {
    let n = normal.normalized();
    let sun = sun_dir.normalized();
    let ndl = n.dot(sun).max(0.0);
    let shadow = shadow_factor(shadow_depth, quality.shadow_softness);
    // Wrap the diffuse term a little for soft skin and foliage so the terminator
    // is not harsh.
    let wrap = ((n.dot(sun) + 0.15) / 1.15).clamp(0.0, 1.0);
    let diffuse = (ndl * shadow).max(0.0);
    // Sky light comes from above; ambient occlusion reduces it in folds.
    let sky = (0.5 + 0.5 * n.y) * quality.sky_intensity;
    let ao = ao.clamp(0.0, 1.0);
    let ao_term = 1.0 - (1.0 - ao) * quality.ao_strength;
    let ambient = (sky * ao_term).max(quality.ambient_floor) * ao_term;
    sun_color * (diffuse + wrap * 0.15 * shadow) + sky_color * ambient
}

/// Apply a simple screen-space style ambient occlusion estimate from the
/// local height difference. Higher `neighbour_avg` above `center` means the
/// point sits in a pit, so it gets darker.
pub fn ao_from_heights(center: f32, neighbour_avg: f32, radius: f32) -> f32 {
    let diff = neighbour_avg - center;
    let r = radius.max(0.01);
    (1.0 - (diff / r).clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sunlit_surface_is_brighter_than_shadowed() {
        let q = LightingQuality::default();
        let sun = Vec3::new(0.5, 0.8, 0.3);
        let sun_col = Vec3::new(1.0, 0.95, 0.85);
        let sky = Vec3::new(0.5, 0.65, 0.9);
        let lit = shade(Vec3::new(0.0, 1.0, 0.0), sun, sun_col, sky, 1.0, -1.0, q);
        let shadowed = shade(Vec3::new(0.0, 1.0, 0.0), sun, sun_col, sky, 1.0, 1.0, q);
        assert!(lit.magnitude() > shadowed.magnitude());
        // Shadow is dark but not pure black because of ambient.
        assert!(shadowed.magnitude() > 0.01);
    }

    #[test]
    fn occlusion_darkens_crevices() {
        let q = LightingQuality::default();
        let normal = Vec3::new(0.0, 1.0, 0.0);
        let sun = Vec3::new(0.0, 1.0, 0.0);
        let a = shade(normal, sun, Vec3::one(), Vec3::one(), 1.0, 1.0, q);
        let b = shade(normal, sun, Vec3::one(), Vec3::one(), 0.2, 1.0, q);
        assert!(b.magnitude() < a.magnitude());
    }

    #[test]
    fn soft_shadow_has_a_smooth_edge() {
        assert_eq!(shadow_factor(-1.0, 0.5), 1.0);
        assert_eq!(shadow_factor(1.0, 0.5), 0.0);
        let mid = shadow_factor(0.0, 0.5);
        assert!((mid - 0.5).abs() < 1e-3);
        let mut prev = shadow_factor(-0.2, 0.9);
        for i in 0..=40 {
            let d = -0.2 + i as f32 * 0.01;
            let v = shadow_factor(d, 0.9);
            assert!(v <= prev + 1e-6);
            prev = v;
        }
    }

    #[test]
    fn low_sun_is_warmer() {
        let q = LightingQuality::default();
        let high = q.sun_color(1.0);
        let low = q.sun_color(0.05);
        // Low sun has less blue relative to red.
        assert!(low.z / low.x < high.z / high.x);
    }

    #[test]
    fn ao_from_heights_darkens_pits() {
        let flat = ao_from_heights(5.0, 5.0, 2.0);
        let pit = ao_from_heights(3.0, 5.0, 2.0);
        assert_eq!(flat, 1.0);
        assert!(pit < flat);
        assert_eq!(ao_from_heights(0.0, 10.0, 2.0), 0.0);
    }
}
