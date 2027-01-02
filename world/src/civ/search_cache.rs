//! Per-thread cache of town suitability facts used by `birth_civ` site search.
//!
//! The civilization search samples many random map chunks. The same chunk is
//! often sampled again for the next civilization or in the next retry, and the
//! town attribute check reads the centre chunk plus its four neighbours. The
//! cache keeps the result per chunk coordinate so the expensive check runs once
//! per chunk. It never changes the result: the cached value is exactly what
//! `town_attributes_with_chunk` returned for that chunk.
//!
//! Results depend only on terrain fields set during world simulation, which do
//! not change while civilizations are placed. The cache is per thread so
//! separate world generations do not share data, and it clears itself when it
//! reaches its size limit so memory stays bounded.

use super::TownSiteAttributes;
use crate::{
    sim::{SimChunk, WorldSim},
    util::NEIGHBORS,
};
use fxhash::FxHashMap;
use std::cell::RefCell;
use vek::Vec2;

/// Maximum cached chunk entries before the cache clears itself.
pub const DEFAULT_CACHE_CAPACITY: usize = 1 << 18;

#[derive(Debug)]
pub struct TownAttributesCache {
    capacity: usize,
    entries: FxHashMap<Vec2<i32>, Option<TownSiteAttributes>>,
    hits: u64,
    misses: u64,
    clears: u64,
}

impl TownAttributesCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            entries: FxHashMap::default(),
            hits: 0,
            misses: 0,
            clears: 0,
        }
    }

    pub fn len(&self) -> usize { self.entries.len() }
    pub fn is_empty(&self) -> bool { self.entries.is_empty() }
    pub fn hits(&self) -> u64 { self.hits }
    pub fn misses(&self) -> u64 { self.misses }
    pub fn clears(&self) -> u64 { self.clears }

    /// Look up `loc`, computing it with `f` on a miss.
    pub fn get_or_insert_with(
        &mut self,
        loc: Vec2<i32>,
        f: impl FnOnce() -> Option<TownSiteAttributes>,
    ) -> Option<TownSiteAttributes> {
        if let Some(value) = self.entries.get(&loc) {
            self.hits = self.hits.saturating_add(1);
            return *value;
        }
        self.misses = self.misses.saturating_add(1);
        let value = f();
        if self.entries.len() >= self.capacity {
            self.entries.clear();
            self.clears = self.clears.saturating_add(1);
        }
        self.entries.insert(loc, value);
        value
    }

    pub fn clear(&mut self) { self.entries.clear(); }

    pub fn hit_rate(&self) -> f64 {
        let total = self.hits + self.misses;
        if total == 0 {
            0.0
        } else {
            self.hits as f64 / total as f64
        }
    }
}

thread_local! {
    static TOWN_CACHE: RefCell<TownAttributesCache> =
        RefCell::new(TownAttributesCache::new(DEFAULT_CACHE_CAPACITY));
}

/// Cached town attributes for `loc`. The closure runs only on a miss.
pub(crate) fn cached_town_attributes(
    loc: Vec2<i32>,
    f: impl FnOnce() -> Option<TownSiteAttributes>,
) -> Option<TownSiteAttributes> {
    TOWN_CACHE.with(|cache| cache.borrow_mut().get_or_insert_with(loc, f))
}

/// Hit and miss counters for logs and tests: `(hits, misses, clears)`.
pub fn cache_stats() -> (u64, u64, u64) {
    TOWN_CACHE.with(|cache| {
        let cache = cache.borrow();
        (cache.hits(), cache.misses(), cache.clears())
    })
}

/// Drop the cache contents (used between test runs).
pub fn clear_cache() { TOWN_CACHE.with(|cache| cache.borrow_mut().clear()); }

/// Direct-indexed cache of "suitable for walking" flags for A* route search.
///
/// The flag for a chunk depends only on terrain fields (the chunk exists and
/// its 8 neighbours exist and are not near water), which do not change while
/// civilizations are placed. During path finding the same chunk is tested
/// for every neighbouring expansion, so caching it turns hundreds of chunk
/// lookups per search step into an array read.
struct WalkCache {
    sim_ptr: usize,
    width: i32,
    height: i32,
    /// 0 = unknown, 1 = suitable, 2 = not suitable.
    cells: Vec<u8>,
}

