//! Realm biome layers for the new realms.
//!
//! Each [`RealmDef`] with a non-zero `biome_radius` paints a palette region
//! around its centre, places its unique resource node, and spawns its mob
//! types inside the biome. Arenas, portal frames and realm gates are still
//! built by [`super::boss`] on top of this layer.

use common::{
    bosses::{
        BOSSES, REALM_PORTALS, REALMS, RealmDef, RealmNodeDef, WORLD_BOSS_SPAWNS,
        boss_name_content, realm_mob_drops, realm_mob_name_content,
    },
    calendar::Calendar,
    generation::{EntityInfo, EntitySpawn},
    lottery::LootSpec,
    realm_blocks,
    resources::TimeOfDay,
    terrain::{Block, BlockKind, SpriteKind},
};
use rand::Rng;
use vek::{Rgb, Vec2, Vec3};

use crate::{Canvas, column::ColumnSample};

const MAX_ROAM_DIST: f32 = 80.0;
const BASE_AGGRO_DIST: f32 = 16.0;
/// Two entities of each mob type stand in the biome.
const MOBS_PER_TYPE: usize = 2;

fn rgb(color: [u8; 3]) -> Rgb<u8> { Rgb::new(color[0], color[1], color[2]) }

fn ground_z(col: &ColumnSample<'_>) -> i32 { col.alt.max(col.water_level).floor() as i32 + 1 }

fn in_chunk(pos: Vec2<i32>, chunk_wpos2d: Vec2<i32>, chunk_size: Vec2<i32>) -> bool {
    pos.x >= chunk_wpos2d.x
        && pos.x < chunk_wpos2d.x + chunk_size.x
        && pos.y >= chunk_wpos2d.y
        && pos.y < chunk_wpos2d.y + chunk_size.y
}

fn hash_u32(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^= value >> 16;
    value
}

fn id_seed(id: &str) -> u32 {
    id.bytes().fold(2_166_136_261u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    })
}

fn point_is_clear(pos: Vec2<i32>) -> bool {
    let arena_clear = 20 * 20;
    let portal_clear = 18 * 18;
    if BOSSES.iter().any(|boss| {
        let center = Vec2::new(boss.arena_pos[0], boss.arena_pos[1]);
        (center - pos).magnitude_squared() < arena_clear
    }) {
        return false;
    }
    !REALM_PORTALS.iter().any(|portal| {
        let center = Vec2::new(portal.frame_pos[0], portal.frame_pos[1]);
        (center - pos).magnitude_squared() < portal_clear
    })
}

/// Deterministic mob spawn point in a ring inside the realm biome.
fn mob_spawn_point(realm: &RealmDef, mob_index: usize, copy: usize) -> Vec2<i32> {
    let center = Vec2::new(realm.center[0], realm.center[1]);
    let max_radius = (realm.biome_radius as f32 - 16.0).max(24.0);
    for attempt in 0..16u32 {
        let seed = hash_u32(
            id_seed(realm.id)
                ^ (mob_index as u32).wrapping_mul(0x9e37_79b9)
                ^ (copy as u32).wrapping_mul(0x85eb_ca6b)
                ^ attempt.wrapping_mul(0xc2b2_ae35),
        );
        let angle = (seed & 0xffff) as f32 / 65536.0 * std::f32::consts::TAU;
        let ring = 26.0 + ((seed >> 16) as f32 / 65536.0) * (max_radius - 26.0).max(1.0);
        let pos = center
            + Vec2::new(
                (angle.cos() * ring).round() as i32,
                (angle.sin() * ring).round() as i32,
            );
        if point_is_clear(pos) {
            return pos;
        }
    }
    center
}

fn paint_biome_column(
    canvas: &mut Canvas,
    realm: &RealmDef,
    wpos: Vec2<i32>,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    let center = Vec2::new(realm.center[0], realm.center[1]);
    let radius = realm.biome_radius;
    let dx = i64::from(wpos.x - center.x);
    let dy = i64::from(wpos.y - center.y);
    let dist2 = dx * dx + dy * dy;
    if dist2 > i64::from(radius) * i64::from(radius) {
        return;
    }
    let Some(col) = canvas.col_or_gen(wpos).map(|col| col.into_owned()) else {
        return;
    };
    let base_z = ground_z(&col);
    let palette = realm.palette;
    let hash = hash_u32(
        (wpos.x as u32).wrapping_mul(73_856_093)
            ^ (wpos.y as u32).wrapping_mul(19_349_663)
            ^ id_seed(realm.id),
    );
    let top = match hash % 23 {
        0 => Block::new(BlockKind::GlowingRock, rgb(palette.glow)),
        1..=4 => Block::new(BlockKind::Rock, rgb(palette.stone)),
        5 => Block::new(BlockKind::Rock, rgb(palette.accent)),
        _ => Block::new(BlockKind::Earth, rgb(palette.floor)),
    };
    let under = Block::new(BlockKind::Earth, rgb(palette.dark));
    for z in base_z - 4..base_z - 1 {
        let pos = Vec3::new(wpos.x, wpos.y, z);
        if in_chunk(pos.xy(), chunk_wpos2d, chunk_size) {
            canvas.set(pos, under);
        }
    }
    if in_chunk(wpos, chunk_wpos2d, chunk_size) {
        canvas.set(Vec3::new(wpos.x, wpos.y, base_z - 1), top);
    }
    // Clear a low, walkable air space above the painted surface.
    for z in base_z..base_z + 3 {
        let pos = Vec3::new(wpos.x, wpos.y, z);
        if in_chunk(pos.xy(), chunk_wpos2d, chunk_size) {
            canvas.set(pos, Block::empty());
        }
    }
}

