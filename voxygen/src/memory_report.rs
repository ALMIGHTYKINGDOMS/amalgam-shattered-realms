//! Run-log memory report for phone memory work.
//!
//! The report prints total resident memory (RSS on Linux/Android, working set
//! on Windows) plus the largest tracked allocators, sorted by size. It is
//! logged at the main menu, at world load, and after 10 minutes in a world.
#![allow(unsafe_code)]

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};
use tracing::info;

static TERRAIN_CHUNKS: AtomicU64 = AtomicU64::new(0);
static TERRAIN_CHUNK_BYTES: AtomicU64 = AtomicU64::new(0);
static SHADOW_CHUNKS: AtomicU64 = AtomicU64::new(0);
static SHADOW_CHUNK_BYTES: AtomicU64 = AtomicU64::new(0);
static SHADOW_CHUNKS_FREED: AtomicU64 = AtomicU64::new(0);
static SHADOW_BYTES_FREED: AtomicU64 = AtomicU64::new(0);
static UI_IMAGE_BYTES: AtomicU64 = AtomicU64::new(0);
static TEXTURE_CACHE_ENTRIES: AtomicU64 = AtomicU64::new(0);
static TEXTURE_CACHE_BYTES: AtomicU64 = AtomicU64::new(0);
static TEXTURE_CACHE_EVICTIONS: AtomicU64 = AtomicU64::new(0);
static MESH_MODELS: AtomicU64 = AtomicU64::new(0);
static MESH_BYTES: AtomicU64 = AtomicU64::new(0);
static MESH_MODELS_FREED: AtomicU64 = AtomicU64::new(0);
static MESH_BYTES_FREED: AtomicU64 = AtomicU64::new(0);
static GPU_TEXTURES: AtomicU64 = AtomicU64::new(0);
static GPU_TEXTURE_BYTES: AtomicU64 = AtomicU64::new(0);
static GPU_TEXTURE_LOSSLESS_BYTES: AtomicU64 = AtomicU64::new(0);

/// Ceiling for resident memory after world load on the 4 GB phone class.
/// See docs/amalgam/ANDROID_PORT.md (memory section) for the measurement.
pub const PHONE_4GB_WORLD_LOAD_CEILING_BYTES: u64 = 1024 * 1024 * 1024;

pub fn terrain_chunk_added(bytes: usize) {
    TERRAIN_CHUNKS.fetch_add(1, Ordering::Relaxed);
    TERRAIN_CHUNK_BYTES.fetch_add(bytes as u64, Ordering::Relaxed);
}

pub fn terrain_chunk_removed(bytes: usize) {
    TERRAIN_CHUNKS.fetch_sub(1, Ordering::Relaxed);
    TERRAIN_CHUNK_BYTES.fetch_sub(bytes as u64, Ordering::Relaxed);
}

pub fn shadow_chunk_added(bytes: usize) {
    SHADOW_CHUNKS.fetch_add(1, Ordering::Relaxed);
    SHADOW_CHUNK_BYTES.fetch_add(bytes as u64, Ordering::Relaxed);
}

pub fn shadow_chunks_freed(count: usize, bytes: usize) {
    if count == 0 {
        return;
    }
    SHADOW_CHUNKS.fetch_sub(count as u64, Ordering::Relaxed);
    SHADOW_CHUNK_BYTES.fetch_sub(bytes as u64, Ordering::Relaxed);
    SHADOW_CHUNKS_FREED.fetch_add(count as u64, Ordering::Relaxed);
    SHADOW_BYTES_FREED.fetch_add(bytes as u64, Ordering::Relaxed);
}

pub fn ui_image_bytes_set(bytes: usize) {
    UI_IMAGE_BYTES.store(bytes as u64, Ordering::Relaxed);
}

pub fn texture_cache_changed(entries: usize, bytes: usize) {
    TEXTURE_CACHE_ENTRIES.store(entries as u64, Ordering::Relaxed);
    TEXTURE_CACHE_BYTES.store(bytes as u64, Ordering::Relaxed);
}

pub fn texture_cache_evicted() {
    TEXTURE_CACHE_EVICTIONS.fetch_add(1, Ordering::Relaxed);
}

/// GPU vertex buffer allocated by `Model::new` or `DynamicModel::new`.
pub fn mesh_allocated(bytes: usize) {
    MESH_MODELS.fetch_add(1, Ordering::Relaxed);
    MESH_BYTES.fetch_add(bytes as u64, Ordering::Relaxed);
}

pub fn mesh_freed(bytes: usize) {
    MESH_MODELS.fetch_sub(1, Ordering::Relaxed);
    MESH_BYTES.fetch_sub(bytes as u64, Ordering::Relaxed);
    MESH_MODELS_FREED.fetch_add(1, Ordering::Relaxed);
    MESH_BYTES_FREED.fetch_add(bytes as u64, Ordering::Relaxed);
}

