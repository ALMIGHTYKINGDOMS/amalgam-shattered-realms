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

/// Low memory is on by default on phones with 4 GB of RAM or less. A RAM
/// value of 0 means the device did not report it, so low memory stays off.
pub fn low_memory_default(ram_mb: u32) -> bool {
    ram_mb > 0 && ram_mb <= 4096
}

/// Sound cache limit when Low memory is on (half the normal 24 MiB).
pub const LOW_MEMORY_SOUND_CACHE_BYTES: usize = 12 * 1024 * 1024;

/// Texture cache caps (unique textures, total entries) for Low memory on/off.
/// Low memory halves both.
pub fn texture_cache_caps(low_memory: bool) -> (usize, usize) {
    let unique = crate::ui::graphic::MAX_CACHED_UNIQUE_TEXTURES;
    let entries = crate::ui::graphic::MAX_TEXTURE_CACHE_ENTRIES;
    if low_memory {
        (unique / 2, entries / 2)
    } else {
        (unique, entries)
    }
}

/// Apply the Low memory toggle to the texture cache and the sound cache.
pub fn apply_low_memory_caches(low_memory: bool) {
    crate::ui::graphic::set_low_memory(low_memory);
    crate::audio::soundcache::set_cache_limit_bytes(if low_memory {
        LOW_MEMORY_SOUND_CACHE_BYTES
    } else {
        crate::audio::soundcache::SOUND_CACHE_LIMIT_BYTES
    });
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
        self.apply_phone_graphics();
    }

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
        if self.low_memory {
            view = (view / 2).max(2);
        }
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

/// Watches frame times on the phone. When the average frame time stays slow
/// for a long time (the phone is hot and throttling), it asks for the next
/// lower quality preset. Pure logic so it can be tested on a desktop.
#[derive(Clone, Debug, Default)]
pub struct ThermalGuard {
    ema: f32,
    slow_secs: f32,
    cooldown: f32,
    samples: u32,
}

impl ThermalGuard {
    /// A frame time above this (seconds) is treated as slow (under about 18 fps).
    pub const SLOW_FRAME_SECS: f32 = 0.055;
    /// Time (seconds) that frames must stay slow before the quality drops.
    pub const SLOW_HOLD_SECS: f32 = 20.0;
    /// Time (seconds) after a drop before another drop is allowed.
    pub const COOLDOWN_SECS: f32 = 60.0;
    /// Frame times longer than this are load hits and ignored.
    pub const MAX_SAMPLE_SECS: f32 = 0.5;

    /// Feed one frame time. Returns the lower quality level when the phone
    /// has been slow for a while and the level can go down.
    pub fn frame(&mut self, dt: f32, current: QualityLevel) -> Option<QualityLevel> {
        if !dt.is_finite() || dt <= 0.0 || dt > Self::MAX_SAMPLE_SECS {
            return None;
        }
        self.samples += 1;
        if self.cooldown > 0.0 {
            self.cooldown = (self.cooldown - dt).max(0.0);
            return None;
        }
        if self.samples < 30 {
            return None;
        }
        // Smooth the frame time so one hitch does not count.
        self.ema = if self.ema <= 0.0 {
            dt
        } else {
            self.ema * 0.95 + dt * 0.05
        };
        if self.ema > Self::SLOW_FRAME_SECS {
            self.slow_secs += dt;
        } else {
            self.slow_secs = (self.slow_secs - dt * 2.0).max(0.0);
        }
        if self.slow_secs >= Self::SLOW_HOLD_SECS {
            self.slow_secs = 0.0;
            self.cooldown = Self::COOLDOWN_SECS;
            self.ema = 0.0;
            return match current {
                QualityLevel::High => Some(QualityLevel::Medium),
                QualityLevel::Medium => Some(QualityLevel::Low),
                QualityLevel::Low => None,
            };
        }
        None
    }
}


use std::sync::atomic::{AtomicU32, Ordering};

/// Display refresh rate in Hz as last read from the window monitor.
/// Zero means it has not been read yet; the frame cap then stays at 60.
static DISPLAY_HZ: AtomicU32 = AtomicU32::new(0);

