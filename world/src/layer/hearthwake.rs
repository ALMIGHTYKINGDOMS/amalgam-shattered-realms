//! World generation for Hearthwake Reach (realm 1).
//!
//! Builds the ten land biomes, the four sky islands above Ashen Ridge and the
//! four cave biomes below the realm. Terrain blocks come from the realm block
//! hook with a clean palette fallback. Realm gates are never spawned at random
//! points; [`apply_built_portal_frame_hook`] is the only gate builder.

use common::{
    bosses::{BOSSES, REALM_PORTALS, realm_mob_drops, realm_mob_name_content},
    calendar::Calendar,
    comp::misc::PortalData,
    generation::{EntityInfo, EntitySpawn, SpecialEntity},
    lottery::LootSpec,
    realm_hearthwake::{
        self,
        world::{
            BuiltPortalFrameSite, CAVE_BIOMES, CaveBiomeDef, HearthBiomeDef, HearthTerrainLayer,
            LAND_BIOMES, SKY_ISLANDS, SkyIslandDef, biome_mob_set, hearthwake_terrain_block, realm,
            realm_block_from_def,
        },
    },
    resources::{Secs, TimeOfDay},
    terrain::{Block, BlockKind, SpriteKind},
};
use rand::Rng;
use vek::{Rgb, Vec2, Vec3};

use crate::{Canvas, column::ColumnSample};

const MAX_ROAM_DIST: f32 = 80.0;
const BASE_AGGRO_DIST: f32 = 16.0;
const MOBS_PER_TYPE: usize = 2;

fn rgb(color: [u8; 3]) -> Rgb<u8> { Rgb::new(color[0], color[1], color[2]) }