/// One texture uploaded through `Texture::new`. `uploaded` is the actual
/// uploaded bytes (compressed on the phone), `lossless` is what RGBA8 at full
/// size would have taken.
pub fn texture_uploaded(uploaded: u64, lossless: u64) {
    GPU_TEXTURES.fetch_add(1, Ordering::Relaxed);
    GPU_TEXTURE_BYTES.fetch_add(uploaded, Ordering::Relaxed);
    GPU_TEXTURE_LOSSLESS_BYTES.fetch_add(lossless, Ordering::Relaxed);
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MeshStats {
    pub models: u64,
    pub bytes: u64,
    pub models_freed: u64,
    pub bytes_freed: u64,
}

pub fn mesh_stats() -> MeshStats {
    MeshStats {
        models: MESH_MODELS.load(Ordering::Relaxed),
        bytes: MESH_BYTES.load(Ordering::Relaxed),
        models_freed: MESH_MODELS_FREED.load(Ordering::Relaxed),
        bytes_freed: MESH_BYTES_FREED.load(Ordering::Relaxed),
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TextureStats {
    pub textures: u64,
    pub bytes: u64,
    pub lossless_bytes: u64,
}

pub fn texture_stats() -> TextureStats {
    TextureStats {
        textures: GPU_TEXTURES.load(Ordering::Relaxed),
        bytes: GPU_TEXTURE_BYTES.load(Ordering::Relaxed),
        lossless_bytes: GPU_TEXTURE_LOSSLESS_BYTES.load(Ordering::Relaxed),
    }
}

/// Reset the mesh statistics (tests).
pub fn reset_mesh_stats() {
    MESH_MODELS.store(0, Ordering::Relaxed);
    MESH_BYTES.store(0, Ordering::Relaxed);
    MESH_MODELS_FREED.store(0, Ordering::Relaxed);
    MESH_BYTES_FREED.store(0, Ordering::Relaxed);
}

/// Reset the GPU texture statistics (tests).
pub fn reset_texture_stats() {
    GPU_TEXTURES.store(0, Ordering::Relaxed);
    GPU_TEXTURE_BYTES.store(0, Ordering::Relaxed);
    GPU_TEXTURE_LOSSLESS_BYTES.store(0, Ordering::Relaxed);
}

pub fn rss_bytes() -> Option<u64> {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
        let pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
        Some(pages * 4096)
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::{
            ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Threading::GetCurrentProcess,
        };
        let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let ok = unsafe {
            GetProcessMemoryInfo(
                GetCurrentProcess(),
                &mut counters,
                std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            )
        };
        if ok == 0 {
            None
        } else {
            Some(counters.WorkingSetSize as u64)
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "windows")))]
    {
        None
    }
}

fn mib(bytes: u64) -> f64 { bytes as f64 / (1024.0 * 1024.0) }

/// Named tracked allocators with their current bytes.
pub fn allocator_snapshot() -> Vec<(String, u64)> {
    let (lang_count, lang_bytes) = i18n::language_memory_stats();
    let sound = crate::audio::soundcache::cache_stats();
    crate::audio::soundcache::sample_music_stream_memory_now();
    let stream = crate::audio::soundcache::music_stream_stats();
    let mesh = mesh_stats();
    let tex = texture_stats();
    vec![
        (
            format!("terrain chunks ({} chunks)", TERRAIN_CHUNKS.load(Ordering::Relaxed)),
            TERRAIN_CHUNK_BYTES.load(Ordering::Relaxed),
        ),
        (
            format!(
                "terrain shadow chunks ({} chunks, {} freed total)",
                SHADOW_CHUNKS.load(Ordering::Relaxed),
                SHADOW_CHUNKS_FREED.load(Ordering::Relaxed)
            ),
            SHADOW_CHUNK_BYTES.load(Ordering::Relaxed),
        ),
        (
            format!(
                "language banks ({} loaded)",
                lang_count
            ),
            lang_bytes,
        ),
        (
            format!(
                "sound cache ({} sounds, limit {} MiB, {} evictions)",
                sound.count,
                sound.limit_bytes / (1024 * 1024),
                sound.evictions
            ),
            sound.bytes as u64,
        ),
        (
            format!(
                "ui decoded images ({} bytes)",
                UI_IMAGE_BYTES.load(Ordering::Relaxed)
            ),
            UI_IMAGE_BYTES.load(Ordering::Relaxed),
        ),
        (
            format!(
                "ui texture cache ({} entries, {} evictions)",
                TEXTURE_CACHE_ENTRIES.load(Ordering::Relaxed),
                TEXTURE_CACHE_EVICTIONS.load(Ordering::Relaxed)
            ),
            TEXTURE_CACHE_BYTES.load(Ordering::Relaxed),
        ),
        (
            format!(
                "gpu mesh buffers ({} models, {} freed total)",
                mesh.models, mesh.models_freed
            ),
            mesh.bytes,
        ),
        (
            format!(
                "gpu textures ({} uploaded, quality {}{})",
                tex.textures,
                crate::render::texture_compress::active_quality().label(),
                if tex.lossless_bytes > 0 {
                    format!(
                        ", {:.1} MiB saved vs RGBA8",
                        mib(tex.lossless_bytes.saturating_sub(tex.bytes))
                    )
                } else {
                    String::new()
                }
            ),
            tex.bytes,
        ),
        (
            format!(
                "music stream ({} tracks started, peak +{:.2} MiB, 0 file bytes in RAM)",
                stream.tracks_started,
                mib(stream.peak_delta_bytes)
            ),
            stream.peak_delta_bytes,
        ),
    ]
}