fn place_node(
    canvas: &mut Canvas,
    realm: &RealmDef,
    node: &RealmNodeDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    let base = Vec2::new(node.node_pos[0], node.node_pos[1]);
    let palette = realm.palette;
    let base_block = realm_blocks::realm_content(realm.id)
        .and_then(|content| content.blocks.blocks.first())
        .map(realm_blocks::block_from_def)
        .unwrap_or_else(|| Block::new(BlockKind::Rock, rgb(palette.stone)));
    let offsets = [(0, 0), (2, 1), (-2, 1), (1, -2), (-1, -2)];
    for (dx, dy) in offsets {
        let wpos2d = base + Vec2::new(dx, dy);
        if !in_chunk(wpos2d, chunk_wpos2d, chunk_size) {
            continue;
        }
        let Some(col) = canvas.col_or_gen(wpos2d).map(|col| col.into_owned()) else {
            continue;
        };
        let base_z = ground_z(&col);
        canvas.set(
            Vec3::new(wpos2d.x, wpos2d.y, base_z - 1),
            base_block,
        );
        canvas.set(
            Vec3::new(wpos2d.x, wpos2d.y, base_z),
            Block::air(node.sprite),
        );
    }
}

fn spawn_realm_mobs(
    canvas: &mut Canvas,
    realm: &RealmDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    for (mob_index, mob) in realm.mobs.iter().enumerate() {
        for copy in 0..MOBS_PER_TYPE {
            let pos2 = mob_spawn_point(realm, mob_index, copy);
            if !in_chunk(pos2, chunk_wpos2d, chunk_size) {
                continue;
            }
            let Some(col) = canvas.col_or_gen(pos2).map(|col| col.into_owned()) else {
                continue;
            };
            let pos = Vec3::new(
                pos2.x as f32 + 0.5,
                pos2.y as f32 + 0.5,
                ground_z(&col) as f32 + 0.1,
            );
            let mut entity = EntityInfo::at(pos).with_asset_expect(mob.entity_config, rng, time);
            entity.name = Some(realm_mob_name_content(mob));
            entity.overworld_art = Some(mob.id.to_owned());
            let drops = realm_mob_drops(mob);
            if !drops.is_empty() {
                entity.loot = LootSpec::All(
                    drops
                        .iter()
                        .map(|item| LootSpec::Item((*item).to_owned()))
                        .collect(),
                );
            }
            entity.idle_wander_factor = (mob.roam_radius / MAX_ROAM_DIST).clamp(0.15, 3.0);
            entity.aggro_range_multiplier =
                (mob.aggro_radius / BASE_AGGRO_DIST).clamp(0.25, 4.0);
            entity.scale = mob.scale;
            canvas.spawn(EntitySpawn::Entity(Box::new(entity)));
        }
    }
}

/// Deterministic spawn point for a rare world boss inside any realm.
fn rare_world_boss_point(realm: &RealmDef, spawn_index: usize) -> Option<Vec2<i32>> {
    let center = Vec2::new(realm.center[0], realm.center[1]);
    let max_radius = if realm.biome_radius > 20 {
        (realm.biome_radius as f32 - 20.0).max(30.0)
    } else {
        34.0
    };
    for attempt in 0..16u32 {
        let seed = hash_u32(
            id_seed(realm.id)
                ^ (spawn_index as u32).wrapping_mul(0x9e37_79b9)
                ^ attempt.wrapping_mul(0x85eb_ca6b)
                ^ 0x8f3a_5c17,
        );
        let angle = (seed & 0xffff) as f32 / 65536.0 * std::f32::consts::TAU;
        let ring = 22.0 + ((seed >> 16) as f32 / 65536.0) * (max_radius - 22.0).max(1.0);
        let pos = center
            + Vec2::new(
                (angle.cos() * ring).round() as i32,
                (angle.sin() * ring).round() as i32,
            );
        if point_is_clear(pos) {
            return Some(pos);
        }
    }
    None
}

