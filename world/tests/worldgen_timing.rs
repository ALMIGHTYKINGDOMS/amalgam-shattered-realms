//! Fixed-seed world generation timing. Run with:
//! `cargo test -p veloren-world --release --test worldgen_timing -- --nocapture`
//!
//! The test prints the elapsed time for `DEFAULT_WORLD_SEED` and a stage
//! breakdown so a change to world generation can be compared before and after.

use std::sync::Mutex;
use std::time::Instant;
use common::engine::perf;
use veloren_world::{
    World, WorldGenerateStage,
    sim::{DEFAULT_WORLD_MAP, DEFAULT_WORLD_SEED, FileOpts, WorldOpts},
};

/// Regression budget for this seed on the engine machine, in milliseconds.
/// Before the A* walkability cache the same seed took about 11.6 s.
const WORLDGEN_BUDGET_MS: u128 = 10_200;

#[test]
fn worldgen_fixed_seed_timing() {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let start = Instant::now();
    let last = Mutex::new((start, String::from("start")));
    let stages: Mutex<Vec<(String, u128)>> = Mutex::new(Vec::new());
    let (world, _index) = World::generate(
        DEFAULT_WORLD_SEED,
        WorldOpts {
            seed_elements: true,
            world_file: FileOpts::LoadAsset(DEFAULT_WORLD_MAP.into()),
            calendar: None,
        },
        &pool,
        &|stage| {
            let now = Instant::now();
            let label = match stage {
                WorldGenerateStage::WorldSimGenerate(_) => "world_sim",
                WorldGenerateStage::WorldCivGenerate(_) => "civs",
                WorldGenerateStage::EconomySimulation => "economy",
                WorldGenerateStage::SpotGeneration => "spots",
            };
            let mut last = last.lock().unwrap();
            stages.lock().unwrap().push((
                last.1.clone(),
                now.duration_since(last.0).as_millis(),
            ));
            *last = (now, label.to_string());
        },
    );
    let elapsed = start.elapsed();
    // Touch the result so the generation is not optimized away.
    let chunks = world.sim().get_size();
    println!(
        "worldgen fixed seed {}: {:.1} ms (sim size {}x{})",
        DEFAULT_WORLD_SEED,
        elapsed.as_secs_f64() * 1000.0,
        chunks.x,
        chunks.y
    );
    for (label, ms) in stages.into_inner().unwrap() {
        println!("  stage {label}: {ms} ms");
    }
    let sample = perf::WORLD_GEN.snapshot();
    println!(
        "  perf world_gen: count={} avg={:.1} ms max={:.1} ms",
        sample.count,
        sample.average_ms(),
        sample.max_ms()
    );
    for line in perf::report_nonzero().lines() {
        println!("  perf {line}");
    }
    perf::reset_all();
    // A busy shared machine can be slower than the budget, so an explicit
    // override is allowed for that case. The default stays at 10.2 s.
    let budget_ms = std::env::var("AMALGAM_WORLDGEN_BUDGET_MS")
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(WORLDGEN_BUDGET_MS);
    assert!(
        elapsed.as_millis() <= budget_ms,
        "worldgen seed {} took {} ms, over the {} ms budget",
        DEFAULT_WORLD_SEED,
        elapsed.as_millis(),
        budget_ms
    );
}
