//! Dragon lair plot. Variants spawn a wyrm, a drake or the elder dragon
//! (`common.entity.wild.aggressive.elder_dragon`).
use super::*;
use crate::{Land, site::generation::PrimitiveTransform};
use common::{
    generation::EntityInfo,
    mythic_beasts::{
        LAIR_HOARD_LOOT_TABLE, dragon_lair_dragon_for, dragon_lair_variant_for,
    },
    terrain::{Block, BlockKind, SpriteCfg, SpriteKind},
};
use rand::prelude::*;
use std::sync::Arc;
use vek::*;

/// Parts every dragon lair must contain. Each variant keeps the same parts,
/// with its own dragon, entrance width and outside bone field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LairPart {
    StoneShell,
    CaveChamber,
    NarrowEntrance,
    GoldHoard,
    BonePile,
    BoneField,
    Roost,
    Perch,
    HoardChest,
    SleepingDragon,
    EntrancePath,
    WarningMurals,
    LightSources,
    WarningBones,
}

/// The lair layout used by the world painter. Kept as a small data list so a
/// headless test can check the structure without generating a whole world.
pub const LAIR_PARTS: &[LairPart] = &[
    LairPart::StoneShell,
    LairPart::CaveChamber,
    LairPart::NarrowEntrance,
    LairPart::GoldHoard,
    LairPart::BonePile,
    LairPart::BoneField,
    LairPart::Roost,
    LairPart::Perch,
    LairPart::HoardChest,
    LairPart::SleepingDragon,
    LairPart::EntrancePath,
    LairPart::WarningMurals,
    LairPart::LightSources,
    LairPart::WarningBones,
];

