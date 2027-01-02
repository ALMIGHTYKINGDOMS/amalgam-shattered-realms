//! Fixed-seed world generation timing, deterministic counts and memory.
//! Run with:
//! `cargo test -p veloren-world --release --test worldgen_timing -- --nocapture`
//!
//! Wall-clock time depends on machine load, so the pass/fail check uses
//! deterministic counts (number of searches, path searches and site
//! establishments) and a checksum of the generated world. The elapsed time is
//! printed as a recorded measurement and only fails on a very large ceiling so
//! a hang is still caught.

use std::sync::Mutex;
use std::time::Instant;
use common::engine::{memory, perf};
use veloren_world::{
    World, WorldGenerateStage,
    sim::{DEFAULT_WORLD_MAP, DEFAULT_WORLD_SEED, FileOpts, WorldOpts},
};

/// Ceiling for a hung run only. It must pass while other Rust builds run.
const HANG_CEILING_MS: u128 = 180_000;
/// Recorded measurement target on a quiet machine, in milliseconds.
const MEASURE_TARGET_MS: f64 = 10_200.0;

/// Deterministic work counts for seed 130626853 on the default map.
/// These must match the recorded baseline values.
const EXPECTED_SEARCHES: u64 = 48;
const EXPECTED_ESTABLISH: u64 = 41;
const EXPECTED_PATH_SEARCHES: u64 = 139;
const EXPECTED_CHECKSUM: u64 = 0x2cb6_053e_00b8_529a;

fn world_checksum(world: &World) -> u64 {
    let size = world.sim().get_size();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for y in 0..size.y as i32 {
        for x in 0..size.x as i32 {
            let Some(chunk) = world.sim().get(vek::Vec2::new(x, y)) else {
                continue;
            };
            for byte in chunk.alt.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
            hash ^= u64::from(chunk.path.0.neighbors);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

#[test]
fn worldgen_fixed_seed_timing() {
    let baseline_memory = memory::working_set_bytes();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let start = Instant::now();
    let last = Mutex::new((start, String::from("start")));
    let stages: Mutex<Vec<(String, u128)>> = Mutex::new(Vec::new());
    let peak_memory = Mutex::new(baseline_memory.unwrap_or(0));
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
            if let Some(bytes) = memory::working_set_bytes() {
                let mut peak = peak_memory.lock().unwrap();
                *peak = (*peak).max(bytes);
            }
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
    let steady_memory = memory::working_set_bytes();
    let peak_memory = peak_memory.into_inner().unwrap().max(steady_memory.unwrap_or(0));
    let ms = elapsed.as_secs_f64() * 1000.0;
    // Touch the result so the generation is not optimized away.
    let chunks = world.sim().get_size();
    println!(
        "worldgen fixed seed {}: {:.1} ms (sim size {}x{})",
        DEFAULT_WORLD_SEED, ms, chunks.x, chunks.y
    );
    println!(
        "  timing: measured {:.1} ms, quiet-machine target {:.1} ms, {}",
        ms,
        MEASURE_TARGET_MS,
        if ms <= MEASURE_TARGET_MS {
            "under target"
        } else {
            "over target (machine load?)"
        }
    );
    for (label, ms) in stages.into_inner().unwrap() {
        println!("  stage {label}: {ms} ms");
    }
    let searches = perf::CIV_SEARCH.snapshot().count;
    let establish = perf::CIV_ESTABLISH.snapshot().count;
    let path_searches = perf::CIV_FIND_PATH.snapshot().count;
    let checksum = world_checksum(&world);
    println!(
        "  work: civ_search={searches} civ_establish={establish} civ_find_path={path_searches} checksum={checksum:#018x}"
    );
    println!(
        "  memory: baseline={} peak={} steady={} delta={}",
        baseline_memory.map_or("n/a".to_string(), memory::format_bytes),
        memory::format_bytes(peak_memory),
        steady_memory.map_or("n/a".to_string(), memory::format_bytes),
        baseline_memory
            .zip(steady_memory)
            .map_or("n/a".to_string(), |(b, s)| memory::format_bytes(s.saturating_sub(b)))
    );
    for line in perf::report_nonzero().lines() {
        println!("  perf {}", line.trim_end());
    }
    perf::reset_all();

    // Deterministic checks: these do not depend on machine load.
    assert_eq!(searches, EXPECTED_SEARCHES, "civ site searches changed");
    assert_eq!(establish, EXPECTED_ESTABLISH, "civ establishments changed");
    assert_eq!(path_searches, EXPECTED_PATH_SEARCHES, "civ path searches changed");
    assert_eq!(checksum, EXPECTED_CHECKSUM, "generated world changed");
    assert!((chunks.x, chunks.y) == (1024, 1024));
    assert!(peak_memory >= steady_memory.unwrap_or(0));
    assert!(steady_memory.unwrap_or(0) > 0);
    assert!(
        elapsed.as_millis() <= HANG_CEILING_MS,
        "worldgen seed {} took {} ms, over the {} ms hang ceiling",
        DEFAULT_WORLD_SEED,
        elapsed.as_millis(),
        HANG_CEILING_MS
    );
}
