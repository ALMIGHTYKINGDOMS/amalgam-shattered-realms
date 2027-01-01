//! Dungeon generator for the realm dungeons.
//!
//! Dungeons range from Small to Huge (3, 10, 20, 50 and 200 floors).
//! Every realm gets one generated dungeon, placed near its delve site. The
//! size and floor count come from the dungeon's distance from spawn and the
//! realm tier, so the far lands hold the Huge dungeons. Each floor has 3 to 6
//! stocked rooms around a stairwell, a way back up, a stairway down (except
//! the boss floor), realm blocks, a light source and a chest per room purpose.
//! Every tenth floor adds a mini-boss and better loot; the bottom floor holds
//! the realm's story boss and a big chest. Floors are built one at a time and
//! only load when a player gets near that floor's stairs.

use std::collections::{BTreeSet, HashMap};

use common::{
    bosses::{BOSSES, BossDef, BossKind, REALM_HEARTHWAKE, RealmDef, realm_def},
    calendar::Calendar,
    comp::Content,
    delves::{
        DELVES, DUNGEON_FLOOR_HEIGHT, DUNGEON_MINI_BOSS_EVERY, DUNGEONS, DelveDef, DungeonDef,
        DungeonSize, FloorLayoutKind, delve_block_set, delve_for_realm, delve_mobs,
        delve_mob_drops, dungeon_depth_scaling, dungeon_floor, dungeon_floor_count,
        dungeon_loot_tier,
    },
    generation::{EntityInfo, EntitySpawn},
    lottery::LootSpec,
    map::{Marker, MarkerKind},
    resources::TimeOfDay,
    realm_blocks,
    terrain::{Block, BlockKind, SpriteKind},
};
use rand::Rng;
use vek::{Rgb, Vec2, Vec3};

use crate::Canvas;

/// One dungeon per delve site: ten Hearthwake biome delves and one site
/// for each of the other nine realms.
pub const DUNGEON_COUNT: usize = 19;
/// Rooms are 11 wide and 9 deep inside the walls.
pub const ROOM_HALF_X: i32 = 5;
pub const ROOM_HALF_Y: i32 = 4;
/// Room spacing in the 3-column snake grid.
pub const ROOM_PITCH_X: i32 = 17;
pub const ROOM_PITCH_Y: i32 = 15;
/// Interior room height: air from floor_z + 1 through floor_z + 5.
pub const ROOM_AIR_HEIGHT: i32 = 5;
/// Ceiling and wall top sit at floor_z + 6.
pub const CEILING_OFFSET: i32 = 6;
/// Stairwell centre, local to the dungeon origin, west of room 0.
pub const STAIRWELL_CENTER: Vec2<i32> = Vec2::new(-14, 0);
/// Stairwell interior half extent and outer wall half extent.
pub const STAIRWELL_HALF: i32 = 2;
pub const STAIRWELL_OUTER: i32 = 3;
/// Fixed footprint of a 6-room dungeon plus its stairwell.
pub const FOOTPRINT_MIN: Vec2<i32> = Vec2::new(-20, -8);
pub const FOOTPRINT_MAX: Vec2<i32> = Vec2::new(42, 26);

/// Purpose for one generated room. Each purpose also selects a chest table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoomPurpose {
    Entrance,
    Corridor,
    Hall,
    Treasure,
    Library,
    Crypt,
    Prison,
    Shrine,
    BossGate,
}

impl RoomPurpose {
    pub const ALL: [RoomPurpose; 9] = [
        RoomPurpose::Entrance,
        RoomPurpose::Corridor,
        RoomPurpose::Hall,
        RoomPurpose::Treasure,
        RoomPurpose::Library,
        RoomPurpose::Crypt,
        RoomPurpose::Prison,
        RoomPurpose::Shrine,
        RoomPurpose::BossGate,
    ];

    pub fn id(self) -> &'static str {
        match self {
            RoomPurpose::Entrance => "entrance",
            RoomPurpose::Corridor => "corridor",
            RoomPurpose::Hall => "hall",
            RoomPurpose::Treasure => "treasure",
            RoomPurpose::Library => "library",
            RoomPurpose::Crypt => "crypt",
            RoomPurpose::Prison => "prison",
            RoomPurpose::Shrine => "shrine",
            RoomPurpose::BossGate => "boss_gate",
        }
    }

    /// Existing loot table used for a chest in a room of this purpose.
    pub fn chest_table(self) -> &'static str {
        match self {
            RoomPurpose::Entrance => "common.loot_tables.dungeon.cultist.chest",
            RoomPurpose::Corridor => "common.loot_tables.dungeon.adlet.chest",
            RoomPurpose::Hall => "common.loot_tables.dungeon.gnarling.chest",
            RoomPurpose::Treasure => "common.loot_tables.dungeon.myrmidon.chest",
            RoomPurpose::Library => "common.loot_tables.dungeon.haniwa.chest",
            RoomPurpose::Crypt => "common.loot_tables.dungeon.sahagin.chest",
            RoomPurpose::Prison => "common.loot_tables.dungeon.sahagin.key_chest",
            RoomPurpose::Shrine => "common.loot_tables.dungeon.vampire.miniboss",
            RoomPurpose::BossGate => "common.loot_tables.dungeon.myrmidon.chest",
        }
    }
}

/// Human-readable size name used in map labels.
pub fn dungeon_size_label(size: DungeonSize) -> &'static str {
    match size {
        DungeonSize::Small => "Small",
        DungeonSize::Medium => "Medium",
        DungeonSize::Large => "Large",
        DungeonSize::Huge => "Huge",
    }
}

/// Realm block palette used by a dungeon floor. Every block comes from the
/// realm's own palette or generated realm block set, never plain overworld
/// stone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DungeonPalette {
    pub floor: Block,
    pub stone: Block,
    pub dark: Block,
    pub accent: Block,
    pub wood: Block,
    pub glow: Block,
    pub ruin: Block,
}

impl DungeonPalette {
    pub fn contains(self, block: Block) -> bool {
        let kinds = [
            self.floor,
            self.stone,
            self.dark,
            self.accent,
            self.wood,
            self.glow,
            self.ruin,
        ];
        kinds.iter().any(|candidate| candidate == &block)
    }
}

fn rgb(color: [u8; 3]) -> Rgb<u8> { Rgb::new(color[0], color[1], color[2]) }

fn find_realm_block(
    realm_id: &str,
    material: Option<&str>,
    shape: &str,
    finish: &str,
    glows: Option<bool>,
) -> Option<Block> {
    let content = realm_blocks::realm_content(realm_id)?;
    content
        .blocks
        .blocks
        .iter()
        .find(|def| {
            material.is_none_or(|mat| def.material == mat)
                && def.shape == shape
                && def.finish == finish
                && glows.is_none_or(|glow| def.glows == glow)
        })
        .map(realm_blocks::block_from_def)
}

/// Realm block palette for a realm. Realms with generated block sets use those
/// blocks directly; the other realms use their palette on realm block kinds.
pub fn dungeon_palette(realm_name: &str) -> DungeonPalette {
    let realm = realm_def(realm_name).expect("dungeon realm must exist");
    let delve = delve_for_realm(realm_name).expect("every dungeon realm has a delve site");
    let set = delve_block_set(delve);
    let generated = realm_blocks::realm_content(realm.id);

    if generated.is_some() {
        let any_glow = generated
            .and_then(|content| {
                content
                    .blocks
                    .blocks
                    .iter()
                    .find(|def| def.glows)
                    .map(realm_blocks::block_from_def)
            })
            .unwrap_or_else(|| Block::new(BlockKind::GlowingRealmBlock, rgb(set.glow)));
        DungeonPalette {
            floor: find_realm_block(realm.id, None, "tile", "polished", Some(false))
                .unwrap_or_else(|| Block::new(BlockKind::RealmBlock, rgb(set.floor))),
            stone: find_realm_block(realm.id, None, "block", "smooth", Some(false))
                .unwrap_or_else(|| Block::new(BlockKind::RealmBlock, rgb(set.stone))),
            dark: find_realm_block(realm.id, None, "block", "weathered", Some(false))
                .unwrap_or_else(|| Block::new(BlockKind::RealmBlock, rgb(set.dark))),
            accent: find_realm_block(realm.id, None, "pillar", "carved", Some(false))
                .unwrap_or_else(|| Block::new(BlockKind::RealmBlock, rgb(set.accent))),
            wood: find_realm_block(realm.id, Some("oak"), "beam", "smooth", Some(false))
                .unwrap_or_else(|| Block::new(BlockKind::RealmBlock, rgb(set.wood))),
            glow: any_glow,
            ruin: find_realm_block(realm.id, None, "wall", "raw", Some(false))
                .unwrap_or_else(|| Block::new(BlockKind::RealmBlock, rgb(set.ruin))),
        }
    } else {
        DungeonPalette {
            floor: Block::new(BlockKind::Rock, rgb(set.floor)),
            stone: Block::new(BlockKind::Rock, rgb(set.stone)),
            dark: Block::new(BlockKind::Rock, rgb(set.dark)),
            accent: Block::new(BlockKind::Rock, rgb(set.accent)),
            wood: Block::new(BlockKind::Rock, rgb(set.wood)),
            glow: Block::new(BlockKind::GlowingRock, rgb(set.glow)),
            ruin: Block::new(BlockKind::Rock, rgb(set.ruin)),
        }
    }
}

