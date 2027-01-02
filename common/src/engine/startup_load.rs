//! Headless start-up stage measurement.
//!
//! The stages here do real file work on the project assets, with no window:
//! reading asset and registry files, reading locale files for one language,
//! reading texture and sound files, loading a rotating save, and meshing the
//! first chunk batches under the frame governor. Each stage is timed with
//! `std::time::Instant` and can be written to the plain run log.
//!
//! The "before" loader reads each group in order on one thread and reads every
//! language. The "after" loader reads asset files on several threads, reads
//! only the chosen language, and starts textures and sound files at the same
//! time as the registry files.

use super::run_log::RunLog;
use super::startup::StartupBreakdown;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Result of one load stage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StageLoad {
    pub files: usize,
    pub bytes: u64,
    pub ms: f64,
}

impl StageLoad {
    pub fn summary(&self, name: &str) -> String {
        format!(
            "stage {name}: {} files, {:.1} KiB, {:.1} ms",
            self.files,
            self.bytes as f64 / 1024.0,
            self.ms
        )
    }
}

/// Find all files with the given extension under `dir`, sorted for a stable
/// order. A missing folder gives an empty list.
pub fn collect_files(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .and_then(|value| value.to_str())
                .is_some_and(|value| value.eq_ignore_ascii_case(ext))
            {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// Read all files on the current thread.
pub fn load_sequential(files: &[PathBuf]) -> io::Result<StageLoad> {
    let start = Instant::now();
    let mut bytes = 0u64;
    for file in files {
        bytes += fs::read(file)?.len() as u64;
    }
    Ok(StageLoad {
        files: files.len(),
        bytes,
        ms: start.elapsed().as_secs_f64() * 1000.0,
    })
}

/// Read all files on up to `workers` threads. Each file is read once; the
/// order of results does not matter for asset files, so this is safe.
pub fn load_parallel(files: &[PathBuf], workers: usize) -> io::Result<StageLoad> {
    let start = Instant::now();
    let workers = workers.clamp(1, 8).min(files.len().max(1));
    if workers <= 1 || files.len() < 2 {
        return load_sequential(files);
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let error = std::sync::Mutex::new(None::<io::Error>);
    let total_bytes = std::sync::atomic::AtomicU64::new(0);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if index >= files.len() {
                    break;
                }
                match fs::read(&files[index]) {
                    Ok(data) => {
                        total_bytes.fetch_add(data.len() as u64, std::sync::atomic::Ordering::Relaxed);
                    },
                    Err(err) => {
                        if let Ok(mut guard) = error.lock() {
                            *guard = Some(err);
                        }
                        break;
                    },
                }
            });
        }
    });
    if let Some(err) = error.into_inner().unwrap_or(None) {
        return Err(err);
    }
    Ok(StageLoad {
        files: files.len(),
        bytes: total_bytes.load(std::sync::atomic::Ordering::Relaxed),
        ms: start.elapsed().as_secs_f64() * 1000.0,
    })
}

/// Locale files for just the chosen language, under `i18n_root/<lang>`.
pub fn chosen_locale_files(i18n_root: &Path, language: &str) -> Vec<PathBuf> {
    collect_files(&i18n_root.join(language), "ftl")
}

/// Locale files for every language folder under `i18n_root` (what loading all
/// locales costs).
pub fn all_locale_files(i18n_root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(i18n_root) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(collect_files(&path, "ftl"));
        }
    }
    out.sort();
    out
}

/// Asset groups read at start-up (texture and sound are the file reads behind
/// the block texture atlas and the sound banks).
pub struct StartupGroups {
    pub registry: Vec<PathBuf>,
    pub locale: Vec<PathBuf>,
    pub all_locales: Vec<PathBuf>,
    pub textures: Vec<PathBuf>,
    pub sound: Vec<PathBuf>,
}

impl StartupGroups {
    /// Collect the file lists under the project `assets` folder.
    pub fn collect(assets_root: &Path, language: &str) -> Self {
        let mut registry = collect_files(&assets_root.join("common/items"), "ron");
        registry.extend(collect_files(&assets_root.join("common/loot_tables"), "ron"));
        registry.sort();
        let i18n_root = assets_root.join("voxygen/i18n");
        Self {
            registry,
            locale: chosen_locale_files(&i18n_root, language),
            all_locales: all_locale_files(&i18n_root),
            textures: collect_files(&assets_root.join("voxygen/texture"), "png"),
            sound: collect_files(&assets_root.join("voxygen/audio"), "ogg"),
        }
    }
}

