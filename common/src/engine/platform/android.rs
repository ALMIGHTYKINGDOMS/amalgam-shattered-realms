//! Android backend: clock, cores, data and cache folders.
//!
//! The folders come from environment variables set by the Android app shell
//! (`ANDROID_DATA_DIR`, `ANDROID_CACHE_DIR`). When they are missing, the
//! default app sandbox paths for the package are used. This module uses only
//! the standard library, so it compiles and is tested on desktop hosts too.
//! JNI calls to get the paths from the Activity are not wired yet; that is
//! noted in `docs/amalgam/ENGINE_PLATFORMS.md`.

use super::PlatformBackend;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const PACKAGE: &str = "com.amalgam.shatteredrealms";
pub const DEFAULT_DATA_DIR: &str = "/data/user/0/com.amalgam.shatteredrealms/files";
pub const DEFAULT_CACHE_DIR: &str = "/data/user/0/com.amalgam.shatteredrealms/cache";

pub struct AndroidBackend;

impl PlatformBackend for AndroidBackend {
    fn name(&self) -> &'static str {
        "android"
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
        let base = std::env::var("ANDROID_DATA_DIR").unwrap_or_else(|_| DEFAULT_DATA_DIR.to_string());
        PathBuf::from(base).join(app)
    }

    fn cache_dir(&self, app: &str) -> PathBuf {
        let base =
            std::env::var("ANDROID_CACHE_DIR").unwrap_or_else(|_| DEFAULT_CACHE_DIR.to_string());
        PathBuf::from(base).join(app)
    }
}
