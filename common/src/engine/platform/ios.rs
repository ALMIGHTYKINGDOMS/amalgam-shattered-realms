//! iOS backend: clock, cores, data and cache folders.
//!
//! iOS apps run in a sandbox; the home folder is the app container. The
//! folders come from `IOS_HOME` (set by the app shell when it can ask the OS)
//! and fall back to the standard `Library/Application Support` and
//! `Library/Caches` folders under the current home. Standard library only, so
//! it compiles and is tested on desktop hosts too. No Objective-C or Swift
//! bridge is wired yet; that is noted in `docs/amalgam/ENGINE_PLATFORMS.md`.

use super::PlatformBackend;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct IosBackend;

fn home() -> PathBuf {
    match std::env::var("IOS_HOME") {
        Ok(value) if !value.is_empty() => PathBuf::from(value),
        _ => PathBuf::from("."),
    }
}

impl PlatformBackend for IosBackend {
    fn name(&self) -> &'static str {
        "ios"
    }

    fn now_ms(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    fn cores(&self) -> usize {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .max(1)
    }

    fn data_dir(&self, app: &str) -> PathBuf {
        home().join("Library/Application Support").join(app)
    }

    fn cache_dir(&self, app: &str) -> PathBuf {
        home().join("Library/Caches").join(app)
    }
}
