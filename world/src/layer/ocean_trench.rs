//! Turns deep trench sites into terrain: volcanic chimney formations and
//! glowing vents on the sea floor. Trench-only life is spawned by the ocean
//! life layer for the same deterministic trench site.

use crate::{Canvas, config::CONFIG, sim::SimChunk};
use common::{
    ocean_trench,
    terrain::{Block, BlockKind},
};
use vek::{Rgb, Vec2, Vec3};

pub fn apply_ocean_trench_to(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    sim_chunk: &SimChunk,
    chunk_pos: Vec2<i32>,
) {
    let depth = (CONFIG.sea_level as f32 - sim_chunk.alt).max(0.0);
    let Some(site) = ocean_trench::trench_for_chunk(chunk_pos, depth, sim_chunk.temp) else {
        return;
    };
    let floor_z = sim_chunk.alt.floor() as i32;
    let rock = Block::new(BlockKind::Rock, Rgb::new(38, 32, 44));
    let dark_rock = Block::new(BlockKind::Rock, Rgb::new(24, 20, 30));
    let hot = Block::new(BlockKind::GlowingRock, Rgb::new(236, 96, 32));
    let ember = Block::new(BlockKind::GlowingRock, Rgb::new(250, 166, 62));
    for chimney in &site.chimneys {
        let base = Vec3::new(
            chunk_wpos2d.x + chimney.pos.x,
            chunk_wpos2d.y + chimney.pos.y,
            floor_z,
        );
        for z in 0..chimney.height as i32 {
            let block = if z == 0 {
                dark_rock
            } else if z == chimney.height as i32 - 1 {
                ember
            } else {
                rock
            };
            canvas.set(base + Vec3::unit_z() * z, block);
        }
    }
    for vent in &site.vents {
        let base = Vec3::new(chunk_wpos2d.x + vent.pos.x, chunk_wpos2d.y + vent.pos.y, floor_z + 1);
        canvas.set(base, hot);
        canvas.set(base + Vec3::unit_z(), ember);
    }
}
