//! Fixed named arenas, realm name gates, and portal frames.
//!
//! Each boss row in `common::bosses::BOSSES` gives a fixed world position and
//! kind. Story bosses get a walled arena with two gate arches, braziers, benches
//! and ruins. Mini-bosses get a flat clearing with a marked ring. The world
//! boss gets an open field with broken pillars. Every piece uses existing block
//! kinds in the realm palette, plus existing small ruin prefabs.
//!
//! Each portal row in `common::bosses::REALM_PORTALS` builds a stone arch and
//! spawns a real teleporter portal object at the frame. Four realm gates with
//! the realm name carved in glowing blocks stand near the portals.

use common::{
    assets::AssetHandle,
    bosses::{
        BOSSES, BossDef, BossKind, MINI_ARENA_RADIUS, PORTAL_FRAME_RADIUS, REALM_CINDERFALL,
        REALM_PORTALS, RealmPortalDef, STORY_ARENA_RADIUS, WORLD_ARENA_RADIUS,
        arena_overlap_radius,
    },
    calendar::Calendar,
    comp::misc::PortalData,
    generation::{EntityInfo, EntitySpawn, SpecialEntity},
    lottery::LootSpec,
    resources::{Secs, TimeOfDay},
    terrain::{
        Block, BlockKind, SpriteKind,
        structure::{Structure, StructuresGroup},
    },
};
use lazy_static::lazy_static;
use rand::Rng;
use vek::{Rgb, Vec2, Vec3};

use crate::{Canvas, column::ColumnSample};

const LANDMARK_OVERLAP_RADIUS: i32 = 25;

lazy_static! {
    static ref RUIN_PREFAB: AssetHandle<StructuresGroup> =
        Structure::load_group("spots.grave_small");
}

#[derive(Clone, Copy)]
struct RealmPalette {
    floor: Rgb<u8>,
    stone: Rgb<u8>,
    dark: Rgb<u8>,
    accent: Rgb<u8>,
    wood: Rgb<u8>,
    glow: Rgb<u8>,
    ruin: Rgb<u8>,
}

fn rgb(color: [u8; 3]) -> Rgb<u8> { Rgb::new(color[0], color[1], color[2]) }

fn palette_for_realm(realm: &str) -> RealmPalette {
    let palette = common::bosses::realm_def(realm)
        .map(|realm| realm.palette)
        .unwrap_or_else(|| {
            common::bosses::realm_def(common::bosses::REALM_DAWN)
                .expect("dawn realm row")
                .palette
        });
    RealmPalette {
        floor: rgb(palette.floor),
        stone: rgb(palette.stone),
        dark: rgb(palette.dark),
        accent: rgb(palette.accent),
        wood: rgb(palette.wood),
        glow: rgb(palette.glow),
        ruin: rgb(palette.ruin),
    }
}

fn lighten(color: Rgb<u8>, add: u8) -> Rgb<u8> { color.map(|e| e.saturating_add(add)) }

fn ground_z(col: &ColumnSample<'_>) -> i32 { col.alt.max(col.water_level).floor() as i32 + 1 }

fn overlaps_chunk(center: Vec2<i32>, radius: i32, chunk_wpos2d: Vec2<i32>, chunk_size: Vec2<i32>) -> bool {
    center.x + radius >= chunk_wpos2d.x
        && center.x - radius < chunk_wpos2d.x + chunk_size.x
        && center.y + radius >= chunk_wpos2d.y
        && center.y - radius < chunk_wpos2d.y + chunk_size.y
}

fn in_chunk(pos: Vec2<i32>, chunk_wpos2d: Vec2<i32>, chunk_size: Vec2<i32>) -> bool {
    pos.x >= chunk_wpos2d.x
        && pos.x < chunk_wpos2d.x + chunk_size.x
        && pos.y >= chunk_wpos2d.y
        && pos.y < chunk_wpos2d.y + chunk_size.y
}

/// Where the small existing ruin prefab sits relative to an arena centre.
fn ruin_offset(kind: BossKind, realm: &str) -> Vec2<i32> {
    match kind {
        BossKind::MiniBoss => Vec2::new(0, -12),
        BossKind::StoryBoss => {
            if realm == REALM_CINDERFALL {
                Vec2::new(17, -17)
            } else {
                Vec2::new(-17, 17)
            }
        }
        BossKind::WorldBoss => Vec2::new(0, 21),
    }
}

fn prefab_seed(center: Vec2<i32>, tag: u32) -> u32 {
    (center.x as u32).wrapping_mul(73_856_093)
        ^ (center.y as u32).wrapping_mul(19_349_663)
        ^ tag
}

fn emit_floor_and_clear(
    center: Vec2<i32>,
    base_z: i32,
    radius: i32,
    clear_height: i32,
    top: impl Fn(i32, i32) -> Block,
    under: Block,
    emit: &mut dyn FnMut(Vec3<i32>, Block),
) {
    let r2 = radius * radius;
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            if dx * dx + dy * dy > r2 {
                continue;
            }
            let x = center.x + dx;
            let y = center.y + dy;
            for z in base_z - 4..base_z - 1 {
                emit(Vec3::new(x, y, z), under);
            }
            emit(Vec3::new(x, y, base_z - 1), top(dx, dy));
            for z in base_z..base_z + clear_height {
                emit(Vec3::new(x, y, z), Block::empty());
            }
        }
    }
}

