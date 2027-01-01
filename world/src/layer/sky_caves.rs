//! World generation for sky islands, island chains and lighthouses, themed
//! caves, mines, underground lakes with waterfalls, and dungeon shafts.
//!
//! The layer reads its content rows from [`common::sky_caves`] and places them
//! on the shared chunk canvas. Every block comes from the sky/cave block kinds
//! and every mob comes from the sky/cave mob rows.

use common::{
    calendar::Calendar,
    comp::Content,
    generation::{EntityInfo, EntitySpawn},
    lottery::LootSpec,
    resources::TimeOfDay,
    sky_caves::{
        CAVE_THEMES, CaveThemeDef, ISLAND_CHAINS, IslandChainDef, MINES, MineDef, SKY_ISLANDS,
        SKY_MOBS, SkyIslandDef, SkyMobDef, UNDERGROUND_LAKES, UndergroundLakeDef, themed_block,
    },
    terrain::{Block, BlockKind, SpriteKind},
};
use rand::Rng;
use vek::{Rgb, Vec2, Vec3};

use crate::{Canvas, column::ColumnSample};

const MOB_ROAM: f32 = 22.0;
const MOB_AGGRO: f32 = 14.0;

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

fn water_block() -> Block { Block::new(BlockKind::Water, rgb([58, 112, 152])) }

fn wood_block() -> Block { Block::new(BlockKind::Wood, rgb([112, 78, 42])) }

fn spawn_sky_mob(
    canvas: &mut Canvas,
    mob: &SkyMobDef,
    pos: Vec3<f32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let mut entity = EntityInfo::at(pos).with_asset_expect(mob.entity_config, rng, time);
    entity.name = Some(Content::Plain(mob.name.to_owned()));
    if !mob.drops.is_empty() {
        entity.loot = LootSpec::All(
            mob.drops
                .iter()
                .map(|(item, _, _)| LootSpec::Item((*item).to_owned()))
                .collect(),
        );
    }
    entity.idle_wander_factor = (MOB_ROAM / 80.0).clamp(0.15, 3.0);
    entity.aggro_range_multiplier = (MOB_AGGRO / 16.0).clamp(0.25, 4.0);
    entity.scale = mob.scale;
    entity.overworld_art = Some(mob.id.to_owned());
    canvas.spawn(EntitySpawn::Entity(Box::new(entity)));
}

// ---------------------------------------------------------------------------
// Sky islands
// ---------------------------------------------------------------------------

