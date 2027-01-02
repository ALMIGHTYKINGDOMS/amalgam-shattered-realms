//! Phone quality presets and the first-start device pick.
//!
//! On first start the game picks Low, Medium or High from RAM, CPU cores and
//! GPU name, saves it, and applies it to view distance, shadows, water,
//! effects, render resolution scale and frame cap. Manual settings in the
//! Phone tab override the preset where the player wants.

use crate::{
    render::{
        AaMode, BloomConfig, BloomFactor, BloomMode, CloudMode, FluidMode, LightingMode,
        ReflectionMode, RenderMode, ShadowMapMode, ShadowMode, UpscaleMode,
    },
    settings::{Fps, GraphicsSettings},
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

/// Saved quality level.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum QualityLevel {
    Low,
    #[default]
    Medium,
    High,
}

impl QualityLevel {
    pub fn all() -> [QualityLevel; 3] {
        [QualityLevel::Low, QualityLevel::Medium, QualityLevel::High]
    }
    pub fn label(self) -> &'static str {
        match self {
            QualityLevel::Low => "Low",
            QualityLevel::Medium => "Medium",
            QualityLevel::High => "High",
        }
    }
}

/// Thread cap for each quality preset. A 4 GB phone gets Low and at most 2
/// worker threads instead of one per core.
pub fn thread_cap_for_level(level: QualityLevel) -> usize {
    match level {
        QualityLevel::Low => 2,
        QualityLevel::Medium => 3,
        QualityLevel::High => 4,
    }
}

/// Preset thread cap, limited by the real core count.
pub fn capped_threads(level: QualityLevel, cores: usize) -> usize {
    thread_cap_for_level(level).min(cores.max(1))
}

static CURRENT_THREAD_CAP: AtomicUsize = AtomicUsize::new(0);

/// Store the cap chosen by the current quality preset. `0` means unset.
pub fn set_thread_cap(level: QualityLevel, cores: usize) {
    let cap = capped_threads(level, cores);
    CURRENT_THREAD_CAP.store(cap, AtomicOrdering::Relaxed);
    common_state::set_global_thread_cap(Some(cap));
}

/// Current thread cap from the active quality preset, or `None` on desktop
/// when no phone preset has been applied.
pub fn current_thread_cap() -> Option<usize> {
    match CURRENT_THREAD_CAP.load(AtomicOrdering::Relaxed) {
        0 => common_state::global_thread_cap(),
        n => Some(n),
    }
}

/// Choose a quality level from the phone profile.
///
/// - Low: 4 GB RAM or less, 4 cores or less, or an older GPU family
///   (Adreno 5xx/6xx, Mali-T / Mali-4xx / Mali-G5x, PowerVR).
/// - High: 8 GB RAM or more, 8 cores or more, and not an older GPU.
/// - Medium: everything else.
pub fn pick_quality(ram_mb: u32, cores: u32, gpu: &str) -> QualityLevel {
    let gpu_l = gpu.to_ascii_lowercase();
    // Old or weak GPUs always get Low. Match specific Mali parts so newer
    // mid-range parts such as Mali-G57 are not caught by a broad prefix.
    let old_gpu = [
        "adreno 5",
        "adreno 6",
        "mali-4",
        "mali-t",
        "mali-3",
        "mali-g31",
        "mali-g51",
        "powervr",
        "sgx",
    ]
    .iter()
    .any(|p| gpu_l.contains(p));
    // High tier needs a recent flagship-class GPU as well as 8 GB and 8 cores;
    // a mid-range GPU such as Mali-G57 stays on Medium.
    let high_gpu = [
        "adreno 7",
        "adreno 8",
        "adreno 9",
        "xclipse",
        "immortalis",
        "mali-g7",
        "mali-g620",
    ]
    .iter()
    .any(|p| gpu_l.contains(p));
    if ram_mb <= 4096 || cores <= 4 || old_gpu {
        QualityLevel::Low
    } else if ram_mb >= 8192 && cores >= 8 && high_gpu {
        QualityLevel::High
    } else {
        QualityLevel::Medium
    }
}

impl GraphicsSettings {
    /// Apply a quality level: view distance, shadows, water, effects, render
    /// resolution scale and frame cap. Manual overrides already saved are kept
    /// where they still make sense (render scale is reset to the preset).
    pub fn apply_quality_preset(&mut self, level: QualityLevel) {
        self.quality_level = level;
        self.max_fps = match level {
            QualityLevel::Low => Fps::Max(30),
            QualityLevel::Medium | QualityLevel::High => Fps::Max(60),
        };
        self.render_scale = match level {
            QualityLevel::Low => 55.0,
            QualityLevel::Medium => 75.0,
            QualityLevel::High => 100.0,
        };
        self.shadows_enabled = level != QualityLevel::Low;
        self.texture_quality = match level {
            QualityLevel::Low => crate::render::TextureQuality::Low,
            QualityLevel::Medium => crate::render::TextureQuality::Half,
            QualityLevel::High => crate::render::TextureQuality::Full,
        };
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        set_thread_cap(level, cores);
        self.apply_phone_graphics();
    }

