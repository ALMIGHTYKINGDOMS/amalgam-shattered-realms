//! Platform interface for the three OS touches the engine used directly:
//! the clock, the thread count, and the application data folders.
//!
//! Each OS has a small backend module (`desktop`, `android`, `ios`). The rest
//! of the engine talks to the `PlatformBackend` trait only. The backends are
//! plain Rust and compile on every host, so the interface is tested headless
//! on the build machine even for backends that are not selected there.
//!
//! Device classes and their budgets (frame time, memory, thread count) live
//! here too. Worker threads are always sized from the core count, never from a
//! fixed number.

pub mod android;
pub mod desktop;
pub mod ios;

use std::path::PathBuf;

/// One OS touch point group. All methods are safe from any thread.
pub trait PlatformBackend: Send + Sync {
    /// Short backend name for logs: `desktop`, `android`, `ios`.
    fn name(&self) -> &'static str;
    /// Milliseconds since the Unix epoch. Used for log stamps.
    fn now_ms(&self) -> u64;
    /// Usable logical cores on this device, at least 1.
    fn cores(&self) -> usize;
    /// Writable folder for saves, config and profiles.
    fn data_dir(&self, app: &str) -> PathBuf;
    /// Writable folder for caches that can be deleted by the OS.
    fn cache_dir(&self, app: &str) -> PathBuf;
}

/// The backend for the OS this binary was built for.
#[cfg(target_os = "android")]
pub fn current() -> &'static dyn PlatformBackend {
    &android::AndroidBackend
}

/// The backend for the OS this binary was built for.
#[cfg(target_os = "ios")]
pub fn current() -> &'static dyn PlatformBackend {
    &ios::IosBackend
}

/// The backend for the OS this binary was built for.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn current() -> &'static dyn PlatformBackend {
    &desktop::DesktopBackend
}

/// Look up a backend by name. Used by tests and by `AMALGAM_PLATFORM_BACKEND`.
pub fn backend_for(name: &str) -> Option<&'static dyn PlatformBackend> {
    match name {
        "desktop" => Some(&desktop::DesktopBackend),
        "android" => Some(&android::AndroidBackend),
        "ios" => Some(&ios::IosBackend),
        _ => None,
    }
}

/// True when this build runs on a phone OS (Android or iOS).
pub const fn is_mobile_target() -> bool {
    cfg!(any(target_os = "android", target_os = "ios"))
}

/// Device class used to pick budgets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceClass {
    /// Windows, Linux, macOS desktop or laptop.
    Pc,
    /// Phone with 6 GiB or more RAM.
    HighPhone,
    /// Phone with about 4 GiB RAM at 720p.
    LowPhone4Gb720p,
}

impl DeviceClass {
    /// Pick a class from the RAM size, mobile flag, and optional override
    /// (`pc`, `high_phone`, `low_phone_4gb_720p`). Unknown or missing RAM on a
    /// desktop gives PC; unknown RAM on a phone gives the low phone class.
    pub fn detect(
        total_ram_bytes: Option<u64>,
        mobile: bool,
        override_name: Option<&str>,
    ) -> Self {
        if let Some(name) = override_name {
            match name.to_ascii_lowercase().as_str() {
                "pc" | "desktop" => return Self::Pc,
                "high_phone" | "high-phone" | "high" => return Self::HighPhone,
                "low_phone_4gb_720p" | "low-phone" | "low" => return Self::LowPhone4Gb720p,
                _ => {},
            }
        }
        const GIB: u64 = 1024 * 1024 * 1024;
        if !mobile {
            return Self::Pc;
        }
        match total_ram_bytes {
            Some(ram) if ram >= 6 * GIB => Self::HighPhone,
            _ => Self::LowPhone4Gb720p,
        }
    }

    /// Class read from `AMALGAM_DEVICE_CLASS`, total RAM and the target OS.
    pub fn detect_default() -> Self {
        let override_name = std::env::var("AMALGAM_DEVICE_CLASS").ok();
        Self::detect(
            super::memory::total_ram_bytes(),
            is_mobile_target(),
            override_name.as_deref(),
        )
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Pc => "pc",
            Self::HighPhone => "high_phone",
            Self::LowPhone4Gb720p => "low_phone_4gb_720p",
        }
    }
}

/// Frame time and memory budget for one device class.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeviceBudget {
    pub class: DeviceClass,
    /// Soft frame time target in milliseconds for the governor details.
    pub frame_ms: f32,
    /// Hard frame budget in milliseconds (30 fps).
    pub hard_frame_ms: f32,
    /// Memory budget in MiB for engine caches and queues.
    pub memory_mb: u32,
    /// Worker threads for this device core count.
    pub worker_threads: usize,
    pub cores: usize,
}