fn emit_clear_column(
    x: i32,
    y: i32,
    base_z: i32,
    clear_height: i32,
    floor: Block,
    emit: &mut dyn FnMut(Vec3<i32>, Block),
) {
    for z in base_z - 4..base_z {
        emit(Vec3::new(x, y, z), floor);
    }
    for z in base_z..base_z + clear_height {
        emit(Vec3::new(x, y, z), Block::empty());
    }
}

fn emit_ruin_pad(
    center: Vec2<i32>,
    offset: Vec2<i32>,
    base_z: i32,
    palette: RealmPalette,
    emit: &mut dyn FnMut(Vec3<i32>, Block),
) {
    let cx = center.x + offset.x;
    let cy = center.y + offset.y;
    let pad = Block::new(BlockKind::Rock, palette.ruin);
    for dx in -2..=2 {
        for dy in -2..=2 {
            emit_clear_column(cx + dx, cy + dy, base_z, 7, pad, emit);
        }
    }
}

fn emit_brazier(
    x: i32,
    y: i32,
    base_z: i32,
    palette: RealmPalette,
    emit: &mut dyn FnMut(Vec3<i32>, Block),
) {
    emit(
        Vec3::new(x, y, base_z),
        Block::new(BlockKind::Rock, palette.dark),
    );
    emit(
        Vec3::new(x, y, base_z + 1),
        Block::new(BlockKind::GlowingRock, palette.glow),
    );
    emit(Vec3::new(x, y, base_z + 2), Block::air(SpriteKind::FireBowlGround));
}

fn emit_mini_arena(
    center: Vec2<i32>,
    base_z: i32,
    palette: RealmPalette,
    emit: &mut dyn FnMut(Vec3<i32>, Block),
) {
    let radius = MINI_ARENA_RADIUS;
    let under = Block::new(BlockKind::Earth, palette.dark);
    let ring_low = 9 * 9;
    let ring_high = 10 * 10;
    let centre = 4 * 4;
    emit_floor_and_clear(
        center,
        base_z,
        radius,
        8,
        |dx, dy| {
            let r2 = dx * dx + dy * dy;
            if r2 >= ring_low && r2 <= ring_high {
                Block::new(BlockKind::GlowingRock, palette.glow)
            } else if r2 <= centre {
                Block::new(BlockKind::Rock, palette.accent)
            } else {
                Block::new(BlockKind::Earth, palette.floor)
            }
        },
        under,
        emit,
    );
    // Marked ring posts, set away from the east/west entry paths.
    for (dx, dy) in [(6, 8), (-6, 8), (6, -8), (-6, -8)] {
        let x = center.x + dx;
        let y = center.y + dy;
        emit(Vec3::new(x, y, base_z), Block::new(BlockKind::Rock, palette.dark));
        emit(
            Vec3::new(x, y, base_z + 1),
            Block::new(BlockKind::GlowingRock, palette.glow),
        );
    }
    // Clear entry and exit paths at west and east.
    let path = Block::new(BlockKind::Rock, palette.accent);
    for side in [-1, 1] {
        for dist in radius + 1..=radius + 3 {
            for dy in -2..=2 {
                emit_clear_column(
                    center.x + side * dist,
                    center.y + dy,
                    base_z,
                    8,
                    path,
                    emit,
                );
            }
        }
    }
    // Flat pad for the existing ruin prefab on the north side.
    emit_ruin_pad(center, ruin_offset(BossKind::MiniBoss, ""), base_z, palette, emit);
}