    /// Thread cap of the current quality preset (before the core-count limit).
    pub fn thread_cap(&self) -> usize { thread_cap_for_level(self.quality_level) }

    /// Rebuild the render mode and view distance from the quality level plus
    /// the manual overrides (resolution scale, shadows off, battery saver).
    pub fn apply_phone_graphics(&mut self) {
        let q = self.quality_level;
        let (view, lod_distance, sprite, figure, lod_detail, particles) = match q {
            QualityLevel::Low => (6u32, 75u32, 80u32, 120u32, 120u32, 0.25f32),
            QualityLevel::Medium => (9, 150, 150, 220, 200, 0.5),
            QualityLevel::High => (12, 260, 250, 320, 300, 0.75),
        };
        let mut view = view;
        if self.battery_saver {
            view = view.min(6);
        }
        self.terrain_view_distance = view;
        self.entity_view_distance = view;
        self.lod_distance = lod_distance;
        self.sprite_render_distance = sprite;
        self.figure_lod_render_distance = figure;
        self.lod_detail = lod_detail;
        self.particles_chance = particles;
        self.particles_enabled = q != QualityLevel::Low || !self.battery_saver;
        self.rebuild_phone_render_mode();
    }

    /// Rebuild only the render mode (shadows, water, reflections, clouds,
    /// bloom, effects and render resolution scale) from the quality level and
    /// the manual overrides. View distance and LOD settings are left alone.
    pub fn rebuild_phone_render_mode(&mut self) {
        let q = self.quality_level;
        let mut scale = (self.render_scale.clamp(50.0, 100.0)) / 100.0;
        if self.battery_saver {
            scale = scale.min(0.6);
        }
        let shadows_on = self.shadows_enabled && q != QualityLevel::Low;
        let shadow = if shadows_on {
            ShadowMode::Map(ShadowMapMode {
                resolution: match q {
                    QualityLevel::Low => 0.25,
                    QualityLevel::Medium => 0.5,
                    QualityLevel::High => 0.75,
                },
            })
        } else {
            ShadowMode::None
        };
        let base = &self.render_mode;
        let render_mode = RenderMode {
            aa: AaMode::FxUpscale,
            cloud: match q {
                QualityLevel::Low => CloudMode::Flat,
                QualityLevel::Medium => CloudMode::Low,
                QualityLevel::High => CloudMode::Medium,
            },
            reflection: match q {
                QualityLevel::Low => ReflectionMode::Low,
                QualityLevel::Medium => ReflectionMode::Medium,
                QualityLevel::High => ReflectionMode::High,
            },
            fluid: match q {
                QualityLevel::Low => FluidMode::Low,
                QualityLevel::Medium | QualityLevel::High => FluidMode::Medium,
            },
            lighting: match q {
                QualityLevel::Low => LightingMode::Lambertian,
                QualityLevel::Medium | QualityLevel::High => LightingMode::BlinnPhong,
            },
            shadow,
            rain_occlusion: ShadowMapMode { resolution: 0.25 },
            bloom: match q {
                QualityLevel::Low | QualityLevel::Medium => BloomMode::Off,
                QualityLevel::High => BloomMode::On(BloomConfig {
                    factor: BloomFactor::Low,
                    uniform_blur: false,
                }),
            },
            point_glow: match q {
                QualityLevel::Low => 0.0,
                _ => 0.2,
            },
            upscale_mode: UpscaleMode { factor: scale },
            ..base.clone()
        };
        self.render_mode = render_mode;
    }

    /// Frame cap in force, including battery saver (caps at 30 fps).
    pub fn effective_fps(&self) -> Fps {
        if self.battery_saver {
            match self.max_fps {
                Fps::Max(x) => Fps::Max(x.min(30)),
                Fps::Unlimited => Fps::Max(30),
            }
        } else {
            self.max_fps
        }
    }