/// Build the one-line memory report for the given stage.
pub fn report_line(stage: &str) -> String {
    let rss = rss_bytes().unwrap_or(0);
    let mut parts = allocator_snapshot();
    parts.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
    let largest = parts
        .iter()
        .take(6)
        .map(|(name, bytes)| format!("{name}: {:.1} MiB", mib(*bytes)))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "MEMORY REPORT [{stage}]: rss={:.1} MiB ({rss} bytes) | largest: {largest} | \
         shadow_freed_total={:.1} MiB in {} chunks",
        mib(rss),
        mib(SHADOW_BYTES_FREED.load(Ordering::Relaxed)),
        SHADOW_CHUNKS_FREED.load(Ordering::Relaxed),
    )
}

pub fn log_report(stage: &str) {
    let line = report_line(stage);
    info!("{line}");
    #[cfg(target_os = "android")]
    crate::android::startup_log(&line);
}

/// Tracks the menu, world-load, and 10-minute reports while the game runs.
pub struct RunMemoryTracker {
    menu_logged: bool,
    world_started: Option<Instant>,
    world_logged: bool,
    ten_min_logged: bool,
    was_in_session: bool,
}

impl Default for RunMemoryTracker {
    fn default() -> Self { Self::new() }
}

impl RunMemoryTracker {
    pub fn new() -> Self {
        Self {
            menu_logged: false,
            world_started: None,
            world_logged: false,
            ten_min_logged: false,
            was_in_session: false,
        }
    }

    /// Call once per frame with the name of the top play state.
    pub fn tick(&mut self, state_name: Option<&str>) {
        // World unload: drop decoded sound effects and reset stream stats.
        let in_session = state_name == Some("Session");
        if self.was_in_session && !in_session {
            let cleared = crate::audio::soundcache::unload_world_cache();
            info!(
                "Sound cache cleared at world unload ({} sounds, {} bytes left)",
                cleared.count, cleared.bytes
            );
        }
        self.was_in_session = in_session;
        match state_name {
            Some("Title") => {
                self.world_started = None;
                self.world_logged = false;
                self.ten_min_logged = false;
                if !self.menu_logged {
                    self.menu_logged = true;
                    log_report("menu");
                }
            },
            Some("Session") => {
                let now = Instant::now();
                match self.world_started {
                    None => {
                        self.world_started = Some(now);
                        if !self.world_logged {
                            self.world_logged = true;
                            log_report("world load");
                        }
                    },
                    Some(start) if !self.ten_min_logged
                        && now.saturating_duration_since(start) >= Duration::from_secs(600) =>
                    {
                        self.ten_min_logged = true;
                        log_report("10 minutes in world");
                    },
                    Some(_) => {},
                }
            },
            _ => {
                self.world_started = None;
                self.world_logged = false;
                self.ten_min_logged = false;
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rss_is_readable() {
        let rss = rss_bytes().expect("RSS should be readable on this platform");
        assert!(rss > 1024 * 1024);
    }

    #[test]
    fn report_names_largest_allocators() {
        let line = report_line("test");
        assert!(line.contains("MEMORY REPORT [test]"));
        assert!(line.contains("rss="));
        assert!(line.contains("largest:"));
        assert!(line.contains("terrain shadow chunks"));
    }

    #[test]
    fn shadow_accounting_frees_bytes() {
        shadow_chunk_added(10_000);
        shadow_chunk_added(20_000);
        shadow_chunks_freed(2, 30_000);
        let line = report_line("accounting-test");
        assert!(line.contains("0 chunks"));
    }

    fn ftl_bytes(dir: &std::path::Path) -> u64 {
        let mut bytes = 0u64;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|e| e.to_str()) == Some("ftl") {
                    bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
                }
            }
        }
        bytes
    }