fn emit_story_arena(
    center: Vec2<i32>,
    realm: &str,
    base_z: i32,
    palette: RealmPalette,
    emit: &mut dyn FnMut(Vec3<i32>, Block),
) {
    let wall = STORY_ARENA_RADIUS;
    let floor_radius = wall + 2;
    let under = Block::new(BlockKind::Rock, palette.dark);
    let inner_ring_low = 8 * 8;
    let inner_ring_high = 9 * 9;
    emit_floor_and_clear(
        center,
        base_z,
        floor_radius,
        10,
        |dx, dy| {
            let r2 = dx * dx + dy * dy;
            if r2 <= 4 {
                Block::new(BlockKind::Rock, palette.accent)
            } else if r2 >= inner_ring_low && r2 <= inner_ring_high {
                Block::new(BlockKind::Rock, palette.dark)
            } else {
                Block::new(BlockKind::Rock, palette.floor)
            }
        },
        under,
        emit,
    );

    // Outer wall ring with two clear gate openings at west and east.
    let wall_low = (wall - 1) * (wall - 1);
    let wall_high = (wall + 1) * (wall + 1);
    for dx in -(wall + 1)..=wall + 1 {
        for dy in -(wall + 1)..=wall + 1 {
            let r2 = dx * dx + dy * dy;
            if r2 < wall_low || r2 > wall_high {
                continue;
            }
            if dy.abs() <= 2 && dx.abs() >= wall - 3 {
                continue;
            }
            let x = center.x + dx;
            let y = center.y + dy;
            for h in 0..5 {
                let color = if h < 3 { palette.dark } else { palette.stone };
                emit(Vec3::new(x, y, base_z + h), Block::new(BlockKind::Rock, color));
            }
            if (dx + dy).rem_euclid(3) == 0 {
                emit(
                    Vec3::new(x, y, base_z + 5),
                    Block::new(BlockKind::Rock, palette.accent),
                );
            }
        }
    }

    // Gate corridors run through the wall and out to a flat landing.
    let path = Block::new(BlockKind::Rock, palette.accent);
    for side in [-1, 1] {
        for dist in wall - 3..=wall + 4 {
            for dy in -2..=2 {
                emit_clear_column(
                    center.x + side * dist,
                    center.y + dy,
                    base_z,
                    10,
                    path,
                    emit,
                );
            }
        }
        // Gate arch at the wall line.
        let gx = center.x + side * wall;
        for dy in -3..=3 {
            let y = center.y + dy;
            if dy.abs() == 3 {
                for h in 0..=6 {
                    emit(
                        Vec3::new(gx, y, base_z + h),
                        Block::new(BlockKind::Rock, lighten(palette.stone, 12)),
                    );
                }
                emit(
                    Vec3::new(gx, y, base_z + 7),
                    Block::new(BlockKind::GlowingRock, palette.glow),
                );
            } else {
                for h in 0..=7 {
                    emit(Vec3::new(gx, y, base_z + h), Block::empty());
                }
            }
        }
        for dy in -3..=3 {
            emit(
                Vec3::new(gx, center.y + dy, base_z + 6),
                Block::new(BlockKind::Rock, lighten(palette.stone, 8)),
            );
        }
        for dy in [-3, 0, 3] {
            emit(
                Vec3::new(gx, center.y + dy, base_z + 7),
                Block::new(BlockKind::GlowingRock, palette.glow),
            );
        }
    }

    // Braziers inside the wall, away from the gates and the centre.
    for (dx, dy) in [(10, 10), (-10, 10), (10, -10), (-10, -10)] {
        emit_brazier(center.x + dx, center.y + dy, base_z, palette, emit);
    }

    // Low seating rows along the north and south inner wall.
    let seat = Block::new(BlockKind::Wood, palette.wood);
    for sy in [-12, 12] {
        for sx in [-8, -7, -6, -5, -4, -3, 3, 4, 5, 6, 7, 8] {
            emit(
                Vec3::new(center.x + sx, center.y + sy, base_z),
                seat,
            );
        }
    }

    // Broken stone columns at the west corners.
    for (dx, dy, height) in [(-14, 14, 5), (-14, -14, 3)] {
        let x = center.x + dx;
        let y = center.y + dy;
        for px in -1..=1 {
            for py in -1..=1 {
                emit_clear_column(x + px, y + py, base_z, 7, Block::new(BlockKind::Rock, palette.ruin), emit);
            }
        }
        for h in 0..height {
            let color = if h % 2 == 0 { palette.stone } else { palette.dark };
            emit(Vec3::new(x, y, base_z + h), Block::new(BlockKind::Rock, color));
        }
        emit(Vec3::new(x + 1, y, base_z), Block::new(BlockKind::Rock, palette.ruin));
        emit(Vec3::new(x, y + 1, base_z), Block::new(BlockKind::Rock, palette.ruin));
    }

    // Flat pad for the existing ruin prefab on the east side away from the portal.
    emit_ruin_pad(
        center,
        ruin_offset(BossKind::StoryBoss, realm),
        base_z,
        palette,
        emit,
    );
}

fn emit_world_arena(
    center: Vec2<i32>,
    base_z: i32,
    palette: RealmPalette,
    emit: &mut dyn FnMut(Vec3<i32>, Block),
) {
    let radius = WORLD_ARENA_RADIUS;
    let under = Block::new(BlockKind::Earth, palette.dark);
    let ring_low = 11 * 11;
    let ring_high = 12 * 12;
    emit_floor_and_clear(
        center,
        base_z,
        radius,
        10,
        |dx, dy| {
            let r2 = dx * dx + dy * dy;
            if r2 >= ring_low && r2 <= ring_high {
                Block::new(BlockKind::Rock, palette.stone)
            } else if r2 <= 9 {
                Block::new(BlockKind::Rock, palette.accent)
            } else {
                Block::new(BlockKind::Earth, palette.floor)
            }
        },
        under,
        emit,
    );

    // Broken pillars on the north and south arcs. The east and west avenues
    // stay clear for entry and exit.
    let pillars = [
        (-20, -10, 5),
        (-14, -16, 2),
        (-6, -21, 0),
        (6, -21, 4),
        (14, -16, 1),
        (20, -10, 6),
        (-20, 10, 4),
        (-14, 16, 0),
        (-6, 21, 3),
        (6, 21, 5),
        (14, 16, 2),
        (20, 10, 1),
    ];
    for (dx, dy, height) in pillars {
        let x = center.x + dx;
        let y = center.y + dy;
        for h in 0..height {
            let color = if h % 2 == 0 { palette.stone } else { palette.dark };
            emit(Vec3::new(x, y, base_z + h), Block::new(BlockKind::Rock, color));
        }
        // Fallen rubble at the foot of each broken pillar.
        emit(Vec3::new(x, y, base_z), Block::new(BlockKind::Rock, palette.ruin));
        emit(
            Vec3::new(x + 1, y, base_z),
            Block::new(BlockKind::Rock, palette.ruin),
        );
        if height == 0 {
            emit(
                Vec3::new(x, y, base_z + 1),
                Block::new(BlockKind::Rock, palette.ruin),
            );
        }
    }

    // Flat pad for the existing ruin prefab on the south side.
    emit_ruin_pad(center, ruin_offset(BossKind::WorldBoss, ""), base_z, palette, emit);
}

