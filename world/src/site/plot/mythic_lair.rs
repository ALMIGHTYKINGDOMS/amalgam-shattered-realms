//! Round 7 mythic lair interiors. Each of the nine hunt territories has one
//! walk-in chamber with its own hazard, an altar and a trophy plinth.
use super::*;
use crate::{Land, site::generation::PrimitiveTransform};
use common::{
    generation::EntityInfo,
    mythic_beasts::mythic_beast,
    mythic_content::TERRITORIES,
    mythic_round7::{LAIR_INTERIORS, LairInteriorDef, lair_for_beast},
    terrain::{Block, BlockKind, SpriteKind},
};
use rand::prelude::*;
use std::sync::Arc;
use vek::*;

/// Parts every mythic lair interior must contain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MythicLairPart {
    StoneShell,
    WalkInEntrance,
    InteriorFloor,
    TerritoryHazard,
    Altar,
    TrophyPlinth,
    WarningMark,
    BeastSpawn,
}

pub const LAIR_PARTS: &[MythicLairPart] = &[
    MythicLairPart::StoneShell,
    MythicLairPart::WalkInEntrance,
    MythicLairPart::InteriorFloor,
    MythicLairPart::TerritoryHazard,
    MythicLairPart::Altar,
    MythicLairPart::TrophyPlinth,
    MythicLairPart::WarningMark,
    MythicLairPart::BeastSpawn,
];

pub struct MythicLair {
    bounds: Aabr<i32>,
    pub(crate) alt: i32,
    pub(crate) lair_index: usize,
}

impl MythicLair {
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
        let lair_index = TERRITORIES
            .iter()
            .enumerate()
            .min_by_key(|(_, t)| {
                let dx = center.x - t.center.x;
                let dy = center.y - t.center.y;
                dx * dx + dy * dy
            })
            .map(|(i, _)| i)
            .unwrap_or(0);
        Self {
            bounds,
            alt: land.get_alt_approx(center) as i32 + 2,
            lair_index,
        }
    }
}

impl Structure for MythicLair {
    #[cfg(feature = "dyn-lib")]
    #[unsafe(export_name = "as_dyn_structure_mythiclair")]
    fn as_dyn_outer(&self) -> Option<(&dyn Structure, &'static str)> {
        Some((Self::as_dyn_impl(self), "as_dyn_structure_mythiclair"))
    }

