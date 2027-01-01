use super::*;
use common::{
    comp::Content,
    ocean_round5,
    ocean_round6,
    ocean_villages,
    terrain::{Block, BlockKind, SpriteCfg, SpriteKind},
};
use crate::util::within_distance;
use std::collections::HashMap;

/// A coastal fishing village: dock, houses, fish market, nets, drying racks
/// and a lighthouse, with named workers from `common::ocean_villages`.
pub struct FishingVillage {
    pub village_index: usize,
    pub bounds: Aabr<i32>,
    pub(crate) alt: i32,
    pub(crate) center: Vec2<i32>,
}

impl FishingVillage {
    pub fn generate(
        land: &Land,
        _rng: &mut impl Rng,
        site: &Site,
        tile_aabr: Aabr<i32>,
        village_index: usize,
    ) -> Self {
        let bounds = Aabr {
            min: site.tile_wpos(tile_aabr.min),
            max: site.tile_wpos(tile_aabr.max),
        };
        let center = bounds.center();
        let land_alt = land.get_alt_approx(center) as i32;
        let alt = land_alt.max(CONFIG.sea_level as i32 + 1);
        Self {
            village_index,
            bounds,
            alt,
            center,
        }
    }

    fn set_box(
        map: &mut HashMap<Vec3<i32>, Block>,
        ox: i32,
        oy: i32,
        base: i32,
        w: i32,
        d: i32,
        h: i32,
        wall: Block,
        roof: Block,
        hollow: bool,
    ) {
        for x in 0..w {
            for y in 0..d {
                for z in 0..h {
                    let edge = x == 0 || y == 0 || x == w - 1 || y == d - 1;
                    if hollow && !edge && z != 0 && z != h - 1 {
                        continue;
                    }
                    let block = if z == h - 1 { roof } else { wall };
                    map.insert(Vec3::new(ox + x, oy + y, base + z), block);
                }
            }
        }
    }
}

impl Structure for FishingVillage {
    #[cfg(feature = "dyn-lib")]
    #[unsafe(export_name = "as_dyn_structure_fishingvillage")]
    fn as_dyn_outer(&self) -> Option<(&dyn Structure, &'static str)> {
        Some((Self::as_dyn_impl(self), "as_dyn_structure_fishingvillage"))
    }

    fn spawn_rules_inner(
        &self,
        spawn_rules: &mut SpawnRules,
        _land: &Land,
        wpos: Vec2<i32>,
        _weight: f32,
    ) {
        spawn_rules.trees &= !within_distance(wpos, self.center, 56);
        spawn_rules.waypoints = false;
    }

