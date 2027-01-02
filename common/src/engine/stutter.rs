//! Stutter report: ten scripted camera paths of 600 frames each, with p50,
//! p95, p99 and max frame time per path.
//!
//! Each path is a deterministic headless model: a base render time, new mesh
//! jobs and chunk uploads from the camera move, a busy stretch, and for two
//! paths a short render spike. The same governor code runs the frames, so the
//! report shows what the governor does to each path.

use super::frame_governor::{
    DETAIL_COSTS_MS, DEFAULT_BUDGET_MS, FrameGovernor, run_governed_frame,
};

/// Frames in each scripted path.
pub const STUTTER_FRAMES: usize = 600;

/// One scripted path.
#[derive(Clone, Copy, Debug)]
pub struct PathProfile {
    pub name: &'static str,
    pub description: &'static str,
    pub base_render_ms: f32,
    /// Frames where the camera moves fast and adds extra work.
    pub burst: (usize, usize),
    pub burst_mesh: usize,
    pub burst_uploads: usize,
    pub calm_mesh_every: usize,
    pub mesh_cost_ms: f32,
    pub upload_cost_ms: f32,
    /// Optional short render spike: (first frame, last frame, render ms).
    pub render_spike: Option<(usize, usize, f32)>,
}

const fn path(
    name: &'static str,
    description: &'static str,
    base_render_ms: f32,
    burst: (usize, usize),
    burst_mesh: usize,
    burst_uploads: usize,
    calm_mesh_every: usize,
    mesh_cost_ms: f32,
    upload_cost_ms: f32,
    render_spike: Option<(usize, usize, f32)>,
) -> PathProfile {
    PathProfile {
        name,
        description,
        base_render_ms,
        burst,
        burst_mesh,
        burst_uploads,
        calm_mesh_every,
        mesh_cost_ms,
        upload_cost_ms,
        render_spike,
    }
}

/// The ten paths of the report, in table order.
pub fn profiles() -> [PathProfile; 10] {
    [
        path(
            "town",
            "walk through a town",
            8.0,
            (100, 220),
            5,
            10,
            4,
            3.5,
            1.2,
            None,
        ),
        path(
            "forest",
            "walk through forest",
            7.0,
            (150, 200),
            3,
            5,
            5,
            2.8,
            1.0,
            None,
        ),
        path(
            "cave",
            "walk through a cave",
            9.0,
            (100, 160),
            4,
            6,
            4,
            3.2,
            1.1,
            None,
        ),
        path(
            "water",
            "walk along water",
            8.0,
            (120, 180),
            3,
            7,
            4,
            3.0,
            1.3,
            None,
        ),
        path(
            "night",
            "walk at night with lights",
            9.0,
            (80, 140),
            3,
            5,
            5,
            3.0,
            1.1,
            None,
        ),
        path(
            "snow",
            "walk through snow",
            8.0,
            (90, 150),
            3,
            5,
            5,
            2.8,
            1.0,
            None,
        ),
        path(
            "crowd",
            "crowd of NPCs",
            10.0,
            (120, 220),
            4,
            4,
            6,
            2.5,
            0.9,
            None,
        ),
        path(
            "big_build",
            "big player build",
            11.0,
            (60, 200),
            5,
            8,
            3,
            3.8,
            1.3,
            Some((130, 135, 22.0)),
        ),
        path(
            "battle",
            "battle with many effects",
            12.0,
            (80, 220),
            5,
            8,
            3,
            3.5,
            1.2,
            Some((150, 155, 22.0)),
        ),
        path(
            "flying",
            "flying over the map",
            8.0,
            (100, 180),
            5,
            8,
            4,
            3.5,
            1.1,
            None,
        ),
    ]
}

/// Result of one path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StutterRow {
    pub name: &'static str,
    pub description: &'static str,
    pub frames: usize,
    pub p50_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub max_ms: f32,
    pub over_budget_frames: usize,
    pub max_level: usize,
    pub work_left: usize,
}

fn percentile(sorted: &[f32], p: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = ((p / 100.0) * sorted.len() as f32).ceil() as usize;
    let index = rank.saturating_sub(1).min(sorted.len() - 1);
    sorted[index]
}

