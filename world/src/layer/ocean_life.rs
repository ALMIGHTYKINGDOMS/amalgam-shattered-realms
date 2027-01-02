//! Spawns ocean life into live ocean terrain chunks: fish schools by zone,
//! kelp/coral/sea-floor plant sets, drifting jellyfish, surfacing whales and
//! sea birds over coastal water.

use crate::{CONFIG, sim::{SimChunk, WorldSim}};
use common::{
    generation::{ChunkSupplement, EntityInfo, EntitySpawn},
    ocean_life, ocean_trench,
};
use rand::prelude::*;
use vek::{Vec2, Vec3};

fn spawn_one(def: &ocean_life::LifeDef, pos: Vec3<f32>, rng: &mut impl Rng, supplement: &mut ChunkSupplement) {
    let mut info = EntityInfo::at(pos)
        .with_asset_expect(&def.entity, rng, None)
        .with_scale(def.scale);
    info.overworld_art = Some(def.id.clone());
    supplement.entity_spawns.push(EntitySpawn::Entity(Box::new(info)));
}

fn spawn_group(
    def: &ocean_life::LifeDef,
    members: u32,
    center: Vec3<f32>,
    rng: &mut impl Rng,
    supplement: &mut ChunkSupplement,
) {
    let mut group = Vec::new();
    for _ in 0..members {
        let off = Vec3::new(
            rng.random_range(-3.0..3.0),
            rng.random_range(-3.0..3.0),
            rng.random_range(-1.2..1.2),
        );
        let mut info = EntityInfo::at(center + off)
            .with_asset_expect(&def.entity, rng, None)
            .with_scale(def.scale);
        info.overworld_art = Some(def.id.clone());
        group.push(info);
    }
    if !group.is_empty() {
        supplement.entity_spawns.push(EntitySpawn::Group(group));
    }
}

pub fn apply_ocean_life_supplement<R: Rng>(
    rng: &mut R,
    wpos2d: Vec2<i32>,
    sim_chunk: &SimChunk,
    sim: &WorldSim,
    supplement: &mut ChunkSupplement,
) {
    let sea_level = CONFIG.sea_level as f32;
    let depth = (sea_level - sim_chunk.alt).max(0.0);
    let is_ocean_floor = depth > 1.5;
    let reef = depth <= 20.0 && sim_chunk.temp > 0.2;
    let zone = ocean_life::zone_for(sim_chunk.temp, depth, reef);
    let floor_z = sim_chunk.alt.max(1.0);
    let surface_z = sea_level.max(sim_chunk.water_alt).max(floor_z + 1.0);
    let rand_pos = |rng: &mut R, z: f32| {
        Vec3::new(
            wpos2d.x as f32 + rng.random_range(0.0..32.0),
            wpos2d.y as f32 + rng.random_range(0.0..32.0),
            z,
        )
    };

    if is_ocean_floor {
        // Sea-floor plants: kelp forest, sea grass, coral reef and rocky sets.
        let plants = ocean_life::plants_in_zone(zone);
        let count = if depth < 6.0 { rng.random_range(1..4) } else { rng.random_range(2..6) };
        for _ in 0..count {
            if plants.is_empty() {
                break;
            }
            let def = plants.choose(rng).unwrap();
            if depth < def.depth_min || depth > def.depth_max + 8.0 {
                continue;
            }
            let pos = rand_pos(rng, floor_z + 0.1);
            spawn_one(def, pos, rng, supplement);
        }

        // Jellyfish drift in mid-water.
        let jellies = ocean_life::jellyfish_in_zone(zone);
        if !jellies.is_empty() && rng.random_bool(0.30) {
            let def = jellies.choose(rng).unwrap();
            let n = rng.random_range(def.school_min..=def.school_max.max(def.school_min));
            let z = floor_z + (surface_z - floor_z) * rng.random_range(0.35..0.7);
            for _ in 0..n {
                let pos = rand_pos(rng, z);
                spawn_one(def, pos, rng, supplement);
            }
        }

        // Fish schools swim in the water column, using depth-appropriate species.
        let fish: Vec<_> = ocean_life::fish_in_zone(zone)
            .into_iter()
            .filter(|d| depth >= d.depth_min && depth <= d.depth_max + 12.0)
            .collect();
        if !fish.is_empty() {
            let def = fish.choose(rng).unwrap();
            let members = ocean_life::school_size(def, rng.random::<f32>());
            let z = floor_z + (surface_z - floor_z) * rng.random_range(0.3..0.75);
            let center = rand_pos(rng, z);
            spawn_group(def, members, center, rng, supplement);
        }

        // Trench-only life gathers around vents and chimneys.
        let chunk_pos = Vec2::new(wpos2d.x.div_euclid(32), wpos2d.y.div_euclid(32));
        if let Some(trench) = ocean_trench::trench_for_chunk(chunk_pos, depth, sim_chunk.temp) {
            let anchor = trench
                .vents
                .first()
                .map(|v| v.pos)
                .unwrap_or(trench.local_center);
            for id in &trench.life {
                let Some(def) = ocean_life::life_def(id) else {
                    continue;
                };
                if *id == "abyss_stalker" && !rng.random_bool(0.65) {
                    continue;
                }
                let members = if def.kind == "fish" {
                    ocean_life::school_size(def, rng.random::<f32>())
                } else {
                    1
                };
                let z = floor_z + 2.0 + rng.random_range(0.0..4.0);
                let center = Vec3::new(
                    wpos2d.x as f32 + anchor.x as f32 + 0.5,
                    wpos2d.y as f32 + anchor.y as f32 + 0.5,
                    z,
                );
                spawn_group(def, members, center, rng, supplement);
            }
        }

        // Whales are rare, large and peaceful, surfacing over deep open water.
        if depth >= 8.0 && rng.random_bool(0.035) {
            let whales = ocean_life::whales_for_zone(zone);
            if let Some(def) = whales.choose(rng) {
                let z = (surface_z - rng.random_range(1.0..4.0)).max(floor_z + 2.0);
                let center = rand_pos(rng, z);
                spawn_group(def, 1, center, rng, supplement);
            }
        }
    }

    // Sea birds fly over water near the coast.
    if !is_ocean_floor && zone != "polar" && rng.random_bool(0.20) {
        let near_land = (-2..=2i32).any(|dx| {
            (-2..=2i32).any(|dy| {
                sim.get(Vec2::new(
                    sim_chunk_chunk_coord(wpos2d.x, dx, 32) as i32,
                    sim_chunk_chunk_coord(wpos2d.y, dy, 32) as i32,
                ))
                .is_some_and(|c| c.alt > sea_level + 0.5 && c.water_alt <= sea_level + 0.5)
            })
        });
        let on_water = sim_chunk.water_alt > sim_chunk.alt + 0.5;
        if near_land && on_water {
            let birds = ocean_life::birds();
            if let Some(def) = birds.choose(rng) {
                let n = rng.random_range(def.school_min..=def.school_max.max(def.school_min));
                let bird_z = surface_z + rng.random_range(6.0..14.0);
                let center = rand_pos(rng, bird_z);
                spawn_group(def, n, center, rng, supplement);
            }
        }
    }
}

// Chunk-scale helper: wpos2d is in blocks; one sim chunk is 32 blocks.
fn sim_chunk_chunk_coord(wpos: i32, delta_chunks: i32, blocks_per_chunk: i32) -> i32 {
    wpos.div_euclid(blocks_per_chunk) + delta_chunks
}
