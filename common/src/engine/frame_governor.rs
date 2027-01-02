//! Frame budget governor: keep a frame under the time budget when the world is
//! busy.
//!
//! Each frame has two controls:
//! - hard caps on per-frame mesh jobs and chunk uploads, and
//! - an ordered list of detail steps that is dropped step by step when a frame
//!   runs over the budget. The last-dropped step comes back first after 120
//!   calm frames.
//!
//! The governor only makes decisions from times it is given, so it is tested
//! headless with a scripted camera walk.

use super::frame_stats::FrameTimeStats;

/// Default frame budget in milliseconds (30 fps).
pub const DEFAULT_BUDGET_MS: f32 = 33.4;
/// Detail steps in the order they are dropped when frames run long.
pub const DETAIL_STEPS: [&str; 3] = ["distant shadows", "extra particles", "far foliage"];
/// Estimated cost of each detail step in milliseconds, same order.
pub const DETAIL_COSTS_MS: [f32; 3] = [5.0, 4.0, 3.0];
/// Calm frames needed before one dropped detail step comes back.
pub const RECOVER_FRAMES: u32 = 120;

/// Per-frame work limiter and detail level.
#[derive(Clone, Debug)]
pub struct FrameGovernor {
    budget_ms: f32,
    level: usize,
    stable_frames: u32,
    spent_ms: f32,
    mesh_started: usize,
    uploads_started: usize,
    mesh_cap: usize,
    upload_cap: usize,
    overruns: u64,
    level_changes: u64,
    pre_empt: bool,
}

impl FrameGovernor {
    pub fn new(budget_ms: f32) -> Self {
        let budget_ms = if budget_ms.is_finite() && budget_ms > 0.0 {
            budget_ms
        } else {
            DEFAULT_BUDGET_MS
        };
        let mut governor = Self {
            budget_ms,
            level: 0,
            stable_frames: 0,
            spent_ms: 0.0,
            mesh_started: 0,
            uploads_started: 0,
            mesh_cap: 4,
            upload_cap: 8,
            overruns: 0,
            level_changes: 0,
            pre_empt: true,
        };
        governor.apply_caps();
        governor
    }

    /// Governor with the 0.1.4 rule: drop a detail step only after an
    /// over-budget frame. Used by the stutter report as the before state.
    pub fn new_without_pre_empt(budget_ms: f32) -> Self {
        let mut governor = Self::new(budget_ms);
        governor.pre_empt = false;
        governor
    }

    pub fn budget_ms(&self) -> f32 { self.budget_ms }
    pub fn level(&self) -> usize { self.level }
    pub fn overruns(&self) -> u64 { self.overruns }
    pub fn level_changes(&self) -> u64 { self.level_changes }
    pub fn spent_ms(&self) -> f32 { self.spent_ms }
    pub fn mesh_cap(&self) -> usize { self.mesh_cap }
    pub fn upload_cap(&self) -> usize { self.upload_cap }

    fn apply_caps(&mut self) {
        let level = self.level.min(DETAIL_STEPS.len());
        self.mesh_cap = 4usize.saturating_sub(level).max(1);
        self.upload_cap = 8usize.saturating_sub(2 * level).max(2);
    }

    /// Cost of the detail steps that are active at `level`.
    pub fn detail_cost_at_level(level: usize) -> f32 {
        DETAIL_COSTS_MS
            .iter()
            .skip(level.min(DETAIL_STEPS.len()))
            .sum()
    }

    /// Cost of the detail steps that are active at the current level.
    pub fn active_detail_cost_ms(&self) -> f32 { Self::detail_cost_at_level(self.level) }

    /// Start a frame. `render_ms` is the time already used by work that cannot
    /// be skipped (simulation, rendering, input), without the detail steps.
    ///
    /// The governor adds the cost of the active detail steps. If that would
    /// already pass the budget, it drops detail steps before any work starts,
    /// so a busy frame does not need a frame over budget to react.
    pub fn begin_frame(&mut self, render_ms: f32) {
        let render_ms = if render_ms.is_finite() && render_ms > 0.0 {
            render_ms
        } else {
            0.0
        };
        while self.pre_empt
            && self.level < DETAIL_STEPS.len()
            && render_ms + Self::detail_cost_at_level(self.level) > self.budget_ms
        {
            self.level += 1;
            self.level_changes = self.level_changes.saturating_add(1);
        }
        self.spent_ms = render_ms + self.active_detail_cost_ms();
        self.mesh_started = 0;
        self.uploads_started = 0;
        self.apply_caps();
    }

