//! Asset load budget: spread loading over frames so a big batch never blocks
//! one frame.

use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetBudgetConfig {
    /// Maximum assets started per frame.
    pub max_assets_per_frame: usize,
    /// Maximum estimated bytes loaded per frame.
    pub max_bytes_per_frame: usize,
}

impl Default for AssetBudgetConfig {
    fn default() -> Self {
        Self {
            max_assets_per_frame: 4,
            max_bytes_per_frame: 8 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetRequest {
    pub name: String,
    pub bytes: usize,
}

/// Queue with a per-frame budget. One oversized request is still allowed
/// alone so loading can always make progress.
#[derive(Clone, Debug, Default)]
pub struct AssetLoadBudget {
    cfg: AssetBudgetConfig,
    queue: VecDeque<AssetRequest>,
    started_this_frame: usize,
    bytes_this_frame: usize,
}

impl AssetLoadBudget {
    pub fn new(cfg: AssetBudgetConfig) -> Self {
        Self {
            cfg,
            ..Default::default()
        }
    }

    pub fn queue_len(&self) -> usize { self.queue.len() }
    pub fn is_empty(&self) -> bool { self.queue.is_empty() }

    /// Add a request. Duplicate names already queued are ignored.
    pub fn request(&mut self, name: impl Into<String>, bytes: usize) {
        let name = name.into();
        if self.queue.iter().any(|r| r.name == name) {
            return;
        }
        self.queue.push_back(AssetRequest { name, bytes });
    }

    /// Start of a new frame: reset the per-frame counters.
    pub fn begin_frame(&mut self) {
        self.started_this_frame = 0;
        self.bytes_this_frame = 0;
    }

    /// Try to start one piece of work of the given size this frame.
    /// Returns false when the frame's asset or byte budget is used up.
    pub fn try_start(&mut self, bytes: usize) -> bool {
        if self.started_this_frame >= self.cfg.max_assets_per_frame {
            return false;
        }
        let first = self.started_this_frame == 0;
        if !first && self.bytes_this_frame + bytes > self.cfg.max_bytes_per_frame {
            return false;
        }
        self.started_this_frame += 1;
        self.bytes_this_frame += bytes;
        true
    }

    /// Pop requests that fit in this frame's budget.
    pub fn next_batch(&mut self) -> Vec<AssetRequest> {
        let mut out = Vec::new();
        while let Some(front) = self.queue.front() {
            let fits_count = self.started_this_frame < self.cfg.max_assets_per_frame;
            let fits_bytes = self.bytes_this_frame + front.bytes <= self.cfg.max_bytes_per_frame;
            let first_this_frame = self.started_this_frame == 0 && out.is_empty();
            if !(fits_count && fits_bytes) {
                // Always allow one oversized asset to start on an empty frame.
                if first_this_frame && fits_count {
                    // fall through and take it
                } else {
                    break;
                }
            }
            let req = self.queue.pop_front().expect("front exists");
            self.started_this_frame += 1;
            self.bytes_this_frame += req.bytes;
            out.push(req);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_caps_assets_and_bytes() {
        let mut budget = AssetLoadBudget::new(AssetBudgetConfig {
            max_assets_per_frame: 2,
            max_bytes_per_frame: 100,
        });
        budget.request("a", 40);
        budget.request("b", 40);
        budget.request("c", 40);
        budget.begin_frame();
        let first = budget.next_batch();
        assert_eq!(first.len(), 2);
        assert_eq!(budget.queue_len(), 1);
        budget.begin_frame();
        let second = budget.next_batch();
        assert_eq!(second.len(), 1);
        assert!(budget.is_empty());
    }

    #[test]
    fn duplicate_requests_are_ignored() {
        let mut budget = AssetLoadBudget::new(AssetBudgetConfig::default());
        budget.request("model", 10);
        budget.request("model", 10);
        assert_eq!(budget.queue_len(), 1);
    }

    #[test]
    fn oversized_asset_still_makes_progress() {
        let mut budget = AssetLoadBudget::new(AssetBudgetConfig {
            max_assets_per_frame: 1,
            max_bytes_per_frame: 100,
        });
        budget.request("huge", 1000);
        budget.request("small", 10);
        budget.begin_frame();
        let batch = budget.next_batch();
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].name, "huge");
        budget.begin_frame();
        assert_eq!(budget.next_batch()[0].name, "small");
    }

    #[test]
    fn try_start_stops_at_the_frame_budget() {
        let mut budget = AssetLoadBudget::new(AssetBudgetConfig {
            max_assets_per_frame: 2,
            max_bytes_per_frame: 100,
        });
        budget.begin_frame();
        assert!(budget.try_start(40));
        assert!(budget.try_start(40));
        assert!(!budget.try_start(1));
        budget.begin_frame();
        assert!(budget.try_start(40));
        // Over the byte limit on a busy frame: refused.
        assert!(!budget.try_start(200));
        budget.begin_frame();
        // One oversized item can still start on a fresh frame.
        assert!(budget.try_start(500));
        assert!(!budget.try_start(1));
    }

    #[test]
    fn no_frame_exceeds_budget_over_many_frames() {
        let mut budget = AssetLoadBudget::new(AssetBudgetConfig {
            max_assets_per_frame: 3,
            max_bytes_per_frame: 64,
        });
        for i in 0..50u32 {
            budget.request(format!("asset-{i}"), (i as usize * 7) % 40 + 1);
        }
        let mut frames = 0;
        while !budget.is_empty() {
            budget.begin_frame();
            let batch = budget.next_batch();
            assert!(batch.len() <= 3);
            if batch.len() > 1 {
                let bytes: usize = batch.iter().map(|r| r.bytes).sum();
                assert!(bytes <= 64);
            }
            frames += 1;
            assert!(frames < 100, "loading stalled");
        }
        assert!(frames > 10, "budget should spread the work, took {frames} frames");
    }
}
