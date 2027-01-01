//! World generation for Hearthwake Reach (realm 1).
//!
//! Builds the ten land biomes, the four sky islands above Ashen Ridge, the five
//! cave biomes below the realm, and its own village, town and capital. Every
//! terrain and structure block is a Hearthwake realm block. Realm gates are
//! never spawned at random points; [`apply_built_portal_frame_hook`] is the
//! only gate builder.

pub use common::realm_hearthwake::world::HEARTHWAKE_REALM_ID;

use common::{
    bosses::{BOSSES, REALM_PORTALS, realm_mob_drops, realm_mob_name_content},
    calendar::Calendar,
    comp::misc::PortalData,
    generation::{EntityInfo, EntitySpawn, SpecialEntity},
    lottery::LootSpec,
    realm_blocks,
    realm_hearthwake::{
        world::{
            BuiltPortalFrameSite, CAVE_BIOMES, CaveBiomeDef, HEARTHWAKE_PLACES, HearthBiomeDef,
            HearthPlaceDef, HearthPlaceKind, HearthTerrainLayer, LAND_BIOMES, SKY_ISLANDS,
            SkyIslandDef, biome_mob_set, hearthwake_contains, hearthwake_named_block,
            hearthwake_shape_height, hearthwake_terrain_block, realm,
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

fn nearest_land_biome(wpos: Vec2<i32>) -> &'static HearthBiomeDef {
    LAND_BIOMES
        .iter()
        .min_by_key(|biome| {
            let center = Vec2::new(biome.center[0], biome.center[1]);
            (wpos - center).magnitude_squared() - biome.radius * biome.radius
        })
        .expect("Hearthwake land biomes")
}

fn paint_land_biome_columns(canvas: &mut Canvas, chunk_wpos2d: Vec2<i32>, chunk_size: Vec2<i32>) {
    for dy in 0..chunk_size.y {
        for dx in 0..chunk_size.x {
            let wpos = chunk_wpos2d + Vec2::new(dx, dy);
            if !hearthwake_contains(wpos) {
                continue;
            }
            let biome = nearest_land_biome(wpos);
            let center = Vec2::new(biome.center[0], biome.center[1]);
            let top_block = hearthwake_terrain_block(biome, HearthTerrainLayer::Top);
            let stone_block = hearthwake_terrain_block(biome, HearthTerrainLayer::Stone);
            let accent_block = hearthwake_terrain_block(biome, HearthTerrainLayer::Accent);
            let glow_block = hearthwake_terrain_block(biome, HearthTerrainLayer::Glow);
            let under_block = hearthwake_terrain_block(biome, HearthTerrainLayer::Under);
            let Some(col) = canvas.col_or_gen(wpos).map(|col| col.into_owned()) else {
                continue;
            };
            let base = ground_z(&col);
            let (h, water) = if (wpos - center).magnitude_squared() <= biome.radius * biome.radius {
                hearthwake_shape_height(biome, wpos)
            } else {
                (0, false)
            };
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
                    }
                    common::realm_hearthwake::world::HearthTerrainShape::ClayLimestoneHills
                    | common::realm_hearthwake::world::HearthTerrainShape::VolcanicRidge
                    | common::realm_hearthwake::world::HearthTerrainShape::SeaCliffs => {
                        Some(accent_block)
                    }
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
    entity.overworld_art = Some(mob.id.to_owned());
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
                let (h, water) = hearthwake_shape_height(&biome, pos2);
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
    let ridge_block = hearthwake_named_block("hw_basalt_block_raw");
    let top_block = hearthwake_named_block("hw_clay_block_raw");
    let accent_block = hearthwake_named_block("hw_basalt_tile_glowing");
    let dark_block = hearthwake_named_block("hw_basalt_block_carved");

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
                        accent_block
                    } else {
                        top_block
                    }
                } else if z > solid_top - 5 {
                    ridge_block
                } else {
                    dark_block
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
    let forge_wall = hearthwake_named_block("hw_brick_block_raw");
    let forge_floor = hearthwake_named_block("hw_coast_stone_tile_smooth");
    let forge_glow = hearthwake_named_block("hw_copper_block_glowing");
    for dx in -6..=6 {
        for dy in -6..=6 {
            let wpos = forge + Vec2::new(dx, dy);
            let edge = dx.abs() == 6 || dy.abs() == 6;
            let corner = dx.abs() == 6 && dy.abs() == 6;
            set_in_chunk(
                canvas,
                Vec3::new(wpos.x, wpos.y, top_z - 1),
                forge_floor,
                chunk_wpos2d,
                chunk_size,
            );
            if edge && !corner {
                for h in 0..3 {
                    set_in_chunk(
                        canvas,
                        Vec3::new(wpos.x, wpos.y, top_z + h),
                        forge_wall,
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
                forge_glow,
                chunk_wpos2d,
                chunk_size,
            );
        }
    }
    set_in_chunk(
        canvas,
        Vec3::new(forge.x, forge.y, top_z + 1),
        forge_glow,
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
        let pillar = hearthwake_named_block("hw_coast_stone_pillar_raw");
        let step = hearthwake_named_block("hw_coast_stone_stairs_smooth");
        let ascent = (top_z - ground).max(0);
        for h in 0..=ascent {
            let z = ground + h;
            for px in 0..=2 {
                let pos = Vec3::new(way_up.x, way_up.y, z + px);
                set_in_chunk(
                    canvas,
                    pos,
                    pillar,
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
                step,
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
                        step,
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
    let cave_blocks: Vec<Block> = cave
        .block_ids
        .iter()
        .map(|id| hearthwake_named_block(id))
        .collect();
    let light_blocks: Vec<Block> = cave
        .light_blocks
        .iter()
        .map(|id| hearthwake_named_block(id))
        .collect();
    let floor_block = cave_blocks
        .first()
        .copied()
        .unwrap_or_else(|| hearthwake_named_block("hw_soil_block_raw"));
    let wall_block = cave_blocks.get(1).copied().unwrap_or(floor_block);
    let accent_block = cave_blocks.get(2).copied().unwrap_or(floor_block);
    let glow_block = light_blocks.first().copied().unwrap_or(floor_block);
    let light_block = light_blocks.first().copied().unwrap_or(glow_block);
    let realm_light = light_blocks.first().copied();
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

fn is_hearthwake_realm_block(block: Block) -> bool {
    matches!(block.kind(), BlockKind::RealmBlock | BlockKind::GlowingRealmBlock)
        && realm_blocks::mining_rule_for_block(block)
            .and_then(|rule| rule.drop)
            .is_some_and(|drop| drop.starts_with("common.items.realm_blocks.hearthwake_reach."))
}

struct PlaceBuilder<'a, 'b> {
    canvas: &'a mut Canvas<'b>,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    center: Vec2<i32>,
    base_z: i32,
    kind: HearthPlaceKind,
}

impl<'a, 'b> PlaceBuilder<'a, 'b> {
    fn set_id(&mut self, x: i32, y: i32, z: i32, id: &str) {
        let pos = Vec3::new(self.center.x + x, self.center.y + y, z);
        if in_chunk(pos.xy(), self.chunk_wpos2d, self.chunk_size) {
            self.canvas.set(pos, hearthwake_named_block(id));
        }
    }

    fn set_block(&mut self, pos: Vec3<i32>, block: Block) {
        if in_chunk(pos.xy(), self.chunk_wpos2d, self.chunk_size) {
            self.canvas.set(pos, block);
        }
    }

    fn clear(&mut self, x: i32, y: i32, z: i32) {
        self.set_block(
            Vec3::new(self.center.x + x, self.center.y + y, z),
            Block::empty(),
        );
    }

    fn clear_pad(&mut self, radius: i32) {
        for y in -radius..=radius {
            for x in -radius..=radius {
                for z in (self.base_z - 6)..=(self.base_z - 2) {
                    self.set_id(x, y, z, "hw_coast_stone_block_raw");
                }
                self.set_id(x, y, self.base_z - 1, "hw_coast_stone_tile_weathered");
                for z in self.base_z..=(self.base_z + 26) {
                    self.clear(x, y, z);
                }
            }
        }
    }

    fn floor_rect(&mut self, x0: i32, x1: i32, y0: i32, y1: i32, id: &str) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set_id(x, y, self.base_z - 1, id);
            }
        }
    }


    fn lamp(&mut self, x: i32, y: i32) {
        for z in 0..=2 {
            self.set_id(x, y, self.base_z + z, "hw_coast_stone_pillar_raw");
        }
        self.set_id(x, y, self.base_z + 3, "hw_copper_lantern_glowing");
    }

    fn house(
        &mut self,
        cx: i32,
        cy: i32,
        w: i32,
        d: i32,
        wall: &str,
        roof: &str,
        floor: &str,
    ) {
        let x0 = cx - w / 2;
        let x1 = cx + w / 2;
        let y0 = cy - d / 2;
        let y1 = cy + d / 2;
        self.floor_rect(x0, x1, y0, y1, floor);
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in self.base_z..=(self.base_z + 22) {
                    self.clear(x, y, z);
                }
                let edge = x == x0 || x == x1 || y == y0 || y == y1;
                if edge {
                    for h in 0..4 {
                        let door = x == cx && y == y1 && h < 2;
                        if !door {
                            self.set_id(x, y, self.base_z + h, wall);
                        }
                    }
                }
                self.set_id(x, y, self.base_z + 4, roof);
                if y == cy || (x == x0 && x == x1) {
                    self.set_id(x, y, self.base_z + 5, roof);
                }
            }
        }
        self.set_id(cx, cy, self.base_z + 3, "hw_copper_lantern_glowing");
        // Interior: corner brazier, table with a jar, stools, crate and rug.
        if x1 - x0 >= 4 && y1 - y0 >= 3 {
            self.set_id(x0 + 1, y0 + 1, self.base_z, "hw_decor_copper_brazier");
            self.set_id(x0 + 1, y0 + 1, self.base_z + 1, "hw_copper_block_glowing");
            self.set_id(cx + 1, cy, self.base_z, "hw_oak_block_raw");
            self.set_id(cx + 1, cy, self.base_z + 1, "hw_decor_salt_glass_jar");
            self.set_id(cx + 1, cy - 1, self.base_z, "hw_oak_fence_raw");
            self.set_id(x0 + 1, y1 - 1, self.base_z, "hw_oak_block_raw");
            self.set_id(x0 + 1, y1 - 1, self.base_z + 1, "hw_decor_clay_planter");
            self.floor_rect(cx - 1, cx + 1, cy - 1, cy + 1, "hw_decor_hearth_floor_tile");
        } else {
            self.set_id(x0 + 1, y0 + 1, self.base_z, "hw_oak_beam_raw");
        }
    }

    fn farm_plot(&mut self, cx: i32, cy: i32, w: i32, d: i32) {
        let x0 = cx - w / 2;
        let x1 = cx + w / 2;
        let y0 = cy - d / 2;
        let y1 = cy + d / 2;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let edge = x == x0 || x == x1 || y == y0 || y == y1;
                self.set_id(x, y, self.base_z - 1, "hw_soil_block_carved");
                if edge {
                    let gate = x == cx && y == y1;
                    if !gate {
                        self.set_id(x, y, self.base_z, "hw_oak_fence_raw");
                    }
                }
            }
        }
        self.set_id(cx, cy, self.base_z, "hw_oak_beam_raw");
        self.set_id(cx, cy, self.base_z + 1, "hw_thatch_roof_raw");
        self.set_id(cx, cy, self.base_z + 2, "hw_copper_lantern_glowing");
    }

    fn well(&mut self, cx: i32, cy: i32) {
        for y in -2..=2_i32 {
            for x in -2..=2_i32 {
                if x.abs() == 2 || y.abs() == 2 {
                    self.set_id(cx + x, cy + y, self.base_z, "hw_coast_stone_block_smooth");
                } else {
                    self.clear(cx + x, cy + y, self.base_z);
                    self.set_id(cx + x, cy + y, self.base_z - 1, "hw_sea_glass_block_raw");
                }
            }
        }
        for (dx, dy) in [(-2, -2), (2, -2), (-2, 2), (2, 2)] {
            self.set_id(cx + dx, cy + dy, self.base_z + 1, "hw_oak_beam_raw");
            self.set_id(cx + dx, cy + dy, self.base_z + 2, "hw_oak_beam_raw");
            self.set_id(cx + dx, cy + dy, self.base_z + 3, "hw_thatch_roof_raw");
        }
    }

    fn banner(&mut self, x: i32, y: i32, z: i32) {
        self.set_id(x, y, z, "hw_decor_hearth_banner");
    }

    fn tower(&mut self, cx: i32, cy: i32, h: i32) {
        for y in 0..=2 {
            for x in 0..=2 {
                for z in 0..h {
                    let id = if (x + y + z) % 5 == 0 {
                        "hw_coast_stone_pillar_glowing"
                    } else {
                        "hw_coast_stone_block_smooth"
                    };
                    self.set_id(cx + x, cy + y, self.base_z + z, id);
                }
            }
        }
        self.set_id(cx + 1, cy + 1, self.base_z + h, "hw_copper_lantern_glowing");
        self.set_id(cx + 1, cy + 1, self.base_z + h + 1, "hw_copper_block_glowing");
    }

    fn clear_volume(&mut self, x0: i32, x1: i32, y0: i32, y1: i32, h: i32) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in 0..=h {
                    self.clear(x, y, z);
                }
            }
        }
    }

    fn solid_box(
        &mut self,
        x0: i32,
        x1: i32,
        y0: i32,
        y1: i32,
        z0: i32,
        z1: i32,
        wall: &str,
    ) {
        for z in z0..=z1 {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    self.set_id(x, y, z, wall);
                }
            }
        }
    }

    fn wall_ring(&mut self, r: i32, h: i32) {
        let wall = "hw_coast_stone_block_smooth";
        let cap = "hw_coast_stone_block_raw";
        for x in -r..=r {
            for y in -r..=r {
                if x.abs() != r && y.abs() != r {
                    continue;
                }
                // South gate opening: the road runs through the wall here.
                if y == r && x.abs() <= 2 {
                    continue;
                }
                for z in 0..h {
                    self.set_id(x, y, self.base_z + z, wall);
                }
                if (x + y).rem_euclid(2) == 0 {
                    self.set_id(x, y, self.base_z + h, cap);
                }
            }
        }
        // Corner towers and gate towers.
        self.tower(-r - 1, -r - 1, 8);
        self.tower(r - 1, -r - 1, 8);
        self.tower(-r - 1, r - 1, 8);
        self.tower(r - 1, r - 1, 8);
        self.tower(-6, r - 1, 7);
        self.tower(4, r - 1, 7);
        // Gate arch.
        for hz in 0..h + 2 {
            self.set_id(-3, r, self.base_z + hz, wall);
            self.set_id(3, r, self.base_z + hz, wall);
        }
        for x in -3..=3 {
            self.set_id(x, r, self.base_z + h + 2, "hw_coast_stone_block_glowing");
        }
        self.set_id(0, r, self.base_z, "hw_decor_oak_gate_frame");
        self.set_id(-4, r, self.base_z + 4, "hw_decor_hearth_banner");
        self.set_id(4, r, self.base_z + 4, "hw_decor_hearth_banner");
    }

    fn great_hall(&mut self, cx: i32, cy: i32, w: i32, d: i32) {
        let x0 = cx - w / 2;
        let x1 = cx + w / 2;
        let y0 = cy - d / 2;
        let y1 = cy + d / 2;
        self.floor_rect(x0, x1, y0, y1, "hw_coast_stone_tile_polished");
        self.clear_volume(x0, x1, y0, y1, 24);
        let wall = "hw_coast_stone_block_smooth";
        let roof = "hw_brick_roof_carved";
        for z in 0..6 {
            for y in y0..=y1 {
                for x in x0..=x1 {
                    if x != x0 && x != x1 && y != y0 && y != y1 {
                        continue;
                    }
                    let door = y == y1 && x.abs() <= 2 && z < 4;
                    if door {
                        continue;
                    }
                    let window = z == 3 && (x - cx).abs() % 3 == 1 && y != y1;
                    self.set_id(
                        x,
                        y,
                        self.base_z + z,
                        if window { "hw_sea_glass_block_raw" } else { wall },
                    );
                }
            }
        }
        // Stepped roof and central ridge.
        for y in y0..=y1 {
            for x in x0..=x1 {
                let edge = (x - x0).min(x1 - x).min(y - y0).min(y1 - y);
                if edge == 0 {
                    self.set_id(x, y, self.base_z + 6, roof);
                }
                if edge >= 1 && edge <= 3 {
                    self.set_id(x, y, self.base_z + 7, roof);
                }
                if (x - cx).abs() <= 1 && y >= cy - 2 && y <= cy + 2 {
                    self.set_id(x, y, self.base_z + 8, roof);
                }
            }
        }
        // Columns, hearth, ember basin and banners inside the hall.
        for dx in [-5, 5] {
            for dy in [-2, 1] {
                for z in 0..5 {
                    self.set_id(cx + dx, cy + dy, self.base_z + z, "hw_coast_stone_pillar_raw");
                }
                self.set_id(cx + dx, cy + dy, self.base_z + 5, "hw_copper_lantern_glowing");
            }
        }
        self.set_id(cx, cy, self.base_z, "hw_decor_brick_hearth");
        self.set_id(cx, cy, self.base_z + 1, "hw_copper_block_glowing");
        self.set_id(cx, cy + 1, self.base_z, "hw_decor_hearth_ember_basin");
        for z in 1..=5 {
            self.set_id(cx - 2, cy - 1, self.base_z + z, "hw_decor_hearth_banner");
            self.set_id(cx + 2, cy - 1, self.base_z + z, "hw_decor_hearth_banner");
        }
        // Raised dais and throne at the back of the great hall, facing the
        // door, with a hearth in each side chamber.
        self.solid_box(
            cx - 2,
            cx + 2,
            cy - 4,
            cy - 3,
            self.base_z,
            self.base_z,
            "hw_basalt_block_polished",
        );
        self.set_id(cx, cy - 3, self.base_z + 1, "hw_oak_block_polished");
        self.set_id(cx - 1, cy - 3, self.base_z + 1, "hw_oak_beam_raw");
        self.set_id(cx + 1, cy - 3, self.base_z + 1, "hw_oak_beam_raw");
        for z in 2..=4 {
            self.set_id(cx, cy - 4, self.base_z + z, "hw_basalt_pillar_raw");
        }
        self.set_id(cx, cy - 4, self.base_z + 5, "hw_copper_block_glowing");
        self.set_id(cx - 1, cy - 4, self.base_z + 3, "hw_decor_hearth_banner");
        self.set_id(cx + 1, cy - 4, self.base_z + 3, "hw_decor_hearth_banner");
        for side in [-1, 1] {
            let rx = cx + side * 6;
            for y in y0 + 1..=cy - 1 {
                if y != cy - 1 {
                    self.set_id(rx, y, self.base_z + 1, "hw_oak_beam_raw");
                    self.set_id(rx, y, self.base_z + 2, "hw_oak_beam_raw");
                }
            }
            self.set_id(rx, y0 + 1, self.base_z, "hw_decor_brick_hearth");
            self.set_id(rx, y0 + 1, self.base_z + 1, "hw_copper_block_glowing");
            self.set_id(rx, cy - 2, self.base_z, "hw_oak_block_smooth");
            self.set_id(rx, cy - 3, self.base_z, "hw_oak_block_raw");
            self.set_id(rx, cy - 3, self.base_z + 1, "hw_decor_salt_glass_jar");
            self.set_id(rx - side, cy - 2, self.base_z + 1, "hw_copper_lantern_glowing");
        }
        // Front columns and doors of the great hall.
        for x in [-4, 4] {
            for z in 0..5 {
                self.set_id(x, y1, self.base_z + z, "hw_coast_stone_pillar_raw");
            }
            self.set_id(x, y1, self.base_z + 5, "hw_copper_lantern_glowing");
        }
        for x in -2..=2 {
            self.set_id(x, y1 + 1, self.base_z, "hw_coast_stone_tile_polished");
            self.set_id(x, y1 + 2, self.base_z, "hw_coast_stone_tile_polished");
        }
        self.banner(-5, y0, self.base_z + 4);
        self.banner(5, y0, self.base_z + 4);
    }

    fn market_stall(&mut self, cx: i32, cy: i32) {
        for dx in [-1, 1] {
            for dy in [-1, 1] {
                for z in 0..3 {
                    self.set_id(cx + dx, cy + dy, self.base_z + z, "hw_oak_beam_raw");
                }
            }
        }
        for dy in -2..=2 {
            for dx in -2..=2 {
                self.set_id(cx + dx, cy + dy, self.base_z + 3, "hw_thatch_roof_raw");
            }
        }
        self.set_id(cx, cy, self.base_z, "hw_oak_block_smooth");
        self.set_id(cx, cy, self.base_z + 1, "hw_clay_block_raw");
        self.set_id(cx - 1, cy, self.base_z, "hw_decor_clay_planter");
        self.set_id(cx + 1, cy, self.base_z, "hw_decor_sea_glass_counter");
        // Real stall goods: crates, jars, salt racks, rope and hanging sign.
        self.set_id(cx - 1, cy + 1, self.base_z, "hw_oak_block_raw");
        self.set_id(cx - 1, cy + 1, self.base_z + 1, "hw_decor_salt_glass_jar");
        self.set_id(cx, cy + 1, self.base_z, "hw_oak_block_raw");
        self.set_id(cx, cy + 1, self.base_z + 1, "hw_decor_salt_rack");
        self.set_id(cx + 1, cy + 1, self.base_z, "hw_oak_block_smooth");
        self.set_id(cx + 1, cy + 1, self.base_z + 1, "hw_decor_clay_planter");
        self.set_id(cx - 1, cy - 1, self.base_z, "hw_oak_block_smooth");
        self.set_id(cx - 1, cy - 1, self.base_z + 1, "hw_decor_kelp_drying_rack");
        self.set_id(cx + 1, cy - 1, self.base_z, "hw_oak_block_raw");
        self.set_id(cx + 1, cy - 1, self.base_z + 1, "hw_decor_salt_rack");
        self.set_id(cx, cy - 1, self.base_z + 2, "hw_decor_hearth_banner");
    }

    fn smithy(&mut self, cx: i32, cy: i32) {
        let x0 = cx - 3;
        let x1 = cx + 3;
        let y0 = cy - 2;
        let y1 = cy + 2;
        self.floor_rect(x0, x1, y0, y1, "hw_brick_tile_smooth");
        self.clear_volume(x0, x1, y0, y1, 18);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let edge = x == x0 || x == x1 || y == y0 || y == y1;
                if !edge {
                    continue;
                }
                for z in 0..4 {
                    let door = x == x1 && y == cy && z < 3;
                    let window = z == 2 && y == y0 && x == cx;
                    if !door {
                        self.set_id(
                            x,
                            y,
                            self.base_z + z,
                            if window { "hw_copper_block_glowing" } else { "hw_brick_block_raw" },
                        );
                    }
                }
                self.set_id(x, y, self.base_z + 4, "hw_brick_roof_carved");
            }
        }
        self.solid_box(cx - 1, cx + 1, cy - 1, cy + 1, 5, 5, "hw_brick_roof_carved");
        // Working forge: chimney, brick hearth, glowing coals, ember basin,
        // bellows and a proper anvil on an iron stand.
        self.solid_box(cx - 1, cx, y0, y0 + 1, 4, 7, "hw_brick_block_raw");
        self.set_id(cx, y0 + 1, self.base_z + 8, "hw_copper_lantern_glowing");
        self.set_id(cx - 1, cy - 1, self.base_z, "hw_decor_brick_hearth");
        self.set_id(cx - 1, cy - 1, self.base_z + 1, "hw_copper_block_glowing");
        self.set_id(cx - 1, cy - 2, self.base_z, "hw_decor_brick_hearth");
        self.set_id(cx - 1, cy - 2, self.base_z + 1, "hw_copper_block_glowing");
        self.set_id(cx, cy + 1, self.base_z, "hw_decor_hearth_ember_basin");
        self.set_id(cx + 1, cy - 1, self.base_z, "hw_dock_iron_block_smooth");
        self.set_id(cx + 1, cy - 1, self.base_z + 1, "hw_dock_iron_block_raw");
        self.set_id(cx + 1, cy - 1, self.base_z + 2, "hw_dock_iron_pillar_raw");
        // Bellows beside the forge and a quench barrel in the corner.
        self.set_id(cx, cy - 2, self.base_z, "hw_oak_block_raw");
        self.set_id(cx, cy - 2, self.base_z + 1, "hw_clay_block_raw");
        self.set_id(cx + 1, cy + 1, self.base_z, "hw_oak_block_smooth");
        self.set_id(cx + 1, cy + 1, self.base_z + 1, "hw_oak_fence_raw");
        self.set_id(cx + 1, cy + 1, self.base_z + 2, "hw_decor_hearth_ember_basin");
        self.set_id(x1 + 1, cy + 1, self.base_z, "hw_copper_lantern_glowing");
    }

    fn temple(&mut self, cx: i32, cy: i32) {
        let x0 = cx - 3;
        let x1 = cx + 3;
        let y0 = cy - 2;
        let y1 = cy + 2;
        self.floor_rect(x0, x1, y0, y1, "hw_coast_stone_tile_polished");
        self.clear_volume(x0, x1, y0, y1, 20);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let edge = x == x0 || x == x1 || y == y0 || y == y1;
                if !edge {
                    continue;
                }
                for z in 0..5 {
                    let door = y == y1 && x == cx && z < 4;
                    let glass = z >= 2 && (x - cx).abs() == 2 && y != y1;
                    if !door {
                        self.set_id(
                            x,
                            y,
                            self.base_z + z,
                            if glass { "hw_sea_glass_block_raw" } else { "hw_coast_stone_block_smooth" },
                        );
                    }
                }
            }
        }
        // Arch and spire.
        for x in x0..=x1 {
            self.set_id(x, y0, self.base_z + 6, "hw_coast_stone_block_glowing");
            self.set_id(x, y1, self.base_z + 5, "hw_copper_block_glowing");
        }
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set_id(x, y, self.base_z + 5, "hw_coast_stone_block_smooth");
            }
        }
        self.solid_box(cx - 1, cx + 1, cy - 1, cy + 1, 6, 7, "hw_coast_stone_block_smooth");
        self.solid_box(cx, cx, cy, cy, 8, 10, "hw_coast_stone_pillar_raw");
        self.set_id(cx, cy, self.base_z + 11, "hw_copper_block_glowing");
        // Altar dais, shrine, candles and wooden pews along the aisle.
        self.solid_box(
            cx - 2,
            cx + 2,
            cy - 2,
            cy - 1,
            self.base_z,
            self.base_z,
            "hw_basalt_block_polished",
        );
        self.set_id(cx, cy - 1, self.base_z, "hw_decor_fused_basalt_shrine");
        self.set_id(cx, cy - 1, self.base_z + 1, "hw_copper_block_glowing");
        for dx in [-1, 1] {
            self.set_id(cx + dx, cy - 1, self.base_z, "hw_decor_copper_brazier");
            self.set_id(cx + dx, cy - 1, self.base_z + 1, "hw_copper_block_glowing");
        }
        for py in [cy + 1, cy + 2] {
            for px in [cx - 2, cx + 2] {
                self.set_id(px, py, self.base_z, "hw_oak_fence_raw");
                self.set_id(px, py, self.base_z + 1, "hw_oak_block_smooth");
            }
        }
        self.banner(x0, y1, self.base_z + 3);
        self.banner(x1, y1, self.base_z + 3);
    }

    fn tavern(&mut self, cx: i32, cy: i32) {
        let x0 = cx - 3;
        let x1 = cx + 3;
        let y0 = cy - 2;
        let y1 = cy + 2;
        self.floor_rect(x0, x1, y0, y1, "hw_oak_block_smooth");
        self.clear_volume(x0, x1, y0, y1, 18);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let edge = x == x0 || x == x1 || y == y0 || y == y1;
                if !edge {
                    continue;
                }
                for z in 0..4 {
                    let door = y == y1 && x == cx && z < 3;
                    if !door {
                        self.set_id(
                            x,
                            y,
                            self.base_z + z,
                            if (x + y + z) % 3 == 0 {
                                "hw_brick_block_raw"
                            } else {
                                "hw_oak_block_raw"
                            },
                        );
                    }
                }
                self.set_id(x, y, self.base_z + 4, "hw_oak_roof_carved");
            }
        }
        for y in y0 + 1..=y1 - 1 {
            for x in x0 + 1..=x1 - 1 {
                self.set_id(x, y, self.base_z + 5, "hw_oak_roof_carved");
            }
        }
        // Barrels, tables with stools, bar counter, hearth and ale sign.
        for (bx, by) in [(x0 + 1, y0 + 1), (x0 + 1, y0 + 2), (x1 - 1, y1 - 1)] {
            self.set_id(bx, by, self.base_z, "hw_oak_block_smooth");
            self.set_id(bx, by, self.base_z + 1, "hw_oak_fence_raw");
            self.set_id(bx, by, self.base_z + 2, "hw_oak_block_smooth");
        }
        self.set_id(x1 - 1, y0 + 1, self.base_z, "hw_decor_brick_hearth");
        self.set_id(x1 - 1, y0 + 1, self.base_z + 1, "hw_copper_block_glowing");
        // Bar counter along the back wall with kegs and jars.
        for x in x0 + 1..=x1 - 1 {
            if x != x1 - 1 {
                self.set_id(x, y0 + 1, self.base_z, "hw_oak_block_raw");
                self.set_id(x, y0 + 1, self.base_z + 1, "hw_clay_block_raw");
            }
        }
        self.set_id(cx - 1, y0 + 1, self.base_z + 2, "hw_decor_salt_glass_jar");
        self.set_id(cx + 1, y0 + 1, self.base_z + 2, "hw_decor_clay_planter");
        // Two full tables with stools near the hearth.
        for (tx, ty) in [(cx - 1, cy + 1), (cx + 1, cy - 1)] {
            self.set_id(tx, ty, self.base_z, "hw_oak_block_raw");
            self.set_id(tx, ty, self.base_z + 1, "hw_oak_block_smooth");
            self.set_id(tx, ty, self.base_z + 2, "hw_decor_salt_glass_jar");
            for (dx, dy) in [(-1, 0), (1, 0), (0, 1), (0, -1)] {
                let sx = tx + dx;
                let sy = ty + dy;
                if sx > x0 && sx < x1 && sy > y0 && sy < y1 {
                    self.set_id(sx, sy, self.base_z, "hw_oak_fence_raw");
                }
            }
        }
        self.set_id(cx, cy, self.base_z, "hw_oak_block_raw");
        self.set_id(cx - 1, cy, self.base_z, "hw_oak_block_raw");
        self.set_id(cx + 1, cy, self.base_z, "hw_oak_block_raw");
        self.set_id(cx, y1 + 1, self.base_z + 3, "hw_decor_broken_span_lantern");
        self.banner(x0, y1, self.base_z + 3);
        self.banner(x1, y1, self.base_z + 3);
    }

    fn build(&mut self, place: &HearthPlaceDef) {
        let r = place.radius;
        self.clear_pad(r);
        match self.kind {
            HearthPlaceKind::Village => {
                self.floor_rect(-r, r, -1, 1, "hw_soil_tile_weathered");
                self.floor_rect(-1, 1, -r, r, "hw_soil_tile_weathered");
                self.house(-7, -6, 5, 4, "hw_oak_block_raw", "hw_thatch_roof_raw", "hw_oak_block_smooth");
                self.house(6, -6, 5, 4, "hw_brick_block_raw", "hw_thatch_roof_raw", "hw_clay_tile_smooth");
                self.house(-7, 6, 5, 4, "hw_clay_block_raw", "hw_thatch_roof_raw", "hw_clay_tile_smooth");
                self.house(6, 6, 5, 4, "hw_oak_block_raw", "hw_thatch_roof_raw", "hw_oak_block_smooth");
                self.farm_plot(0, -8, 7, 4);
                self.well(0, 0);
                self.smithy(0, 5);
                self.market_stall(5, 0);
                self.lamp(0, 2);
            }
            HearthPlaceKind::Town => {
                self.floor_rect(-r, r, -2, 2, "hw_soil_tile_weathered");
                self.floor_rect(-2, 2, -r, r, "hw_soil_tile_weathered");
                self.floor_rect(-7, 7, -7, 7, "hw_coast_stone_tile_smooth");
                self.house(-10, -9, 6, 5, "hw_brick_block_raw", "hw_brick_roof_raw", "hw_clay_tile_smooth");
                self.house(0, -11, 8, 5, "hw_coast_stone_block_raw", "hw_oak_roof_carved", "hw_coast_stone_tile_smooth");
                self.house(10, -9, 6, 5, "hw_oak_block_raw", "hw_thatch_roof_raw", "hw_oak_block_smooth");
                self.house(-10, 9, 6, 5, "hw_oak_block_raw", "hw_thatch_roof_raw", "hw_oak_block_smooth");
                self.house(10, 9, 6, 5, "hw_brick_block_raw", "hw_brick_roof_raw", "hw_clay_tile_smooth");
                self.house(0, 11, 8, 5, "hw_coast_stone_block_raw", "hw_oak_roof_carved", "hw_coast_stone_tile_smooth");
                self.farm_plot(-11, 0, 5, 4);
                self.well(0, 0);
                self.smithy(0, 5);
                self.market_stall(-6, 0);
                self.market_stall(6, 0);
                self.lamp(-6, -6);
                self.lamp(6, -6);
                self.lamp(-6, 6);
                self.lamp(6, 6);
            }
            HearthPlaceKind::Capital => {
                // Paved city pad and wide streets, then walls, gate and the
                // great hall, market, smithy, temple, tavern and wells.
                self.floor_rect(-r + 1, r - 1, -r + 1, r - 1, "hw_coast_stone_tile_weathered");
                self.floor_rect(-r + 2, r - 2, -2, 2, "hw_coast_stone_tile_polished");
                self.floor_rect(-2, 2, -r + 2, r - 1, "hw_coast_stone_tile_polished");
                self.floor_rect(-5, 5, -2, 4, "hw_decor_hearth_floor_tile");
                self.floor_rect(-4, 4, 3, 4, "hw_decor_sea_glass_paving");
                self.wall_ring(r - 1, 5);
                self.great_hall(0, -11, 14, 8);
                self.market_stall(-3, 2);
                self.market_stall(3, 2);
                self.smithy(-10, 5);
                // Forge district: three working smithies, an open brick yard,
                // anvil stands, braziers and tool racks with their own smiths.
                self.floor_rect(-15, -8, 8, 13, "hw_brick_tile_smooth");
                self.smithy(-12, 10);
                self.floor_rect(7, 14, 8, 14, "hw_brick_tile_smooth");
                self.smithy(10, 11);
                for (x, y) in [(-14, 12), (-8, 9), (8, 13), (14, 9)] {
                    self.set_id(x, y, self.base_z, "hw_dock_iron_block_smooth");
                    self.set_id(x, y, self.base_z + 1, "hw_dock_iron_block_raw");
                    self.set_id(x, y, self.base_z + 2, "hw_decor_hearth_ember_basin");
                }
                for (x, y) in [(-13, 8), (-9, 12), (9, 9), (13, 13)] {
                    self.set_id(x, y, self.base_z, "hw_decor_copper_brazier");
                    self.set_id(x, y, self.base_z + 1, "hw_copper_block_glowing");
                }
                self.temple(10, 5);
                self.tavern(-10, -3);
                self.house(10, -3, 6, 4, "hw_brick_block_raw", "hw_brick_roof_raw", "hw_clay_tile_smooth");
                self.well(-5, 12);
                self.well(5, 12);
                // Street lamps along the roads and gate approach.
                for (x, y) in [
                    (-4, -6), (4, -6), (-4, 6), (4, 6), (-13, 0), (13, 0), (-4, 14), (4, 14),
                ] {
                    self.lamp(x, y);
                }
                self.set_id(-3, 15, self.base_z, "hw_decor_hearth_lamp_post");
                self.set_id(3, 15, self.base_z, "hw_decor_hearth_lamp_post");
                // Hearthwake banners on the walls and market posts.
                for (x, y, z) in [
                    (-16, -6, 4), (16, -6, 4), (-16, 8, 4), (16, 8, 4),
                    (-5, 0, 3), (5, 0, 3), (-5, 4, 3), (5, 4, 3),
                ] {
                    self.banner(x, y, self.base_z + z);
                }
            }
        }
    }
}