fn emit_arena(
    kind: BossKind,
    realm: &str,
    center: Vec2<i32>,
    base_z: i32,
    emit: &mut dyn FnMut(Vec3<i32>, Block),
) {
    let palette = palette_for_realm(realm);
    match kind {
        BossKind::MiniBoss => emit_mini_arena(center, base_z, palette, emit),
        BossKind::StoryBoss => emit_story_arena(center, realm, base_z, palette, emit),
        BossKind::WorldBoss => emit_world_arena(center, base_z, palette, emit),
    }
}

fn emit_portal_frame(
    center: Vec2<i32>,
    base_z: i32,
    palette: RealmPalette,
    emit: &mut dyn FnMut(Vec3<i32>, Block),
) {
    let radius = PORTAL_FRAME_RADIUS;
    let slab = Block::new(BlockKind::Rock, palette.stone);
    let pillar = Block::new(BlockKind::Rock, lighten(palette.stone, 22));
    let cap = Block::new(BlockKind::GlowingRock, palette.glow);
    let r2 = radius * radius;
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            if dx * dx + dy * dy > r2 {
                continue;
            }
            let x = center.x + dx;
            let y = center.y + dy;
            for z in base_z - 4..base_z {
                emit(Vec3::new(x, y, z), slab);
            }
            for z in base_z..base_z + 8 {
                emit(Vec3::new(x, y, z), Block::empty());
            }
        }
    }
    for off in [Vec2::new(-3, 0), Vec2::new(3, 0)] {
        let p = center + off;
        for h in 0..6 {
            emit(Vec3::new(p.x, p.y, base_z + h), pillar);
        }
        emit(Vec3::new(p.x, p.y, base_z + 6), cap);
    }
    for dx in -3..=3 {
        emit(Vec3::new(center.x + dx, center.y, base_z + 6), cap);
    }
}

fn glyph(c: char) -> Option<[&'static str; 5]> {
    Some(match c {
        'A' => [".#.", "#.#", "###", "#.#", "#.#"],
        'B' => ["##.", "#.#", "##.", "#.#", "##."],
        'C' => [".##", "#..", "#..", "#..", ".##"],
        'D' => ["##.", "#.#", "#.#", "#.#", "##."],
        'E' => ["###", "#..", "##.", "#..", "###"],
        'F' => ["###", "#..", "##.", "#..", "#.."],
        'G' => [".##", "#..", "#.#", "#.#", ".##"],
        'H' => ["#.#", "#.#", "###", "#.#", "#.#"],
        'I' => ["###", ".#.", ".#.", ".#.", "###"],
        'J' => ["..#", "..#", "..#", "#.#", ".#."],
        'K' => ["#.#", "#.#", "##.", "#.#", "#.#"],
        'L' => ["#..", "#..", "#..", "#..", "###"],
        'M' => ["#.#", "###", "###", "#.#", "#.#"],
        'N' => ["#.#", "##.", "#.#", "#.#", "#.#"],
        'O' => [".#.", "#.#", "#.#", "#.#", ".#."],
        'P' => ["##.", "#.#", "##.", "#..", "#.."],
        'Q' => [".#.", "#.#", "#.#", "##.", ".##"],
        'R' => ["##.", "#.#", "##.", "#.#", "#.#"],
        'S' => [".##", "#..", ".#.", "..#", "##."],
        'T' => ["###", ".#.", ".#.", ".#.", ".#."],
        'U' => ["#.#", "#.#", "#.#", "#.#", "###"],
        'V' => ["#.#", "#.#", "#.#", "#.#", ".#."],
        'W' => ["#.#", "#.#", "###", "###", "#.#"],
        'X' => ["#.#", "#.#", ".#.", "#.#", "#.#"],
        'Y' => ["#.#", "#.#", ".#.", ".#.", ".#."],
        'Z' => ["###", "..#", ".#.", "#..", "###"],
        _ => return None,
    })
}

fn realm_name_lines(realm: &str) -> (String, String) {
    match realm {
        "Hearthwake Reach" => ("HEARTHWAKE".to_owned(), "REACH".to_owned()),
        "Cinderfall Marches" => ("CINDERFALL".to_owned(), "MARCHES".to_owned()),
        "The Broken Throne" => ("THE BROKEN".to_owned(), "THRONE".to_owned()),
        "The New Dawn" => ("THE NEW".to_owned(), "DAWN".to_owned()),
        other => {
            let words: Vec<&str> = other.split_whitespace().collect();
            if words.len() >= 2 {
                let mid = words.len() / 2;
                (words[..mid].join(" ").to_uppercase(), words[mid..].join(" ").to_uppercase())
            } else {
                (other.to_uppercase(), String::new())
            }
        }
    }
}

fn line_width(line: &str) -> i32 {
    let count = line.chars().count() as i32;
    if count == 0 {
        0
    } else {
        count * 3 + (count - 1)
    }
}

