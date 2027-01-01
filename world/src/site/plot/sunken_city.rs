use super::*;
use crate::{CONFIG, util::within_distance};
use common::{
    generation::EntityInfo,
    ocean::{self, SunkenCityLayout},
    terrain::{SpriteCfg, SpriteKind},
};
use hashbrown::HashMap;
use std::sync::Arc;

/// A drowned city placed on the ocean floor. The layout comes from the shared
/// `common::ocean::generate_city` data so the blocks, chests and mob spawns
/// are the same as the headless city data.
pub struct SunkenCity {
    pub(crate) center: Vec2<i32>,
    pub(crate) floor_z: i32,
    pub(crate) city_id: &'static str,
    pub(crate) depth: i32,
    pub(crate) alt: i32,
    pub(crate) variant: u8,
}

impl SunkenCity {
    pub fn generate(
        _land: &Land,
        _rng: &mut impl Rng,
        site: &Site,
        tile_aabr: Aabr<i32>,
        city_id: &'static str,
        variant: u8,
    ) -> Self {
        let bounds = Aabr {
            min: site.tile_wpos(tile_aabr.min),
            max: site.tile_wpos(tile_aabr.max),
        };
        let center = bounds.center();
        let depth = ocean::city_by_id(city_id).map_or(16, |city| city.depth);
        // Sit the city floor on the sea floor at its target depth below sea level.
        let floor_z = CONFIG.sea_level as i32 - depth;
        Self {
            center,
            floor_z,
            city_id,
            depth,
            alt: floor_z,
            variant,
        }
    }

    pub fn layout(&self) -> Option<SunkenCityLayout> {
        ocean::generate_city_variant(self.city_id, self.variant)
    }

    pub fn base_pos(&self, layout: &SunkenCityLayout) -> Vec3<i32> {
        Vec3::new(
            self.center.x - layout.bounds.x / 2,
            self.center.y - layout.bounds.y / 2,
            self.floor_z,
        )
    }
}

impl Structure for SunkenCity {
    #[cfg(feature = "dyn-lib")]
    #[unsafe(export_name = "as_dyn_structure_sunkencity")]
    fn as_dyn_outer(&self) -> Option<(&dyn Structure, &'static str)> {
        Some((Self::as_dyn_impl(self), "as_dyn_structure_sunkencity"))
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
        let Some(layout) = self.layout() else {
            return;
        };
        let base = self.base_pos(&layout);
        let mut block_map: HashMap<Vec3<i32>, &'static str> = HashMap::new();
        for block in &layout.blocks {
            block_map.insert(base + block.pos, block.block);
        }
        let block_map = Arc::new(block_map);
        let min = base;
        let max = base + layout.bounds;
        painter
            .aabb(Aabb { min, max })
            .fill(Fill::Sampling(Arc::new(move |pos: Vec3<i32>| {
                block_map
                    .get(&pos)
                    .and_then(|id| ocean::block_for_id(id))
            })));

        let mut rng = rand::rng();
        for chest in &layout.chests {
            let chest_pos = base + chest.pos;
            let cfg = SpriteCfg {
                loot_table: Some(chest.loot_table.clone()),
                ..Default::default()
            };
            painter.rotated_sprite_with_cfg(chest_pos, SpriteKind::CoralChest, 0, cfg);
        }
        for spawn in &layout.spawns {
            let Some(mob) = ocean::mob_by_id(&spawn.mob_id) else {
                continue;
            };
            let pos = base + spawn.pos;
            let pos = Vec3::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5, pos.z as f32 + 0.05);
            painter.spawn(
                EntityInfo::at(pos)
                    .with_asset_expect(&mob.entity, &mut rng, None)
                    .with_scale(mob.scale),
            );
        }
        // Lit brazier markers make the braziers easy to read from a distance.
        for brazier in &layout.braziers {
            painter.sprite(base + *brazier, SpriteKind::SeashellLantern);
        }
        // The deep city wakes its Leviathan guardian in its arena.
        if self.city_id == "abyssal_city" {
            let boss_pos = layout
                .arena
                .as_ref()
                .map(|arena| arena.leviathan_spawn)
                .or_else(|| {
                    layout
                        .room("inner_sanctum")
                        .map(|room| room.origin + Vec3::new(room.size.x / 2, room.size.y / 2, 2))
                })
                .unwrap_or(Vec3::new(layout.bounds.x / 2, layout.bounds.y / 2, 2));
            let pos = base + boss_pos;
            let pos = Vec3::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5, pos.z as f32 + 0.1);
            if let Some(boss) = ocean::ocean_bosses_boss("leviathan") {
                let mut info = EntityInfo::at(pos)
                    .with_asset_expect(&boss.entity, &mut rng, None)
                    .with_scale(boss.scale);
                info.overworld_art = Some(boss.id.clone());
                painter.spawn(info);
            }
        }
        // Leave a small glowing marker on the city gate so divers can find it.
        let gate = base + Vec3::new(layout.bounds.x / 2, 2, 2);
        painter.sprite(gate, SpriteKind::SeashellLantern);
    }
}