fn build_sky_island(
    canvas: &mut Canvas,
    island: &SkyIslandDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let center = Vec2::new(island.center[0], island.center[1]);
    let waystone = Vec2::new(island.waystone_pos[0], island.waystone_pos[1]);
    if !overlaps_chunk(center, island.radius + 8, chunk_wpos2d, chunk_size)
        && !overlaps_chunk(waystone, 6, chunk_wpos2d, chunk_size)
    {
        return;
    }

    let top_z = island.altitude;
    let soil = themed_block(BlockKind::SkyStone, island.biome.soil_color());
    let accent = themed_block(BlockKind::SkyStone, island.biome.accent_color());
    let dark = themed_block(BlockKind::SkyStone, [54, 58, 74]);
    let ore = themed_block(island.rare_ore, [212, 178, 96]);
    let glow = themed_block(BlockKind::GlowingCrystal, [196, 232, 255]);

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
            let edge = ((island.radius as f32 - dist) / 8.0).clamp(1.0, 8.0) as i32;
            let thickness = 5 + edge + (hash % 3) as i32;
            let solid_top = top_z - if dist < island.radius as f32 * 0.75 { 0 } else { 1 };
            for z in solid_top - thickness..solid_top {
                let block = if z == solid_top - 1 {
                    if hash % 29 == 0 {
                        accent
                    } else {
                        soil
                    }
                } else if z > solid_top - 4 {
                    soil
                } else {
                    dark
                };
                canvas.set(Vec3::new(wpos.x, wpos.y, z), block);
            }
            for z in solid_top..solid_top + 8 {
                canvas.set(Vec3::new(wpos.x, wpos.y, z), Block::empty());
            }
        }
    }

    // Rare ore pockets in the island rock and a surface vein.
    let mut ore_spots = [[0i32; 2]; 5];
    ore_spots[0] = [center.x + island.radius / 3, center.y];
    for (index, spot) in ore_spots.iter_mut().enumerate().skip(1) {
        let seed = hash_u32(id_seed(island.id) ^ (index as u32).wrapping_mul(0x9e37_79b9));
        let angle = (seed & 0xffff) as f32 / 65_536.0 * std::f32::consts::TAU;
        let ring = ((seed >> 16) & 0xffff) as f32 / 65_536.0 * (island.radius as f32 * 0.68);
        *spot = [
            center.x + (angle.cos() * ring).round() as i32,
            center.y + (angle.sin() * ring).round() as i32,
        ];
    }
    for (index, spot) in ore_spots.iter().enumerate() {
        let p = Vec2::new(spot[0], spot[1]);
        if !overlaps_chunk(p, 2, chunk_wpos2d, chunk_size) {
            continue;
        }
        for dz in 0..=(index as i32 % 3) {
            canvas.set(Vec3::new(p.x, p.y, top_z - 2 - dz), ore);
        }
        canvas.set(Vec3::new(p.x, p.y, top_z - 1), soil);
        canvas.set(Vec3::new(p.x, p.y, top_z), Block::empty());
    }

    // Small ruin on the island top.
    let ruin = Vec2::new(center.x + island.radius / 2, center.y);
    if overlaps_chunk(ruin, 4, chunk_wpos2d, chunk_size) {
        for dx in -3..=3 {
            for dy in -3..=3 {
                let p = ruin + Vec2::new(dx, dy);
                let edge = dx.abs() == 3 || dy.abs() == 3;
                canvas.set(Vec3::new(p.x, p.y, top_z - 1), accent);
                if edge && (dx + dy).rem_euclid(2) == 0 {
                    for h in 0..2 {
                        canvas.set(Vec3::new(p.x, p.y, top_z + h), soil);
                    }
                }
            }
        }
        canvas.set(Vec3::new(ruin.x, ruin.y, top_z), glow);
        canvas.set(
            Vec3::new(ruin.x + 1, ruin.y, top_z),
            Block::air(SpriteKind::DungeonChest0),
        );
    }

    // Waystone pad on the ground below the island.
    let ground = canvas
        .col_or_gen(waystone)
        .map(|col| ground_z(&col))
        .unwrap_or(top_z - 300);
    if overlaps_chunk(waystone, 4, chunk_wpos2d, chunk_size) {
        for dx in -1..=1 {
            for dy in -1..=1 {
                let p = waystone + Vec2::new(dx, dy);
                canvas.set(Vec3::new(p.x, p.y, ground - 1), soil);
                canvas.set(Vec3::new(p.x, p.y, ground), Block::empty());
                canvas.set(Vec3::new(p.x, p.y, ground + 1), Block::empty());
            }
        }
        for h in 0..3 {
            canvas.set(Vec3::new(waystone.x, waystone.y, ground + h), dark);
        }
        canvas.set(Vec3::new(waystone.x, waystone.y, ground + 3), glow);
    }

    // One guardian per island.
    if let Some(mob) = SKY_MOBS.iter().find(|mob| mob.id == island.guardian) {
        let guard_pos = Vec2::new(center.x - island.radius / 3, center.y - island.radius / 3);
        if in_chunk(guard_pos, chunk_wpos2d, chunk_size) {
            spawn_sky_mob(
                canvas,
                mob,
                Vec3::new(guard_pos.x as f32 + 0.5, guard_pos.y as f32 + 0.5, top_z as f32 + 0.1),
                rng,
                time,
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Island chains, lighthouse and wreck
// ---------------------------------------------------------------------------

fn build_island_chain(
    canvas: &mut Canvas,
    chain: &IslandChainDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    _rng: &mut impl Rng,
    _time: Option<&(TimeOfDay, Calendar)>,
) {
    let rock = themed_block(BlockKind::SkyStone, [126, 132, 138]);
    let sand = themed_block(BlockKind::SkyStone, [196, 182, 132]);
    let wood = wood_block();
    let lamp = themed_block(chain.lighthouse.lamp, [196, 232, 255]);

    for isle in chain.islands {
        let center = Vec2::new(isle.center[0], isle.center[1]);
        if !overlaps_chunk(center, isle.radius + 6, chunk_wpos2d, chunk_size) {
            continue;
        }
        let Some(col) = canvas.col_or_gen(center).map(|col| col.into_owned()) else {
            continue;
        };
        let surface = ground_z(&col);
        for dy in 0..chunk_size.y {
            for dx in 0..chunk_size.x {
                let wpos = chunk_wpos2d + Vec2::new(dx, dy);
                let dist = (wpos - center).map(|e| e as f32).magnitude();
                if dist > isle.radius as f32 {
                    continue;
                }
                let hash = hash_u32(
                    (wpos.x as u32).wrapping_mul(73_856_093)
                        ^ (wpos.y as u32).wrapping_mul(19_349_663)
                        ^ id_seed(isle.id),
                );
                let thickness = 4 + ((isle.radius as f32 - dist) / 4.0).clamp(1.0, 6.0) as i32;
                for z in surface + 1 - thickness..=surface + 1 {
                    let block = if z == surface + 1 && hash % 5 == 0 { sand } else { rock };
                    canvas.set(Vec3::new(wpos.x, wpos.y, z), block);
                }
                for z in surface + 2..surface + 4 {
                    canvas.set(Vec3::new(wpos.x, wpos.y, z), Block::empty());
                }
            }
        }
        // Small glow lantern on anchoring isles.
        if isle.kind == common::sky_caves::ChainIsleKind::Anchorage
            && in_chunk(center, chunk_wpos2d, chunk_size)
        {
            for h in 0..3 {
                canvas.set(Vec3::new(center.x, center.y, surface + 1 + h), rock);
            }
            canvas.set(Vec3::new(center.x, center.y, surface + 4), lamp);
        }
    }

    // Lighthouse tower with a glowing lamp room.
    let lh = Vec2::new(chain.lighthouse.position[0], chain.lighthouse.position[1]);
    if overlaps_chunk(lh, 4, chunk_wpos2d, chunk_size) {
        if let Some(col) = canvas.col_or_gen(lh).map(|col| col.into_owned()) {
            let base = ground_z(&col).max(1) + 1;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for h in 0..chain.lighthouse.height {
                        let block = if h % 6 == 2 { sand } else { rock };
                        canvas.set(Vec3::new(lh.x + dx, lh.y + dy, base + h), block);
                    }
                }
            }
            let top = base + chain.lighthouse.height;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    if dx == 0 && dy == 0 {
                        canvas.set(Vec3::new(lh.x, lh.y, top), lamp);
                    } else {
                        canvas.set(Vec3::new(lh.x + dx, lh.y + dy, top), rock);
                    }
                    canvas.set(Vec3::new(lh.x + dx, lh.y + dy, top + 1), rock);
                }
            }
            canvas.set(Vec3::new(lh.x, lh.y, top + 1), lamp);
        }
    }

    // Wreck isle: hull ribs, mast and buried cargo.
    let wreck = &chain.wreck;
    let wreck_pos = Vec2::new(wreck.position[0], wreck.position[1]);
    if overlaps_chunk(wreck_pos, 8, chunk_wpos2d, chunk_size) {
        if let Some(col) = canvas.col_or_gen(wreck_pos).map(|col| col.into_owned()) {
            let base = ground_z(&col).max(1) + 2;
            for i in -4..=4 {
                let half = ((16 - i * i).max(0) as f32).sqrt() as i32;
                for j in -half..=half {
                    let p = wreck_pos + Vec2::new(i, j);
                    if j.abs() == half {
                        canvas.set(Vec3::new(p.x, p.y, base), wood);
                    }
                    canvas.set(Vec3::new(p.x, p.y, base + 1), Block::empty());
                    if (i + j).rem_euclid(3) == 0 && j.abs() <= half {
                        canvas.set(Vec3::new(p.x, p.y, base + 1), wood);
                    }
                }
            }
            for h in 0..6 {
                canvas.set(Vec3::new(wreck_pos.x, wreck_pos.y, base + 1 + h), wood);
            }
        }
    }
    let cargo = Vec2::new(wreck.cargo_pos[0], wreck.cargo_pos[1]);
    if overlaps_chunk(cargo, 3, chunk_wpos2d, chunk_size) {
        if let Some(col) = canvas.col_or_gen(cargo).map(|col| col.into_owned()) {
            let ground = ground_z(&col);
            let buried = ground - wreck.cargo_depth;
            canvas.set(
                Vec3::new(cargo.x, cargo.y, buried),
                Block::air(SpriteKind::DungeonChest0),
            );
            for z in buried + 1..ground {
                canvas.set(Vec3::new(cargo.x, cargo.y, z), sand);
            }
            canvas.set(Vec3::new(cargo.x, cargo.y, ground - 1), sand);
        }
    }
}

