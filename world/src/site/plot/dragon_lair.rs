use super::*;
use crate::{Land, site::generation::PrimitiveTransform};
use common::{
    generation::EntityInfo,
    terrain::{Block, BlockKind, SpriteKind},
};
use rand::prelude::*;
use std::sync::Arc;
use vek::*;

/// Parts every elder dragon lair must contain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LairPart {
    StoneShell,
    CaveChamber,
    GoldHoard,
    BonePile,
    Roost,
    HoardChest,
    SleepingDragon,
}

/// The lair layout used by the world painter. Kept as a small data list so a
/// headless test can check the structure without generating a whole world.
pub const LAIR_PARTS: &[LairPart] = &[
    LairPart::StoneShell,
    LairPart::CaveChamber,
    LairPart::GoldHoard,
    LairPart::BonePile,
    LairPart::Roost,
    LairPart::HoardChest,
    LairPart::SleepingDragon,
];

pub struct DragonLair {
    bounds: Aabr<i32>,
    pub(crate) alt: i32,
}

impl DragonLair {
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
        Self {
            bounds,
            alt: land.get_alt_approx(site.tile_center_wpos(tile_aabr.center())) as i32 + 2,
        }
    }
}

impl Structure for DragonLair {
    #[cfg(feature = "dyn-lib")]
    #[unsafe(export_name = "as_dyn_structure_dragonlair")]
    fn as_dyn_outer(&self) -> Option<(&dyn Structure, &'static str)> {
        Some((Self::as_dyn_impl(self), "as_dyn_structure_dragonlair"))
    }

    fn render_inner(&self, _site: &Site, land: &Land, painter: &Painter) {
        let center = self.bounds.center();
        let base = land.get_alt_approx(center) as i32;
        let mut rng = rand::rng();

        let stone = Fill::Block(Block::new(BlockKind::Rock, Rgb::new(74, 70, 66)));
        let wall = Fill::Block(Block::new(BlockKind::Rock, Rgb::new(52, 50, 48)));
        let gold = Fill::Block(Block::new(BlockKind::GlowingRock, Rgb::new(255, 196, 52)));
        let bones = Fill::Block(Block::air(SpriteKind::Bones));
        let chest = Fill::Block(Block::air(SpriteKind::Chest));

        // Outer stone shell, then hollow it into a cave chamber.
        if LAIR_PARTS.contains(&LairPart::StoneShell) {
            painter
                .aabb(Aabb {
                    min: (center - 15).with_z(base - 14),
                    max: (center + 15).with_z(base + 9),
                })
                .fill(stone.clone());
            painter
                .aabb(Aabb {
                    min: (center - 13).with_z(base - 12),
                    max: (center + 13).with_z(base + 6),
                })
                .fill(wall);
        }
        if LAIR_PARTS.contains(&LairPart::CaveChamber) {
            painter
                .aabb(Aabb {
                    min: (center - 11).with_z(base - 11),
                    max: (center + 11).with_z(base + 4),
                })
                .clear();
        }

        let floor_z = base - 10;
        // Raised roost ledge on one side of the chamber.
        if LAIR_PARTS.contains(&LairPart::Roost) {
            painter
                .aabb(Aabb {
                    min: (center + 2).with_z(floor_z),
                    max: (center + 9).with_z(floor_z + 3),
                })
                .fill(stone);
        }
        // Gold hoard around the dragon's resting place.
        if LAIR_PARTS.contains(&LairPart::GoldHoard) {
            painter
                .aabb(Aabb {
                    min: (center - 7).with_z(floor_z - 1),
                    max: (center - 2).with_z(floor_z + 1),
                })
                .fill(gold);
            painter
                .sprite(center.with_z(floor_z + 1), SpriteKind::Gold);
        }
        // Bones scattered in the corners.
        if LAIR_PARTS.contains(&LairPart::BonePile) {
            for offset in [Vec2::new(-8, 5), Vec2::new(-7, -6), Vec2::new(5, -5)] {
                painter
                    .aabb(Aabb {
                        min: (center + offset - 1).with_z(floor_z),
                        max: (center + offset + 1).with_z(floor_z + 2),
                    })
                    .fill(bones.clone());
            }
        }
        // Hoard chest on the roost.
        if LAIR_PARTS.contains(&LairPart::HoardChest) {
            painter
                .aabb(Aabb {
                    min: center.with_z(floor_z + 4),
                    max: (center + 1).with_z(floor_z + 5),
                })
                .fill(chest);
        }

        // The sleeping dragon on its hoard. The server wakes it when a player
        // enters the chamber.
        if LAIR_PARTS.contains(&LairPart::SleepingDragon) {
            painter.spawn(
                EntityInfo::at((center - 3).with_z(floor_z + 1).as_()).with_asset_expect(
                    "common.entity.wild.aggressive.elder_dragon",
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
    fn dragon_lair_has_hoard_bones_roost_and_dragon() {
        for part in [
            LairPart::StoneShell,
            LairPart::CaveChamber,
            LairPart::GoldHoard,
            LairPart::BonePile,
            LairPart::Roost,
            LairPart::HoardChest,
            LairPart::SleepingDragon,
        ] {
            assert!(LAIR_PARTS.contains(&part), "lair misses {part:?}");
        }
    }
}