fn emit_text(
    text: &str,
    top_z: i32,
    wall_half: i32,
    center: Vec2<i32>,
    along_y: bool,
    block: Block,
    emit: &mut dyn FnMut(Vec3<i32>, Block),
) {
    let width = line_width(text);
    let start = -(width / 2);
    for (i, ch) in text.chars().enumerate() {
        let Some(rows) = glyph(ch) else {
            continue;
        };
        let base_t = start + i as i32 * 4;
        for (row, pixels) in rows.iter().enumerate() {
            for (col, pixel) in pixels.chars().enumerate() {
                if pixel != '#' {
                    continue;
                }
                let t = base_t + col as i32;
                if t.abs() > wall_half {
                    continue;
                }
                let z = top_z - row as i32;
                for c in [-1, 1] {
                    let pos = if along_y {
                        Vec3::new(center.x + c, center.y + t, z)
                    } else {
                        Vec3::new(center.x + t, center.y + c, z)
                    };
                    emit(pos, block);
                }
            }
        }
    }
}

fn emit_landmark(
    realm: &str,
    center: Vec2<i32>,
    base_z: i32,
    along_y: bool,
    emit: &mut dyn FnMut(Vec3<i32>, Block),
) {
    let palette = palette_for_realm(realm);
    let (line1, line2) = realm_name_lines(realm);
    let max_width = line_width(&line1).max(line_width(&line2));
    let wall_half = (max_width + 4) / 2;
    let wall = Block::new(BlockKind::Rock, palette.stone);
    let dark = Block::new(BlockKind::Rock, palette.dark);
    let letter = Block::new(BlockKind::GlowingRock, palette.glow);
    let pad = Block::new(BlockKind::Rock, palette.ruin);

    // Flat pad around the gate, with a clear strip through the opening.
    for t in -(wall_half + 2)..=wall_half + 2 {
        for c in -4..=4 {
            let (x, y) = if along_y {
                (center.x + c, center.y + t)
            } else {
                (center.x + t, center.y + c)
            };
            emit_clear_column(x, y, base_z, 6, pad, emit);
        }
    }

    // Wall slab with a 4-block-high, 5-wide opening at the bottom centre.
    for t in -wall_half..=wall_half {
        for c in -1..=1 {
            let (x, y) = if along_y {
                (center.x + c, center.y + t)
            } else {
                (center.x + t, center.y + c)
            };
            // Break the top of the right half into a jagged edge.
            let top_cut = if t > 2 { (t / 3).min(4) } else { 0 };
            let top = base_z + 15 - top_cut;
            for z in base_z..=top {
                if t.abs() <= 2 && z <= base_z + 3 {
                    continue;
                }
                let block = if z == top || (t + c + z).rem_euclid(7) == 0 {
                    dark
                } else {
                    wall
                };
                emit(Vec3::new(x, y, z), block);
            }
        }
    }

    // Clear the walk-through opening and the approach strips outside the wall.
    for t in -2..=2 {
        for c in -1..=1 {
            let (x, y) = if along_y {
                (center.x + c, center.y + t)
            } else {
                (center.x + t, center.y + c)
            };
            for z in base_z..=base_z + 3 {
                emit(Vec3::new(x, y, z), Block::empty());
            }
        }
        for c in [-4, -3, -2, 2, 3, 4] {
            let (x, y) = if along_y {
                (center.x + c, center.y + t)
            } else {
                (center.x + t, center.y + c)
            };
            for z in base_z..=base_z + 5 {
                emit(Vec3::new(x, y, z), Block::empty());
            }
        }
    }

    // Carved realm name on both faces, above the opening.
    emit_text(&line1, base_z + 14, wall_half, center, along_y, letter, emit);
    emit_text(&line2, base_z + 8, wall_half, center, along_y, letter, emit);

    // End piers: one tall and complete, one broken short.
    for (side, height) in [(-1, 18), (1, 11)] {
        let t = side * wall_half;
        for c in -1..=1 {
            let (x, y) = if along_y {
                (center.x + c, center.y + t)
            } else {
                (center.x + t, center.y + c)
            };
            for h in 0..height {
                let block = if h % 2 == 0 {
                    Block::new(BlockKind::Rock, lighten(palette.stone, 10))
                } else {
                    dark
                };
                emit(Vec3::new(x, y, base_z + h), block);
            }
        }
        let (cx, cy) = if along_y {
            (center.x, center.y + t)
        } else {
            (center.x + t, center.y)
        };
        if side < 0 {
            emit(
                Vec3::new(cx, cy, base_z + height),
                Block::new(BlockKind::GlowingRock, palette.glow),
            );
        } else {
            emit(
                Vec3::new(cx, cy, base_z + height),
                Block::new(BlockKind::Rock, palette.accent),
            );
        }
    }

    // Rubble at the broken pier foot.
    let (rx, ry) = if along_y {
        (center.x + 2, center.y + wall_half)
    } else {
        (center.x + wall_half, center.y + 2)
    };
    for (dx, dy, h) in [(0, 0, 0), (1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, 0, 1)] {
        emit(
            Vec3::new(rx + dx, ry + dy, base_z + h),
            Block::new(BlockKind::Rock, palette.ruin),
        );
    }
}

#[derive(Clone, Copy)]
struct RealmLandmark {
    realm: &'static str,
    center: [i32; 2],
    along_y: bool,
}