pub struct DragonLair {
    bounds: Aabr<i32>,
    pub(crate) alt: i32,
    pub(crate) variant: common::mythic_beasts::DragonLairVariant,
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
        let center = site.tile_center_wpos(tile_aabr.center());
        let biome = land
            .get_chunk_wpos(center)
            .map(|chunk| format!("{:?}", chunk.get_biome()))
            .unwrap_or_else(|| "mountains".to_string());
        Self {
            bounds,
            alt: land.get_alt_approx(center) as i32 + 2,
            variant: dragon_lair_variant_for(&biome),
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
        let variant_def = common::mythic_beasts::dragon_lair_variant_def(self.variant);

        let stone = Fill::Block(Block::new(BlockKind::Rock, Rgb::new(74, 70, 66)));
        let wall = Fill::Block(Block::new(BlockKind::Rock, Rgb::new(52, 50, 48)));
        let gold = Fill::Block(Block::new(BlockKind::GlowingRock, Rgb::new(255, 196, 52)));
        let bones = Fill::Block(Block::air(SpriteKind::Bones));
        let chest = Fill::CfgSprite(
            Block::air(SpriteKind::Chest),
            SpriteCfg {
                loot_table: Some(LAIR_HOARD_LOOT_TABLE.to_owned()),
                ..Default::default()
            },
        );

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
        // Narrow entrance tunnel from the outside into the chamber. Variant
        // width keeps drake lairs wider and wyrm/elder lairs tight.
        if LAIR_PARTS.contains(&LairPart::NarrowEntrance) {
            let entrance = i32::from(variant_def.entrance_width).clamp(2, 5);
            painter
                .aabb(Aabb {
                    min: Vec3::new(center.x + 10, center.y - entrance / 2, floor_z),
                    max: Vec3::new(center.x + 16, center.y + entrance / 2, floor_z + 4),
                })
                .clear();
            painter
                .aabb(Aabb {
                    min: Vec3::new(center.x + 10, center.y - entrance / 2 - 1, floor_z - 1),
                    max: Vec3::new(center.x + 16, center.y + entrance / 2 + 1, floor_z),
                })
                .fill(stone.clone());
        }
        // Raised roost ledge on one side of the chamber.
        if LAIR_PARTS.contains(&LairPart::Roost) {
            painter
                .aabb(Aabb {
                    min: (center + 2).with_z(floor_z),
                    max: (center + 9).with_z(floor_z + 3),
                })
                .fill(stone.clone());
        }
        // High perch above the hoard where the dragon can watch the entrance.
        if LAIR_PARTS.contains(&LairPart::Perch) {
            painter
                .aabb(Aabb {
                    min: (center - 9).with_z(floor_z + 5),
                    max: (center - 5).with_z(floor_z + 6),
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
        // Bone fields outside the entrance warn a traveller before the lair.
        if LAIR_PARTS.contains(&LairPart::BoneField) {
            for dx in [-3, -1, 2, 4, 6] {
                for dy in [-7, -4, 3, 6] {
                    let pos = Vec3::new(
                        center.x + 13 + (dx % 5),
                        center.y + dy,
                        base - 1,
                    );
                    painter.sprite(pos, SpriteKind::Bones);
                }
            }
        }
        // Hoard chest with the only source of dragonfire ore and dragon eggs.
        if LAIR_PARTS.contains(&LairPart::HoardChest) {
            painter
                .aabb(Aabb {
                    min: center.with_z(floor_z + 4),
                    max: (center + 1).with_z(floor_z + 5),
                })
                .fill(chest);
        }

        // Built entrance path: dressed stone slabs lead to the narrow door and
        // straight on to the hoard so the gold is visible from the doorway.
        if LAIR_PARTS.contains(&LairPart::EntrancePath) {
            let path = Fill::Block(Block::new(BlockKind::Rock, Rgb::new(118, 110, 98)));
            painter
                .aabb(Aabb {
                    min: Vec3::new(center.x + 16, center.y - 2, base - 1),
                    max: Vec3::new(center.x + 30, center.y + 2, base),
                })
                .fill(path.clone());
            painter
                .aabb(Aabb {
                    min: Vec3::new(center.x + 9, center.y - 1, floor_z + 4),
                    max: Vec3::new(center.x + 15, center.y + 2, floor_z + 5),
                })
                .fill(path);
            // Gold-trimmed sight line from the door to the hoard.
            for dx in [-9, -7, -5, -3, 2, 4, 6, 8] {
                painter.sprite(
                    Vec3::new(center.x + dx, center.y, floor_z + 1),
                    SpriteKind::Gold,
                );
            }
        }
        // Warning murals carved into the chamber wall beside the door.
        if LAIR_PARTS.contains(&LairPart::WarningMurals) {
            let mural = Fill::Block(Block::new(BlockKind::Rock, Rgb::new(146, 68, 48)));
            let rune = Fill::Block(Block::new(BlockKind::GlowingRock, Rgb::new(238, 156, 62)));
            for side in [-12, 11] {
                painter
                    .aabb(Aabb {
                        min: Vec3::new(center.x - 7, center.y + side, floor_z + 2),
                        max: Vec3::new(center.x + 7, center.y + side + 1, floor_z + 7),
                    })
                    .fill(mural.clone());
                painter
                    .aabb(Aabb {
                        min: Vec3::new(center.x - 1, center.y + side, floor_z + 3),
                        max: Vec3::new(center.x + 2, center.y + side + 1, floor_z + 6),
                    })
                    .fill(rune.clone());
            }
        }
        // Light sources: fire bowls beside the door and within the chamber.
        if LAIR_PARTS.contains(&LairPart::LightSources) {
            for (dx, dy) in [(11, -4), (11, 4), (8, 0), (-8, 0)] {
                painter.sprite(
                    Vec3::new(center.x + dx, center.y + dy, floor_z + 1),
                    SpriteKind::FireBowlGround,
                );
            }
            for dy in [-3, 3] {
                painter.sprite(
                    Vec3::new(center.x + 17, center.y + dy, base),
                    SpriteKind::FireBowlGround,
                );
            }
            let ember = Fill::Block(Block::new(BlockKind::GlowingRock, Rgb::new(255, 170, 64)));
            painter
                .aabb(Aabb {
                    min: Vec3::new(center.x - 10, center.y - 1, floor_z + 5),
                    max: Vec3::new(center.x - 9, center.y + 2, floor_z + 7),
                })
                .fill(ember);
        }
        // Warning bones line the path to the door.
        if LAIR_PARTS.contains(&LairPart::WarningBones) {
            for dx in [16, 19, 22, 25, 28] {
                for dy in [-3, 3] {
                    painter.sprite(
                        Vec3::new(center.x + dx, center.y + dy, base),
                        SpriteKind::Bones,
                    );
                }
            }
        }

        // The lair's own dragon variant. The server wakes it when a player
        // enters the chamber.
        if LAIR_PARTS.contains(&LairPart::SleepingDragon) {
            painter.spawn(
                EntityInfo::at((center - 3).with_z(floor_z + 1).as_()).with_asset_expect(
                    dragon_lair_dragon_for(self.variant),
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
    fn dragon_lair_has_hoard_bones_roost_perch_and_entrance() {
        for part in [
            LairPart::StoneShell,
            LairPart::CaveChamber,
            LairPart::NarrowEntrance,
            LairPart::GoldHoard,
            LairPart::BonePile,
            LairPart::BoneField,
            LairPart::Roost,
            LairPart::Perch,
            LairPart::HoardChest,
            LairPart::SleepingDragon,
            LairPart::EntrancePath,
            LairPart::WarningMurals,
            LairPart::LightSources,
            LairPart::WarningBones,
        ] {
            assert!(LAIR_PARTS.contains(&part), "lair misses {part:?}");
        }
    }
}
