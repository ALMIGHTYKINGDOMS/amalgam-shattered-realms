use crate::{
    render::RenderMode,
    window::{FullScreenSettings, WindowSettings},
};
use common::ViewDistances;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Copy, Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub enum Fps {
    Max(u32),
    Unlimited,
}

pub fn get_fps(max_fps: Fps) -> u32 {
    match max_fps {
        Fps::Max(x) => x,
        Fps::Unlimited => u32::MAX,
    }
}

impl fmt::Display for Fps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Fps::Max(x) => write!(f, "{}", x),
            Fps::Unlimited => write!(f, "Unlimited"),
        }
    }
}

/// Overall visual look. `Classic` keeps the original renderer settings,
/// `Realistic` switches to the physically based (Ashikhmin) lighting model and
/// enables the realistic PBR texture pack assets.
#[derive(Copy, Clone, Serialize, Deserialize, Debug, PartialEq, Eq, Default)]
pub enum LookMode {
    #[default]
    Classic,
    Realistic,
}

/// `GraphicsSettings` contains settings related to framerate and in-game
/// visuals.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphicsSettings {
    pub terrain_view_distance: u32,
    pub entity_view_distance: u32,
    pub lod_distance: u32,
    pub sprite_render_distance: u32,
    pub particles_enabled: bool,
    pub particles_chance: f32,
    pub weapon_trails_enabled: bool,
    pub figure_lod_render_distance: u32,
    pub max_fps: Fps,
    pub max_background_fps: Fps,
    pub fov: u16,
    pub gamma: f32,
    pub exposure: f32,
    pub ambiance: f32,
    pub render_mode: RenderMode,
    pub window: WindowSettings,
    pub fullscreen: FullScreenSettings,
    pub lod_detail: u32,
    pub look_mode: LookMode,
    /// Draw the modelled tree cards for species that have a model. When off,
    /// the old block trees are used.
    pub tree_models_enabled: bool,
    // Phone quality (Android). Picked from the device on first start.
    pub quality_level: crate::quality::QualityLevel,
    /// True once a quality level has been picked or chosen by the player.
    pub quality_chosen: bool,
    /// Render resolution scale in percent (50..100).
    pub render_scale: f32,
    /// Shadows on/off override.
    pub shadows_enabled: bool,
    /// Battery saver: caps frame rate at 30 and lowers scale and view distance.
    pub battery_saver: bool,
    /// Phone texture quality: Full (ETC2 at full size), Half or Low (scaled
    /// down). Low is picked on a 4 GB phone by the Low quality preset. The
    /// desktop build always keeps the lossless path.
    pub texture_quality: crate::render::TextureQuality,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            // Longer default view distance: the engine now streams chunks
            // ahead of the camera and culls hidden chunks, so the same cost
            // draws further.
            terrain_view_distance: 12,
            entity_view_distance: client::MAX_SELECTABLE_VIEW_DISTANCE,
            lod_distance: 260,
            sprite_render_distance: 100,
            particles_enabled: true,
            particles_chance: 1.0,
            weapon_trails_enabled: true,
            figure_lod_render_distance: 300,
            max_fps: Fps::Max(60),
            max_background_fps: Fps::Max(30),
            fov: 70,
            gamma: 1.0,
            exposure: 1.0,
            ambiance: 0.5,
            render_mode: RenderMode::default(),
            window: WindowSettings::default(),
            fullscreen: FullScreenSettings::default(),
            lod_detail: 300,
            look_mode: LookMode::Classic,
            tree_models_enabled: true,
            quality_level: crate::quality::QualityLevel::Medium,
            quality_chosen: false,
            render_scale: 75.0,
            shadows_enabled: true,
            battery_saver: false,
            texture_quality: crate::render::TextureQuality::Full,
        }
    }
}