// ---------------------------------------------------------------------------
// Themed caves
// ---------------------------------------------------------------------------

fn build_cave_theme(
    canvas: &mut Canvas,
    cave: &CaveThemeDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let center = Vec2::new(cave.center[0], cave.center[1]);
    if !overlaps_chunk(center, cave.radius + 4, chunk_wpos2d, chunk_size) {
        return;
    }
    let Some(col) = canvas.col_or_gen(center).map(|col| col.into_owned()) else {
        return;
    };
    let surface = ground_z(&col).max(cave.depth + 10);
    let floor_y = surface - cave.depth;
    let ceiling_y = floor_y + 7 + cave.radius / 6;
    let wall = cave.wall();
    let floor = cave.floor();
    let accent = cave.accent();
    let light = cave.light();
    let ore = cave.ore();
    let radius = cave.radius;
    let lava_pool = cave.light_block == BlockKind::Lava;

    for dy in -radius - 2..=radius + 2 {
        for dx in -radius - 2..=radius + 2 {
            let wpos = center + Vec2::new(dx, dy);
            if !in_chunk(wpos, chunk_wpos2d, chunk_size) {
                continue;
            }
            let dist = ((dx * dx + dy * dy) as f32).sqrt();
            if dist > radius as f32 + 2.0 {
                continue;
            }
            let hash = hash_u32(
                (wpos.x as u32).wrapping_mul(73_856_093)
                    ^ (wpos.y as u32).wrapping_mul(19_349_663)
                    ^ id_seed(cave.id),
            );
            if dist > radius as f32 - 2.0 {
                // Outer rock rim.
                for z in floor_y - 1..=ceiling_y {
                    canvas.set(Vec3::new(wpos.x, wpos.y, z), wall);
                }
                continue;
            }
            let floor_block = if hash % 17 == 0 { accent } else { floor };
            for z in floor_y - 3..floor_y {
                canvas.set(Vec3::new(wpos.x, wpos.y, z), wall);
            }
            canvas.set(Vec3::new(wpos.x, wpos.y, floor_y - 1), floor_block);
            for z in ceiling_y..=ceiling_y + 2 {
                canvas.set(Vec3::new(wpos.x, wpos.y, z), wall);
            }
            for z in floor_y..ceiling_y {
                canvas.set(Vec3::new(wpos.x, wpos.y, z), Block::empty());
            }
            if lava_pool && dist < 4.0 {
                canvas.set(Vec3::new(wpos.x, wpos.y, floor_y - 1), light);
            } else if hash % 23 == 0 {
                canvas.set(Vec3::new(wpos.x, wpos.y, floor_y - 1), ore);
            } else if hash % 11 == 0 {
                canvas.set(Vec3::new(wpos.x, wpos.y, floor_y), light);
            } else if hash % 29 == 0 {
                canvas.set(Vec3::new(wpos.x, wpos.y, ceiling_y - 1), light);
            }
        }
    }

    // Guaranteed light source, ore vein and a stepped stair down from the surface.
    if in_chunk(center, chunk_wpos2d, chunk_size) {
        canvas.set(Vec3::new(center.x, center.y, floor_y - 1), floor);
        if !lava_pool {
            canvas.set(Vec3::new(center.x, center.y, floor_y), light);
        }
        let vein = Vec2::new(center.x + radius / 2, center.y);
        canvas.set(Vec3::new(vein.x, vein.y, floor_y - 1), ore);
        canvas.set(Vec3::new(vein.x + 1, vein.y, floor_y - 1), ore);
        let vein2 = Vec2::new(center.x - radius / 2, center.y);
        canvas.set(Vec3::new(vein2.x, vein2.y, floor_y - 1), ore);
    }
    // Stepped stair from the surface at the centre down to the cave floor.
    let steps = (surface - floor_y).max(0);
    for step in 0..=steps {
        let p = center + Vec2::new(step - 2, 0);
        if !in_chunk(p, chunk_wpos2d, chunk_size) {
            continue;
        }
        let z = surface - step;
        for dz in 0..=1 {
            canvas.set(Vec3::new(p.x, p.y, z + dz), Block::empty());
        }
        canvas.set(Vec3::new(p.x, p.y, z - 1), accent);
    }

    // Cave mobs.
    for (index, mob_id) in cave.mobs.iter().enumerate() {
        let Some(mob) = SKY_MOBS.iter().find(|mob| mob.id == *mob_id) else {
            continue;
        };
        let seed = hash_u32(id_seed(cave.id) ^ (index as u32).wrapping_mul(0x9e37_79b9) ^ 0xcafe);
        let angle = (seed & 0xffff) as f32 / 65_536.0 * std::f32::consts::TAU;
        let ring = 3.0 + ((seed >> 16) & 0xffff) as f32 / 65_536.0 * (radius as f32 * 0.5);
        let pos = center
            + Vec2::new(
                (angle.cos() * ring).round() as i32,
                (angle.sin() * ring).round() as i32,
            );
        if !in_chunk(pos, chunk_wpos2d, chunk_size) {
            continue;
        }
        let z = if lava_pool && (pos - center).map(|e| e as f32).magnitude() < 5.0 {
            floor_y - 2
        } else {
            floor_y
        };
        spawn_sky_mob(
            canvas,
            mob,
            Vec3::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5, (z + 1) as f32 + 0.1),
            rng,
            time,
        );
    }
}