    fn render_inner(&self, _site: &Site, _land: &Land, painter: &Painter) {
        let Some(layout) = ocean_villages::village_layout(self.village_index) else {
            return;
        };
        let base = self.alt;
        let origin = Vec2::new(self.center.x, self.center.y);
        let wood = Block::new(BlockKind::Rock, Rgb::new(126, 86, 52));
        let wood_dark = Block::new(BlockKind::Rock, Rgb::new(82, 54, 34));
        let plaster = Block::new(BlockKind::Rock, Rgb::new(228, 216, 190));
        let roof = Block::new(BlockKind::Rock, Rgb::new(154, 58, 46));
        let slate = Block::new(BlockKind::Rock, Rgb::new(70, 82, 94));
        let stone = Block::new(BlockKind::Rock, Rgb::new(124, 130, 134));
        let glow = Block::new(BlockKind::Rock, Rgb::new(250, 226, 142));
        let net = Block::new(BlockKind::Rock, Rgb::new(196, 178, 128));
        let fish = Block::new(BlockKind::Rock, Rgb::new(186, 206, 214));
        let white = Block::new(BlockKind::Rock, Rgb::new(242, 242, 236));
        let red = Block::new(BlockKind::Rock, Rgb::new(196, 62, 52));
        let mut map: HashMap<Vec3<i32>, Block> = HashMap::new();

        for part in &layout.parts {
            let ox = origin.x + part.offset.0;
            let oy = origin.y + part.offset.1;
            let w = part.size.0 as i32;
            let d = part.size.1 as i32;
            match part.kind {
                ocean_villages::VillagePartKind::Dock => {
                    for x in 0..w + 8 {
                        for y in 0..d {
                            let b = if (x + y) % 2 == 0 { wood } else { wood_dark };
                            map.insert(Vec3::new(ox + x, oy + y, base), b);
                            if x % 5 == 0 && (y == 0 || y == d - 1) {
                                for z in 1..=5 {
                                    map.insert(Vec3::new(ox + x, oy + y, base - z), wood_dark);
                                }
                            }
                        }
                    }
                    for x in [0, w + 7] {
                        for y in [0, d - 1] {
                            map.insert(Vec3::new(ox + x, oy + y, base + 1), wood_dark);
                            map.insert(Vec3::new(ox + x, oy + y, base + 2), glow);
                        }
                    }
                },
                ocean_villages::VillagePartKind::House => {
                    Self::set_box(&mut map, ox, oy, base + 1, w, d, 5, plaster, roof, true);
                    map.insert(Vec3::new(ox + w / 2, oy, base + 1), wood_dark);
                    map.insert(Vec3::new(ox + w / 2, oy + d - 1, base + 3), glow);
                    map.insert(Vec3::new(ox + 1, oy, base + 3), glow);
                    for x in 0..w {
                        for y in 0..d {
                            map.insert(Vec3::new(ox + x, oy + y, base), stone);
                        }
                    }
                },
                ocean_villages::VillagePartKind::FishMarket => {
                    for x in 0..w {
                        for y in 0..d {
                            map.insert(Vec3::new(ox + x, oy + y, base), stone);
                        }
                    }
                    for (px, py) in [(0, 0), (w - 1, 0), (0, d - 1), (w - 1, d - 1)] {
                        for z in 1..=4 {
                            map.insert(Vec3::new(ox + px, oy + py, base + z), wood_dark);
                        }
                    }
                    for x in 0..w {
                        for y in 0..d {
                            let stripe = (x / 2 + y / 2) % 2 == 0;
                            map.insert(Vec3::new(ox + x, oy + y, base + 5), if stripe { red } else { white });
                        }
                    }
                    for x in 1..w - 1 {
                        map.insert(Vec3::new(ox + x, oy + 1, base + 1), wood);
                        map.insert(Vec3::new(ox + x, oy + 1, base + 2), if x % 2 == 0 { fish } else { net });
                    }
                },
                ocean_villages::VillagePartKind::NetRack => {
                    for x in 0..w {
                        map.insert(Vec3::new(ox + x, oy, base + 1), net);
                        if x % 2 == 0 {
                            map.insert(Vec3::new(ox + x, oy, base + 2), wood_dark);
                            map.insert(Vec3::new(ox + x, oy + d - 1, base + 1), net);
                        }
                    }
                },
                ocean_villages::VillagePartKind::DryingRack => {
                    for x in 0..w {
                        map.insert(Vec3::new(ox + x, oy, base + 3), wood_dark);
                        if x % 2 == 1 {
                            map.insert(Vec3::new(ox + x, oy, base + 2), fish);
                            map.insert(Vec3::new(ox + x, oy, base + 1), fish);
                        }
                    }
                    map.insert(Vec3::new(ox, oy, base + 1), wood_dark);
                    map.insert(Vec3::new(ox, oy, base + 2), wood_dark);
                    map.insert(Vec3::new(ox, oy, base + 3), wood_dark);
                    map.insert(Vec3::new(ox + w - 1, oy, base + 1), wood_dark);
                    map.insert(Vec3::new(ox + w - 1, oy, base + 2), wood_dark);
                    map.insert(Vec3::new(ox + w - 1, oy, base + 3), wood_dark);
                },
                ocean_villages::VillagePartKind::Lighthouse => {
                    for x in 0..w {
                        for y in 0..d {
                            for z in 1..=14 {
                                let c = x - w / 2;
                                let e = y - d / 2;
                                if c * c + e * e <= 6 {
                                    let band = (z / 4) % 2 == 0;
                                    let b = if z >= 12 {
                                        glow
                                    } else if band {
                                        white
                                    } else {
                                        red
                                    };
                                    map.insert(Vec3::new(ox + x, oy + y, base + z), b);
                                }
                            }
                        }
                    }
                    for x in 0..w {
                        for y in 0..d {
                            map.insert(Vec3::new(ox + x, oy + y, base + 15), slate);
                        }
                    }
                },
                ocean_villages::VillagePartKind::Warehouse => {
                    for x in 0..w {
                        for y in 0..d {
                            map.insert(Vec3::new(ox + x, oy + y, base), stone);
                        }
                    }
                    Self::set_box(&mut map, ox, oy, base + 1, w, d, 7, wood, slate, true);
                    // Big double door and stacked crates.
                    for z in 1..=4 {
                        for x in [w / 2 - 1, w / 2] {
                            map.insert(Vec3::new(ox + x, oy, base + z), wood_dark);
                        }
                    }
                    for x in 1..w - 1 {
                        map.insert(Vec3::new(ox + x, oy + 1, base + 1), wood_dark);
                        if x % 2 == 0 {
                            map.insert(Vec3::new(ox + x, oy + 1, base + 2), wood);
                        }
                    }
                    for (cx, cy, ch) in [(2, 2, 3), (3, 2, 2), (6, 3, 3), (w - 3, d - 3, 2)] {
                        for z in 1..=ch {
                            map.insert(Vec3::new(ox + cx, oy + cy, base + z), wood_dark);
                        }
                    }
                    for x in [1, w - 2] {
                        map.insert(Vec3::new(ox + x, oy + 1, base + 4), glow);
                    }
                },
                ocean_villages::VillagePartKind::GuildHall => {
                    for x in 0..w {
                        for y in 0..d {
                            map.insert(Vec3::new(ox + x, oy + y, base), stone);
                        }
                    }
                    Self::set_box(&mut map, ox, oy, base + 1, w, d, 8, plaster, roof, true);
                    for z in 1..=4 {
                        map.insert(Vec3::new(ox + w / 2, oy, base + z), wood_dark);
                    }
                    // Guild sign, counter and lamps.
                    for x in 1..w - 1 {
                        map.insert(Vec3::new(ox + x, oy + 1, base + 1), wood);
                        map.insert(Vec3::new(ox + x, oy + d - 2, base + 5), glow);
                    }
                    map.insert(Vec3::new(ox + w / 2, oy - 1, base + 5), glow);
                    map.insert(Vec3::new(ox + w / 2 - 1, oy - 1, base + 5), net);
                    map.insert(Vec3::new(ox + w / 2 + 1, oy - 1, base + 5), net);
                },
                ocean_villages::VillagePartKind::ShipwrightYard => {
                    for x in 0..w {
                        for y in 0..d {
                            map.insert(Vec3::new(ox + x, oy + y, base), stone);
                        }
                    }
                    // Open boat frame under construction and a crane.
                    for x in 2..w - 2 {
                        map.insert(Vec3::new(ox + x, oy + d / 2, base + 1), wood_dark);
                        if x == 2 || x == w - 3 {
                            for z in 2..=4 {
                                map.insert(Vec3::new(ox + x, oy + d / 2, base + z), wood);
                            }
                        }
                    }
                    for z in 1..=9 {
                        map.insert(Vec3::new(ox + w - 2, oy + 1, base + z), wood_dark);
                    }
                    for x in (w / 2)..=(w - 2) {
                        map.insert(Vec3::new(ox + x, oy + 1, base + 9), wood_dark);
                    }
                    map.insert(Vec3::new(ox + w / 2, oy + 1, base + 8), glow);
                    for (px, py) in [(0, 0), (w - 1, 0), (0, d - 1), (w - 1, d - 1)] {
                        map.insert(Vec3::new(ox + px, oy + py, base + 1), glow);
                    }
                },
                ocean_villages::VillagePartKind::MarketStall => {
                    for x in 0..w {
                        for y in 0..d {
                            map.insert(Vec3::new(ox + x, oy + y, base), stone);
                            if y == 0 || y == 2 {
                                let stripe = (x / 2) % 2 == 0;
                                map.insert(Vec3::new(ox + x, oy + y, base + 4), if stripe { red } else { white });
                            }
                        }
                    }
                    for (px, py) in [(0, 0), (w - 1, 0), (0, d - 1), (w - 1, d - 1)] {
                        for z in 1..=3 {
                            map.insert(Vec3::new(ox + px, oy + py, base + z), wood_dark);
                        }
                    }
                    for x in 1..w - 1 {
                        map.insert(Vec3::new(ox + x, oy + 1, base + 1), wood);
                        map.insert(Vec3::new(ox + x, oy + 1, base + 2), if x % 2 == 0 { fish } else { net });
                    }
                },
                ocean_villages::VillagePartKind::TownHouse => {
                    Self::set_box(&mut map, ox, oy, base + 1, w, d, 6, plaster, roof, true);
                    for x in 0..w {
                        for y in 0..d {
                            map.insert(Vec3::new(ox + x, oy + y, base), stone);
                        }
                    }
                    for z in 1..=3 {
                        map.insert(Vec3::new(ox + w / 2, oy, base + z), wood_dark);
                    }
                    map.insert(Vec3::new(ox + 1, oy, base + 4), glow);
                    map.insert(Vec3::new(ox + w - 2, oy, base + 4), glow);
                },
                ocean_villages::VillagePartKind::Path => {
                    for x in 0..w {
                        for y in 0..d {
                            map.insert(Vec3::new(ox + x, oy + y, base), stone);
                        }
                    }
                    for x in (0..w).step_by(6) {
                        let pos = Vec3::new(ox + x, oy, base + 1);
                        map.entry(pos).or_insert(glow);
                    }
                },
            }
        }
        let map = std::sync::Arc::new(map);
        let min = Vec3::new(origin.x - 24, origin.y - 16, base - 10);
        let max = Vec3::new(origin.x + 36, origin.y + 16, base + 18);
        painter
            .aabb(Aabb { min, max })
            .fill(Fill::Sampling(std::sync::Arc::new(move |pos: Vec3<i32>| {
                map.get(&pos).copied()
            })));

        let mut rng = rand::rng();
        for (i, worker) in ocean_villages::villages()
            .get(self.village_index)
            .map(|v| v.workers.as_slice())
            .unwrap_or(&[])
            .iter()
            .enumerate()
        {
            let slot = layout.workers.get(i).copied();
            let (dx, dy) = slot.map_or((0, 0), |s| s.offset);
            let pos = Vec3::new(
                (origin.x + dx) as f32 + 0.5,
                (origin.y + dy) as f32 + 0.5,
                base as f32 + 1.05,
            );
            let mut info = EntityInfo::at(pos)
                .with_asset_expect(&worker.entity, &mut rng, None)
                .with_name(Content::Plain(worker.name.clone()));
            info.overworld_art = Some(worker.id.clone());
            painter.spawn(info);
        }
        // Port staff from the port city roster stand at their workplace.
        let port_idx = self.village_index % ocean_round5::PORT_COUNT;
        let port = &ocean_round5::PORTS[port_idx];
        let staff_spots = [
            (port.names[0], (18, -2)),  // Harbour Master at the dock
            (port.names[1], (9, -4)),   // Market trader with the stalls
            (port.names[2], (8, -11)),  // Fishing Guild master at the hall
            (port.names[3], (25, 10)),  // Shipwright at the yard
        ];
        let base_entity = ocean_villages::villages()
            .get(self.village_index)
            .and_then(|v| v.workers.first())
            .map(|w| w.entity.clone())
            .unwrap_or_else(|| "common.entity.ocean_villages.coralreach_fisher".to_string());
        for (i, (name, (dx, dy))) in staff_spots.iter().enumerate() {
            let pos = Vec3::new(
                origin.x as f32 + *dx as f32 + 0.5,
                origin.y as f32 + *dy as f32 + 0.5,
                base as f32 + 1.05,
            );
            let mut info = EntityInfo::at(pos)
                .with_asset_expect(&base_entity, &mut rng, None)
                .with_name(Content::Plain((*name).to_string()));
            info.overworld_art = Some(format!("port_staff_{}_{}", port.id, i));
            painter.spawn(info);
        }
        // Townsfolk who walk around the plaza and streets (moved by the ocean runtime).
        for (i, (name, _role)) in ocean_round6::port_walkers(port_idx).iter().enumerate() {
            let (dx, dy) = ocean_round6::walker_offset(port_idx, i, 0.0);
            let pos = Vec3::new(
                origin.x as f32 + dx,
                origin.y as f32 + dy,
                base as f32 + 1.05,
            );
            let mut info = EntityInfo::at(pos)
                .with_asset_expect(&base_entity, &mut rng, None)
                .with_name(Content::Plain(name.clone()));
            info.overworld_art = Some(format!("port_walker_{}_{}", port_idx, i));
            painter.spawn(info);
        }
        // Market stock chest.
        let market_spot = Vec3::new(origin.x - 1 + 4, origin.y - 11 + 3, base + 1);
        painter.rotated_sprite_with_cfg(
            market_spot,
            SpriteKind::CoralChest,
            0,
            SpriteCfg {
                loot_table: Some("common.loot_tables.ocean.chests.market".to_owned()),
                ..Default::default()
            },
        );
    }
}