/// How a dungeon boss dies on the last floor: the body falls, its loot
/// table drops, the big chest opens, and the realm key item drops where the
/// boss stood.
#[derive(Clone, Debug, PartialEq)]
pub struct DungeonBossDeathPlan {
    pub dungeon_id: &'static str,
    pub delve_id: &'static str,
    pub realm: &'static str,
    pub floor: usize,
    pub total_floors: usize,
    pub body_falls: bool,
    pub key_item: &'static str,
    pub key_drop_pos: Vec3<f32>,
    pub loot_table: &'static str,
    pub loot_drop_pos: Vec3<f32>,
    pub big_chest_pos: Option<Vec3<i32>>,
    pub big_chest_opens: bool,
}

/// One planned dungeon. The def is a copy of the realm's base row with its
/// floor count chosen for this world generation.
#[derive(Clone, Debug)]
pub struct DungeonInstance {
    pub index: usize,
    pub def: DungeonDef,
    pub realm: &'static RealmDef,
    pub site_pos: Vec2<i32>,
    pub origin: Vec2<i32>,
    pub entrance_pos: Vec2<i32>,
    pub spawn_distance: f32,
    pub size_rank: usize,
}

impl DungeonInstance {
    pub fn total_floors(&self) -> usize { dungeon_floor_count(&self.def) }

    pub fn boss(&self) -> &'static BossDef {
        if self.def.realm == REALM_HEARTHWAKE
            && self.total_floors() == 50
            && let Some(boss) = BOSSES.iter().find(|boss| boss.id == "forge_heart_warden")
        {
            return boss;
        }
        realm_boss(self.def.realm)
    }

    pub fn mini_boss(&self, floor: usize) -> Option<&'static BossDef> {
        if floor == 0 || floor % DUNGEON_MINI_BOSS_EVERY != 0 {
            return None;
        }
        let rows: Vec<&'static BossDef> = BOSSES
            .iter()
            .filter(|boss| boss.realm == self.def.realm && boss.kind == BossKind::MiniBoss)
            .collect();
        if rows.is_empty() {
            return None;
        }
        let index = ((floor / DUNGEON_MINI_BOSS_EVERY).saturating_sub(1) + self.index) % rows.len();
        Some(rows[index])
    }

    /// Death plan for the boss of the bottom floor. Returns None for a floor
    /// that is not a boss floor.
    pub fn boss_death_plan(
        &self,
        floor: usize,
        surface_z: i32,
        death_pos: Vec3<f32>,
    ) -> Option<DungeonBossDeathPlan> {
        let layout = dungeon_floor_layout(self, floor, surface_z)?;
        if !layout.is_boss_floor {
            return None;
        }
        let boss_spawn = layout
            .spawns
            .iter()
            .find(|spawn| spawn.kind == DungeonSpawnKind::Boss)?;
        Some(DungeonBossDeathPlan {
            dungeon_id: self.def.id,
            delve_id: self.def.delve_id,
            realm: self.def.realm,
            floor,
            total_floors: layout.total_floors,
            body_falls: true,
            key_item: common::delves::dungeon_boss_key_item(self.def.realm),
            key_drop_pos: boss_spawn.pos,
            loot_table: boss_spawn.loot_table.unwrap_or(self.boss().loot_table),
            loot_drop_pos: death_pos,
            big_chest_pos: layout.big_chest_pos,
            big_chest_opens: layout.has_big_chest && layout.big_chest_pos.is_some(),
        })
    }
}

/// Deterministic dungeon plan for one world seed.
#[derive(Clone, Debug, Default)]
pub struct DungeonPlan {
    pub dungeons: Vec<DungeonInstance>,
}

impl DungeonPlan {
    /// Map marker for one dungeon entrance. The label shows the dungeon size
    /// and its floor count.
    pub fn entrance_marker(&self, instance: &DungeonInstance) -> Marker {
        Marker::at(instance.entrance_pos.as_())
            .with_id(("dungeon", instance.def.id))
            .with_kind(MarkerKind::Delve)
            .with_label(Content::Plain(format!(
                "{} - {} ({} floors)",
                instance.def.name,
                dungeon_size_label(instance.def.size),
                instance.total_floors()
            )))
            .with_desc(Content::Plain(format!(
                "{} dungeon in {}. Boss: {}.",
                instance.def.size.id(),
                instance.realm.name,
                instance.boss().name
            )))
            .with_quest_flag(true)
    }

    /// All dungeon entrance markers, labelled with their size.
    pub fn markers(&self) -> Vec<Marker> {
        self.dungeons
            .iter()
            .map(|instance| self.entrance_marker(instance))
            .collect()
    }

    /// Entrance markers for dungeons the player has found.
    pub fn markers_for_discovery(&self, discovery: &DungeonDiscovery) -> Vec<Marker> {
        self.dungeons
            .iter()
            .filter(|instance| discovery.is_found(instance))
            .map(|instance| {
                self.entrance_marker(instance)
                    .with_desc(Content::Plain(format!(
                        "Found entrance. {} dungeon in {}. Boss: {}.",
                        instance.def.size.id(),
                        instance.realm.name,
                        instance.boss().name
                    )))
            })
            .collect()
    }

    pub fn near(&self, wpos: Vec2<i32>, radius: i32) -> Option<&DungeonInstance> {
        self.dungeons.iter().find(|instance| {
            (instance.entrance_pos - wpos).map(i64::from).magnitude_squared()
                <= i64::from(radius) * i64::from(radius)
        })
    }

    /// Find the dungeon death plan for a boss that died at `death_pos`. The
    /// floor depth sets the surface height so the plan matches the built
    /// final floor and its big chest.
    pub fn boss_death_at(&self, death_pos: Vec3<f32>) -> Option<DungeonBossDeathPlan> {
        let instance = self
            .dungeons
            .iter()
            .filter(|instance| {
                let dx = instance.origin.x as f32 - death_pos.x;
                let dy = instance.origin.y as f32 - death_pos.y;
                dx * dx + dy * dy <= 256.0 * 256.0
            })
            .min_by(|a, b| {
                let da = (a.origin.x as f32 - death_pos.x).powi(2)
                    + (a.origin.y as f32 - death_pos.y).powi(2);
                let db = (b.origin.x as f32 - death_pos.x).powi(2)
                    + (b.origin.y as f32 - death_pos.y).powi(2);
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })?;
        let floor = instance.total_floors();
        let base_floor_z = death_pos.z.round() as i32 - 1;
        let base_surface = base_floor_z + DUNGEON_FLOOR_HEIGHT * floor as i32;
        let mut best: Option<DungeonBossDeathPlan> = None;
        for dz in -2..=2 {
            let Some(plan) = instance.boss_death_plan(floor, base_surface + dz, death_pos) else {
                continue;
            };
            let error = (plan.key_drop_pos.z - death_pos.z).abs();
            let best_error = best
                .as_ref()
                .map(|p| (p.key_drop_pos.z - death_pos.z).abs())
                .unwrap_or(f32::INFINITY);
            if error < best_error {
                best = Some(plan);
            }
        }
        best
    }
}

/// Tracks which dungeon entrances a player has found. A found entrance is
/// marked on the map with its size.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DungeonDiscovery {
    found: BTreeSet<&'static str>,
}

impl DungeonDiscovery {
    pub fn new() -> Self { Self::default() }

    pub fn is_empty(&self) -> bool { self.found.is_empty() }

    pub fn len(&self) -> usize { self.found.len() }

    pub fn is_found(&self, instance: &DungeonInstance) -> bool {
        self.found.contains(instance.def.id)
    }