const REALM_LANDMARKS: &[RealmLandmark] = &[
    RealmLandmark {
        realm: "Hearthwake Reach",
        center: [208, 20],
        along_y: false,
    },
    RealmLandmark {
        realm: "Cinderfall Marches",
        center: [290, 192],
        along_y: false,
    },
    RealmLandmark {
        realm: "The Broken Throne",
        center: [270, 270],
        along_y: true,
    },
    RealmLandmark {
        realm: "The New Dawn",
        center: [288, 320],
        along_y: false,
    },
    RealmLandmark {
        realm: "Drowned Meridian",
        center: [424, 240],
        along_y: false,
    },
    RealmLandmark {
        realm: "Stormfall Crags",
        center: [440, 408],
        along_y: true,
    },
    RealmLandmark {
        realm: "Frostmere Expanse",
        center: [688, 408],
        along_y: false,
    },
    RealmLandmark {
        realm: "Emberwaste Caldera",
        center: [760, 564],
        along_y: true,
    },
    RealmLandmark {
        realm: "Starfall Steppe",
        center: [808, 168],
        along_y: false,
    },
    RealmLandmark {
        realm: "The Unmade",
        center: [552, 624],
        along_y: false,
    },
];

fn blit_ruin(
    canvas: &mut Canvas,
    center: Vec2<i32>,
    base_z: i32,
    tag: u32,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    if !overlaps_chunk(center, 5, chunk_wpos2d, chunk_size) {
        return;
    }
    let ruins = RUIN_PREFAB.read();
    let Some(structure) = ruins.first() else {
        return;
    };
    let units = Vec2::new(Vec2::new(1, 0), Vec2::new(0, 1));
    canvas.blit_structure(
        Vec3::new(center.x, center.y, base_z - 1),
        structure,
        prefab_seed(center, tag),
        units,
        false,
    );
}

fn build_arena(
    canvas: &mut Canvas,
    boss: &BossDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    let center = Vec2::new(boss.arena_pos[0], boss.arena_pos[1]);
    let Some(col) = canvas.col_or_gen(center).map(|col| col.into_owned()) else {
        return;
    };
    let base_z = ground_z(&col);
    let palette = palette_for_realm(boss.realm);
    let mut emit = |pos: Vec3<i32>, block: Block| {
        if in_chunk(pos.xy(), chunk_wpos2d, chunk_size) {
            canvas.set(pos, block);
        }
    };
    emit_arena(boss.kind, boss.realm, center, base_z, &mut emit);
    if boss.id == "kiln_wraith" {
        // The wilds boss gets its own kiln hollow: a ring of charred kiln
        // pillars with glowing ember caps, off the east/west entry paths.
        for (dx, dy) in [(-5, 5), (5, 5), (-7, -3), (7, -3), (-3, -7), (3, -7)] {
            let x = center.x + dx;
            let y = center.y + dy;
            for z in 0..=3 {
                emit(Vec3::new(x, y, base_z + z), Block::new(BlockKind::Rock, palette.dark));
            }
            emit(Vec3::new(x, y, base_z + 4), Block::new(BlockKind::GlowingRock, palette.glow));
        }
    }
    let ruin = center + ruin_offset(boss.kind, boss.realm);
    let tag = match boss.kind {
        BossKind::MiniBoss => 11,
        BossKind::StoryBoss => 23,
        BossKind::WorldBoss => 37,
    };
    blit_ruin(canvas, ruin, base_z, tag, chunk_wpos2d, chunk_size);
}

fn build_portal_frame(
    canvas: &mut Canvas,
    portal: &RealmPortalDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    let center = Vec2::new(portal.frame_pos[0], portal.frame_pos[1]);
    let Some(col) = canvas.col_or_gen(center).map(|col| col.into_owned()) else {
        return;
    };
    let base_z = ground_z(&col);
    let palette = palette_for_realm(portal.realm);
    emit_portal_frame(center, base_z, palette, &mut |pos, block| {
        if in_chunk(pos.xy(), chunk_wpos2d, chunk_size) {
            canvas.set(pos, block);
        }
    });
}

fn build_realm_landmark(
    canvas: &mut Canvas,
    landmark: &RealmLandmark,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    let center = Vec2::new(landmark.center[0], landmark.center[1]);
    let Some(col) = canvas.col_or_gen(center).map(|col| col.into_owned()) else {
        return;
    };
    let base_z = ground_z(&col);
    emit_landmark(landmark.realm, center, base_z, landmark.along_y, &mut |pos, block| {
        if in_chunk(pos.xy(), chunk_wpos2d, chunk_size) {
            canvas.set(pos, block);
        }
    });
}

fn spawn_boss(
    canvas: &mut Canvas,
    boss: &BossDef,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let center = Vec2::new(boss.arena_pos[0], boss.arena_pos[1]);
    let Some(col) = canvas.col_or_gen(center).map(|col| col.into_owned()) else {
        return;
    };
    let pos = Vec3::new(
        center.x as f32 + 0.5,
        center.y as f32 + 0.5,
        ground_z(&col) as f32 + 0.1,
    );
    let mut entity = EntityInfo::at(pos)
        .with_asset_expect(boss.entity_config, rng, time)
        .with_name(common::bosses::boss_name_content(boss))
        .with_scale(boss.scale)
        .with_no_flee()
        .with_loot_drop(LootSpec::Nothing);
    entity.overworld_art = Some(boss.id.to_owned());
    canvas.spawn(EntitySpawn::Entity(Box::new(entity)));
}

