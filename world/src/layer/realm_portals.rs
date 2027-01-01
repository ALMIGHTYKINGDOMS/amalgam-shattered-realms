//! Overworld rune stone boulders used for realm portal frame recipes.

use common::{realm_portals, terrain::Block};
use vek::{Vec2, Vec3};

use crate::{Canvas, column::ColumnSample};

/// Fixed overworld places where rune stone boulders generate.
pub fn rune_stone_sites() -> &'static [[i32; 2]] {
    &[
        [24, 18],
        [52, -16],
        [-28, 32],
        [70, 44],
        [12, -42],
        [-46, -20],
        [96, 12],
        [38, 78],
    ]
}

fn in_chunk(pos: Vec2<i32>, chunk_wpos2d: Vec2<i32>, chunk_size: Vec2<i32>) -> bool {
    pos.x >= chunk_wpos2d.x
        && pos.x < chunk_wpos2d.x + chunk_size.x
        && pos.y >= chunk_wpos2d.y
        && pos.y < chunk_wpos2d.y + chunk_size.y
}

fn ground_z(col: &ColumnSample<'_>) -> i32 {
    col.alt.max(col.water_level).floor() as i32 + 1
}

/// Place rune stone boulders in the overworld.
pub fn apply_realm_portals_to(canvas: &mut Canvas, chunk_wpos2d: Vec2<i32>) {
    let area = canvas.area();
    let chunk_size = Vec2::new(area.size().w as i32, area.size().h as i32);
    let block: Block = realm_portals::rune_stone_block();
    for site in rune_stone_sites() {
        let center = Vec2::new(site[0], site[1]);
        for dx in 0..=1 {
            for dy in 0..=1 {
                let wpos2d = center + Vec2::new(dx, dy);
                if !in_chunk(wpos2d, chunk_wpos2d, chunk_size) {
                    continue;
                }
                let Some(col) = canvas.col_or_gen(wpos2d).map(|col| col.into_owned()) else {
                    continue;
                };
                let base_z = ground_z(&col);
                canvas.set(Vec3::new(wpos2d.x, wpos2d.y, base_z), block);
                canvas.set(Vec3::new(wpos2d.x, wpos2d.y, base_z + 1), block);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rune_stone_boulders_have_fixed_overworld_sites() {
        assert!(rune_stone_sites().len() >= 4);
        assert_eq!(
            realm_portals::mining_rule_for_block(realm_portals::rune_stone_block())
                .unwrap()
                .drop,
            Some(realm_portals::RUNE_STONE_ITEM)
        );
    }
}