    /// Mark every dungeon whose entrance is within `radius` of `wpos`.
    /// Returns the indices of newly found dungeons.
    pub fn discover_near(&mut self, plan: &DungeonPlan, wpos: Vec2<i32>, radius: i32) -> Vec<usize> {
        let radius_sq = i64::from(radius.max(0)) * i64::from(radius.max(0));
        let mut found = Vec::new();
        for (index, instance) in plan.dungeons.iter().enumerate() {
            let distance_sq = (instance.entrance_pos - wpos)
                .map(i64::from)
                .magnitude_squared();
            if distance_sq <= radius_sq && self.found.insert(instance.def.id) {
                found.push(index);
            }
        }
        found
    }

    /// Map markers for found entrances only.
    pub fn markers(&self, plan: &DungeonPlan) -> Vec<Marker> {
        plan.markers_for_discovery(self)
    }
}

fn hash_seed(seed: u32, extra: u32) -> u32 {
    let mut x = seed ^ extra.wrapping_mul(0x9e37_79b9);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

fn realm_boss(realm_name: &str) -> &'static BossDef {
    BOSSES
        .iter()
        .find(|boss| boss.realm == realm_name && boss.kind == BossKind::StoryBoss)
        .or_else(|| BOSSES.iter().find(|boss| boss.realm == realm_name))
        .expect("every dungeon realm has a boss")
}

/// Size and floor count for a dungeon rank. The rank is sorted by distance
/// from spawn plus realm tier, so near, low-tier regions get small dungeons
/// and far, high-tier regions get deeper ones.
pub fn floors_for_rank(rank: usize, total: usize) -> (DungeonSize, usize) {
    let total = total.max(1);
    let small_cut = (total * 20 / 100).max(1);
    let medium10_cut = (total * 50 / 100).max(small_cut + 1);
    let medium20_cut = (total * 70 / 100).max(medium10_cut + 1);
    let large_cut = (total * 90 / 100).max(medium20_cut + 1);
    if rank < small_cut {
        (DungeonSize::Small, 3)
    } else if rank < medium10_cut {
        (DungeonSize::Medium, 10)
    } else if rank < medium20_cut {
        (DungeonSize::Medium, 20)
    } else if rank < large_cut {
        (DungeonSize::Large, 50)
    } else {
        (DungeonSize::Huge, 200)
    }
}

fn base_def_for(
    realm_name: &str,
    delve_id: &'static str,
    size: DungeonSize,
    floors: usize,
) -> DungeonDef {
    // Each delve site hosts its own dungeon row, so ten Hearthwake biome
    // sites keep ten distinct names, themes and loot focuses.
    let site_rows: Vec<&'static DungeonDef> = DUNGEONS
        .iter()
        .filter(|def| def.realm == realm_name && def.delve_id == delve_id)
        .collect();
    let base = site_rows
        .iter()
        .min_by_key(|def| (def.floors as i32 - floors as i32).abs())
        .copied()
        .or_else(|| {
            DUNGEONS
                .iter()
                .filter(|def| def.realm == realm_name && def.size == size)
                .min_by_key(|def| (def.floors as i32 - floors as i32).abs())
        })
        .or_else(|| DUNGEONS.iter().find(|def| def.realm == realm_name))
        .expect("every realm has dungeon rows");
    let mut def = *base;
    def.delve_id = delve_id;
    def.size = size;
    def.floors = floors;
    def
}

fn aabb(origin: Vec2<i32>) -> (Vec2<i32>, Vec2<i32>) {
    (origin + FOOTPRINT_MIN, origin + FOOTPRINT_MAX)
}

fn aabbs_overlap(a: (Vec2<i32>, Vec2<i32>), b: (Vec2<i32>, Vec2<i32>)) -> bool {
    a.0.x < b.1.x && a.1.x > b.0.x && a.0.y < b.1.y && a.1.y > b.0.y
}

fn place_origin(site: Vec2<i32>, placed: &[(Vec2<i32>, Vec2<i32>)]) -> Vec2<i32> {
    let offsets = [
        Vec2::new(0, 0),
        Vec2::new(64, 0),
        Vec2::new(-64, 0),
        Vec2::new(0, 64),
        Vec2::new(0, -64),
        Vec2::new(64, 64),
        Vec2::new(-64, 64),
        Vec2::new(64, -64),
        Vec2::new(-64, -64),
        Vec2::new(128, 0),
        Vec2::new(-128, 0),
        Vec2::new(0, 128),
        Vec2::new(0, -128),
        Vec2::new(128, 128),
        Vec2::new(-128, 128),
        Vec2::new(128, -128),
        Vec2::new(-128, -128),
        Vec2::new(192, 0),
        Vec2::new(-192, 0),
        Vec2::new(0, 192),
        Vec2::new(0, -192),
        Vec2::new(192, 192),
        Vec2::new(-192, 192),
        Vec2::new(192, -192),
        Vec2::new(-192, -192),
    ];
    for offset in offsets {
        let candidate = site + offset;
        if candidate.x < 32 || candidate.y < 32 {
            continue;
        }
        let bounds = aabb(candidate);
        if !placed.iter().any(|other| aabbs_overlap(bounds, *other)) {
            return candidate;
        }
    }
    // Deterministic far fallback if every ring is full.
    site + Vec2::new(256 + placed.len() as i32 * 96, 256)
}

/// Plan ten realm dungeons for a seed. The spawn anchor decides the rank used
/// to choose each dungeon's size and floor count.
pub fn plan_dungeons(seed: u32, spawn_wpos: Vec2<i32>) -> DungeonPlan {
    let mut rows: Vec<(&'static RealmDef, &'static DelveDef, f32)> = DELVES
        .iter()
        .filter_map(|delve| {
            let realm = realm_def(delve.realm)?;
            let site = Vec2::new(delve.site_pos[0], delve.site_pos[1]);
            let distance = (site - spawn_wpos).map(f64::from).magnitude() as f32;
            // Distance from spawn plus realm tier decides the size rank.
            let score = distance + realm.tier as f32 * 2.0;
            Some((realm, delve, score))
        })
        .collect();
    rows.truncate(DUNGEON_COUNT);
    rows.sort_by(|a, b| {
        a.2.partial_cmp(&b.2)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.1.id.cmp(b.1.id))
    });

    let total = rows.len();
    let mut placed: Vec<(Vec2<i32>, Vec2<i32>)> = Vec::new();
    let mut dungeons = Vec::with_capacity(total);
    for (rank, (realm, delve, score)) in rows.into_iter().enumerate() {
        let (mut size, mut floors) = floors_for_rank(rank, total);
        // Hearthwake's ten biome delves use their own tiers: 3, 10, 20, 50
        // and 200 floors, so every tier is present in every world.
        if realm.name == REALM_HEARTHWAKE
            && let Some(row) = DUNGEONS
                .iter()
                .find(|def| def.realm == realm.name && def.delve_id == delve.id)
        {
            size = row.size;
            floors = row.floors;
        }
        let def = base_def_for(realm.name, delve.id, size, floors);
        let site = Vec2::new(delve.site_pos[0], delve.site_pos[1]);
        let origin = place_origin(site, &placed);
        placed.push(aabb(origin));
        let entrance_pos = origin + STAIRWELL_CENTER;
        dungeons.push(DungeonInstance {
            index: rank,
            def,
            realm,
            site_pos: site,
            origin,
            entrance_pos,
            spawn_distance: score,
            size_rank: rank,
        });
    }
    // Seeded tiebreak jitter only changes non-size decoration; keep order stable
    // and make sure every plan sees the seed in its dungeon order.
    let seed_shift = hash_seed(seed, 0xD06E) as usize % total.max(1);
    if seed_shift != 0 && dungeons.len() > 1 {
        dungeons.rotate_left(seed_shift);
    }
    for (index, instance) in dungeons.iter_mut().enumerate() {
        instance.index = index;
    }
    DungeonPlan { dungeons }
}

/// One room on a generated floor.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomPlan {
    pub index: usize,
    pub purpose: RoomPurpose,
    pub center: Vec2<i32>,
    pub min: Vec2<i32>,
    pub max: Vec2<i32>,
    pub chest_pos: Vec3<i32>,
    pub chest_sprite: SpriteKind,
    pub chest_table: &'static str,
    pub light_positions: Vec<Vec3<i32>>,
}

