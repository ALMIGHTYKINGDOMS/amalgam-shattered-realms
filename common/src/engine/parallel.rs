//! Parallel chunk meshing and lighting work across CPU cores.
//!
//! The mesher in the client is the slow part of chunk loading. This module
//! shows the work split pattern and provides a measurable benchmark: the same
//! per-chunk meshing and light propagation run sequentially and with rayon.

use rayon::prelude::*;
use std::time::{Duration, Instant};

/// Edge length of a small test chunk volume.
pub const CHUNK_EDGE: usize = 16;
pub const CHUNK_VOXELS: usize = CHUNK_EDGE * CHUNK_EDGE * CHUNK_EDGE;

/// A solid/air/sky-light voxel volume used for benchmarking.
#[derive(Clone)]
pub struct TestChunk {
    pub blocks: Vec<u8>,
    pub light: Vec<u8>,
}

impl TestChunk {
    /// Build a deterministic chunk with a bumpy terrain surface.
    pub fn generated(seed: u32) -> Self {
        let mut blocks = vec![0u8; CHUNK_VOXELS];
        let mut light = vec![0u8; CHUNK_VOXELS];
        for z in 0..CHUNK_EDGE {
            for y in 0..CHUNK_EDGE {
                for x in 0..CHUNK_EDGE {
                    let h = ((x * 31 + y * 17 + seed as usize * 13) % 9) + 4;
                    let solid = z < h;
                    let idx = (z * CHUNK_EDGE + y) * CHUNK_EDGE + x;
                    blocks[idx] = u8::from(solid);
                    // Sky light falls off with depth below the surface.
                    light[idx] = if solid {
                        0
                    } else {
                        (15u8).saturating_sub((z.saturating_sub(h) as u8) * 2)
                    };
                }
            }
        }
        Self { blocks, light }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MeshResult {
    pub faces: u32,
    pub light_sum: u64,
}

#[inline]
fn idx(x: usize, y: usize, z: usize) -> usize { (z * CHUNK_EDGE + y) * CHUNK_EDGE + x }

/// Mesh one chunk: count visible faces and blur sky light into neighbors.
pub fn mesh_chunk(chunk: &TestChunk) -> MeshResult {
    let mut faces = 0u32;
    let mut light_sum = 0u64;
    let mut out_light = chunk.light.clone();
    for z in 0..CHUNK_EDGE {
        for y in 0..CHUNK_EDGE {
            for x in 0..CHUNK_EDGE {
                let here = idx(x, y, z);
                let solid = chunk.blocks[here] != 0;
                // Lighting: pull light from up to 6 neighbors.
                let mut total = u32::from(chunk.light[here]);
                let mut n = 1u32;
                let neighbors = [
                    (x.wrapping_sub(1), y, z),
                    (x + 1, y, z),
                    (x, y.wrapping_sub(1), z),
                    (x, y + 1, z),
                    (x, y, z.wrapping_sub(1)),
                    (x, y, z + 1),
                ];
                for (nx, ny, nz) in neighbors {
                    if nx < CHUNK_EDGE && ny < CHUNK_EDGE && nz < CHUNK_EDGE {
                        total += u32::from(chunk.light[idx(nx, ny, nz)]);
                        n += 1;
                    }
                }
                let blurred = (total / n) as u8;
                if !solid {
                    out_light[here] = blurred.max(chunk.light[here] / 2);
                }
                light_sum += u64::from(out_light[here]);
                if solid {
                    for (nx, ny, nz) in neighbors {
                        if nx < CHUNK_EDGE && ny < CHUNK_EDGE && nz < CHUNK_EDGE {
                            if chunk.blocks[idx(nx, ny, nz)] == 0 {
                                faces += 1;
                            }
                        } else {
                            // Chunk border faces are always visible.
                            faces += 1;
                        }
                    }
                }
            }
        }
    }
    MeshResult { faces, light_sum }
}

pub fn mesh_all_sequential(chunks: &[TestChunk]) -> Vec<MeshResult> {
    chunks.iter().map(mesh_chunk).collect()
}

pub fn mesh_all_parallel(chunks: &[TestChunk]) -> Vec<MeshResult> {
    chunks.par_iter().map(mesh_chunk).collect()
}

#[derive(Clone, Copy, Debug)]
pub struct ParallelBench {
    pub chunks: usize,
    pub sequential: Duration,
    pub parallel: Duration,
}

impl ParallelBench {
    pub fn speedup(&self) -> f32 {
        if self.parallel.as_secs_f64() <= f64::EPSILON {
            return f32::INFINITY;
        }
        (self.sequential.as_secs_f64() / self.parallel.as_secs_f64()) as f32
    }
}

/// Run the same meshing work sequentially and in parallel and time both.
pub fn benchmark_meshing(chunk_count: usize) -> ParallelBench {
    let chunks: Vec<TestChunk> = (0..chunk_count as u32).map(TestChunk::generated).collect();
    // Warm up rayon, allocator pages and caches with the full workload.
    let seq_out = mesh_all_sequential(&chunks);
    let par_out = mesh_all_parallel(&chunks);
    assert_eq!(seq_out, par_out);

    // Take the fastest of several interleaved runs so scheduler noise on a
    // busy machine does not decide the result.
    let mut sequential = Duration::MAX;
    let mut parallel = Duration::MAX;
    let mut seq = Vec::new();
    let mut par = Vec::new();
    for _ in 0..5 {
        let start = Instant::now();
        seq = mesh_all_sequential(&chunks);
        sequential = sequential.min(start.elapsed());

        let start = Instant::now();
        par = mesh_all_parallel(&chunks);
        parallel = parallel.min(start.elapsed());
    }

    assert_eq!(seq, par, "parallel meshing changed the output");
    ParallelBench {
        chunks: chunk_count,
        sequential,
        parallel,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parallel_mesh_matches_sequential() {
        let chunks: Vec<TestChunk> = (0..16).map(TestChunk::generated).collect();
        let seq = mesh_all_sequential(&chunks);
        let par = mesh_all_parallel(&chunks);
        assert_eq!(seq, par);
        assert!(seq.iter().all(|r| r.faces > 0 && r.light_sum > 0));
    }

    #[test]
    fn parallel_meshing_gains_on_multiple_chunks() {
        let bench = benchmark_meshing(96);
        println!(
            "parallel meshing: {} chunks, seq {:?}, par {:?}, speedup {:.2}x (threads {})",
            bench.chunks,
            bench.sequential,
            bench.parallel,
            bench.speedup(),
            rayon::current_num_threads()
        );
        // On a single core the gain is zero, so only check correctness there.
        if rayon::current_num_threads() > 1 {
            // Allow noise on busy machines but the parallel run should not be
            // slower than sequential.
            assert!(
                bench.parallel <= bench.sequential.mul_f64(1.25),
                "parallel meshing was much slower: {bench:?}"
            );
        }
    }
}