/// Before: one thread, one group after the other, every language.
pub fn measure_before(groups: &StartupGroups) -> io::Result<[StageLoad; 4]> {
    let registry = load_sequential(&groups.registry)?;
    let locale = load_sequential(&groups.all_locales)?;
    let textures = load_sequential(&groups.textures)?;
    let sound = load_sequential(&groups.sound)?;
    Ok([registry, locale, textures, sound])
}

/// After: registry files on several threads, only the chosen language, and
/// textures and sound banks read at the same time as the registry.
pub fn measure_after(groups: &StartupGroups, workers: usize) -> io::Result<[StageLoad; 4]> {
    let start = Instant::now();
    let registry_files = &groups.registry;
    let locale_files = &groups.locale;
    let texture_files = &groups.textures;
    let sound_files = &groups.sound;
    let registry = std::thread::scope(|scope| {
        let locale = scope.spawn(|| {
            let stage = Instant::now();
            load_sequential(locale_files).map(|mut load| {
                load.ms = stage.elapsed().as_secs_f64() * 1000.0;
                load
            })
        });
        let textures = scope.spawn(|| {
            let stage = Instant::now();
            load_sequential(texture_files).map(|mut load| {
                load.ms = stage.elapsed().as_secs_f64() * 1000.0;
                load
            })
        });
        let sound = scope.spawn(|| {
            let stage = Instant::now();
            load_sequential(sound_files).map(|mut load| {
                load.ms = stage.elapsed().as_secs_f64() * 1000.0;
                load
            })
        });
        let registry = load_parallel(registry_files, workers)?;
        let locale = locale.join().map_err(|_| io::Error::other("locale worker panicked"))??;
        let textures = textures.join().map_err(|_| io::Error::other("texture worker panicked"))??;
        let sound = sound.join().map_err(|_| io::Error::other("sound worker panicked"))??;
        Ok::<_, io::Error>((registry, locale, textures, sound))
    })?;
    let (registry_stage, locale_stage, texture_stage, sound_stage) = registry;
    let wall_ms = start.elapsed().as_secs_f64() * 1000.0;
    let mut registry = registry_stage;
    // For the concurrent stage, report the time from the shared start so the
    // stages can be compared with the sequential run.
    registry.ms = wall_ms;
    Ok([registry, locale_stage, texture_stage, sound_stage])
}

/// Find the project `assets` folder for start-up preload: `AMALGAM_ASSETS` if
/// set and present, else `assets` next to the working folder or the binary.
pub fn startup_asset_root() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("AMALGAM_ASSETS") {
        let path = PathBuf::from(value);
        if path.join("common/items").is_dir() {
            return Some(path);
        }
    }
    for candidate in [PathBuf::from("assets"), PathBuf::from("../assets")] {
        if candidate.join("common/items").is_dir() {
            return Some(candidate);
        }
    }
    None
}

/// Read and parse the registry RON files on several threads. This is the
/// real registry loader for start-up: every file is read once and parsed as
/// RON, not warmed up for another path. Returns the stage load and how many
/// files parsed cleanly.
pub fn parse_ron_files_parallel(
    files: &[PathBuf],
    workers: usize,
) -> io::Result<(StageLoad, usize)> {
    let start = Instant::now();
    let workers = workers.clamp(1, 8).min(files.len().max(1));
    if workers <= 1 || files.len() < 2 {
        let mut bytes = 0u64;
        let mut parsed = 0usize;
        for file in files {
            let data = fs::read(file)?;
            bytes += data.len() as u64;
            if let Ok(text) = std::str::from_utf8(&data) {
                if ron::from_str::<ron::Value>(text).is_ok() {
                    parsed += 1;
                }
            }
        }
        return Ok((
            StageLoad {
                files: files.len(),
                bytes,
                ms: start.elapsed().as_secs_f64() * 1000.0,
            },
            parsed,
        ));
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let parsed = std::sync::atomic::AtomicUsize::new(0);
    let total_bytes = std::sync::atomic::AtomicU64::new(0);
    let error = std::sync::Mutex::new(None::<io::Error>);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if index >= files.len() {
                    break;
                }
                match fs::read(&files[index]) {
                    Ok(data) => {
                        total_bytes.fetch_add(
                            data.len() as u64,
                            std::sync::atomic::Ordering::Relaxed,
                        );
                        if let Ok(text) = std::str::from_utf8(&data) {
                            if ron::from_str::<ron::Value>(text).is_ok() {
                                parsed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            }
                        }
                    },
                    Err(err) => {
                        if let Ok(mut guard) = error.lock() {
                            *guard = Some(err);
                        }
                        break;
                    },
                }
            });
        }
    });
    if let Some(err) = error.into_inner().unwrap_or(None) {
        return Err(err);
    }
    Ok((
        StageLoad {
            files: files.len(),
            bytes: total_bytes.load(std::sync::atomic::Ordering::Relaxed),
            ms: start.elapsed().as_secs_f64() * 1000.0,
        },
        parsed.load(std::sync::atomic::Ordering::Relaxed),
    ))
}