/// One planned entity spawn on a floor.
#[derive(Clone, Debug, PartialEq)]
pub struct DungeonSpawn {
    pub pos: Vec3<f32>,
    pub kind: DungeonSpawnKind,
    pub asset: &'static str,
    pub name: &'static str,
    pub level: u16,
    pub scale: f32,
    pub loot_table: Option<&'static str>,
    pub drops: Vec<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DungeonSpawnKind {
    Mob,
    Elite,
    MiniBoss,
    Boss,
}

/// Fully planned floor: rooms, purposes, stairs, light, chests and spawns.
#[derive(Clone, Debug)]
pub struct DungeonFloorLayout {
    pub dungeon_index: usize,
    pub floor: usize,
    pub total_floors: usize,
    pub surface_z: i32,
    pub floor_z: i32,
    pub layout: FloorLayoutKind,
    pub rooms: Vec<RoomPlan>,
    pub doors: Vec<Vec3<i32>>,
    pub stairs_up: Vec3<i32>,
    pub stairs_down: Option<Vec3<i32>>,
    pub stairs_up_blocks: Vec<Vec3<i32>>,
    pub stairs_down_blocks: Vec<Vec3<i32>>,
    pub is_boss_floor: bool,
    pub has_mini_boss: bool,
    pub has_big_chest: bool,
    pub big_chest_pos: Option<Vec3<i32>>,
    pub light_positions: Vec<Vec3<i32>>,
    pub spawns: Vec<DungeonSpawn>,
}

fn room_centers_local(rooms: usize) -> Vec<Vec2<i32>> {
    let cols = rooms.min(3);
    (0..rooms)
        .map(|i| {
            let row = i / cols;
            let mut col = i % cols;
            if row % 2 == 1 {
                col = cols - 1 - col;
            }
            Vec2::new(col as i32 * ROOM_PITCH_X, row as i32 * ROOM_PITCH_Y)
        })
        .collect()
}

/// Perimeter path for the 5x5 stairwell, 13 cells from bottom step to top.
fn stair_step_xy(step: usize) -> Vec2<i32> {
    const PATH: [Vec2<i32>; 13] = [
        Vec2::new(-2, -2),
        Vec2::new(-1, -2),
        Vec2::new(0, -2),
        Vec2::new(1, -2),
        Vec2::new(2, -2),
        Vec2::new(2, -1),
        Vec2::new(2, 0),
        Vec2::new(2, 1),
        Vec2::new(2, 2),
        Vec2::new(1, 2),
        Vec2::new(0, 2),
        Vec2::new(-1, 2),
        Vec2::new(-2, 2),
    ];
    PATH[step.min(12)]
}

fn room_purposes(def: &DungeonDef, floor: usize, rooms: usize, is_boss_floor: bool) -> Vec<RoomPurpose> {
    let mut purposes = vec![RoomPurpose::Hall; rooms];
    purposes[0] = RoomPurpose::Entrance;
    let middle = [
        RoomPurpose::Hall,
        RoomPurpose::Treasure,
        RoomPurpose::Library,
        RoomPurpose::Crypt,
        RoomPurpose::Prison,
        RoomPurpose::Shrine,
        RoomPurpose::Corridor,
    ];
    let offset = (hash_seed(
        def.id.bytes().fold(2_166_136_261u32, |acc, b| {
            (acc ^ b as u32).wrapping_mul(16_777_619)
        }),
        (floor as u32).wrapping_mul(31),
    ) as usize)
        % middle.len();
    for (index, purpose) in purposes.iter_mut().enumerate().skip(1) {
        if index == rooms - 1 {
            *purpose = if is_boss_floor {
                RoomPurpose::BossGate
            } else {
                [RoomPurpose::Treasure, RoomPurpose::Shrine, RoomPurpose::Hall]
                    [(offset + floor) % 3]
            };
        } else {
            *purpose = middle[(offset + index) % middle.len()];
        }
    }
    purposes
}

fn chest_sprite_for_floor(floor: usize, big: bool) -> SpriteKind {
    if big {
        return SpriteKind::DungeonChest5;
    }
    match dungeon_loot_tier(floor) % 4 {
        0 => SpriteKind::DungeonChest0,
        1 => SpriteKind::DungeonChest1,
        2 => SpriteKind::DungeonChest2,
        _ => SpriteKind::DungeonChest3,
    }
}

/// Plan one floor of a dungeon.
pub fn dungeon_floor_layout(
    instance: &DungeonInstance,
    floor: usize,
    surface_z: i32,
) -> Option<DungeonFloorLayout> {
    let floor_def = dungeon_floor(&instance.def, floor)?;
    let floor_z = surface_z - DUNGEON_FLOOR_HEIGHT * floor as i32;
    let rooms_local = room_centers_local(floor_def.rooms);
    let purposes = room_purposes(&instance.def, floor, floor_def.rooms, floor_def.is_boss_floor);
    let mut rooms = Vec::with_capacity(floor_def.rooms);
    let mut big_chest_pos = None;

    for (index, (center_local, purpose)) in rooms_local.iter().zip(purposes.iter()).enumerate() {
        let center = instance.origin + *center_local;
        let min = center - Vec2::new(ROOM_HALF_X, ROOM_HALF_Y);
        let max = center + Vec2::new(ROOM_HALF_X, ROOM_HALF_Y);
        let big = floor_def.is_boss_floor && index == floor_def.rooms - 1;
        let chest_pos = if big {
            Vec3::new(center.x - ROOM_HALF_X + 2, center.y + ROOM_HALF_Y - 2, floor_z + 1)
        } else {
            Vec3::new(center.x + ROOM_HALF_X - 2, center.y + ROOM_HALF_Y - 2, floor_z + 1)
        };
        if big {
            big_chest_pos = Some(chest_pos);
        }
        let mut light_positions = vec![
            Vec3::new(min.x + 1, min.y + 1, floor_z + CEILING_OFFSET),
            Vec3::new(max.x - 1, min.y + 1, floor_z + CEILING_OFFSET),
            Vec3::new(min.x + 1, max.y - 1, floor_z + CEILING_OFFSET),
            Vec3::new(max.x - 1, max.y - 1, floor_z + CEILING_OFFSET),
            Vec3::new(center.x, center.y, floor_z + CEILING_OFFSET),
        ];
        // A wall lantern also marks each room.
        light_positions.push(Vec3::new(center.x, min.y - 1, floor_z + 4));
        rooms.push(RoomPlan {
            index,
            purpose: *purpose,
            center,
            min,
            max,
            chest_pos,
            chest_sprite: chest_sprite_for_floor(floor, big),
            chest_table: purpose.chest_table(),
            light_positions,
        });
    }

    // Doors: corridor between consecutive rooms plus stairwell to room 0.
    let mut doors = Vec::new();
    let stair = instance.origin + STAIRWELL_CENTER;
    for i in 0..rooms_local.len().saturating_sub(1) {
        let a = instance.origin + rooms_local[i];
        let b = instance.origin + rooms_local[i + 1];
        if a.y == b.y {
            let plane_x = if a.x < b.x {
                a.x + ROOM_HALF_X + 1
            } else {
                a.x - ROOM_HALF_X - 1
            };
            doors.push(Vec3::new(plane_x, a.y, floor_z + 1));
            let plane_x2 = if a.x < b.x {
                b.x - ROOM_HALF_X - 1
            } else {
                b.x + ROOM_HALF_X + 1
            };
            doors.push(Vec3::new(plane_x2, a.y, floor_z + 1));
        } else {
            let plane_y = if a.y < b.y {
                a.y + ROOM_HALF_Y + 1
            } else {
                a.y - ROOM_HALF_Y - 1
            };
            doors.push(Vec3::new(a.x, plane_y, floor_z + 1));
            let plane_y2 = if a.y < b.y {
                b.y - ROOM_HALF_Y - 1
            } else {
                b.y + ROOM_HALF_Y + 1
            };
            doors.push(Vec3::new(a.x, plane_y2, floor_z + 1));
        }
    }
    // Stairwell door and room 0 door.
    doors.push(Vec3::new(stair.x + STAIRWELL_OUTER, stair.y, floor_z + 1));
    doors.push(Vec3::new(instance.origin.x - ROOM_HALF_X - 1, instance.origin.y, floor_z + 1));

    let stairs_up_blocks: Vec<Vec3<i32>> = (0..=12usize)
        .map(|h| {
            let xy = stair + stair_step_xy(h);
            Vec3::new(xy.x, xy.y, floor_z + h as i32)
        })
        .collect();
    let stairs_down_blocks: Vec<Vec3<i32>> = if floor_def.has_stairs_down {
        (0..=12usize)
            .map(|h| {
                let xy = stair + stair_step_xy(h);
                Vec3::new(xy.x, xy.y, floor_z - DUNGEON_FLOOR_HEIGHT + h as i32)
            })
            .collect()
    } else {
        Vec::new()
    };
    let stairs_up = Vec3::new(stair.x, stair.y, floor_z + DUNGEON_FLOOR_HEIGHT);
    let stairs_down = floor_def
        .has_stairs_down
        .then_some(Vec3::new(stair.x, stair.y, floor_z - DUNGEON_FLOOR_HEIGHT));

    // Entity spawns.
    let delve = delve_for_realm(instance.def.realm).expect("delve site");
    let mobs = delve_mobs(delve);
    let depth = dungeon_depth_scaling(&instance.def, floor);
    let mut spawns = Vec::new();
    let mob_offsets = [
        Vec2::new(-3, -2),
        Vec2::new(3, -2),
        Vec2::new(-3, 2),
        Vec2::new(0, -2),
        Vec2::new(0, 2),
        Vec2::new(3, 0),
    ];
    let mut mob_index = hash_seed(
        instance.def.id.bytes().fold(7u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32)),
        floor as u32,
    ) as usize;
    for n in 0..depth.mob_count {
        if mobs.is_empty() {
            break;
        }
        let room = &rooms[(n + mob_index) % rooms.len()];
        let offset = mob_offsets[(mob_index + n) % mob_offsets.len()];
        let pos2 = Vec2::new(
            (room.center.x + offset.x).clamp(room.min.x + 1, room.max.x - 1),
            (room.center.y + offset.y).clamp(room.min.y + 1, room.max.y - 1),
        );
        let pos = Vec3::new(pos2.x as f32 + 0.5, pos2.y as f32 + 0.5, floor_z as f32 + 1.05);
        let mob = &mobs[mob_index % mobs.len()];
        mob_index = mob_index.wrapping_add(1);
        spawns.push(DungeonSpawn {
            pos,
            kind: if n < depth.elite_count {
                DungeonSpawnKind::Elite
            } else {
                DungeonSpawnKind::Mob
            },
            asset: mob.entity_config,
            name: mob.name,
            level: depth.mob_level.saturating_add(mob.level.saturating_sub(instance.realm.tier))
                .max(1),
            scale: mob.scale * if n < depth.elite_count { 1.18 } else { 1.0 },
            loot_table: None,
            drops: delve_mob_drops(mob).to_vec(),
        });
    }
    if let Some(mini_boss) = instance.mini_boss(floor) {
        let room = &rooms[0];
        let pos = Vec3::new(
            room.center.x as f32 + 0.5,
            room.center.y as f32 + 0.5,
            floor_z as f32 + 1.05,
        );
        spawns.push(DungeonSpawn {
            pos,
            kind: DungeonSpawnKind::MiniBoss,
            asset: mini_boss.entity_config,
            name: mini_boss.name,
            level: depth.mob_level.max(mini_boss.level),
            scale: mini_boss.scale,
            loot_table: Some(mini_boss.loot_table),
            drops: Vec::new(),
        });
    }
    let boss = floor_def.is_boss_floor.then(|| instance.boss());
    if let Some(boss) = boss {
        let room = rooms.last().expect("at least one room");
        let pos = Vec3::new(
            room.center.x as f32 + 0.5,
            room.center.y as f32 + 0.5,
            floor_z as f32 + 1.05,
        );
        spawns.push(DungeonSpawn {
            pos,
            kind: DungeonSpawnKind::Boss,
            asset: boss.entity_config,
            name: boss.name,
            level: depth.mob_level.max(boss.level),
            scale: boss.scale,
            loot_table: Some(boss.loot_table),
            drops: Vec::new(),
        });
    }

