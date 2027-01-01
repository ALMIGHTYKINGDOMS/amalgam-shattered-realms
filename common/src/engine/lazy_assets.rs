//! Lazy asset cache with a byte budget and least-recently-used eviction.
//!
//! Content grows over time; holding every loaded asset forever makes memory
//! grow with it. This cache loads an asset on first use, keeps it warm while
//! it is used often, and evicts the least recently used entries when the byte
//! budget would be exceeded. An asset larger than the whole budget is refused
//! with a clear error instead of being loaded and dropped.

use std::collections::HashMap;

/// Why a lazy load was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LazyError {
    /// The asset alone is larger than the cache budget.
    TooLarge { key: String, size: usize, budget: usize },
    /// The loader reported a failure.
    LoadFailed { key: String, reason: String },
}

impl std::fmt::Display for LazyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge { key, size, budget } => write!(
                f,
                "asset {key} needs {size} bytes but the asset cache budget is {budget} bytes"
            ),
            Self::LoadFailed { key, reason } => write!(f, "could not load asset {key}: {reason}"),
        }
    }
}

impl std::error::Error for LazyError {}

/// Hit and eviction counters for the cache.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub inserts: u64,
    pub evictions: u64,
    pub bytes_used: usize,
    pub entries: usize,
}

struct Entry<V> {
    value: V,
    bytes: usize,
    last_used: u64,
}

/// LRU cache with a byte budget.
pub struct LazyAssetCache<V> {
    budget: usize,
    tick: u64,
    bytes_used: usize,
    entries: HashMap<String, Entry<V>>,
    stats: CacheStats,
}

impl<V> LazyAssetCache<V> {
    pub fn new(budget: usize) -> Self {
        Self {
            budget,
            tick: 0,
            bytes_used: 0,
            entries: HashMap::new(),
            stats: CacheStats {
                bytes_used: 0,
                ..Default::default()
            },
        }
    }

