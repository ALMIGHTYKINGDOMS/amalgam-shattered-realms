//! Headless engine benchmark. It runs one frame of engine work for a fixed
//! number of frames, prints the average frame time, and fails when the average
//! is slower than the limit.

use veloren_common::engine::{
    audio::{SpatialParams, spatialize},
    frame_stats::{FrameTimeStats, evaluate_benchmark},
    hit::{melee_hits_capsule, projectile_hits_capsule},
    occlusion::{ChunkColumns, LodConfig, is_visible},
    parallel::{TestChunk, benchmark_meshing, mesh_chunk},
    streaming::{ChunkStreamer, StreamingConfig},
};
use std::time::{Duration, Instant};
use vek::{Vec2, Vec3};

/// Average frame time limit in milliseconds for the engine work below.
/// A 60 FPS budget is 16.6 ms for everything; this engine-only work must stay
/// well under it. Raise this only with a measured reason.
const FRAME_LIMIT_MS: f32 = 12.0;
const FRAMES: u32 = 60;

fn build_columns() -> ChunkColumns {
    let mut cols = ChunkColumns::new();
    for x in -8..=8 {
        for z in -8..=8 {
            // A rolling hill height field.
            let top = 20.0 + ((x * 3 + z * 5) as f32).sin() * 4.0;
            cols.insert(Vec2::new(x, z), top);
        }
    }
    cols
}

fn main_workload(streamer: &mut ChunkStreamer, cols: &ChunkColumns, chunks: &[TestChunk], frame: u32) {
    // 1. Streaming: plan chunk requests for this frame.
    let center = Vec2::new((frame as i32) / 4, 0);
    let requests = streamer.update(center, Vec2::new(1, 0));
    for req in requests {
        streamer.on_chunk_ready(req);
    }
    streamer.evict_far(center);

    // 2. Chunk meshing and lighting for two chunks.
    for chunk in chunks.iter().take(2) {
        let result = mesh_chunk(chunk);
        std::hint::black_box(result);
    }

    // 3. Occlusion and LOD for the visible chunks around the camera.
    let cam = Vec3::new(center.x as f32 + 0.5, 24.0, center.y as f32 + 0.5);
    let lod = LodConfig::default();
    for dx in -4..=4 {
        for dz in -4..=4 {
            let target = center + Vec2::new(dx, dz);
            let top = cols.get(target).unwrap_or(20.0);
            std::hint::black_box(is_visible(cols, cam, target, top, 0.5));
            let dist = ((dx * dx + dz * dz) as f32).sqrt();
            std::hint::black_box(lod.lod_for(dist, None));
        }
    }

    // 4. Hit tests: a melee swing and a projectile sweep.
    for i in 0..32 {
        let target = Vec3::new(0.0, 0.0, 2.0 + i as f32 * 0.1);
        std::hint::black_box(melee_hits_capsule(
            Vec3::zero(),
            Vec3::unit_z(),
            3.0,
            0.8,
            target,
            target + Vec3::new(0.0, 1.8, 0.0),
            0.4,
        ));
        std::hint::black_box(projectile_hits_capsule(
            Vec3::new(-5.0, 1.0, i as f32 * 0.05),
            Vec3::new(15.0, 1.0, i as f32 * 0.05),
            Vec3::new(5.0, 0.0, 0.0),
            Vec3::new(5.0, 1.8, 0.0),
            0.4,
            0.1,
        ));
    }

    // 5. Spatial audio for nearby mobs.
    let params = SpatialParams::default();
    for i in 0..16 {
        let emitter = Vec3::new((i as f32 - 8.0) * 2.0, 0.0, 6.0);
        std::hint::black_box(spatialize(Vec3::zero(), Vec3::unit_x(), emitter, params));
    }
}

#[test]
fn engine_frame_budget_is_met() {
    let cols = build_columns();
    let chunks: Vec<TestChunk> = (0..4).map(TestChunk::generated).collect();
    let mut streamer = ChunkStreamer::new(StreamingConfig::default());

    // Warm up caches so the first frame is not counted.
    for frame in 0..4 {
        main_workload(&mut streamer, &cols, &chunks, frame);
    }

    let mut samples = Vec::with_capacity(FRAMES as usize);
    let mut stats = FrameTimeStats::new(FRAMES as usize);
    for frame in 0..FRAMES {
        let start = Instant::now();
        main_workload(&mut streamer, &cols, &chunks, frame);
        let elapsed = start.elapsed().max(Duration::from_nanos(1));
        stats.record(elapsed);
        samples.push(elapsed.as_secs_f32() * 1000.0);
    }

    let result = evaluate_benchmark(&samples, FRAME_LIMIT_MS);
    println!(
        "engine frame benchmark: {} frames, average {:.3} ms, p99 {:.3} ms, limit {:.1} ms",
        result.frames, result.average_ms, result.p99_ms, result.limit_ms
    );
    println!("frame overlay: {}", stats.overlay_text());
    assert!(
        result.passed(),
        "engine frame time got worse: average {:.3} ms is above the {:.1} ms limit",
        result.average_ms,
        FRAME_LIMIT_MS
    );
}

#[test]
fn parallel_meshing_gain_is_measured() {
    let bench = benchmark_meshing(64);
    println!(
        "chunk meshing gain: {} chunks, sequential {:?}, parallel {:?}, speedup {:.2}x",
        bench.chunks,
        bench.sequential,
        bench.parallel,
        bench.speedup()
    );
    assert!(bench.chunks == 64);
    assert!(bench.sequential > Duration::ZERO);
    assert!(bench.parallel > Duration::ZERO);
}