/// Build Hearthwake's village, town and capital with realm blocks. Called after
/// overworld places and before boss landmarks. The server villager system spawns
/// the people from `common::villagers::hearthwake_place_infos` with jobs and
/// Hearthwake realm clothes when a player comes near.
pub fn apply_hearthwake_places_to(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    _rng: &mut impl Rng,
    _time: Option<&(TimeOfDay, Calendar)>,
) {
    let area = canvas.area();
    let chunk_size = Vec2::new(area.size().w as i32, area.size().h as i32);
    for place in HEARTHWAKE_PLACES {
        let center = Vec2::new(place.center[0], place.center[1]);
        if !overlaps_chunk(center, place.radius + 4, chunk_wpos2d, chunk_size) {
            continue;
        }
        let Some(col) = canvas.col_or_gen(center).map(|col| col.into_owned()) else {
            continue;
        };
        let base_z = ground_z(&col);
        let mut builder = PlaceBuilder {
            canvas,
            chunk_wpos2d,
            chunk_size,
            center,
            base_z,
            kind: place.kind,
        };
        builder.build(&place);
    }
}

fn entity_belongs_to_hearthwake(entity: &EntityInfo) -> bool {
    if entity.special_entity.is_some() {
        return true;
    }
    entity.overworld_art.as_deref().is_some_and(|art| {
        art.starts_with("hearthwake_")
            || BOSSES
                .iter()
                .any(|boss| boss.realm == common::bosses::REALM_HEARTHWAKE && boss.id == art)
    })
}

