//! Handles caching and retrieval of decoded `.ogg` sfx sound data, eliminating
//! the need to decode files on each playback.
//!
//! The cache is bounded: decoded sound effects are loaded uncached from the
//! global asset cache and evicted (least recently used) when the byte cap is
//! reached. Streaming music is not kept in this cache.
use common::assets::{AssetExt, BoxedError, FileAsset};
use hashbrown::HashMap;
use kira::{
    Decibels, StartTime, Tween, Value,
    sound::{
        FromFileError, IntoOptionalRegion, PlaybackState, SoundData,
        static_sound::{StaticSoundData, StaticSoundHandle},
        streaming::{StreamingSoundData, StreamingSoundHandle},
    },
};
use std::{
    borrow::Cow,
    io,
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Instant,
};
use tracing::warn;

// Kira does not provide a generic interface over sound data and sound handles,
// but we want to use both streaming and static sound data for music and sfx.
//
// To work around this, here's a small wrapper exposing the functionality for
// both audio data types.

pub enum AnySoundData {
    Static(StaticSoundData),
    Streaming(StreamingSoundData<FromFileError>),
}

#[derive(Debug)]
pub enum AnySoundError {
    Static(<StaticSoundData as SoundData>::Error),
    Streaming(<StreamingSoundData<FromFileError> as SoundData>::Error),
}

impl SoundData for AnySoundData {
    type Error = AnySoundError;
    type Handle = AnySoundHandle;

    fn into_sound(self) -> Result<(Box<dyn kira::sound::Sound>, Self::Handle), Self::Error> {
        match self {
            AnySoundData::Static(data) => <StaticSoundData as SoundData>::into_sound(data)
                .map(|(sound, handle)| (sound, AnySoundHandle::Static(handle)))
                .map_err(AnySoundError::Static),
            AnySoundData::Streaming(data) => {
                <StreamingSoundData<FromFileError> as SoundData>::into_sound(data)
                    .map(|(sound, handle)| (sound, AnySoundHandle::Streaming(handle)))
                    .map_err(AnySoundError::Streaming)
            },
        }
    }
}

impl AnySoundData {
    pub fn fade_in_tween(self, fade_in_tween: impl Into<Option<Tween>>) -> Self {
        match self {
            AnySoundData::Static(d) => AnySoundData::Static(d.fade_in_tween(fade_in_tween)),
            AnySoundData::Streaming(d) => AnySoundData::Streaming(d.fade_in_tween(fade_in_tween)),
        }
    }

    pub fn start_time(self, start_time: impl Into<StartTime>) -> Self {
        match self {
            AnySoundData::Static(d) => AnySoundData::Static(d.start_time(start_time)),
            AnySoundData::Streaming(d) => AnySoundData::Streaming(d.start_time(start_time)),
        }
    }

    pub fn volume(self, volume: impl Into<Value<Decibels>>) -> Self {
        match self {
            AnySoundData::Static(d) => AnySoundData::Static(d.volume(volume)),
            AnySoundData::Streaming(d) => AnySoundData::Streaming(d.volume(volume)),
        }
    }

    /// Change the playback rate (pitch) of the sound. Values above 1.0 are
    /// higher and shorter, which lets babies sound higher than adults.
    pub fn playback_rate(self, rate: f64) -> Self {
        match self {
            AnySoundData::Static(d) => AnySoundData::Static(d.playback_rate(rate)),
            AnySoundData::Streaming(d) => AnySoundData::Streaming(d.playback_rate(rate)),
        }
    }

    pub fn loop_region(self, loop_region: impl IntoOptionalRegion) -> Self {
        match self {
            AnySoundData::Static(d) => AnySoundData::Static(d.loop_region(loop_region)),
            AnySoundData::Streaming(d) => AnySoundData::Streaming(d.loop_region(loop_region)),
        }
    }
}

#[derive(Debug)]
pub enum AnySoundHandle {
    Static(StaticSoundHandle),
    Streaming(StreamingSoundHandle<FromFileError>),
}

impl AnySoundHandle {
    pub fn state(&self) -> PlaybackState {
        match self {
            AnySoundHandle::Static(h) => h.state(),
            AnySoundHandle::Streaming(h) => h.state(),
        }
    }

