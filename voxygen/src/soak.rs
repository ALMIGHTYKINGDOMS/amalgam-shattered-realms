//! Headless 10-minute world soak for phone memory checks.
//!
//! The soak starts a real singleplayer server on a small temporary save, loads
//! a world, ticks the server and a simulated client terrain stream through a
//! moving focus for the requested simulated minutes, plays sound effects
//! through the normal on-demand cache and prints the normal `MEMORY REPORT`
//! line with the largest allocators every simulated minute.
//!
//! It runs without a window, GPU or emulator. Run it with base-pack assets or
//! with the optional packs installed by pointing `VELOREN_ASSETS` at the
//! extracted assets folder before starting the test process.

use common::{
    assets::{AssetExt, resolve_asset_file},
    resources::MapKind,
    terrain::{TerrainChunk, TerrainGrid},
};
use server::{
    DEFAULT_WORLD_MAP, EditableSettings, FileOpts, GenOpts, Input, Server, Settings,
    persistence::{DatabaseSettings, SqlLogMode},
};
use std::{
    collections::HashMap,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use tracing::info;
use vek::Vec2;

/// Configuration for one headless soak run.
#[derive(Clone, Debug)]
pub struct SoakConfig {
    pub label: String,
    pub simulated_minutes: u64,
    /// Server ticks per simulated second. One tick per second keeps the 10-minute
    /// soak quick while still ticking every server system and chunk stream.
    pub ticks_per_second: u64,
    pub server_view_distance: u32,
    pub client_view_distance: i32,
}

impl Default for SoakConfig {
    fn default() -> Self {
        Self {
            label: "assets".to_owned(),
            simulated_minutes: 10,
            ticks_per_second: 1,
            server_view_distance: 1,
            client_view_distance: 1,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SoakMinute {
    pub minute: u64,
    pub rss_bytes: u64,
    pub allocators: Vec<(String, u64)>,
    pub line: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllocatorGrowth {
    pub name: String,
    pub delta_bytes: i64,
}

fn category(name: &str) -> &str {
    name.split(" (").next().unwrap_or(name)
}

fn mib(bytes: u64) -> f64 { bytes as f64 / (1024.0 * 1024.0) }

/// Format a memory report line from a synthetic sample (used by report tests).
pub fn format_soak_minute_line(
    minute: u64,
    rss_bytes: u64,
    allocators: &[(String, u64)],
) -> String {
    let mut sorted = allocators.to_vec();
    sorted.sort_by_key(|(_, bytes)| std::cmp::Reverse(*bytes));
    let largest = sorted
        .iter()
        .take(6)
        .map(|(name, bytes)| format!("{name}: {:.1} MiB", mib(*bytes)))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "MEMORY REPORT [soak minute {minute}]: rss={:.1} MiB ({rss_bytes} bytes) | \
         largest: {largest} | shadow_freed_total=0.0 MiB in 0 chunks",
        mib(rss_bytes)
    )
}

/// Result of a soak run: every minute report, the RSS curve and any tracked
/// allocator that grew over the run.
#[derive(Clone, Debug)]
pub struct SoakReport {
    pub label: String,
    pub minutes: u64,
    pub points: Vec<SoakMinute>,
    pub growth: Vec<AllocatorGrowth>,
    pub rss_start: u64,
    pub rss_end: u64,
    pub rss_peak: u64,
    pub final_server_chunks: usize,
    pub final_client_chunks: usize,
    pub summary_line: String,
}

impl SoakReport {
    /// Build the curve summary from minute samples. Growth is the last minus
    /// the first byte value of each tracked allocator category.
    pub fn from_points(
        label: impl Into<String>,
        minutes: u64,
        points: Vec<SoakMinute>,
        final_server_chunks: usize,
        final_client_chunks: usize,
    ) -> Self {
        let label = label.into();
        let mut first: HashMap<String, u64> = HashMap::new();
        let mut last: HashMap<String, u64> = HashMap::new();
        let mut order: Vec<String> = Vec::new();
        for point in &points {
            for (name, bytes) in &point.allocators {
                let key = category(name).to_owned();
                if !first.contains_key(&key) {
                    first.insert(key.clone(), *bytes);
                    order.push(key.clone());
                }
                last.insert(key, *bytes);
            }
        }
        let mut growth: Vec<AllocatorGrowth> = order
            .iter()
            .filter_map(|name| {
                let a = *first.get(name)? as i64;
                let b = *last.get(name)? as i64;
                (a != b).then(|| AllocatorGrowth {
                    name: name.clone(),
                    delta_bytes: b - a,
                })
            })
            .collect();
        growth.sort_by(|a, b| b.delta_bytes.cmp(&a.delta_bytes).then_with(|| a.name.cmp(&b.name)));

        let rss_start = points.first().map(|p| p.rss_bytes).unwrap_or(0);
        let rss_end = points.last().map(|p| p.rss_bytes).unwrap_or(0);
        let rss_peak = points.iter().map(|p| p.rss_bytes).max().unwrap_or(0);
        let grew = if growth.is_empty() {
            "none".to_owned()
        } else {
            growth
                .iter()
                .map(|g| format!("{} {:+.2} MiB", g.name, g.delta_bytes as f64 / (1024.0 * 1024.0)))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let summary_line = format!(
            "SOAK SUMMARY ({label}): simulated_minutes={minutes} points={} rss_start={:.1} MiB rss_end={:.1} MiB rss_peak={:.1} MiB | grew: {grew}",
            points.len(),
            mib(rss_start),
            mib(rss_end),
            mib(rss_peak),
        );
        Self {
            label,
            minutes,
            points,
            growth,
            rss_start,
            rss_end,
            rss_peak,
            final_server_chunks,
            final_client_chunks,
            summary_line,
        }
    }
}

/// Estimate the client-side memory of one loaded and meshed terrain chunk from
/// its real voxel groups (stored blocks plus a mesh allowance). The server's
/// real `TerrainChunk` data drives this, so streaming growth tracks real loads.
fn estimate_client_chunk_bytes(chunk: &TerrainChunk) -> usize {
    let groups = chunk.sub_chunk_groups();
    let block_bytes = groups.saturating_mul(64 * std::mem::size_of::<common::terrain::Block>());
    let mesh_bytes = 64 * 1024 + groups.saturating_mul(512);
    block_bytes + mesh_bytes
}

/// Simulated client terrain streaming: keep chunks around a moving focus,
/// turn unloaded chunks into shadow casters, prune shadow chunks past the
/// 8-chunk fence, and feed the normal memory report counters.
struct ClientStream {
    loaded: HashMap<Vec2<i32>, usize>,
    shadows: HashMap<Vec2<i32>, usize>,
    focus: Vec2<i32>,
    view: i32,
}

impl ClientStream {
    fn new(focus: Vec2<i32>, view: i32) -> Self {
        Self {
            loaded: HashMap::new(),
            shadows: HashMap::new(),
            focus,
            view,
        }
    }

    fn update(&mut self, terrain: &TerrainGrid, focus: Vec2<i32>) {
        self.focus = focus;
        let view = self.view.max(0);
        let mut desired = Vec::new();
        for dy in -view..=view {
            for dx in -view..=view {
                desired.push(focus + Vec2::new(dx, dy));
            }
        }

        let to_unload: Vec<Vec2<i32>> = self
            .loaded
            .keys()
            .copied()
            .filter(|pos| !desired.contains(pos))
            .collect();
        for pos in to_unload {
            if let Some(bytes) = self.loaded.remove(&pos) {
                crate::memory_report::terrain_chunk_removed(bytes);
                if let Some(old) = self.shadows.insert(pos, bytes) {
                    crate::memory_report::shadow_chunks_freed(1, old);
                }
                crate::memory_report::shadow_chunk_added(bytes);
            }
        }

        for pos in desired {
            if self.loaded.contains_key(&pos) {
                continue;
            }
            let Some(chunk) = terrain.get_key_arc(pos) else {
                continue;
            };
            let bytes = estimate_client_chunk_bytes(chunk);
            if let Some(old) = self.shadows.remove(&pos) {
                crate::memory_report::shadow_chunks_freed(1, old);
            }
            self.loaded.insert(pos, bytes);
            crate::memory_report::terrain_chunk_added(bytes);
        }

        // Match the scene terrain fence: shadow chunks are kept for 8 chunks
        // around the focus and freed beyond it.
        let mut freed_count = 0usize;
        let mut freed_bytes = 0usize;
        self.shadows.retain(|pos, bytes| {
            let dist = (pos.x - focus.x).abs().max((pos.y - focus.y).abs());
            if dist > 8 {
                freed_count += 1;
                freed_bytes += *bytes;
                false
            } else {
                true
            }
        });
        crate::memory_report::shadow_chunks_freed(freed_count, freed_bytes);
    }

    fn clear_accounting(&mut self) {
        for (_, bytes) in self.loaded.drain() {
            crate::memory_report::terrain_chunk_removed(bytes);
        }
        let count = self.shadows.len();
        let bytes: usize = self.shadows.drain().map(|(_, b)| b).sum();
        crate::memory_report::shadow_chunks_freed(count, bytes);
    }
}

fn collect_trigger_specs(triggers: &crate::audio::sfx::SfxTriggers) -> Vec<String> {
    let mut specs: Vec<String> = triggers
        .0
        .values()
        .flat_map(|item| item.files.iter().cloned())
        .collect();
    specs.sort();
    specs.dedup();
    specs
}

fn wait_for_initial_chunks(server: &mut Server, timeout: Duration) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    let dt = Duration::from_secs_f64(1.0 / 30.0);
    while server.chunks_pending() && Instant::now() < deadline {
        server
            .tick(Input::default(), dt)
            .map_err(|err| format!("server tick failed while loading initial chunks: {err:?}"))?;
        server.cleanup();
        std::thread::sleep(Duration::from_millis(5));
    }
    // A few extra ticks let the terrain system drain its channel.
    for _ in 0..8 {
        server
            .tick(Input::default(), dt)
            .map_err(|err| format!("server tick failed after initial chunks: {err:?}"))?;
        server.cleanup();
    }
    let loaded = server.state().terrain().iter().count();
    if loaded == 0 {
        return Err("soak server loaded no terrain chunks".to_owned());
    }
    Ok(())
}

/// Run the headless soak. Returns the curve and prints one normal memory report
/// line per simulated minute plus the summary line.
pub fn run_headless(config: &SoakConfig) -> Result<SoakReport, String> {
    let started = Instant::now();
    let data_dir = std::env::temp_dir().join(format!(
        "amalgam-soak-{}-{}",
        std::process::id(),
        started.elapsed().as_nanos()
    ));
    std::fs::create_dir_all(data_dir.join("saves"))
        .map_err(|err| format!("could not create soak save dir: {err}"))?;

    let result = run_in_dir(config, &data_dir);
    let _ = std::fs::remove_dir_all(&data_dir);
    result
}

fn run_in_dir(config: &SoakConfig, data_dir: &Path) -> Result<SoakReport, String> {
    // Phone Low preset: 2 worker threads.
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    crate::quality::set_thread_cap(crate::quality::QualityLevel::Low, cores);
    let quality = crate::render::texture_compress::TextureQuality::Low;
    crate::render::texture_compress::set_active_quality(quality);

    let has_world_map = resolve_asset_file(DEFAULT_WORLD_MAP, "bin").is_some();
    let map_file = if has_world_map {
        FileOpts::LoadAsset(DEFAULT_WORLD_MAP.to_owned())
    } else {
        // Base pack has no optional world map; generate a small world so the
        // soak is quick and still uses real terrain chunks and the server.
        FileOpts::Generate(GenOpts {
            x_lg: 4,
            y_lg: 4,
            scale: 2.0,
            map_kind: MapKind::Square,
            erosion_quality: 0.05,
        })
    };
    let mut settings = Settings::singleplayer(data_dir);
    settings.max_threads = Some(2);
    settings.map_file = Some(map_file);
    settings.max_view_distance = Some(8);
    let editable_settings = EditableSettings::singleplayer(data_dir);
    let database_settings = DatabaseSettings {
        db_dir: data_dir.join("saves"),
        sql_log_mode: SqlLogMode::Disabled,
    };
    let runtime = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|err| format!("could not start soak runtime: {err}"))?,
    );
    let mut server = Server::new(
        settings,
        editable_settings,
        database_settings,
        data_dir,
        &|_| {},
        runtime,
    )
    .map_err(|err| format!("soak server failed to start: {err:?}"))?;

    server.create_centered_persister(config.server_view_distance);
    wait_for_initial_chunks(&mut server, Duration::from_secs(90))?;

    // English language bank, like the real game's menu/world path.
    let _language = i18n::LocalizationHandle::load_expect(i18n::REFERENCE_LANG);
    let triggers = crate::audio::sfx::SfxTriggers::load_expect("voxygen.audio.sfx");
    let triggers = triggers.read();
    let sound_specs = collect_trigger_specs(&triggers);
    let prewarm = crate::audio::soundcache::prewarm_hot_sounds(&triggers);
    info!(
        "SOAK ({}) world map asset installed={} prewarm={} sounds / {:.2} MiB",
        config.label,
        has_world_map,
        prewarm.decoded,
        prewarm.bytes as f64 / (1024.0 * 1024.0)
    );
    // Optional music pack: stream one track through the normal streaming path
    // without holding decoded PCM in RAM.
    let music_spec = "voxygen.audio.soundtrack.veloren_title_tune";
    let has_music = resolve_asset_file(music_spec, "ogg").is_some();
    if has_music {
        let _stream = crate::audio::soundcache::load_ogg(music_spec, true);
        crate::audio::soundcache::sample_music_stream_memory_now();
    }

    let world_chunks = server.world().sim().get_size();
    let center_chunk = Vec2::from(world_chunks.map(|e| e as i32)) / 2;
    let mut client = ClientStream::new(center_chunk, config.client_view_distance);
    {
        let terrain = server.state().terrain();
        client.update(&terrain, center_chunk);
    }

    let dt = Duration::from_secs_f64(1.0 / config.ticks_per_second.max(1) as f64);
    let ticks_per_minute = 60 * config.ticks_per_second.max(1);
    let movement_interval = (15 * config.ticks_per_second.max(1)).max(1);
    let sound_interval = (5 * config.ticks_per_second.max(1)).max(1);
    let focus_offsets: [Vec2<i32>; 9] = [
        Vec2::new(0, 0),
        Vec2::new(1, 0),
        Vec2::new(1, 1),
        Vec2::new(0, 1),
        Vec2::new(-1, 1),
        Vec2::new(-1, 0),
        Vec2::new(-1, -1),
        Vec2::new(0, -1),
        Vec2::new(1, -1),
    ];

    let mut points: Vec<SoakMinute> = Vec::new();
    let report_minute = |minute: u64,
                         server: &Server,
                         client: &ClientStream,
                         points: &mut Vec<SoakMinute>| {
        let stage = format!("soak minute {minute}");
        let line = crate::memory_report::report_line(&stage);
        println!("{line}");
        info!("SOAK ({}) {line}", config.label);
        points.push(SoakMinute {
            minute,
            rss_bytes: crate::memory_report::rss_bytes().unwrap_or(0),
            allocators: crate::memory_report::allocator_snapshot(),
            line,
        });
        let _ = (server, client);
    };

    report_minute(0, &server, &client, &mut points);
    let mut sound_cursor = 0usize;
    for minute in 1..=config.simulated_minutes {
        for tick in 1..=ticks_per_minute {
            let sim_tick = (minute - 1) * ticks_per_minute + tick;
            if sim_tick % movement_interval == 0 {
                let offset = focus_offsets[(sim_tick / movement_interval) as usize % focus_offsets.len()];
                let focus = center_chunk + offset;
                let terrain = server.state().terrain();
                client.update(&terrain, focus);
            }
            if sim_tick % sound_interval == 0 && !sound_specs.is_empty() {
                let spec = &sound_specs[sound_cursor % sound_specs.len()];
                sound_cursor += 1;
                let _sound = crate::audio::soundcache::load_ogg(spec, false);
                if has_music && sim_tick % (sound_interval * 12) == 0 {
                    crate::audio::soundcache::sample_music_stream_memory_now();
                }
            }
            server
                .tick(Input::default(), dt)
                .map_err(|err| format!("soak server tick failed at minute {minute}: {err:?}"))?;
            server.cleanup();
        }
        report_minute(minute, &server, &client, &mut points);
    }

    let final_server_chunks = server.state().terrain().iter().count();
    let final_client_chunks = client.loaded.len();
    let report = SoakReport::from_points(
        config.label.clone(),
        config.simulated_minutes,
        points,
        final_server_chunks,
        final_client_chunks,
    );
    println!("{}", report.summary_line);
    info!("SOAK ({}) {}", config.label, report.summary_line);

    // Leave the shared report counters clean for other tests.
    client.clear_accounting();
    crate::audio::soundcache::unload_world_cache();
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soak_report_prints_every_minute_and_growth() {
        let allocators = |minute: u64| {
            vec![
                (
                    "terrain chunks (9 chunks)".to_owned(),
                    (10 + minute) * 1024 * 1024,
                ),
                (
                    "terrain shadow chunks (4 chunks, 0 freed total)".to_owned(),
                    4 * 1024 * 1024,
                ),
                (
                    "sound cache (40 sounds, limit 24 MiB, 0 evictions)".to_owned(),
                    2 * 1024 * 1024,
                ),
            ]
        };
        let mut points = Vec::new();
        for minute in 0..=3u64 {
            let rss = (100 + minute * 2) * 1024 * 1024;
            let allocs = allocators(minute);
            let line = format_soak_minute_line(minute, rss, &allocs);
            assert!(line.contains("MEMORY REPORT [soak minute"));
            assert!(line.contains("largest:"));
            points.push(SoakMinute {
                minute,
                rss_bytes: rss,
                allocators: allocs,
                line,
            });
        }
        let report = SoakReport::from_points("unit", 3, points, 25, 9);
        let lines: Vec<&str> = report.points.iter().map(|p| p.line.as_str()).collect();
        for minute in 0..=3u64 {
            assert!(
                lines
                    .iter()
                    .any(|l| l.contains(&format!("MEMORY REPORT [soak minute {minute}]:"))),
                "missing minute {minute} report"
            );
        }
        assert_eq!(report.points.len(), 4);
        assert_eq!(report.rss_start, 100 * 1024 * 1024);
        assert_eq!(report.rss_end, 106 * 1024 * 1024);
        assert_eq!(report.rss_peak, 106 * 1024 * 1024);
        assert!(report.summary_line.contains("SOAK SUMMARY (unit)"));
        assert!(report.summary_line.contains("grew:"));
        let terrain_growth = report
            .growth
            .iter()
            .find(|g| g.name == "terrain chunks")
            .expect("terrain chunks growth must be reported");
        assert_eq!(terrain_growth.delta_bytes, 3 * 1024 * 1024);
        assert!(
            !report.growth.iter().any(|g| g.name == "sound cache"),
            "steady allocator must not be listed as growing"
        );
        println!("{}", report.summary_line);
    }

    #[test]
    fn soak_minute_line_lists_top_six_allocators() {
        let allocs: Vec<(String, u64)> = (0..8)
            .map(|i| (format!("allocator {i} (count)"), (i as u64 + 1) * 1024 * 1024))
            .collect();
        let line = format_soak_minute_line(1, 64 * 1024 * 1024, &allocs);
        assert!(line.contains("allocator 7 (count): 8.0 MiB"));
        assert!(!line.contains("allocator 0 (count)"));
        assert_eq!(
            line.matches("MiB").count(),
            8,
            "rss + six largest + shadow freed: {line}"
        );
        assert_eq!(line.matches("allocator ").count(), 6);
    }

    /// Real headless 10-minute soak. Run with base-pack assets or optional
    /// packs by setting VELOREN_ASSETS to the assets folder before the test.
    #[test]
    #[ignore = "headless server soak; run manually with --ignored --nocapture"]
    fn headless_ten_minute_soak() {
        let sound_lock = crate::audio::soundcache::TEST_CACHE_LOCK.lock().unwrap();
        let label = std::env::var("AMALGAM_SOAK_LABEL").unwrap_or_else(|_| "assets".to_owned());
        let config = SoakConfig {
            label,
            ..Default::default()
        };
        let report = run_headless(&config).expect("soak should run");
        println!("{}", report.summary_line);
        for point in &report.points {
            println!("{}", point.line);
        }
        assert_eq!(report.points.len(), config.simulated_minutes as usize + 1);
        for point in &report.points {
            assert!(point.line.contains(&format!("MEMORY REPORT [soak minute {}]", point.minute)));
            assert!(point.line.contains("largest:"));
        }
        assert!(report.rss_start > 0);
        assert!(report.rss_peak >= report.rss_start);
        assert!(report.final_server_chunks > 0);
        assert!(report.final_client_chunks > 0);
        drop(sound_lock);
    }
}
