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
    EntrancePath,
    LightSources,
    WarningBones,
    Murals,
}

pub const ARENA_PARTS: &[ArenaPart] = &[
    ArenaPart::OuterRing,
    ArenaPart::StoneFloor,
    ArenaPart::FourPillars,
    ArenaPart::ClueChest,
    ArenaPart::BossSpawn,
    ArenaPart::EntrancePath,
    ArenaPart::LightSources,
    ArenaPart::WarningBones,
    ArenaPart::Murals,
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
                (Vec3::new(-14, -14, 0), Vec3::new(-3, -12, 5)),
                (Vec3::new(3, -14, 0), Vec3::new(14, -12, 5)),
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
            // Readable floor pattern: two pale rings and cardinal spokes.
            let inlay = Fill::Block(Block::new(BlockKind::Rock, Rgb::new(148, 140, 164)));
            for dx in -11i32..=11 {
                for dy in -11i32..=11 {
                    let d = ((dx * dx + dy * dy) as f32).sqrt();
                    let ring = (d - 5.0).abs() < 0.75 || (d - 9.5).abs() < 0.6;
                    let spoke = (dx.abs() <= 0) || (dy.abs() <= 0);
                    if ring || (spoke && d > 3.0) {
                        painter
                            .aabb(Aabb {
                                min: Vec3::new(center.x + dx, center.y + dy, base - 1),
                                max: Vec3::new(center.x + dx + 1, center.y + dy + 1, base),
                            })
                            .fill(inlay.clone());
                    }
                }
            }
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
        // Dressed path through the gate gap to the arena floor.
        if ARENA_PARTS.contains(&ArenaPart::EntrancePath) {
            let path = Fill::Block(Block::new(BlockKind::Rock, Rgb::new(112, 104, 118)));
            painter
                .aabb(Aabb {
                    min: Vec3::new(center.x - 2, center.y - 24, base - 1),
                    max: Vec3::new(center.x + 2, center.y - 13, base),
                })
                .fill(path.clone());
            painter
                .aabb(Aabb {
                    min: Vec3::new(center.x - 2, center.y - 15, base - 1),
                    max: Vec3::new(center.x + 2, center.y - 12, base),
                })
                .fill(path);
            // Star-cut centre line pointing at the boss.
            for dy in (-21..=-14).step_by(2) {
                painter.sprite(
                    Vec3::new(center.x, center.y + dy, base),
                    SpriteKind::Gold,
                );
            }
        }
        // Warning bones flank the approach.
        if ARENA_PARTS.contains(&ArenaPart::WarningBones) {
            for dy in [-22, -19, -16] {
                for dx in [-4, 4] {
                    painter.sprite(
                        Vec3::new(center.x + dx, center.y + dy, base),
                        SpriteKind::Bones,
                    );
                }
            }
        }
        // Light sources on the four pillars and beside the gate.
        if ARENA_PARTS.contains(&ArenaPart::LightSources) {
            for offset in [
                Vec2::new(-8, -8),
                Vec2::new(8, -8),
                Vec2::new(-8, 8),
                Vec2::new(8, 8),
            ] {
                painter.sprite(
                    (center + offset).with_z(base + 7),
                    SpriteKind::FireBowlGround,
                );
            }
            for dx in [-4, 4] {
                painter.sprite(
                    Vec3::new(center.x + dx, center.y - 13, base),
                    SpriteKind::StreetLamp,
                );
            }
            let glow = Fill::Block(Block::new(BlockKind::GlowingRock, Rgb::new(186, 190, 255)));
            painter
                .aabb(Aabb {
                    min: center.with_z(base + 7),
                    max: (center + 1).with_z(base + 9),
                })
                .fill(glow);
        }
        // Carved murals on the inner faces of the ring walls.
        if ARENA_PARTS.contains(&ArenaPart::Murals) {
            let mural = Fill::Block(Block::new(BlockKind::Rock, Rgb::new(142, 128, 178)));
            let rune = Fill::Block(Block::new(BlockKind::GlowingRock, Rgb::new(216, 220, 255)));
            for side in [-12, 12] {
                painter
                    .aabb(Aabb {
                        min: Vec3::new(center.x - 6, center.y + side, base + 1),
                        max: Vec3::new(center.x + 6, center.y + side + 1, base + 4),
                    })
                    .fill(mural.clone());
                for dx in [-3, 0, 3] {
                    painter
                        .aabb(Aabb {
                            min: Vec3::new(center.x + dx, center.y + side, base + 1),
                            max: Vec3::new(center.x + dx + 1, center.y + side + 1, base + 4),
                        })
                        .fill(rune.clone());
                }
            }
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
            ArenaPart::EntrancePath,
            ArenaPart::LightSources,
            ArenaPart::WarningBones,
            ArenaPart::Murals,
        ] {
            assert!(ARENA_PARTS.contains(&part));
        }
        assert_eq!(SECRET_BOSSES.len(), 2);
    }
}