impl GraphicsSettings {
    pub fn into_minimal(self) -> Self {
        use crate::render::*;
        Self {
            terrain_view_distance: 4,
            entity_view_distance: 4,
            lod_distance: 0,
            sprite_render_distance: 80,
            figure_lod_render_distance: 100,
            lod_detail: 80,
            particles_chance: 0.1,
            render_mode: RenderMode {
                aa: AaMode::FxUpscale,
                cloud: CloudMode::Flat,
                reflection: ReflectionMode::Low,
                fluid: FluidMode::Low,
                lighting: LightingMode::Lambertian,
                shadow: ShadowMode::None,
                rain_occlusion: ShadowMapMode { resolution: 0.25 },
                bloom: BloomMode::Off,
                point_glow: 0.0,
                upscale_mode: UpscaleMode { factor: 0.35 },
                ..self.render_mode
            },
            texture_quality: crate::render::TextureQuality::Low,
            ..self
        }
    }

    pub fn into_low(self) -> Self {
        use crate::render::*;
        Self {
            terrain_view_distance: 7,
            entity_view_distance: 7,
            lod_distance: 75,
            sprite_render_distance: 125,
            figure_lod_render_distance: 200,
            lod_detail: 180,
            particles_chance: 0.25,
            render_mode: RenderMode {
                aa: AaMode::FxUpscale,
                cloud: CloudMode::Low,
                reflection: ReflectionMode::Medium,
                fluid: FluidMode::Low,
                lighting: LightingMode::Lambertian,
                shadow: ShadowMode::Cheap,
                rain_occlusion: ShadowMapMode { resolution: 0.25 },
                bloom: BloomMode::Off,
                point_glow: 0.2,
                upscale_mode: UpscaleMode { factor: 0.65 },
                ..self.render_mode
            },
            texture_quality: crate::render::TextureQuality::Half,
            ..self
        }
    }

    /// Preset for a CPU with integrated graphics (such as a Ryzen 7 5700G).
    /// It keeps a longer view distance than `into_low`, uses cheap soft
    /// shadows and lets the LOD system carry the far chunks.
    pub fn into_integrated(self) -> Self {
        use crate::render::*;
        Self {
            terrain_view_distance: 12,
            entity_view_distance: 12,
            lod_distance: 260,
            sprite_render_distance: 150,
            figure_lod_render_distance: 220,
            lod_detail: 200,
            particles_chance: 0.35,
            render_mode: RenderMode {
                aa: AaMode::FxUpscale,
                cloud: CloudMode::Low,
                reflection: ReflectionMode::Low,
                fluid: FluidMode::Low,
                lighting: LightingMode::BlinnPhong,
                shadow: ShadowMode::Map(ShadowMapMode { resolution: 0.75 }),
                rain_occlusion: ShadowMapMode { resolution: 0.25 },
                bloom: BloomMode::Off,
                point_glow: 0.2,
                upscale_mode: UpscaleMode { factor: 0.75 },
                ..self.render_mode
            },
            ..self
        }
    }

    pub fn into_medium(self) -> Self {
        use crate::render::*;
        Self {
            terrain_view_distance: 10,
            entity_view_distance: 10,
            lod_distance: 150,
            sprite_render_distance: 250,
            figure_lod_render_distance: 350,
            lod_detail: 250,
            particles_chance: 0.5,
            render_mode: RenderMode {
                aa: AaMode::Fxaa,
                cloud: CloudMode::Medium,
                reflection: ReflectionMode::High,
                fluid: FluidMode::Medium,
                lighting: LightingMode::BlinnPhong,
                shadow: ShadowMode::Map(ShadowMapMode { resolution: 0.75 }),
                rain_occlusion: ShadowMapMode { resolution: 0.25 },
                bloom: BloomMode::On(BloomConfig {
                    factor: BloomFactor::Medium,
                    uniform_blur: false,
                }),
                point_glow: 0.2,
                upscale_mode: UpscaleMode { factor: 0.85 },
                ..self.render_mode
            },
            ..self
        }
    }