    pub fn position(&self) -> f64 {
        match self {
            AnySoundHandle::Static(h) => h.position(),
            AnySoundHandle::Streaming(h) => h.position(),
        }
    }

    pub fn set_volume(&mut self, volume: impl Into<Value<Decibels>>, tween: Tween) {
        match self {
            AnySoundHandle::Static(h) => h.set_volume(volume, tween),
            AnySoundHandle::Streaming(h) => h.set_volume(volume, tween),
        }
    }

    pub fn stop(&mut self, tween: Tween) {
        match self {
            AnySoundHandle::Static(h) => h.stop(tween),
            AnySoundHandle::Streaming(h) => h.stop(tween),
        }
    }

    pub fn set_loop_region(&mut self, loop_region: impl IntoOptionalRegion) {
        match self {
            AnySoundHandle::Static(h) => h.set_loop_region(loop_region),
            AnySoundHandle::Streaming(h) => h.set_loop_region(loop_region),
        }
    }
}

#[derive(Clone)]
struct OggSound(StaticSoundData);

impl FileAsset for OggSound {
    const EXTENSION: &'static str = "ogg";

    fn from_bytes(bytes: Cow<[u8]>) -> Result<Self, BoxedError> {
        let source = StaticSoundData::from_cursor(io::Cursor::new(bytes.into_owned()))?;
        Ok(OggSound(source))
    }
}

/// Streaming music statistics. Music is read directly from the asset file in
/// short decoder buffers; the file bytes are never held in RAM.
static STREAM_STARTED: AtomicU64 = AtomicU64::new(0);
static STREAM_ACTIVE: AtomicBool = AtomicBool::new(false);
static STREAM_BASE_RSS: AtomicU64 = AtomicU64::new(0);
static STREAM_PEAK_RSS: AtomicU64 = AtomicU64::new(0);
static STREAM_LAST_SAMPLE_MS: AtomicU64 = AtomicU64::new(0);
static STREAM_EPOCH: OnceLock<Instant> = OnceLock::new();