    /// True when `estimate_ms` still fits in this frame's budget.
    pub fn can_spend(&self, estimate_ms: f32) -> bool {
        estimate_ms.is_finite() && estimate_ms >= 0.0 && self.spent_ms + estimate_ms <= self.budget_ms
    }

    /// Try to start one mesh job with the given cost.
    pub fn try_start_mesh(&mut self, cost_ms: f32) -> bool {
        if self.mesh_started >= self.mesh_cap || !self.can_spend(cost_ms) {
            return false;
        }
        self.mesh_started += 1;
        self.spent_ms += cost_ms.max(0.0);
        true
    }

    /// Try to start one chunk upload with the given cost.
    pub fn try_start_upload(&mut self, cost_ms: f32) -> bool {
        if self.uploads_started >= self.upload_cap || !self.can_spend(cost_ms) {
            return false;
        }
        self.uploads_started += 1;
        self.spent_ms += cost_ms.max(0.0);
        true
    }

    /// True when this detail step is active at the current level. The first
    /// dropped step is `DETAIL_STEPS[0]`.
    pub fn detail_enabled(&self, name: &str) -> bool {
        match DETAIL_STEPS.iter().position(|step| *step == name) {
            Some(index) => index >= self.level.min(DETAIL_STEPS.len()),
            None => true,
        }
    }

    /// Detail steps that are still active, in their normal order.
    pub fn active_detail_steps(&self) -> &'static [&'static str] {
        &DETAIL_STEPS[self.level.min(DETAIL_STEPS.len())..]
    }

    /// Finish a frame with its measured time. Returns true when the detail
    /// level changed for the next frame.
    pub fn end_frame(&mut self, frame_ms: f32) -> bool {
        if !frame_ms.is_finite() || frame_ms < 0.0 {
            return false;
        }
        if frame_ms > self.budget_ms {
            self.overruns = self.overruns.saturating_add(1);
            self.stable_frames = 0;
            if self.level < DETAIL_STEPS.len() {
                self.level += 1;
                self.level_changes = self.level_changes.saturating_add(1);
                self.apply_caps();
                return true;
            }
            false
        } else {
            // A frame that stays under the budget is a calm frame.
            self.stable_frames = self.stable_frames.saturating_add(1);
            if self.stable_frames >= RECOVER_FRAMES && self.level > 0 {
                self.level -= 1;
                self.level_changes = self.level_changes.saturating_add(1);
                self.stable_frames = 0;
                self.apply_caps();
                return true;
            }
            false
        }
    }

    pub fn summary(&self) -> String {
        format!(
            "frame governor: budget {:.1} ms, level {}/{}, active detail steps {}/{}, overruns {}",
            self.budget_ms,
            self.level,
            DETAIL_STEPS.len(),
            self.active_detail_steps().len(),
            DETAIL_STEPS.len(),
            self.overruns
        )
    }
}

/// Result of one scripted camera walk run.
#[derive(Clone, Debug, PartialEq)]
pub struct WalkReport {
    pub frames: usize,
    pub p99_ms: f32,
    pub max_ms: f32,
    pub over_budget_frames: usize,
    pub mesh_done: usize,
    pub uploads_done: usize,
    pub work_left: usize,
    pub max_level: usize,
    pub level_changes: u64,
}

const BASE_RENDER_MS: f32 = 8.0;
const HITCH_BASE_RENDER_MS: f32 = 22.0;
const MESH_COST_MS: f32 = 3.5;
const UPLOAD_COST_MS: f32 = 1.2;

/// Prepare a frame and start all work that fits in the budget.
/// Returns the frame time in milliseconds. Used by the walk and stutter tests.
pub fn run_governed_frame(
    governor: &mut FrameGovernor,
    render_ms: f32,
    queue_mesh: &mut usize,
    queue_uploads: &mut usize,
    mesh_done: &mut usize,
    uploads_done: &mut usize,
    mesh_cost_ms: f32,
    upload_cost_ms: f32,
) -> f32 {
    governor.begin_frame(render_ms);
    while *queue_mesh > 0 && governor.try_start_mesh(mesh_cost_ms) {
        *queue_mesh -= 1;
        *mesh_done += 1;
    }
    while *queue_uploads > 0 && governor.try_start_upload(upload_cost_ms) {
        *queue_uploads -= 1;
        *uploads_done += 1;
    }
    let ms = governor.spent_ms();
    governor.end_frame(ms);
    ms
}