fn spawn_portal(
    canvas: &mut Canvas,
    portal: &RealmPortalDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    let frame = Vec2::new(portal.frame_pos[0], portal.frame_pos[1]);
    if !in_chunk(frame, chunk_wpos2d, chunk_size) {
        return;
    }
    let Some(frame_col) = canvas.col_or_gen(frame).map(|col| col.into_owned()) else {
        return;
    };
    let target_xy = Vec2::new(portal.target_pos[0], portal.target_pos[1]);
    let target_z = canvas
        .col_or_gen(target_xy)
        .map(|col| ground_z(&col))
        .unwrap_or(ground_z(&frame_col));
    let pos = Vec3::new(
        frame.x as f32 + 0.5,
        frame.y as f32 + 0.5,
        ground_z(&frame_col) as f32 + 0.1,
    );
    let target = Vec3::new(
        target_xy.x as f32 + 0.5,
        target_xy.y as f32 + 0.5,
        target_z as f32 + 0.5,
    );
    canvas.spawn(EntitySpawn::Entity(Box::new(
        EntityInfo::at(pos).into_special(SpecialEntity::Teleporter(PortalData {
            target,
            requires_no_aggro: false,
            buildup_time: Secs(0.6),
        })),
    )));
}

/// Place all boss arenas, portal frames and realm gates that touch this chunk,
/// and spawn entities for landmarks whose centre is inside this chunk.
pub fn apply_boss_landmarks_to(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let area = canvas.area();
    let chunk_size = Vec2::new(area.size().w as i32, area.size().h as i32);
    super::hearthwake::apply_hearthwake_places_to(canvas, chunk_wpos2d, rng, time);

    for boss in BOSSES {
        // The Forge-Heart Warden lives at the end of the tier 50 Hearthwake
        // delve, not in a wilds arena. Its lair room is built in dungeons.rs.
        if boss.id == "forge_heart_warden" {
            continue;
        }
        let center = Vec2::new(boss.arena_pos[0], boss.arena_pos[1]);
        if overlaps_chunk(center, arena_overlap_radius(boss.kind), chunk_wpos2d, chunk_size) {
            build_arena(canvas, boss, chunk_wpos2d, chunk_size);
        }
        if in_chunk(center, chunk_wpos2d, chunk_size) {
            spawn_boss(canvas, boss, rng, time);
        }
    }
    for portal in REALM_PORTALS {
        let center = Vec2::new(portal.frame_pos[0], portal.frame_pos[1]);
        if overlaps_chunk(center, PORTAL_FRAME_RADIUS, chunk_wpos2d, chunk_size) {
            build_portal_frame(canvas, portal, chunk_wpos2d, chunk_size);
        }
        spawn_portal(canvas, portal, chunk_wpos2d, chunk_size);
    }
    for landmark in REALM_LANDMARKS {
        let center = Vec2::new(landmark.center[0], landmark.center[1]);
        if overlaps_chunk(center, LANDMARK_OVERLAP_RADIUS, chunk_wpos2d, chunk_size) {
            build_realm_landmark(canvas, landmark, chunk_wpos2d, chunk_size);
        }
    }
    super::hearthwake::apply_hearthwake_cleanup_to(canvas, chunk_wpos2d);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    const GROUND_Z: i32 = 64;

    struct FlatTestWorld {
        min: Vec2<i32>,
        max: Vec2<i32>,
        solid: HashSet<(i32, i32, i32)>,
    }

    impl FlatTestWorld {
        fn new(min: Vec2<i32>, max: Vec2<i32>) -> Self {
            Self {
                min,
                max,
                solid: HashSet::new(),
            }
        }

        fn inside(&self, x: i32, y: i32) -> bool {
            x >= self.min.x && x <= self.max.x && y >= self.min.y && y <= self.max.y
        }

        fn apply(&mut self, pos: Vec3<i32>, block: Block) {
            if !self.inside(pos.x, pos.y) || pos.z < GROUND_Z {
                return;
            }
            let key = (pos.x, pos.y, pos.z);
            if block.is_solid() {
                self.solid.insert(key);
            } else {
                self.solid.remove(&key);
            }
        }

        fn is_solid(&self, x: i32, y: i32, z: i32) -> bool {
            if !self.inside(x, y) {
                return false;
            }
            if z < GROUND_Z {
                return true;
            }
            self.solid.contains(&(x, y, z))
        }

        fn walkable(&self, x: i32, y: i32, z: i32) -> bool {
            self.inside(x, y)
                && !self.is_solid(x, y, z)
                && !self.is_solid(x, y, z + 1)
                && self.is_solid(x, y, z - 1)
        }

        fn walk(&self, start: Vec2<i32>, goal: Vec2<i32>) -> Option<usize> {
            if !self.walkable(start.x, start.y, GROUND_Z)
                || !self.walkable(goal.x, goal.y, GROUND_Z)
            {
                return None;
            }
            let mut queue = VecDeque::new();
            let mut seen = HashSet::new();
            queue.push_back((start.x, start.y, GROUND_Z, 0usize));
            seen.insert((start.x, start.y, GROUND_Z));
            while let Some((x, y, z, steps)) = queue.pop_front() {
                if x == goal.x && y == goal.y {
                    return Some(steps);
                }
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nx = x + dx;
                    let ny = y + dy;
                    for dz in [0, 1, -1] {
                        let nz = z + dz;
                        if !self.walkable(nx, ny, nz) {
                            continue;
                        }
                        if seen.insert((nx, ny, nz)) {
                            queue.push_back((nx, ny, nz, steps + 1));
                        }
                    }
                }
            }
            None
        }
    }

    fn apply_all_boss_landmarks(world: &mut FlatTestWorld, base_z: i32) {
        for boss in BOSSES {
            let center = Vec2::new(boss.arena_pos[0], boss.arena_pos[1]);
            emit_arena(boss.kind, boss.realm, center, base_z, &mut |pos, block| {
                world.apply(pos, block);
            });
        }
        for portal in REALM_PORTALS {
            let center = Vec2::new(portal.frame_pos[0], portal.frame_pos[1]);
            let palette = palette_for_realm(portal.realm);
            emit_portal_frame(center, base_z, palette, &mut |pos, block| {
                world.apply(pos, block);
            });
        }
        for landmark in REALM_LANDMARKS {
            let center = Vec2::new(landmark.center[0], landmark.center[1]);
            emit_landmark(
                landmark.realm,
                center,
                base_z,
                landmark.along_y,
                &mut |pos, block| world.apply(pos, block),
            );
        }
    }

    fn scene_bounds(a: Vec2<i32>, b: Vec2<i32>, c: Vec2<i32>) -> (Vec2<i32>, Vec2<i32>) {
        let min_x = (a.x.min(b.x).min(c.x)) - 30;
        let min_y = (a.y.min(b.y).min(c.y)) - 28;
        let max_x = (a.x.max(b.x).max(c.x)) + 30;
        let max_y = (a.y.max(b.y).max(c.y)) + 28;
        (Vec2::new(min_x, min_y), Vec2::new(max_x, max_y))
    }

    #[test]
    fn bot_walks_story_arena_routes_and_arena_exits() {
        let mut road_pass = 0usize;
        let mut road_fail = 0usize;
        let mut portal_pass = 0usize;
        let mut portal_fail = 0usize;
        let mut exit_pass = 0usize;
        let mut exit_fail = 0usize;
        let mut failures: Vec<String> = Vec::new();

        for boss in BOSSES.iter().filter(|b| b.kind == BossKind::StoryBoss) {
            let center = Vec2::new(boss.arena_pos[0], boss.arena_pos[1]);
            let shard = boss.shard_item.expect("story boss shard");
            let portal = REALM_PORTALS
                .iter()
                .find(|p| p.requires_shard == shard)
                .expect("portal for story shard");
            let portal_pos = Vec2::new(portal.frame_pos[0], portal.frame_pos[1]);
            let landmark = REALM_LANDMARKS
                .iter()
                .find(|l| l.realm == portal.realm)
                .expect("landmark for realm");
            let landmark_pos = Vec2::new(landmark.center[0], landmark.center[1]);
            let (min, max) = scene_bounds(center, portal_pos, landmark_pos);
            let mut world = FlatTestWorld::new(min, max);
            apply_all_boss_landmarks(&mut world, GROUND_Z);

            // The nearest road or spawn pad is the flat approach on the west side.
            let road = Vec2::new(center.x - 30, center.y);
            match world.walk(road, center) {
                Some(steps) if steps <= 30 + 8 => road_pass += 1,
                Some(steps) => {
                    road_fail += 1;
                    failures.push(format!(
                        "{}: road to arena took {} steps (detour, west entry blocked)",
                        boss.id, steps
                    ));
                }
                None => {
                    road_fail += 1;
                    failures.push(format!("{}: road to arena has no path", boss.id));
                }
            }
            let dx = (portal_pos.x - center.x).abs() as usize;
            let dy = (portal_pos.y - center.y).abs() as usize;
            let straight = dx + dy;
            match world.walk(center, portal_pos) {
                Some(steps) if steps <= straight + 16 => portal_pass += 1,
                Some(steps) => {
                    portal_fail += 1;
                    failures.push(format!(
                        "{}: arena to portal took {} steps (detour, east exit blocked)",
                        boss.id, steps
                    ));
                }
                None => {
                    portal_fail += 1;
                    failures.push(format!("{}: arena to portal has no path", boss.id));
                }
            }
        }

        // No arena may trap a player: the centre must reach open ground on both
        // the entry and exit sides for every boss kind.
        for boss in BOSSES {
            let center = Vec2::new(boss.arena_pos[0], boss.arena_pos[1]);
            let radius = arena_overlap_radius(boss.kind) + 4;
            let mut world = FlatTestWorld::new(
                center - Vec2::new(radius + 4, radius + 4),
                center + Vec2::new(radius + 4, radius + 4),
            );
            emit_arena(boss.kind, boss.realm, center, GROUND_Z, &mut |pos, block| {
                world.apply(pos, block);
            });
            for (side, label) in [(-1, "west"), (1, "east")] {
                let outside = Vec2::new(center.x + side * radius, center.y);
                if world.walk(center, outside).is_some() {
                    exit_pass += 1;
                } else {
                    exit_fail += 1;
                    failures.push(format!("{}: cannot walk to {} exit", boss.id, label));
                }
            }
        }

        println!(
            "boss bot walk: road->story arena {} passed, {} failed; story arena->portal {} passed, {} failed; all arena exits {} passed, {} failed",
            road_pass, road_fail, portal_pass, portal_fail, exit_pass, exit_fail
        );
        assert_eq!(road_fail, 0, "road->arena failures: {failures:?}");
        assert_eq!(portal_fail, 0, "arena->portal failures: {failures:?}");
        assert_eq!(exit_fail, 0, "arena exit failures: {failures:?}");
    }
}