// ---------------------------------------------------------------------------
// Mines
// ---------------------------------------------------------------------------

fn build_mine(
    canvas: &mut Canvas,
    mine: &MineDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let center = Vec2::new(mine.center[0], mine.center[1]);
    let entrance = Vec2::new(mine.entrance_pos[0], mine.entrance_pos[1]);
    if !overlaps_chunk(center, mine.radius + mine.tunnel_length + 8, chunk_wpos2d, chunk_size)
        && !overlaps_chunk(entrance, 8, chunk_wpos2d, chunk_size)
    {
        return;
    }
    let Some(col) = canvas.col_or_gen(center).map(|col| col.into_owned()) else {
        return;
    };
    let surface = ground_z(&col).max(mine.depth + 10);
    let floor_y = surface - mine.depth;
    let rock = themed_block(BlockKind::SkyStone, [124, 126, 130]);
    let timber = wood_block();
    let rail = Block::new(BlockKind::MineRail, rgb([138, 140, 148]));
    let cart = Block::new(BlockKind::Minecart, rgb([152, 112, 70]));
    let glow = themed_block(BlockKind::GlowingCrystal, [196, 232, 255]);
    let collapsed = mine.collapsed_at[0];

    // Main tunnel along x.
    let half = mine.tunnel_length;
    for dx in -half..=half {
        for dy in -1..=1 {
            let p = center + Vec2::new(dx, dy);
            if !in_chunk(p, chunk_wpos2d, chunk_size) {
                continue;
            }
            for z in floor_y - 2..floor_y {
                canvas.set(Vec3::new(p.x, p.y, z), rock);
            }
            canvas.set(Vec3::new(p.x, p.y, floor_y - 1), rock);
            for z in floor_y..floor_y + 3 {
                canvas.set(Vec3::new(p.x, p.y, z), Block::empty());
            }
            for z in floor_y + 3..=floor_y + 4 {
                canvas.set(Vec3::new(p.x, p.y, z), rock);
            }
        }
        // Timber support every four blocks.
        if dx.rem_euclid(4) == 0 && dx != collapsed && dx != collapsed + 1 {
            for dy in [-1i32, 1] {
                let p = center + Vec2::new(dx, dy);
                if !in_chunk(p, chunk_wpos2d, chunk_size) {
                    continue;
                }
                for z in floor_y..=floor_y + 3 {
                    canvas.set(Vec3::new(p.x, p.y, z), timber);
                }
            }
            for dy in -1..=1 {
                let p = center + Vec2::new(dx, dy);
                if in_chunk(p, chunk_wpos2d, chunk_size) {
                    canvas.set(Vec3::new(p.x, p.y, floor_y + 3), timber);
                }
            }
        }
        // Rail along the tunnel floor.
        let p = center + Vec2::new(dx, 0);
        if in_chunk(p, chunk_wpos2d, chunk_size) && dx.abs() < half {
            canvas.set(Vec3::new(p.x, p.y, floor_y), rail);
        }
    }
    // Rails and a cart on the track.
    let cart_pos = center + Vec2::new(3, 0);
    if in_chunk(cart_pos, chunk_wpos2d, chunk_size) {
        canvas.set(Vec3::new(cart_pos.x, cart_pos.y, floor_y), cart);
    }
    // Hanging lamps in the tunnel.
    for dx in [-half / 2, 0, half / 2] {
        let p = center + Vec2::new(dx, 0);
        if in_chunk(p, chunk_wpos2d, chunk_size) {
            canvas.set(Vec3::new(p.x, p.y, floor_y + 2), glow);
        }
    }
    // Collapsed tunnel plug.
    for dx in collapsed..=collapsed + 1 {
        for dy in -1..=1 {
            let p = center + Vec2::new(dx, dy);
            if !in_chunk(p, chunk_wpos2d, chunk_size) {
                continue;
            }
            for z in floor_y..=floor_y + 3 {
                canvas.set(Vec3::new(p.x, p.y, z), rock);
            }
        }
    }
    // Stepped entrance from the surface to the tunnel start.
    let tunnel_start = center.x - half;
    let steps = (surface - floor_y).max(0);
    let start_x = tunnel_start - steps;
    for step in 0..=steps {
        let p = Vec2::new(start_x + step, center.y);
        if !in_chunk(p, chunk_wpos2d, chunk_size) {
            continue;
        }
        let z = surface - step;
        for dz in 0..2 {
            canvas.set(Vec3::new(p.x, p.y, z + dz), Block::empty());
        }
        canvas.set(Vec3::new(p.x, p.y, z - 1), rock);
    }

    // Active mine crew.
    for (index, mob_id) in mine.miners.iter().enumerate() {
        let Some(mob) = SKY_MOBS.iter().find(|mob| mob.id == *mob_id) else {
            continue;
        };
        let pos = center + Vec2::new(-half / 2 + index as i32 * 5 + 1, 0);
        if !in_chunk(pos, chunk_wpos2d, chunk_size) {
            continue;
        }
        spawn_sky_mob(
            canvas,
            mob,
            Vec3::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5, floor_y as f32 + 0.1),
            rng,
            time,
        );
    }
    // Foreman on the surface near the entrance.
    if let Some(foreman) = mine.foreman {
        let fpos = Vec2::new(foreman.position[0], foreman.position[1]);
        if in_chunk(fpos, chunk_wpos2d, chunk_size) {
            if let Some(fcol) = canvas.col_or_gen(fpos).map(|c| c.into_owned()) {
                let fz = ground_z(&fcol);
                if let Some(mob) = SKY_MOBS.iter().find(|mob| mob.id == foreman.npc_id) {
                    spawn_sky_mob(
                        canvas,
                        mob,
                        Vec3::new(fpos.x as f32 + 0.5, fpos.y as f32 + 0.5, fz as f32 + 0.1),
                        rng,
                        time,
                    );
                }
            }
        }
    }
    let _ = mine.radius;
}

