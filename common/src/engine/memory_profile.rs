//! Memory settings chosen from the total RAM of the machine.
//!
//! Three settings set the chunk cache size, the mesh queue length and the
//! texture atlas size. Low is for small machines, medium for normal machines
//! and high uses the full 32 MiB chunk cache budget. `AMALGAM_MEMORY_SETTING`
//! (`low`, `medium` or `high`) overrides the automatic choice.

use super::lazy_assets::LazyAssetCache;
use super::memory::total_ram_bytes;

/// Estimated bytes charged per cached terrain chunk.
pub const CHUNK_BYTES: usize = 64 * 1024;

/// Memory setting for the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemorySetting {
    Low,
    Medium,
    High,
}

impl MemorySetting {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        match label.trim().to_ascii_lowercase().as_str() {
            "low" => Some(Self::Low),
            "medium" | "med" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    /// Pick a setting from the total RAM in bytes. Under 6 GiB is low, under
    /// 12 GiB is medium, otherwise high.
    pub fn from_total_ram(total_bytes: u64) -> Self {
        const GIB: u64 = 1024 * 1024 * 1024;
        if total_bytes < 6 * GIB {
            Self::Low
        } else if total_bytes < 12 * GIB {
            Self::Medium
        } else {
            Self::High
        }
    }

    /// Read the override, else pick from the machine RAM. A machine that does
    /// not report its RAM uses high so old behaviour is kept.
    pub fn detect() -> Self {
        if let Ok(label) = std::env::var("AMALGAM_MEMORY_SETTING") {
            if let Some(setting) = Self::from_label(&label) {
                return setting;
            }
        }
        match total_ram_bytes() {
            Some(bytes) => Self::from_total_ram(bytes),
            None => Self::High,
        }
    }
}

/// The three budgets that depend on the memory setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryBudgets {
    pub setting: MemorySetting,
    /// Chunk cache budget in bytes.
    pub chunk_cache_bytes: usize,
    /// Maximum number of mesh jobs in the queue.
    pub mesh_queue_len: usize,
    /// Texture atlas size in pixels (width and height).
    pub texture_atlas_size: u32,
}

impl MemoryBudgets {
    pub fn for_setting(setting: MemorySetting) -> Self {
        let mib = 1024 * 1024;
        match setting {
            MemorySetting::Low => Self {
                setting,
                chunk_cache_bytes: 8 * mib,
                mesh_queue_len: 32,
                texture_atlas_size: 512,
            },
            MemorySetting::Medium => Self {
                setting,
                chunk_cache_bytes: 16 * mib,
                mesh_queue_len: 64,
                texture_atlas_size: 1024,
            },
            MemorySetting::High => Self {
                setting,
                chunk_cache_bytes: 32 * mib,
                mesh_queue_len: 128,
                texture_atlas_size: 2048,
            },
        }
    }

    /// Budgets for this machine (or the override).
    pub fn detect() -> Self { Self::for_setting(MemorySetting::detect()) }

    /// Number of cached chunks that fit in the chunk cache budget.
    pub fn max_cached_chunks(&self) -> usize { self.chunk_cache_bytes / CHUNK_BYTES }

    pub fn summary(&self) -> String {
        format!(
            "memory setting '{}': chunk cache {} MiB ({} chunks), mesh queue {}, texture atlas {}",
            self.setting.as_str(),
            self.chunk_cache_bytes / (1024 * 1024),
            self.max_cached_chunks(),
            self.mesh_queue_len,
            self.texture_atlas_size
        )
    }
}