    let mut light_positions: Vec<Vec3<i32>> = rooms
        .iter()
        .flat_map(|room| room.light_positions.clone())
        .collect();
    light_positions.push(Vec3::new(stair.x, stair.y - STAIRWELL_OUTER, floor_z + 4));

    Some(DungeonFloorLayout {
        dungeon_index: instance.index,
        floor,
        total_floors: dungeon_floor_count(&instance.def),
        surface_z,
        floor_z,
        layout: common::delves::dungeon_floor_layout(&instance.def, floor),
        rooms,
        doors,
        stairs_up,
        stairs_down,
        stairs_up_blocks,
        stairs_down_blocks,
        is_boss_floor: floor_def.is_boss_floor,
        has_mini_boss: floor_def.has_mini_boss,
        has_big_chest: floor_def.has_big_chest,
        big_chest_pos,
        light_positions,
        spawns,
    })
}

struct Emitter<'a> {
    f: &'a mut dyn FnMut(Vec3<i32>, Block),
}

impl Emitter<'_> {
    fn set(&mut self, pos: Vec3<i32>, block: Block) { (self.f)(pos, block); }
}

fn emit_room_shell(emit: &mut Emitter, room: &RoomPlan, floor_z: i32, palette: DungeonPalette) {
    let outer_min = Vec2::new(room.min.x - 1, room.min.y - 1);
    let outer_max = Vec2::new(room.max.x + 1, room.max.y + 1);
    for z in floor_z..=floor_z + CEILING_OFFSET {
        for y in outer_min.y..=outer_max.y {
            for x in outer_min.x..=outer_max.x {
                let on_x = x == outer_min.x || x == outer_max.x;
                let on_y = y == outer_min.y || y == outer_max.y;
                let boundary = on_x || on_y;
                let pos = Vec3::new(x, y, z);
                let block = if z == floor_z {
                    if boundary { palette.dark } else { palette.floor }
                } else if z == floor_z + CEILING_OFFSET && !boundary {
                    palette.dark
                } else if boundary {
                    let corner = on_x && on_y;
                    if corner || z == floor_z + CEILING_OFFSET {
                        palette.dark
                    } else if z == floor_z + 1 && ((x + y).rem_euclid(7) == 0) {
                        palette.accent
                    } else if z == floor_z + 4 && (x + y).rem_euclid(11) == 0 {
                        palette.wood
                    } else {
                        palette.stone
                    }
                } else {
                    Block::empty()
                };
                emit.set(pos, block);
            }
        }
    }
}

fn emit_corridor_horizontal(
    emit: &mut Emitter,
    x0: i32,
    x1: i32,
    cy: i32,
    floor_z: i32,
    palette: DungeonPalette,
) {
    for x in x0..=x1 {
        for dy in -2..=2 {
            let y = cy + dy;
            let pos_floor = Vec3::new(x, y, floor_z);
            let pos_ceil = Vec3::new(x, y, floor_z + CEILING_OFFSET);
            emit.set(pos_floor, palette.floor);
            emit.set(pos_ceil, palette.dark);
            for z in floor_z + 1..=floor_z + ROOM_AIR_HEIGHT {
                let block = if dy.abs() == 2 {
                    if z == floor_z + 4 && x.rem_euclid(6) == 0 {
                        palette.accent
                    } else {
                        palette.stone
                    }
                } else {
                    Block::empty()
                };
                emit.set(Vec3::new(x, y, z), block);
            }
        }
    }
}

fn emit_corridor_vertical(
    emit: &mut Emitter,
    y0: i32,
    y1: i32,
    cx: i32,
    floor_z: i32,
    palette: DungeonPalette,
) {
    for y in y0..=y1 {
        for dx in -2..=2 {
            let x = cx + dx;
            emit.set(Vec3::new(x, y, floor_z), palette.floor);
            emit.set(Vec3::new(x, y, floor_z + CEILING_OFFSET), palette.dark);
            for z in floor_z + 1..=floor_z + ROOM_AIR_HEIGHT {
                let block = if dx.abs() == 2 {
                    if z == floor_z + 4 && y.rem_euclid(6) == 0 {
                        palette.accent
                    } else {
                        palette.stone
                    }
                } else {
                    Block::empty()
                };
                emit.set(Vec3::new(x, y, z), block);
            }
        }
    }
}

fn carve_vertical_wall_door(
    emit: &mut Emitter,
    plane_x: i32,
    cy: i32,
    floor_z: i32,
    palette: DungeonPalette,
) {
    for z in floor_z + 1..=floor_z + 4 {
        for dy in -1..=1 {
            emit.set(Vec3::new(plane_x, cy + dy, z), Block::empty());
        }
        for dy in [-2, 2] {
            emit.set(Vec3::new(plane_x, cy + dy, z), palette.accent);
        }
    }
    for dy in -1..=1 {
        emit.set(Vec3::new(plane_x, cy + dy, floor_z + 5), palette.dark);
    }
    emit.set(Vec3::new(plane_x, cy, floor_z), palette.accent);
}