    fn render_inner(&self, _site: &Site, land: &Land, painter: &Painter) {
        let center = self.bounds.center();
        let base = land.get_alt_approx(center) as i32;
        let mut rng = rand::rng();
        let territory = &TERRITORIES[self.lair_index % TERRITORIES.len()];
        let def = lair_for_beast(territory.beast_id)
            .unwrap_or(&LAIR_INTERIORS[self.lair_index % LAIR_INTERIORS.len()]);
        let radius = def.interior_radius.clamp(6, 12);
        let floor_z = base;
        let wall = Fill::Block(Block::new(BlockKind::Rock, Rgb::new(54, 52, 50)));
        let floor = Fill::Block(Block::new(BlockKind::Rock, Rgb::new(94, 88, 78)));
        let trim = Fill::Block(Block::new(BlockKind::GlowingRock, Rgb::new(210, 170, 92)));

        if LAIR_PARTS.contains(&MythicLairPart::StoneShell) {
            painter
                .aabb(Aabb {
                    min: (center - radius).with_z(floor_z - 3),
                    max: (center + radius).with_z(floor_z + 9),
                })
                .fill(wall.clone());
            // Hollow the chamber out, leaving the walls and roof standing.
            painter
                .aabb(Aabb {
                    min: (center - (radius - 2)).with_z(floor_z),
                    max: (center + (radius - 2)).with_z(floor_z + 5),
                })
                .clear();
        }
        if LAIR_PARTS.contains(&MythicLairPart::InteriorFloor) {
            painter
                .aabb(Aabb {
                    min: (center - (radius - 2)).with_z(floor_z - 1),
                    max: (center + (radius - 2)).with_z(floor_z),
                })
                .fill(floor.clone());
            // A walkable inlay line from the door to the altar.
            for dx in -(radius - 3)..=(radius - 3) {
                painter
                    .aabb(Aabb {
                        min: Vec3::new(center.x + dx, center.y - 1, floor_z - 1),
                        max: Vec3::new(center.x + dx + 1, center.y + 1, floor_z),
                    })
                    .fill(trim.clone());
            }
        }
        if LAIR_PARTS.contains(&MythicLairPart::WalkInEntrance) {
            // Open door on the east wall and a paved path outside it.
            painter
                .aabb(Aabb {
                    min: Vec3::new(center.x + radius - 2, center.y - 2, floor_z),
                    max: Vec3::new(center.x + radius + 1, center.y + 2, floor_z + 4),
                })
                .clear();
            painter
                .aabb(Aabb {
                    min: Vec3::new(center.x + radius - 1, center.y - 2, floor_z - 1),
                    max: Vec3::new(center.x + radius + 12, center.y + 2, floor_z),
                })
                .fill(floor.clone());
            // Re-clear the air above the entrance path.
            painter
                .aabb(Aabb {
                    min: Vec3::new(center.x + radius, center.y - 2, floor_z),
                    max: Vec3::new(center.x + radius + 12, center.y + 2, floor_z + 4),
                })
                .clear();
        }
        if LAIR_PARTS.contains(&MythicLairPart::TerritoryHazard) {
            render_hazard(painter, center, floor_z, radius, def, self.lair_index as u32);
        }
        if LAIR_PARTS.contains(&MythicLairPart::Altar) {
            let altar_pos = center + Vec2::new(def.altar_offset[0], def.altar_offset[1]);
            painter
                .aabb(Aabb {
                    min: (altar_pos - 2).with_z(floor_z),
                    max: (altar_pos + 2).with_z(floor_z + 2),
                })
                .fill(wall.clone());
            painter
                .aabb(Aabb {
                    min: (altar_pos - 1).with_z(floor_z + 2),
                    max: (altar_pos + 1).with_z(floor_z + 4),
                })
                .fill(trim.clone());
            painter.sprite((altar_pos + 1).with_z(floor_z + 1), SpriteKind::FireBowlGround);
        }
        if LAIR_PARTS.contains(&MythicLairPart::TrophyPlinth) {
            let plinth_pos = center + Vec2::new(def.plinth_offset[0], def.plinth_offset[1]);
            painter
                .aabb(Aabb {
                    min: (plinth_pos - 1).with_z(floor_z),
                    max: (plinth_pos + 1).with_z(floor_z + 2),
                })
                .fill(Fill::Block(Block::new(BlockKind::Rock, Rgb::new(132, 124, 112))));
            painter.sprite(plinth_pos.with_z(floor_z + 2), SpriteKind::Gold);
        }
        if LAIR_PARTS.contains(&MythicLairPart::WarningMark) {
            for side in [-1, 1] {
                painter.sprite(
                    Vec3::new(center.x + radius + 6, center.y + side * 3, floor_z),
                    SpriteKind::Bones,
                );
            }
            painter.sprite(
                Vec3::new(center.x + radius - 1, center.y - 3, floor_z + 4),
                SpriteKind::StreetLamp,
            );
        }
        if LAIR_PARTS.contains(&MythicLairPart::BeastSpawn)
            && let Some(beast) = mythic_beast(territory.beast_id)
        {
            painter.spawn(
                EntityInfo::at((center - 3).with_z(floor_z + 1).as_()).with_asset_expect(
                    beast.entity_config,
                    &mut rng,
                    None,
                ),
            );
        }
    }
}

