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
        CAVE_FLOOD_RADIUS, CAVE_HAZARDS, CAVE_THEMES, CaveThemeDef, CaveThemeId, ISLAND_CHAINS,
        IslandChainDef, IslandFeatureKind, LAKE_SHORE_WIDTH, MINES, MineDef, SKY_BRIDGES,
        SKY_ISLANDS, SKY_LIFE_RULES, SKY_MOBS, SkyBiome, SkyIslandDef, SkyMobDef,
        UNDERGROUND_LAKES, UndergroundLakeDef, CavePropKind,
        bridge_deck_y, cache_plug_blocks, cache_puzzle_pillars, cave_boss_for_theme,
        cave_boss_lair_center, cave_flood_floor, cave_hazard_pos, cave_prop,
        cave_theme_is_wet, ceiling_waterfall_for_cave, feature_pos,
        island_feature, island_features, lake_depth_at, lake_is_shore, mine_gas_pockets, mine_gas_pos,
        mine_rail, rail_length, rail_pos_at, sky_island, sky_life_height, themed_block,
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

fn spawn_use_marker(
    canvas: &mut Canvas,
    asset: &str,
    art_id: &str,
    name: &str,
    pos: Vec3<f32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let mut entity = EntityInfo::at(pos).with_asset_expect(asset, rng, time);
    entity.name = Some(Content::Plain(name.to_owned()));
    entity.idle_wander_factor = 0.0;
    entity.aggro_range_multiplier = 0.0;
    entity.overworld_art = Some(art_id.to_owned());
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
    let look = common::sky_caves::island_look(island.id);
    let ground_kind = look.map(|l| l.ground_block).unwrap_or(BlockKind::SkyStone);
    let soil = themed_block(
        ground_kind,
        look.map(|l| l.ground_color).unwrap_or_else(|| island.biome.soil_color()),
    );
    let accent = themed_block(
        ground_kind,
        look.map(|l| l.accent_color).unwrap_or_else(|| island.biome.accent_color()),
    );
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

    // Small ruin on the island top. Every island has its own ruin style.
    let ruin = Vec2::new(center.x + island.radius / 2, center.y);
    let ruin_def = common::sky_caves::island_ruin(island.id);
    let style = ruin_def
        .map(|r| r.style)
        .unwrap_or(common::sky_caves::IslandRuinStyle::BellRing);
    let extent = ruin_def.map(|r| r.extent).unwrap_or(3);
    let wall_h = ruin_def.map(|r| r.wall_height).unwrap_or(2);
    if overlaps_chunk(ruin, extent + 2, chunk_wpos2d, chunk_size) {
        for dx in -extent..=extent {
            for dy in -extent..=extent {
                let p = ruin + Vec2::new(dx, dy);
                if !in_chunk(p, chunk_wpos2d, chunk_size) {
                    continue;
                }
                canvas.set(Vec3::new(p.x, p.y, top_z - 1), accent);
                canvas.set(Vec3::new(p.x, p.y, top_z), Block::empty());
            }
        }
        let mut pillar = |dx: i32, dy: i32, h: i32| {
            let p = ruin + Vec2::new(dx, dy);
            if !in_chunk(p, chunk_wpos2d, chunk_size) {
                return;
            }
            for dz in 0..h {
                canvas.set(Vec3::new(p.x, p.y, top_z + dz), soil);
            }
        };
        match style {
            common::sky_caves::IslandRuinStyle::BellRing => {
                for (dx, dy) in [(-2, -2), (2, -2), (-2, 2), (2, 2)] {
                    pillar(dx, dy, wall_h);
                }
                let p = ruin + Vec2::new(0, -extent);
                canvas.set(Vec3::new(p.x, p.y, top_z), soil);
                canvas.set(Vec3::new(p.x, p.y, top_z + 1), glow);
            }
            common::sky_caves::IslandRuinStyle::ShardCourt => {
                for dx in -extent..=extent {
                    for dy in -extent..=extent {
                        if (dx + dy).rem_euclid(2) == 0 && (dx.abs() == extent || dy.abs() == extent) {
                            pillar(dx, dy, wall_h);
                        }
                    }
                }
            }
            common::sky_caves::IslandRuinStyle::ThunderArch => {
                for dy in -extent..=extent {
                    if dy.abs() == extent {
                        pillar(0, dy, wall_h);
                    }
                }
                for dx in -extent..=extent {
                    pillar(dx, 0, 1);
                }
                pillar(0, 0, wall_h);
            }
            common::sky_caves::IslandRuinStyle::CinderAltar => {
                for (dx, dy) in [(-extent, 0), (extent, 0), (0, -extent), (0, extent)] {
                    pillar(dx, dy, wall_h);
                }
                pillar(0, 0, 1);
            }
            common::sky_caves::IslandRuinStyle::BellTower => {
                for (dx, dy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    pillar(dx, dy, wall_h);
                }
                pillar(0, 0, wall_h + 2);
            }
            common::sky_caves::IslandRuinStyle::SunRing => {
                let r = extent;
                for (dx, dy) in [(-r, 0), (r, 0), (0, -r), (0, r), (-r + 1, -r + 1), (r - 1, -r + 1), (-r + 1, r - 1), (r - 1, r - 1)] {
                    pillar(dx, dy, wall_h + 1);
                }
            }
        }
        if in_chunk(ruin, chunk_wpos2d, chunk_size) {
            canvas.set(Vec3::new(ruin.x, ruin.y, top_z), glow);
            canvas.set(
                Vec3::new(ruin.x + 1, ruin.y, top_z),
                Block::air(SpriteKind::DungeonChest0),
            );
        }
    }

    // Weather dressing: a lightning rod on storm islands and a cloud bank
    // shelf on cloud-bank islands.
    if let Some(weather) = common::sky_caves::sky_weather_for_island(island.id) {
        let rod = center + Vec2::new(6, -2);
        if matches!(weather.kind, common::sky_caves::SkyWeatherKind::LightningStorm)
            && in_chunk(rod, chunk_wpos2d, chunk_size)
        {
            for dz in 0..8 {
                canvas.set(Vec3::new(rod.x, rod.y, top_z + dz), dark);
            }
            canvas.set(Vec3::new(rod.x, rod.y, top_z + 8), glow);
        }
        if matches!(weather.kind, common::sky_caves::SkyWeatherKind::CloudBank) {
            let cloud = themed_block(BlockKind::SkyStone, [236, 240, 248]);
            for dy in 0..chunk_size.y {
                for dx in 0..chunk_size.x {
                    let wpos = chunk_wpos2d + Vec2::new(dx, dy);
                    let dist = (wpos - center).map(|e| e as f32).magnitude();
                    let r = island.radius as f32;
                    if dist < r * 0.45 || dist > r + 8.0 {
                        continue;
                    }
                    let hash = hash_u32(
                        (wpos.x as u32).wrapping_mul(73_856_093)
                            ^ (wpos.y as u32).wrapping_mul(19_349_663)
                            ^ id_seed(island.id),
                    );
                    if hash % 11 == 0 {
                        for dz in 0..2 {
                            canvas.set(Vec3::new(wpos.x, wpos.y, top_z - 6 + dz), cloud);
                        }
                    }
                }
            }
        }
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

    // Extra island content: shrine with blessing, floating ruin with loot,
    // waterfall into the void, hanging garden and a sky creature nest.
    build_island_features(canvas, island, chunk_wpos2d, chunk_size, rng, time);

    // Sky life: cloud whales, manta drifters, bird flocks and the sky predator.
    for rule in SKY_LIFE_RULES {
        let Some(mob) = SKY_MOBS.iter().find(|mob| mob.id == rule.mob_id) else {
            continue;
        };
        let count = if rule.role == common::sky_caves::SkyLifeRole::Flock {
            rule.flock_min + (hash_u32(id_seed(island.id) ^ id_seed(rule.mob_id)) % (rule.flock_max - rule.flock_min + 1))
        } else {
            rule.flock_min
        };
        let z = sky_life_height(island, &rule) as f32 + 0.1;
        for i in 0..count {
            let seed = hash_u32(id_seed(island.id) ^ id_seed(rule.mob_id) ^ i.wrapping_mul(0x9e37_79b9));
            let angle = (seed & 0xffff) as f32 / 65_536.0 * std::f32::consts::TAU;
            let ring = rule.ring_radius as f32 + ((seed >> 16) & 0xff) as f32 / 255.0 * 4.0;
            let pos = Vec2::new(
                center.x + (angle.cos() * ring).round() as i32,
                center.y + (angle.sin() * ring).round() as i32,
            );
            if !in_chunk(pos, chunk_wpos2d, chunk_size) {
                continue;
            }
            spawn_sky_mob(
                canvas,
                mob,
                Vec3::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5, z),
                rng,
                time,
            );
        }
    }

    // Each island has its own creature set and plant look.
    if let Some(look) = common::sky_caves::island_look(island.id) {
        for (i, mob_id) in look.creatures.iter().enumerate() {
            if common::sky_caves::SKY_BOSSES.iter().any(|b| b.mob_id == *mob_id) {
                continue;
            }
            if let Some(mob) = SKY_MOBS.iter().find(|mob| mob.id == *mob_id) {
                let angle = i as f32 * 2.2 + 0.7;
                let ring = island.radius as f32 * 0.45;
                let cpos = Vec2::new(
                    center.x + (angle.cos() * ring).round() as i32,
                    center.y + (angle.sin() * ring).round() as i32,
                );
                if in_chunk(cpos, chunk_wpos2d, chunk_size) {
                    spawn_sky_mob(
                        canvas,
                        mob,
                        Vec3::new(cpos.x as f32 + 0.5, cpos.y as f32 + 0.5, top_z as f32 + 0.1),
                        rng,
                        time,
                    );
                }
            }
        }
        // Plant patch on the island top.
        let plant_pos = center + Vec2::new(-island.radius / 3, island.radius / 4);
        if in_chunk(plant_pos, chunk_wpos2d, chunk_size) {
            canvas.set(
                Vec3::new(plant_pos.x, plant_pos.y, top_z),
                Block::air(SpriteKind::DungeonChest0),
            );
        }
    }

    // Deep Abyss breach landing: the invasion from below climbs to this island.
    if island.id == common::sky_caves::BREACH_INVASION.target_island {
        let bp = common::sky_caves::breach_pos();
        let bpos = Vec2::new(bp[0], bp[1]);
        let abyss = Block::new(BlockKind::AbyssStone, rgb([32, 34, 52]));
        let abyss_glow = Block::new(BlockKind::AbyssLight, rgb([120, 104, 224]));
        // Keep the island's treasure cache untouched if the breach lands near it.
        let mut keep_cache: Vec<[i32; 2]> = Vec::new();
        if let Some(cache) = island_feature(island.id, IslandFeatureKind::TreasureCache) {
            let cp = feature_pos(island, cache);
            keep_cache.push(cp);
            for plug in cache_plug_blocks(island, cache) {
                keep_cache.push([plug[0], plug[1]]);
            }
            for pillar in cache_puzzle_pillars(island, cache) {
                keep_cache.push([pillar[0], pillar[1]]);
            }
        }
        if overlaps_chunk(bpos, 5, chunk_wpos2d, chunk_size) {
            for dx in -4..=4 {
                for dy in -4..=4 {
                    let p = bpos + Vec2::new(dx, dy);
                    if !in_chunk(p, chunk_wpos2d, chunk_size) {
                        continue;
                    }
                    if keep_cache.iter().any(|k| (k[0] - p.x).abs() <= 2 && (k[1] - p.y).abs() <= 2) {
                        continue;
                    }
                    let d = ((dx * dx + dy * dy) as f32).sqrt();
                    if d > 4.0 {
                        continue;
                    }
                    canvas.set(Vec3::new(p.x, p.y, top_z - 1), abyss);
                    canvas.set(Vec3::new(p.x, p.y, top_z), Block::empty());
                    canvas.set(Vec3::new(p.x, p.y, top_z + 1), Block::empty());
                    if d > 2.6 && d < 3.6 {
                        canvas.set(Vec3::new(p.x, p.y, top_z), abyss_glow);
                    }
                }
            }
            for dz in 0..4 {
                canvas.set(Vec3::new(bpos.x, bpos.y, top_z - 1 + dz), abyss);
            }
            canvas.set(Vec3::new(bpos.x, bpos.y, top_z + 3), abyss_glow);
        }
    }

    // Round 8 sky bosses: one above Duskhollow and one at the Sunspire breach.
    for boss in common::sky_caves::SKY_BOSSES.iter().filter(|boss| boss.island == island.id) {
        let bp = common::sky_caves::sky_boss_spawn_pos(boss);
        let bpos = Vec2::new(bp[0], bp[1]);
        if in_chunk(bpos, chunk_wpos2d, chunk_size)
            && let Some(mob) = SKY_MOBS.iter().find(|mob| mob.id == boss.mob_id)
        {
            spawn_sky_mob(
                canvas,
                mob,
                Vec3::new(bpos.x as f32 + 0.5, bpos.y as f32 + 0.5, top_z as f32 + 0.6),
                rng,
                time,
            );
        }
    }

    // Airship use-key marker at the Duskhollow dock.
    if island.id == common::sky_caves::AIRSHIP_DOCK_ISLAND
        && let Some(site) = common::sky_caves::airship_dock_site()
    {
        let spos = Vec2::new(site[0], site[1]);
        if in_chunk(spos, chunk_wpos2d, chunk_size) {
            spawn_use_marker(
                canvas,
                "common.entity.sky_caves.sky_airship",
                "sky_airship",
                "Windwright Airship",
                Vec3::new(spos.x as f32 + 0.5, spos.y as f32 + 0.5, top_z as f32 + 6.0),
                rng,
                time,
            );
        }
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

fn build_island_features(
    canvas: &mut Canvas,
    island: &SkyIslandDef,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let top_z = island.altitude;
    let soil = themed_block(BlockKind::SkyStone, island.biome.soil_color());
    let accent = themed_block(BlockKind::SkyStone, island.biome.accent_color());
    let dark = themed_block(BlockKind::SkyStone, [54, 58, 74]);
    let glow = themed_block(BlockKind::GlowingCrystal, [196, 232, 255]);
    let wood = wood_block();
    let water = water_block();
    let leaves = Block::new(BlockKind::Leaves, rgb([78, 142, 70]));
    for feature in island_features(island.id) {
        let fp = feature_pos(island, feature);
        let pos = Vec2::new(fp[0], fp[1]);
        if !overlaps_chunk(pos, feature.size + 4, chunk_wpos2d, chunk_size) {
            continue;
        }
        match feature.kind {
            IslandFeatureKind::Shrine => {
                // Small stone platform with four pillars, a roof and a glowing
                // altar that offers the island blessing.
                for dx in -3..=3 {
                    for dy in -3..=3 {
                        let p = pos + Vec2::new(dx, dy);
                        canvas.set(Vec3::new(p.x, p.y, top_z - 1), accent);
                    }
                }
                for (dx, dy) in [(-2i32, -2i32), (2, -2), (-2, 2), (2, 2)] {
                    for h in 0..3 {
                        canvas.set(Vec3::new(pos.x + dx, pos.y + dy, top_z + h), soil);
                    }
                }
                for dx in -2i32..=2 {
                    for dy in -2i32..=2 {
                        if dx.abs() == 2 || dy.abs() == 2 {
                            canvas.set(Vec3::new(pos.x + dx, pos.y + dy, top_z + 3), dark);
                        }
                    }
                }
                canvas.set(Vec3::new(pos.x, pos.y, top_z), glow);
                canvas.set(Vec3::new(pos.x, pos.y, top_z + 1), Block::empty());
                canvas.set(Vec3::new(pos.x, pos.y, top_z + 2), glow);
            },
            IslandFeatureKind::FloatingRuin => {
                // A small floating rock with broken walls and a loot chest.
                let base = top_z - 5;
                for dx in -feature.size..=feature.size {
                    for dy in -feature.size..=feature.size {
                        let d = ((dx * dx + dy * dy) as f32).sqrt();
                        if d > feature.size as f32 {
                            continue;
                        }
                        let p = pos + Vec2::new(dx, dy);
                        for z in base - 2..base {
                            canvas.set(Vec3::new(p.x, p.y, z), dark);
                        }
                        canvas.set(Vec3::new(p.x, p.y, base), if d < 2.0 { accent } else { soil });
                        for z in base + 1..base + 5 {
                            canvas.set(Vec3::new(p.x, p.y, z), Block::empty());
                        }
                        if d > feature.size as f32 - 1.0 && (dx + dy).rem_euclid(2) == 0 {
                            canvas.set(Vec3::new(p.x, p.y, base + 1), wood);
                        }
                    }
                }
                canvas.set(Vec3::new(pos.x, pos.y, base + 1), Block::air(SpriteKind::DungeonChest0));
            },
            IslandFeatureKind::VoidWaterfall => {
                // Spring pool on the rim and a water column that falls into the void.
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        let p = pos + Vec2::new(dx, dy);
                        canvas.set(Vec3::new(p.x, p.y, top_z - 1), water);
                        canvas.set(Vec3::new(p.x, p.y, top_z), Block::empty());
                    }
                }
                for z in (top_z - 40).max(1)..top_z {
                    canvas.set(Vec3::new(pos.x, pos.y, z), water);
                }
                // Rock lip so the spring stays on the island.
                for (dx, dy) in [(-2i32, 0), (2, 0), (0, -2), (0, 2)] {
                    canvas.set(Vec3::new(pos.x + dx, pos.y + dy, top_z - 1), soil);
                }
            },
            IslandFeatureKind::HangingGarden => {
                // Flower bed on top with vines hanging down the island underside.
                for dx in -feature.size..=feature.size {
                    for dy in -feature.size..=feature.size {
                        let d = ((dx * dx + dy * dy) as f32).sqrt();
                        if d > feature.size as f32 {
                            continue;
                        }
                        let p = pos + Vec2::new(dx, dy);
                        canvas.set(Vec3::new(p.x, p.y, top_z - 1), accent);
                        canvas.set(Vec3::new(p.x, p.y, top_z), Block::empty());
                        if (dx * 7 + dy * 13).rem_euclid(11) == 0 {
                            let flower = match (dx + dy).rem_euclid(4) {
                                0 => SpriteKind::BlueFlower,
                                1 => SpriteKind::PinkFlower,
                                2 => SpriteKind::YellowFlower,
                                _ => SpriteKind::WhiteFlower,
                            };
                            canvas.set(Vec3::new(p.x, p.y, top_z), Block::air(flower));
                        }
                        if d > 2.0 && (dx + dy).rem_euclid(2) == 0 {
                            let drop = 6 + (dx.abs() + dy.abs()) % 4;
                            for z in top_z - 5 - drop..top_z - 5 {
                                canvas.set(Vec3::new(p.x, p.y, z), leaves);
                            }
                        }
                    }
                }
            },
            IslandFeatureKind::Nest => {
                // Ring of twigs and leaves with a loot chest in the middle.
                for dx in -feature.size..=feature.size {
                    for dy in -feature.size..=feature.size {
                        let p = pos + Vec2::new(dx, dy);
                        let ring = dx.abs() == feature.size || dy.abs() == feature.size;
                        if ring {
                            canvas.set(Vec3::new(p.x, p.y, top_z - 1), wood);
                            if (dx + dy).rem_euclid(2) == 0 {
                                canvas.set(Vec3::new(p.x, p.y, top_z), leaves);
                            }
                        } else {
                            canvas.set(Vec3::new(p.x, p.y, top_z - 1), accent);
                            canvas.set(Vec3::new(p.x, p.y, top_z), Block::empty());
                        }
                    }
                }
                canvas.set(Vec3::new(pos.x, pos.y, top_z), Block::air(SpriteKind::DungeonChest0));
            },
            IslandFeatureKind::WindwrightVillage => {
                // Plank yard, wind vane, three huts and four named workers.
                for dx in -5..=5 {
                    for dy in -5..=5 {
                        let p = pos + Vec2::new(dx, dy);
                        if in_chunk(p, chunk_wpos2d, chunk_size) {
                            canvas.set(Vec3::new(p.x, p.y, top_z - 1), accent);
                            canvas.set(Vec3::new(p.x, p.y, top_z), Block::empty());
                        }
                    }
                }
                // Central wind vane.
                if in_chunk(pos, chunk_wpos2d, chunk_size) {
                    for h in 0..4 {
                        canvas.set(Vec3::new(pos.x, pos.y, top_z + h), wood);
                    }
                    canvas.set(Vec3::new(pos.x, pos.y, top_z + 4), glow);
                }
                // Three small huts with a lamp inside.
                for (hx, hy) in [(-4i32, -3i32), (4, -3), (0, 4)] {
                    let hp = pos + Vec2::new(hx, hy);
                    if !overlaps_chunk(hp, 3, chunk_wpos2d, chunk_size) {
                        continue;
                    }
                    for dx in -1..=1 {
                        for dy in -1..=1 {
                            let p = hp + Vec2::new(dx, dy);
                            if !in_chunk(p, chunk_wpos2d, chunk_size) {
                                continue;
                            }
                            for z in 0..3 {
                                let wall = dx.abs() == 1 || dy.abs() == 1;
                                let door = dx == 0 && dy == (if hy < 0 { 1 } else { -1 });
                                if wall && !door || z == 2 {
                                    canvas.set(Vec3::new(p.x, p.y, top_z + z), wood);
                                } else if !wall {
                                    canvas.set(Vec3::new(p.x, p.y, top_z + z), Block::empty());
                                }
                            }
                        }
                    }
                    if in_chunk(hp, chunk_wpos2d, chunk_size) {
                        canvas.set(Vec3::new(hp.x, hp.y, top_z + 1), glow);
                    }
                }
                // Named workers: sailmaker, carpenter, quartermaster and quest giver.
                let worker_spots: [(&str, [i32; 2]); 5] = [
                    ("windwright_sailmaker", [-3, 2]),
                    ("windwright_carpenter", [3, 2]),
                    ("windwright_quartermaster", [2, 4]),
                    ("windwright_elder", [0, -1]),
                    ("windwright_shipwright", [-2, 3]),
                ];
                for (worker_id, offset) in worker_spots {
                    let wp = pos + Vec2::new(offset[0], offset[1]);
                    if !in_chunk(wp, chunk_wpos2d, chunk_size) {
                        continue;
                    }
                    if let Some(mob) = SKY_MOBS.iter().find(|mob| mob.id == worker_id) {
                        spawn_sky_mob(
                            canvas,
                            mob,
                            Vec3::new(wp.x as f32 + 0.5, wp.y as f32 + 0.5, top_z as f32 + 0.1),
                            rng,
                            time,
                        );
                    }
                }
            },
            IslandFeatureKind::DungeonEntrance => {
                // Three stacked dungeon floors, linked by a stair shaft, with a
                // boss on the bottom floor.
                let room = pos + Vec2::new(0, 2);
                for floor in common::sky_caves::SKY_DUNGEON_FLOORS {
                    let floor_z = top_z - floor.depth;
                    for dx in -4..=4 {
                        for dy in -4..=4 {
                            let p = room + Vec2::new(dx, dy);
                            if !in_chunk(p, chunk_wpos2d, chunk_size) {
                                continue;
                            }
                            let edge = dx.abs() == 4 || dy.abs() == 4;
                            for z in floor_z - 1..=floor_z + 5 {
                                let block = if edge || z == floor_z - 1 || z == floor_z + 5 {
                                    dark
                                } else {
                                    Block::empty()
                                };
                                canvas.set(Vec3::new(p.x, p.y, z), block);
                            }
                        }
                    }
                    if in_chunk(room, chunk_wpos2d, chunk_size) {
                        canvas.set(
                            Vec3::new(room.x, room.y, floor_z),
                            Block::air(SpriteKind::DungeonChest0),
                        );
                        canvas.set(Vec3::new(room.x - 2, room.y - 2, floor_z), glow);
                        canvas.set(Vec3::new(room.x + 2, room.y + 2, floor_z), glow);
                    }
                    // Stair shaft in the room corner links floor N down to floor N+1.
                    if floor.level < 3 {
                        let shaft = room + Vec2::new(-3, 0);
                        if in_chunk(shaft, chunk_wpos2d, chunk_size) {
                            for z in floor_z - 10..=floor_z + 4 {
                                canvas.set(Vec3::new(shaft.x, shaft.y, z), Block::empty());
                            }
                            for step in 0..=9i32 {
                                let p = shaft + Vec2::new(0, step % 2);
                                let z = floor_z - step;
                                if in_chunk(p, chunk_wpos2d, chunk_size) {
                                    canvas.set(Vec3::new(p.x, p.y, z - 1), dark);
                                    canvas.set(Vec3::new(p.x, p.y, z), Block::empty());
                                    canvas.set(Vec3::new(p.x, p.y, z + 1), Block::empty());
                                }
                            }
                        }
                    }
                    // Floor 1 entrance stair from the island top.
                    if floor.level == 1 {
                        for step in 0..=9i32 {
                            let p = pos + Vec2::new(0, -4 + step);
                            if !in_chunk(p, chunk_wpos2d, chunk_size) {
                                continue;
                            }
                            let z = top_z - step;
                            canvas.set(Vec3::new(p.x, p.y, z - 1), dark);
                            for dz in 0..=1 {
                                canvas.set(Vec3::new(p.x, p.y, z + dz), Block::empty());
                            }
                        }
                    }
                    // Floor mobs: two guards on the upper floors, boss on floor 3.
                    if let Some(boss_id) = floor.boss {
                        let bp = room + Vec2::new(0, -1);
                        if in_chunk(bp, chunk_wpos2d, chunk_size)
                            && let Some(mob) = SKY_MOBS.iter().find(|mob| mob.id == boss_id)
                        {
                            spawn_sky_mob(
                                canvas,
                                mob,
                                Vec3::new(bp.x as f32 + 0.5, bp.y as f32 + 0.5, floor_z as f32 + 0.1),
                                rng,
                                time,
                            );
                        }
                    } else {
                        let cave = match island.biome {
                            SkyBiome::Verdant => &CAVE_THEMES[0],
                            SkyBiome::Crystal => &CAVE_THEMES[1],
                            SkyBiome::Storm => &CAVE_THEMES[3],
                            SkyBiome::Ashen => &CAVE_THEMES[4],
                        };
                        for (index, mob_id) in cave.mobs.iter().enumerate() {
                            let p = room + Vec2::new(if index == 0 { -2 } else { 2 }, index as i32);
                            if !in_chunk(p, chunk_wpos2d, chunk_size) {
                                continue;
                            }
                            if let Some(mob) = SKY_MOBS.iter().find(|mob| mob.id == *mob_id) {
                                spawn_sky_mob(
                                    canvas,
                                    mob,
                                    Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, floor_z as f32 + 0.1),
                                    rng,
                                    time,
                                );
                            }
                        }
                    }
                }
            },
            IslandFeatureKind::AirshipDock => {
                // Timber landing deck, corner posts and a tall mooring mast.
                for dx in -5..=5 {
                    for dy in -5..=5 {
                        let p = pos + Vec2::new(dx, dy);
                        if !in_chunk(p, chunk_wpos2d, chunk_size) {
                            continue;
                        }
                        canvas.set(Vec3::new(p.x, p.y, top_z - 1), wood);
                        canvas.set(Vec3::new(p.x, p.y, top_z), Block::empty());
                    }
                }
                for (dx, dy) in [(-4i32, -4i32), (4, -4), (-4, 4), (4, 4)] {
                    let p = pos + Vec2::new(dx, dy);
                    if !in_chunk(p, chunk_wpos2d, chunk_size) {
                        continue;
                    }
                    for h in 0..3 {
                        canvas.set(Vec3::new(p.x, p.y, top_z + h), wood);
                    }
                }
                if in_chunk(pos, chunk_wpos2d, chunk_size) {
                    for h in 0..7 {
                        canvas.set(Vec3::new(pos.x, pos.y, top_z + h), wood);
                    }
                    canvas.set(Vec3::new(pos.x, pos.y, top_z + 7), glow);
                }
            },
            IslandFeatureKind::TreasureCache => {
                // Dais with three wind rune pillars and a sealed vault.
                for dx in -3..=3 {
                    for dy in -3..=3 {
                        let p = pos + Vec2::new(dx, dy);
                        if in_chunk(p, chunk_wpos2d, chunk_size) {
                            canvas.set(Vec3::new(p.x, p.y, top_z - 1), accent);
                            canvas.set(Vec3::new(p.x, p.y, top_z), Block::empty());
                        }
                    }
                }
                let vault = pos + Vec2::new(0, -2);
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        let p = vault + Vec2::new(dx, dy);
                        if !in_chunk(p, chunk_wpos2d, chunk_size) {
                            continue;
                        }
                        let wall = dx != 0 || dy == -1;
                        for z in 0..3 {
                            canvas.set(
                                Vec3::new(p.x, p.y, top_z + z),
                                if wall { dark } else { Block::empty() },
                            );
                        }
                        canvas.set(Vec3::new(p.x, p.y, top_z + 3), dark);
                    }
                }
                if in_chunk(vault, chunk_wpos2d, chunk_size) {
                    canvas.set(
                        Vec3::new(vault.x, vault.y, top_z),
                        Block::air(SpriteKind::DungeonChest0),
                    );
                }
                // Stone plug in the doorway, opened by the rune puzzle.
                for plug in cache_plug_blocks(island, feature) {
                    let p = Vec3::new(plug[0], plug[1], plug[2]);
                    if in_chunk(p.xy(), chunk_wpos2d, chunk_size) {
                        canvas.set(p, dark);
                    }
                }
                // Three rune pillars in a triangle in front of the vault.
                for (i, pillar) in cache_puzzle_pillars(island, feature).iter().enumerate() {
                    let p = Vec2::new(pillar[0], pillar[1]);
                    if !in_chunk(p, chunk_wpos2d, chunk_size) {
                        continue;
                    }
                    for h in 0..2 {
                        canvas.set(Vec3::new(p.x, p.y, top_z + h), soil);
                    }
                    let rune = match i {
                        0 => Block::new(BlockKind::CrystalLight, rgb([188, 224, 255])),
                        1 => Block::new(BlockKind::CrystalLight, rgb([140, 200, 255])),
                        _ => Block::new(BlockKind::CrystalLight, rgb([112, 240, 216])),
                    };
                    canvas.set(Vec3::new(p.x, p.y, top_z + 2), rune);
                }
            },
        }
    }
}