/// Simulate a 1100-frame camera walk: calm frames, a walk into a busy town
/// (frames 200 to 320 add many mesh jobs and chunk uploads) and a render hitch
/// (frames 500 to 510). With `governor` disabled every frame does all new work
/// and keeps every detail step, like the client did before.
pub fn scripted_camera_walk(use_governor: bool, budget_ms: f32) -> WalkReport {
    let mut governor = FrameGovernor::new(budget_ms);
    let mut stats = FrameTimeStats::new(1100);
    let mut queue_mesh = 0usize;
    let mut queue_uploads = 0usize;
    let mut mesh_done = 0usize;
    let mut uploads_done = 0usize;
    let mut over_budget = 0usize;
    let mut max_level = 0usize;
    for frame in 0..1100usize {
        // New work from the camera move.
        if frame < 900 {
            if (200..=320).contains(&frame) {
                queue_mesh += 5;
                queue_uploads += 10;
            } else if frame % 4 == 0 {
                queue_mesh += 1;
                queue_uploads += 2;
            }
        }
        let rendering = if (500..=510).contains(&frame) {
            HITCH_BASE_RENDER_MS
        } else {
            BASE_RENDER_MS
        };
        let frame_ms = if use_governor {
            let ms = run_governed_frame(
                &mut governor,
                rendering,
                &mut queue_mesh,
                &mut queue_uploads,
                &mut mesh_done,
                &mut uploads_done,
                MESH_COST_MS,
                UPLOAD_COST_MS,
            );
            max_level = max_level.max(governor.level());
            ms
        } else {
            // No governor: finish every queued job this frame and keep all
            // detail steps.
            let detail: f32 = DETAIL_COSTS_MS.iter().sum();
            let mesh_now = queue_mesh;
            let uploads_now = queue_uploads;
            queue_mesh = 0;
            queue_uploads = 0;
            mesh_done += mesh_now;
            uploads_done += uploads_now;
            rendering + detail + mesh_now as f32 * MESH_COST_MS + uploads_now as f32 * UPLOAD_COST_MS
        };
        if frame_ms > budget_ms {
            over_budget += 1;
        }
        stats.record_ms(frame_ms);
    }
    WalkReport {
        frames: 1100,
        p99_ms: stats.p99_ms(),
        max_ms: stats.max_ms(),
        over_budget_frames: over_budget,
        mesh_done,
        uploads_done,
        work_left: queue_mesh + queue_uploads,
        max_level,
        level_changes: governor.level_changes(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_budget_falls_back_to_default() {
        let governor = FrameGovernor::new(f32::NAN);
        assert_eq!(governor.budget_ms(), DEFAULT_BUDGET_MS);
        let governor = FrameGovernor::new(-5.0);
        assert_eq!(governor.budget_ms(), DEFAULT_BUDGET_MS);
    }

    #[test]
    fn work_caps_and_budget_stop_extra_work() {
        let mut governor = FrameGovernor::new(33.4);
        // Level 0: detail steps cost 12 ms, so 10 ms render leaves 11.4 ms.
        governor.begin_frame(10.0);
        assert!((governor.spent_ms() - 22.0).abs() < 1e-4);
        assert!(governor.can_spend(11.0));
        assert!(!governor.can_spend(12.0));
        // Four mesh jobs fit by cap, but the budget stops after one.
        let mut started = 0;
        while governor.try_start_mesh(10.0) {
            started += 1;
        }
        assert_eq!(started, 1);
        assert!(governor.spent_ms() <= 33.4);
        governor.begin_frame(0.0);
        let mut uploads = 0;
        while governor.try_start_upload(0.1) {
            uploads += 1;
        }
        assert_eq!(uploads, 8);
        assert!(!governor.try_start_mesh(-1.0));
    }

    #[test]
    fn busy_frame_lowers_level_and_calm_frames_resume_work() {
        let mut governor = FrameGovernor::new(33.4);
        // Level 0: 4 mesh jobs per frame.
        governor.begin_frame(8.0);
        let mut started = 0;
        while governor.try_start_mesh(0.5) {
            started += 1;
        }
        assert_eq!(started, governor.mesh_cap());
        let mut jobs_before = started;
        assert_eq!(jobs_before, 4);
        // A busy frame lowers the level at once, before work starts.
        governor.begin_frame(22.0);
        assert_eq!(governor.level(), 1);
        assert!(!governor.detail_enabled("distant shadows"));
        let mut jobs_after = 0;
        while governor.try_start_mesh(0.5) {
            jobs_after += 1;
        }
        assert!(jobs_after < jobs_before, "busy frame must start less work: {jobs_after} vs {jobs_before}");
        assert_eq!(jobs_after, 3);
        assert_eq!(governor.mesh_cap(), 3);
        // Work resumes after calm frames: the level comes back to 0.
        for _ in 0..RECOVER_FRAMES {
            governor.begin_frame(8.0);
            assert!(governor.try_start_mesh(0.5));
            governor.end_frame(governor.spent_ms());
        }
        assert_eq!(governor.level(), 0);
        governor.begin_frame(8.0);
        let mut resumed = 0;
        while governor.try_start_mesh(0.5) {
            resumed += 1;
        }
        assert_eq!(resumed, 4);
        assert!(governor.detail_enabled("distant shadows"));
    }

    #[test]
    fn detail_steps_drop_in_order_and_come_back_last_first() {
        let mut governor = FrameGovernor::new(33.4);
        assert!(governor.detail_enabled("distant shadows"));
        assert!(governor.detail_enabled("extra particles"));
        assert!(governor.detail_enabled("far foliage"));
        assert!(governor.end_frame(40.0));
        assert!(!governor.detail_enabled("distant shadows"));
        assert!(governor.detail_enabled("extra particles"));
        assert_eq!(governor.level(), 1);
        assert_eq!(governor.mesh_cap(), 3);
        assert_eq!(governor.upload_cap(), 6);
        assert!(governor.end_frame(40.0));
        assert!(!governor.detail_enabled("extra particles"));
        assert!(governor.end_frame(40.0));
        assert_eq!(governor.active_detail_steps().len(), 0);
        // More overruns do not drop below zero steps.
        assert!(!governor.end_frame(40.0));
        assert_eq!(governor.level(), DETAIL_STEPS.len());
        // Calm frames bring back the last dropped step first.
        for _ in 0..RECOVER_FRAMES {
            governor.end_frame(10.0);
        }
        assert_eq!(governor.level(), 2);
        assert!(governor.detail_enabled("far foliage"));
        assert!(!governor.detail_enabled("extra particles"));
        assert_eq!(governor.summary().contains("budget 33.4 ms"), true);
    }

    #[test]
    fn scripted_camera_walk_holds_the_budget_with_the_governor() {
        let before = scripted_camera_walk(false, DEFAULT_BUDGET_MS);
        let after = scripted_camera_walk(true, DEFAULT_BUDGET_MS);
        println!(
            "camera walk before: p99 {:.1} ms, max {:.1} ms, over {}/{} frames, work left {}",
            before.p99_ms, before.max_ms, before.over_budget_frames, before.frames, before.work_left
        );
        println!(
            "camera walk after:  p99 {:.1} ms, max {:.1} ms, over {}/{} frames, work left {}, max level {}, level changes {}",
            after.p99_ms, after.max_ms, after.over_budget_frames, after.frames, after.work_left, after.max_level, after.level_changes
        );
        // Before: walking into town spikes well over the budget.
        assert!(before.over_budget_frames > 100, "{before:?}");
        assert!(before.p99_ms > 40.0, "{before:?}");
        assert!(before.max_ms > 45.0, "{before:?}");
        // After: the governor drops a detail step as soon as the frame would
        // pass the budget, so no frame passes the budget at all.
        assert!(after.p99_ms <= DEFAULT_BUDGET_MS + 0.01, "{after:?}");
        assert_eq!(after.over_budget_frames, 0, "{after:?}");
        assert!(after.max_ms <= DEFAULT_BUDGET_MS + 0.01, "{after:?}");
        // Work still finishes, and all generated work is done in both runs.
        assert_eq!(after.work_left, 0, "{after:?}");
        assert_eq!(before.work_left, 0);
        assert_eq!(after.mesh_done, before.mesh_done);
        assert_eq!(after.uploads_done, before.uploads_done);
        // The render hitch made the governor drop detail steps and recover.
        assert!(after.max_level >= 1, "{after:?}");
        assert!(after.level_changes >= 2, "{after:?}");
        assert_eq!(scripted_camera_walk(true, DEFAULT_BUDGET_MS), after);
    }
}