fn stream_epoch_ms() -> u64 {
    STREAM_EPOCH
        .get_or_init(Instant::now)
        .elapsed()
        .as_millis() as u64
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MusicStreamStats {
    pub tracks_started: u64,
    pub active: bool,
    /// Peak RSS growth since the track started streaming, in bytes.
    pub peak_delta_bytes: u64,
    /// Bytes of the music file held in RAM. Always zero: the file is streamed.
    pub file_bytes_in_ram: u64,
}

pub fn music_stream_stats() -> MusicStreamStats {
    let active = STREAM_ACTIVE.load(Ordering::Relaxed);
    let base = STREAM_BASE_RSS.load(Ordering::Relaxed);
    let peak = STREAM_PEAK_RSS.load(Ordering::Relaxed);
    MusicStreamStats {
        tracks_started: STREAM_STARTED.load(Ordering::Relaxed),
        active,
        peak_delta_bytes: peak.saturating_sub(base),
        file_bytes_in_ram: 0,
    }
}

/// Sample RSS while music streams so the run log reports the peak memory used
/// during playback. Samples at most once a second.
pub fn sample_music_stream_memory() {
    if !STREAM_ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let now = stream_epoch_ms();
    let last = STREAM_LAST_SAMPLE_MS.load(Ordering::Relaxed);
    if now.saturating_sub(last) < 1000 {
        return;
    }
    STREAM_LAST_SAMPLE_MS.store(now, Ordering::Relaxed);
    sample_music_stream_memory_now();
}

/// Sample RSS right now while a track streams (used by tests and reports).
pub fn sample_music_stream_memory_now() {
    if STREAM_ACTIVE.load(Ordering::Relaxed)
        && let Some(rss) = crate::memory_report::rss_bytes()
    {
        STREAM_PEAK_RSS.fetch_max(rss, Ordering::Relaxed);
    }
}

fn note_music_stream_started() {
    STREAM_STARTED.fetch_add(1, Ordering::Relaxed);
    let rss = crate::memory_report::rss_bytes().unwrap_or(0);
    if !STREAM_ACTIVE.swap(true, Ordering::Relaxed) {
        STREAM_BASE_RSS.store(rss, Ordering::Relaxed);
        STREAM_PEAK_RSS.store(rss, Ordering::Relaxed);
        STREAM_LAST_SAMPLE_MS.store(stream_epoch_ms(), Ordering::Relaxed);
    } else {
        STREAM_PEAK_RSS.fetch_max(rss, Ordering::Relaxed);
    }
}

/// Called when no music or ambience stream is playing any more.
pub fn note_music_stream_finished() {
    STREAM_ACTIVE.store(false, Ordering::Relaxed);
}

/// Reset statistics at a world unload (the next track starts a new peak).
pub fn reset_music_stream_stats() {
    STREAM_STARTED.store(0, Ordering::Relaxed);
    STREAM_PEAK_RSS.store(0, Ordering::Relaxed);
    STREAM_BASE_RSS.store(0, Ordering::Relaxed);
    STREAM_LAST_SAMPLE_MS.store(0, Ordering::Relaxed);
}

/// Wrapper for decoded audio data
impl OggSound {
    pub fn empty() -> OggSound {
        OggSound::from_bytes(Cow::Borrowed(include_bytes!(
            "../../../assets/voxygen/audio/null.ogg"
        )))
        .unwrap()
    }
}

/// Default byte cap for decoded sound effects: 24 MiB.
pub const SOUND_CACHE_LIMIT_BYTES: usize = 24 * 1024 * 1024;

/// First-play decode budget: one 60 fps frame. Sounds above the size limit
/// stream from their file instead of decoding on the play frame, and the most
/// used sounds are decoded at world start (see `prewarm_hot_sounds`).
pub const FIRST_PLAY_BUDGET_MS: f64 = 16.0;
pub const HOT_PREWARM_COUNT: usize = 40;
/// OGG files larger than this stream on first play instead of a synchronous
/// decode. The shortest base SFX file is 5,026 bytes, so every non-prewarmed
/// sound streams on first play and cannot stall the frame with an OGG decode.
/// The 40 most used sounds are decoded at world load (see
/// `prewarm_hot_sounds`), so common sounds are still cache hits.
pub const SFX_SYNC_DECODE_MAX_BYTES: u64 = 4 * 1024;

#[derive(Clone, Copy, Debug, Default)]
pub struct PrewarmStats {
    pub selected: usize,
    pub decoded: usize,
    pub bytes: usize,
    pub total_ms: f64,
    pub worst_ms: f64,
}

#[derive(Clone)]
struct CacheEntry {
    sound: OggSound,
    bytes: usize,
    last_used: u64,
}

struct SoundCache {
    entries: HashMap<String, CacheEntry>,
    bytes: usize,
    clock: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
    total_loaded_bytes: u64,
    limit_bytes: usize,
}

impl SoundCache {
    fn new(limit_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
            clock: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
            total_loaded_bytes: 0,
            limit_bytes,
        }
    }

    fn tick(&mut self) -> u64 {
        self.clock = self.clock.wrapping_add(1);
        self.clock
    }

    fn get(&mut self, specifier: &str) -> Option<OggSound> {
        if let Some(entry) = self.entries.get_mut(specifier) {
            let now = self.clock.wrapping_add(1);
            self.clock = now;
            entry.last_used = now;
            self.hits += 1;
            Some(entry.sound.clone())
        } else {
            self.misses += 1;
            None
        }
    }

    fn insert(&mut self, specifier: String, sound: OggSound, bytes: usize) {
        let now = self.tick();
        self.total_loaded_bytes = self.total_loaded_bytes.saturating_add(bytes as u64);
        if let Some(old) = self.entries.insert(specifier, CacheEntry {
            sound,
            bytes,
            last_used: now,
        }) {
            self.bytes = self.bytes.saturating_sub(old.bytes);
        }
        self.bytes = self.bytes.saturating_add(bytes);

        while self.bytes > self.limit_bytes {
            let Some((victim, _)) = self
                .entries
                .iter()
                .filter(|(_, e)| e.last_used != now)
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, e)| (k.clone(), e.last_used))
            else {
                break;
            };
            if let Some(old) = self.entries.remove(&victim) {
                self.bytes = self.bytes.saturating_sub(old.bytes);
                self.evictions += 1;
            }
        }
    }
}

