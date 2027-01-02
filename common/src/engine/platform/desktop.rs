//! Desktop backend (Windows, Linux, macOS): clock, cores, data and cache
//! folders through environment variables and the standard library.

use super::PlatformBackend;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct DesktopBackend;

impl PlatformBackend for DesktopBackend {
    fn name(&self) -> &'static str {
        "desktop"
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
        if let Ok(dir) = std::env::var("AMALGAM_DATA_DIR") {
            if !dir.is_empty() {
                return PathBuf::from(dir).join(app);
            }
        }
        if cfg!(target_os = "windows") {
            if let Ok(appdata) = std::env::var("APPDATA") {
                return PathBuf::from(appdata).join(app);
            }
        } else if cfg!(target_os = "macos") {
            if let Ok(home) = std::env::var("HOME") {
                return PathBuf::from(home)
                    .join("Library/Application Support")
                    .join(app);
            }
        } else if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".local/share").join(app);
        }
        PathBuf::from(".amalgam").join(app)
    }

    fn cache_dir(&self, app: &str) -> PathBuf {
        if let Ok(dir) = std::env::var("AMALGAM_CACHE_DIR") {
            if !dir.is_empty() {
                return PathBuf::from(dir).join(app);
            }
        }
        if cfg!(target_os = "windows") {
            if let Ok(local) = std::env::var("LOCALAPPDATA") {
                return PathBuf::from(local).join(app).join("cache");
            }
        } else if cfg!(target_os = "macos") {
            if let Ok(home) = std::env::var("HOME") {
                return PathBuf::from(home).join("Library/Caches").join(app);
            }
        } else if let Ok(home) = std::env::var("XDG_CACHE_HOME") {
            return PathBuf::from(home).join(app);
        } else if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".cache").join(app);
        }
        PathBuf::from(".amalgam-cache").join(app)
    }
}