fn carve_horizontal_wall_door(
    emit: &mut Emitter,
    cx: i32,
    plane_y: i32,
    floor_z: i32,
    palette: DungeonPalette,
) {
    for z in floor_z + 1..=floor_z + 4 {
        for dx in -1..=1 {
            emit.set(Vec3::new(cx + dx, plane_y, z), Block::empty());
        }
        for dx in [-2, 2] {
            emit.set(Vec3::new(cx + dx, plane_y, z), palette.accent);
        }
    }
    for dx in -1..=1 {
        emit.set(Vec3::new(cx + dx, plane_y, floor_z + 5), palette.dark);
    }
    emit.set(Vec3::new(cx, plane_y, floor_z), palette.accent);
}

fn emit_stairwell(
    emit: &mut Emitter,
    floor_layout: &DungeonFloorLayout,
    palette: DungeonPalette,
) {
    let floor_z = floor_layout.floor_z;
    let stair = STAIRWELL_CENTER + Vec2::zero(); // local; world offset added below
    let _ = stair;
    let center = Vec2::new(
        floor_layout.stairs_up.x,
        floor_layout.stairs_up.y,
    );
    let last_floor = floor_layout.floor == floor_layout.total_floors;
    let lower_z = if last_floor {
        floor_z
    } else {
        floor_z - DUNGEON_FLOOR_HEIGHT
    };
    let upper_z = floor_z + DUNGEON_FLOOR_HEIGHT;

    // Walls around the shaft from the next floor up to the previous floor.
    for z in lower_z..=upper_z {
        for y in center.y - STAIRWELL_OUTER..=center.y + STAIRWELL_OUTER {
            for x in center.x - STAIRWELL_OUTER..=center.x + STAIRWELL_OUTER {
                let on_x = x == center.x - STAIRWELL_OUTER || x == center.x + STAIRWELL_OUTER;
                let on_y = y == center.y - STAIRWELL_OUTER || y == center.y + STAIRWELL_OUTER;
                if on_x || on_y {
                    let block = if (on_x && on_y) || z == floor_z + 4 {
                        palette.accent
                    } else if z % 4 == 0 {
                        palette.dark
                    } else {
                        palette.stone
                    };
                    emit.set(Vec3::new(x, y, z), block);
                }
            }
        }
    }

    // Interior floor at the bottom and the landing of the previous floor.
    for y in center.y - STAIRWELL_HALF..=center.y + STAIRWELL_HALF {
        for x in center.x - STAIRWELL_HALF..=center.x + STAIRWELL_HALF {
            emit.set(Vec3::new(x, y, lower_z), palette.floor);
            emit.set(Vec3::new(x, y, upper_z), palette.floor);
        }
    }
    // Clear the shaft between the floor levels and the room-height part.
    for z in lower_z + 1..upper_z {
        for y in center.y - STAIRWELL_HALF..=center.y + STAIRWELL_HALF {
            for x in center.x - STAIRWELL_HALF..=center.x + STAIRWELL_HALF {
                emit.set(Vec3::new(x, y, z), Block::empty());
            }
        }
    }
    // Current floor landing floor.
    for y in center.y - STAIRWELL_HALF..=center.y + STAIRWELL_HALF {
        for x in center.x - STAIRWELL_HALF..=center.x + STAIRWELL_HALF {
            emit.set(Vec3::new(x, y, floor_z), palette.floor);
        }
    }
    // Steps up to the previous floor and down to the next floor.
    for pos in floor_layout.stairs_up_blocks.iter().chain(floor_layout.stairs_down_blocks.iter()) {
        emit.set(*pos, palette.accent);
    }
}

fn emit_entrance(
    emit: &mut Emitter,
    instance: &DungeonInstance,
    floor_layout: &DungeonFloorLayout,
    palette: DungeonPalette,
) {
    let surface_z = floor_layout.surface_z;
    let center = instance.origin + STAIRWELL_CENTER;
    // Small roofed ruin porch above the stair shaft. The roof closes the shaft
    // so deep floors never open to the sky.
    for z in surface_z..=surface_z + 5 {
        for y in center.y - STAIRWELL_OUTER..=center.y + STAIRWELL_OUTER {
            for x in center.x - STAIRWELL_OUTER..=center.x + STAIRWELL_OUTER {
                let on_x = x == center.x - STAIRWELL_OUTER || x == center.x + STAIRWELL_OUTER;
                let on_y = y == center.y - STAIRWELL_OUTER || y == center.y + STAIRWELL_OUTER;
                let roof = z == surface_z + 5;
                let pos = Vec3::new(x, y, z);
                if roof {
                    emit.set(pos, palette.dark);
                } else if on_x || on_y {
                    emit.set(
                        pos,
                        if (on_x && on_y) || z == surface_z + 4 {
                            palette.accent
                        } else {
                            palette.stone
                        },
                    );
                } else if z == surface_z {
                    emit.set(pos, palette.floor);
                } else {
                    emit.set(pos, Block::empty());
                }
            }
        }
    }
    // East doorway at surface level.
    let door_x = center.x + STAIRWELL_OUTER;
    for z in surface_z + 1..=surface_z + 3 {
        for y in center.y - 1..=center.y + 1 {
            emit.set(Vec3::new(door_x, y, z), Block::empty());
        }
        for y in [center.y - 2, center.y + 2] {
            emit.set(Vec3::new(door_x, y, z), palette.accent);
        }
    }
    // Glowing guide stones beside the entrance and a short level landing.
    for y in [center.y - 2, center.y + 2] {
        emit.set(Vec3::new(door_x, y, surface_z + 4), palette.glow);
    }
    for x in door_x + 1..=door_x + 4 {
        for y in center.y - 1..=center.y + 1 {
            emit.set(Vec3::new(x, y, surface_z), palette.floor);
            for z in surface_z + 1..=surface_z + 3 {
                emit.set(Vec3::new(x, y, z), Block::empty());
            }
        }
        for y in [center.y - 2, center.y + 2] {
            if x == door_x + 2 || x == door_x + 4 {
                emit.set(Vec3::new(x, y, surface_z + 1), palette.glow);
            }
        }
    }
}