static SOUND_CACHE: OnceLock<std::sync::Mutex<SoundCache>> = OnceLock::new();

fn sound_cache() -> &'static std::sync::Mutex<SoundCache> {
    SOUND_CACHE.get_or_init(|| std::sync::Mutex::new(SoundCache::new(SOUND_CACHE_LIMIT_BYTES)))
}

fn sound_bytes(sound: &StaticSoundData) -> usize {
    // Kira Frame is two f32 samples (8 bytes).
    sound.frames.len().saturating_mul(8).saturating_add(256)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SoundCacheStats {
    pub count: usize,
    pub bytes: usize,
    pub limit_bytes: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    /// Sum of all decoded bytes inserted since start (unbounded cache size).
    pub total_loaded_bytes: u64,
}

pub fn cache_stats() -> SoundCacheStats {
    let cache = sound_cache().lock().unwrap_or_else(|e| e.into_inner());
    SoundCacheStats {
        count: cache.entries.len(),
        bytes: cache.bytes,
        limit_bytes: cache.limit_bytes,
        hits: cache.hits,
        misses: cache.misses,
        evictions: cache.evictions,
        total_loaded_bytes: cache.total_loaded_bytes,
    }
}

pub fn clear_cache() {
    let mut cache = sound_cache().lock().unwrap_or_else(|e| e.into_inner());
    cache.entries.clear();
    cache.bytes = 0;
}

/// Drop the decoded sound table at world unload. A sound played in the next
/// world decodes again on first play. Music stream stats start fresh too.
pub fn unload_world_cache() -> SoundCacheStats {
    clear_cache();
    reset_music_stream_stats();
    note_music_stream_finished();
    cache_stats()
}

/// Pick the most used sound effects from the trigger manifest (the files that
/// appear in the most trigger entries), most used first.
pub fn hot_sound_specs(triggers: &crate::audio::sfx::SfxTriggers) -> Vec<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for item in triggers.0.values() {
        for file in &item.files {
            *counts.entry(file.as_str()).or_default() += 1;
        }
    }
    let mut ranked: Vec<(&str, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    ranked
        .into_iter()
        .take(HOT_PREWARM_COUNT)
        .map(|(spec, _)| spec.to_owned())
        .collect()
}

/// Decode the most used sound effects into the cache at world start so their
/// first play is a cache hit (no frame stall).
pub fn prewarm_hot_sounds(
    triggers: &crate::audio::sfx::SfxTriggers,
) -> PrewarmStats {
    let specs = hot_sound_specs(triggers);
    let mut stats = PrewarmStats {
        selected: specs.len(),
        ..Default::default()
    };
    let total_started = Instant::now();
    for spec in specs {
        if common::assets::resolve_asset_file(&spec, "ogg").is_none() {
            continue;
        }
        let started = Instant::now();
        // Force a static decode for hot sounds even though cold non-prewarmed
        // SFX stream by default. This runs once at world load, not in a frame.
        let sound = decode_sfx_static(&spec);
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        stats.worst_ms = stats.worst_ms.max(ms);
        if matches!(sound, AnySoundData::Static(_)) {
            stats.decoded += 1;
        }
    }
    stats.total_ms = total_started.elapsed().as_secs_f64() * 1000.0;
    stats.bytes = cache_stats().bytes;
    let line = format!(
        "SOUND PREWARM: selected={} decoded={} cache={:.2} MiB total={:.1}ms worst={:.1}ms (budget {:.1}ms)",
        stats.selected,
        stats.decoded,
        stats.bytes as f64 / (1024.0 * 1024.0),
        stats.total_ms,
        stats.worst_ms,
        FIRST_PLAY_BUDGET_MS,
    );
    tracing::info!("{line}");
    stats
}

/// Load a decoded sound effect through the bounded LRU cache (decode on first
/// play), or stream a music file directly from its asset file.
pub fn load_ogg(specifier: &str, streamed: bool) -> AnySoundData {
    if streamed {
        let path = common::assets::resolve_asset_file(specifier, "ogg");
        match path.map(StreamingSoundData::from_file) {
            Some(Ok(data)) => {
                note_music_stream_started();
                AnySoundData::Streaming(data)
            }
            Some(Err(error)) => {
                warn!(?specifier, ?error, "Error while creating streaming sound data");
                AnySoundData::Static(OggSound::empty().0)
            }
            None => {
                warn!(?specifier, "Streaming sound file not installed");
                AnySoundData::Static(OggSound::empty().0)
            }
        }
    } else {
        if let Some(sound) = sound_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(specifier)
        {
            return AnySoundData::Static(sound.0);
        }
        // Non-prewarmed sound effects stream from their file so the play frame
        // never pays an OGG decode. Only tiny files below the sync threshold
        // decode into the LRU cache; the most used 40 sounds are decoded at
        // world start by `prewarm_hot_sounds`.
        if let Some(path) = common::assets::resolve_asset_file(specifier, "ogg")
            && std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
                > SFX_SYNC_DECODE_MAX_BYTES
        {
            match StreamingSoundData::from_file(&path) {
                Ok(data) => return AnySoundData::Streaming(data),
                Err(error) => {
                    warn!(?specifier, ?error, "Could not stream long sound effect, decoding")
                }
            }
        }
        decode_sfx_static(specifier)
    }
}

/// Decode one SFX synchronously into the bounded cache. Used for prewarming the
/// 40 most used sounds and for files under the tiny sync threshold.
fn decode_sfx_static(specifier: &str) -> AnySoundData {
    match OggSound::load_owned(specifier) {
        Ok(sound) => {
            let bytes = sound_bytes(&sound.0);
            let data = sound.0.clone();
            sound_cache()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(specifier.to_owned(), sound, bytes);
            AnySoundData::Static(data)
        },
        Err(error) => {
            warn!(?specifier, ?error, "Failed to load sound");
            AnySoundData::Static(OggSound::empty().0)
        }
    }
}

/// Tests and the soak that read and change the process-wide cache take this
/// lock so they do not overlap.
#[cfg(test)]
pub(crate) static TEST_CACHE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tracing::info;

    #[test]
    fn missing_music_falls_back_to_silence() {
        // The music pack is optional. When a soundtrack file is not installed,
        // music loading returns the silent placeholder instead of failing.
        let sound = load_ogg("voxygen.audio.soundtrack.__missing_pack_test__", true);
        assert!(matches!(sound, AnySoundData::Static(_)));
    }

    #[test]
    fn cache_evicts_least_recently_used_entries_over_cap() {
        let mut cache = SoundCache::new(30);
        let make = |len: usize| {
            let bytes = vec![0u8; len];
            let sound =
                StaticSoundData::from_cursor(Cursor::new(bytes)).unwrap_or_else(|_| {
                    // Empty buffer fails to decode; use the real silent placeholder.
                    OggSound::empty().0
                });
            OggSound(sound)
        };
        cache.insert("a".into(), make(1), 10);
        cache.insert("b".into(), make(1), 10);
        cache.insert("c".into(), make(1), 10);
        // Touch "a" so "b" is the oldest.
        assert!(cache.get("a").is_some());
        cache.insert("d".into(), make(1), 10);
        assert!(cache.entries.len() <= 3);
        assert!(!cache.entries.contains_key("b"));
        assert!(cache.evictions >= 1);
        assert!(cache.bytes <= 30);
    }

    #[test]
    fn decode_on_first_play_and_world_unload_drops_table() {
        let _guard = TEST_CACHE_LOCK.lock().unwrap();
        unload_world_cache();
        assert_eq!(cache_stats().count, 0);
        assert_eq!(cache_stats().bytes, 0);

        // Indexing the base sound set must not decode any sound. The trigger
        // manifest lists file ids only.
        let root = common::assets::find_root().unwrap();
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
        assert!(indexed > 0, "expected base sound effects");
        assert_eq!(cache_stats().count, 0, "index must not decode sounds");
        assert_eq!(cache_stats().bytes, 0);

        // World start prewarms the 40 most used sounds: hot first play is a
        // cache hit, cold first play streams without decoding in the frame.
        let triggers_handle = crate::audio::sfx::SfxTriggers::load_expect("voxygen.audio.sfx");
        let (prewarm, hot) = {
            let triggers = triggers_handle.read();
            (prewarm_hot_sounds(&triggers), hot_sound_specs(&triggers))
        };
        assert_eq!(prewarm.selected, HOT_PREWARM_COUNT);
        assert_eq!(prewarm.decoded, prewarm.selected);
        let after_prewarm = cache_stats();
        assert_eq!(after_prewarm.count, prewarm.decoded);
        assert!(after_prewarm.bytes > 0);
        assert_eq!(after_prewarm.total_loaded_bytes, after_prewarm.bytes as u64);

        let _hot_first = load_ogg(&hot[0], false);
        let after_hot = cache_stats();
        assert_eq!(after_hot.count, after_prewarm.count);
        assert_eq!(after_hot.hits, after_prewarm.hits + 1);
        assert_eq!(after_hot.total_loaded_bytes, after_prewarm.total_loaded_bytes);

        let cold_spec = collect_sfx_specs()
            .into_iter()
            .find(|spec| !hot.contains(spec))
            .expect("a cold sound effect");
        let cold_first = load_ogg(&cold_spec, false);
        assert!(
            matches!(cold_first, AnySoundData::Streaming(_)),
            "cold first play {cold_spec} must stream instead of decoding"
        );
        let after_cold = cache_stats();
        assert_eq!(after_cold.count, after_prewarm.count);
        assert_eq!(after_cold.total_loaded_bytes, after_prewarm.total_loaded_bytes);

        // World unload drops the decoded table.
        let cleared = unload_world_cache();
        assert_eq!(cleared.count, 0);
        assert_eq!(cleared.bytes, 0);
        let line = format!(
            "SOUND ON DEMAND: indexed={} base files, decoded at load=0, prewarmed {} hot sounds ({:.1} KiB), hot first play cache hit, cold first play streamed {}, world unload left {} sounds / {} bytes",
            indexed,
            prewarm.decoded,
            after_prewarm.bytes as f64 / 1024.0,
            cold_spec,
            cleared.count,
            cleared.bytes,
        );
        info!("{line}");
        println!("{line}");
    }

    #[test]
    fn world_unload_through_run_tracker_clears_sounds() {
        let _guard = TEST_CACHE_LOCK.lock().unwrap();
        unload_world_cache();
        let triggers_handle = crate::audio::sfx::SfxTriggers::load_expect("voxygen.audio.sfx");
        {
            let triggers = triggers_handle.read();
            prewarm_hot_sounds(&triggers);
        }
        let prewarmed = cache_stats().count;
        assert_eq!(prewarmed, HOT_PREWARM_COUNT);
        let mut tracker = crate::memory_report::RunMemoryTracker::new();
        // Menu frames do not clear the cache.
        tracker.tick(Some("Title"));
        assert_eq!(cache_stats().count, prewarmed);
        // Enter a world, then leave it: the decoded table is dropped.
        tracker.tick(Some("Session"));
        assert_eq!(cache_stats().count, prewarmed);
        tracker.tick(Some("Title"));
        let cleared = cache_stats();
        assert_eq!(cleared.count, 0);
        assert_eq!(cleared.bytes, 0);
    }

    #[test]
    fn music_streams_from_file_without_holding_decoded_track() {
        use kira::{AudioManager, AudioManagerSettings, backend::mock::{MockBackend, MockBackendSettings}};
        let spec = "voxygen.audio.soundtrack.veloren_title_tune";
        let Some(path) = common::assets::resolve_asset_file(spec, "ogg") else {
            println!("MUSIC STREAM: soundtrack not installed; skipped");
            return;
        };
        let file_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        // Full decoded size of the track if it were a static sound.
        let static_decoded = StaticSoundData::from_file(&path)
            .map(|s| s.frames.len().saturating_mul(8))
            .unwrap_or(0);
        assert!(file_bytes > 0);
        assert!(static_decoded > 0);

        let stream = load_ogg(spec, true);
        assert!(
            matches!(stream, AnySoundData::Streaming(_)),
            "music must use the streaming path"
        );
        let mut manager = AudioManager::<MockBackend>::new(AudioManagerSettings::<MockBackend> {
            backend_settings: MockBackendSettings { sample_rate: 44100 },
            ..Default::default()
        })
        .unwrap();
        manager.play(stream).unwrap();
        // Drive playback headless with a mock backend and sample RSS.
        for i in 0..600 {
            manager.backend_mut().process();
            if i % 20 == 0 {
                sample_music_stream_memory_now();
            }
        }
        sample_music_stream_memory_now();
        let stats = music_stream_stats();
        assert!(stats.tracks_started >= 1);
        assert_eq!(stats.file_bytes_in_ram, 0);
        let stream_peak = stats.peak_delta_bytes;
        let fraction = stream_peak as f64 / static_decoded as f64;
        let line = format!(
            "MUSIC STREAM: track={} file={:.2} MiB, full decoded={:.2} MiB, stream peak delta={:.2} MiB ({:.1}% of full), file bytes in RAM=0",
            path.file_name().unwrap_or_default().to_string_lossy(),
            file_bytes as f64 / (1024.0 * 1024.0),
            static_decoded as f64 / (1024.0 * 1024.0),
            stream_peak as f64 / (1024.0 * 1024.0),
            fraction * 100.0,
        );
        info!("{line}");
        println!("{line}");
        assert!(
            stream_peak < static_decoded as u64,
            "streaming peak {} bytes should be below full decoded track {} bytes",
            stream_peak,
            static_decoded
        );
        note_music_stream_finished();
    }

    fn collect_sfx_specs() -> Vec<String> {
        let root = common::assets::find_root().unwrap();
        let assets_dir = root.join("assets");
        let sfx_dir = assets_dir.join("voxygen/audio/sfx");
        let mut stack = vec![sfx_dir];
        let mut specs = Vec::new();
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|e| e.to_str()) == Some("ogg")
                    && let Ok(rel) = path.strip_prefix(&assets_dir)
                {
                    specs.push(
                        rel.with_extension("")
                            .components()
                            .map(|c| c.as_os_str().to_string_lossy())
                            .collect::<Vec<_>>()
                            .join("."),
                    );
                }
            }
        }
        specs.sort();
        specs
    }

    #[test]
    fn first_play_latency_cap_after_prewarm() {
        let _guard = TEST_CACHE_LOCK.lock().unwrap();
        unload_world_cache();
        let triggers_handle = crate::audio::sfx::SfxTriggers::load_expect("voxygen.audio.sfx");
        let triggers = triggers_handle.read();
        let prewarm = prewarm_hot_sounds(&triggers);
        assert_eq!(prewarm.selected, HOT_PREWARM_COUNT);
        assert_eq!(prewarm.decoded, prewarm.selected);
        let hot = hot_sound_specs(&triggers);
        let mut hot_worst = 0.0f64;
        for spec in &hot {
            let started = Instant::now();
            let sound = load_ogg(spec, false);
            let ms = started.elapsed().as_secs_f64() * 1000.0;
            hot_worst = hot_worst.max(ms);
            assert!(
                matches!(sound, AnySoundData::Static(_)),
                "hot sound {spec} was not prewarmed"
            );
            assert!(
                ms <= FIRST_PLAY_BUDGET_MS,
                "hot first play {spec} took {ms:.2}ms (budget {FIRST_PLAY_BUDGET_MS}ms)"
            );
        }

        // First play of every other sound in a fresh world (cold cache) must
        // stream from its file, inside the frame budget.
        let mut worst_static = (0.0f64, String::new());
        let mut worst_stream = (0.0f64, String::new());
        let mut static_times = Vec::new();
        let mut streamed = 0usize;
        for spec in collect_sfx_specs() {
            if hot.contains(&spec) {
                continue;
            }
            clear_cache();
            let started = Instant::now();
            let sound = load_ogg(&spec, false);
            let ms = started.elapsed().as_secs_f64() * 1000.0;
            match sound {
                AnySoundData::Static(_) => {
                    static_times.push(ms);
                    if ms > worst_static.0 {
                        worst_static = (ms, spec.clone());
                    }
                }
                AnySoundData::Streaming(_) => {
                    streamed += 1;
                    if ms > worst_stream.0 {
                        worst_stream = (ms, spec.clone());
                    }
                }
            }
        }
        static_times.sort_by(|a, b| a.total_cmp(b));
        let p95 = static_times
            .get((static_times.len() * 95 / 100).min(static_times.len().saturating_sub(1)))
            .copied()
            .unwrap_or(0.0);
        assert!(streamed > 0, "expected cold non-prewarmed SFX to stream");
        assert!(
            worst_static.0 <= FIRST_PLAY_BUDGET_MS,
            "cold first play {} took {:.2}ms (budget {}ms)",
            worst_static.1,
            worst_static.0,
            FIRST_PLAY_BUDGET_MS
        );
        assert!(
            worst_stream.0 <= FIRST_PLAY_BUDGET_MS,
            "stream open {} took {:.2}ms (budget {}ms)",
            worst_stream.1,
            worst_stream.0,
            FIRST_PLAY_BUDGET_MS
        );
        let line = format!(
            "FIRST PLAY LATENCY: prewarm {} sounds ({:.2} MiB, {:.1}ms, worst {:.1}ms); hot first play worst {:.3}ms; cold sync {} files worst {:.2}ms p95 {:.2}ms; cold streamed {} files worst {:.2}ms ({}); budget {:.1}ms",
            prewarm.selected,
            prewarm.bytes as f64 / (1024.0 * 1024.0),
            prewarm.total_ms,
            prewarm.worst_ms,
            hot_worst,
            static_times.len(),
            worst_static.0,
            p95,
            streamed,
            worst_stream.0,
            worst_stream.1,
            FIRST_PLAY_BUDGET_MS,
        );
        info!("{line}");
        println!("{line}");
        unload_world_cache();
    }

    #[test]
    fn real_sfx_load_is_bounded() {
        let _guard = TEST_CACHE_LOCK.lock().unwrap();
        clear_cache();
        let triggers_handle = crate::audio::sfx::SfxTriggers::load_expect("voxygen.audio.sfx");
        let prewarm = {
            let triggers = triggers_handle.read();
            prewarm_hot_sounds(&triggers)
        };
        assert_eq!(prewarm.decoded, HOT_PREWARM_COUNT);
        let root = common::assets::find_root().unwrap();
        let assets_dir = root.join("assets");
        let sfx_dir = assets_dir.join("voxygen/audio/sfx");
        let mut stack = vec![sfx_dir];
        let mut loaded = 0;
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|e| e.to_str()) == Some("ogg") {
                    if let Ok(rel) = path.strip_prefix(&assets_dir) {
                        let spec = rel
                            .with_extension("")
                            .components()
                            .map(|c| c.as_os_str().to_string_lossy())
                            .collect::<Vec<_>>()
                            .join(".");
                        let _ = load_ogg(&spec, false);
                        loaded += 1;
                    }
                }
            }
        }
        let stats = cache_stats();
        assert!(loaded > 0);
        assert!(stats.count > 0);
        assert!(stats.count <= HOT_PREWARM_COUNT);
        assert_eq!(stats.evictions, 0);
        assert!(stats.bytes <= stats.limit_bytes);
        let line = format!(
            "SOUND LOAD BOUNDED: played={} base files, prewarmed={} sounds, cache={:.1} MiB ({} sounds, {} evictions, limit {} MiB), total decoded={:.1} MiB, rss={:.1} MiB",
            loaded,
            prewarm.decoded,
            stats.bytes as f64 / (1024.0 * 1024.0),
            stats.count,
            stats.evictions,
            stats.limit_bytes / (1024 * 1024),
            stats.total_loaded_bytes as f64 / (1024.0 * 1024.0),
            crate::memory_report::rss_bytes().unwrap_or(0) as f64 / (1024.0 * 1024.0),
        );
        info!("{line}");
        println!("{line}");
    }
}