fn build_sky_bridges(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    let plank = wood_block();
    let post = themed_block(BlockKind::SkyStone, [126, 132, 138]);
    for bridge in SKY_BRIDGES {
        let Some(from) = sky_island(bridge.from) else {
            continue;
        };
        let Some(to) = sky_island(bridge.to) else {
            continue;
        };
        let ca = Vec2::new(from.center[0] as f32, from.center[1] as f32);
        let cb = Vec2::new(to.center[0] as f32, to.center[1] as f32);
        let delta = cb - ca;
        let len = delta.magnitude();
        if len <= 0.0 {
            continue;
        }
        let unit = delta / len;
        let start = ca + unit * (from.radius as f32 + 1.0);
        let end = cb - unit * (to.radius as f32 + 1.0);
        let span = (end - start).magnitude();
        let steps = span.round() as i32;
        if steps <= 0 {
            continue;
        }
        let perp = Vec2::new(-unit.y, unit.x);
        let deck = bridge_deck_y(from, &to);
        let ramp = 16i32.min((steps / 2).max(1));
        for i in 0..=steps {
            let c = start + unit * (i as f32);
            let y = if from.altitude > deck && i < ramp {
                let diff = from.altitude - deck;
                deck + ((ramp - i) * diff / ramp).min(diff)
            } else if to.altitude > deck && i > steps - ramp {
                let diff = to.altitude - deck;
                deck + ((i - (steps - ramp)) * diff / ramp).min(diff)
            } else {
                deck
            };
            for w in -bridge.half_width..=bridge.half_width {
                let q = c + perp * w as f32;
                let qp = Vec2::new(q.x.round() as i32, q.y.round() as i32);
                if !in_chunk(qp, chunk_wpos2d, chunk_size) {
                    continue;
                }
                canvas.set(Vec3::new(qp.x, qp.y, y - 1), plank);
                for dz in 0..3 {
                    canvas.set(Vec3::new(qp.x, qp.y, y + dz), Block::empty());
                }
                if w == bridge.half_width && i.rem_euclid(6) == 0 {
                    for dz in 0..2 {
                        canvas.set(Vec3::new(qp.x, qp.y, y + dz), post);
                    }
                }
            }
        }
        let _ = bridge.id;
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
    let lava_pool = cave.theme == CaveThemeId::Lava;
    let wet = cave_theme_is_wet(cave.theme);
    let lava = Block::new(BlockKind::Lava, rgb([255, 96, 24]));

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
            if wet && dist < CAVE_FLOOD_RADIUS as f32 {
                // Flooded lower level: a basin two blocks below the cave floor.
                let bottom = cave_flood_floor(floor_y);
                for z in bottom..floor_y {
                    canvas.set(Vec3::new(wpos.x, wpos.y, z), water_block());
                }
                canvas.set(Vec3::new(wpos.x, wpos.y, floor_y), Block::empty());
                canvas.set(Vec3::new(wpos.x, wpos.y, bottom - 1), floor_block);
            } else if lava_pool && dist < 4.0 {
                canvas.set(Vec3::new(wpos.x, wpos.y, floor_y - 1), lava);
                canvas.set(Vec3::new(wpos.x, wpos.y, floor_y), Block::empty());
            } else if hash % 23 == 0 {
                canvas.set(Vec3::new(wpos.x, wpos.y, floor_y - 1), ore);
            } else if hash % 11 == 0 {
                canvas.set(Vec3::new(wpos.x, wpos.y, floor_y), light);
            } else if hash % 29 == 0 {
                canvas.set(Vec3::new(wpos.x, wpos.y, ceiling_y - 1), light);
            }
        }
    }

    // Ceiling waterfall for wet themes: water drops from the cave roof to the
    // cave floor and feeds the flooded lower basin.
    if wet {
        if let Some(fall) = ceiling_waterfall_for_cave(cave.id) {
            let fp = center + Vec2::new(fall.offset[0], fall.offset[1]);
            for dx in -fall.radius..=fall.radius {
                for dy in -fall.radius..=fall.radius {
                    let p = fp + Vec2::new(dx, dy);
                    if !in_chunk(p, chunk_wpos2d, chunk_size) {
                        continue;
                    }
                    for z in floor_y..ceiling_y {
                        canvas.set(Vec3::new(p.x, p.y, z), water_block());
                    }
                }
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

    // Themed cave prop: crystal cluster, mushroom shelf, ice spikes, lava
    // crust, hanging moss or abyss pillars.
    if let Some(prop) = cave_prop(cave.id) {
        let color = match prop.prop {
            CavePropKind::CrystalCluster => [188, 224, 255],
            CavePropKind::MushroomShelf => [112, 240, 216],
            CavePropKind::IceSpike => [206, 236, 250],
            CavePropKind::LavaCrust => [190, 78, 42],
            CavePropKind::HangingMoss => [128, 168, 96],
            CavePropKind::AbyssPillar => [64, 58, 104],
        };
        let pb = Block::new(prop.prop.block(), rgb(color));
        match prop.prop {
            CavePropKind::CrystalCluster => {
                for (dx, dy, h) in [(3i32, 2i32, 2i32), (4, 2, 3), (3, 3, 2), (4, 3, 1)] {
                    let p = center + Vec2::new(dx, dy);
                    if !in_chunk(p, chunk_wpos2d, chunk_size) {
                        continue;
                    }
                    for dz in 0..h {
                        canvas.set(Vec3::new(p.x, p.y, floor_y + dz), pb);
                    }
                }
            }
            CavePropKind::MushroomShelf => {
                for (dx, dy) in [(radius - 3, 0i32), (0, radius - 3), (-(radius - 3), 0), (0, -(radius - 3))] {
                    let p = center + Vec2::new(dx, dy);
                    if !in_chunk(p, chunk_wpos2d, chunk_size) {
                        continue;
                    }
                    for dz in 0..3 {
                        for d in 0..=(2 - dz) {
                            let q = p + Vec2::new(-dx.signum() * d, -dy.signum() * d);
                            let cur = canvas.get(Vec3::new(q.x, q.y, floor_y + 2 + dz));
                            if cur.is_air() || cur.kind() == cave.wall_block {
                                canvas.set(Vec3::new(q.x, q.y, floor_y + 2 + dz), pb);
                            }
                        }
                    }
                }
            }
            CavePropKind::IceSpike => {
                for (dx, dy, h) in [(-3i32, -2i32, 3i32), (-2, -3, 4), (-3, -3, 2), (3, -2, 2)] {
                    let p = center + Vec2::new(dx, dy);
                    if !in_chunk(p, chunk_wpos2d, chunk_size) {
                        continue;
                    }
                    for dz in 0..h {
                        canvas.set(Vec3::new(p.x, p.y, floor_y + dz), pb);
                    }
                }
            }
            CavePropKind::LavaCrust => {
                for dy in -radius..=radius {
                    for dx in -radius..=radius {
                        let dist = ((dx * dx + dy * dy) as f32).sqrt();
                        let p = center + Vec2::new(dx, dy);
                        if dist >= 1.0
                            && dist < 7.0
                            && (dx + dy).rem_euclid(2) == 0
                            && in_chunk(p, chunk_wpos2d, chunk_size)
                        {
                            canvas.set(Vec3::new(p.x, p.y, floor_y - 1), pb);
                        }
                    }
                }
            }
            CavePropKind::HangingMoss => {
                for (dx, dy, h) in [(0i32, 0i32, 3i32), (2, 1, 2), (-2, 1, 3), (1, -2, 2), (-2, -2, 1)] {
                    let p = center + Vec2::new(dx, dy);
                    if !in_chunk(p, chunk_wpos2d, chunk_size) {
                        continue;
                    }
                    for dz in 0..h {
                        canvas.set(Vec3::new(p.x, p.y, ceiling_y - 1 - dz), pb);
                    }
                }
            }
            CavePropKind::AbyssPillar => {
                for (dx, dy) in [(radius / 2, 0i32), (-(radius / 2), 0)] {
                    let p = center + Vec2::new(dx, dy);
                    if !in_chunk(p, chunk_wpos2d, chunk_size) {
                        continue;
                    }
                    for z in floor_y..ceiling_y - 1 {
                        canvas.set(Vec3::new(p.x, p.y, z), pb);
                    }
                }
            }
        }
    }

    // Theme hazard cluster: a prop that hurts a player who gets too close.
    if let Some(hazard) = CAVE_HAZARDS.iter().find(|h| h.theme == cave.theme) {
        let hp = cave_hazard_pos(cave);
        let color = match hazard.effect {
            "bleed" => [188, 224, 255],
            "freeze" => [196, 232, 252],
            "burn" => [255, 120, 40],
            "drain" => [64, 58, 104],
            _ => [112, 240, 216],
        };
        let hb = Block::new(hazard.block, rgb(color));
        for (dx, dy) in [(0i32, 0i32), (1, 0), (0, 1), (-1, 0), (0, -1)] {
            let p = Vec2::new(hp[0] + dx, hp[1] + dy);
            if !in_chunk(p, chunk_wpos2d, chunk_size) {
                continue;
            }
            canvas.set(Vec3::new(p.x, p.y, floor_y), hb);
            canvas.set(Vec3::new(p.x, p.y, floor_y - 1), floor);
        }
    }

    // Dressed lighting: four light pillars around the chamber and two lamps
    // by the entry, in the theme light block.
    for (dx, dy) in [
        (radius / 2, radius / 2),
        (-radius / 2, radius / 2),
        (radius / 2, -radius / 2),
        (-radius / 2, -radius / 2),
    ] {
        let p = center + Vec2::new(dx, dy);
        if !in_chunk(p, chunk_wpos2d, chunk_size) {
            continue;
        }
        canvas.set(Vec3::new(p.x, p.y, floor_y), light);
        canvas.set(Vec3::new(p.x, p.y, ceiling_y - 1), light);
    }
    for dy in [-3i32, 3] {
        let p = center + Vec2::new(-radius / 2, dy);
        if in_chunk(p, chunk_wpos2d, chunk_size) {
            canvas.set(Vec3::new(p.x, p.y, ceiling_y - 1), light);
        }
    }

    // Three-phase boss lair: corridor from the cave to a walled side chamber.
    if let Some(boss) = cave_boss_for_theme(cave.theme) {
        let lc = cave_boss_lair_center(cave, boss);
        let lpos = Vec2::new(lc[0], lc[1]);
        let lair_r = boss.lair_radius;
        if overlaps_chunk(lpos, lair_r + 2, chunk_wpos2d, chunk_size) {
            // Corridor from cave rim to the lair.
            let start = Vec2::new(cave.center[0] as f32, cave.center[1] as f32);
            let end = Vec2::new(lc[0] as f32, lc[1] as f32);
            let delta = end - start;
            let dist = delta.magnitude();
            if dist > 1.0 {
                let unit = delta / dist;
                let perp = Vec2::new(-unit.y, unit.x);
                let d0 = (radius - 1) as f32;
                let d1 = dist - (lair_r - 1) as f32;
                let mut d = d0;
                while d <= d1 {
                    let c = start + unit * d;
                    for w in -1..=1i32 {
                        let q = c + perp * w as f32;
                        let p = Vec2::new(q.x.round() as i32, q.y.round() as i32);
                        if !in_chunk(p, chunk_wpos2d, chunk_size) {
                            continue;
                        }
                        canvas.set(Vec3::new(p.x, p.y, floor_y - 1), floor);
                        for z in floor_y..=ceiling_y {
                            canvas.set(Vec3::new(p.x, p.y, z), Block::empty());
                        }
                    }
                    d += 1.0;
                }
            }
            // Lair chamber with a stone shell, pillars and lair lamps.
            for dy in -(lair_r + 1)..=(lair_r + 1) {
                for dx in -(lair_r + 1)..=(lair_r + 1) {
                    let p = lpos + Vec2::new(dx, dy);
                    if !in_chunk(p, chunk_wpos2d, chunk_size) {
                        continue;
                    }
                    let d = ((dx * dx + dy * dy) as f32).sqrt();
                    if d > lair_r as f32 + 1.0 {
                        continue;
                    }
                    let edge = d > lair_r as f32 - 0.5;
                    for z in floor_y - 1..=floor_y + 6 {
                        let block = if edge || z == floor_y - 1 || z == floor_y + 6 {
                            wall
                        } else {
                            Block::empty()
                        };
                        canvas.set(Vec3::new(p.x, p.y, z), block);
                    }
                }
            }
            for (dx, dy) in [(-lair_r + 2, 0i32), (lair_r - 2, 0), (0, -lair_r + 2), (0, lair_r - 2)] {
                let p = lpos + Vec2::new(dx, dy);
                if !in_chunk(p, chunk_wpos2d, chunk_size) {
                    continue;
                }
                canvas.set(Vec3::new(p.x, p.y, floor_y), accent);
                canvas.set(Vec3::new(p.x, p.y, floor_y + 2), light);
            }
            if in_chunk(lpos, chunk_wpos2d, chunk_size) {
                if let Some(mob) = SKY_MOBS.iter().find(|mob| mob.id == boss.mob_id) {
                    spawn_sky_mob(
                        canvas,
                        mob,
                        Vec3::new(lpos.x as f32 + 0.5, lpos.y as f32 + 0.5, floor_y as f32 + 0.1),
                        rng,
                        time,
                    );
                }
            }
        }
    }

    // Underground ecology: cave lake fish pools and farmable cave plants.
    for lake in common::sky_caves::CAVE_LAKES.iter().filter(|l| l.cave_id == cave.id) {
        let lc = center + Vec2::new(lake.offset[0], lake.offset[1]);
        for dy in -lake.radius..=lake.radius {
            for dx in -lake.radius..=lake.radius {
                if dx * dx + dy * dy > lake.radius * lake.radius {
                    continue;
                }
                let p = lc + Vec2::new(dx, dy);
                if !in_chunk(p, chunk_wpos2d, chunk_size) {
                    continue;
                }
                for z in floor_y..ceiling_y {
                    canvas.set(Vec3::new(p.x, p.y, z), Block::empty());
                }
                canvas.set(Vec3::new(p.x, p.y, floor_y - 1), water_block());
            }
        }
    }
    for plant in common::sky_caves::CAVE_PLANTS.iter().filter(|p| p.cave_id == cave.id) {
        let pb = Block::new(plant.block, rgb(plant.color));
        for (dx, dy) in [(-4i32, -4i32), (-6, -2), (-3, -6), (4, 4)] {
            let p = center + Vec2::new(dx, dy);
            if !in_chunk(p, chunk_wpos2d, chunk_size) {
                continue;
            }
            let dist = ((dx * dx + dy * dy) as f32).sqrt();
            if dist > radius as f32 - 2.0 {
                continue;
            }
            canvas.set(Vec3::new(p.x, p.y, floor_y - 1), floor);
            canvas.set(Vec3::new(p.x, p.y, floor_y), pb);
            if (dx, dy) == (-4, -4) {
                spawn_use_marker(
                    canvas,
                    "common.entity.sky_caves.cave_plant_patch",
                    "cave_plant_patch",
                    plant.name,
                    Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, floor_y as f32 + 0.1),
                    rng,
                    time,
                );
            }
        }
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
    let rail_block = Block::new(BlockKind::MineRail, rgb([138, 140, 148]));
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
            canvas.set(Vec3::new(p.x, p.y, floor_y), rail_block);
        }
    }
    // Rails between two fixed points of the mine and a cart on the track.
    let ore = Block::new(BlockKind::MineOre, rgb([184, 152, 96]));
    if let Some(rail) = mine_rail(mine.id) {
        for d in 0..=rail_length(&rail) {
            let rp = rail_pos_at(&rail, d);
            if in_chunk(Vec2::new(rp[0], rp[1]), chunk_wpos2d, chunk_size) {
                canvas.set(Vec3::new(rp[0], rp[1], floor_y), rail_block);
            }
        }
        let cart_pos = Vec2::new(rail.cart_start[0], rail.cart_start[1]);
        if in_chunk(cart_pos, chunk_wpos2d, chunk_size) {
            canvas.set(Vec3::new(cart_pos.x, cart_pos.y, floor_y), cart);
        }
    }
    // Ore veins in the tunnel walls that can refill over time.
    for dx in [-half / 2, -half / 4, half / 3, half / 2] {
        for dy in [-1i32, 1] {
            let p = center + Vec2::new(dx, dy);
            if !in_chunk(p, chunk_wpos2d, chunk_size) {
                continue;
            }
            if dx == collapsed || dx == collapsed + 1 {
                continue;
            }
            for dz in 0..2 {
                canvas.set(Vec3::new(p.x, p.y, floor_y + dz), ore);
            }
        }
    }
    // Hanging lamps in the tunnel.
    for dx in [-half / 2, 0, half / 2] {
        let p = center + Vec2::new(dx, 0);
        if in_chunk(p, chunk_wpos2d, chunk_size) {
            canvas.set(Vec3::new(p.x, p.y, floor_y + 2), glow);
        }
    }
    // Gas pockets: green vents on both tunnel walls at each pocket.
    let gas_vent = Block::new(BlockKind::GlowingFungus, rgb([112, 240, 216]));
    for gas in mine_gas_pockets(mine.id) {
        let gp = mine_gas_pos(mine, gas);
        for side in [-1i32, 1] {
            let p = Vec2::new(gp[0], center.y + side);
            if !in_chunk(p, chunk_wpos2d, chunk_size) {
                continue;
            }
            canvas.set(Vec3::new(p.x, p.y, floor_y), gas_vent);
            canvas.set(Vec3::new(p.x, p.y, floor_y + 1), gas_vent);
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
    // Lower mine depth levels: own ore tier and own hazard on each level.
    for level in common::sky_caves::MINE_LEVELS.iter().skip(1) {
        let ly = common::sky_caves::mine_level_floor_y(mine, floor_y, level.level);
        let lhalf = (half - 2).max(4);
        let l_ore = Block::new(level.ore_block, rgb(level.ore_color));
        let l_hazard = Block::new(level.hazard_block, rgb(level.hazard_color));
        for dx in -lhalf..=lhalf {
            for dy in -1..=1 {
                let p = center + Vec2::new(dx, dy);
                if !in_chunk(p, chunk_wpos2d, chunk_size) {
                    continue;
                }
                for z in ly - 2..ly {
                    canvas.set(Vec3::new(p.x, p.y, z), rock);
                }
                canvas.set(Vec3::new(p.x, p.y, ly - 1), rock);
                for z in ly..ly + 3 {
                    canvas.set(Vec3::new(p.x, p.y, z), Block::empty());
                }
                for z in ly + 3..=ly + 4 {
                    canvas.set(Vec3::new(p.x, p.y, z), rock);
                }
            }
            if dx.rem_euclid(5) == 0 {
                for dy in [-1i32, 1] {
                    let p = center + Vec2::new(dx, dy);
                    if in_chunk(p, chunk_wpos2d, chunk_size) {
                        for z in ly..=ly + 3 {
                            canvas.set(Vec3::new(p.x, p.y, z), timber);
                        }
                    }
                }
            }
            // Ore of this level's tier.
            for dy in [-1i32, 1] {
                if (dx + dy).rem_euclid(5).abs() == 0 {
                    let p = center + Vec2::new(dx, dy);
                    if in_chunk(p, chunk_wpos2d, chunk_size) {
                        for dz in 0..2 {
                            canvas.set(Vec3::new(p.x, p.y, ly + dz), l_ore);
                        }
                    }
                }
            }
        }
        // Level lamps.
        for dx in [-lhalf / 2, 0, lhalf / 2] {
            let p = center + Vec2::new(dx, 0);
            if in_chunk(p, chunk_wpos2d, chunk_size) {
                canvas.set(Vec3::new(p.x, p.y, ly + 2), glow);
            }
        }
        // Level hazard cluster on the floor near its offset.
        let hp = center + Vec2::new(level.hazard_offset[0], level.hazard_offset[1]);
        for (dx, dy) in [(0i32, 0i32), (1, 0), (0, 1), (-1, 0), (0, -1)] {
            let p = hp + Vec2::new(dx, dy);
            if !in_chunk(p, chunk_wpos2d, chunk_size) {
                continue;
            }
            canvas.set(Vec3::new(p.x, p.y, ly), l_hazard);
        }
        // A visible vent marker on both walls at the hazard.
        for side in [-1i32, 1] {
            let p = Vec2::new(hp.x, center.y + side);
            if in_chunk(p, chunk_wpos2d, chunk_size) {
                canvas.set(Vec3::new(p.x, p.y, ly + 1), l_hazard);
            }
        }
    }
    // Vertical ladder shaft from level 0 down to level 2.
    {
        let sx = center.x - half + 1;
        let bottom = common::sky_caves::mine_level_floor_y(mine, floor_y, 2);
        for z in bottom..=floor_y {
            let p = Vec2::new(sx, center.y + 1);
            if in_chunk(p, chunk_wpos2d, chunk_size) {
                canvas.set(Vec3::new(p.x, p.y, z), Block::empty());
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
    let shore = themed_block(BlockKind::SkyStone, [176, 160, 118]);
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
            let depth = lake_depth_at(lake, dx, dy).max(1);
            let col_floor = water_y - depth;
            for z in col_floor - 3..col_floor {
                canvas.set(Vec3::new(wpos.x, wpos.y, z), rock);
            }
            canvas.set(Vec3::new(wpos.x, wpos.y, col_floor - 1), rock);
            if lake_is_shore(lake, dx, dy) {
                // Sandy shoreline ring that slopes up out of the water.
                let step = (dist - (radius as f32 - LAKE_SHORE_WIDTH as f32)).clamp(0.0, 3.0) as i32;
                let shore_top = water_y - 1 + step;
                for z in col_floor..shore_top {
                    canvas.set(Vec3::new(wpos.x, wpos.y, z), shore);
                }
                canvas.set(Vec3::new(wpos.x, wpos.y, shore_top - 1), shore);
                for z in shore_top..water_y + 8 {
                    canvas.set(Vec3::new(wpos.x, wpos.y, z), Block::empty());
                }
            } else {
                for z in col_floor..water_y {
                    canvas.set(Vec3::new(wpos.x, wpos.y, z), water);
                }
                for z in water_y..water_y + 8 {
                    canvas.set(Vec3::new(wpos.x, wpos.y, z), Block::empty());
                }
            }
            for z in water_y + 8..=water_y + 10 {
                canvas.set(Vec3::new(wpos.x, wpos.y, z), rock);
            }
        }
    }
    // Ceiling waterfall: water drops from the lake roof into the pool.
    let fall_col = center + Vec2::new(0, -(radius / 2).max(1));
    if in_chunk(fall_col, chunk_wpos2d, chunk_size) {
        for z in water_y..water_y + 8 {
            canvas.set(Vec3::new(fall_col.x, fall_col.y, z), water);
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

fn build_cloud_platforms(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    for platform in common::sky_caves::CLOUD_PLATFORMS {
        let center = Vec2::new(platform.center[0], platform.center[1]);
        if !overlaps_chunk(center, platform.radius + 1, chunk_wpos2d, chunk_size) {
            continue;
        }
        let cloud = themed_block(BlockKind::SkyStone, platform.color);
        for dy in 0..chunk_size.y {
            for dx in 0..chunk_size.x {
                let wpos = chunk_wpos2d + Vec2::new(dx, dy);
                let dist = (wpos - center).map(|e| e as f32).magnitude();
                if dist > platform.radius as f32 {
                    continue;
                }
                for dz in 0..platform.thickness {
                    canvas.set(
                        Vec3::new(wpos.x, wpos.y, platform.top_y - 1 - dz),
                        cloud,
                    );
                }
                for z in platform.top_y..platform.top_y + 8 {
                    canvas.set(Vec3::new(wpos.x, wpos.y, z), Block::empty());
                }
            }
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
    build_sky_bridges(canvas, chunk_wpos2d, chunk_size);
    build_cloud_platforms(canvas, chunk_wpos2d, chunk_size);
    for pirate in common::sky_caves::SKY_PIRATES {
        let pos = common::sky_caves::sky_pirate_spawn_pos(&pirate);
        let p = Vec2::new(pos[0] as i32, pos[1] as i32);
        if in_chunk(p, chunk_wpos2d, chunk_size) {
            let name = format!("Pirate Airship - {}", pirate.name);
            spawn_use_marker(
                canvas,
                "common.entity.sky_caves.sky_airship",
                "sky_pirate_ship",
                &name,
                Vec3::new(pos[0], pos[1], pos[2]),
                rng,
                time,
            );
        }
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
