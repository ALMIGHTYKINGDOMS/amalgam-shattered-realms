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
    io::{self, Cursor},
    sync::{Arc, OnceLock},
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

#[derive(Clone)]
struct StreamedOggSound(Arc<[u8]>);

impl FileAsset for OggSound {
    const EXTENSION: &'static str = "ogg";

    fn from_bytes(bytes: Cow<[u8]>) -> Result<Self, BoxedError> {
        let source = StaticSoundData::from_cursor(io::Cursor::new(bytes.into_owned()))?;
        Ok(OggSound(source))
    }
}

impl FileAsset for StreamedOggSound {
    const EXTENSION: &'static str = "ogg";

    fn from_bytes(bytes: Cow<[u8]>) -> Result<Self, BoxedError> {
        // Store the raw file contents to be streamed later
        Ok(StreamedOggSound(Arc::from(bytes)))
    }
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

/// Change the decoded-sound cache limit at runtime (Low memory halves it) and
/// evict the least recently used entries until the cache fits.
pub fn set_cache_limit_bytes(limit_bytes: usize) {
    let mut cache = sound_cache().lock().unwrap_or_else(|e| e.into_inner());
    cache.set_limit(limit_bytes.max(1024 * 1024));
}

impl SoundCache {
    fn set_limit(&mut self, limit_bytes: usize) {
        self.limit_bytes = limit_bytes;
        while self.bytes > self.limit_bytes {
            let Some(victim) = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, _)| k.clone())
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

/// Load a decoded sound effect through the bounded LRU cache, or a streamed
/// music file without caching it.
pub fn load_ogg(specifier: &str, streamed: bool) -> AnySoundData {
    if streamed {
        match StreamedOggSound::load_owned(specifier) {
            Ok(handle) => StreamingSoundData::from_cursor(Cursor::new(handle.0))
                .map_or_else(
                    |error| {
                        warn!(?error, "Error while creating streaming sound data");
                        AnySoundData::Static(OggSound::empty().0)
                    },
                    AnySoundData::Streaming,
                ),

            Err(error) => {
                warn!(?specifier, ?error, "Failed to load sound");
                AnySoundData::Static(OggSound::empty().0)
            },
        }
    } else {
        if let Some(sound) = sound_cache()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(specifier)
        {
            return AnySoundData::Static(sound.0);
        }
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
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn real_sfx_load_is_bounded() {
        clear_cache();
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
        assert!(stats.bytes <= stats.limit_bytes);
        let line = format!(
            "SOUND CACHE CUT: before={:.1} MiB ({} files decoded, unbounded) after={:.1} MiB ({} sounds, {} evictions, limit {} MiB), rss={:.1} MiB",
            stats.total_loaded_bytes as f64 / (1024.0 * 1024.0),
            loaded,
            stats.bytes as f64 / (1024.0 * 1024.0),
            stats.count,
            stats.evictions,
            stats.limit_bytes / (1024 * 1024),
            crate::memory_report::rss_bytes().unwrap_or(0) as f64 / (1024.0 * 1024.0),
        );
        info!("{line}");
        println!("{line}");
    }
}
