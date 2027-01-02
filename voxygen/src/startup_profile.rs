//! Headless start-up profile for the phone path.
//!
//! Times each start-up stage the phone runs (registry data, textures, sound
//! index, fonts, shaders, world setup) without a window or GPU, and prints the
//! total and the slowest stage. The phone build logs real step times through
//! `android::step_begin` / `step_end`; this profile measures the same asset
//! work in a headless test so the slow stages can be compared on a desktop.

use common::assets::AssetExt;
use std::time::Instant;
use tracing::info;

pub struct Stage {
    pub name: &'static str,
    pub ms: f64,
}

pub struct StartupProfile {
    pub stages: Vec<Stage>,
}

impl StartupProfile {
    pub fn total_ms(&self) -> f64 { self.stages.iter().map(|s| s.ms).sum() }

    pub fn stage_ms(&self, name: &str) -> Option<f64> {
        self.stages.iter().find(|s| s.name == name).map(|s| s.ms)
    }

    pub fn slowest(&self) -> Option<&Stage> {
        self.stages.iter().max_by(|a, b| a.ms.total_cmp(&b.ms))
    }

    /// One-line report with every stage, the total and the slowest stage.
    pub fn report_line(&self) -> String {
        let parts = self
            .stages
            .iter()
            .map(|s| format!("{}={:.1}ms", s.name, s.ms))
            .collect::<Vec<_>>()
            .join(" ");
        let slowest = self
            .slowest()
            .map(|s| format!("{} ({:.1}ms)", s.name, s.ms))
            .unwrap_or_else(|| "none".to_owned());
        format!(
            "STARTUP PROFILE (phone path, headless): {} | total={:.1}ms | slowest={}",
            parts,
            self.total_ms(),
            slowest
        )
    }
}

fn ms(started: Instant) -> f64 { started.elapsed().as_secs_f64() * 1000.0 }

/// Run all phone start-up stages headless and return the timings.
pub fn run_headless() -> StartupProfile {
    let mut stages = Vec::new();

    // Registry data: class paths, races and cosmetics (RON manifests).
    let t = Instant::now();
    let _ = common::class_path::ClassPathRegistry::load();
    let _ = common::race::RaceRegistry::load();
    let _ = common::cosmetic::CosmeticRegistry::load();
    stages.push(Stage {
        name: "registry",
        ms: ms(t),
    });

    // Textures: the terrain atlas built on start-up. Use the Low phone preset
    // (2 steady-state threads); the atlas build itself uses up to twice that
    // many threads (see texture_pack.rs) for this start-up step only.
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    crate::quality::set_thread_cap(crate::quality::QualityLevel::Low, cores);
    let t = Instant::now();
    let terrain = crate::texture_pack::build_terrain_atlas();
    drop(terrain);
    stages.push(Stage {
        name: "textures",
        ms: ms(t),
    });

    // Sounds: load the trigger manifest (file ids only). Base sound files are
    // not decoded here: decode happens on first play (Round 5).
    let t = Instant::now();
    let _triggers = crate::audio::sfx::SfxTriggers::load_expect("voxygen.audio.sfx");
    stages.push(Stage {
        name: "sounds",
        ms: ms(t),
    });

    // Fonts: load the English language and the UI fonts (menu path).
    let t = Instant::now();
    let language = i18n::LocalizationHandle::load_expect(i18n::REFERENCE_LANG);
    let mut fonts = Vec::new();
    for font in language.read().fonts().values() {
        if let Ok(handle) = crate::ui::ice::RawFont::load(&font.asset_key) {
            fonts.push(handle);
        }
    }
    drop(fonts);
    drop(language);
    stages.push(Stage {
        name: "fonts",
        ms: ms(t),
    });

    // Shaders: load all GLSL shader sources (the phone compiles them with
    // naga later when the pipelines are created).
    let t = Instant::now();
    let _shaders = crate::render::renderer::shaders::Shaders::load_expect("");
    stages.push(Stage {
        name: "shaders",
        ms: ms(t),
    });

    // World: world spot manifests plus the tree and plant card atlases built
    // when a world scene is created.
    let t = Instant::now();
    let _ = &*common::spot::RON_SPOT_PROPERTIES;
    let _trees = crate::texture_pack::build_tree_atlases();
    let _plants = crate::texture_pack::build_plant_atlas();
    stages.push(Stage {
        name: "world",
        ms: ms(t),
    });

    StartupProfile { stages }
}

/// Log the profile line (used by the test and available for phone logging).
pub fn log_profile(profile: &StartupProfile) {
    let line = profile.report_line();
    info!("{line}");
    #[cfg(target_os = "android")]
    crate::android::startup_log(&line);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_path_startup_profile_prints_total() {
        let profile = run_headless();
        let line = profile.report_line();
        info!("{line}");
        println!("{line}");
        assert!(profile.total_ms() > 0.0);
        assert_eq!(profile.stages.len(), 6);
        for stage in &profile.stages {
            assert!(stage.ms >= 0.0);
        }
        assert!(profile.slowest().is_some());
    }
}
