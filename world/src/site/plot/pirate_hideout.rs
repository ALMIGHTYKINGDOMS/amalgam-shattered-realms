//! The Pirate King's island: real world-generated terrain with a cove, jetty,
//! palisade, stone fort, guarded hoard room and a beached ship. Guards and the
//! Pirate King spawn on the island as part of the same plot.

use super::*;
use crate::{
    CONFIG, Land,
    site::generation::PrimitiveTransform,
    util::{RandomField, sampler::Sampler, within_distance},
};
use common::{
    generation::EntityInfo,
    terrain::{Block, BlockKind, SpriteKind},
};
use rand::prelude::*;
use std::sync::Arc;
use vek::*;

/// Fixed layout of the generated island, relative to its center and top alt.
#[derive(Clone, Debug, PartialEq)]
pub struct PirateIslandLayout {
    pub center: Vec3<i32>,
    pub island_radius: i32,
    pub cove_center: Vec2<i32>,
    pub cove_radius: i32,
    pub jetty_start: Vec2<i32>,
    pub jetty_end: Vec2<i32>,
    pub palisade: Aabr<i32>,
    pub fort: Aabb<i32>,
    pub hoard_room: Aabb<i32>,
    pub hoard_door: Vec3<i32>,
    pub beached_ship: Aabb<i32>,
    pub tavern: Aabb<i32>,
    pub captain_pos: Vec3<i32>,
    pub recruit_positions: [Vec3<i32>; 4],
    pub moored_boats: [Aabb<i32>; 2],
}

impl PirateIslandLayout {
    /// Build the fixed island layout with its top surface at `base`.
    pub fn at(center: Vec2<i32>, base: i32) -> Self {
        let c = center;
        Self {
            center: c.with_z(base),
            island_radius: 44,
            cove_center: c + Vec2::new(-30, 0),
            cove_radius: 18,
            jetty_start: c + Vec2::new(-12, -2),
            jetty_end: c + Vec2::new(-44, -2),
            palisade: Aabr {
                min: c + Vec2::new(-10, 0),
                max: c + Vec2::new(32, 32),
            },
            fort: Aabb {
                min: c.with_z(base) + Vec3::new(-4, 4, 1),
                max: c.with_z(base) + Vec3::new(14, 22, 11),
            },
            hoard_room: Aabb {
                min: c.with_z(base) + Vec3::new(18, 18, 1),
                max: c.with_z(base) + Vec3::new(28, 28, 10),
            },
            hoard_door: c.with_z(base) + Vec3::new(18, 23, 2),
            beached_ship: Aabb {
                min: c.with_z(base) + Vec3::new(13, -27, 1),
                max: c.with_z(base) + Vec3::new(31, -21, 8),
            },
            tavern: Aabb {
                min: c.with_z(base) + Vec3::new(16, 2, 1),
                max: c.with_z(base) + Vec3::new(28, 10, 8),
            },
            captain_pos: c.with_z(base) + Vec3::new(22, 6, 1),
            recruit_positions: [
                c.with_z(base) + Vec3::new(17, 12, 1),
                c.with_z(base) + Vec3::new(20, 12, 1),
                c.with_z(base) + Vec3::new(23, 12, 1),
                c.with_z(base) + Vec3::new(26, 12, 1),
            ],
            moored_boats: [
                Aabb {
                    min: c.with_z(base) + Vec3::new(-34, -8, -1),
                    max: c.with_z(base) + Vec3::new(-28, -4, 2),
                },
                Aabb {
                    min: c.with_z(base) + Vec3::new(-34, 3, -1),
                    max: c.with_z(base) + Vec3::new(-28, 7, 2),
                },
            ],
        }
    }
}

pub struct PirateHideout {
    bounds: Aabr<i32>,
    pub(crate) alt: i32,
}