/// Emit every block of one floor through a callback. This is the single block
/// builder used by both the headless test and world generation.
pub fn emit_floor_blocks(
    instance: &DungeonInstance,
    floor: usize,
    surface_z: i32,
    emit: &mut impl FnMut(Vec3<i32>, Block),
) {
    let Some(layout) = dungeon_floor_layout(instance, floor, surface_z) else {
        return;
    };
    let palette = dungeon_palette(instance.def.realm);
    let mut emitter = Emitter { f: emit };
    let rooms_local = room_centers_local(layout.rooms.len());
    let floor_z = layout.floor_z;

    for room in &layout.rooms {
        emit_room_shell(&mut emitter, room, floor_z, palette);
    }

    // Corridors between consecutive rooms.
    for i in 0..rooms_local.len().saturating_sub(1) {
        let a_local = rooms_local[i];
        let b_local = rooms_local[i + 1];
        let a = instance.origin + a_local;
        let b = instance.origin + b_local;
        if a.y == b.y {
            let (left, right) = if a.x < b.x { (a, b) } else { (b, a) };
            let x0 = left.x + ROOM_HALF_X + 2;
            let x1 = right.x - ROOM_HALF_X - 2;
            if x0 <= x1 {
                emit_corridor_horizontal(&mut emitter, x0, x1, a.y, floor_z, palette);
            }
        } else {
            let (top, bottom) = if a.y < b.y { (a, b) } else { (b, a) };
            let y0 = top.y + ROOM_HALF_Y + 2;
            let y1 = bottom.y - ROOM_HALF_Y - 2;
            if y0 <= y1 {
                emit_corridor_vertical(&mut emitter, y0, y1, a.x, floor_z, palette);
            }
        }
    }

    // Corridor from stairwell to room 0.
    let stair = instance.origin + STAIRWELL_CENTER;
    let stair_corr_x0 = stair.x + STAIRWELL_OUTER + 1;
    let stair_corr_x1 = instance.origin.x - ROOM_HALF_X - 2;
    if stair_corr_x0 <= stair_corr_x1 {
        emit_corridor_horizontal(
            &mut emitter,
            stair_corr_x0,
            stair_corr_x1,
            instance.origin.y,
            floor_z,
            palette,
        );
    }

    emit_stairwell(&mut emitter, &layout, palette);
    if floor == 1 {
        emit_entrance(&mut emitter, instance, &layout, palette);
        // The entrance floor covers the shaft at surface level; restore the top
        // stair block so the stairs stay continuous up to the surface.
        for pos in layout
            .stairs_up_blocks
            .iter()
            .chain(layout.stairs_down_blocks.iter())
        {
            emitter.set(*pos, palette.accent);
        }
    }

    // Carve door openings in room walls and the stairwell wall.
    for i in 0..rooms_local.len().saturating_sub(1) {
        let a_local = rooms_local[i];
        let b_local = rooms_local[i + 1];
        let a = instance.origin + a_local;
        let b = instance.origin + b_local;
        if a.y == b.y {
            let plane_x_a = if a.x < b.x {
                a.x + ROOM_HALF_X + 1
            } else {
                a.x - ROOM_HALF_X - 1
            };
            let plane_x_b = if a.x < b.x {
                b.x - ROOM_HALF_X - 1
            } else {
                b.x + ROOM_HALF_X + 1
            };
            carve_vertical_wall_door(&mut emitter, plane_x_a, a.y, floor_z, palette);
            carve_vertical_wall_door(&mut emitter, plane_x_b, a.y, floor_z, palette);
        } else {
            let plane_y_a = if a.y < b.y {
                a.y + ROOM_HALF_Y + 1
            } else {
                a.y - ROOM_HALF_Y - 1
            };
            let plane_y_b = if a.y < b.y {
                b.y - ROOM_HALF_Y - 1
            } else {
                b.y + ROOM_HALF_Y + 1
            };
            carve_horizontal_wall_door(&mut emitter, a.x, plane_y_a, floor_z, palette);
            carve_horizontal_wall_door(&mut emitter, b.x, plane_y_b, floor_z, palette);
        }
    }
    carve_vertical_wall_door(
        &mut emitter,
        stair.x + STAIRWELL_OUTER,
        instance.origin.y,
        floor_z,
        palette,
    );
    carve_vertical_wall_door(
        &mut emitter,
        instance.origin.x - ROOM_HALF_X - 1,
        instance.origin.y,
        floor_z,
        palette,
    );

    // Room dressing: carved corner pillars, wood ceiling beams and a
    // purpose-marked floor inlay give every room the look of a built
    // Hearthwake hall instead of a bare stone box. Every block is from the
    // realm palette.
    for room in &layout.rooms {
        for cx in [room.min.x + 1, room.max.x - 1] {
            for cy in [room.min.y + 1, room.max.y - 1] {
                for z in floor_z + 1..=floor_z + ROOM_AIR_HEIGHT {
                    emitter.set(Vec3::new(cx, cy, z), palette.accent);
                }
                emitter.set(Vec3::new(cx, cy, floor_z), palette.accent);
            }
        }
        // Wooden ceiling beams span the short axis of each room.
        for x in room.min.x + 2..=room.max.x - 2 {
            if (x - room.min.x) % 3 == 0 {
                emitter.set(Vec3::new(x, room.center.y, floor_z + ROOM_AIR_HEIGHT), palette.wood);
            }
        }
        // A small floor inlay marks the centre of the room.
        emitter.set(Vec3::new(room.center.x, room.center.y, floor_z), palette.accent);
        emitter.set(Vec3::new(room.center.x - 1, room.center.y, floor_z), palette.accent);
        emitter.set(Vec3::new(room.center.x + 1, room.center.y, floor_z), palette.accent);
        // Purpose-specific wall niches: alcoves with accent shelves.
        let shelf = match room.purpose {
            RoomPurpose::Library => palette.wood,
            RoomPurpose::Treasure | RoomPurpose::Shrine => palette.glow,
            RoomPurpose::Crypt | RoomPurpose::Prison => palette.dark,
            _ => palette.accent,
        };
        for dx in [-3, 3] {
            emitter.set(Vec3::new(room.center.x + dx, room.max.y, floor_z + 3), shelf);
        }
        emitter.set(Vec3::new(room.center.x, room.min.y, floor_z + 3), shelf);
    }

    // The two new Hearthwake bosses get their own lair room at the end of
    // their fight: the tier 50 delve ends in the Forge-Heart lair with an
    // ember basin, forge anvils and glowing channels. Other Hearthwake boss
    // rooms keep the warm hall hearth ring.
    if layout.is_boss_floor
        && instance.def.realm == REALM_HEARTHWAKE
        && let Some(lair) = layout.rooms.last()
    {
        let cx = lair.center.x;
        let cy = lair.center.y;
        let forge = instance.boss().id == "forge_heart_warden";
        for dx in -2..=2 {
            for dy in -2..=2 {
                let r2 = dx * dx + dy * dy;
                let block = if r2 <= 2 {
                    palette.glow
                } else if r2 <= 5 {
                    if forge { palette.accent } else { palette.wood }
                } else {
                    palette.floor
                };
                emitter.set(Vec3::new(cx + dx, cy + dy, floor_z), block);
            }
        }
        for (dx, dy) in [(-4, -4), (4, -4), (-4, 4), (4, 4)] {
            let x = cx + dx;
            let y = cy + dy;
            emitter.set(Vec3::new(x, y, floor_z), palette.accent);
            emitter.set(Vec3::new(x, y, floor_z + 1), palette.dark);
            emitter.set(Vec3::new(x, y, floor_z + 2), if forge { palette.glow } else { palette.wood });
        }
        // Glowing forge channels run to the cardinal walls in the forge lair.
        if forge {
            for step in 3..=6 {
                for (dx, dy) in [(step, 0), (-step, 0), (0, step), (0, -step)] {
                    emitter.set(Vec3::new(cx + dx, cy + dy, floor_z), palette.glow);
                }
            }
        }
    }

    // Lights in every room ceiling and one wall lantern per room, plus a
    // lantern by the stairwell.
    for light in &layout.light_positions {
        emitter.set(*light, palette.glow);
    }

    // Doors on the final floor's boss gate stay closed until the room is
    // entered; all door frames already mark them. Place chests now.
    for room in &layout.rooms {
        emitter.set(room.chest_pos, Block::air(room.chest_sprite));
    }
    if let Some(big) = layout.big_chest_pos {
        emitter.set(big, Block::air(SpriteKind::DungeonChest5));
    }
}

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

fn ground_z(col: &crate::column::ColumnSample<'_>) -> i32 {
    col.alt.max(col.water_level).floor() as i32 + 1
}

fn spawn_descriptor(canvas: &mut Canvas, spawn: &DungeonSpawn, rng: &mut impl Rng, time: Option<&(TimeOfDay, Calendar)>) {
    let mut entity = EntityInfo::at(spawn.pos).with_asset_expect(spawn.asset, rng, time);
    entity.scale = spawn.scale;
    entity.name = Some(Content::Plain(spawn.name.to_owned()));
    if let Some(table) = spawn.loot_table {
        entity.loot = LootSpec::LootTable(table.to_owned());
    } else if !spawn.drops.is_empty() {
        entity.loot = LootSpec::All(
            spawn
                .drops
                .iter()
                .map(|item| LootSpec::Item((*item).to_owned()))
                .collect(),
        );
    }
    canvas.spawn(EntitySpawn::Entity(Box::new(entity)));
}

