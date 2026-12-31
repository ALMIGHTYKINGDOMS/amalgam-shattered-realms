//! Chunk streaming that hides pop-in and keeps loading smooth while moving.
//!
//! The streamer asks for chunks in a prefetch ring larger than the visible
//! ring. A chunk is requested while it is still outside the visible radius, so
//! it has time to mesh before the player can see it. Work per tick is capped
//! by a load budget so a fast camera never causes a spike.

use hashbrown::HashSet;
use std::collections::BinaryHeap;
use vek::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamingConfig {
    /// Chunks that can be seen and drawn.
    pub visible_radius: i32,
    /// Chunks that are requested ahead of the visible ring.
    pub prefetch_radius: i32,
    /// Maximum chunk requests returned from one `update` call.
    pub load_budget: usize,
    /// How many ticks ahead the velocity is projected for priority.
    pub lookahead_ticks: i32,
}

impl Default for StreamingConfig {
    fn default() -> Self {
        Self {
            visible_radius: 8,
            prefetch_radius: 12,
            load_budget: 4,
            lookahead_ticks: 3,
        }
    }
}

impl StreamingConfig {
    pub fn sanitized(self) -> Self {
        let visible_radius = self.visible_radius.clamp(1, 64);
        let prefetch_radius = self.prefetch_radius.max(visible_radius + 1).min(80);
        Self {
            visible_radius,
            prefetch_radius,
            load_budget: self.load_budget.max(1),
            lookahead_ticks: self.lookahead_ticks.clamp(0, 16),
        }
    }
}

fn dist_sq(a: Vec2<i32>, b: Vec2<i32>) -> i64 {
    let d = a - b;
    i64::from(d.x) * i64::from(d.x) + i64::from(d.y) * i64::from(d.y)
}

fn in_radius(center: Vec2<i32>, p: Vec2<i32>, radius: i32) -> bool {
    dist_sq(center, p) <= i64::from(radius) * i64::from(radius)
}

#[derive(Clone, Copy, Debug)]
struct Request {
    priority: i64,
    pos: Vec2<i32>,
}

impl PartialEq for Request {
    fn eq(&self, other: &Self) -> bool { self.priority == other.priority && self.pos == other.pos }
}
impl Eq for Request {}

// Reversed ordering so `BinaryHeap` acts as a min-heap on priority.
impl PartialOrd for Request {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(other)) }
}
impl Ord for Request {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering { other.priority.cmp(&self.priority) }
}

/// Tracks loaded and pending chunks and returns the next chunk requests.
#[derive(Clone, Debug)]
pub struct ChunkStreamer {
    cfg: StreamingConfig,
    loaded: HashSet<Vec2<i32>>,
    pending: HashSet<Vec2<i32>>,
}

impl ChunkStreamer {
    pub fn new(cfg: StreamingConfig) -> Self {
        Self {
            cfg: cfg.sanitized(),
            loaded: HashSet::new(),
            pending: HashSet::new(),
        }
    }

    pub fn config(&self) -> StreamingConfig { self.cfg }

    /// Number of chunks ready to draw.
    pub fn loaded_count(&self) -> usize { self.loaded.len() }

    /// Mark a requested chunk as ready to draw.
    pub fn on_chunk_ready(&mut self, pos: Vec2<i32>) {
        self.pending.remove(&pos);
        self.loaded.insert(pos);
    }

    /// Drop loaded chunks that are outside the prefetch radius plus one.
    pub fn evict_far(&mut self, center: Vec2<i32>) -> usize {
        let keep = self.cfg.prefetch_radius + 1;
        let loaded = &mut self.loaded;
        let before = loaded.len();
        loaded.retain(|&p| in_radius(center, p, keep));
        let pending_removed = self.pending.len();
        self.pending.retain(|&p| in_radius(center, p, keep));
        let _ = pending_removed;
        before - loaded.len()
    }

    /// Chunks that should be visible now but are not loaded yet.
    pub fn missing_visible(&self, center: Vec2<i32>) -> usize {
        let r = self.cfg.visible_radius;
        let side = 2 * r + 1;
        let mut missing = 0;
        for dz in -r..=r {
            for dx in -r..=r {
                let p = center + Vec2::new(dx, dz);
                if in_radius(center, p, r) && !self.loaded.contains(&p) {
                    missing += 1;
                }
            }
        }
        let _ = side;
        missing
    }

    /// True if the chunk is inside the visible radius and loaded.
    pub fn is_visible_loaded(&self, center: Vec2<i32>, pos: Vec2<i32>) -> bool {
        in_radius(center, pos, self.cfg.visible_radius) && self.loaded.contains(&pos)
    }

