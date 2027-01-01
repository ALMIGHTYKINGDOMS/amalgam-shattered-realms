//! Overworld block library yards.
//!
//! Deterministic yards of library blocks are placed near the surface so every
//! new block type generates in the overworld. Each yard holds up to
//! `SITE_BLOCKS` blocks on a 4-wide grid.

use common::{overworld_blocks, terrain::Block};
use vek::{Vec2, Vec3};

use crate::Canvas;

fn in_chunk(pos: Vec2<i32>, chunk_wpos2d: Vec2<i32>, chunk_size: Vec2<i32>) -> bool {
    pos.x >= chunk_wpos2d.x
        && pos.x < chunk_wpos2d.x + chunk_size.x
        && pos.y >= chunk_wpos2d.y
        && pos.y < chunk_wpos2d.y + chunk_size.y
}

fn ground_z(col: &crate::column::ColumnSample<'_>) -> i32 {
    col.alt.max(col.water_level).floor() as i32 + 1
}

/// Place overworld block library yards that overlap a chunk.
pub fn apply_overworld_block_library_to(canvas: &mut Canvas, chunk_wpos2d: Vec2<i32>) {
    let area = canvas.area();
    let chunk_size = Vec2::new(area.size().w as i32, area.size().h as i32);
    let chunk_center = chunk_wpos2d + chunk_size / 2;
    let reach = chunk_size.x.max(chunk_size.y) + 8;
    for site in overworld_blocks::placement_sites() {
        let center = Vec2::new(site.pos[0], site.pos[1]);
        if (chunk_center - center).magnitude_squared() > reach * reach {
            continue;
        }
        for (index, block_id) in site.blocks.iter().enumerate() {
            let Some(def) = overworld_blocks::block_by_id(block_id) else {
                continue;
            };
            let offset = Vec2::new((index % 4) as i32 - 2, (index / 4) as i32 - 1);
            let wpos2d = center + offset;
            if !in_chunk(wpos2d, chunk_wpos2d, chunk_size) {
                continue;
            }
            let Some(col) = canvas.col_or_gen(wpos2d).map(|col| col.into_owned()) else {
                continue;
            };
            let base_z = ground_z(&col);
            canvas.set(
                Vec3::new(wpos2d.x, wpos2d.y, base_z),
                overworld_blocks::block_from_def(def),
            );
        }
    }
}
