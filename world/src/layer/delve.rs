//! Delve sites and their separate interior spaces.
//!
//! Each realm gets a small ruin entrance in its biome, away from the realm
//! gate. The entrance is a teleporter door that fades the player into a ruin
//! interior far from the overworld: three rooms, a corridor, and a boss room.
//! The deepest door is a teleporter that the server locks behind the realm's
//! story shard.

use common::{
    calendar::Calendar,
    comp::misc::PortalData,
    delves::{
        DELVE_BOSS_SPAWN_LOCAL, DELVE_CHEST_LOCAL, DELVE_DEEP_DOOR_LOCAL, DELVE_ENTRY_SPAWN_LOCAL,
        DELVE_EXIT_DOOR_LOCAL, DELVE_ROOM_LAYOUT, DELVES, DelveDef, delve_block_set,
        delve_boss_spawn_pos, delve_chest_pos, delve_deep_door_pos, delve_entry_spawn_pos,
        delve_exit_door_pos, delve_interior_max, delve_interior_min, delve_room_dressing,
    },
    generation::{EntityInfo, EntitySpawn, SpecialEntity},
    resources::{Secs, TimeOfDay},
    terrain::{Block, SpriteKind},
};
use rand::Rng;
use vek::{Rgb, Vec2, Vec3};

use crate::{Canvas, column::ColumnSample};

const EXTERIOR_OVERLAP_RADIUS: i32 = 14;
const WALL_HEIGHT: i32 = 6;

fn rgb(color: [u8; 3]) -> Rgb<u8> { Rgb::new(color[0], color[1], color[2]) }