fn ground_z(col: &ColumnSample<'_>) -> i32 { col.alt.max(col.water_level).floor() as i32 + 1 }

fn in_chunk(pos: Vec2<i32>, chunk_wpos2d: Vec2<i32>, chunk_size: Vec2<i32>) -> bool {
    pos.x >= chunk_wpos2d.x
        && pos.x < chunk_wpos2d.x + chunk_size.x
        && pos.y >= chunk_wpos2d.y
        && pos.y < chunk_wpos2d.y + chunk_size.y
}

fn overlaps_chunk(
    center: Vec2<i32>,
    radius: i32,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) -> bool {
    center.x + radius >= chunk_wpos2d.x
        && center.x - radius < chunk_wpos2d.x + chunk_size.x
        && center.y + radius >= chunk_wpos2d.y
        && center.y - radius < chunk_wpos2d.y + chunk_size.y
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

fn shape_height(biome: &HearthBiomeDef, wpos: Vec2<i32>, center: Vec2<i32>) -> (i32, bool) {
    let shape = biome.shape;
    let max_h = shape.height();
    if max_h <= 0 {
        return (0, false);
    }
    let dist = (wpos - center).map(|e| e as f32).magnitude();
    let hash = hash_u32(
        (wpos.x as u32).wrapping_mul(73_856_093)
            ^ (wpos.y as u32).wrapping_mul(19_349_663)
            ^ id_seed(biome.id),
    );
    let noise = ((hash & 0xffff) as f32 / 65_535.0) * 2.0 - 1.0;
    let fine = (((hash >> 16) & 0xff) as f32 / 255.0) * 2.0 - 1.0;
    let raw = ((noise * 0.65 + fine * 0.35) * 0.5 + 0.5).clamp(0.0, 1.0);
    let mut h = (raw * max_h as f32 * (0.45 + shape.roughness() * 0.55)).round() as i32;
    let mut water = false;
    match shape {
        common::realm_hearthwake::world::HearthTerrainShape::RiverValley => {
            let bend = ((dist / 18.0) * 2.2).sin() * 6.0;
            let across = ((wpos.y - center.y) as f32 - bend).abs();
            if across < 5.0 {
                h = -1;
                water = true;
            } else {
                h = h.min(2);
            }
        },
        common::realm_hearthwake::world::HearthTerrainShape::VolcanicRidge => {
            let cone = (1.0 - dist / biome.radius.max(1) as f32).max(0.0);
            h += (cone * 12.0).round() as i32;
        },
        common::realm_hearthwake::world::HearthTerrainShape::SeaCliffs => {
            if dist > biome.radius as f32 * 0.62 {
                h += 5;
            }
        },
        common::realm_hearthwake::world::HearthTerrainShape::TerracedFarmland => {
            h = (h / 2) * 2;
        },
        common::realm_hearthwake::world::HearthTerrainShape::Wetland => {
            if raw < 0.32 {
                h = -1;
                water = true;
            }
        },
        _ => {},
    }
    (h, water)
}

fn paint_land_biome_columns(canvas: &mut Canvas, chunk_wpos2d: Vec2<i32>, chunk_size: Vec2<i32>) {
    let chunk_center = chunk_wpos2d + chunk_size / 2;
    for biome in LAND_BIOMES {
        let center = Vec2::new(biome.center[0], biome.center[1]);
        let reach = biome.radius + chunk_size.x.max(chunk_size.y);
        if (chunk_center - center).magnitude_squared() > reach * reach {
            continue;
        }
        let top_block = hearthwake_terrain_block(&biome, HearthTerrainLayer::Top);
        let stone_block = hearthwake_terrain_block(&biome, HearthTerrainLayer::Stone);
        let accent_block = hearthwake_terrain_block(&biome, HearthTerrainLayer::Accent);
        let glow_block = hearthwake_terrain_block(&biome, HearthTerrainLayer::Glow);
        let under_block = hearthwake_terrain_block(&biome, HearthTerrainLayer::Under);
        for dy in 0..chunk_size.y {
            for dx in 0..chunk_size.x {
                let wpos = chunk_wpos2d + Vec2::new(dx, dy);
                let d = wpos - center;
                if d.magnitude_squared() > biome.radius * biome.radius {
                    continue;
                }
                let Some(col) = canvas.col_or_gen(wpos).map(|col| col.into_owned()) else {
                    continue;
                };
                let base = ground_z(&col);
                let (h, water) = shape_height(&biome, wpos, center);
                let top_z = base + h;
                if top_z <= 4 {
                    continue;
                }
                let hash = hash_u32(
                    (wpos.x as u32).wrapping_mul(73_856_093)
                        ^ (wpos.y as u32).wrapping_mul(19_349_663)
                        ^ id_seed(biome.id)
                        ^ 0x0002_0003,
                );
                let top = if water {
                    Block::new(BlockKind::Water, rgb(biome.palette.water))
                } else {
                    match hash % 31 {
                        0 => glow_block,
                        1..=4 => stone_block,
                        5 => accent_block,
                        _ => top_block,
                    }
                };
                for z in (base - 4).max(1)..top_z - 1 {
                    let under = if z < base - 1 {
                        under_block
                    } else {
                        stone_block
                    };
                    set_in_chunk(
                        canvas,
                        Vec3::new(wpos.x, wpos.y, z),
                        under,
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
                set_in_chunk(
                    canvas,
                    Vec3::new(wpos.x, wpos.y, top_z - 1),
                    top,
                    chunk_wpos2d,
                    chunk_size,
                );
                for z in top_z..top_z + 5 {
                    set_in_chunk(
                        canvas,
                        Vec3::new(wpos.x, wpos.y, z),
                        Block::empty(),
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
                // Small ground cover so each biome reads from eye level.
                if !water && hash % 11 == 0 {
                    let cover = match biome.shape {
                        common::realm_hearthwake::world::HearthTerrainShape::RollingMeadows
                        | common::realm_hearthwake::world::HearthTerrainShape::TerracedFarmland
                        | common::realm_hearthwake::world::HearthTerrainShape::Wetland
                        | common::realm_hearthwake::world::HearthTerrainShape::AutumnWoodland => {
                            Some(Block::air(SpriteKind::LongGrass))
                        },
                        common::realm_hearthwake::world::HearthTerrainShape::ClayLimestoneHills
                        | common::realm_hearthwake::world::HearthTerrainShape::VolcanicRidge
                        | common::realm_hearthwake::world::HearthTerrainShape::SeaCliffs => {
                            Some(accent_block)
                        },
                        _ => None,
                    };
                    if let Some(cover) = cover {
                        set_in_chunk(
                            canvas,
                            Vec3::new(wpos.x, wpos.y, top_z),
                            cover,
                            chunk_wpos2d,
                            chunk_size,
                        );
                    }
                }
            }
        }
    }
}

fn spawn_realm_mob(
    canvas: &mut Canvas,
    mob_id: &str,
    pos2: Vec2<i32>,
    z: f32,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    if !in_chunk(pos2, chunk_wpos2d, chunk_size) {
        return;
    }
    let Some(mob) = realm().mobs.iter().find(|mob| mob.id == mob_id) else {
        return;
    };
    let pos = Vec3::new(pos2.x as f32 + 0.5, pos2.y as f32 + 0.5, z + 0.1);
    let mut entity = EntityInfo::at(pos).with_asset_expect(mob.entity_config, rng, time);
    entity.name = Some(realm_mob_name_content(mob));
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
    entity.aggro_range_multiplier = (mob.aggro_radius / BASE_AGGRO_DIST).clamp(0.25, 4.0);
    entity.scale = mob.scale;
    canvas.spawn(EntitySpawn::Entity(Box::new(entity)));
}

fn spawn_land_biome_mobs(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    for biome in LAND_BIOMES {
        let center = Vec2::new(biome.center[0], biome.center[1]);
        if !overlaps_chunk(center, biome.radius + 4, chunk_wpos2d, chunk_size) {
            continue;
        }
        for (mob_index, mob_id) in biome_mob_set(&biome).iter().enumerate() {
            for copy in 0..MOBS_PER_TYPE {
                let seed = hash_u32(
                    id_seed(biome.id)
                        ^ (mob_index as u32).wrapping_mul(0x9e37_79b9)
                        ^ (copy as u32).wrapping_mul(0x85eb_ca6b)
                        ^ 0x41c6_4e6d,
                );
                let angle = (seed & 0xffff) as f32 / 65_536.0 * std::f32::consts::TAU;
                let ring = 5.0
                    + ((seed >> 16) & 0xffff) as f32 / 65_536.0
                        * (biome.radius as f32 - 12.0).max(2.0);
                let pos2 = center
                    + Vec2::new(
                        (angle.cos() * ring).round() as i32,
                        (angle.sin() * ring).round() as i32,
                    );
                if !in_chunk(pos2, chunk_wpos2d, chunk_size) || !point_is_clear(pos2) {
                    continue;
                }
                let Some(col) = canvas.col_or_gen(pos2).map(|col| col.into_owned()) else {
                    continue;
                };
                let base = ground_z(&col);
                let (h, water) = shape_height(&biome, pos2, center);
                if water {
                    continue;
                }
                spawn_realm_mob(
                    canvas,
                    mob_id,
                    pos2,
                    (base + h) as f32,
                    chunk_wpos2d,
                    chunk_size,
                    rng,
                    time,
                );
            }
        }
    }
}

fn ore_sprite(item: &str) -> Option<SpriteKind> {
    match item {
        "common.items.mineral.ore.iron" => Some(SpriteKind::Iron),
        "common.items.mineral.ore.copper" => Some(SpriteKind::Copper),
        "common.items.mineral.ore.tin" => Some(SpriteKind::Tin),
        "common.items.mineral.ore.coal" => Some(SpriteKind::Coal),
        "common.items.mineral.gem.ruby" => Some(SpriteKind::Ruby),
        "common.items.mineral.gem.topaz" => Some(SpriteKind::Topaz),
        "common.items.mineral.gem.amethyst" => Some(SpriteKind::Amethyst),
        _ => None,
    }
}

fn build_sky_island(
    canvas: &mut Canvas,
    island: &SkyIslandDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let center = Vec2::new(island.center[0], island.center[1]);
    let way_up = Vec2::new(island.way_up_pos[0], island.way_up_pos[1]);
    if !overlaps_chunk(center, island.radius + 8, chunk_wpos2d, chunk_size)
        && !overlaps_chunk(way_up, 6, chunk_wpos2d, chunk_size)
    {
        return;
    }
    let Some(center_col) = canvas.col_or_gen(center).map(|col| col.into_owned()) else {
        return;
    };
    let ground_at_center = ground_z(&center_col);
    let top_z = ground_at_center + island.height;
    let ridge_palette = rgb([72, 66, 64]);
    let top_palette = rgb([96, 90, 82]);
    let accent = rgb([152, 72, 48]);
    let glow = rgb([255, 116, 52]);
    let dark = rgb([42, 38, 38]);

    // Floating rock disk with a tapered underside.
    for dy in 0..chunk_size.y {
        for dx in 0..chunk_size.x {
            let wpos = chunk_wpos2d + Vec2::new(dx, dy);
            let dist = (wpos - center).map(|e| e as f32).magnitude();
            if dist > island.radius as f32 {
                continue;
            }
            let hash = hash_u32(
                (wpos.x as u32).wrapping_mul(73_856_093)
                    ^ (wpos.y as u32).wrapping_mul(19_349_663)
                    ^ id_seed(island.id),
            );
            let edge = ((island.radius as f32 - dist) / 10.0).clamp(1.0, 10.0) as i32;
            let thickness = 6 + edge + (hash % 3) as i32;
            let surface_wave = if dist < island.radius as f32 * 0.72 {
                0
            } else {
                1
            };
            let solid_top = top_z - surface_wave;
            for z in solid_top - thickness..solid_top {
                let block = if z == solid_top - 1 {
                    if hash % 37 == 0 {
                        Block::new(BlockKind::GlowingRock, accent)
                    } else {
                        Block::new(BlockKind::Earth, top_palette)
                    }
                } else if z > solid_top - 5 {
                    Block::new(BlockKind::Rock, ridge_palette)
                } else {
                    Block::new(BlockKind::Rock, dark)
                };
                set_in_chunk(
                    canvas,
                    Vec3::new(wpos.x, wpos.y, z),
                    block,
                    chunk_wpos2d,
                    chunk_size,
                );
            }
            for z in solid_top..solid_top + 10 {
                set_in_chunk(
                    canvas,
                    Vec3::new(wpos.x, wpos.y, z),
                    Block::empty(),
                    chunk_wpos2d,
                    chunk_size,
                );
            }
        }
    }

    // Rare ore pockets in the island rock.
    for (ore_index, item) in island.ores.iter().enumerate() {
        let Some(sprite) = ore_sprite(item) else {
            continue;
        };
        for cluster in 0..4 {
            let seed = hash_u32(
                id_seed(island.id)
                    ^ (ore_index as u32).wrapping_mul(0x9e37_79b9)
                    ^ (cluster as u32).wrapping_mul(0x85eb_ca6b)
                    ^ 0x00a5_0001,
            );
            let angle = (seed & 0xffff) as f32 / 65_536.0 * std::f32::consts::TAU;
            let ring = ((seed >> 16) & 0xffff) as f32 / 65_536.0 * (island.radius as f32 * 0.72);
            let pos2 = center
                + Vec2::new(
                    (angle.cos() * ring).round() as i32,
                    (angle.sin() * ring).round() as i32,
                );
            let pos = Vec3::new(pos2.x, pos2.y, top_z - 3 - (cluster as i32 % 4));
            set_in_chunk(canvas, pos, Block::air(sprite), chunk_wpos2d, chunk_size);
        }
    }

    // Small forge ruin on each island.
    let forge = Vec2::new(island.forge_pos[0], island.forge_pos[1]);
    let forge_wall = rgb([118, 110, 102]);
    let forge_floor = rgb([92, 86, 80]);
    for dx in -6..=6 {
        for dy in -6..=6 {
            let wpos = forge + Vec2::new(dx, dy);
            let edge = dx.abs() == 6 || dy.abs() == 6;
            let corner = dx.abs() == 6 && dy.abs() == 6;
            set_in_chunk(
                canvas,
                Vec3::new(wpos.x, wpos.y, top_z - 1),
                Block::new(BlockKind::Rock, forge_floor),
                chunk_wpos2d,
                chunk_size,
            );
            if edge && !corner {
                for h in 0..3 {
                    set_in_chunk(
                        canvas,
                        Vec3::new(wpos.x, wpos.y, top_z + h),
                        Block::new(BlockKind::Rock, forge_wall),
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            }
        }
    }
    for dx in -1..=1 {
        for dy in -1..=1 {
            let wpos = forge + Vec2::new(dx, dy);
            set_in_chunk(
                canvas,
                Vec3::new(wpos.x, wpos.y, top_z),
                Block::new(BlockKind::Rock, glow),
                chunk_wpos2d,
                chunk_size,
            );
        }
    }
    set_in_chunk(
        canvas,
        Vec3::new(forge.x, forge.y, top_z + 1),
        Block::new(BlockKind::GlowingRock, glow),
        chunk_wpos2d,
        chunk_size,
    );
    set_in_chunk(
        canvas,
        Vec3::new(forge.x + 3, forge.y + 3, top_z),
        Block::air(SpriteKind::DungeonChest0),
        chunk_wpos2d,
        chunk_size,
    );

    // Spiral stair up from the ground at the way-up point, then a short
    // bridge from the stair top to the island rim.
    if let Some(way_col) = canvas.col_or_gen(way_up).map(|col| col.into_owned()) {
        let ground = ground_z(&way_col);
        let pillar = rgb([92, 84, 78]);
        let step = rgb([124, 112, 98]);
        let ascent = (top_z - ground).max(0);
        for h in 0..=ascent {
            let z = ground + h;
            for px in 0..=2 {
                let pos = Vec3::new(way_up.x, way_up.y, z + px);
                set_in_chunk(
                    canvas,
                    pos,
                    Block::new(BlockKind::Rock, pillar),
                    chunk_wpos2d,
                    chunk_size,
                );
            }
            let angle = h as f32 * 0.42;
            let step_pos = way_up
                + Vec2::new(
                    (angle.cos() * 3.0).round() as i32,
                    (angle.sin() * 3.0).round() as i32,
                );
            set_in_chunk(
                canvas,
                Vec3::new(step_pos.x, step_pos.y, z),
                Block::new(BlockKind::Rock, step),
                chunk_wpos2d,
                chunk_size,
            );
            for clear in 1..=3 {
                set_in_chunk(
                    canvas,
                    Vec3::new(step_pos.x, step_pos.y, z + clear),
                    Block::empty(),
                    chunk_wpos2d,
                    chunk_size,
                );
            }
        }
        // Bridge to the island edge.
        let center_f = center.map(|e| e as f32);
        let way_up_f = way_up.map(|e| e as f32);
        let to_center = center_f - way_up_f;
        let len = to_center.magnitude().max(1.0);
        let dir = to_center / len;
        let mut t = 0.0;
        while t <= len {
            let p = way_up_f + dir * t;
            if (p - center_f).magnitude() <= island.radius as f32 + 1.0 {
                for side in -1..=1 {
                    let perp = Vec2::new(-dir.y, dir.x) * side as f32;
                    let b = p + perp;
                    let b2 = Vec2::new(b.x.round() as i32, b.y.round() as i32);
                    set_in_chunk(
                        canvas,
                        Vec3::new(b2.x, b2.y, top_z - 1),
                        Block::new(BlockKind::Rock, step),
                        chunk_wpos2d,
                        chunk_size,
                    );
                    set_in_chunk(
                        canvas,
                        Vec3::new(b2.x, b2.y, top_z),
                        Block::empty(),
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
                break;
            }
            t += 1.0;
        }
    }

    // Fire mobs on the island top.
    for (mob_index, mob_id) in island.fire_mobs.iter().enumerate() {
        for copy in 0..MOBS_PER_TYPE {
            let seed = hash_u32(
                id_seed(island.id)
                    ^ (mob_index as u32).wrapping_mul(0x9e37_79b9)
                    ^ (copy as u32).wrapping_mul(0x85eb_ca6b)
                    ^ 0x0007_0007,
            );
            let angle = (seed & 0xffff) as f32 / 65_536.0 * std::f32::consts::TAU;
            let ring = ((seed >> 16) & 0xffff) as f32 / 65_536.0 * (island.radius as f32 * 0.55);
            let pos2 = center
                + Vec2::new(
                    (angle.cos() * ring).round() as i32,
                    (angle.sin() * ring).round() as i32,
                );
            spawn_realm_mob(
                canvas,
                mob_id,
                pos2,
                top_z as f32,
                chunk_wpos2d,
                chunk_size,
                rng,
                time,
            );
        }
    }
}

fn build_cave_biome(
    canvas: &mut Canvas,
    cave: &CaveBiomeDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let center = Vec2::new(cave.center[0], cave.center[1]);
    let entrance = Vec2::new(cave.entrance_pos[0], cave.entrance_pos[1]);
    if !overlaps_chunk(center, cave.radius + 5, chunk_wpos2d, chunk_size)
        && !overlaps_chunk(entrance, 6, chunk_wpos2d, chunk_size)
    {
        return;
    }
    let Some(center_col) = canvas.col_or_gen(center).map(|col| col.into_owned()) else {
        return;
    };
    let surface = ground_z(&center_col);
    let cave_floor = (surface - cave.depth).max(6);
    let floor_block = Block::new(BlockKind::Rock, rgb(cave.floor));
    let wall_block = Block::new(BlockKind::Rock, rgb(cave.wall));
    let accent_block = Block::new(BlockKind::Rock, rgb(cave.accent));
    let glow_block = Block::new(BlockKind::GlowingRock, rgb(cave.glow));
    let light_block = Block::new(BlockKind::GlowingRock, rgb(cave.light));
    let realm_light = cave
        .light_blocks
        .iter()
        .find_map(|id| realm_hearthwake::block_by_id(id))
        .map(realm_block_from_def);
    let ceiling_h = 7 + (cave.radius / 10);

    for dy in 0..chunk_size.y {
        for dx in 0..chunk_size.x {
            let wpos = chunk_wpos2d + Vec2::new(dx, dy);
            let dist = (wpos - center).map(|e| e as f32).magnitude();
            if dist > cave.radius as f32 {
                continue;
            }
            let hash = hash_u32(
                (wpos.x as u32).wrapping_mul(73_856_093)
                    ^ (wpos.y as u32).wrapping_mul(19_349_663)
                    ^ id_seed(cave.id),
            );
            let floor_z = cave_floor + ((hash % 3) as i32 - 1);
            let ceiling_z = floor_z + ceiling_h + ((hash >> 3) % 3) as i32;
            let rim = dist > cave.radius as f32 - 2.0;
            for z in floor_z..=ceiling_z {
                let block = if z == floor_z {
                    if hash % 29 == 0 {
                        accent_block
                    } else {
                        floor_block
                    }
                } else if rim {
                    wall_block
                } else if z == ceiling_z && hash % 19 == 0 {
                    light_block
                } else if z == ceiling_z {
                    wall_block
                } else {
                    Block::empty()
                };
                set_in_chunk(
                    canvas,
                    Vec3::new(wpos.x, wpos.y, z),
                    block,
                    chunk_wpos2d,
                    chunk_size,
                );
            }
            set_in_chunk(
                canvas,
                Vec3::new(wpos.x, wpos.y, floor_z - 1),
                floor_block,
                chunk_wpos2d,
                chunk_size,
            );
            set_in_chunk(
                canvas,
                Vec3::new(wpos.x, wpos.y, ceiling_z + 1),
                wall_block,
                chunk_wpos2d,
                chunk_size,
            );
            // Hanging lanterns and embedded light blocks.
            if dist < cave.radius as f32 - 4.0 && hash % 31 == 0 {
                let block = realm_light.unwrap_or(glow_block);
                set_in_chunk(
                    canvas,
                    Vec3::new(wpos.x, wpos.y, ceiling_z),
                    block,
                    chunk_wpos2d,
                    chunk_size,
                );
            }
            // Ore veins on the wall rim.
            if rim && hash % 23 == 0 {
                if let Some(item) = cave.ores.get(((hash >> 8) as usize) % cave.ores.len())
                    && let Some(sprite) = ore_sprite(item)
                {
                    set_in_chunk(
                        canvas,
                        Vec3::new(wpos.x, wpos.y, floor_z + 1 + ((hash >> 4) % 3) as i32),
                        Block::air(sprite),
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            }
        }
    }

    // Loot chest in the middle of the cave.
    let chest_pos = center;
    if in_chunk(chest_pos, chunk_wpos2d, chunk_size) {
        set_in_chunk(
            canvas,
            Vec3::new(chest_pos.x, chest_pos.y, cave_floor - 1),
            floor_block,
            chunk_wpos2d,
            chunk_size,
        );
        set_in_chunk(
            canvas,
            Vec3::new(chest_pos.x, chest_pos.y, cave_floor),
            Block::air(SpriteKind::DungeonChest0),
            chunk_wpos2d,
            chunk_size,
        );
    }

    // Spiral stair down from the surface at the entrance point. The entrance
    // sits inside the cave radius, so the stair opens into the chamber.
    if let Some(entrance_col) = canvas.col_or_gen(entrance).map(|col| col.into_owned()) {
        let surface_z = ground_z(&entrance_col);
        let steps = (surface_z - cave_floor).max(0);
        let pillar = wall_block;
        let step_block = accent_block;
        for h in 0..=steps {
            let z = surface_z - 1 - h;
            for px in 0..=1 {
                let pos = Vec3::new(entrance.x, entrance.y, z - px);
                set_in_chunk(canvas, pos, pillar, chunk_wpos2d, chunk_size);
            }
            let angle = h as f32 * 0.42;
            let step_pos = entrance
                + Vec2::new(
                    (angle.cos() * 3.0).round() as i32,
                    (angle.sin() * 3.0).round() as i32,
                );
            set_in_chunk(
                canvas,
                Vec3::new(step_pos.x, step_pos.y, z),
                step_block,
                chunk_wpos2d,
                chunk_size,
            );
            for clear in 1..=3 {
                set_in_chunk(
                    canvas,
                    Vec3::new(step_pos.x, step_pos.y, z + clear),
                    Block::empty(),
                    chunk_wpos2d,
                    chunk_size,
                );
            }
        }
    }

    // Cave mobs.
    for (mob_index, mob_id) in cave.mob_ids.iter().enumerate() {
        for copy in 0..MOBS_PER_TYPE {
            let seed = hash_u32(
                id_seed(cave.id)
                    ^ (mob_index as u32).wrapping_mul(0x9e37_79b9)
                    ^ (copy as u32).wrapping_mul(0x85eb_ca6b)
                    ^ 0x000c_0001,
            );
            let angle = (seed & 0xffff) as f32 / 65_536.0 * std::f32::consts::TAU;
            let ring =
                3.0 + ((seed >> 16) & 0xffff) as f32 / 65_536.0 * (cave.radius as f32 * 0.55);
            let pos2 = center
                + Vec2::new(
                    (angle.cos() * ring).round() as i32,
                    (angle.sin() * ring).round() as i32,
                );
            spawn_realm_mob(
                canvas,
                mob_id,
                pos2,
                cave_floor as f32,
                chunk_wpos2d,
                chunk_size,
                rng,
                time,
            );
        }
    }
}

/// Apply the Hearthwake Reach world layer to one chunk.
pub fn apply_hearthwake_realm_to(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let area = canvas.area();
    let chunk_size = Vec2::new(area.size().w as i32, area.size().h as i32);
    paint_land_biome_columns(canvas, chunk_wpos2d, chunk_size);
    spawn_land_biome_mobs(canvas, chunk_wpos2d, chunk_size, rng, time);
    for island in SKY_ISLANDS {
        build_sky_island(canvas, &island, chunk_wpos2d, chunk_size, rng, time);
    }
    for cave in CAVE_BIOMES {
        build_cave_biome(canvas, &cave, chunk_wpos2d, chunk_size, rng, time);
    }
}

/// Build a realm gate at a player built frame hook. Call this only after a
/// player has built the frame at the chosen fixed spot. World generation does
/// not call it, so no portal spawns at a random point.
pub fn apply_built_portal_frame_hook(
    canvas: &mut Canvas,
    site: &BuiltPortalFrameSite,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    _rng: &mut impl Rng,
    _time: Option<&(TimeOfDay, Calendar)>,
) -> bool {
    let frame = Vec2::new(site.frame_pos[0], site.frame_pos[1]);
    if !overlaps_chunk(frame, 8, chunk_wpos2d, chunk_size) {
        return false;
    }
    let Some(frame_col) = canvas.col_or_gen(frame).map(|col| col.into_owned()) else {
        return false;
    };
    let base_z = ground_z(&frame_col);
    let stone = Block::new(BlockKind::Rock, rgb([112, 104, 94]));
    let cap = Block::new(BlockKind::GlowingRock, rgb([255, 168, 82]));
    for dx in -6..=6 {
        for dy in -6..=6 {
            if dx * dx + dy * dy > 36 {
                continue;
            }
            let wpos = frame + Vec2::new(dx, dy);
            for z in base_z - 2..base_z {
                set_in_chunk(
                    canvas,
                    Vec3::new(wpos.x, wpos.y, z),
                    stone,
                    chunk_wpos2d,
                    chunk_size,
                );
            }
            for z in base_z..base_z + 9 {
                set_in_chunk(
                    canvas,
                    Vec3::new(wpos.x, wpos.y, z),
                    Block::empty(),
                    chunk_wpos2d,
                    chunk_size,
                );
            }
        }
    }
    for off in [-3, 3] {
        let p = frame + Vec2::new(off, 0);
        for h in 0..6 {
            set_in_chunk(
                canvas,
                Vec3::new(p.x, p.y, base_z + h),
                stone,
                chunk_wpos2d,
                chunk_size,
            );
        }
        set_in_chunk(
            canvas,
            Vec3::new(p.x, p.y, base_z + 6),
            cap,
            chunk_wpos2d,
            chunk_size,
        );
    }
    for dx in -3..=3 {
        set_in_chunk(
            canvas,
            Vec3::new(frame.x + dx, frame.y, base_z + 6),
            cap,
            chunk_wpos2d,
            chunk_size,
        );
    }
    if in_chunk(frame, chunk_wpos2d, chunk_size) {
        let target_xy = Vec2::new(site.portal.target_pos[0], site.portal.target_pos[1]);
        let target_z = canvas
            .col_or_gen(target_xy)
            .map(|col| ground_z(&col))
            .unwrap_or(base_z);
        let pos = Vec3::new(
            frame.x as f32 + 0.5,
            frame.y as f32 + 0.5,
            base_z as f32 + 0.1,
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
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::realm_hearthwake::world::{
        HEARTHWAKE_CAVE_BIOME_COUNT, HEARTHWAKE_LAND_BIOME_COUNT, HEARTHWAKE_SKY_ISLAND_COUNT,
        SKY_ISLAND_MIN_SPAN, built_portal_frame_hook, random_portal_spawn_allowed,
        random_portal_spawn_points,
    };
    use std::collections::HashSet;

    #[test]
    fn world_layer_data_covers_ten_biomes_four_islands_and_four_caves() {
        assert_eq!(LAND_BIOMES.len(), HEARTHWAKE_LAND_BIOME_COUNT);
        assert_eq!(SKY_ISLANDS.len(), HEARTHWAKE_SKY_ISLAND_COUNT);
        assert_eq!(CAVE_BIOMES.len(), HEARTHWAKE_CAVE_BIOME_COUNT);
        let biome_shapes: HashSet<&str> =
            LAND_BIOMES.iter().map(|biome| biome.shape.id()).collect();
        assert_eq!(biome_shapes.len(), HEARTHWAKE_LAND_BIOME_COUNT);
        for island in SKY_ISLANDS {
            assert!(island.span() >= SKY_ISLAND_MIN_SPAN);
            assert!(island.height > 0);
            assert!(island.reachable());
            assert!(!island.forge_ruin.is_empty());
            assert!(!island.ores.is_empty());
            assert!(!island.fire_mobs.is_empty());
        }
        for cave in CAVE_BIOMES {
            assert!(cave.reachable());
            assert!(!cave.block_ids.is_empty());
            assert!(!cave.light_blocks.is_empty());
            assert!(!cave.mob_ids.is_empty());
            assert!(!cave.ores.is_empty());
            assert!(!cave.loot.is_empty());
        }
    }

    #[test]
    fn no_portal_spawns_at_a_random_point() {
        assert!(!random_portal_spawn_allowed());
        assert!(random_portal_spawn_points().is_empty());
        for portal in REALM_PORTALS {
            assert_ne!(portal.frame_pos, [0, 0]);
        }
        let site = built_portal_frame_hook("ashen_gate", [132, 120]).expect("built frame hook");
        assert_eq!(site.frame_pos, [132, 120]);
        assert!(built_portal_frame_hook("ashen_gate", [0, 0]).is_none());
    }
}