    pub fn budget(&self) -> usize { self.budget }
    pub fn bytes_used(&self) -> usize { self.bytes_used }
    pub fn len(&self) -> usize { self.entries.len() }
    pub fn is_empty(&self) -> bool { self.entries.is_empty() }

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            bytes_used: self.bytes_used,
            entries: self.entries.len(),
            ..self.stats
        }
    }

    fn next_tick(&mut self) -> u64 {
        self.tick = self.tick.wrapping_add(1);
        self.tick
    }

    /// Borrow a cached asset and mark it as recently used.
    pub fn get(&mut self, key: &str) -> Option<&V> {
        if self.entries.contains_key(key) {
            let tick = self.next_tick();
            self.stats.hits = self.stats.hits.saturating_add(1);
            let entry = self.entries.get_mut(key).expect("checked contains_key");
            entry.last_used = tick;
            Some(&entry.value)
        } else {
            self.stats.misses = self.stats.misses.saturating_add(1);
            None
        }
    }

    /// True when the key is cached, without changing statistics or recency.
    pub fn contains(&self, key: &str) -> bool { self.entries.contains_key(key) }

    /// Insert an already loaded asset. Evicts least recently used entries to
    /// fit the budget. Returns `false` and evicts nothing when the asset alone
    /// is larger than the whole budget.
    pub fn insert(&mut self, key: impl Into<String>, value: V, bytes: usize) -> bool {
        let key = key.into();
        if bytes > self.budget {
            return false;
        }
        self.remove(&key);
        while self.bytes_used + bytes > self.budget {
            let Some((oldest, _)) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_used)
                .map(|(k, e)| (k.clone(), e.last_used))
            else {
                break;
            };
            self.remove(&oldest);
            self.stats.evictions = self.stats.evictions.saturating_add(1);
        }
        let tick = self.next_tick();
        self.bytes_used += bytes;
        self.entries.insert(
            key,
            Entry {
                value,
                bytes,
                last_used: tick,
            },
        );
        self.stats.inserts = self.stats.inserts.saturating_add(1);
        true
    }

    fn remove(&mut self, key: &str) -> Option<V> {
        let entry = self.entries.remove(key)?;
        self.bytes_used -= entry.bytes;
        Some(entry.value)
    }

    /// Remove a key and return its value.
    pub fn remove_key(&mut self, key: &str) -> Option<V> { self.remove(key) }

    /// Load on first use. On a miss, `load` runs once. If the loader fails the
    /// cache is unchanged except for the miss counter.
    pub fn get_or_load(
        &mut self,
        key: &str,
        size: usize,
        load: impl FnOnce() -> Result<V, String>,
    ) -> Result<&V, LazyError> {
        if size > self.budget {
            return Err(LazyError::TooLarge {
                key: key.to_string(),
                size,
                budget: self.budget,
            });
        }
        if self.entries.contains_key(key) {
            let tick = self.next_tick();
            self.stats.hits = self.stats.hits.saturating_add(1);
            let entry = self.entries.get_mut(key).expect("checked contains_key");
            entry.last_used = tick;
        } else {
            self.stats.misses = self.stats.misses.saturating_add(1);
            let value = load().map_err(|reason| LazyError::LoadFailed {
                key: key.to_string(),
                reason,
            })?;
            let inserted = self.insert(key, value, size);
            debug_assert!(inserted, "size checked against budget above");
        }
        Ok(&self.entries.get(key).expect("entry present").value)
    }

    /// Drop all entries. Statistics counters stay for the session.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes_used = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn miss_then_load_then_hit() {
        let mut cache: LazyAssetCache<String> = LazyAssetCache::new(100);
        let first = cache
            .get_or_load("a", 10, || Ok("alpha".to_string()))
            .unwrap()
            .clone();
        assert_eq!(first, "alpha");
        let second = cache
            .get_or_load("a", 10, || panic!("must not load twice"))
            .unwrap()
            .clone();
        assert_eq!(second, "alpha");
        let stats = cache.stats();
        assert_eq!(stats.hits, 1);
        assert_eq!(stats.misses, 1);
        assert_eq!(stats.inserts, 1);
        assert_eq!(stats.bytes_used, 10);
        assert_eq!(stats.entries, 1);
    }

    #[test]
    fn least_recently_used_entry_is_evicted() {
        let mut cache: LazyAssetCache<u32> = LazyAssetCache::new(30);
        assert!(cache.insert("a", 1, 10));
        assert!(cache.insert("b", 2, 10));
        assert!(cache.insert("c", 3, 10));
        // Touch "a" so "b" is the oldest.
        assert_eq!(cache.get("a"), Some(&1));
        assert!(cache.insert("d", 4, 10));
        assert!(!cache.contains("b"));
        assert!(cache.contains("a"));
        assert!(cache.contains("c"));
        assert!(cache.contains("d"));
        assert_eq!(cache.bytes_used(), 30);
        assert_eq!(cache.stats().evictions, 1);
    }

    #[test]
    fn oversized_asset_is_refused_without_evicting() {
        let mut cache: LazyAssetCache<u32> = LazyAssetCache::new(20);
        assert!(cache.insert("a", 1, 10));
        assert!(!cache.insert("big", 2, 30));
        assert!(cache.contains("a"));
        let err = cache
            .get_or_load("big", 30, || Ok(9))
            .unwrap_err();
        match err {
            LazyError::TooLarge { key, size, budget } => {
                assert_eq!(key, "big");
                assert_eq!(size, 30);
                assert_eq!(budget, 20);
            }
            other => panic!("wrong error: {other}"),
        }
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn loader_failure_leaves_cache_unchanged() {
        let mut cache: LazyAssetCache<u32> = LazyAssetCache::new(20);
        let err = cache
            .get_or_load("bad", 5, || Err("file missing".to_string()))
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "could not load asset bad: file missing"
        );
        assert!(cache.is_empty());
        assert_eq!(cache.bytes_used(), 0);
        assert_eq!(cache.stats().misses, 1);
    }

    #[test]
    fn replacing_a_key_updates_bytes() {
        let mut cache: LazyAssetCache<u32> = LazyAssetCache::new(100);
        assert!(cache.insert("a", 1, 10));
        assert!(cache.insert("a", 2, 25));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.bytes_used(), 25);
        assert_eq!(cache.get("a"), Some(&2));
    }

    #[test]
    fn remove_and_clear_release_bytes() {
        let mut cache: LazyAssetCache<u32> = LazyAssetCache::new(100);
        cache.insert("a", 1, 10);
        cache.insert("b", 2, 15);
        assert_eq!(cache.remove_key("a"), Some(1));
        assert_eq!(cache.bytes_used(), 15);
        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(cache.bytes_used(), 0);
    }

    #[test]
    fn exact_budget_fits_and_one_more_evicts() {
        let mut cache: LazyAssetCache<u32> = LazyAssetCache::new(10);
        assert!(cache.insert("a", 1, 10));
        assert!(cache.insert("b", 2, 10));
        assert_eq!(cache.len(), 1);
        assert!(cache.contains("b"));
    }
}