/// Apply planned dungeons to the chunk being generated.
pub fn apply_dungeons_to(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
    plan: &DungeonPlan,
) {
    let area = canvas.area();
    let chunk_size = Vec2::new(area.size().w as i32, area.size().h as i32);
    let chunk_min_z = canvas.chunk.get_min_z();
    let chunk_max_z = canvas.chunk.get_max_z();

    for instance in &plan.dungeons {
        let footprint_center = instance.origin + Vec2::new(11, 9);
        if !overlaps_chunk(footprint_center, 36, chunk_wpos2d, chunk_size) {
            continue;
        }
        let Some(col) = canvas
            .col_or_gen(instance.entrance_pos)
            .map(|col| col.into_owned())
        else {
            continue;
        };
        let surface_z = ground_z(&col);
        let total_floors = instance.total_floors() as i32;
        // Only inspect the handful of floors that can touch this chunk's
        // vertical range. A 200 floor dungeon does not loop over all floors
        // for every chunk, and nothing is built ahead of the player.
        let low = ((surface_z - (chunk_max_z + DUNGEON_FLOOR_HEIGHT)) as f32
            / DUNGEON_FLOOR_HEIGHT as f32)
            .floor() as i32;
        let high = ((surface_z + DUNGEON_FLOOR_HEIGHT + 5 - chunk_min_z) as f32
            / DUNGEON_FLOOR_HEIGHT as f32)
            .ceil() as i32;
        let start = low.clamp(1, total_floors);
        let end = high.clamp(1, total_floors);
        if start > end {
            continue;
        }
        for floor in start as usize..=end as usize {
            let floor_z = surface_z - DUNGEON_FLOOR_HEIGHT * floor as i32;
            let floor_min_z = floor_z - DUNGEON_FLOOR_HEIGHT;
            let floor_max_z = floor_z + DUNGEON_FLOOR_HEIGHT + 5;
            if floor_max_z < chunk_min_z || floor_min_z > chunk_max_z {
                continue;
            }
            emit_floor_blocks(instance, floor, surface_z, &mut |pos, block| {
                if in_chunk(pos.xy(), chunk_wpos2d, chunk_size) {
                    canvas.set(pos, block);
                }
            });
            if let Some(layout) = dungeon_floor_layout(instance, floor, surface_z) {
                for spawn in &layout.spawns {
                    if in_chunk(spawn.pos.xy().map(|e| e.floor() as i32), chunk_wpos2d, chunk_size) {
                        spawn_descriptor(canvas, spawn, rng, time);
                    }
                }
            }
        }
    }
}

/// Horizontal and vertical reach that makes a floor load near its stairs.
pub const DUNGEON_FLOOR_LOAD_RADIUS_XY: i32 = 36;
pub const DUNGEON_FLOOR_LOAD_RADIUS_Z: i32 = 6;

/// Result of generating one floor on demand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FloorBuildSummary {
    pub dungeon_index: usize,
    pub floor: usize,
    pub blocks: usize,
    pub spawns: usize,
    pub is_boss_floor: bool,
    pub has_mini_boss: bool,
}

/// Lazy loader for dungeon floors. It stores only which floors are built and
/// small counters, never the blocks of every floor. A floor is built only
/// when the player gets near that floor's stairs, so a 200 floor dungeon does
/// not load all floors at once and does not recurse through the stack.
#[derive(Clone, Debug, Default)]
pub struct DungeonFloorLoader {
    loaded: Vec<BTreeSet<usize>>,
    loaded_blocks: usize,
    peak_loaded_floors: usize,
    build_calls: usize,
}

impl DungeonFloorLoader {
    pub fn new(plan: &DungeonPlan) -> Self {
        Self {
            loaded: vec![BTreeSet::new(); plan.dungeons.len()],
            loaded_blocks: 0,
            peak_loaded_floors: 0,
            build_calls: 0,
        }
    }

    pub fn is_loaded(&self, dungeon_index: usize, floor: usize) -> bool {
        self.loaded
            .get(dungeon_index)
            .is_some_and(|floors| floors.contains(&floor))
    }

    pub fn loaded_floors_for(&self, dungeon_index: usize) -> usize {
        self.loaded.get(dungeon_index).map_or(0, BTreeSet::len)
    }

    pub fn loaded_floor_numbers(&self, dungeon_index: usize) -> Vec<usize> {
        self.loaded
            .get(dungeon_index)
            .map(|floors| floors.iter().copied().collect())
            .unwrap_or_default()
    }

    pub fn total_loaded_floors(&self) -> usize {
        self.loaded.iter().map(BTreeSet::len).sum()
    }

    pub fn unbuilt_floors(&self, plan: &DungeonPlan, dungeon_index: usize) -> usize {
        plan.dungeons
            .get(dungeon_index)
            .map_or(0, |instance| instance.total_floors())
            .saturating_sub(self.loaded_floors_for(dungeon_index))
    }

    pub fn loaded_blocks(&self) -> usize { self.loaded_blocks }

    pub fn peak_loaded_floors(&self) -> usize { self.peak_loaded_floors }

    pub fn build_calls(&self) -> usize { self.build_calls }

    /// Player position that stands on a floor's stair landing.
    pub fn stair_anchor(instance: &DungeonInstance, floor: usize, surface_z: i32) -> Vec3<i32> {
        let floor_z = surface_z - DUNGEON_FLOOR_HEIGHT * floor as i32;
        Vec3::new(instance.entrance_pos.x, instance.entrance_pos.y, floor_z + 1)
    }

    pub fn is_player_near_stairs(
        instance: &DungeonInstance,
        floor: usize,
        surface_z: i32,
        player_pos: Vec3<i32>,
    ) -> bool {
        if floor == 0 || floor > instance.total_floors() {
            return false;
        }
        let anchor = Self::stair_anchor(instance, floor, surface_z);
        (player_pos.x - anchor.x).abs() <= DUNGEON_FLOOR_LOAD_RADIUS_XY
            && (player_pos.y - anchor.y).abs() <= DUNGEON_FLOOR_LOAD_RADIUS_XY
            && (player_pos.z - anchor.z).abs() <= DUNGEON_FLOOR_LOAD_RADIUS_Z
    }

    fn build_floor(
        &mut self,
        instance: &DungeonInstance,
        floor: usize,
        surface_z: i32,
    ) -> FloorBuildSummary {
        let mut blocks = 0usize;
        emit_floor_blocks(instance, floor, surface_z, &mut |_pos, _block| {
            blocks += 1;
        });
        let layout = dungeon_floor_layout(instance, floor, surface_z);
        let (spawns, is_boss_floor, has_mini_boss) = layout.as_ref().map_or((0, false, false), |l| {
            (l.spawns.len(), l.is_boss_floor, l.has_mini_boss)
        });
        self.build_calls += 1;
        FloorBuildSummary {
            dungeon_index: instance.index,
            floor,
            blocks,
            spawns,
            is_boss_floor,
            has_mini_boss,
        }
    }

    /// Build any unbuilt floor of one dungeon whose stairs are near the
    /// player. This checks only the floors around the player's height, so the
    /// work is constant even on a 200 floor dungeon.
    pub fn ensure_near(
        &mut self,
        plan: &DungeonPlan,
        dungeon_index: usize,
        surface_z: i32,
        player_pos: Vec3<i32>,
    ) -> Vec<FloorBuildSummary> {
        let Some(instance) = plan.dungeons.get(dungeon_index) else {
            return Vec::new();
        };
        let total = instance.total_floors();
        let approx = ((surface_z - (player_pos.z - 1)) as f32
            / DUNGEON_FLOOR_HEIGHT as f32)
            .round() as i32;
        let mut built = Vec::new();
        for candidate in [approx - 1, approx, approx + 1] {
            if candidate < 1 || candidate as usize > total {
                continue;
            }
            let floor = candidate as usize;
            if self.is_loaded(dungeon_index, floor)
                || !Self::is_player_near_stairs(instance, floor, surface_z, player_pos)
            {
                continue;
            }
            let summary = self.build_floor(instance, floor, surface_z);
            self.loaded[dungeon_index].insert(floor);
            self.loaded_blocks += summary.blocks;
            self.peak_loaded_floors = self.peak_loaded_floors.max(self.total_loaded_floors());
            built.push(summary);
        }
        built
    }

    /// Build nearby dungeon floors for whichever dungeon entrance is nearby.
    pub fn ensure_near_any(
        &mut self,
        plan: &DungeonPlan,
        surface_z: i32,
        player_pos: Vec3<i32>,
    ) -> Vec<FloorBuildSummary> {
        let mut built = Vec::new();
        for index in 0..plan.dungeons.len() {
            let instance = &plan.dungeons[index];
            let near_entrance_x = (player_pos.x - instance.entrance_pos.x).abs()
                <= DUNGEON_FLOOR_LOAD_RADIUS_XY;
            let near_entrance_y = (player_pos.y - instance.entrance_pos.y).abs()
                <= DUNGEON_FLOOR_LOAD_RADIUS_XY;
            if near_entrance_x && near_entrance_y {
                built.extend(self.ensure_near(plan, index, surface_z, player_pos));
            }
        }
        built
    }
}

/// Headless helper used by tests and previews: build a map of one floor's
/// emitted blocks in world coordinates.
pub fn floor_block_map(instance: &DungeonInstance, floor: usize, surface_z: i32) -> HashMap<Vec3<i32>, Block> {
    let mut blocks = HashMap::new();
    emit_floor_blocks(instance, floor, surface_z, &mut |pos, block| {
        blocks.insert(pos, block);
    });
    blocks
}