impl DeviceBudget {
    /// One log line for the run log.
    pub fn summary(&self) -> String {
        format!(
            "device class {}: frame target {:.1} ms, hard budget {:.1} ms, memory cap {} MiB (phone total target <= {} MiB), worker threads {} ({} cores)",
            self.class.name(),
            self.frame_ms,
            self.hard_frame_ms,
            self.memory_mb,
            PHONE_TOTAL_MEMORY_TARGET_MB,
            self.worker_threads,
            self.cores
        )
    }
}

/// Total phone memory target in MiB (RAM + system + game must fit here).
pub const PHONE_TOTAL_MEMORY_TARGET_MB: u32 = 2048;
/// Engine budget cap for the 4 GB phone class at 720p, in MiB.
pub const LOW_PHONE_ENGINE_CAP_MB: u32 = 512;

/// Estimated engine memory in MiB for a device class at start-up: chunk
/// cache + mesh queue (one mesh estimate per slot) + texture atlas RGBA.
pub fn engine_memory_estimate_mb(class: DeviceClass) -> u32 {
    use super::memory_profile::{MemoryBudgets, MemorySetting};
    let setting = match class {
        DeviceClass::Pc => MemorySetting::High,
        DeviceClass::HighPhone => MemorySetting::Medium,
        DeviceClass::LowPhone4Gb720p => MemorySetting::Low,
    };
    let budgets = MemoryBudgets::for_setting(setting);
    let chunk_mb = (budgets.chunk_cache_bytes / (1024 * 1024)) as u32;
    let mesh_queue_mb = budgets.mesh_queue_len as u32 * 64 * 1024 / (1024 * 1024);
    let atlas_mb = budgets.texture_atlas_size * budgets.texture_atlas_size * 4 / (1024 * 1024);
    chunk_mb + mesh_queue_mb + atlas_mb
}

/// Worker thread count from the core count: keep one core free for the main
/// loop and OS, then clamp to a per-class cap. Never a fixed number.
pub fn worker_threads(cores: usize, reserve: usize, cap: usize) -> usize {
    cores.max(1).saturating_sub(reserve).clamp(1, cap.max(1))
}

