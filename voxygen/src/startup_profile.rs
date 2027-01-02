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

    // Textures: use the Low phone preset (2 steady-state threads). Start-up
    // uses all free cores for the source atlas build, and the phone pack's
    // precompressed ETC2 mip chains are used when present (no image decode).
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    crate::quality::set_thread_cap(crate::quality::QualityLevel::Low, cores);
    let lens_override = std::env::var_os("VELOREN_ASSETS_OVERRIDE").is_some();
    let t = Instant::now();
    let quality = crate::render::texture_compress::TextureQuality::Low;
    match crate::texture_pack::load_precompressed_terrain_atlas(quality) {
        Ok(Some(preloaded)) => {
            // Phone base pack path: mip chains come ready-made from the pack.
            drop(preloaded);
            info!("start-up textures: precompiled ETC2 Low atlas loaded (override={lens_override})");
        }
        _ => {
            let terrain = crate::texture_pack::build_terrain_atlas();
            drop(terrain);
            info!("start-up textures: source atlas built with all cores + mips (override={lens_override})");
        }
    }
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

    // World: only the spot manifest is read at start-up. Tree and plant card
    // atlases are deferred until the world scene needs them, and the PBR
    // fallback atlas is only decoded if the overworld pack is missing.
    let t = Instant::now();
    let _ = &*common::spot::RON_SPOT_PROPERTIES;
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
    #[allow(unsafe_code)]
    fn phone_path_startup_profile_prints_total() {
        let _guard = crate::texture_pack::ATLAS_TEST_LOCK.lock().unwrap();

        // Source fallback path: all cores decode the terrain atlas and build
        // mips while decoding; tree/plant card atlases stay deferred.
        crate::texture_pack::reset_atlas_decode_counters();
        let source = run_headless();
        let source_line = source.report_line();
        info!("STARTUP SOURCE FALLBACK: {source_line}");
        println!("STARTUP SOURCE FALLBACK: {source_line}");
        assert!(source.total_ms() > 0.0);
        assert_eq!(source.stages.len(), 6);
        let source_counts = crate::texture_pack::atlas_decode_counts();
        assert_eq!(source_counts.tree, 0, "tree atlas decoded during start-up");
        assert_eq!(source_counts.plant, 0, "plant atlas decoded during start-up");

        // Phone base-pack path: precompressed ETC2 Low mips load from files
        // (no decode) and the texture stage must stay under 1.2 s.
        let quality = crate::render::texture_compress::TextureQuality::Low;
        let (w, h) = quality.scaled_dims(2304, 1728);
        let total = crate::render::texture_compress::etc2_mip_chain_bytes(w, h);
        let dir = std::env::temp_dir().join(format!(
            "amalgam-startup-precompiled-test-{}",
            std::process::id()
        ));
        let pre_dir = dir.join(crate::texture_pack::PRECOMPILED_ETC2_DIR);
        std::fs::create_dir_all(&pre_dir).unwrap();
        for map in ["albedo", "normal", "roughness"] {
            std::fs::write(
                pre_dir.join(crate::texture_pack::precompiled_terrain_file_name(quality, map)),
                vec![0u8; total],
            )
            .unwrap();
        }
        let previous = std::env::var_os("VELOREN_ASSETS_OVERRIDE");
        // SAFETY: this test holds ATLAS_TEST_LOCK and restores the variable.
        unsafe { std::env::set_var("VELOREN_ASSETS_OVERRIDE", &dir) };
        crate::texture_pack::reset_atlas_decode_counters();
        let phone = run_headless();
        let line = phone.report_line();
        info!("{line}");
        println!("{line}");
        if let Some(previous) = previous {
            // SAFETY: see above.
            unsafe { std::env::set_var("VELOREN_ASSETS_OVERRIDE", previous) };
        } else {
            // SAFETY: see above.
            unsafe { std::env::remove_var("VELOREN_ASSETS_OVERRIDE") };
        }
        let _ = std::fs::remove_dir_all(&dir);

        assert!(phone.total_ms() > 0.0);
        assert!(phone.slowest().is_some());
        let textures = phone.stage_ms("textures").unwrap();
        assert!(
            textures < 1200.0,
            "phone-path texture stage {textures:.1}ms is not under the 1200ms target: {line}"
        );
        let counts = crate::texture_pack::atlas_decode_counts();
        assert_eq!(counts.terrain, 0, "precompiled path must not decode terrain PNGs");
        assert_eq!(counts.tree, 0, "tree atlas decoded during start-up");
        assert_eq!(counts.plant, 0, "plant atlas decoded during start-up");
    }
}