fn ground_z(col: &ColumnSample<'_>) -> i32 { col.alt.max(col.water_level).floor() as i32 + 1 }

fn in_chunk(pos: Vec2<i32>, chunk_wpos2d: Vec2<i32>, chunk_size: Vec2<i32>) -> bool {
    pos.x >= chunk_wpos2d.x
        && pos.x < chunk_wpos2d.x + chunk_size.x
        && pos.y >= chunk_wpos2d.y
        && pos.y < chunk_wpos2d.y + chunk_size.y
}

fn overlaps_chunk(center: Vec2<i32>, radius: i32, chunk_wpos2d: Vec2<i32>, chunk_size: Vec2<i32>) -> bool {
    center.x + radius >= chunk_wpos2d.x
        && center.x - radius < chunk_wpos2d.x + chunk_size.x
        && center.y + radius >= chunk_wpos2d.y
        && center.y - radius < chunk_wpos2d.y + chunk_size.y
}

struct Palette {
    floor: Block,
    stone: Block,
    dark: Block,
    accent: Block,
    glow: Block,
}

fn palette_for(def: &DelveDef) -> Palette {
    // Use the realm's real block palette for delve rooms. Hearthwake delves
    // therefore use Hearthwake realm blocks, never generic overworld rock.
    let blocks = crate::layer::dungeons::dungeon_palette(def.realm);
    let _ = delve_block_set(def);
    Palette {
        floor: blocks.floor,
        stone: blocks.stone,
        dark: blocks.dark,
        accent: blocks.accent,
        glow: blocks.glow,
    }
}

fn set_in_chunk(
    canvas: &mut Canvas,
    pos: Vec3<i32>,
    block: Block,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    if in_chunk(pos.xy(), chunk_wpos2d, chunk_size) {
        canvas.set(pos, block);
    }
}

fn emit_clear_column(
    canvas: &mut Canvas,
    x: i32,
    y: i32,
    base_z: i32,
    clear_height: i32,
    floor: Block,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    for z in base_z - 4..base_z {
        set_in_chunk(canvas, Vec3::new(x, y, z), floor, chunk_wpos2d, chunk_size);
    }
    for z in base_z..base_z + clear_height {
        set_in_chunk(canvas, Vec3::new(x, y, z), Block::empty(), chunk_wpos2d, chunk_size);
    }
}

fn is_room_or_corridor(local: Vec2<i32>) -> bool {
    for room in DELVE_ROOM_LAYOUT {
        if local.x >= room.offset[0] - room.half[0]
            && local.x <= room.offset[0] + room.half[0]
            && local.y >= room.offset[1] - room.half[1]
            && local.y <= room.offset[1] + room.half[1]
        {
            return true;
        }
    }
    // Corridors between the rooms along y = 0.
    for (a, b) in [(28, 40), (68, 80), (108, 114)] {
        if local.x >= a && local.x <= b && local.y >= -2 && local.y <= 2 {
            return true;
        }
    }
    false
}

fn is_corridor_opening(local: Vec2<i32>) -> bool {
    let on_corridor_y = (-2..=2).contains(&local.y);
    if !on_corridor_y {
        return false;
    }
    // West entry and east exit of room 0.
    if local.x == 0 || (local.x == 28 && local.y.abs() <= 2) {
        return true;
    }
    // Openings between room 1 and its corridors.
    if local.x == 40 || local.x == 68 {
        return true;
    }
    // Openings between room 2 and its corridors.
    if local.x == 80 || local.x == 108 {
        return true;
    }
    // Boss room west wall opening.
    local.x == 114
}

fn build_exterior(
    canvas: &mut Canvas,
    def: &DelveDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    let site = Vec2::new(def.site_pos[0], def.site_pos[1]);
    let Some(col) = canvas.col_or_gen(site).map(|col| col.into_owned()) else {
        return;
    };
    let base_z = ground_z(&col);
    let palette = palette_for(def);
    let pad = palette.stone;
    for dx in -10i32..=10 {
        for dy in -8..=8 {
            emit_clear_column(
                canvas,
                site.x + dx,
                site.y + dy,
                base_z,
                WALL_HEIGHT + 2,
                pad,
                chunk_wpos2d,
                chunk_size,
            );
        }
    }
    // Broken outer walls around the entrance court.
    for dx in -10i32..=10 {
        for (dy, height) in [(-8i32, 5i32), (8, 4)] {
            if dx.abs() <= 2 {
                continue;
            }
            let top = height - ((dx + 10).rem_euclid(5) == 0) as i32;
            for h in 0..=top {
                let block = if h == top { palette.dark } else { palette.stone };
                set_in_chunk(
                    canvas,
                    Vec3::new(site.x + dx, site.y + dy, base_z + h),
                    block,
                    chunk_wpos2d,
                    chunk_size,
                );
            }
        }
    }
    for dy in -8i32..=8 {
        for (dx, height) in [(-10i32, 5i32), (10, 4)] {
            let top = height - ((dy + 8).rem_euclid(4) == 0) as i32;
            for h in 0..=top {
                let block = if h == top { palette.accent } else { palette.stone };
                set_in_chunk(
                    canvas,
                    Vec3::new(site.x + dx, site.y + dy, base_z + h),
                    block,
                    chunk_wpos2d,
                    chunk_size,
                );
            }
        }
    }
    // Door arch on the north side of the court, with a clear opening to the
    // teleporter at the centre.
    for dx in [-3, 3] {
        for h in 0..=6 {
            let block = if h == 6 { palette.glow } else { palette.stone };
            set_in_chunk(
                canvas,
                Vec3::new(site.x + dx, site.y - 8, base_z + h),
                block,
                chunk_wpos2d,
                chunk_size,
            );
        }
    }
    for dx in -3..=3 {
        set_in_chunk(
            canvas,
            Vec3::new(site.x + dx, site.y - 8, base_z + 7),
            palette.accent,
            chunk_wpos2d,
            chunk_size,
        );
    }
    for z in base_z..=base_z + 4 {
        for dx in -2..=2 {
            set_in_chunk(
                canvas,
                Vec3::new(site.x + dx, site.y - 8, z),
                Block::empty(),
                chunk_wpos2d,
                chunk_size,
            );
        }
    }
    // Threshold and glowing guide stones on the path to the door.
    for dx in [-2, 2] {
        set_in_chunk(
            canvas,
            Vec3::new(site.x + dx, site.y - 4, base_z),
            palette.glow,
            chunk_wpos2d,
            chunk_size,
        );
    }
    // Clear a straight path from the south approach to the door.
    for dy in -8..=8 {
        for dx in -2..=2 {
            for z in base_z..base_z + WALL_HEIGHT {
                set_in_chunk(
                    canvas,
                    Vec3::new(site.x + dx, site.y + dy, z),
                    Block::empty(),
                    chunk_wpos2d,
                    chunk_size,
                );
            }
            set_in_chunk(
                canvas,
                Vec3::new(site.x, site.y + dy, base_z - 1),
                palette.accent,
                chunk_wpos2d,
                chunk_size,
            );
        }
    }
}

fn build_interior(
    canvas: &mut Canvas,
    def: &DelveDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    let origin = Vec2::new(def.interior_origin[0], def.interior_origin[1]);
    let Some(col) = canvas.col_or_gen(origin).map(|col| col.into_owned()) else {
        return;
    };
    let base_z = ground_z(&col);
    let palette = palette_for(def);
    let min = Vec2::new(-2, -16);
    let max = Vec2::new(160, 16);
    for local_y in min.y..=max.y {
        for local_x in min.x..=max.x {
            let local = Vec2::new(local_x, local_y);
            if !is_room_or_corridor(local) {
                continue;
            }
            let x = origin.x + local_x;
            let y = origin.y + local_y;
            for z in base_z - 4..base_z {
                set_in_chunk(
                    canvas,
                    Vec3::new(x, y, z),
                    if local_y == 0 { palette.floor } else { palette.floor },
                    chunk_wpos2d,
                    chunk_size,
                );
            }
            for z in base_z..base_z + WALL_HEIGHT + 3 {
                set_in_chunk(
                    canvas,
                    Vec3::new(x, y, z),
                    Block::empty(),
                    chunk_wpos2d,
                    chunk_size,
                );
            }
        }
    }
    // Walls around each room, with openings at the corridors and doors.
    for room in DELVE_ROOM_LAYOUT {
        let x0 = room.offset[0] - room.half[0];
        let x1 = room.offset[0] + room.half[0];
        let y0 = room.offset[1] - room.half[1];
        let y1 = room.offset[1] + room.half[1];
        for x in x0..=x1 {
            for y in [y0, y1] {
                let x_abs = origin.x + x;
                let y_abs = origin.y + y;
                for h in 0..WALL_HEIGHT {
                    let block = if h == WALL_HEIGHT - 1 {
                        palette.dark
                    } else if (x + y + h).rem_euclid(9) == 0 {
                        palette.accent
                    } else {
                        palette.stone
                    };
                    set_in_chunk(
                        canvas,
                        Vec3::new(x_abs, y_abs, base_z + h),
                        block,
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            }
        }
        for y in y0..=y1 {
            for x in [x0, x1] {
                let local = Vec2::new(x, y);
                if is_corridor_opening(local) {
                    continue;
                }
                // Room 0 keeps a west opening for the return door.
                if x == 0 && y.abs() <= 1 {
                    continue;
                }
                let x_abs = origin.x + x;
                let y_abs = origin.y + y;
                for h in 0..WALL_HEIGHT {
                    let block = if h == WALL_HEIGHT - 1 {
                        palette.dark
                    } else if (x + y + h).rem_euclid(9) == 0 {
                        palette.accent
                    } else {
                        palette.stone
                    };
                    set_in_chunk(
                        canvas,
                        Vec3::new(x_abs, y_abs, base_z + h),
                        block,
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            }
        }
    }
    // Corridor walls along y = -2 and y = 2.
    for (a, b) in [(28, 40), (68, 80), (108, 114)] {
        for x in a..=b {
            for y in [-2, 2] {
                if x == a || x == b {
                    continue;
                }
                let x_abs = origin.x + x;
                let y_abs = origin.y + y;
                for h in 0..WALL_HEIGHT {
                    set_in_chunk(
                        canvas,
                        Vec3::new(x_abs, y_abs, base_z + h),
                        if h == WALL_HEIGHT - 1 { palette.dark } else { palette.stone },
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            }
        }
    }
    // Dressing and lighting for every room: ceiling beams, corner pillars with
    // glowing caps, wall lights and room props. Counts vary by delve and room.
    let prop_kinds = [
        SpriteKind::Crate,
        SpriteKind::SmallCrate,
        SpriteKind::DungeonChest1,
        SpriteKind::DungeonChest2,
        SpriteKind::DungeonChest3,
        SpriteKind::FireBowlGround,
        SpriteKind::Candle,
    ];
    for room in DELVE_ROOM_LAYOUT {
        let dressing = delve_room_dressing(def, room.index);
        let x0 = room.offset[0] - room.half[0];
        let x1 = room.offset[0] + room.half[0];
        let y0 = room.offset[1] - room.half[1];
        let y1 = room.offset[1] + room.half[1];
        // Ceiling beams.
        for step in 0..dressing.ceiling_beams {
            let span = (x1 - x0 - 6).max(1);
            let bx = x0 + 3 + (span * step as i32) / dressing.ceiling_beams.max(1) as i32;
            for y in (y0 + 1)..=(y1 - 1) {
                set_in_chunk(
                    canvas,
                    Vec3::new(origin.x + bx, origin.y + y, base_z + WALL_HEIGHT - 1),
                    palette.dark,
                    chunk_wpos2d,
                    chunk_size,
                );
            }
        }
        // Corner pillars with glow caps.
        for sx in [x0 + 2, x1 - 2] {
            for sy in [y0 + 2, y1 - 2] {
                for h in 0..WALL_HEIGHT {
                    let block = if h == WALL_HEIGHT - 1 {
                        palette.glow
                    } else {
                        palette.accent
                    };
                    set_in_chunk(
                        canvas,
                        Vec3::new(origin.x + sx, origin.y + sy, base_z + h),
                        block,
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            }
        }
        // Wall lights on the north and south walls.
        for step in 0..dressing.lights {
            let span = (x1 - x0 - 8).max(1);
            let lx = x0 + 4 + (span * step as i32) / dressing.lights.max(1) as i32;
            let ly = if step % 2 == 0 { y0 } else { y1 };
            set_in_chunk(
                canvas,
                Vec3::new(origin.x + lx, origin.y + ly, base_z + 3),
                palette.glow,
                chunk_wpos2d,
                chunk_size,
            );
        }
        // Room props along the north and south walls, clear of doors and chests.
        for p in 0..dressing.props {
            let span = (x1 - x0 - 10).max(1);
            let px = x0 + 5 + (span * p as i32) / dressing.props.max(1) as i32;
            let py = if p % 2 == 0 { y0 + 1 } else { y1 - 1 };
            let kind = prop_kinds
                [(p as usize + room.index + dressing.chest_variant as usize) % prop_kinds.len()];
            set_in_chunk(
                canvas,
                Vec3::new(origin.x + px, origin.y + py, base_z),
                Block::air(kind),
                chunk_wpos2d,
                chunk_size,
            );
        }
    }
    // Deepest door frame: two glowing pillars with a clear walk-through gap.
    let deep = delve_deep_door_pos(def);
    for dy in [-3, 3] {
        for h in 0..=WALL_HEIGHT {
            set_in_chunk(
                canvas,
                Vec3::new(deep[0], deep[1] + dy, base_z + h),
                if h == WALL_HEIGHT { palette.glow } else { palette.accent },
                chunk_wpos2d,
                chunk_size,
            );
        }
    }
    for dy in -2..=2 {
        for z in base_z..base_z + WALL_HEIGHT + 2 {
            set_in_chunk(
                canvas,
                Vec3::new(deep[0], deep[1] + dy, z),
                Block::empty(),
                chunk_wpos2d,
                chunk_size,
            );
        }
    }
    // Boss marker and chest sprite in the last room.
    let boss_local = Vec2::new(DELVE_BOSS_SPAWN_LOCAL[0], DELVE_BOSS_SPAWN_LOCAL[1]);
    let boss_abs = origin + boss_local;
    set_in_chunk(
        canvas,
        Vec3::new(boss_abs.x, boss_abs.y, base_z - 1),
        palette.glow,
        chunk_wpos2d,
        chunk_size,
    );
    let chest = delve_chest_pos(def);
    set_in_chunk(
        canvas,
        Vec3::new(chest[0], chest[1], base_z - 1),
        palette.accent,
        chunk_wpos2d,
        chunk_size,
    );
    set_in_chunk(
        canvas,
        Vec3::new(chest[0], chest[1], base_z),
        Block::air(SpriteKind::DungeonChest0),
        chunk_wpos2d,
        chunk_size,
    );
    // Mark the entry and boss room with glowing floor trim.
    for (local, glow) in [
        (DELVE_EXIT_DOOR_LOCAL, palette.glow),
        (DELVE_ENTRY_SPAWN_LOCAL, palette.accent),
        (DELVE_DEEP_DOOR_LOCAL, palette.glow),
        (DELVE_BOSS_SPAWN_LOCAL, palette.accent),
        (DELVE_CHEST_LOCAL, palette.glow),
    ] {
        let abs = Vec2::new(origin.x + local[0], origin.y + local[1]);
        set_in_chunk(
            canvas,
            Vec3::new(abs.x, abs.y, base_z - 1),
            glow,
            chunk_wpos2d,
            chunk_size,
        );
    }
}

fn spawn_portal(
    canvas: &mut Canvas,
    from: [i32; 2],
    from_z: f32,
    to: [i32; 2],
    to_z: f32,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    let from_xy = Vec2::new(from[0], from[1]);
    if !in_chunk(from_xy, chunk_wpos2d, chunk_size) {
        return;
    }
    let pos = Vec3::new(from[0] as f32 + 0.5, from[1] as f32 + 0.5, from_z + 0.1);
    let target = Vec3::new(to[0] as f32 + 0.5, to[1] as f32 + 0.5, to_z + 0.5);
    canvas.spawn(EntitySpawn::Entity(Box::new(
        EntityInfo::at(pos).into_special(SpecialEntity::Teleporter(PortalData {
            target,
            requires_no_aggro: false,
            buildup_time: Secs(0.6),
        })),
    )));
}

/// Apply delve exterior ruins, interiors and doors that touch this chunk.
pub fn apply_delves_to(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    _rng: &mut impl Rng,
    _time: Option<&(TimeOfDay, Calendar)>,
) {
    let area = canvas.area();
    let chunk_size = Vec2::new(area.size().w as i32, area.size().h as i32);

    for def in DELVES {
        let site = Vec2::new(def.site_pos[0], def.site_pos[1]);
        if overlaps_chunk(site, EXTERIOR_OVERLAP_RADIUS, chunk_wpos2d, chunk_size) {
            build_exterior(canvas, def, chunk_wpos2d, chunk_size);
        }
        let i_min = delve_interior_min(def);
        let i_max = delve_interior_max(def);
        let center = Vec2::new(
            (i_min[0] + i_max[0]) / 2,
            (i_min[1] + i_max[1]) / 2,
        );
        let radius = ((i_max[0] - i_min[0]).max(i_max[1] - i_min[1]) / 2) + 2;
        let interior_overlaps = overlaps_chunk(center, radius, chunk_wpos2d, chunk_size);
        if interior_overlaps {
            build_interior(canvas, def, chunk_wpos2d, chunk_size);
        }

        let Some(site_col) = canvas.col_or_gen(site).map(|col| col.into_owned()) else {
            continue;
        };
        let site_z = ground_z(&site_col);
        let origin = Vec2::new(def.interior_origin[0], def.interior_origin[1]);
        let Some(origin_col) = canvas.col_or_gen(origin).map(|col| col.into_owned()) else {
            continue;
        };
        let interior_z = ground_z(&origin_col);
        drop(origin_col);
        let exit_from = delve_exit_door_pos(def);
        let exit_to = [def.site_pos[0], def.site_pos[1] + 6];
        let exit_to_z = canvas
            .col_or_gen(Vec2::new(exit_to[0], exit_to[1]))
            .map(|col| ground_z(&col))
            .unwrap_or(site_z);
        spawn_portal(
            canvas,
            def.site_pos,
            site_z as f32,
            delve_entry_spawn_pos(def),
            interior_z as f32,
            chunk_wpos2d,
            chunk_size,
        );
        spawn_portal(
            canvas,
            exit_from,
            interior_z as f32,
            exit_to,
            exit_to_z as f32,
            chunk_wpos2d,
            chunk_size,
        );
        spawn_portal(
            canvas,
            delve_deep_door_pos(def),
            interior_z as f32,
            delve_boss_spawn_pos(def),
            interior_z as f32,
            chunk_wpos2d,
            chunk_size,
        );
    }
}

/// Delve site bounds, exposed for tests and debug checks.
pub fn delve_site_bounds(def: &DelveDef) -> ([i32; 2], [i32; 2]) {
    (
        [def.site_pos[0] - EXTERIOR_OVERLAP_RADIUS, def.site_pos[1] - EXTERIOR_OVERLAP_RADIUS],
        [def.site_pos[0] + EXTERIOR_OVERLAP_RADIUS, def.site_pos[1] + EXTERIOR_OVERLAP_RADIUS],
    )
}