    pub fn into_high(self) -> Self {
        use crate::render::*;
        Self {
            terrain_view_distance: 16,
            entity_view_distance: 16,
            lod_distance: 200,
            sprite_render_distance: 350,
            figure_lod_render_distance: 450,
            lod_detail: 325,
            particles_chance: 0.75,
            render_mode: RenderMode {
                aa: AaMode::Fxaa,
                cloud: CloudMode::Medium,
                reflection: ReflectionMode::High,
                fluid: FluidMode::Medium,
                lighting: LightingMode::Ashikhmin,
                shadow: ShadowMode::Map(ShadowMapMode { resolution: 1.0 }),
                rain_occlusion: ShadowMapMode { resolution: 0.5 },
                bloom: BloomMode::On(BloomConfig {
                    factor: BloomFactor::Medium,
                    uniform_blur: true,
                }),
                point_glow: 0.2,
                upscale_mode: UpscaleMode { factor: 1.0 },
                ..self.render_mode
            },
            ..self
        }
    }

    pub fn into_ultra(self) -> Self {
        use crate::render::*;
        Self {
            terrain_view_distance: 16,
            entity_view_distance: 16,
            lod_distance: 450,
            sprite_render_distance: 800,
            figure_lod_render_distance: 600,
            lod_detail: 400,
            particles_chance: 1.0,
            render_mode: RenderMode {
                aa: AaMode::Fxaa,
                cloud: CloudMode::High,
                reflection: ReflectionMode::High,
                fluid: FluidMode::High,
                lighting: LightingMode::Ashikhmin,
                shadow: ShadowMode::Map(ShadowMapMode { resolution: 1.75 }),
                rain_occlusion: ShadowMapMode { resolution: 0.5 },
                bloom: BloomMode::On(BloomConfig {
                    factor: BloomFactor::Medium,
                    uniform_blur: true,
                }),
                point_glow: 0.2,
                upscale_mode: UpscaleMode { factor: 1.25 },
                ..self.render_mode
            },
            ..self
        }
    }

    pub fn view_distances(&self) -> ViewDistances {
        ViewDistances {
            terrain: self.terrain_view_distance,
            entity: self.entity_view_distance,
        }
    }

    /// Check every value and fall back to the default when a value is out of
    /// range or not a number. Returns the reasons for each fix.
    pub fn validate(&mut self, report: &mut common::engine::settings_validate::ValidationReport) {
        use common::engine::settings_validate::{clamp_f32, valid_f32, valid_u32};
        let d = Self::default();
        self.terrain_view_distance = valid_u32(
            "graphics.terrain_view_distance",
            self.terrain_view_distance,
            1,
            32,
            d.terrain_view_distance,
            report,
        );
        self.entity_view_distance = valid_u32(
            "graphics.entity_view_distance",
            self.entity_view_distance,
            1,
            32,
            d.entity_view_distance,
            report,
        );
        self.lod_distance = valid_u32(
            "graphics.lod_distance",
            self.lod_distance,
            0,
            1000,
            d.lod_distance,
            report,
        );
        self.sprite_render_distance = valid_u32(
            "graphics.sprite_render_distance",
            self.sprite_render_distance,
            0,
            2000,
            d.sprite_render_distance,
            report,
        );
        self.figure_lod_render_distance = valid_u32(
            "graphics.figure_lod_render_distance",
            self.figure_lod_render_distance,
            0,
            2000,
            d.figure_lod_render_distance,
            report,
        );
        self.lod_detail = valid_u32("graphics.lod_detail", self.lod_detail, 0, 500, d.lod_detail, report);
        let fov = valid_u32("graphics.fov", u32::from(self.fov), 30, 120, u32::from(d.fov), report);
        self.fov = fov as u16;
        self.gamma = valid_f32("graphics.gamma", self.gamma, 0.5, 2.0, d.gamma, report);
        self.exposure = valid_f32("graphics.exposure", self.exposure, 0.2, 3.0, d.exposure, report);
        self.ambiance = clamp_f32("graphics.ambiance", self.ambiance, 0.0, 1.0, d.ambiance, report);
        self.particles_chance = clamp_f32(
            "graphics.particles_chance",
            self.particles_chance,
            0.0,
            1.0,
            d.particles_chance,
            report,
        );
        self.render_scale = clamp_f32(
            "graphics.render_scale",
            self.render_scale,
            50.0,
            100.0,
            d.render_scale,
            report,
        );
    }
}