/// Rare world bosses can appear in any realm. The roll is deterministic for a
/// realm and spawn row, and uses the very low chance from the common table.
fn spawn_rare_world_bosses(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    for (spawn_index, row) in WORLD_BOSS_SPAWNS.iter().enumerate() {
        if !row.any_realm {
            continue;
        }
        let Some(def) = BOSSES.iter().find(|boss| boss.id == row.boss_id) else {
            continue;
        };
        for realm in REALMS {
            let roll = (hash_u32(id_seed(realm.id) ^ id_seed(row.boss_id) ^ 0x0001_0003)
                % 10_000) as f32
                / 10_000.0;
            if roll >= row.spawn_chance {
                continue;
            }
            let Some(pos2) = rare_world_boss_point(realm, spawn_index) else {
                continue;
            };
            if !in_chunk(pos2, chunk_wpos2d, chunk_size) {
                continue;
            }
            let Some(col) = canvas.col_or_gen(pos2).map(|col| col.into_owned()) else {
                continue;
            };
            let pos = Vec3::new(
                pos2.x as f32 + 0.5,
                pos2.y as f32 + 0.5,
                ground_z(&col) as f32 + 0.1,
            );
            let mut entity = EntityInfo::at(pos)
                .with_asset_expect(def.entity_config, rng, time);
            entity.name = Some(boss_name_content(def));
            entity.idle_wander_factor = 2.5;
            entity.aggro_range_multiplier = 2.0;
            entity.scale = def.scale;
            canvas.spawn(EntitySpawn::Entity(Box::new(entity)));
        }
    }
}

/// Place generated realm harvest spots in a chunk. Each spot is a small pile
/// of realm blocks (with at least one glowing block) and grass around it whose
/// harvest drops realm seeds.
fn place_realm_harvest_spots(
    canvas: &mut Canvas,
    realm: &RealmDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    let spots = realm_blocks::harvest_spots(realm.id);
    if spots.is_empty() {
        return;
    }
    let chunk_center = chunk_wpos2d + chunk_size / 2;
    let reach = chunk_size.x.max(chunk_size.y) + 12;
    let offsets = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (1, 1)];
    let grass_offsets = [(2, 0), (-2, 0), (0, 2), (0, -2)];
    for spot in spots {
        let center = Vec2::new(spot.pos[0], spot.pos[1]);
        if (chunk_center - center).magnitude_squared() > reach * reach {
            continue;
        }
        for (index, block_id) in spot.blocks.iter().enumerate() {
            let Some(def) = realm_blocks::block_by_id_in(realm.id, block_id) else {
                continue;
            };
            let offset = offsets[index % offsets.len()];
            let wpos2d = center + Vec2::new(offset.0, offset.1);
            if !in_chunk(wpos2d, chunk_wpos2d, chunk_size) {
                continue;
            }
            let Some(col) = canvas.col_or_gen(wpos2d).map(|col| col.into_owned()) else {
                continue;
            };
            let base_z = ground_z(&col);
            canvas.set(
                Vec3::new(wpos2d.x, wpos2d.y, base_z - 1),
                realm_blocks::block_from_def(def),
            );
            canvas.set(
                Vec3::new(wpos2d.x, wpos2d.y, base_z),
                realm_blocks::block_from_def(def),
            );
        }
        for offset in grass_offsets {
            let wpos2d = center + Vec2::new(offset.0, offset.1);
            if !in_chunk(wpos2d, chunk_wpos2d, chunk_size) {
                continue;
            }
            let Some(col) = canvas.col_or_gen(wpos2d).map(|col| col.into_owned()) else {
                continue;
            };
            let base_z = ground_z(&col);
            canvas.set(
                Vec3::new(wpos2d.x, wpos2d.y, base_z),
                Block::air(SpriteKind::LongGrass),
            );
        }
    }
}

/// Paint realm biomes that touch this chunk, then place their nodes and mobs.
pub fn apply_realm_biomes_to(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let area = canvas.area();
    let chunk_size = Vec2::new(area.size().w as i32, area.size().h as i32);
    let chunk_center = chunk_wpos2d + chunk_size / 2;

    spawn_rare_world_bosses(canvas, chunk_wpos2d, chunk_size, rng, time);

    for realm in REALMS {
        place_realm_harvest_spots(canvas, realm, chunk_wpos2d, chunk_size);
        if realm.id == crate::layer::hearthwake::HEARTHWAKE_REALM_ID {
            // Hearthwake Reach is painted and populated by its own layer so no
            // generic overworld-style realm block or duplicate mob appears.
            if let Some(node) = realm.node {
                place_node(canvas, realm, &node, chunk_wpos2d, chunk_size);
            }
            continue;
        }
        if realm.biome_radius <= 0 {
            continue;
        }
        let center = Vec2::new(realm.center[0], realm.center[1]);
        let reach = realm.biome_radius + chunk_size.x.max(chunk_size.y);
        if (chunk_center - center).magnitude_squared() > reach * reach {
            continue;
        }
        for dy in 0..chunk_size.y {
            for dx in 0..chunk_size.x {
                let wpos = chunk_wpos2d + Vec2::new(dx, dy);
                paint_biome_column(canvas, realm, wpos, chunk_wpos2d, chunk_size);
            }
        }
        if let Some(node) = realm.node {
            place_node(canvas, realm, &node, chunk_wpos2d, chunk_size);
        }
        spawn_realm_mobs(canvas, realm, chunk_wpos2d, chunk_size, rng, time);
    }
}

/// Mineable node sprite kinds used by realm nodes, exposed for tests.
pub fn realm_node_sprites() -> impl Iterator<Item = SpriteKind> {
    REALMS
        .iter()
        .filter_map(|realm| realm.node.map(|node| node.sprite))
}
