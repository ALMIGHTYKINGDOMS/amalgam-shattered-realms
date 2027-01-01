//! Lightweight timing counters for chunk meshing, entity ticking and AI.
//!
//! Counters use relaxed atomics so a scope can be placed on hot paths with
//! little cost. [`snapshot_all`] returns a readable report for logs and tests.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Counts and total/max time for one named workload.
#[derive(Default)]
pub struct Counter {
    count: AtomicU64,
    total_ns: AtomicU64,
    max_ns: AtomicU64,
}

/// One read-only view of a counter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PerfSample {
    pub count: u64,
    pub total_ns: u64,
    pub max_ns: u64,
}

impl PerfSample {
    pub fn average_ns(&self) -> u64 {
        if self.count == 0 {
            0
        } else {
            self.total_ns / self.count
        }
    }

    pub fn average_ms(&self) -> f64 { self.average_ns() as f64 / 1_000_000.0 }

    pub fn max_ms(&self) -> f64 { self.max_ns as f64 / 1_000_000.0 }
}

impl Counter {
    pub const fn new() -> Self {
        Self {
            count: AtomicU64::new(0),
            total_ns: AtomicU64::new(0),
            max_ns: AtomicU64::new(0),
        }
    }

    pub fn record_ns(&self, ns: u64) {
        self.count.fetch_add(1, Ordering::Relaxed);
        self.total_ns.fetch_add(ns, Ordering::Relaxed);
        self.max_ns.fetch_max(ns, Ordering::Relaxed);
    }

    pub fn record(&self, duration: Duration) {
        self.record_ns(duration.as_nanos().min(u128::from(u64::MAX)) as u64);
    }

    pub fn snapshot(&self) -> PerfSample {
        PerfSample {
            count: self.count.load(Ordering::Relaxed),
            total_ns: self.total_ns.load(Ordering::Relaxed),
            max_ns: self.max_ns.load(Ordering::Relaxed),
        }
    }

    pub fn reset(&self) {
        self.count.store(0, Ordering::Relaxed);
        self.total_ns.store(0, Ordering::Relaxed);
        self.max_ns.store(0, Ordering::Relaxed);
    }
}

/// Times one scope while it is alive and records it in the counter on drop.
pub struct Scope<'a> {
    counter: &'a Counter,
    start: Instant,
}

impl Drop for Scope<'_> {
    fn drop(&mut self) { self.counter.record(self.start.elapsed()); }
}

/// Start timing a scope in `counter`.
pub fn scope(counter: &Counter) -> Scope<'_> {
    Scope {
        counter,
        start: Instant::now(),
    }
}

pub static CHUNK_MESH: Counter = Counter::new();
pub static ENTITY_TICK: Counter = Counter::new();
pub static AI_TICK: Counter = Counter::new();
pub static WORLD_GEN: Counter = Counter::new();

/// All named counters in report order.
pub fn all() -> [(&'static str, &'static Counter); 4] {
    [
        ("chunk_mesh", &CHUNK_MESH),
        ("entity_tick", &ENTITY_TICK),
        ("ai_tick", &AI_TICK),
        ("world_gen", &WORLD_GEN),
    ]
}

/// Readable one-line-per-counter report.
pub fn report() -> String {
    let mut out = String::new();
    for (name, counter) in all() {
        let sample = counter.snapshot();
        out.push_str(&format!(
            "{name}: count={} avg={:.3}ms max={:.3}ms\n",
            sample.count,
            sample.average_ms(),
            sample.max_ms()
        ));
    }
    out
}

/// Reset every built-in counter.
pub fn reset_all() {
    for (_, counter) in all() {
        counter.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_tracks_count_total_and_max() {
        let counter = Counter::new();
        counter.record_ns(100);
        counter.record_ns(300);
        let sample = counter.snapshot();
        assert_eq!(sample.count, 2);
        assert_eq!(sample.total_ns, 400);
        assert_eq!(sample.max_ns, 300);
        assert_eq!(sample.average_ns(), 200);
        assert!((sample.max_ms() - 0.0003).abs() < 1e-9);
        counter.reset();
        assert_eq!(counter.snapshot(), PerfSample::default());
    }

    #[test]
    fn scope_records_on_drop() {
        let counter = Counter::new();
        {
            let _scope = scope(&counter);
            std::hint::black_box(1 + 1);
        }
        assert_eq!(counter.snapshot().count, 1);
    }

    #[test]
    fn report_lists_every_counter() {
        reset_all();
        CHUNK_MESH.record_ns(2_000_000);
        let text = report();
        assert!(text.contains("chunk_mesh: count=1"));
        assert!(text.contains("avg=2.000ms"));
        assert!(text.contains("entity_tick"));
        assert!(text.contains("ai_tick"));
        assert!(text.contains("world_gen"));
        reset_all();
    }
}