/// Convert any remaining overworld solid block inside the Hearthwake footprint
/// to the nearest land biome's realm block. This catches base terrain, trees,
/// overworld feature blocks and boss arena boards on the realm palette. Also
/// drops stray overworld creatures from the realm's entity spawn list.
fn spawn_strays_into_hearthwake(entity: &EntityInfo) -> bool {
    let wpos2d = entity.pos.xy().map(|e| e.floor() as i32);
    hearthwake_contains(wpos2d) && !entity_belongs_to_hearthwake(entity)
}

pub fn apply_hearthwake_cleanup_to(canvas: &mut Canvas, chunk_wpos2d: Vec2<i32>) {
    canvas.entity_spawns.retain_mut(|spawn| match spawn {
        EntitySpawn::Entity(entity) => !spawn_strays_into_hearthwake(entity.as_ref()),
        EntitySpawn::Group(group) => {
            group.retain(|entity| !spawn_strays_into_hearthwake(entity));
            !group.is_empty()
        }
    });
    let area = canvas.area();
    let chunk_size = Vec2::new(area.size().w as i32, area.size().h as i32);
    let min_z = canvas.chunk.get_min_z();
    let max_z = canvas.chunk.get_max_z();
    for dy in 0..chunk_size.y {
        for dx in 0..chunk_size.x {
            let wpos2d = chunk_wpos2d + Vec2::new(dx, dy);
            if !hearthwake_contains(wpos2d) {
                continue;
            }
            let biome = nearest_land_biome(wpos2d);
            let top = hearthwake_terrain_block(biome, HearthTerrainLayer::Top);
            let glow = hearthwake_terrain_block(biome, HearthTerrainLayer::Glow);
            for z in min_z..max_z {
                let pos = Vec3::new(wpos2d.x, wpos2d.y, z);
                let block = canvas.get(pos);
                if block.is_air() || block.kind() == BlockKind::Water || !block.is_solid() {
                    continue;
                }
                if is_hearthwake_realm_block(block) {
                    continue;
                }
                let replacement = if block.kind() == BlockKind::GlowingRock {
                    glow
                } else {
                    top
                };
                canvas.set(pos, replacement);
            }
        }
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
    let stone = hearthwake_named_block("hw_coast_stone_block_smooth");
    let cap = hearthwake_named_block("hw_coast_stone_block_glowing");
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