/// Start-up registry load: registry RON files read and parsed on several
/// threads, and locale files for the chosen language only. Returns
/// `(registry, locale, parsed_files)`, or `None` when the assets folder is not
/// found.
pub fn load_registry_for_startup(
    language: &str,
    workers: usize,
) -> Option<(StageLoad, StageLoad, usize)> {
    let root = startup_asset_root()?;
    let groups = StartupGroups::collect(&root, language);
    let (registry, parsed) = parse_ron_files_parallel(&groups.registry, workers).ok()?;
    let locale = load_sequential(&groups.locale).ok()?;
    Some((registry, locale, parsed))
}

/// Start-up preload used by the game start-up path: read the registry files on
/// several threads and the locale files for the chosen language only.
/// Returns `None` when the assets folder is not found.
pub fn preload_for_startup(language: &str, workers: usize) -> Option<(StageLoad, StageLoad)> {
    let root = startup_asset_root()?;
    let groups = StartupGroups::collect(&root, language);
    let registry = load_parallel(&groups.registry, workers).ok()?;
    let locale = load_sequential(&groups.locale).ok()?;
    Some((registry, locale))
}

/// After: registry files are read and parsed as RON on several threads while
/// the chosen-language locale files, textures and sound files are read at the
/// same time. Returns the four stage loads, the number of parsed registry
/// files, and the wall time of the whole concurrent group.
pub fn measure_after_parsed(
    groups: &StartupGroups,
    workers: usize,
) -> io::Result<([StageLoad; 4], usize, f64)> {
    let start = Instant::now();
    let (registry, parsed) = std::thread::scope(|scope| {
        let locale = scope.spawn(|| load_sequential(&groups.locale));
        let textures = scope.spawn(|| load_sequential(&groups.textures));
        let sound = scope.spawn(|| load_sequential(&groups.sound));
        let result = parse_ron_files_parallel(&groups.registry, workers);
        let locale = locale.join().map_err(|_| io::Error::other("locale worker panicked"))??;
        let textures = textures.join().map_err(|_| io::Error::other("texture worker panicked"))??;
        let sound = sound.join().map_err(|_| io::Error::other("sound worker panicked"))??;
        let (registry, parsed) = result?;
        Ok::<_, io::Error>(([registry, locale, textures, sound], parsed))
    })?;
    Ok((registry, parsed, start.elapsed().as_secs_f64() * 1000.0))
}

/// Timed load of a save file through the rotating-save reader.
pub fn measure_save_load(dir: &Path) -> io::Result<StageLoad> {
    use super::save_io::{read_save_validated, write_save_rotating};
    let path = dir.join("startup_stage_save.bin");
    let payload = vec![b's'; 64 * 1024];
    for _ in 0..3 {
        write_save_rotating(&path, &payload)?;
    }
    let start = Instant::now();
    let (bytes, _slot) = read_save_validated(&path, |bytes| bytes.len() >= 3)?;
    Ok(StageLoad {
        files: 1,
        bytes: bytes.len() as u64,
        ms: start.elapsed().as_secs_f64() * 1000.0,
    })
}