    /// Rough memory budget in MB for this graphics setup on a screen of
    /// `width` x `height` physical pixels. Used to compare profiles; it is an
    /// estimate, not a measurement.
    pub fn memory_budget_mb(&self, width: u32, height: u32) -> u32 {
        let r = self.terrain_view_distance as f32;
        let chunks = (2.0 * r + 1.0) * (2.0 * r + 1.0);
        let terrain_mb = chunks * 0.45;
        let shadow_mb = match self.render_mode.shadow {
            ShadowMode::Map(m) => 96.0 * m.resolution * m.resolution,
            _ => 0.0,
        };
        let scale = self
            .render_mode
            .upscale_mode
            .factor
            .clamp(0.25, 2.0);
        let rt_mb = width as f32 * height as f32 * scale * scale * 48.0 / (1024.0 * 1024.0);
        let base_mb = 140.0 + self.lod_detail as f32 * 0.08;
        (base_mb + terrain_mb + shadow_mb + rt_mb).round() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_quality_from_phone_profile() {
        assert_eq!(pick_quality(3072, 4, "Adreno 610"), QualityLevel::Low);
        assert_eq!(pick_quality(3072, 8, "Adreno 730"), QualityLevel::Low);
        assert_eq!(pick_quality(4096, 8, "Mali-G77"), QualityLevel::Low);
        assert_eq!(pick_quality(6144, 8, "Adreno 730"), QualityLevel::Medium);
        assert_eq!(pick_quality(8192, 6, "Adreno 730"), QualityLevel::Medium);
        assert_eq!(pick_quality(8192, 8, "Mali-G57"), QualityLevel::Medium);
        assert_eq!(pick_quality(8192, 8, "Adreno 740"), QualityLevel::High);
        assert_eq!(pick_quality(12288, 8, "Adreno 830"), QualityLevel::High);
    }

    #[test]
    fn three_gb_phone_gets_low_profile() {
        let mut g = GraphicsSettings::default();
        g.quality_chosen = false;
        let q = pick_quality(3072, 4, "Adreno 610");
        assert_eq!(q, QualityLevel::Low);
        g.apply_quality_preset(q);
        assert_eq!(g.terrain_view_distance, 6);
        assert!(matches!(g.render_mode.shadow, ShadowMode::None));
        assert_eq!(g.render_mode.fluid, FluidMode::Low);
        assert!(g.render_mode.upscale_mode.factor <= 0.55 + 0.001);
        assert!(matches!(g.effective_fps(), Fps::Max(30)));
        assert_eq!(g.quality_level, QualityLevel::Low);
        // A 4 GB phone gets Low texture quality by default (ETC2 at 1/4 size).
        assert_eq!(g.texture_quality, crate::render::TextureQuality::Low);
        // Validation keeps the saved preset.
        let mut report = common::engine::settings_validate::ValidationReport::default();
        g.validate(&mut report);
        assert_eq!(g.quality_level, QualityLevel::Low);
        assert_eq!(g.terrain_view_distance, 6);
    }

    #[test]
    fn low_budget_is_lower_than_high() {
        let mut low = GraphicsSettings::default();
        low.apply_quality_preset(QualityLevel::Low);
        let mut medium = GraphicsSettings::default();
        medium.apply_quality_preset(QualityLevel::Medium);
        let mut high = GraphicsSettings::default();
        high.apply_quality_preset(QualityLevel::High);
        assert_eq!(
            medium.texture_quality,
            crate::render::TextureQuality::Half
        );
        assert_eq!(high.texture_quality, crate::render::TextureQuality::Full);
        for &(w, h) in &[(720u32, 1560u32), (1080, 2400), (1440, 3200)] {
            let l = low.memory_budget_mb(w, h);
            let m = medium.memory_budget_mb(w, h);
            let hi = high.memory_budget_mb(w, h);
            assert!(l < m && m < hi, "budget at {w}x{h}: low {l} medium {m} high {hi}");
            assert!(
                l * 100 <= hi * 70,
                "low should be much lower than high at {w}x{h}: {l} vs {hi}"
            );
        }
    }

    #[test]
    fn presets_set_thread_cap_and_frame_cap() {
        for (level, threads, fps) in [
            (QualityLevel::Low, 2usize, 30u32),
            (QualityLevel::Medium, 3, 60),
            (QualityLevel::High, 4, 60),
        ] {
            assert_eq!(thread_cap_for_level(level), threads);
            let mut g = GraphicsSettings::default();
            g.apply_quality_preset(level);
            assert_eq!(g.thread_cap(), threads);
            assert!(matches!(g.effective_fps(), Fps::Max(n) if n == fps));
        }
        // 4 GB phone with 8 cores: Low preset caps threads at 2 and frames at 30.
        assert_eq!(pick_quality(4096, 8, "Adreno 619"), QualityLevel::Low);
        assert_eq!(capped_threads(QualityLevel::Low, 8), 2);
        assert_eq!(capped_threads(QualityLevel::Low, 1), 1);
    }

    #[test]
    fn battery_saver_caps_fps_and_scale() {
        let mut g = GraphicsSettings::default();
        g.apply_quality_preset(QualityLevel::High);
        g.max_fps = Fps::Unlimited;
        g.battery_saver = true;
        g.apply_phone_graphics();
        assert!(matches!(g.effective_fps(), Fps::Max(30)));
        assert!(g.render_mode.upscale_mode.factor <= 0.6 + 0.001);
        assert!(g.terrain_view_distance <= 6);
        g.battery_saver = false;
        assert!(matches!(g.effective_fps(), Fps::Unlimited));
    }
}