// ---------------------------------------------------------------------------
// Underground lakes, waterfalls and dungeon shafts
// ---------------------------------------------------------------------------

fn build_underground_lake(
    canvas: &mut Canvas,
    lake: &UndergroundLakeDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    let center = Vec2::new(lake.center[0], lake.center[1]);
    let shaft = Vec2::new(lake.shaft.surface_pos[0], lake.shaft.surface_pos[1]);
    let waterfall = Vec2::new(lake.waterfall_xy[0], lake.waterfall_xy[1]);
    if !overlaps_chunk(center, lake.radius + 20, chunk_wpos2d, chunk_size)
        && !overlaps_chunk(shaft, 6, chunk_wpos2d, chunk_size)
        && !overlaps_chunk(waterfall, 20, chunk_wpos2d, chunk_size)
    {
        return;
    }
    let Some(col) = canvas.col_or_gen(center).map(|col| col.into_owned()) else {
        return;
    };
    let surface = ground_z(&col).max(lake.water_depth + 10);
    let water_y = surface - lake.water_depth;
    let pool_floor = water_y - 3;
    let rock = themed_block(BlockKind::SkyStone, [104, 112, 126]);
    let glow = themed_block(BlockKind::GlowingCrystal, [196, 232, 255]);
    let water = water_block();
    let radius = lake.pool_radius();

    // Underground lake cavern.
    for dy in -radius - 2..=radius + 2 {
        for dx in -radius - 2..=radius + 2 {
            let wpos = center + Vec2::new(dx, dy);
            if !in_chunk(wpos, chunk_wpos2d, chunk_size) {
                continue;
            }
            let dist = ((dx * dx + dy * dy) as f32).sqrt();
            if dist > radius as f32 + 2.0 {
                continue;
            }
            if dist > radius as f32 - 2.0 {
                for z in pool_floor - 1..=water_y + 8 {
                    canvas.set(Vec3::new(wpos.x, wpos.y, z), rock);
                }
                continue;
            }
            for z in pool_floor - 3..pool_floor {
                canvas.set(Vec3::new(wpos.x, wpos.y, z), rock);
            }
            canvas.set(Vec3::new(wpos.x, wpos.y, pool_floor - 1), rock);
            for z in pool_floor..water_y {
                canvas.set(Vec3::new(wpos.x, wpos.y, z), water);
            }
            for z in water_y..water_y + 8 {
                canvas.set(Vec3::new(wpos.x, wpos.y, z), Block::empty());
            }
            for z in water_y + 8..=water_y + 10 {
                canvas.set(Vec3::new(wpos.x, wpos.y, z), rock);
            }
        }
    }
    // A few glowing crystals around the lake roof.
    for (dx, dy) in [(-radius / 2, 0), (radius / 2, 0), (0, radius / 2), (0, -radius / 2)] {
        let p = center + Vec2::new(dx, dy);
        if in_chunk(p, chunk_wpos2d, chunk_size) {
            canvas.set(Vec3::new(p.x, p.y, water_y + 7), glow);
        }
    }

    // Waterfall: a surface river pool above the lake feeds a water column that
    // drops into the underground lake. The search picks the first column near
    // the waterfall xy that already holds surface water; otherwise a spring
    // pool is placed there.
    if overlaps_chunk(waterfall, 18, chunk_wpos2d, chunk_size) {
        // Pick the highest column near the waterfall spot so the fall is long,
        // and prefer a column that already carries river water (the spring
        // pool then merges with the river). Column samples are deterministic
        // for every chunk, so all chunks pick the same source.
        let mut source = waterfall;
        let mut best_score = i32::MIN;
        for dy in -14..=14 {
            for dx in -14..=14 {
                let p = waterfall + Vec2::new(dx, dy);
                if (p - center).magnitude_squared() > (radius + 14) * (radius + 14) {
                    continue;
                }
                let Some(pcol) = canvas.col_or_gen(p).map(|c| c.into_owned()) else {
                    continue;
                };
                let ps = ground_z(&pcol);
                let river_bonus = if pcol.water_level > pcol.alt { 8 } else { 0 };
                let score = ps + river_bonus;
                if score > best_score {
                    best_score = score;
                    source = p;
                }
            }
        }
        let Some(scol) = canvas.col_or_gen(source).map(|c| c.into_owned()) else {
            return;
        };
        let s_surface = ground_z(&scol).max(lake.water_depth + 10);
        // Surface spring pool (merges with an existing river when present).
        for dy in -2..=2 {
            for dx in -2..=2 {
                let p = source + Vec2::new(dx, dy);
                if !in_chunk(p, chunk_wpos2d, chunk_size) {
                    continue;
                }
                let dist = ((dx * dx + dy * dy) as f32).sqrt();
                for z in s_surface + 1..s_surface + 5 {
                    canvas.set(Vec3::new(p.x, p.y, z), Block::empty());
                }
                if dist <= 2.0 {
                    canvas.set(Vec3::new(p.x, p.y, s_surface - 1), water);
                } else {
                    canvas.set(Vec3::new(p.x, p.y, s_surface - 1), rock);
                }
            }
        }
        // Continuous water column from the surface pool down into the lake.
        for z in water_y..=s_surface - 1 {
            canvas.set(Vec3::new(source.x, source.y, z), water);
        }
        for z in water_y..=s_surface - 1 {
            for (dx, dy) in [(-1i32, 0), (1, 0), (0, -1), (0, 1)] {
                let p = source + Vec2::new(dx, dy);
                if !in_chunk(p, chunk_wpos2d, chunk_size) {
                    continue;
                }
                let cur = canvas.get(Vec3::new(p.x, p.y, z));
                if cur.is_filled() && cur.kind() != BlockKind::Water {
                    canvas.set(Vec3::new(p.x, p.y, z), rock);
                }
            }
        }
    }

    // Dungeon shaft: an open 3x3 shaft from the surface down to a dungeon door,
    // visible from the surface by its glowing rim.
    if overlaps_chunk(shaft, 6, chunk_wpos2d, chunk_size) {
        if let Some(scol) = canvas.col_or_gen(shaft).map(|c| c.into_owned()) {
            let s_surface = ground_z(&scol).max(lake.shaft.depth + 10);
            let bottom = s_surface - lake.shaft.depth;
            let r = lake.shaft.shaft_radius;
            for dy in -(r + 1)..=(r + 1) {
                for dx in -(r + 1)..=(r + 1) {
                    let p = shaft + Vec2::new(dx, dy);
                    if !in_chunk(p, chunk_wpos2d, chunk_size) {
                        continue;
                    }
                    let edge = dx.abs() == r + 1 || dy.abs() == r + 1;
                    if edge {
                        for z in bottom..=s_surface + 1 {
                            canvas.set(Vec3::new(p.x, p.y, z), rock);
                        }
                        if (dx + dy).rem_euclid(2) == 0 {
                            canvas.set(Vec3::new(p.x, p.y, s_surface + 1), glow);
                        }
                    } else {
                        for z in bottom..=s_surface + 2 {
                            canvas.set(Vec3::new(p.x, p.y, z), Block::empty());
                        }
                        canvas.set(Vec3::new(p.x, p.y, bottom - 1), rock);
                    }
                }
            }
            // Dungeon entrance at the shaft bottom.
            canvas.set(Vec3::new(shaft.x, shaft.y, bottom - 1), rock);
            canvas.set(
                Vec3::new(shaft.x, shaft.y, bottom),
                Block::air(SpriteKind::DungeonChest0),
            );
            canvas.set(Vec3::new(shaft.x + r, shaft.y, bottom), glow);
        }
    }
}

/// Apply the sky and cave layer to one chunk canvas.
pub fn apply_sky_caves_to(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let chunk_center = chunk_wpos2d + chunk_size / 2;
    if common::realm_hearthwake::world::hearthwake_contains(chunk_center) {
        return;
    }
    for island in &SKY_ISLANDS {
        build_sky_island(canvas, island, chunk_wpos2d, chunk_size, rng, time);
    }
    for chain in &ISLAND_CHAINS {
        build_island_chain(canvas, chain, chunk_wpos2d, chunk_size, rng, time);
    }
    for cave in &CAVE_THEMES {
        build_cave_theme(canvas, cave, chunk_wpos2d, chunk_size, rng, time);
    }
    for mine in &MINES {
        build_mine(canvas, mine, chunk_wpos2d, chunk_size, rng, time);
    }
    for lake in &UNDERGROUND_LAKES {
        build_underground_lake(canvas, lake, chunk_wpos2d, chunk_size);
    }
}