/// Timed first chunk batches: mesh the first chunks one batch at a time under
/// the frame governor. Returns the time in milliseconds.
pub fn measure_first_chunk_batches(chunks: usize) -> f64 {
    use super::frame_governor::{FrameGovernor, DEFAULT_BUDGET_MS};
    use super::parallel::{TestChunk, mesh_chunk};
    let start = Instant::now();
    let mut governor = FrameGovernor::new(DEFAULT_BUDGET_MS);
    for index in 0..chunks {
        let chunk = TestChunk::generated(index as u32);
        governor.begin_frame(0.0);
        // Each chunk batch is treated as one upload-sized unit of work.
        if governor.try_start_upload(0.0) {
            let result = mesh_chunk(&chunk);
            std::hint::black_box(result);
        }
    }
    start.elapsed().as_secs_f64() * 1000.0
}

/// Run all headless start-up stages, write them to a run log, and return the
/// measured times. The four file stages are measured before and after, plus
/// the save load and the first chunk batches.
pub fn run_headless_startup(
    assets_root: &Path,
    run_log_dir: &Path,
    language: &str,
    workers: usize,
) -> io::Result<(StartupBreakdown, RunLog, [StageLoad; 4], [StageLoad; 4], StageLoad, f64)> {
    let mut breakdown = StartupBreakdown::new();
    let mut log = RunLog::start(run_log_dir, &super::run_log::RunMeta::detect("startup-headless"));
    log.line("startup mode: headless (no window)");
    let platform = super::platform::current();
    let class = super::platform::DeviceClass::detect_default();
    let budget = super::platform::budget_for(class, platform.cores());
    log.line(format!("platform backend: {}", platform.name()));
    log.line(budget.summary());
    log.line(format!(
        "graphics backend plan: {}",
        super::render_backend::current_plan()
            .iter()
            .map(|api| api.name())
            .collect::<Vec<_>>()
            .join(", ")
    ));

    breakdown.begin("assets and registry (before)");
    log.step_started("assets and registry (before)");
    let groups = StartupGroups::collect(assets_root, language);
    let before = measure_before(&groups)?;
    breakdown.end("assets and registry (before)");
    log.step_finished("assets and registry (before)", breakdown.steps().last().map(|s| s.ms).unwrap_or(0.0));

    breakdown.begin("assets and registry (after)");
    log.step_started("assets and registry (after)");
    let (after, parsed, after_wall_ms) = measure_after_parsed(&groups, workers)?;
    log.line(format!(
        "registry parsed: {parsed} of {} RON files",
        after[0].files
    ));
    log.line(format!("after concurrent wall: {after_wall_ms:.2} ms"));
    breakdown.end("assets and registry (after)");
    log.step_finished(
        "assets and registry (after)",
        breakdown.steps().last().map(|s| s.ms).unwrap_or(0.0),
    );

    let names = ["assets (before, all languages)", "assets (after, chosen language)"];
    let all_stages = [
        ("registry files", before[0], after[0]),
        ("locale files", before[1], after[1]),
        ("texture files", before[2], after[2]),
        ("sound files", before[3], after[3]),
    ];
    for (name, before_stage, after_stage) in all_stages {
        log.line(before_stage.summary(&format!("{name} before")));
        log.line(after_stage.summary(&format!("{name} after")));
    }

    breakdown.begin("save load");
    log.step_started("save load");
    let temp_save_dir = run_log_dir.join("startup_stage_save_dir");
    fs::create_dir_all(&temp_save_dir)?;
    let save = measure_save_load(&temp_save_dir)?;
    let _ = fs::remove_dir_all(&temp_save_dir);
    breakdown.end("save load");
    log.line(save.summary("save load"));
    log.step_finished("save load", save.ms);

    breakdown.begin("first chunk batches");
    log.step_started("first chunk batches");
    let chunk_ms = measure_first_chunk_batches(6);
    let chunks = StageLoad {
        files: 6,
        bytes: 0,
        ms: chunk_ms,
    };
    breakdown.end("first chunk batches");
    log.line(chunks.summary("first chunk batches (6 chunks)"));
    log.step_finished("first chunk batches", chunk_ms);
    breakdown.record_ms("headless startup total", breakdown.elapsed_ms());

    log.line(format!("locale language: {language}"));
    log.line(format!("note: {}", names[1]));
    breakdown.write_to(&mut log);
    log.flush();
    Ok((breakdown, log, before, after, save, chunk_ms))
}
