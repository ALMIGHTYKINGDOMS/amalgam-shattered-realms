use super::*;
use crate::{Land, site::generation::PrimitiveTransform};
use common::{
    generation::EntityInfo,
    mythic_beasts::SECRET_BOSSES,
    terrain::{Block, BlockKind, SpriteCfg, SpriteKind},
};
use rand::prelude::*;
use std::sync::Arc;
use vek::*;

/// Hidden arena parts for a secret boss. The clue chest sits by the entrance,
/// so the player can find the next clue but not enter without the first one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArenaPart {
    OuterRing,
    StoneFloor,
    FourPillars,
    ClueChest,
    BossSpawn,
}

pub const ARENA_PARTS: &[ArenaPart] = &[
    ArenaPart::OuterRing,
    ArenaPart::StoneFloor,
    ArenaPart::FourPillars,
    ArenaPart::ClueChest,
    ArenaPart::BossSpawn,
];

pub struct SecretArena {
    bounds: Aabr<i32>,
    pub(crate) alt: i32,
    pub(crate) secret_index: usize,
}

impl SecretArena {
    pub fn generate(
        land: &Land,
        _rng: &mut impl Rng,
        site: &Site,
        tile_aabr: Aabr<i32>,
    ) -> Self {
        let bounds = Aabr {
            min: site.tile_wpos(tile_aabr.min),
            max: site.tile_wpos(tile_aabr.max),
        };
        let center = site.tile_center_wpos(tile_aabr.center());
        let secret_index = ((center.x.unsigned_abs() ^ center.y.unsigned_abs()) as usize)
            % SECRET_BOSSES.len();
        Self {
            bounds,
            alt: land.get_alt_approx(center) as i32 + 2,
            secret_index,
        }
    }
}

impl Structure for SecretArena {
    #[cfg(feature = "dyn-lib")]
    #[unsafe(export_name = "as_dyn_structure_secretarena")]
    fn as_dyn_outer(&self) -> Option<(&dyn Structure, &'static str)> {
        Some((Self::as_dyn_impl(self), "as_dyn_structure_secretarena"))
    }

    fn render_inner(&self, _site: &Site, land: &Land, painter: &Painter) {
        let center = self.bounds.center();
        let base = land.get_alt_approx(center) as i32;
        let mut rng = rand::rng();
        let def = &SECRET_BOSSES[self.secret_index % SECRET_BOSSES.len()];

        let floor = Fill::Block(Block::new(BlockKind::Rock, Rgb::new(48, 46, 52)));
        let pillar = Fill::Block(Block::new(BlockKind::Rock, Rgb::new(86, 80, 92)));
        let chest = Fill::CfgSprite(
            Block::air(SpriteKind::Chest),
            SpriteCfg {
                loot_table: Some(def.clue_loot_table.to_owned()),
                ..Default::default()
            },
        );

        if ARENA_PARTS.contains(&ArenaPart::OuterRing) {
            for (min, max) in [
                (Vec3::new(-14, -14, 0), Vec3::new(14, -12, 5)),
                (Vec3::new(-14, 12, 0), Vec3::new(14, 14, 5)),
                (Vec3::new(-14, -14, 0), Vec3::new(-12, 14, 5)),
                (Vec3::new(12, -14, 0), Vec3::new(14, 14, 5)),
            ] {
                painter
                    .aabb(Aabb {
                        min: (center + min).with_z(base - 1),
                        max: (center + max).with_z(base + 6),
                    })
                    .fill(pillar.clone());
            }
        }
        if ARENA_PARTS.contains(&ArenaPart::StoneFloor) {
            painter
                .aabb(Aabb {
                    min: (center - 12).with_z(base - 1),
                    max: (center + 12).with_z(base),
                })
                .fill(floor);
        }
        if ARENA_PARTS.contains(&ArenaPart::FourPillars) {
            for offset in [
                Vec2::new(-8, -8),
                Vec2::new(8, -8),
                Vec2::new(-8, 8),
                Vec2::new(8, 8),
            ] {
                painter
                    .aabb(Aabb {
                        min: (center + offset).with_z(base),
                        max: (center + offset).with_z(base + 7),
                    })
                    .fill(pillar.clone());
            }
        }
        if ARENA_PARTS.contains(&ArenaPart::ClueChest) {
            painter
                .aabb(Aabb {
                    min: Vec3::new(center.x - 1, center.y - 14, base),
                    max: Vec3::new(center.x, center.y - 13, base + 1),
                })
                .fill(chest);
        }
        if ARENA_PARTS.contains(&ArenaPart::BossSpawn) {
            painter.spawn(
                EntityInfo::at(center.with_z(base + 1).as_()).with_asset_expect(
                    def.entity_config,
                    &mut rng,
                    None,
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_arena_has_ring_floor_pillars_clue_and_boss() {
        for part in [
            ArenaPart::OuterRing,
            ArenaPart::StoneFloor,
            ArenaPart::FourPillars,
            ArenaPart::ClueChest,
            ArenaPart::BossSpawn,
        ] {
            assert!(ARENA_PARTS.contains(&part));
        }
        assert_eq!(SECRET_BOSSES.len(), 2);
    }
}