/// Run one path. With `pre_empt` false the governor behaves like 0.1.4: it
/// drops a detail step only after an over-budget frame. With true (0.1.5) it
/// drops a step before work starts when the frame would pass the budget.
pub fn run_path(profile: &PathProfile, use_governor: bool, pre_empt: bool, budget_ms: f32) -> StutterRow {
    let mut governor = if pre_empt {
        FrameGovernor::new(budget_ms)
    } else {
        FrameGovernor::new_without_pre_empt(budget_ms)
    };
    let mut frames_ms = Vec::with_capacity(STUTTER_FRAMES);
    let mut queue_mesh = 0usize;
    let mut queue_uploads = 0usize;
    let mut mesh_done = 0usize;
    let mut uploads_done = 0usize;
    let mut over = 0usize;
    let mut max_level = 0usize;
    for frame in 0..STUTTER_FRAMES {
        if (profile.burst.0..=profile.burst.1).contains(&frame) {
            queue_mesh += profile.burst_mesh;
            queue_uploads += profile.burst_uploads;
        } else if profile.calm_mesh_every > 0 && frame % profile.calm_mesh_every == 0 {
            queue_mesh += 1;
            queue_uploads += 2;
        }
        let rendering = match profile.render_spike {
            Some((start, end, ms)) if (start..=end).contains(&frame) => ms,
            _ => profile.base_render_ms,
        };
        let frame_ms = if use_governor {
            let ms = run_governed_frame(
                &mut governor,
                rendering,
                &mut queue_mesh,
                &mut queue_uploads,
                &mut mesh_done,
                &mut uploads_done,
                profile.mesh_cost_ms,
                profile.upload_cost_ms,
            );
            max_level = max_level.max(governor.level());
            ms
        } else {
            let detail: f32 = DETAIL_COSTS_MS.iter().sum();
            let mesh_now = queue_mesh;
            let uploads_now = queue_uploads;
            queue_mesh = 0;
            queue_uploads = 0;
            mesh_done += mesh_now;
            uploads_done += uploads_now;
            rendering
                + detail
                + mesh_now as f32 * profile.mesh_cost_ms
                + uploads_now as f32 * profile.upload_cost_ms
        };
        if frame_ms > budget_ms {
            over += 1;
        }
        frames_ms.push(frame_ms);
    }
    let mut sorted = frames_ms.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    StutterRow {
        name: profile.name,
        description: profile.description,
        frames: STUTTER_FRAMES,
        p50_ms: percentile(&sorted, 50.0),
        p95_ms: percentile(&sorted, 95.0),
        p99_ms: percentile(&sorted, 99.0),
        max_ms: *sorted.last().unwrap_or(&0.0),
        over_budget_frames: over,
        max_level,
        work_left: queue_mesh + queue_uploads,
    }
}

/// Run all ten paths.
pub fn report(use_governor: bool, pre_empt: bool, budget_ms: f32) -> Vec<StutterRow> {
    profiles()
        .iter()
        .map(|profile| run_path(profile, use_governor, pre_empt, budget_ms))
        .collect()
}

/// Rows sorted by max frame time, worst first.
pub fn worst_first(rows: &[StutterRow]) -> Vec<StutterRow> {
    let mut sorted = rows.to_vec();
    sorted.sort_by(|a, b| {
        b.max_ms
            .partial_cmp(&a.max_ms)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                b.p99_ms
                    .partial_cmp(&a.p99_ms)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });
    sorted
}

/// Markdown table of the report.
pub fn markdown_table(rows: &[StutterRow], budget_ms: f32) -> String {
    let mut out = String::new();
    out.push_str("| Path | Description | p50 ms | p95 ms | p99 ms | max ms | Frames over budget |\n");
    out.push_str("|---|---|---:|---:|---:|---:|---:|\n");
    for row in rows {
        out.push_str(&format!(
            "| {} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {} / {} |\n",
            row.name,
            row.description,
            row.p50_ms,
            row.p95_ms,
            row.p99_ms,
            row.max_ms,
            row.over_budget_frames,
            row.frames
        ));
    }
    out.push_str(&format!(
        "\nBudget is {:.1} ms per frame; {} frames per path.\n",
        budget_ms, STUTTER_FRAMES
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stutter_report_has_ten_paths_and_fixes_the_worst_two() {
        let rows_before = report(true, false, DEFAULT_BUDGET_MS);
        let rows_after = report(true, true, DEFAULT_BUDGET_MS);
        assert_eq!(rows_before.len(), 10);
        assert_eq!(rows_after.len(), 10);
        for row in &rows_after {
            assert_eq!(row.frames, STUTTER_FRAMES);
            assert_eq!(row.work_left, 0, "{:?}", row);
            assert!(row.p50_ms <= row.p95_ms);
            assert!(row.p95_ms <= row.p99_ms);
            assert!(row.p99_ms <= row.max_ms);
            assert!(
                row.p99_ms <= DEFAULT_BUDGET_MS + 0.01,
                "path {} passes the budget after the fix: {:?}",
                row.name,
                row
            );
            assert_eq!(row.over_budget_frames, 0, "{:?}", row);
        }
        // Before the fix the worst two paths are the big build and the battle.
        let worst = worst_first(&rows_before);
        let mut worst_names: Vec<&str> = worst.iter().take(2).map(|row| row.name).collect();
        worst_names.sort();
        assert_eq!(worst_names, vec!["battle", "big_build"], "before rows: {:?}", rows_before);
        for name in &worst_names {
            let before = rows_before.iter().find(|row| row.name == *name).unwrap();
            let after = rows_after.iter().find(|row| row.name == *name).unwrap();
            assert!(before.max_ms > DEFAULT_BUDGET_MS, "{:?}", before);
            assert!(after.max_ms <= DEFAULT_BUDGET_MS + 0.01, "{:?}", after);
            assert!(after.max_ms < before.max_ms, "{:?} -> {:?}", before, after);
        }
        // Every other path already held the budget before the fix.
        for row in &rows_before {
            if !worst_names.contains(&row.name) {
                assert!(row.max_ms <= DEFAULT_BUDGET_MS + 0.01, "{:?}", row);
            }
        }
        println!("{}", markdown_table(&rows_after, DEFAULT_BUDGET_MS));
        let mut before_table = String::from("before fix (worst two):\n");
        for row in worst.iter().take(2) {
            before_table.push_str(&format!(
                "{} p50 {:.1} p95 {:.1} p99 {:.1} max {:.1} over {} max_level {}\n",
                row.name, row.p50_ms, row.p95_ms, row.p99_ms, row.max_ms, row.over_budget_frames, row.max_level
            ));
        }
        println!("{}", before_table);
    }
}