impl PirateHideout {
    pub fn generate(land: &Land, _rng: &mut impl Rng, site: &Site, tile_aabr: Aabr<i32>) -> Self {
        let bounds = Aabr {
            min: site.tile_wpos(tile_aabr.min),
            max: site.tile_wpos(tile_aabr.max),
        };
        let center = bounds.center();
        let alt = (land.get_alt_approx(center) as i32)
            .max(CONFIG.sea_level as i32)
            + 2;
        Self { bounds, alt }
    }

    pub fn layout(&self) -> PirateIslandLayout {
        PirateIslandLayout::at(self.bounds.center(), self.alt)
    }
}

impl Structure for PirateHideout {
    #[cfg(feature = "dyn-lib")]
    #[unsafe(export_name = "as_dyn_structure_piratehideout")]
    fn as_dyn_outer(&self) -> Option<(&dyn Structure, &'static str)> {
        Some((Self::as_dyn_impl(self), "as_dyn_structure_piratehideout"))
    }

    fn spawn_rules_inner(
        &self,
        spawn_rules: &mut SpawnRules,
        _land: &Land,
        wpos: Vec2<i32>,
        _weight: f32,
    ) {
        spawn_rules.trees &= !within_distance(wpos, self.bounds.center(), 64);
        spawn_rules.waypoints = false;
    }