pub fn set_display_hz(hz: Option<u32>) {
    let hz = hz.unwrap_or(0).min(240);
    DISPLAY_HZ.store(hz, Ordering::Relaxed);
}

pub fn display_hz() -> Option<u32> {
    let hz = DISPLAY_HZ.load(Ordering::Relaxed);
    (hz > 0).then_some(hz)
}

/// Highest frame cap worth offering on a phone of this quality level.
pub fn phone_peak_fps(level: QualityLevel) -> u32 {
    match level {
        QualityLevel::Low => 60,
        QualityLevel::Medium => 90,
        QualityLevel::High => 120,
    }
}

/// Clamp a wanted frame cap to the display refresh rate, in whole steps of 30.
/// A screen that cannot show 120 fps never gets a 120 cap. If the display
/// rate is not known, 60 is used so the game stays safe.
pub fn clamp_frame_cap_to_display(cap: u32, display_hz: Option<u32>) -> u32 {
    let hz = display_hz.unwrap_or(60).clamp(1, 240);
    let ceiling = cap.min(hz).min(120);
    if ceiling >= 120 { 120 } else if ceiling >= 90 { 90 } else if ceiling >= 60 { 60 } else { 30 }
}

/// First-run frame cap for a phone: pick from the device quality tier, then
/// clamp to the display refresh rate.
pub fn pick_frame_cap(level: QualityLevel, display_hz: Option<u32>) -> u32 {
    clamp_frame_cap_to_display(phone_peak_fps(level), display_hz)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thermal_guard_lowers_quality_after_long_slow_frames() {
        let mut g = ThermalGuard::default();
        // Fast frames for a second: no change.
        for _ in 0..60 {
            assert_eq!(g.frame(1.0 / 60.0, QualityLevel::High), None);
        }
        // 25 seconds of 60 ms frames (about 16 fps): High drops to Medium once.
        let mut dropped = None;
        for _ in 0..450 {
            if let Some(q) = g.frame(0.06, QualityLevel::High) {
                dropped = Some(q);
                break;
            }
        }
        assert_eq!(dropped, Some(QualityLevel::Medium));
        // Cooldown: a slow frame right after the drop does nothing.
        assert_eq!(g.frame(0.06, QualityLevel::Medium), None);
        // Low cannot go lower.
        let mut low_guard = ThermalGuard::default();
        let mut low_drop = None;
        for _ in 0..600 {
            if let Some(q) = low_guard.frame(0.06, QualityLevel::Low) {
                low_drop = Some(q);
            }
        }
        assert_eq!(low_drop, None);
    }

    #[test]
    fn thermal_guard_ignores_short_hitches_and_fast_frames() {
        let mut g = ThermalGuard::default();
        for _ in 0..50 {
            assert_eq!(g.frame(0.25, QualityLevel::High), None);
            assert_eq!(g.frame(0.0, QualityLevel::High), None);
            assert_eq!(g.frame(1.0 / 60.0, QualityLevel::High), None);
        }
        for _ in 0..600 {
            assert_eq!(g.frame(1.0 / 60.0, QualityLevel::High), None);
        }
    }

    #[test]
    fn battery_saver_lowers_render_scale() {
        let mut g = GraphicsSettings::default();
        g.apply_quality_preset(QualityLevel::High);
        let scale_before = g.render_mode.upscale_mode.factor;
        g.battery_saver = true;
        g.rebuild_phone_render_mode();
        assert!(g.render_mode.upscale_mode.factor <= 0.6);
        assert!(g.render_mode.upscale_mode.factor < scale_before);
        assert!(matches!(crate::settings::get_fps(g.effective_fps()), 1..=30));
    }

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


#[cfg(test)]
mod s10_tests {
    use super::*;

    #[test]
    fn first_run_frame_cap_by_tier_and_display() {
        assert_eq!(pick_frame_cap(QualityLevel::Low, Some(120)), 60);
        assert_eq!(pick_frame_cap(QualityLevel::Medium, Some(120)), 90);
        assert_eq!(pick_frame_cap(QualityLevel::High, Some(120)), 120);
        // A 60 Hz screen never gets a 120 cap, even on a high tier phone.
        assert_eq!(pick_frame_cap(QualityLevel::High, Some(60)), 60);
        assert_eq!(pick_frame_cap(QualityLevel::Medium, Some(60)), 60);
        // 90 Hz screen clamps a 120 cap to 90.
        assert_eq!(pick_frame_cap(QualityLevel::High, Some(90)), 90);
        // Unknown display rate falls back to the safe 60 cap.
        assert_eq!(pick_frame_cap(QualityLevel::High, None), 60);
        assert_eq!(clamp_frame_cap_to_display(120, Some(48)), 30);
        assert_eq!(clamp_frame_cap_to_display(120, Some(59)), 30);
        assert_eq!(clamp_frame_cap_to_display(120, Some(75)), 60);
        // Battery saver still drops to 30 at runtime.
        let mut g = GraphicsSettings::default();
        g.max_fps = Fps::Max(120);
        g.battery_saver = true;
        assert_eq!(g.effective_fps(), Fps::Max(30));
    }

    #[test]
    fn display_hz_setting_roundtrips() {
        set_display_hz(Some(90));
        assert_eq!(display_hz(), Some(90));
        set_display_hz(None);
        assert_eq!(display_hz(), None);
        set_display_hz(Some(120));
        set_display_hz(None);
    }
}

#[cfg(test)]
mod s11_tests {
    use super::*;

    #[test]
    fn low_memory_default_follows_ram() {
        assert!(low_memory_default(2048));
        assert!(low_memory_default(3072));
        assert!(low_memory_default(4096));
        assert!(!low_memory_default(4097));
        assert!(!low_memory_default(8192));
        assert!(!low_memory_default(12288));
        // Unknown RAM (0) stays off rather than guessing.
        assert!(!low_memory_default(0));
    }

    #[test]
    fn low_memory_toggle_halves_view_and_caches() {
        let mut g = GraphicsSettings::default();
        g.quality_level = QualityLevel::Medium;
        g.low_memory = false;
        g.apply_phone_graphics();
        let normal_view = g.terrain_view_distance;
        assert_eq!(normal_view, 9);
        g.low_memory = true;
        g.apply_phone_graphics();
        assert_eq!(g.terrain_view_distance, 4);
        assert_eq!(g.entity_view_distance, 4);
        assert_eq!(g.terrain_view_distance, normal_view / 2);
        // High: 12 -> 6, Low: 6 -> 3.
        g.quality_level = QualityLevel::High;
        g.apply_phone_graphics();
        assert_eq!(g.terrain_view_distance, 6);
        g.quality_level = QualityLevel::Low;
        g.apply_phone_graphics();
        assert_eq!(g.terrain_view_distance, 3);
        // Turning Low memory off restores the full view distance.
        g.quality_level = QualityLevel::Medium;
        g.low_memory = false;
        g.apply_phone_graphics();
        assert_eq!(g.terrain_view_distance, 9);
        // Battery saver and Low memory together stay safe.
        g.battery_saver = true;
        g.quality_level = QualityLevel::High;
        g.low_memory = true;
        g.apply_phone_graphics();
        assert!((2..=6).contains(&g.terrain_view_distance));
        // Texture cache and sound cache are halved.
        assert_eq!(texture_cache_caps(true), (24, 1024));
        assert_eq!(texture_cache_caps(false), (48, 2048));
        assert_eq!(texture_cache_caps(true).0 * 2, texture_cache_caps(false).0);
        assert_eq!(texture_cache_caps(true).1 * 2, texture_cache_caps(false).1);
        assert_eq!(
            LOW_MEMORY_SOUND_CACHE_BYTES * 2,
            crate::audio::soundcache::SOUND_CACHE_LIMIT_BYTES
        );
        // Applying the toggle changes the live caches and restores them.
        apply_low_memory_caches(true);
        assert!(crate::ui::graphic::low_memory());
        assert_eq!(
            crate::audio::soundcache::cache_stats().limit_bytes,
            LOW_MEMORY_SOUND_CACHE_BYTES
        );
        apply_low_memory_caches(false);
        assert!(!crate::ui::graphic::low_memory());
        assert_eq!(
            crate::audio::soundcache::cache_stats().limit_bytes,
            crate::audio::soundcache::SOUND_CACHE_LIMIT_BYTES
        );
    }
}