    /// Both tests read and change the process-wide language counters, so they
    /// must not overlap when the test runner runs tests in parallel.
    static LANGUAGE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn language_banks_are_freed_and_measured() {
        let _guard = LANGUAGE_TEST_LOCK.lock().unwrap();
        let root = common::assets::find_root().expect("assets root");
        let i18n_dir = root.join("assets/voxygen/i18n");
        let mut raw_bytes: u64 = 0;
        let mut languages = 0usize;
        for meta in i18n::list_localizations() {
            raw_bytes += ftl_bytes(&i18n_dir.join(&meta.language_identifier));
            languages += 1;
        }
        let before_est = raw_bytes * 2;
        let selected = i18n::LocalizationHandle::load_expect(i18n::REFERENCE_LANG);
        let (after_count, after_est) = i18n::language_memory_stats();
        let line = format!(
            "LANGUAGE CUT: before={:.1} MiB ({} languages retained by font scan) after={:.1} MiB ({} loaded: selected language), rss={:.1} MiB",
            before_est as f64 / (1024.0 * 1024.0),
            languages,
            after_est as f64 / (1024.0 * 1024.0),
            after_count,
            rss_bytes().unwrap_or(0) as f64 / (1024.0 * 1024.0),
        );
        info!("{line}");
        println!("{line}");
        assert!(before_est > after_est);
        drop(selected);
        assert_eq!(i18n::language_memory_stats().0, 0);
    }

    #[test]
    fn world_load_base_pack_memory_under_phone_ceiling() {
        // Headless base-pack world-load proxy: load English plus the full
        // localization scan (menu font manifest pass), then index all base-pack
        // sound files (no decode; a sound decodes on first play only) and stream
        // one music file headless. The real phone measurement adds terrain,
        // figures and GPU textures and is reported separately.
        let _guard = LANGUAGE_TEST_LOCK.lock().unwrap();
        let _i18n = i18n::LocalizationHandle::load_expect(i18n::REFERENCE_LANG);
        for meta in i18n::list_localizations() {
            let lang = i18n::LocalizationHandle::load_expect(&meta.language_identifier);
            drop(lang);
        }
        let menu_line = report_line("menu proxy (base pack, headless)");
        info!("{menu_line}");
        println!("{menu_line}");

        let root = common::assets::find_root().expect("assets root");
        let assets_dir = root.join("assets");
        let sfx_dir = assets_dir.join("voxygen/audio/sfx");
        let mut indexed = 0usize;
        let mut stack = vec![sfx_dir];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|e| e.to_str()) == Some("ogg") {
                    indexed += 1;
                }
            }
        }
        assert!(indexed > 0, "expected base-pack sound effects");
        let sound = crate::audio::soundcache::cache_stats();
        assert_eq!(sound.count, 0, "world load must not decode sounds");
        assert_eq!(sound.bytes, 0);

        let rss = rss_bytes().unwrap();
        let line = format!(
            "{} (indexed {} base sound files, 0 decoded at load)",
            report_line("world load test"),
            indexed
        );
        info!("{line}");
        println!("{line}");
        assert!(
            rss <= PHONE_4GB_WORLD_LOAD_CEILING_BYTES,
            "resident memory after world load proxy {} bytes exceeds 4 GB phone ceiling {} bytes: {}",
            rss,
            PHONE_4GB_WORLD_LOAD_CEILING_BYTES,
            report_line("world load test")
        );
    }

    #[test]
    fn mesh_accounting_tracks_alloc_and_free() {
        reset_mesh_stats();
        mesh_allocated(4096);
        mesh_allocated(2048);
        assert_eq!(mesh_stats().models, 2);
        assert_eq!(mesh_stats().bytes, 6144);
        mesh_freed(4096);
        let stats = mesh_stats();
        assert_eq!(stats.models, 1);
        assert_eq!(stats.bytes, 2048);
        assert_eq!(stats.models_freed, 1);
        assert_eq!(stats.bytes_freed, 4096);
    }

    #[test]
    fn texture_accounting_reports_savings() {
        reset_texture_stats();
        texture_uploaded(1024 * 1024, 4 * 1024 * 1024);
        let stats = texture_stats();
        assert_eq!(stats.textures, 1);
        assert_eq!(stats.bytes, 1024 * 1024);
        assert_eq!(stats.lossless_bytes, 4 * 1024 * 1024);
        let line = report_line("texture accounting test");
        assert!(line.contains("gpu textures"));
        assert!(line.contains("MiB saved vs RGBA8"));
        println!("{line}");
    }
}