    /// Request the most urgent missing chunks for this tick.
    pub fn update(&mut self, center: Vec2<i32>, velocity: Vec2<i32>) -> Vec<Vec2<i32>> {
        let cfg = self.cfg;
        let predicted = center + velocity * cfg.lookahead_ticks;
        let mut heap = BinaryHeap::new();
        let mut seen = HashSet::new();

        let r = cfg.prefetch_radius;
        for dz in -r..=r {
            for dx in -r..=r {
                let p = center + Vec2::new(dx, dz);
                let wanted = in_radius(center, p, cfg.visible_radius)
                    || in_radius(predicted, p, cfg.prefetch_radius);
                if !wanted
                    || self.loaded.contains(&p)
                    || self.pending.contains(&p)
                    || !seen.insert(p)
                {
                    continue;
                }
                let visible_now = in_radius(center, p, cfg.visible_radius);
                let near = dist_sq(center, p);
                let ahead = dist_sq(predicted, p);
                // Visible-but-missing chunks always come first, then the
                // nearest to where the player will be.
                let priority = if visible_now {
                    near.saturating_sub(1 << 50)
                } else {
                    ahead.min(near)
                };
                heap.push(Request {
                    priority,
                    pos: p,
                });
            }
        }

        let mut out = Vec::with_capacity(cfg.load_budget);
        while out.len() < cfg.load_budget {
            let Some(req) = heap.pop() else {
                break;
            };
            self.pending.insert(req.pos);
            out.push(req.pos);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_chunks_are_requested_first() {
        let mut s = ChunkStreamer::new(StreamingConfig {
            visible_radius: 4,
            prefetch_radius: 8,
            load_budget: 3,
            lookahead_ticks: 1,
        });
        let first = s.update(Vec2::new(0, 0), Vec2::zero());
        assert_eq!(first.len(), 3);
        assert!(first.contains(&Vec2::new(0, 0)));
        // All three requests are the nearest chunks (distance 0 or 1).
        assert!(first
            .iter()
            .all(|p| dist_sq(Vec2::zero(), *p) <= 1));
        // A far chunk is not requested before nearer ones.
        assert!(!first.contains(&Vec2::new(4, 4)));
    }

    #[test]
    fn load_budget_is_never_exceeded() {
        let cfg = StreamingConfig {
            load_budget: 5,
            ..Default::default()
        };
        let mut s = ChunkStreamer::new(cfg);
        for tick in 0..200 {
            let requests = s.update(Vec2::new(tick, 0), Vec2::new(1, 0));
            assert!(requests.len() <= 5, "tick {tick} asked for {}", requests.len());
            for p in requests {
                s.on_chunk_ready(p);
            }
        }
    }

    #[test]
    fn fast_movement_has_no_visible_pop_in() {
        let cfg = StreamingConfig {
            visible_radius: 4,
            prefetch_radius: 9,
            load_budget: 64,
            lookahead_ticks: 2,
        };
        let mut s = ChunkStreamer::new(cfg);
        // Chunks take two ticks to "mesh" after they are requested.
        let mut in_flight: Vec<(Vec2<i32>, u32)> = Vec::new();
        let mut center = Vec2::new(0, 0);
        for tick in 0..40u32 {
            let reqs = s.update(center, Vec2::new(1, 0));
            for p in reqs {
                in_flight.push((p, tick));
            }
            let mut ready = Vec::new();
            in_flight.retain(|&(p, t)| {
                if tick >= t + 2 {
                    ready.push(p);
                    false
                } else {
                    true
                }
            });
            for p in ready {
                s.on_chunk_ready(p);
            }
            // Allow a warm-up of 6 ticks for the very first view.
            if tick > 6 {
                assert_eq!(
                    s.missing_visible(center),
                    0,
                    "visible chunk missing at tick {tick}, center {center:?}"
                );
            }
            center += Vec2::new(1, 0);
        }
    }

    #[test]
    fn far_chunks_are_evicted() {
        let mut s = ChunkStreamer::new(StreamingConfig {
            visible_radius: 2,
            prefetch_radius: 3,
            load_budget: 64,
            lookahead_ticks: 0,
        });
        for req in s.update(Vec2::zero(), Vec2::zero()) {
            s.on_chunk_ready(req);
        }
        assert!(s.loaded_count() > 0);
        let evicted = s.evict_far(Vec2::new(100, 100));
        assert_eq!(evicted, s.loaded_count().max(evicted));
        assert_eq!(s.loaded_count(), 0);
    }

    #[test]
    fn bad_config_is_clamped() {
        let cfg = StreamingConfig {
            visible_radius: 0,
            prefetch_radius: 0,
            load_budget: 0,
            lookahead_ticks: 999,
        }
        .sanitized();
        assert_eq!(cfg.visible_radius, 1);
        assert!(cfg.prefetch_radius > cfg.visible_radius);
        assert_eq!(cfg.load_budget, 1);
        assert_eq!(cfg.lookahead_ticks, 16);
    }
}