    fn render_inner(&self, _site: &Site, _land: &Land, painter: &Painter) {
        let layout = self.layout();
        let center = layout.center.xy();
        let base = layout.center.z;
        let mut rng = rand::rng();

        // Fills.
        let rock = Fill::Brick(BlockKind::Rock, Rgb::new(74, 72, 68), 24);
        let sand = Fill::Brick(BlockKind::Sand, Rgb::new(196, 178, 128), 16);
        let earth = Fill::Brick(BlockKind::Earth, Rgb::new(70, 54, 36), 24);
        let grass = Fill::Sampling(Arc::new(|wpos: Vec3<i32>| {
            Some(match RandomField::new(0).get(wpos) % 9 {
                0..=5 => Block::new(BlockKind::Grass, Rgb::new(58, 108, 52)),
                6..=7 => Block::new(BlockKind::Grass, Rgb::new(72, 122, 58)),
                _ => Block::new(BlockKind::Earth, Rgb::new(86, 68, 44)),
            })
        }));
        let wood = Fill::Brick(BlockKind::Wood, Rgb::new(92, 62, 36), 24);
        let dark_wood = Fill::Brick(BlockKind::Wood, Rgb::new(56, 38, 24), 24);
        let sail = Fill::Brick(BlockKind::Misc, Rgb::new(210, 200, 176), 16);
        let stone = Fill::Brick(BlockKind::Rock, Rgb::new(96, 94, 96), 24);
        let stone_dark = Fill::Brick(BlockKind::Rock, Rgb::new(58, 58, 66), 24);
        let gold = Fill::Brick(BlockKind::Misc, Rgb::new(212, 172, 64), 12);
        let water = Fill::Block(Block::new(BlockKind::Water, Rgb::zero()));

        // 1. Island body and grassy top.
        painter
            .cylinder(Aabb {
                min: (center - layout.island_radius).with_z(base - 8),
                max: (center + layout.island_radius).with_z(base - 2),
            })
            .fill(rock.clone());
        painter
            .cylinder(Aabb {
                min: (center - (layout.island_radius - 1)).with_z(base - 2),
                max: (center + (layout.island_radius - 1)).with_z(base),
            })
            .fill(earth.clone());
        painter
            .cylinder(Aabb {
                min: (center - (layout.island_radius - 2)).with_z(base),
                max: (center + (layout.island_radius - 2)).with_z(base + 1),
            })
            .fill(grass.clone());
        // Sand beach ring near the cove.
        painter
            .cylinder(Aabb {
                min: (layout.cove_center - layout.cove_radius - 3).with_z(base),
                max: (layout.cove_center + layout.cove_radius + 3).with_z(base + 1),
            })
            .fill(sand.clone());

        // 2. Cove: water cut into the west side of the island.
        painter
            .cylinder(Aabb {
                min: (layout.cove_center - layout.cove_radius).with_z(base - 3),
                max: (layout.cove_center + layout.cove_radius).with_z(base + 1),
            })
            .fill(water);
        painter
            .cylinder(Aabb {
                min: (layout.cove_center - layout.cove_radius + 2).with_z(base + 1),
                max: (layout.cove_center + layout.cove_radius - 2).with_z(base + 10),
            })
            .clear();

        // 3. Jetty from the shore across the cove, with posts and lamps.
        let jetty_min = Vec3::new(
            layout.jetty_end.x.min(layout.jetty_start.x),
            layout.jetty_start.y - 1,
            base,
        );
        let jetty_max = Vec3::new(
            layout.jetty_start.x.max(layout.jetty_end.x) + 1,
            layout.jetty_start.y + 2,
            base + 1,
        );
        painter
            .aabb(Aabb {
                min: jetty_min,
                max: jetty_max,
            })
            .fill(wood.clone());
        let mut jx = layout.jetty_start.x;
        while jx >= layout.jetty_end.x {
            for jy in [layout.jetty_start.y - 2, layout.jetty_start.y + 2] {
                painter
                    .aabb(Aabb {
                        min: Vec2::new(jx, jy).with_z(base - 5),
                        max: Vec2::new(jx + 1, jy + 1).with_z(base + 2),
                    })
                    .fill(dark_wood.clone());
            }
            jx -= 6;
        }
        painter.sprite(layout.jetty_end.with_z(base + 2), SpriteKind::Lantern);
        painter.sprite(layout.jetty_start.with_z(base + 2), SpriteKind::Lantern);

        // 3b. Two small pirate boats moored beside the jetty in the cove.
        for boat in &layout.moored_boats {
            painter.aabb(*boat).fill(dark_wood.clone());
            painter
                .aabb(Aabb {
                    min: boat.min + Vec3::new(1, 1, 1),
                    max: boat.max - Vec3::new(1, 1, 0),
                })
                .fill(wood.clone());
            let mast = Vec3::new(boat.min.x + 3, boat.min.y + 2, base);
            painter
                .line(mast, mast + Vec3::new(0, 0, 8), 0.8)
                .fill(dark_wood.clone());
            painter
                .aabb(Aabb {
                    min: mast + Vec3::new(-1, 0, 3),
                    max: mast + Vec3::new(2, 0, 7),
                })
                .fill(sail.clone());
        }

        // 4. Palisade around the fort and hoard yard, with a west gate gap.
        let pmin = layout.palisade.min;
        let pmax = layout.palisade.max;
        let wall_top = base + 7;
        let mut x = pmin.x;
        while x <= pmax.x {
            let is_gate = x == pmin.x;
            for y in [pmin.y, pmax.y] {
                painter
                    .aabb(Aabb {
                        min: Vec2::new(x, y).with_z(base + 1),
                        max: Vec2::new(x + 3, y + 1).with_z(wall_top),
                    })
                    .fill(dark_wood.clone());
            }
            if !is_gate {
                // West side wall, skipping the gate gap at y 5..10.
                for y0 in (pmin.y..pmax.y).step_by(3) {
                    if y0 >= 5 && y0 <= 9 {
                        continue;
                    }
                    painter
                        .aabb(Aabb {
                            min: Vec2::new(pmin.x, pmin.y + y0).with_z(base + 1),
                            max: Vec2::new(pmin.x + 1, pmin.y + y0 + 3).with_z(wall_top),
                        })
                        .fill(wood.clone());
                }
            }
            // East side wall.
            for y0 in (pmin.y..pmax.y).step_by(3) {
                painter
                    .aabb(Aabb {
                        min: Vec2::new(pmax.x, pmin.y + y0).with_z(base + 1),
                        max: Vec2::new(pmax.x + 1, pmin.y + y0 + 3).with_z(wall_top),
                    })
                    .fill(wood.clone());
            }
            x += 3;
        }
        // Sharpened palisade post tops.
        for (px, py) in [
            (pmin.x, pmin.y),
            (pmax.x, pmin.y),
            (pmin.x, pmax.y),
            (pmax.x, pmax.y),
        ] {
            painter
                .aabb(Aabb {
                    min: Vec2::new(px, py).with_z(wall_top),
                    max: Vec2::new(px + 1, py + 1).with_z(wall_top + 2),
                })
                .fill(dark_wood.clone());
        }

        // 5. Stone fort with corner towers, crenellations, gate and courtyard.
        let fmin = layout.fort.min.xy();
        let fmax = layout.fort.max.xy();
        let fz = base + 1;
        let f_top = layout.fort.max.z + 1;
        // Floor.
        painter
            .aabb(Aabb {
                min: fmin.with_z(fz),
                max: fmax.with_z(fz + 1),
            })
            .fill(stone_dark.clone());
        // Outer shell.
        painter
            .aabb(Aabb {
                min: fmin.with_z(fz + 1),
                max: fmax.with_z(f_top),
            })
            .fill(stone.clone());
        // Hollow courtyard.
        painter
            .aabb(Aabb {
                min: (fmin + 2).with_z(fz + 1),
                max: (fmax - 2).with_z(f_top - 1),
            })
            .clear();
        // Four taller corner towers.
        for (cx, cy) in [
            (fmin.x, fmin.y),
            (fmax.x - 4, fmin.y),
            (fmin.x, fmax.y - 4),
            (fmax.x - 4, fmax.y - 4),
        ] {
            painter
                .aabb(Aabb {
                    min: Vec2::new(cx, cy).with_z(fz + 1),
                    max: Vec2::new(cx + 4, cy + 4).with_z(f_top + 4),
                })
                .fill(stone_dark.clone());
            painter
                .aabb(Aabb {
                    min: Vec2::new(cx + 1, cy + 1).with_z(f_top),
                    max: Vec2::new(cx + 3, cy + 3).with_z(f_top + 5),
                })
                .fill(stone.clone());
            painter.sprite(Vec2::new(cx + 1, cy + 1).with_z(f_top + 5), SpriteKind::WallLampSmall);
        }
        // Crenellations.
        for cx in (fmin.x..fmax.x).step_by(3) {
            for cy in [fmin.y, fmax.y - 1] {
                painter
                    .aabb(Aabb {
                        min: Vec2::new(cx, cy).with_z(f_top),
                        max: Vec2::new(cx + 1, cy + 1).with_z(f_top + 2),
                    })
                    .fill(stone_dark.clone());
            }
        }
        // West gate of the fort, facing the path from the jetty.
        for gy in layout.fort.min.y + 8..layout.fort.min.y + 11 {
            painter
                .aabb(Aabb {
                    min: Vec2::new(fmin.x, gy).with_z(fz + 1),
                    max: Vec2::new(fmin.x + 1, gy + 1).with_z(fz + 4),
                })
                .clear();
        }
        painter.sprite(Vec2::new(fmin.x, layout.fort.min.y + 9).with_z(fz + 3), SpriteKind::DoorWide);
        // Courtyard path, torches and supplies.
        painter
            .aabb(Aabb {
                min: (center + Vec2::new(-12, -3)).with_z(base + 1),
                max: (center + Vec2::new(-4, 12)).with_z(base + 1),
            })
            .fill(sand);
        painter.sprite(fmin.with_z(fz + 2) + Vec3::new(4, 5, 0), SpriteKind::Crate);
        painter.sprite(fmin.with_z(fz + 2) + Vec3::new(5, 5, 0), SpriteKind::Barrel);
        painter.sprite(fmin.with_z(fz + 3) + Vec3::new(2, 13, 0), SpriteKind::WallLampSmall);
        painter.sprite(fmin.with_z(fz + 3) + Vec3::new(15, 13, 0), SpriteKind::WallLampSmall);

        // 6. Guarded hoard room east of the fort, behind a key door.
        let hmin = layout.hoard_room.min.xy();
        let hmax = layout.hoard_room.max.xy();
        let hz = base + 1;
        let h_top = layout.hoard_room.max.z + 1;
        painter
            .aabb(Aabb {
                min: hmin.with_z(hz),
                max: hmax.with_z(hz + 1),
            })
            .fill(gold.clone());
        painter
            .aabb(Aabb {
                min: hmin.with_z(hz + 1),
                max: hmax.with_z(h_top),
            })
            .fill(stone_dark.clone());
        painter
            .aabb(Aabb {
                min: (hmin + 1).with_z(hz + 1),
                max: (hmax - 1).with_z(h_top - 1),
            })
            .clear();
        // Corridor floor and walls between fort and hoard room.
        painter
            .aabb(Aabb {
                min: Vec2::new(fmax.x, fmin.y + 14).with_z(hz),
                max: Vec2::new(hmin.x + 1, fmin.y + 17).with_z(hz + 1),
            })
            .fill(stone.clone());
        painter
            .aabb(Aabb {
                min: Vec2::new(fmax.x, fmin.y + 14).with_z(hz + 1),
                max: Vec2::new(hmin.x, fmin.y + 15).with_z(hz + 4),
            })
            .fill(stone_dark.clone());
        painter
            .aabb(Aabb {
                min: Vec2::new(fmax.x, fmin.y + 16).with_z(hz + 1),
                max: Vec2::new(hmin.x, fmin.y + 17).with_z(hz + 4),
            })
            .fill(stone_dark.clone());
        // The guarded key door on the west wall of the hoard room.
        for dy in 0..3 {
            painter
                .aabb(Aabb {
                    min: Vec2::new(hmin.x, layout.hoard_door.y + dy).with_z(hz + 1),
                    max: Vec2::new(hmin.x + 1, layout.hoard_door.y + dy + 1).with_z(hz + 4),
                })
                .clear();
        }
        painter.sprite(layout.hoard_door, SpriteKind::KeyDoor);
        // Treasure chest, gold piles and torches inside the hoard room.
        let hoard_center = layout.hoard_room.min.xy() + Vec2::new(5, 5);
        painter.sprite(hoard_center.with_z(hz + 1), SpriteKind::PirateChest);
        for (gx, gy) in [(1, 1), (8, 1), (1, 8), (8, 8)] {
            painter
                .aabb(Aabb {
                    min: (hmin + Vec2::new(gx, gy)).with_z(hz + 1),
                    max: (hmin + Vec2::new(gx + 1, gy + 1)).with_z(hz + 2),
                })
                .fill(gold.clone());
        }
        painter.sprite(hmin.with_z(hz + 5) + Vec3::new(2, 2, 0), SpriteKind::WallLampSmall);
        painter.sprite(hmin.with_z(hz + 5) + Vec3::new(7, 7, 0), SpriteKind::WallLampSmall);

        // 6b. Pirate tavern east of the fort: bar, tables, lanterns and the
        // captain's corner. Recruits wait outside the door.
        let tmin = layout.tavern.min.xy();
        let tmax = layout.tavern.max.xy();
        let tz = base + 1;
        let t_top = layout.tavern.max.z + 1;
        painter
            .aabb(Aabb {
                min: tmin.with_z(tz),
                max: tmax.with_z(tz + 1),
            })
            .fill(stone_dark.clone());
        painter
            .aabb(Aabb {
                min: tmin.with_z(tz + 1),
                max: tmax.with_z(t_top),
            })
            .fill(wood.clone());
        painter
            .aabb(Aabb {
                min: (tmin + 1).with_z(tz + 1),
                max: (tmax - 1).with_z(t_top),
            })
            .clear();
        // Door gap on the south wall facing the recruit post.
        for dx in 4..7 {
            painter
                .aabb(Aabb {
                    min: Vec2::new(tmin.x + dx, tmax.y - 1).with_z(tz + 1),
                    max: Vec2::new(tmin.x + dx + 1, tmax.y).with_z(tz + 4),
                })
                .clear();
        }
        // Roof and a small sign post.
        painter
            .aabb(Aabb {
                min: tmin.with_z(t_top),
                max: tmax.with_z(t_top + 1),
            })
            .fill(dark_wood.clone());
        // Bar counter and barrels inside.
        painter
            .aabb(Aabb {
                min: (tmin + Vec2::new(2, 2)).with_z(tz + 1),
                max: (tmin + Vec2::new(8, 3)).with_z(tz + 2),
            })
            .fill(dark_wood.clone());
        for (bx, by) in [(2, 6), (7, 6), (10, 2)] {
            painter.sprite(
                (tmin + Vec2::new(bx, by)).with_z(tz + 1),
                SpriteKind::Barrel,
            );
        }
        painter.sprite((tmin + Vec2::new(4, 5)).with_z(tz + 1), SpriteKind::Crate);
        painter.sprite(tmin.with_z(tz + 4) + Vec3::new(1, 1, 0), SpriteKind::WallLampSmall);
        painter.sprite(
            tmin.with_z(tz + 4) + Vec3::new(10, 7, 0),
            SpriteKind::WallLampSmall,
        );
        // Captain's table and lantern in the north-east corner.
        painter.sprite(layout.captain_pos - Vec3::new(2, 0, 0), SpriteKind::Lantern);

        // 7. Beached pirate ship on the south-east shore.
        let smin = layout.beached_ship.min.xy();
        let smax = layout.beached_ship.max.xy();
        let sz = base + 1;
        // Low keel, widen hull, deck, bow and stern.
        painter
            .aabb(Aabb {
                min: (smin + Vec2::new(2, 2)).with_z(sz),
                max: (smax - Vec2::new(2, 2)).with_z(sz + 2),
            })
            .fill(dark_wood.clone());
        painter
            .aabb(Aabb {
                min: smin.with_z(sz + 1),
                max: smax.with_z(sz + 4),
            })
            .fill(wood.clone());
        painter
            .aabb(Aabb {
                min: (smin + Vec2::new(1, 1)).with_z(sz + 4),
                max: (smax - Vec2::new(1, 1)).with_z(sz + 5),
            })
            .fill(dark_wood.clone());
        // Raised bow and stern.
        painter
            .aabb(Aabb {
                min: smin.with_z(sz + 5),
                max: (smin + Vec2::new(3, 6)).with_z(sz + 8),
            })
            .fill(dark_wood.clone());
        painter
            .aabb(Aabb {
                min: (smax - Vec2::new(3, 6)).with_z(sz + 5),
                max: smax.with_z(sz + 8),
            })
            .fill(dark_wood.clone());
        // Leaning broken mast with a torn sail.
        let mast_base = (smin + Vec2::new(7, 3)).with_z(sz + 5);
        let mast_top = mast_base + Vec3::new(5, 1, 12);
        painter
            .line(mast_base, mast_top, 1.3)
            .fill(dark_wood.clone());
        painter
            .aabb(Aabb {
                min: (mast_base + Vec3::new(2, 0, 5)),
                max: (mast_base + Vec3::new(5, 1, 10)),
            })
            .fill(sail.clone());
        // Broken rail and scattered crates on the beach.
        painter.sprite(smin.with_z(sz + 2) + Vec3::new(1, 1, 0), SpriteKind::Barrel);
        painter.sprite(smin.with_z(sz + 1) + Vec3::new(3, -1, 0), SpriteKind::Crate);

        // 8. Cove and island sounds are attached to the site through lamps and
        // water; the spawns below populate the fort and hoard guard.
        let deps = [
            "common.entity.spot.pirate",
            "common.entity.spot.buccaneer",
            "common.entity.bosses.pirate_king",
            "common.entity.navy.pirate_captain",
            "common.entity.spot.pirate",
            "common.entity.village.bowman",
            "common.entity.village.guard",
            "common.entity.spot.witch_dark",
        ];
        let spawn_positions = [
            Vec2::new(fmin.x + 9, fmin.y + 10).with_z(fz + 1),
            (layout.beached_ship.min.xy() + Vec2::new(6, -2)).with_z(base + 1),
            layout.hoard_door.with_z(layout.hoard_door.z + 1) - Vec3::new(2, 0, 0),
            layout.captain_pos,
            layout.recruit_positions[0],
            layout.recruit_positions[1],
            layout.recruit_positions[2],
            layout.recruit_positions[3],
        ];
        for (asset, pos) in deps.into_iter().zip(spawn_positions) {
            painter.spawn(
                EntityInfo::at(pos.as_()).with_asset_expect(asset, &mut rng, None),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::site::{Site, SiteKind};

    #[test]
    fn pirate_hideout_plot_is_placed_as_real_terrain() {
        let mut rng = rand::rng();
        let origin = Vec2::new(320, -160);
        let site = Site::generate_pirate_hideout(&Land::empty(), &mut rng, origin);
        let plots: Vec<_> = site.plots().collect();
        assert_eq!(plots.len(), 1);
        let PlotKind::PirateHideout(hideout) = &plots[0].kind else {
            panic!("expected a PirateHideout plot");
        };
        assert!(hideout.alt >= CONFIG.sea_level as i32 + 2);
        let layout = hideout.layout();
        assert_eq!(layout.center.xy(), origin);
        assert!(layout.island_radius >= 40);
        // Cove, palisade, jetty, fort, hoard room and beached ship exist.
        assert!(layout.fort.min.x < layout.fort.max.x);
        assert!(layout.hoard_room.min.x >= layout.fort.max.x);
        assert!(layout.hoard_door.x == layout.hoard_room.min.x);
        assert!(layout.beached_ship.max.y < layout.palisade.min.y);
        assert!(layout.jetty_end.x < layout.jetty_start.x);
        assert_eq!(site.kind, Some(SiteKind::PirateHideout));
    }

    #[test]
    fn pirate_island_parts_fit_inside_the_plot_bounds() {
        let center = Vec2::new(100, 200);
        let base = CONFIG.sea_level as i32 + 2;
        let layout = PirateIslandLayout::at(center, base);
        let bounds = Aabr {
            min: center - 48,
            max: center + 48,
        };
        assert!(bounds.contains_point(layout.cove_center - layout.cove_radius));
        assert!(bounds.contains_point(layout.cove_center + layout.cove_radius));
        assert!(bounds.contains_point(layout.jetty_end));
        assert!(bounds.contains_point(layout.palisade.min));
        assert!(bounds.contains_point(layout.palisade.max));
        assert!(bounds.contains_point(layout.fort.max.xy()));
        assert!(bounds.contains_point(layout.hoard_room.max.xy()));
        assert!(bounds.contains_point(layout.beached_ship.max.xy()));
        // Tavern, captain, recruits and moored boats are real parts inside the plot.
        assert!(bounds.contains_point(layout.tavern.min.xy()));
        assert!(bounds.contains_point(layout.tavern.max.xy()));
        assert!(bounds.contains_point(layout.captain_pos.xy()));
        assert!(layout.captain_pos.x > layout.tavern.min.x);
        assert!(layout.captain_pos.x < layout.tavern.max.x);
        assert!(layout.captain_pos.y > layout.tavern.min.y);
        assert!(layout.captain_pos.y < layout.tavern.max.y);
        for pos in layout.recruit_positions {
            assert!(bounds.contains_point(pos.xy()));
        }
        for boat in layout.moored_boats {
            assert!(bounds.contains_point(boat.min.xy()));
            assert!(bounds.contains_point(boat.max.xy()));
            assert!(boat.max.x < layout.jetty_start.x);
        }
        // Hoard room is behind its guarded door and east of the fort.
        assert!(layout.hoard_door.x == layout.hoard_room.min.x);
        assert!(layout.hoard_door.y > layout.hoard_room.min.y && layout.hoard_door.y < layout.hoard_room.max.y);
        // Fort sits inside the palisade.
        assert!(layout.palisade.contains_point(layout.fort.min.xy()));
        assert!(layout.palisade.contains_point((layout.fort.max.xy() - Vec2::one())));
        // Jetty starts on the island and ends in the cove water.
        let cove_dist = (layout.jetty_end - layout.cove_center).as_::<f32>().magnitude();
        assert!(cove_dist <= layout.cove_radius as f32);
    }
}