/// Walk a long path (2000 chunks) through a cache with this setting's budget.
/// Returns `(max_bytes_used, entries, evictions)` and asserts that the budget
/// is never passed.
pub fn walk_cache_check(setting: MemorySetting) -> (usize, usize, u64) {
    let budgets = MemoryBudgets::for_setting(setting);
    let mut cache: LazyAssetCache<u32> = LazyAssetCache::new(budgets.chunk_cache_bytes);
    let mut max_used = 0;
    for x in 0..2000i32 {
        let key = format!("{}_0", x);
        assert!(cache.insert(key, x as u32, CHUNK_BYTES));
        max_used = max_used.max(cache.bytes_used());
        assert!(
            cache.bytes_used() <= budgets.chunk_cache_bytes,
            "setting {} passed its budget: {} > {}",
            setting.as_str(),
            cache.bytes_used(),
            budgets.chunk_cache_bytes
        );
    }
    let stats = cache.stats();
    assert!(stats.entries <= budgets.max_cached_chunks());
    assert!(stats.bytes_used <= budgets.chunk_cache_bytes);
    assert!(stats.evictions > 0, "a long walk must evict on every setting");
    (max_used, stats.entries, stats.evictions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_is_chosen_from_total_ram() {
        const GIB: u64 = 1024 * 1024 * 1024;
        assert_eq!(MemorySetting::from_total_ram(4 * GIB), MemorySetting::Low);
        assert_eq!(MemorySetting::from_total_ram(6 * GIB), MemorySetting::Medium);
        assert_eq!(MemorySetting::from_total_ram(8 * GIB), MemorySetting::Medium);
        assert_eq!(MemorySetting::from_total_ram(12 * GIB), MemorySetting::High);
        assert_eq!(MemorySetting::from_total_ram(32 * GIB), MemorySetting::High);
    }

    #[test]
    fn labels_are_parsed_with_case_and_spaces() {
        assert_eq!(MemorySetting::from_label("Low"), Some(MemorySetting::Low));
        assert_eq!(MemorySetting::from_label(" medium "), Some(MemorySetting::Medium));
        assert_eq!(MemorySetting::from_label("HIGH"), Some(MemorySetting::High));
        assert_eq!(MemorySetting::from_label("huge"), None);
        assert_eq!(MemorySetting::Low.as_str(), "low");
    }

    #[test]
    fn higher_setting_has_more_of_every_budget() {
        let low = MemoryBudgets::for_setting(MemorySetting::Low);
        let medium = MemoryBudgets::for_setting(MemorySetting::Medium);
        let high = MemoryBudgets::for_setting(MemorySetting::High);
        assert!(low.chunk_cache_bytes < medium.chunk_cache_bytes);
        assert!(medium.chunk_cache_bytes < high.chunk_cache_bytes);
        assert_eq!(high.chunk_cache_bytes, 32 * 1024 * 1024);
        assert!(low.mesh_queue_len < medium.mesh_queue_len);
        assert!(medium.mesh_queue_len < high.mesh_queue_len);
        assert!(low.texture_atlas_size < medium.texture_atlas_size);
        assert!(medium.texture_atlas_size < high.texture_atlas_size);
        assert_eq!(high.max_cached_chunks(), 512);
        assert_eq!(low.max_cached_chunks(), 128);
        let line = high.summary();
        assert!(line.contains("setting 'high'"), "{line}");
        assert!(line.contains("32 MiB"), "{line}");
    }

    #[test]
    fn cache_budget_is_never_passed_at_each_setting() {
        let (low_bytes, low_entries, low_evictions) = walk_cache_check(MemorySetting::Low);
        let (med_bytes, med_entries, med_evictions) = walk_cache_check(MemorySetting::Medium);
        let (high_bytes, high_entries, high_evictions) = walk_cache_check(MemorySetting::High);
        assert_eq!(low_bytes, 8 * 1024 * 1024);
        assert_eq!(med_bytes, 16 * 1024 * 1024);
        assert_eq!(high_bytes, 32 * 1024 * 1024);
        assert_eq!((low_entries, med_entries, high_entries), (128, 256, 512));
        assert!(low_evictions > med_evictions && med_evictions > high_evictions);
        assert!(low_evictions > 0 && high_evictions > 0);
    }
}