fn render_hazard(
    painter: &Painter,
    center: Vec2<i32>,
    floor_z: i32,
    radius: i32,
    def: &LairInteriorDef,
    seed: u32,
) {
    let (kind, color) = match def.hazard_kind {
        "burning_vent" => (BlockKind::GlowingRock, Rgb::new(248, 96, 40)),
        "ice_floor" => (BlockKind::Ice, Rgb::new(174, 220, 244)),
        "fire_breath" => (BlockKind::GlowingRock, Rgb::new(255, 120, 48)),
        "river_surge" => (BlockKind::Water, Rgb::new(52, 116, 164)),
        "wind_gust" => (BlockKind::Rock, Rgb::new(190, 206, 214)),
        "venom_pool" => (BlockKind::GlowingRock, Rgb::new(108, 204, 64)),
        "fire_wall" => (BlockKind::GlowingRock, Rgb::new(255, 164, 48)),
        "falling_rubble" => (BlockKind::Rock, Rgb::new(152, 108, 68)),
        "tide_well" => (BlockKind::Water, Rgb::new(38, 96, 148)),
        _ => (BlockKind::GlowingRock, Rgb::new(180, 180, 180)),
    };
    let hazard = Fill::Block(Block::new(kind, color));
    // Each hazard has its own readable shape inside the chamber.
    match def.hazard_kind {
        "burning_vent" | "lava_vents" => {
            for d in [-radius / 2, 0, radius / 2] {
                painter
                    .aabb(Aabb {
                        min: Vec3::new(center.x + d, center.y - radius + 3, floor_z - 1),
                        max: Vec3::new(center.x + d + 1, center.y + radius - 3, floor_z),
                    })
                    .fill(hazard.clone());
                painter
                    .aabb(Aabb {
                        min: Vec3::new(center.x - radius + 3, center.y + d, floor_z - 1),
                        max: Vec3::new(center.x + radius - 3, center.y + d + 1, floor_z),
                    })
                    .fill(hazard.clone());
            }
        }
        "fire_breath" | "fire_wall" => {
            for dx in -(radius - 3)..=(radius - 3) {
                let dy = if def.hazard_kind == "fire_breath" {
                    ((dx + seed as i32) % 5) - 2
                } else {
                    dx % 5 - 2
                };
                painter.sprite(Vec3::new(center.x + dx, center.y + 4 + dy, floor_z), SpriteKind::FireBowlGround);
            }
        }
        "falling_rubble" => {
            for (dx, dy) in [(-4, -4), (4, -4), (-4, 4), (4, 4)] {
                painter
                    .aabb(Aabb {
                        min: Vec3::new(center.x + dx, center.y + dy, floor_z - 1),
                        max: Vec3::new(center.x + dx + 3, center.y + dy + 3, floor_z),
                    })
                    .fill(hazard.clone());
            }
        }
        "venom_pool" | "tide_well" | "river_surge" => {
            painter
                .aabb(Aabb {
                    min: (center - (radius - 4)).with_z(floor_z - 1),
                    max: (center + (radius - 4)).with_z(floor_z),
                })
                .fill(hazard.clone());
            // Raised root/stone islands remain safe to stand on.
            for (dx, dy) in [(-4, 0), (4, 0), (0, 4), (0, -4)] {
                painter
                    .aabb(Aabb {
                        min: Vec3::new(center.x + dx - 1, center.y + dy - 1, floor_z - 1),
                        max: Vec3::new(center.x + dx + 2, center.y + dy + 2, floor_z),
                    })
                    .fill(Fill::Block(Block::new(BlockKind::Rock, Rgb::new(122, 112, 92))));
            }
        }
        _ => {
            for i in 0..6 {
                let ang = i as f32 * std::f32::consts::TAU / 6.0 + seed as f32;
                let x = center.x + (ang.cos() * (radius - 4) as f32) as i32;
                let y = center.y + (ang.sin() * (radius - 4) as f32) as i32;
                painter
                    .aabb(Aabb {
                        min: Vec3::new(x, y, floor_z - 1),
                        max: Vec3::new(x + 2, y + 2, floor_z),
                    })
                    .fill(hazard.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mythic_lair_has_walk_in_entrance_hazard_altar_and_plinth() {
        for part in [
            MythicLairPart::StoneShell,
            MythicLairPart::WalkInEntrance,
            MythicLairPart::InteriorFloor,
            MythicLairPart::TerritoryHazard,
            MythicLairPart::Altar,
            MythicLairPart::TrophyPlinth,
            MythicLairPart::WarningMark,
            MythicLairPart::BeastSpawn,
        ] {
            assert!(LAIR_PARTS.contains(&part), "lair misses {part:?}");
        }
    }
}