impl WalkCache {
    const fn new() -> Self {
        Self {
            sim_ptr: 0,
            width: 0,
            height: 0,
            cells: Vec::new(),
        }
    }

    fn matches(&self, sim_ptr: usize, width: i32, height: i32) -> bool {
        self.sim_ptr == sim_ptr && self.width == width && self.height == height
    }
}

thread_local! {
    static WALK_CACHE: RefCell<WalkCache> = const { RefCell::new(WalkCache::new()) };
}

/// Returns the chunk at `loc` when it is suitable for walking, using the
/// cached flag. The result is the same as the uncached check.
pub(crate) fn cached_walk_chunk(sim: &WorldSim, loc: Vec2<i32>) -> Option<&SimChunk> {
    let sz = sim.map_size_lg().chunks();
    let width = i32::from(sz.x);
    let height = i32::from(sz.y);
    if loc.x < 0 || loc.y < 0 || loc.x >= width || loc.y >= height {
        return None;
    }
    let idx = loc.x as usize + loc.y as usize * width as usize;
    let sim_ptr = sim as *const WorldSim as usize;
    let suitable = WALK_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if !cache.matches(sim_ptr, width, height) {
            *cache = WalkCache {
                sim_ptr,
                width,
                height,
                cells: vec![0; width as usize * height as usize],
            };
        }
        let state = cache.cells[idx];
        if state != 0 {
            return state == 1;
        }
        let ok = sim.get(loc).is_some()
            && NEIGHBORS
                .iter()
                .all(|n| sim.get(loc + *n).is_some_and(|chunk| !chunk.river.near_water()));
        cache.cells[idx] = if ok { 1 } else { 2 };
        ok
    });
    if suitable { sim.get(loc) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(food: i32) -> TownSiteAttributes {
        TownSiteAttributes {
            food_score: food,
            mining_score: 0,
            forestry_score: 0,
            trading_score: 0,
            heating: true,
            potable_water: true,
            building_materials: true,
            aquifer: false,
        }
    }

    #[test]
    fn miss_then_hit_returns_same_value() {
        let mut cache = TownAttributesCache::new(4);
        let loc = Vec2::new(3, 4);
        let first = cache.get_or_insert_with(loc, || Some(attrs(7)));
        let second = cache.get_or_insert_with(loc, || panic!("must be cached"));
        assert_eq!(first.map(|a| a.food_score), Some(7));
        assert_eq!(second.map(|a| a.food_score), Some(7));
        assert_eq!(cache.hits(), 1);
        assert_eq!(cache.misses(), 1);
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn none_result_is_cached_too() {
        let mut cache = TownAttributesCache::new(4);
        let loc = Vec2::new(10, -2);
        assert!(cache.get_or_insert_with(loc, || None).is_none());
        assert!(cache.get_or_insert_with(loc, || panic!("must be cached")).is_none());
        assert_eq!(cache.hits(), 1);
    }

    #[test]
    fn cache_clears_when_full() {
        let mut cache = TownAttributesCache::new(2);
        cache.get_or_insert_with(Vec2::new(0, 0), || None);
        cache.get_or_insert_with(Vec2::new(1, 0), || None);
        assert_eq!(cache.len(), 2);
        cache.get_or_insert_with(Vec2::new(2, 0), || None);
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.clears(), 1);
    }

    #[test]
    fn hit_rate_and_clear() {
        let mut cache = TownAttributesCache::new(8);
        assert_eq!(cache.hit_rate(), 0.0);
        cache.get_or_insert_with(Vec2::new(0, 0), || None);
        cache.get_or_insert_with(Vec2::new(0, 0), || None);
        assert!((cache.hit_rate() - 0.5).abs() < 1e-9);
        cache.clear();
        assert!(cache.is_empty());
    }
}