/// Budget for a device class on a device with `cores` logical cores.
pub fn budget_for(class: DeviceClass, cores: usize) -> DeviceBudget {
    let cores = cores.max(1);
    match class {
        DeviceClass::Pc => DeviceBudget {
            class,
            frame_ms: 16.6,
            hard_frame_ms: 33.4,
            memory_mb: 2048,
            worker_threads: worker_threads(cores, 1, 12),
            cores,
        },
        DeviceClass::HighPhone => DeviceBudget {
            class,
            frame_ms: 33.4,
            hard_frame_ms: 33.4,
            memory_mb: 1024,
            worker_threads: worker_threads(cores, 1, 6),
            cores,
        },
        DeviceClass::LowPhone4Gb720p => DeviceBudget {
            class,
            frame_ms: 33.4,
            hard_frame_ms: 33.4,
            memory_mb: 512,
            worker_threads: worker_threads(cores, 1, 4),
            cores,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_class_and_budgets_cover_all_three_classes() {
        const GIB: u64 = 1024 * 1024 * 1024;
        assert_eq!(DeviceClass::detect(Some(16 * GIB), false, None), DeviceClass::Pc);
        assert_eq!(
            DeviceClass::detect(Some(8 * GIB), true, None),
            DeviceClass::HighPhone
        );
        assert_eq!(
            DeviceClass::detect(Some(4 * GIB), true, None),
            DeviceClass::LowPhone4Gb720p
        );
        assert_eq!(
            DeviceClass::detect(None, true, None),
            DeviceClass::LowPhone4Gb720p
        );
        assert_eq!(DeviceClass::detect(Some(4 * GIB), false, Some("high_phone")), DeviceClass::HighPhone);
        let pc = budget_for(DeviceClass::Pc, 8);
        assert_eq!(pc.memory_mb, 2048);
        assert_eq!(pc.hard_frame_ms, 33.4);
        assert!(pc.frame_ms <= pc.hard_frame_ms);
        let high = budget_for(DeviceClass::HighPhone, 8);
        assert_eq!(high.memory_mb, 1024);
        let low = budget_for(DeviceClass::LowPhone4Gb720p, 8);
        assert_eq!(low.memory_mb, 512);
        assert!(low.worker_threads <= high.worker_threads);
        assert!(high.worker_threads <= pc.worker_threads);
        assert!(low.summary().contains("low_phone_4gb_720p"));
        assert!(low.summary().contains("memory cap 512 MiB"));
        assert!(low.summary().contains("phone total target <= 2048 MiB"));
    }

    #[test]
    fn phone_memory_budgets_hold() {
        // The 4 GB phone at 720p gets a 512 MiB engine cap.
        assert_eq!(LOW_PHONE_ENGINE_CAP_MB, 512);
        assert_eq!(budget_for(DeviceClass::LowPhone4Gb720p, 8).memory_mb, 512);
        // The target for total phone memory is 2 GB or less.
        assert_eq!(PHONE_TOTAL_MEMORY_TARGET_MB, 2048);
        assert!(budget_for(DeviceClass::HighPhone, 8).memory_mb <= PHONE_TOTAL_MEMORY_TARGET_MB);
        assert!(budget_for(DeviceClass::LowPhone4Gb720p, 8).memory_mb <= LOW_PHONE_ENGINE_CAP_MB);
        // The engine estimates (chunk cache + mesh queue + atlas) stay inside
        // the cap, with room left for assets and the OS on the phone.
        let low_est = engine_memory_estimate_mb(DeviceClass::LowPhone4Gb720p);
        let high_est = engine_memory_estimate_mb(DeviceClass::HighPhone);
        let pc_est = engine_memory_estimate_mb(DeviceClass::Pc);
        assert!(low_est <= LOW_PHONE_ENGINE_CAP_MB, "low phone estimate {low_est} MiB");
        assert!(high_est <= budget_for(DeviceClass::HighPhone, 8).memory_mb);
        assert!(pc_est <= budget_for(DeviceClass::Pc, 8).memory_mb);
        // Low phone estimate must leave at least half of the phone target for
        // the rest of the game and the OS.
        assert!((low_est as u32) * 2 <= PHONE_TOTAL_MEMORY_TARGET_MB);
        assert!(low_est <= high_est && high_est <= pc_est);
        // Same numbers in every class summary line.
        for class in [DeviceClass::Pc, DeviceClass::HighPhone, DeviceClass::LowPhone4Gb720p] {
            let budget = budget_for(class, 4);
            assert!(budget.summary().contains(&format!("memory cap {} MiB", budget.memory_mb)));
            assert!(budget.summary().contains("2048 MiB"));
        }
    }

    #[test]
    fn worker_threads_follow_the_core_count_not_a_fixed_number() {
        assert_eq!(worker_threads(1, 1, 12), 1);
        assert_eq!(worker_threads(2, 1, 12), 1);
        assert_eq!(worker_threads(4, 1, 12), 3);
        assert_eq!(worker_threads(8, 1, 12), 7);
        assert_eq!(worker_threads(16, 1, 12), 12);
        assert_eq!(worker_threads(1, 1, 4), 1);
        assert_eq!(worker_threads(4, 1, 4), 3);
        assert_eq!(worker_threads(8, 1, 4), 4);
        assert_eq!(worker_threads(0, 1, 4), 1);
        // Unknown core count falls back to the real available core count.
        assert!(current().cores() >= 1);
        let four = budget_for(DeviceClass::Pc, 4).worker_threads;
        let eight = budget_for(DeviceClass::Pc, 8).worker_threads;
        assert_ne!(four, eight);
    }

    #[test]
    fn every_backend_satisfies_the_interface() {
        let any = ["desktop", "android", "ios"];
        for name in any {
            let backend = backend_for(name).expect("backend exists");
            assert_eq!(backend.name(), name);
            assert!(backend.cores() >= 1);
            assert!(backend.now_ms() > 1_600_000_000_000);
            let data = backend.data_dir("amalgam-test");
            let cache = backend.cache_dir("amalgam-test");
            assert!(data.to_string_lossy().contains("amalgam-test"));
            assert!(cache.to_string_lossy().contains("amalgam-test"));
            assert_ne!(data, cache);
        }
        assert!(backend_for("unknown").is_none());
        assert_eq!(current().name(), current().name());
        assert!(matches!(
            current().name(),
            "desktop" | "android" | "ios"
        ));
        // The two mobile backends keep their simple names even when built on PC.
        assert_eq!(backend_for("android").unwrap().name(), "android");
        assert_eq!(backend_for("ios").unwrap().name(), "ios");
    }

    #[test]
    fn backend_selection_matches_the_os() {
        let name = current().name();
        if cfg!(target_os = "android") {
            assert_eq!(name, "android");
        } else if cfg!(target_os = "ios") {
            assert_eq!(name, "ios");
        } else {
            assert_eq!(name, "desktop");
        }
        assert_eq!(is_mobile_target(), cfg!(any(target_os = "android", target_os = "ios")));
    }
}
