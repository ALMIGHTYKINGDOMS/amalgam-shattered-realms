//! The overworld ladder of places: villages, towns, cities, a capital city and
//! points of interest between them.
//!
//! Every place is planned once for a world seed on dry land, clear of rivers,
//! other places. Each place is then built deterministically from the overworld
//! block library, with real door sprites, glowing library lanterns, chests with
//! fitting loot and a map marker. A flattened foundation and cleared interior
//! keep every building on the ground.

use std::{
    collections::HashMap,
    sync::OnceLock,
};

use common::{
    comp::Content,
    map::{Marker, MarkerKind},
    mythic_beasts::SECRET_BOSSES,
    overworld_blocks,
    terrain::{Block, BlockKind, SpriteCfg, SpriteKind},
};
use vek::{Rgb, Vec2, Vec3};

use crate::{
    Canvas, CONFIG, Land,
    layer::overworld::{CAVE_BIOMES, OverworldPlan, SKY_ISLANDS},
};

const CHUNK: i32 = 32;
const WORLD_EDGE_MARGIN: i32 = 300;
const PLACE_ATTEMPTS: u32 = 6000;
const SITE_CLEARANCE: i32 = 64;
const PLACE_GAP: i32 = 16;

pub const VILLAGE_COUNT: usize = 6;
pub const TOWN_COUNT: usize = 4;
pub const CITY_COUNT: usize = 2;
pub const CAPITAL_COUNT: usize = 1;
pub const FARMSTEAD_COUNT: usize = 4;
pub const RUIN_SMALL_COUNT: usize = 3;
pub const RUIN_MEDIUM_COUNT: usize = 2;
pub const RUIN_LARGE_COUNT: usize = 2;
pub const WATCHTOWER_COUNT: usize = 4;
pub const SHRINE_COUNT: usize = 4;
pub const BANDIT_CAMP_COUNT: usize = 3;
pub const DUNGEON_ENTRANCE_COUNT: usize = 10;
pub const BRIDGE_COUNT: usize = 4;
pub const DOCK_COUNT: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlaceKind {
    Village,
    Town,
    City,
    Capital,
    Farmstead,
    RuinSmall,
    RuinMedium,
    RuinLarge,
    Watchtower,
    Shrine,
    BanditCamp,
    DungeonEntrance,
    Bridge,
    Dock,
}

impl PlaceKind {
    pub fn id(self) -> &'static str {
        match self {
            PlaceKind::Village => "village",
            PlaceKind::Town => "town",
            PlaceKind::City => "city",
            PlaceKind::Capital => "capital",
            PlaceKind::Farmstead => "farmstead",
            PlaceKind::RuinSmall => "ruin_small",
            PlaceKind::RuinMedium => "ruin_medium",
            PlaceKind::RuinLarge => "ruin_large",
            PlaceKind::Watchtower => "watchtower",
            PlaceKind::Shrine => "shrine",
            PlaceKind::BanditCamp => "bandit_camp",
            PlaceKind::DungeonEntrance => "dungeon_entrance",
            PlaceKind::Bridge => "bridge",
            PlaceKind::Dock => "dock",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PlaceKind::Village => "Village",
            PlaceKind::Town => "Town",
            PlaceKind::City => "City",
            PlaceKind::Capital => "Capital",
            PlaceKind::Farmstead => "Farmstead",
            PlaceKind::RuinSmall => "Small ruin",
            PlaceKind::RuinMedium => "Medium ruin",
            PlaceKind::RuinLarge => "Large ruin",
            PlaceKind::Watchtower => "Watchtower",
            PlaceKind::Shrine => "Shrine",
            PlaceKind::BanditCamp => "Bandit camp",
            PlaceKind::DungeonEntrance => "Dungeon entrance",
            PlaceKind::Bridge => "Bridge",
            PlaceKind::Dock => "Dock",
        }
    }

    pub fn marker_kind(self) -> MarkerKind {
        match self {
            PlaceKind::Village | PlaceKind::Town | PlaceKind::City | PlaceKind::Capital => {
                MarkerKind::Town
            },
            PlaceKind::Farmstead | PlaceKind::Shrine | PlaceKind::Dock => MarkerKind::Unknown,
            PlaceKind::RuinSmall | PlaceKind::RuinMedium | PlaceKind::RuinLarge => {
                MarkerKind::Cave
            },
            PlaceKind::Watchtower => MarkerKind::Castle,
            PlaceKind::BanditCamp => MarkerKind::Gnarling,
            PlaceKind::DungeonEntrance => MarkerKind::Cave,
            PlaceKind::Bridge => MarkerKind::Bridge,
        }
    }

    pub fn radius(self) -> i32 {
        match self {
            PlaceKind::Village => 32,
            PlaceKind::Town => 68,
            PlaceKind::City => 96,
            PlaceKind::Capital => 114,
            PlaceKind::Farmstead => 24,
            PlaceKind::RuinSmall => 12,
            PlaceKind::RuinMedium => 18,
            PlaceKind::RuinLarge => 28,
            PlaceKind::Watchtower => 16,
            PlaceKind::Shrine => 14,
            PlaceKind::BanditCamp => 24,
            PlaceKind::DungeonEntrance => 14,
            PlaceKind::Bridge => 20,
            PlaceKind::Dock => 30,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub kind: PlaceKind,
    pub center: Vec2<i32>,
    pub radius: i32,
    pub base_z: i32,
    pub layout: u8,
    pub facing: Vec2<i32>,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlacesPlan {
    pub seed: u32,
    pub places: Vec<Place>,
}

impl Place {
    /// Convert this world place to the people system description.
    pub fn villager_info(&self, world_seed: u32, index: usize) -> common::villagers::PlaceInfo {
        use common::villagers::{PlaceInfo, PlaceKind as VillagerKind, RealmStyle};
        let kind = match self.kind {
            PlaceKind::Village => VillagerKind::Village,
            PlaceKind::Town => VillagerKind::Town,
            PlaceKind::City => VillagerKind::City,
            PlaceKind::Capital => VillagerKind::Capital,
            PlaceKind::Farmstead => VillagerKind::Farmstead,
            PlaceKind::Shrine => VillagerKind::Shrine,
            PlaceKind::Watchtower => VillagerKind::Watchtower,
            PlaceKind::Dock => VillagerKind::Dock,
            _ => VillagerKind::Other,
        };
        let realm_seed = world_seed
            ^ (index as u32)
                .wrapping_mul(0x9e37_79b9)
            ^ (self.center.x as u32).wrapping_mul(73_856_093)
            ^ (self.center.y as u32).wrapping_mul(19_349_663)
            ^ self.name.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
        PlaceInfo {
            id: format!("{}-{:02}-{}", self.kind.id(), index, self.name),
            name: self.name.clone(),
            kind,
            center: self.center,
            base_z: self.base_z,
            radius: self.radius,
            layout: self.layout,
            facing: self.facing,
            realm: RealmStyle::from_seed(realm_seed),
        }
    }
}

impl PlacesPlan {
    pub fn count(&self, kind: PlaceKind) -> usize {
        self.places.iter().filter(|place| place.kind == kind).count()
    }

    pub fn places_of(&self, kind: PlaceKind) -> impl Iterator<Item = &Place> {
        self.places.iter().filter(move |place| place.kind == kind)
    }

    pub fn markers(&self) -> Vec<Marker> {
        self.places
            .iter()
            .map(|place| {
                let label = match place.kind {
                    PlaceKind::Village => format!("Village of {}", place.name),
                    PlaceKind::Town => format!("Town of {}", place.name),
                    PlaceKind::City => format!("City of {}", place.name),
                    PlaceKind::Capital => format!("Capital: {}", place.name),
                    _ => format!("{}: {}", place.kind.label(), place.name),
                };
                let desc = match place.kind {
                    PlaceKind::Village => {
                        "Homes, a well, a farm plot, a path, a lamp post and storage."
                            .to_string()
                    },
                    PlaceKind::Town => {
                        "Homes, a market square, a town hall, a workshop with anvil and forge, a bakery and a tavern."
                            .to_string()
                    },
                    PlaceKind::City => {
                        "A walled city with a gate, districts, a market, a temple, a barracks and shops."
                            .to_string()
                    },
                    PlaceKind::Capital => {
                        "The capital city with a wall and gate, a palace, banners and the best market."
                            .to_string()
                    },
                    PlaceKind::Farmstead => "A farmhouse, a barn, crop fields and stores.".to_string(),
                    PlaceKind::RuinSmall => "A small broken stone ruin.".to_string(),
                    PlaceKind::RuinMedium => "A medium ruined hall with pillars.".to_string(),
                    PlaceKind::RuinLarge => "A large ruined compound with two chests.".to_string(),
                    PlaceKind::Watchtower => "A tall watchtower with a lamp and a chest.".to_string(),
                    PlaceKind::Shrine => "A roofed roadside shrine with an altar.".to_string(),
                    PlaceKind::BanditCamp => "A palisade camp with huts and a watch fire.".to_string(),
                    PlaceKind::DungeonEntrance => {
                        "A stone dungeon entrance with stairs down and a loot chest.".to_string()
                    },
                    PlaceKind::Bridge => "A stone bridge with a toll post and a chest.".to_string(),
                    PlaceKind::Dock => "A wooden pier, a dock house, crates and a chest.".to_string(),
                };
                let desc = format!("Kind: {}. {}", place.kind.label(), desc);
                Marker::at(place.center.map(|e| e as f32))
                    .with_kind(place.kind.marker_kind())
                    .with_always_show()
                    .with_label(Content::Plain(label))
                    .with_desc(Content::Plain(desc))
                    .with_id((
                        place.kind.id(),
                        place.center.x,
                        place.center.y,
                        place.name.clone(),
                    ))
            })
            .collect()
    }
}

/// All library block ids that place builders may place. The test checks this
/// list against the overworld block library catalog.
pub const PLACE_BLOCK_IDS: &[&str] = &[
    "path",
    "gravel",
    "stonefam_bricks_block",
    "stonefam_cobble_block",
    "stonefam_granite_block",
    "stonefam_marble_block",
    "stonefam_slate_block",
    "stonefam_basalt_block",
    "stonefam_sandstone_block",
    "stonefam_mossy_block",
    "stonefam_cracked_block",
    "stonefam_limestone_block",
    "wood_oak_planks",
    "wood_oak_log",
    "wood_oak_fence",
    "wood_oak_slab",
    "wood_oak_door",
    "wood_pine_planks",
    "wood_pine_door",
    "wood_birch_planks",
    "wood_birch_door",
    "wood_acacia_planks",
    "wood_cherry_planks",
    "wood_redwood_planks",
    "roof_ridge_tile",
    "roof_ridge_slate",
    "roof_ridge_copper",
    "roof_ridge_dark",
    "planks_oak_door",
    "metal_iron_door",
    "stone_bricks_door",
    "bed_red",
    "bed_blue",
    "table_oak",
    "chair_oak",
    "crate_oak",
    "barrel_oak",
    "bookshelf_oak",
    "oven_stone",
    "oven_brick",
    "smithing_anvil",
    "smithing_forge",
    "smithing_bellows",
    "smithing_quench",
    "smithing_grindstone",
    "smithing_smithing_table",
    "hay_bale_hay",
    "hay_bale_straw",
    "lantern_iron",
    "lantern_copper",
    "lantern_stone",
    "banner_red",
    "banner_blue",
    "banner_green",
    "banner_purple",
    "banner_white",
    "banner_yellow",
    "sign_oak",
    "sign_pine",
    "window_frame_oak",
    "window_frame_dark",
    "shutter_oak",
    "shutter_blue",
    "shutter_red",
    "chimney_stone",
    "chimney_brick",
    "flower_pot_stone",
    "soil_loam",
    "soil_silt",
    "crop_wheat_ripe",
    "crop_carrot_ripe",
    "crop_potato_ripe",
    "crop_cabbage_ripe",
    "crop_pumpkin_ripe",
    "crop_wheat_growing",
    "ladder_oak",
];

fn hash_u32(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^= value >> 16;
    value
}

fn mix(seed: u32, tag: u32) -> u32 {
    hash_u32(seed ^ tag.wrapping_mul(0x9e37_79b9) ^ 0xa53c_9e17)
}

fn id_seed(id: &str) -> u32 {
    id.bytes().fold(2_166_136_261u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    })
}

fn library_map() -> &'static HashMap<&'static str, Block> {
    static LIB: OnceLock<HashMap<&'static str, Block>> = OnceLock::new();
    LIB.get_or_init(|| {
        overworld_blocks::all_blocks()
            .iter()
            .map(|def| (def.id.as_str(), overworld_blocks::block_from_def(def)))
            .collect()
    })
}

fn lib_block(id: &'static str) -> Block {
    match id {
        // Existing natural blocks are real library ids; give them the natural
        // block kind and color the terrain uses.
        "path" => Block::new(BlockKind::Earth, Rgb::new(136, 108, 78)),
        "gravel" => Block::new(BlockKind::Rock, Rgb::new(126, 122, 116)),
        _ => *library_map()
            .get(id)
            .unwrap_or_else(|| panic!("place block id {id} is missing from the overworld block library")),
    }
}

fn door_block(ori: u8) -> Block {
    Block::air(SpriteKind::Door)
        .with_ori(ori)
        .unwrap_or_else(|| Block::air(SpriteKind::Door))
}

fn wide_door_block(ori: u8) -> Block {
    Block::air(SpriteKind::DoorWide)
        .with_ori(ori)
        .unwrap_or_else(|| Block::air(SpriteKind::DoorWide))
}

fn window_block() -> Block { Block::air(SpriteKind::Window1) }

fn chest_loot() -> Option<&'static str> { Some("common.loot_tables.sprite.chest") }
fn ruin_loot() -> Option<&'static str> { Some("common.loot_tables.spot.jungle_ruin") }
fn bandit_loot() -> Option<&'static str> { Some("common.loot_tables.spot.pirate_hideout") }
fn food_loot() -> Option<&'static str> { Some("common.loot_tables.food.prepared") }
fn horde_loot() -> Option<&'static str> { Some("common.loot_tables.dungeon.haniwa.chest") }
fn market_loot() -> Option<&'static str> { Some("common.loot_tables.weapons.tier-3") }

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

/// Checks every chunk touched by the square footprint of a place. No chunk may
/// be water, river, lake or ocean.
fn footprint_is_dry_land(land: &Land, center: Vec2<i32>, radius: i32) -> bool {
    let min_c = (center - Vec2::broadcast(radius)).map(|e| e.div_euclid(CHUNK));
    let max_c = (center + Vec2::broadcast(radius)).map(|e| e.div_euclid(CHUNK));
    for cy in min_c.y..=max_c.y {
        for cx in min_c.x..=max_c.x {
            match land.get_chunk(Vec2::new(cx, cy)) {
                Some(chunk) => {
                    let land_chunk = !chunk.is_underwater()
                        && !chunk.river.is_ocean()
                        && !chunk.river.is_lake()
                        && !chunk.river.is_river()
                        && !matches!(
                            chunk.get_biome(),
                            common::terrain::BiomeKind::Ocean | common::terrain::BiomeKind::Lake
                        )
                        && chunk.alt > CONFIG.sea_level + 6.0;
                    if !land_chunk {
                        return false;
                    }
                },
                None => return false,
            }
        }
    }
    true
}

fn footprint_has_no_river(land: &Land, center: Vec2<i32>, radius: i32) -> bool {
    let min_c = (center - Vec2::broadcast(radius)).map(|e| e.div_euclid(CHUNK));
    let max_c = (center + Vec2::broadcast(radius)).map(|e| e.div_euclid(CHUNK));
    for cy in min_c.y..=max_c.y {
        for cx in min_c.x..=max_c.x {
            if let Some(chunk) = land.get_chunk(Vec2::new(cx, cy))
                && chunk.river.is_river()
            {
                return false;
            }
        }
    }
    true
}

fn far_enough(a: Vec2<i32>, b: Vec2<i32>, distance: i32) -> bool {
    let dx = (a.x - b.x) as i64;
    let dy = (a.y - b.y) as i64;
    dx * dx + dy * dy > (distance as i64) * (distance as i64)
}

fn squares_apart(a: Vec2<i32>, ra: i32, b: Vec2<i32>, rb: i32, gap: i32) -> bool {
    (a.x - b.x).abs() > ra + rb + gap || (a.y - b.y).abs() > ra + rb + gap
}

fn find_shore_direction(land: &Land, center: Vec2<i32>) -> Option<Vec2<i32>> {
    for dir in [
        Vec2::new(1, 0),
        Vec2::new(0, 1),
        Vec2::new(-1, 0),
        Vec2::new(0, -1),
    ] {
        for dist in [14, 20, 26] {
            let p = center + dir * dist;
            if let Some(chunk) = land.get_chunk_wpos(p) {
                let water = chunk.is_underwater()
                    || chunk.river.is_ocean()
                    || chunk.river.is_lake();
                if water && !chunk.river.is_river() {
                    return Some(dir);
                }
            }
        }
    }
    None
}

const NAME_STARTS: &[&str] = &[
    "Ash", "Bram", "Cald", "Dun", "Eld", "Fern", "Glen", "Har", "Iver", "Jor", "Keld",
    "Lor", "Mor", "Nor", "Oak", "Pell", "Quen", "Riv", "Stone", "Thorn", "Ul", "Vale",
    "West", "Wyn", "Yar", "Zel", "Amber", "Brook", "Crown", "Dawn",
];
const NAME_ENDS: &[&str] = &[
    "ford", "wick", "bury", "dale", "holm", "stead", "ton", "mere", "field", "bridge",
    "watch", "haven", "reach", "crest", "fall", "gate", "hollow", "moor", "ridge",
    "shore", "wood", "forge", "market", "keep", "port", "vale",
];

fn place_name(seed: u32, kind: PlaceKind, index: usize, used: &mut Vec<String>) -> String {
    let h = mix(seed, id_seed(kind.id()) ^ (index as u32).wrapping_mul(0x45d9_f3b));
    let start = NAME_STARTS[(h as usize) % NAME_STARTS.len()];
    let end = NAME_ENDS[((h >> 8) as usize) % NAME_ENDS.len()];
    let mut name = format!("{start}{end}");
    let mut salt = 0u32;
    while used.iter().any(|other| other == &name) {
        salt = salt.wrapping_add(1);
        let alt_end = NAME_ENDS[((h >> 8).wrapping_add(salt) as usize) % NAME_ENDS.len()];
        name = format!("{start}{alt_end}");
        if salt > NAME_ENDS.len() as u32 {
            name = format!("{start}{end}{}", salt);
        }
    }
    used.push(name.clone());
    name
}

fn base_z_for(land: &Land, center: Vec2<i32>) -> i32 {
    land.get_surface_alt_approx(center).floor() as i32 + 1
}

fn kind_targets() -> [(PlaceKind, usize); 14] {
    [
        (PlaceKind::Capital, CAPITAL_COUNT),
        (PlaceKind::City, CITY_COUNT),
        (PlaceKind::Town, TOWN_COUNT),
        (PlaceKind::Village, VILLAGE_COUNT),
        (PlaceKind::Farmstead, FARMSTEAD_COUNT),
        (PlaceKind::RuinSmall, RUIN_SMALL_COUNT),
        (PlaceKind::RuinMedium, RUIN_MEDIUM_COUNT),
        (PlaceKind::RuinLarge, RUIN_LARGE_COUNT),
        (PlaceKind::Watchtower, WATCHTOWER_COUNT),
        (PlaceKind::Shrine, SHRINE_COUNT),
        (PlaceKind::BanditCamp, BANDIT_CAMP_COUNT),
        (PlaceKind::DungeonEntrance, DUNGEON_ENTRANCE_COUNT),
        (PlaceKind::Bridge, BRIDGE_COUNT),
        (PlaceKind::Dock, DOCK_COUNT),
    ]
}

/// Plan all overworld places for a seed. Places sit on dry land, never on a
/// river, clear of native sites, caves, sky islands and other places.
pub fn plan_overworld_places(
    seed: u32,
    land: &Land,
    site_centers: &[Vec2<i32>],
    overworld: &OverworldPlan,
) -> PlacesPlan {
    let mut plan = PlacesPlan {
        seed,
        places: Vec::new(),
    };
    let size = land.size(); // chunks
    let world_size = size.map(|e| e as i32 * CHUNK);
    let mut avoid: Vec<(Vec2<i32>, i32)> = Vec::new();
    for cave in &overworld.caves {
        if let Some(def) = CAVE_BIOMES.get(cave.biome_index) {
            avoid.push((cave.center, def.radius + 32));
        }
    }
    for island in &overworld.islands {
        if let Some(def) = SKY_ISLANDS.get(island.island_index) {
            avoid.push((island.center, def.radius + 32));
        }
    }
    let mut used_names: Vec<String> = Vec::new();
    let mut kind_index = 0usize;
    for (kind, target) in kind_targets() {
        for index in 0..target {
            let radius = kind.radius();
            let margin = WORLD_EDGE_MARGIN + radius;
            let mut placed = false;
            for attempt in 0..PLACE_ATTEMPTS {
                let h1 = hash_u32(
                    seed ^ id_seed(kind.id())
                        ^ (kind_index as u32).wrapping_mul(0x9e37_79b9)
                        ^ attempt.wrapping_mul(0x85eb_ca6b),
                );
                let h2 = hash_u32(h1 ^ 0xc2b2_ae35);
                if world_size.x <= margin * 2 || world_size.y <= margin * 2 {
                    break;
                }
                let x = margin + (h1 as i64 % (world_size.x - margin * 2) as i64) as i32;
                let y = margin + (h2 as i64 % (world_size.y - margin * 2) as i64) as i32;
                let center = Vec2::new(x, y);
                if !footprint_has_no_river(land, center, radius) {
                    continue;
                }
                let facing = if kind == PlaceKind::Dock {
                    if !footprint_is_land_small(land, center, 12) {
                        continue;
                    }
                    match find_shore_direction(land, center) {
                        Some(dir) => dir,
                        None => continue,
                    }
                } else {
                    if !footprint_is_dry_land(land, center, radius) {
                        continue;
                    }
                    Vec2::zero()
                };
                if kind != PlaceKind::Dock && !footprint_is_dry_land(land, center, radius) {
                    continue;
                }
                if site_centers
                    .iter()
                    .any(|site| !far_enough(center, *site, radius + SITE_CLEARANCE))
                {
                    continue;
                }
                if avoid
                    .iter()
                    .any(|(other, r)| !far_enough(center, *other, radius + *r))
                {
                    continue;
                }
                if plan
                    .places
                    .iter()
                    .any(|other| !squares_apart(center, radius, other.center, other.radius, PLACE_GAP))
                {
                    continue;
                }
                // For docks, keep the pier direction clear of another place.
                let base_z = base_z_for(land, center);
                let name = place_name(seed, kind, index, &mut used_names);
                plan.places.push(Place {
                    kind,
                    center,
                    radius,
                    base_z,
                    layout: (index % 3) as u8,
                    facing,
                    name,
                });
                placed = true;
                break;
            }
            let _ = placed;
        }
        kind_index += 1;
    }
    plan
}

fn footprint_is_land_small(land: &Land, center: Vec2<i32>, radius: i32) -> bool {
    let min_c = (center - Vec2::broadcast(radius)).map(|e| e.div_euclid(CHUNK));
    let max_c = (center + Vec2::broadcast(radius)).map(|e| e.div_euclid(CHUNK));
    for cy in min_c.y..=max_c.y {
        for cx in min_c.x..=max_c.x {
            if let Some(chunk) = land.get_chunk(Vec2::new(cx, cy)) {
                if chunk.is_underwater()
                    || chunk.river.is_ocean()
                    || chunk.river.is_lake()
                    || chunk.river.is_river()
                    || chunk.alt <= CONFIG.sea_level + 4.0
                {
                    return false;
                }
            } else {
                return false;
            }
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Building
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct HouseSpec {
    wall: &'static str,
    trim: &'static str,
    floor: &'static str,
    roof: &'static str,
    ridge: &'static str,
    door_lib: &'static str,
    frame: &'static str,
    furnace: &'static str,
    wall_h: i32,
}

struct Builder<'a, 'b> {
    canvas: &'a mut Canvas<'b>,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    center: Vec2<i32>,
    base_z: i32,
    seed: u32,
    name: String,
    layout: u8,
    rng: u32,
}

impl<'a, 'b> Builder<'a, 'b> {
    fn new(
        canvas: &'a mut Canvas<'b>,
        chunk_wpos2d: Vec2<i32>,
        chunk_size: Vec2<i32>,
        place: &Place,
        base_z: i32,
    ) -> Self {
        Self {
            canvas,
            chunk_wpos2d,
            chunk_size,
            center: place.center,
            base_z,
            seed: mix(place_seed(place), id_seed(place.kind.id())),
            name: place.name.clone(),
            layout: place.layout,
            rng: mix(place_seed(place), 0x1234_5678),
        }
    }

    fn next_rand(&mut self) -> u32 {
        self.rng = self.rng.wrapping_add(0x9e37_79b9);
        hash_u32(self.rng)
    }

    fn in_chunk(&self, pos: Vec3<i32>) -> bool {
        in_chunk(pos.xy(), self.chunk_wpos2d, self.chunk_size)
    }

    fn set(&mut self, pos: Vec3<i32>, id: &'static str) {
        if self.in_chunk(pos) {
            self.canvas.set(pos, lib_block(id));
        }
    }

    fn set_block(&mut self, pos: Vec3<i32>, block: Block) {
        if self.in_chunk(pos) {
            self.canvas.set(pos, block);
        }
    }

    fn clear(&mut self, pos: Vec3<i32>) {
        if self.in_chunk(pos) {
            self.canvas.set(pos, Block::empty());
        }
    }

    fn sprite(&mut self, pos: Vec3<i32>, sprite: SpriteKind, cfg: Option<SpriteCfg>) {
        if self.in_chunk(pos) {
            self.canvas.set(pos, Block::air(sprite));
            if let Some(cfg) = cfg {
                self.canvas.set_sprite_cfg(pos, cfg);
            }
        }
    }

    fn chest(&mut self, pos: Vec3<i32>, loot: Option<&'static str>) {
        let cfg = loot.map(|table| SpriteCfg {
            loot_table: Some(table.to_owned()),
            ..Default::default()
        });
        self.sprite(pos, SpriteKind::Chest, cfg);
    }

    fn sign(&mut self, pos: Vec3<i32>, text: String) {
        let cfg = SpriteCfg {
            content: Some(Content::Plain(text)),
            ..Default::default()
        };
        self.sprite(pos, SpriteKind::Sign, Some(cfg));
    }

    fn fill_ground(&mut self, rx: i32, ry: i32, foundation: &'static str, floor: &'static str) {
        for dy in -ry..=ry {
            for dx in -rx..=rx {
                let xy = self.center + Vec2::new(dx, dy);
                if !in_chunk(xy, self.chunk_wpos2d, self.chunk_size) {
                    continue;
                }
                let x = xy.x;
                let y = xy.y;
                for z in (self.base_z - 18)..self.base_z {
                    self.set(Vec3::new(x, y, z), foundation);
                }
                self.set(Vec3::new(x, y, self.base_z - 1), floor);
                for z in self.base_z..(self.base_z + 30) {
                    self.clear(Vec3::new(x, y, z));
                }
            }
        }
    }

    fn pad_radius(&mut self, radius: i32, foundation: &'static str, floor: &'static str) {
        let r = radius;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                let xy = self.center + Vec2::new(dx, dy);
                if !in_chunk(xy, self.chunk_wpos2d, self.chunk_size) {
                    continue;
                }
                for z in (self.base_z - 18)..self.base_z {
                    self.set(Vec3::new(xy.x, xy.y, z), foundation);
                }
                self.set(Vec3::new(xy.x, xy.y, self.base_z - 1), floor);
                for z in self.base_z..(self.base_z + 30) {
                    self.clear(Vec3::new(xy.x, xy.y, z));
                }
            }
        }
    }

    fn floor_rect(&mut self, x0: i32, x1: i32, y0: i32, y1: i32, id: &'static str) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(Vec3::new(x, y, self.base_z - 1), id);
            }
        }
    }

    fn fill_rect(&mut self, x0: i32, x1: i32, y0: i32, y1: i32, z0: i32, z1: i32, id: &'static str) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    self.set(Vec3::new(x, y, z), id);
                }
            }
        }
    }

    fn path_line_x(&mut self, y: i32, half_width: i32, from: i32, to: i32, id: &'static str) {
        for dy in -half_width..=half_width {
            for dx in from..=to {
                self.set(Vec3::new(self.center.x + dx, self.center.y + y + dy, self.base_z - 1), id);
            }
        }
    }

    fn path_line_y(&mut self, x: i32, half_width: i32, from: i32, to: i32, id: &'static str) {
        for dx in -half_width..=half_width {
            for dy in from..=to {
                self.set(Vec3::new(self.center.x + x + dx, self.center.y + dy, self.base_z - 1), id);
            }
        }
    }

    fn path_tile(&mut self, x: i32, y: i32, id: &'static str) {
        self.set(Vec3::new(x, y, self.base_z - 1), id);
    }

    fn lamp_post(&mut self, x: i32, y: i32) {
        self.set(Vec3::new(x, y, self.base_z), "wood_oak_log");
        self.set(Vec3::new(x, y, self.base_z + 1), "wood_oak_log");
        self.set(Vec3::new(x, y, self.base_z + 2), "wood_oak_log");
        self.set(Vec3::new(x, y, self.base_z + 3), "lantern_iron");
        self.set(Vec3::new(x, y, self.base_z - 1), "stonefam_cobble_block");
    }

    fn well(&mut self, x: i32, y: i32) {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let pos = Vec3::new(x + dx, y + dy, self.base_z);
                if dx == 0 && dy == 0 {
                    self.set_block(pos, Block::water(SpriteKind::Empty));
                    self.set_block(Vec3::new(x + dx, y + dy, self.base_z - 1), Block::water(SpriteKind::Empty));
                } else {
                    self.set(pos, "stonefam_cobble_block");
                    self.set(Vec3::new(x + dx, y + dy, self.base_z - 1), "stonefam_cobble_block");
                }
            }
        }
        self.set(Vec3::new(x - 2, y, self.base_z), "stonefam_cobble_block");
        self.set(Vec3::new(x + 2, y, self.base_z), "stonefam_cobble_block");
        self.set(Vec3::new(x, y - 2, self.base_z), "stonefam_cobble_block");
        self.set(Vec3::new(x, y + 2, self.base_z), "stonefam_cobble_block");
        self.set(Vec3::new(x - 2, y, self.base_z + 1), "wood_oak_fence");
        self.set(Vec3::new(x + 2, y, self.base_z + 1), "wood_oak_fence");
        self.set(Vec3::new(x, y - 2, self.base_z + 1), "wood_oak_fence");
        self.set(Vec3::new(x, y + 2, self.base_z + 1), "wood_oak_fence");
        self.set(Vec3::new(x - 2, y, self.base_z + 2), "roof_ridge_tile");
        self.set(Vec3::new(x + 2, y, self.base_z + 2), "roof_ridge_tile");
        self.set(Vec3::new(x, y - 2, self.base_z + 2), "roof_ridge_tile");
        self.set(Vec3::new(x, y + 2, self.base_z + 2), "roof_ridge_tile");
        self.set(Vec3::new(x - 2, y, self.base_z + 3), "roof_ridge_tile");
        self.set(Vec3::new(x + 2, y, self.base_z + 3), "roof_ridge_tile");
        self.set(Vec3::new(x, y - 2, self.base_z + 3), "roof_ridge_tile");
        self.set(Vec3::new(x, y + 2, self.base_z + 3), "roof_ridge_tile");
    }

    fn farm_plot(&mut self, cx: i32, cy: i32, w: i32, d: i32) {
        let x0 = cx - w / 2;
        let y0 = cy - d / 2;
        let crops = [
            "crop_wheat_ripe",
            "crop_carrot_ripe",
            "crop_potato_ripe",
            "crop_cabbage_ripe",
            "crop_pumpkin_ripe",
        ];
        for dy in 0..d {
            for dx in 0..w {
                let x = x0 + dx;
                let y = y0 + dy;
                let soil = if dy % 2 == 0 { "soil_loam" } else { "soil_silt" };
                self.set(Vec3::new(x, y, self.base_z - 1), soil);
                if dx > 0 && dx < w - 1 && dy > 0 && dy < d - 1 {
                    let crop = crops[((dx + dy) as usize) % crops.len()];
                    self.set(Vec3::new(x, y, self.base_z), crop);
                }
            }
        }
        for dx in 0..w {
            self.set(Vec3::new(x0 + dx, y0, self.base_z), "wood_oak_fence");
            self.set(Vec3::new(x0 + dx, y0 + d - 1, self.base_z), "wood_oak_fence");
        }
        for dy in 1..d - 1 {
            self.set(Vec3::new(x0, y0 + dy, self.base_z), "wood_oak_fence");
            self.set(Vec3::new(x0 + w - 1, y0 + dy, self.base_z), "wood_oak_fence");
        }
        // Leave a gap in the front fence as the field gate.
        let gate_x = x0 + w / 2;
        self.clear(Vec3::new(gate_x, y0 + d - 1, self.base_z));
    }

    fn house(
        &mut self,
        cx: i32,
        cy: i32,
        w: i32,
        d: i32,
        spec: HouseSpec,
        door_south: bool,
        loot: Option<&'static str>,
        chests: usize,
        furnish: bool,
        variant: u8,
    ) {
        let x0 = cx - w / 2;
        let x1 = x0 + w - 1;
        let y0 = cy - d / 2;
        let y1 = y0 + d - 1;
        let wall_h = spec.wall_h.max(3);
        self.floor_rect(x0, x1, y0, y1, spec.floor);
        // Walls.
        for z in self.base_z..(self.base_z + wall_h) {
            for x in x0..=x1 {
                self.set(Vec3::new(x, y0, z), spec.wall);
                self.set(Vec3::new(x, y1, z), spec.wall);
            }
            for y in (y0 + 1)..y1 {
                self.set(Vec3::new(x0, y, z), spec.wall);
                self.set(Vec3::new(x1, y, z), spec.wall);
            }
            for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
                self.set(Vec3::new(x, y, z), spec.trim);
            }
        }
        // Clear the interior.
        for y in (y0 + 1)..y1 {
            for x in (x0 + 1)..x1 {
                for z in self.base_z..(self.base_z + wall_h) {
                    self.clear(Vec3::new(x, y, z));
                }
            }
        }
        // Door opening on the front wall.
        let door_y = if door_south { y1 } else { y0 };
        let door_x = cx;
        let door_ori = if door_south { 0 } else { 2 };
        self.set_block(Vec3::new(door_x, door_y, self.base_z), door_block(door_ori));
        self.set_block(Vec3::new(door_x, door_y, self.base_z + 1), door_block(door_ori));
        self.set(Vec3::new(door_x, door_y, self.base_z + 2), spec.door_lib);
        // A clear step outside the door.
        self.path_tile(door_x, door_y + if door_south { 1 } else { -1 }, "path");
        // Window sills and working window sprites on both long walls.
        for x in ((x0 + 2)..=(x1 - 2)).step_by(2) {
            let positions = [
                (x, y0),
                (x, y1),
            ];
            for (wx, wy) in positions {
                if wy == door_y && (wx - door_x).abs() <= 1 {
                    continue;
                }
                if self.base_z + 1 < self.base_z + wall_h {
                    self.set(Vec3::new(wx, wy, self.base_z), spec.frame);
                    self.set_block(Vec3::new(wx, wy, self.base_z + 1), window_block());
                }
            }
        }
        for y in ((y0 + 2)..=(y1 - 2)).step_by(2) {
            if self.base_z + 1 < self.base_z + wall_h {
                self.set(Vec3::new(x0, y, self.base_z), spec.frame);
                self.set(Vec3::new(x1, y, self.base_z), spec.frame);
                self.set_block(Vec3::new(x0, y, self.base_z + 1), window_block());
                self.set_block(Vec3::new(x1, y, self.base_z + 1), window_block());
            }
        }
        // Gable roof with an overhang and a ridge along x.
        let roof_base = self.base_z + wall_h;
        let ridge_y = (y0 + y1) / 2;
        for y in (y0 - 1)..=(y1 + 1) {
            let k = (y - (y0 - 1)).min((y1 + 1) - y);
            let rz = roof_base + k;
            for x in (x0 - 1)..=(x1 + 1) {
                let id = if y == ridge_y || (d % 2 == 0 && y == ridge_y + 1) {
                    spec.ridge
                } else {
                    spec.roof
                };
                self.set(Vec3::new(x, y, rz), id);
            }
            if rz > roof_base {
                for z in roof_base..rz {
                    self.set(Vec3::new(x0, y, z), spec.wall);
                    self.set(Vec3::new(x1, y, z), spec.wall);
                }
            }
        }
        if variant % 3 == 0 {
            let ch_x = x0 + 2;
            let ch_y = y0 + 2;
            let k = (ch_y - (y0 - 1)).min((y1 + 1) - ch_y);
            let rz = roof_base + k;
            self.set(Vec3::new(ch_x, ch_y, rz + 1), "chimney_stone");
            self.set(Vec3::new(ch_x, ch_y, rz + 2), "chimney_stone");
        }
        if furnish {
            // Bed, table and bookshelf in the corners.
            self.set(Vec3::new(x0 + 1, y0 + 1, self.base_z), if variant % 2 == 0 { "bed_red" } else { "bed_blue" });
            if x1 - 1 > x0 + 1 {
                self.set(Vec3::new(x1 - 1, y0 + 1, self.base_z), spec.furnace);
                self.set(Vec3::new(x0 + 1, y1 - 1, self.base_z), "table_oak");
                self.set(Vec3::new(x0 + 2, y1 - 1, self.base_z), "chair_oak");
            }
            // Hanging library lantern inside.
            self.set(Vec3::new(cx, cy, self.base_z + wall_h - 1), "lantern_copper");
            // Chests in the rear corners.
            let mut placed = 0;
            for (tx, ty) in [(x1 - 1, y1 - 1), (x1 - 1, y0 + 1)] {
                if placed >= chests || tx <= x0 || ty <= y0 {
                    continue;
                }
                if tx == x1 - 1 && ty == y0 + 1 && x1 - 1 > x0 + 1 {
                    // Keep the table/furniture spot free.
                    if placed == 0 && chests > 0 {
                        self.chest(Vec3::new(tx, ty, self.base_z), loot);
                        placed += 1;
                    }
                    continue;
                }
                self.chest(Vec3::new(tx, ty, self.base_z), loot);
                placed += 1;
            }
        } else if chests > 0 {
            self.chest(Vec3::new(x0 + 1, y1 - 1, self.base_z), loot);
            if chests > 1 {
                self.chest(Vec3::new(x1 - 1, y1 - 1, self.base_z), loot);
            }
        }
        if variant % 4 == 1 {
            self.set(Vec3::new(x0 + 1, y1 - 1, self.base_z + 1), "flower_pot_stone");
        }
    }

    fn stall(&mut self, cx: i32, cy: i32, banner: &'static str, loot: Option<&'static str>, variant: u8) {
        let x0 = cx - 2;
        let x1 = cx + 2;
        let y0 = cy - 1;
        let y1 = cy + 1;
        self.floor_rect(x0 - 1, x1 + 1, y0 - 1, y1 + 1, "stonefam_polished_block");
        for x in [x0, x1] {
            for y in [y0, y1] {
                for z in self.base_z..(self.base_z + 3) {
                    self.set(Vec3::new(x, y, z), "wood_oak_log");
                }
            }
        }
        // Roof and banner.
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(Vec3::new(x, y, self.base_z + 3), "wood_oak_slab");
            }
        }
        self.set(Vec3::new(cx, y0, self.base_z + 2), banner);
        self.set(Vec3::new(cx, y0, self.base_z + 1), banner);
        // Counter and goods.
        for x in x0..=x1 {
            self.set(Vec3::new(x, y1, self.base_z), "wood_oak_planks");
        }
        self.set(Vec3::new(x0 + 1, y0 + 1, self.base_z), if variant % 2 == 0 { "crate_oak" } else { "barrel_oak" });
        self.set(Vec3::new(x1 - 1, y0 + 1, self.base_z), "crate_oak");
        self.set(Vec3::new(cx, y0 + 1, self.base_z), "lantern_iron");
        if let Some(loot) = loot {
            self.chest(Vec3::new(cx, y0, self.base_z), Some(loot));
        }
        self.path_tile(cx, y1 + 1, "stonefam_polished_block");
    }

    fn workshop_inside(&mut self, cx: i32, cy: i32, w: i32, d: i32) {
        let x0 = cx - w / 2;
        let x1 = x0 + w - 1;
        let y0 = cy - d / 2;
        let y1 = y0 + d - 1;
        // Library smithing blocks line the back wall.
        let back = [
            "smithing_forge",
            "smithing_bellows",
            "smithing_quench",
            "smithing_grindstone",
            "smithing_smithing_table",
        ];
        for (i, id) in back.iter().enumerate() {
            let tx = x0 + 1 + i as i32;
            if tx < x1 {
                self.set(Vec3::new(tx, y0 + 1, self.base_z), id);
            }
        }
        self.set(Vec3::new(x1 - 1, y0 + 1, self.base_z), "smithing_anvil");
        // Real anvil and forge sprites so the player can smith and heat here.
        self.sprite(Vec3::new(x1 - 2, y1 - 1, self.base_z), SpriteKind::Forge, None);
        self.sprite(Vec3::new(x1 - 3, y1 - 1, self.base_z), SpriteKind::Anvil, None);
        self.set(Vec3::new(x0 + 1, y1 - 1, self.base_z), "lantern_iron");
        self.chest(Vec3::new(x0 + 1, y1 - 2, self.base_z), chest_loot());
    }

    fn bakery_inside(&mut self, cx: i32, cy: i32, w: i32, d: i32) {
        let x0 = cx - w / 2;
        let x1 = x0 + w - 1;
        let y0 = cy - d / 2;
        let y1 = y0 + d - 1;
        self.set(Vec3::new(x0 + 1, y0 + 1, self.base_z), "oven_brick");
        self.set(Vec3::new(x0 + 2, y0 + 1, self.base_z), "oven_brick");
        self.set(Vec3::new(x0 + 1, y0 + 1, self.base_z + 1), "oven_brick");
        self.set(Vec3::new(x1 - 1, y0 + 1, self.base_z), "table_oak");
        self.set(Vec3::new(x1 - 2, y0 + 1, self.base_z), "table_oak");
        self.set(Vec3::new(x1 - 1, y1 - 1, self.base_z), "barrel_oak");
        self.set(Vec3::new(x1 - 2, y1 - 1, self.base_z), "crate_oak");
        self.set(Vec3::new(cx, cy, self.base_z + 3), "lantern_copper");
        self.chest(Vec3::new(x0 + 1, y1 - 1, self.base_z), food_loot());
        self.sprite(Vec3::new(x0 + 1, y1 - 1, self.base_z + 1), SpriteKind::Window1, None);
    }

    fn tavern_inside(&mut self, cx: i32, cy: i32, w: i32, d: i32) {
        let x0 = cx - w / 2;
        let x1 = x0 + w - 1;
        let y0 = cy - d / 2;
        let y1 = y0 + d - 1;
        for x in [x0 + 2, x1 - 2] {
            self.set(Vec3::new(x, cy, self.base_z), "table_oak");
            self.set(Vec3::new(x, cy - 1, self.base_z), "chair_oak");
            self.set(Vec3::new(x, cy + 1, self.base_z), "chair_oak");
        }
        for x in (x0 + 1)..x1 {
            if x == cx {
                continue;
            }
            self.set(Vec3::new(x, y0 + 1, self.base_z), "barrel_oak");
        }
        self.set(Vec3::new(x0 + 1, y1 - 1, self.base_z), "bookshelf_oak");
        self.set(Vec3::new(cx, cy, self.base_z + 3), "lantern_copper");
        self.set(Vec3::new(cx, y0 + 1, self.base_z + 1), "banner_red");
        self.chest(Vec3::new(x1 - 1, y1 - 1, self.base_z), food_loot());
    }

    fn build_place(&mut self, place: &Place) {
        match place.kind {
            PlaceKind::Village => self.build_village(place),
            PlaceKind::Town => self.build_town(place),
            PlaceKind::City => self.build_city(place, false),
            PlaceKind::Capital => self.build_city(place, true),
            PlaceKind::Farmstead => self.build_farmstead(place),
            PlaceKind::RuinSmall => self.build_ruin(place, 7, 6, 1),
            PlaceKind::RuinMedium => self.build_ruin(place, 11, 9, 2),
            PlaceKind::RuinLarge => self.build_ruin(place, 16, 12, 3),
            PlaceKind::Watchtower => self.build_watchtower(place),
            PlaceKind::Shrine => self.build_shrine(place),
            PlaceKind::BanditCamp => self.build_bandit_camp(place),
            PlaceKind::DungeonEntrance => self.build_dungeon_entrance(place),
            PlaceKind::Bridge => self.build_bridge(place),
            PlaceKind::Dock => self.build_dock(place),
        }
    }

    fn village_spec(&self, layout: u8, variant: u8) -> HouseSpec {
        match layout % 3 {
            0 => HouseSpec {
                wall: if variant % 2 == 0 { "stonefam_cobble_block" } else { "stonefam_mossy_block" },
                trim: "wood_oak_log",
                floor: "wood_oak_planks",
                roof: "roof_ridge_tile",
                ridge: "roof_ridge_dark",
                door_lib: "wood_oak_door",
                frame: "window_frame_oak",
                furnace: "bookshelf_oak",
                wall_h: 4,
            },
            1 => HouseSpec {
                wall: if variant % 2 == 0 { "stonefam_sandstone_block" } else { "stonefam_mossy_block" },
                trim: "wood_oak_log",
                floor: "wood_oak_planks",
                roof: "roof_ridge_dark",
                ridge: "roof_ridge_tile",
                door_lib: "wood_pine_door",
                frame: "window_frame_dark",
                furnace: "table_oak",
                wall_h: 4,
            },
            _ => HouseSpec {
                wall: "wood_oak_planks",
                trim: "wood_oak_log",
                floor: "wood_oak_planks",
                roof: "roof_ridge_slate",
                ridge: "roof_ridge_tile",
                door_lib: "planks_oak_door",
                frame: "window_frame_oak",
                furnace: "bookshelf_oak",
                wall_h: 4,
            },
        }
    }

    fn village_slots(layout: u8) -> &'static [(i32, i32)] {
        match layout % 3 {
            0 => &[
                (-24, -16), (-11, -23), (5, -24), (20, -21), (24, -7),
                (24, 10), (12, 23), (-4, 24), (-20, 21), (-25, 6),
            ],
            1 => &[
                (-24, -16), (-11, -23), (6, -24), (21, -20), (24, -4),
                (22, 12), (12, 22), (4, 23), (-20, 20), (-25, 6),
            ],
            _ => &[
                (-25, -17), (-11, -21), (5, -21), (21, -18), (25, -10),
                (25, 10), (20, 20), (5, 22), (-11, 21), (-25, 16),
            ],
        }
    }

    fn build_village(&mut self, place: &Place) {
        let layout = self.layout % 3;
        self.fill_ground(28, 28, "stonefam_mossy_block", "stonefam_mossy_block");
        let c = self.center;
        // Paths for this layout.
        match layout {
            0 => {
                self.path_line_x(0, 1, -30, 30, "path");
                self.path_line_y(0, 1, -30, 30, "path");
            },
            1 => {
                self.path_line_x(0, 1, -30, 30, "path");
                self.path_line_y(0, 1, 1, 30, "path");
            },
            _ => {
                self.path_line_x(-6, 1, -30, 30, "path");
                self.path_line_x(6, 1, -30, 30, "path");
                self.path_line_y(0, 1, -7, 7, "path");
            },
        }
        // Well, farm plot, storage and lamp posts.
        let (well, farm, storage) = match layout {
            0 => ((5, 4), (-10, -10), (10, -10)),
            1 => ((-5, 4), (11, -9), (-11, -9)),
            _ => ((5, 0), (-11, 0), (12, 0)),
        };
        self.well(c.x + well.0, c.y + well.1);
        self.farm_plot(c.x + farm.0, c.y + farm.1, 7, 6);
        let storage_spec = HouseSpec {
            wall: "wood_oak_planks",
            trim: "wood_oak_log",
            floor: "wood_oak_planks",
            roof: "roof_ridge_dark",
            ridge: "roof_ridge_tile",
            door_lib: "wood_oak_door",
            frame: "window_frame_oak",
            furnace: "bookshelf_oak",
            wall_h: 4,
        };
        let store_cy = c.y + storage.1;
        self.house(
            c.x + storage.0,
            store_cy,
            6,
            5,
            storage_spec,
            store_cy <= c.y,
            chest_loot(),
            2,
            true,
            2,
        );
        self.set(Vec3::new(c.x + storage.0 + 3, c.y + storage.1 + 2, self.base_z), "crate_oak");
        self.set(Vec3::new(c.x + storage.0 - 3, c.y + storage.1 + 2, self.base_z), "barrel_oak");
        self.lamp_post(c.x + well.0 + 3, c.y + well.1);
        self.lamp_post(c.x - 2, c.y + 2);
        if layout == 2 {
            self.lamp_post(c.x + 2, c.y - 2);
        }
        self.sign(
            Vec3::new(c.x + well.0, c.y + well.1 + 3, self.base_z),
            format!("{} - Village", self.name),
        );
        let count = 5 + (mix(self.seed, layout as u32 * 7 + 1) % 6) as usize;
        let slots = Self::village_slots(layout);
        for i in 0..count.min(slots.len()) {
            let (dx, dy) = slots[i];
            let cy = c.y + dy;
            let variant = (self.next_rand() & 0xff) as u8;
            let spec = self.village_spec(layout, variant);
            let (w, d) = if i % 3 == 0 { (8, 6) } else if i % 3 == 1 { (7, 6) } else { (7, 7) };
            self.house(
                c.x + dx,
                cy,
                w,
                d,
                spec,
                cy <= c.y,
                chest_loot(),
                if i % 3 == 0 { 1 } else { 0 },
                true,
                variant,
            );
            if i % 2 == 0 {
                let side = if i % 4 == 0 { 1 } else { -1 };
                self.set(Vec3::new(c.x + dx + side * (w / 2 + 1), cy, self.base_z), "barrel_oak");
            }
        }
        let _ = place;
    }

    fn town_slots() -> &'static [(i32, i32)] {
        &[
            (-40, -40), (-27, -40), (-14, -40), (14, -40), (27, -40), (40, -40),
            (-40, -27), (-14, -27), (14, -27), (40, -27),
            (-40, -14), (-27, -14), (-14, -14), (14, -14), (27, -14), (40, -14),
            (-40, 14), (-27, 14), (-14, 14), (14, 14), (27, 14), (40, 14),
            (-40, 27), (-14, 27), (14, 27), (40, 27),
            (-40, 40), (-27, 40), (-14, 40), (14, 40), (27, 40), (40, 40),
        ]
    }

    fn build_town(&mut self, place: &Place) {
        let c = self.center;
        self.fill_ground(66, 66, "stonefam_cobble_block", "stonefam_cobble_block");
        self.path_line_x(0, 2, -64, 64, "path");
        self.path_line_y(0, 2, -64, 64, "path");
        self.floor_rect(c.x - 9, c.x + 9, c.y - 9, c.y + 9, "stonefam_polished_block");
        // Market stalls and a town sign on the square.
        let stall_banners = ["banner_red", "banner_blue", "banner_green", "banner_yellow"];
        for (i, (dx, dy)) in [(-6, -6), (6, -6), (-6, 6), (6, 6)].iter().enumerate() {
            self.stall(
                c.x + dx,
                c.y + dy,
                stall_banners[i % stall_banners.len()],
                chest_loot(),
                i as u8,
            );
        }
        for (dx, dy) in [(-10, -10), (10, -10), (-10, 10), (10, 10)] {
            self.lamp_post(c.x + dx, c.y + dy);
        }
        self.sign(Vec3::new(c.x, c.y - 8, self.base_z), format!("{} - Town", self.name));
        let brick = HouseSpec {
            wall: "stonefam_bricks_block",
            trim: "wood_oak_log",
            floor: "stonefam_polished_block",
            roof: "roof_ridge_tile",
            ridge: "roof_ridge_dark",
            door_lib: "wood_oak_door",
            frame: "window_frame_oak",
            furnace: "bookshelf_oak",
            wall_h: 5,
        };
        // Town hall north-west of the square.
        self.house(c.x - 27, c.y - 27, 14, 10, brick, true, chest_loot(), 2, true, 1);
        self.set(Vec3::new(c.x - 30, c.y - 23, self.base_z + 3), "banner_blue");
        self.set(Vec3::new(c.x - 24, c.y - 23, self.base_z + 3), "banner_blue");
        // Workshop north-east: library smithing blocks, real forge and anvil.
        let workshop = HouseSpec {
            wall: "stonefam_granite_block",
            trim: "wood_oak_log",
            floor: "stonefam_cobble_block",
            roof: "roof_ridge_slate",
            ridge: "roof_ridge_tile",
            door_lib: "wood_pine_door",
            frame: "window_frame_dark",
            furnace: "smithing_smithing_table",
            wall_h: 5,
        };
        self.house(c.x + 27, c.y - 27, 12, 9, workshop, true, None, 0, false, 0);
        self.workshop_inside(c.x + 27, c.y - 27, 12, 9);
        self.set(Vec3::new(c.x + 24, c.y - 31, self.base_z + 4), "banner_red");
        // Bakery south-west.
        let bakery = HouseSpec {
            wall: "stonefam_sandstone_block",
            trim: "wood_oak_log",
            floor: "stonefam_cobble_block",
            roof: "roof_ridge_tile",
            ridge: "roof_ridge_dark",
            door_lib: "wood_birch_door",
            frame: "window_frame_oak",
            furnace: "oven_stone",
            wall_h: 4,
        };
        self.house(c.x - 27, c.y + 27, 10, 8, bakery, false, None, 0, false, 2);
        self.bakery_inside(c.x - 27, c.y + 27, 10, 8);
        self.set(Vec3::new(c.x - 30, c.y + 31, self.base_z + 3), "sign_oak");
        // Tavern south-east.
        let tavern = HouseSpec {
            wall: "wood_oak_planks",
            trim: "wood_oak_log",
            floor: "wood_oak_planks",
            roof: "roof_ridge_dark",
            ridge: "roof_ridge_tile",
            door_lib: "planks_oak_door",
            frame: "window_frame_oak",
            furnace: "table_oak",
            wall_h: 5,
        };
        self.house(c.x + 27, c.y + 27, 12, 9, tavern, false, None, 0, false, 3);
        self.tavern_inside(c.x + 27, c.y + 27, 12, 9);
        self.set(Vec3::new(c.x + 27, c.y + 36, self.base_z + 3), "banner_red");
        // Generic homes and shops to reach 15 to 29 town buildings.
        let special_rects = [
            (Vec2::new(c.x - 27, c.y - 27), 7, 5),
            (Vec2::new(c.x + 27, c.y - 27), 6, 5),
            (Vec2::new(c.x - 27, c.y + 27), 5, 4),
            (Vec2::new(c.x + 27, c.y + 27), 6, 5),
        ];
        let mut slots: Vec<(i32, i32)> = Self::town_slots()
            .iter()
            .copied()
            .filter(|(dx, dy)| {
                let p = Vec2::new(c.x + dx, c.y + dy);
                if p.x.abs() - c.x.abs() < 12 && p.y.abs() - c.y.abs() < 12 {
                    // Central square area, handled by stalls.
                    if (p - c).map(|e| e.abs()).reduce_max() <= 11 {
                        return false;
                    }
                }
                !special_rects
                    .iter()
                    .any(|(sp, hw, hd)| (p.x - sp.x).abs() <= hw + 4 && (p.y - sp.y).abs() <= hd + 4)
                    && (p.x - c.x).abs() > 9
                    && (p.y - c.y).abs() > 9
                    && !places_rect_overlap(p, 5, 4, c, 10, 10)
            })
            .collect();
        slots.sort_by_key(|(dx, dy)| mix(self.seed, (*dx as u32) << 16 ^ (*dy as u32)));
        let target = 15 + (mix(self.seed, 77) % 15) as usize;
        let generic_needed = target.saturating_sub(4);
        let wall_choices = [
            "stonefam_cobble_block",
            "stonefam_bricks_block",
            "stonefam_sandstone_block",
            "wood_oak_planks",
            "stonefam_granite_block",
            "stonefam_limestone_block",
        ];
        let roof_choices = [
            "roof_ridge_tile",
            "roof_ridge_slate",
            "roof_ridge_dark",
            "roof_ridge_copper",
        ];
        for (i, (dx, dy)) in slots.into_iter().take(generic_needed).enumerate() {
            let cx = c.x + dx;
            let cy = c.y + dy;
            let variant = (self.next_rand() & 0xff) as u8;
            let spec = HouseSpec {
                wall: wall_choices[(i + self.seed as usize) % wall_choices.len()],
                trim: "wood_oak_log",
                floor: if i % 2 == 0 { "wood_oak_planks" } else { "stonefam_cobble_block" },
                roof: roof_choices[(i + variant as usize) % roof_choices.len()],
                ridge: "roof_ridge_tile",
                door_lib: if i % 2 == 0 { "wood_oak_door" } else { "wood_birch_door" },
                frame: if i % 2 == 0 { "window_frame_oak" } else { "window_frame_dark" },
                furnace: if i % 3 == 0 { "bookshelf_oak" } else { "table_oak" },
                wall_h: 4,
            };
            let w = if i % 3 == 0 { 9 } else { 8 };
            let d = 6;
            let is_shop = i % 3 == 0;
            self.house(
                cx,
                cy,
                w,
                d,
                spec,
                cy <= c.y,
                if is_shop { Some("common.loot_tables.sprite.chest") } else { chest_loot() },
                if is_shop { 1 } else if i % 2 == 0 { 1 } else { 0 },
                true,
                variant,
            );
            if is_shop {
                self.sign(
                    Vec3::new(cx + w / 2 + 1, cy, self.base_z),
                    "Shop".to_string(),
                );
                self.set(Vec3::new(cx, cy + d / 2 + 1, self.base_z), "shutter_oak");
            }
        }
        let _ = place;
    }

    fn special_city_rects(c: Vec2<i32>) -> [(Vec2<i32>, i32, i32); 2] {
        [
            (Vec2::new(c.x - 46, c.y - 46), 10, 8),
            (Vec2::new(c.x + 46, c.y - 46), 10, 8),
        ]
    }

    fn city_slots() -> &'static [(i32, i32)] {
        &[
            (-72, -72), (-59, -72), (-46, -72), (-33, -72), (-20, -72),
            (20, -72), (33, -72), (46, -72), (59, -72), (72, -72),
            (-72, -59), (-59, -59), (-33, -59), (-20, -59), (20, -59), (33, -59), (59, -59), (72, -59),
            (-72, -46), (-59, -46), (-33, -46), (-20, -46), (20, -46), (33, -46), (59, -46), (72, -46),
            (-72, -33), (-59, -33), (-46, -33), (-33, -33), (-20, -33), (20, -33), (33, -33), (46, -33), (59, -33), (72, -33),
            (-72, -20), (-59, -20), (-46, -20), (-33, -20), (-20, -20), (20, -20), (33, -20), (46, -20), (59, -20), (72, -20),
            (-72, 20), (-59, 20), (-46, 20), (-33, 20), (-20, 20), (20, 20), (33, 20), (46, 20), (59, 20), (72, 20),
            (-72, 33), (-59, 33), (-46, 33), (-33, 33), (-20, 33), (20, 33), (33, 33), (46, 33), (59, 33), (72, 33),
            (-72, 46), (-59, 46), (-33, 46), (-20, 46), (20, 46), (33, 46), (59, 46), (72, 46),
            (-72, 59), (-59, 59), (-33, 59), (-20, 59), (20, 59), (33, 59), (59, 59), (72, 59),
            (-72, 72), (-59, 72), (-46, 72), (-33, 72), (-20, 72), (20, 72), (33, 72), (46, 72), (59, 72), (72, 72),
        ]
    }

    fn build_city(&mut self, place: &Place, capital: bool) {
        let c = self.center;
        let wall_half = if capital { 96 } else { 88 };
        let pad_r = if capital { 102 } else { 92 };
        let wall_h = if capital { 6 } else { 5 };
        let floor_id = "stonefam_cobble_block";
        self.pad_radius(pad_r, "stonefam_cobble_block", floor_id);
        // Main streets cross the city and pass through the south gate.
        self.path_line_x(0, 2, -(wall_half - 4), wall_half - 4, "path");
        self.path_line_y(0, 2, -(wall_half - 4), wall_half, "path");
        // City wall with a south gate opening.
        for i in -wall_half..=wall_half {
            for t in 0..2 {
                let north_south = wall_half - t;
                for z in self.base_z..(self.base_z + wall_h) {
                    // Gate opening at the south wall.
                    let in_gate = i >= -5 && i <= 5;
                    if !(in_gate && north_south == wall_half - t) {
                        self.set(Vec3::new(c.x + i, c.y + north_south, z), "stonefam_granite_block");
                    }
                    self.set(Vec3::new(c.x + i, c.y - north_south, z), "stonefam_granite_block");
                    self.set(Vec3::new(c.x + north_south, c.y + i, z), "stonefam_granite_block");
                    self.set(Vec3::new(c.x - north_south, c.y + i, z), "stonefam_granite_block");
                }
                // Crenellations.
                if (i & 1) == 0 && !(i >= -5 && i <= 5) {
                    let top = self.base_z + wall_h;
                    self.set(Vec3::new(c.x + i, c.y + north_south, top), "stonefam_bricks_wall");
                    self.set(Vec3::new(c.x + i, c.y - north_south, top), "stonefam_bricks_wall");
                    self.set(Vec3::new(c.x + north_south, c.y + i, top), "stonefam_bricks_wall");
                    self.set(Vec3::new(c.x - north_south, c.y + i, top), "stonefam_bricks_wall");
                }
            }
        }
        // Gatehouse towers and working wide doors.
        for side in [-1, 1] {
            for gx in 6..=9 {
                for gy in (wall_half - 2)..=(wall_half + 2) {
                    for z in self.base_z..(self.base_z + wall_h + 2) {
                        self.set(Vec3::new(c.x + side * gx, c.y + gy, z), "stonefam_granite_block");
                    }
                }
                for z in self.base_z..(self.base_z + wall_h + 2) {
                    self.set(Vec3::new(c.x + side * gx, c.y + wall_half + 2, z), "stonefam_bricks_wall");
                }
            }
            self.set(
                Vec3::new(c.x + side * 7, c.y + wall_half, self.base_z - 1),
                "stonefam_polished_block",
            );
        }
        for gx in -4..=4 {
            if gx % 2 == 0 {
                self.set_block(Vec3::new(c.x + gx, c.y + wall_half, self.base_z), wide_door_block(0));
                self.set_block(Vec3::new(c.x + gx, c.y + wall_half, self.base_z + 1), wide_door_block(0));
            }
            self.set(Vec3::new(c.x + gx, c.y + wall_half, self.base_z + wall_h), "metal_iron_door");
            self.set(Vec3::new(c.x + gx, c.y + wall_half, self.base_z + wall_h - 1), "stonefam_bricks_block");
        }
        self.set(Vec3::new(c.x - 7, c.y + wall_half + 2, self.base_z + wall_h + 2), "lantern_iron");
        self.set(Vec3::new(c.x + 7, c.y + wall_half + 2, self.base_z + wall_h + 2), "lantern_iron");
        // Market square.
        let market_half = if capital { 20 } else { 15 };
        self.floor_rect(c.x - market_half, c.x + market_half, c.y - market_half, c.y + market_half, "stonefam_polished_block");
        let banners = if capital {
            ["banner_purple", "banner_white", "banner_yellow", "banner_red"]
        } else {
            ["banner_red", "banner_blue", "banner_green", "banner_yellow"]
        };
        let stall_count = if capital { 8 } else { 6 };
        let stall_positions: &[(i32, i32)] = if capital {
            &[
                (-12, -12), (12, -12), (-12, 12), (12, 12), (0, -14), (0, 14), (-14, 0), (14, 0),
            ]
        } else {
            &[
                (-8, -8), (8, -8), (-8, 8), (8, 8), (0, -10), (0, 10),
            ]
        };
        for (i, (dx, dy)) in stall_positions.iter().take(stall_count).enumerate() {
            self.stall(
                c.x + dx,
                c.y + dy,
                banners[i % banners.len()],
                if capital && i == 0 { market_loot() } else { chest_loot() },
                i as u8,
            );
        }
        for (dx, dy) in [(-market_half + 2, -market_half + 2), (market_half - 2, -market_half + 2), (-market_half + 2, market_half - 2), (market_half - 2, market_half - 2)] {
            self.lamp_post(c.x + dx, c.y + dy);
        }
        self.sign(
            Vec3::new(c.x, c.y - market_half + 2, self.base_z),
            if capital {
                format!("{} - Capital Market", self.name)
            } else {
                format!("{} - City Market", self.name)
            },
        );
        // District signs.
        let districts = if capital {
            ["Crown Ward", "Palace Quarter", "Merchant Ward", "Old Town"]
        } else {
            ["Market District", "Temple District", "Artisan Quarter", "Barracks Ward"]
        };
        let sign_positions = [(4, 22), (-4, -22), (22, -4), (-22, 4)];
        for (i, (sx, sy)) in sign_positions.iter().enumerate() {
            self.sign(
                Vec3::new(c.x + sx, c.y + sy, self.base_z),
                format!("{} - {}", self.name, districts[i]),
            );
        }
        // Special buildings.
        let temple = HouseSpec {
            wall: "stonefam_marble_block",
            trim: "stonefam_limestone_block",
            floor: "stonefam_marble_block",
            roof: "roof_ridge_slate",
            ridge: "roof_ridge_tile",
            door_lib: "stone_bricks_door",
            frame: "window_frame_oak",
            furnace: "bookshelf_oak",
            wall_h: if capital { 8 } else { 6 },
        };
        let temple_pos = Vec2::new(c.x - 46, c.y - 46);
        if capital {
            // The palace takes the north-west quarter.
            self.house(temple_pos.x, temple_pos.y, 26, 18, temple, true, horde_loot(), 2, true, 1);
            for (dx, dz) in [(-9, 4), (-6, 4), (6, 4), (9, 4), (-9, 5), (9, 5)] {
                self.set(Vec3::new(temple_pos.x + dx, temple_pos.y + 9, self.base_z + dz), "banner_purple");
            }
            self.sprite(
                Vec3::new(temple_pos.x - 4, temple_pos.y + 10, self.base_z),
                SpriteKind::Anvil,
                None,
            );
            self.lamp_post(temple_pos.x - 13, temple_pos.y + 10);
            self.lamp_post(temple_pos.x + 13, temple_pos.y + 10);
            self.sign(
                Vec3::new(temple_pos.x, temple_pos.y + 11, self.base_z),
                format!("{} - Palace", self.name),
            );
        } else {
            // Temple.
            self.house(temple_pos.x, temple_pos.y, 18, 14, temple, true, chest_loot(), 2, true, 1);
            self.set(Vec3::new(temple_pos.x, temple_pos.y - 3, self.base_z + 4), "banner_blue");
            self.set(Vec3::new(temple_pos.x - 5, temple_pos.y + 7, self.base_z + 3), "banner_white");
            self.set(Vec3::new(temple_pos.x + 5, temple_pos.y + 7, self.base_z + 3), "banner_white");
            self.lamp_post(temple_pos.x - 9, temple_pos.y + 8);
            self.lamp_post(temple_pos.x + 9, temple_pos.y + 8);
            self.sign(
                Vec3::new(temple_pos.x, temple_pos.y + 9, self.base_z),
                format!("{} - Temple", self.name),
            );
        }
        // Barracks.
        let barracks = HouseSpec {
            wall: "stonefam_cobble_block",
            trim: "wood_oak_log",
            floor: "stonefam_cobble_block",
            roof: "roof_ridge_dark",
            ridge: "roof_ridge_tile",
            door_lib: "metal_iron_door",
            frame: "window_frame_dark",
            furnace: "table_oak",
            wall_h: if capital { 6 } else { 5 },
        };
        let barracks_pos = Vec2::new(c.x + 46, c.y - 46);
        self.house(barracks_pos.x, barracks_pos.y, 18, 14, barracks, true, chest_loot(), 2, true, 2);
        self.workshop_inside(barracks_pos.x, barracks_pos.y, 18, 14);
        self.set(Vec3::new(barracks_pos.x, barracks_pos.y + 7, self.base_z + 3), "banner_red");
        self.lamp_post(barracks_pos.x - 9, barracks_pos.y + 8);
        self.lamp_post(barracks_pos.x + 9, barracks_pos.y + 8);
        self.sign(
            Vec3::new(barracks_pos.x, barracks_pos.y + 9, self.base_z),
            format!("{} - Barracks", self.name),
        );
        // Generic homes and shops.
        let special_rects = Self::special_city_rects(c);
        let mut slots: Vec<(i32, i32)> = Self::city_slots()
            .iter()
            .copied()
            .filter(|(dx, dy)| {
                let p = Vec2::new(c.x + dx, c.y + dy);
                let hw = 5;
                let hd = 4;
                (p.x - c.x).abs() > market_half + hw
                    && (p.y - c.y).abs() > market_half + hd
                    && !special_rects
                        .iter()
                        .any(|(sp, sw, sd)| (p.x - sp.x).abs() <= sw + hw + 2 && (p.y - sp.y).abs() <= sd + hd + 2)
                    && (p.x - c.x).abs() > 3
                    && (p.y - c.y).abs() > 3
            })
            .collect();
        slots.sort_by_key(|(dx, dy)| mix(self.seed, (*dx as u32) << 16 ^ (*dy as u32)));
        let generic_needed = if capital {
            24
        } else {
            40 + (mix(self.seed, 131) % 6) as usize
        };
        let wall_choices = [
            "stonefam_cobble_block",
            "stonefam_bricks_block",
            "stonefam_sandstone_block",
            "stonefam_granite_block",
            "stonefam_limestone_block",
            "wood_oak_planks",
            "wood_pine_planks",
        ];
        let roof_choices = [
            "roof_ridge_tile",
            "roof_ridge_slate",
            "roof_ridge_dark",
            "roof_ridge_copper",
        ];
        for (i, (dx, dy)) in slots.into_iter().take(generic_needed).enumerate() {
            let cx = c.x + dx;
            let cy = c.y + dy;
            let variant = (self.next_rand() & 0xff) as u8;
            let is_shop = i % 4 == 0 || (capital && i % 5 == 0);
            let spec = HouseSpec {
                wall: wall_choices[(i + variant as usize) % wall_choices.len()],
                trim: "wood_oak_log",
                floor: if i % 2 == 0 { "wood_oak_planks" } else { "stonefam_cobble_block" },
                roof: roof_choices[(i + self.seed as usize) % roof_choices.len()],
                ridge: "roof_ridge_tile",
                door_lib: if i % 3 == 0 { "wood_pine_door" } else { "wood_oak_door" },
                frame: if i % 2 == 0 { "window_frame_oak" } else { "window_frame_dark" },
                furnace: if i % 3 == 0 { "bookshelf_oak" } else { "table_oak" },
                wall_h: 4,
            };
            let w = if is_shop { 9 } else if i % 2 == 0 { 8 } else { 9 };
            let d = 6;
            self.house(
                cx,
                cy,
                w,
                d,
                spec,
                cy <= c.y,
                if is_shop { chest_loot() } else if i % 2 == 0 { chest_loot() } else { None },
                if is_shop { 1 } else if i % 3 == 0 { 1 } else { 0 },
                true,
                variant,
            );
            if is_shop {
                self.sign(Vec3::new(cx + w / 2 + 1, cy, self.base_z), "Shop".to_string());
                self.set(Vec3::new(cx, cy + d / 2 + 1, self.base_z), if i % 2 == 0 { "shutter_blue" } else { "shutter_red" });
            }
        }
        if capital {
            // Extra market chests make the capital market the best.
            for (i, (dx, dy)) in [(-15, 15), (15, 15), (15, -15)].iter().enumerate() {
                self.chest(Vec3::new(c.x + dx, c.y + dy, self.base_z), if i == 0 { market_loot() } else { chest_loot() });
            }
        }
        let _ = place;
    }

    fn build_farmstead(&mut self, place: &Place) {
        let c = self.center;
        self.fill_ground(22, 22, "stonefam_mossy_block", "stonefam_mossy_block");
        self.path_line_x(0, 1, -20, 20, "path");
        let house_spec = HouseSpec {
            wall: "stonefam_mossy_block",
            trim: "wood_oak_log",
            floor: "wood_oak_planks",
            roof: "roof_ridge_dark",
            ridge: "roof_ridge_tile",
            door_lib: "wood_oak_door",
            frame: "window_frame_oak",
            furnace: "table_oak",
            wall_h: 4,
        };
        let barn_spec = HouseSpec {
            wall: "wood_oak_planks",
            trim: "wood_oak_log",
            floor: "wood_oak_planks",
            roof: "roof_ridge_tile",
            ridge: "roof_ridge_dark",
            door_lib: "wood_pine_door",
            frame: "window_frame_oak",
            furnace: "bookshelf_oak",
            wall_h: 5,
        };
        self.house(c.x - 11, c.y - 8, 8, 6, house_spec, true, chest_loot(), 1, true, 0);
        self.house(c.x + 11, c.y - 8, 7, 6, barn_spec, true, None, 0, false, 1);
        self.set(Vec3::new(c.x + 8, c.y - 10, self.base_z), "hay_bale_hay");
        self.set(Vec3::new(c.x + 9, c.y - 10, self.base_z), "hay_bale_straw");
        self.set(Vec3::new(c.x + 12, c.y - 4, self.base_z), "barrel_oak");
        self.chest(Vec3::new(c.x + 14, c.y - 10, self.base_z), chest_loot());
        self.farm_plot(c.x, c.y + 9, 14, 8);
        self.lamp_post(c.x - 3, c.y - 3);
        self.sign(Vec3::new(c.x + 2, c.y, self.base_z), format!("{} - Farmstead", self.name));
        let _ = place;
    }

    fn build_ruin(&mut self, place: &Place, w: i32, d: i32, size: u8) {
        let c = self.center;
        self.fill_ground(place.radius - 3, place.radius - 3, "stonefam_cracked_block", "stonefam_mossy_block");
        let x0 = c.x - w / 2;
        let x1 = x0 + w - 1;
        let y0 = c.y - d / 2;
        let y1 = y0 + d - 1;
        self.floor_rect(x0, x1, y0, y1, "stonefam_mossy_block");
        let wall_h = match size { 1 => 3, 2 => 4, _ => 5 };
        // Broken perimeter walls with gaps and moss.
        for x in x0..=x1 {
            for y in [y0, y1] {
                let broken = (x * 7 + y * 13 + self.seed as i32) % 5 == 0;
                let h = if broken { 1 } else { wall_h - ((x + y).rem_euclid(3) == 0) as i32 };
                for z in self.base_z..(self.base_z + h) {
                    let id = if (x + y + z) % 4 == 0 { "stonefam_cracked_block" } else { "stonefam_mossy_block" };
                    self.set(Vec3::new(x, y, z), id);
                }
            }
        }
        for y in (y0 + 1)..y1 {
            for x in [x0, x1] {
                let broken = (x * 11 + y * 5 + self.seed as i32) % 5 == 0;
                let h = if broken { 1 } else { wall_h - ((x + y).rem_euclid(3) == 0) as i32 };
                for z in self.base_z..(self.base_z + h) {
                    self.set(Vec3::new(x, y, z), "stonefam_mossy_block");
                }
            }
        }
        // Working doorway in the front wall.
        let door_x = c.x;
        let door_y = y1;
        for z in self.base_z..(self.base_z + 3) {
            self.clear(Vec3::new(door_x, door_y, z));
        }
        self.set(Vec3::new(door_x, door_y, self.base_z + 3), "stonefam_bricks_block");
        self.set_block(Vec3::new(door_x, door_y, self.base_z), door_block(0));
        self.set_block(Vec3::new(door_x, door_y, self.base_z + 1), door_block(0));
        self.path_tile(door_x, door_y + 1, "path");
        self.path_tile(door_x, door_y + 2, "path");
        // Pillars inside.
        let pillar_positions = if size == 1 {
            vec![(x0 + 2, y0 + 2)]
        } else if size == 2 {
            vec![(x0 + 2, y0 + 2), (x1 - 2, y0 + 2), (x0 + 2, y1 - 2), (x1 - 2, y1 - 2)]
        } else {
            vec![
                (x0 + 3, y0 + 3), (x0 + w / 2, y0 + 2), (x1 - 3, y0 + 3),
                (x0 + 3, y1 - 3), (x1 - 3, y1 - 3), (c.x, c.y),
            ]
        };
        for (px, py) in &pillar_positions {
            let h = (wall_h + 1).min(6);
            for z in self.base_z..(self.base_z + h) {
                self.set(Vec3::new(*px, *py, z), "stonefam_cracked_block");
            }
            self.set(Vec3::new(*px, *py, self.base_z + h), "stonefam_bricks_block");
        }
        // A surviving piece of roof over one corner.
        for dx in 0..=2 {
            for dy in 0..=2 {
                self.set(Vec3::new(x0 + 1 + dx, y0 + 1 + dy, self.base_z + wall_h), "roof_ridge_slate");
            }
        }
        // Lighting and loot.
        self.set(Vec3::new(x0 + 1, y1 - 1, self.base_z), "lantern_iron");
        self.chest(Vec3::new(x0 + 1, y0 + 1, self.base_z), ruin_loot());
        // A hidden clue chest leads to a secret boss arena.
        let clue_table = SECRET_BOSSES[(place.layout as usize) % SECRET_BOSSES.len()].clue_loot_table;
        self.chest(Vec3::new(x1 - 1, y0 + 1, self.base_z), Some(clue_table));
        if size >= 2 {
            self.chest(Vec3::new(x1 - 1, y1 - 1, self.base_z), ruin_loot());
        }
        if size >= 3 {
            // A separate side chamber wall and a second doorway.
            let mid_x = x0 + w / 2;
            for y in (y0 + 2)..(y1 - 1) {
                if (y - y0) % 4 == 0 {
                    for z in self.base_z..(self.base_z + wall_h - 1) {
                        if z < self.base_z + 2 {
                            self.set_block(Vec3::new(mid_x, y, z), door_block(0));
                        } else {
                            self.set(Vec3::new(mid_x, y, z), "stonefam_mossy_block");
                        }
                    }
                } else {
                    for z in self.base_z..(self.base_z + wall_h - 1) {
                        self.set(Vec3::new(mid_x, y, z), "stonefam_cracked_block");
                    }
                }
            }
            self.set(Vec3::new(mid_x, c.y, self.base_z), "lantern_stone");
        }
        self.lamp_post(c.x + w / 2 + 2, c.y + 2);
        self.sign(Vec3::new(c.x - 2, c.y + d / 2 + 3, self.base_z), format!("{} - Ruin", self.name));
        let _ = place;
    }

    fn build_watchtower(&mut self, place: &Place) {
        let c = self.center;
        self.fill_ground(13, 13, "stonefam_cobble_block", "stonefam_mossy_block");
        self.path_line_x(0, 1, -12, 12, "path");
        let tower_h = 13;
        let half = 3;
        self.floor_rect(c.x - half, c.x + half, c.y - half, c.y + half, "stonefam_cobble_block");
        for z in self.base_z..(self.base_z + tower_h) {
            for y in (c.y - half)..=(c.y + half) {
                for x in (c.x - half)..=(c.x + half) {
                    let edge = x == c.x - half || x == c.x + half || y == c.y - half || y == c.y + half;
                    if !edge {
                        continue;
                    }
                    let corner = (x == c.x - half || x == c.x + half) && (y == c.y - half || y == c.y + half);
                    self.set(
                        Vec3::new(x, y, z),
                        if corner { "stonefam_granite_block" } else if z % 3 == 0 { "stonefam_cobble_block" } else { "stonefam_bricks_block" },
                    );
                }
            }
        }
        // Working door on the south face.
        let door_y = c.y + half;
        for z in self.base_z..(self.base_z + 2) {
            self.clear(Vec3::new(c.x, door_y, z));
            self.set_block(Vec3::new(c.x, door_y, z), door_block(0));
        }
        self.set(Vec3::new(c.x, door_y, self.base_z + 2), "metal_iron_door");
        self.path_tile(c.x, door_y + 1, "path");
        // Floors and ladder up the tower.
        for z in [self.base_z + 4, self.base_z + 9] {
            for y in (c.y - half + 1)..=(c.y + half - 1) {
                for x in (c.x - half + 1)..=(c.x + half - 1) {
                    self.set(Vec3::new(x, y, z), "wood_oak_planks");
                }
            }
        }
        for z in self.base_z..(self.base_z + tower_h) {
            self.set(Vec3::new(c.x + half - 1, c.y - half + 1, z), "ladder_oak");
        }
        // Battlements and roof.
        for z in (self.base_z + tower_h)..(self.base_z + tower_h + 2) {
            for x in (c.x - half)..=(c.x + half) {
                for y in [c.y - half, c.y + half] {
                    if ((x + y) & 1) == 0 {
                        self.set(Vec3::new(x, y, z), "stonefam_bricks_wall");
                    }
                }
            }
            for y in (c.y - half)..=(c.y + half) {
                for x in [c.x - half, c.x + half] {
                    if ((x + y) & 1) == 0 {
                        self.set(Vec3::new(x, y, z), "stonefam_bricks_wall");
                    }
                }
            }
        }
        self.fill_rect(c.x - 1, c.x + 1, c.y - 1, c.y + 1, self.base_z + tower_h, self.base_z + tower_h + 1, "roof_ridge_slate");
        self.set(Vec3::new(c.x, c.y, self.base_z + tower_h + 2), "roof_ridge_tile");
        self.set(Vec3::new(c.x, c.y, self.base_z + tower_h + 3), "banner_red");
        // Lighting, chest and a sign.
        self.set(Vec3::new(c.x - half + 1, c.y + half - 1, self.base_z + tower_h - 1), "lantern_iron");
        self.set(Vec3::new(c.x + half, c.y + half, self.base_z + half), "lantern_copper");
        self.chest(Vec3::new(c.x - 2, c.y - 2, self.base_z), chest_loot());
        self.lamp_post(c.x + 4, c.y + 4);
        self.sign(Vec3::new(c.x, c.y + half + 2, self.base_z), format!("{} - Watchtower", self.name));
        let _ = place;
    }

    fn build_shrine(&mut self, place: &Place) {
        let c = self.center;
        self.fill_ground(11, 11, "stonefam_mossy_block", "stonefam_mossy_block");
        self.path_line_x(0, 1, -11, 11, "path");
        let half = 3;
        self.floor_rect(c.x - half, c.x + half, c.y - half, c.y + half, "stonefam_marble_block");
        for x in [c.x - half, c.x + half] {
            for y in [c.y - half, c.y + half] {
                for z in self.base_z..(self.base_z + 4) {
                    self.set(Vec3::new(x, y, z), "stonefam_marble_block");
                }
                self.set(Vec3::new(x, y, self.base_z + 4), "lantern_stone");
            }
        }
        // Roof pavilion.
        for z_off in 0..=2 {
            let r = half + 1 - z_off;
            self.fill_rect(
                c.x - r,
                c.x + r,
                c.y - r,
                c.y + r,
                self.base_z + 4 + z_off,
                self.base_z + 4 + z_off,
                if z_off == 2 { "roof_ridge_tile" } else { "roof_ridge_slate" },
            );
        }
        self.set(Vec3::new(c.x, c.y, self.base_z + 7), "roof_ridge_copper");
        // Working door in the front.
        let door_y = c.y + half;
        for z in self.base_z..(self.base_z + 2) {
            self.clear(Vec3::new(c.x, door_y, z));
            self.set_block(Vec3::new(c.x, door_y, z), door_block(0));
        }
        self.set(Vec3::new(c.x, door_y, self.base_z + 2), "metal_iron_door");
        self.path_tile(c.x, door_y + 1, "path");
        // Altar, banners, chest and lamps.
        self.set(Vec3::new(c.x, c.y - 1, self.base_z), "stonefam_polished_block");
        self.set(Vec3::new(c.x, c.y - half, self.base_z + 2), "banner_blue");
        self.set(Vec3::new(c.x - 1, c.y - half, self.base_z + 2), "banner_white");
        self.set(Vec3::new(c.x + 1, c.y - half, self.base_z + 2), "banner_white");
        self.chest(Vec3::new(c.x - 2, c.y - 2, self.base_z), chest_loot());
        self.lamp_post(c.x + 5, c.y + 5);
        self.sign(Vec3::new(c.x, c.y + half + 2, self.base_z), format!("{} - Shrine", self.name));
        let _ = place;
    }

    fn build_bandit_camp(&mut self, place: &Place) {
        let c = self.center;
        self.fill_ground(21, 21, "stonefam_mossy_block", "stonefam_mossy_block");
        self.path_line_x(0, 1, -20, 20, "path");
        // Palisade posts with a gate opening on the south side.
        let half = 20;
        for i in -half..=half {
            if i % 2 == 0 {
                for z in self.base_z..(self.base_z + 3) {
                    let id = if z == self.base_z + 2 { "wood_oak_log" } else { "wood_oak_planks" };
                    self.set(Vec3::new(c.x + i, c.y - half, z), id);
                    if i.abs() > 2 {
                        self.set(Vec3::new(c.x + i, c.y + half, z), id);
                    }
                    self.set(Vec3::new(c.x - half, c.y + i, z), id);
                    self.set(Vec3::new(c.x + half, c.y + i, z), id);
                }
            }
        }
        for z in self.base_z..(self.base_z + 3) {
            for i in [-3, 3] {
                self.set(Vec3::new(c.x + i, c.y + half, z), "wood_oak_log");
            }
        }
        self.set(Vec3::new(c.x - 3, c.y + half, self.base_z + 3), "banner_red");
        self.set(Vec3::new(c.x + 3, c.y + half, self.base_z + 3), "banner_red");
        // Huts.
        let hut = HouseSpec {
            wall: "wood_oak_planks",
            trim: "wood_oak_log",
            floor: "wood_oak_planks",
            roof: "roof_ridge_dark",
            ridge: "roof_ridge_tile",
            door_lib: "wood_pine_door",
            frame: "window_frame_dark",
            furnace: "barrel_oak",
            wall_h: 4,
        };
        self.house(c.x - 10, c.y - 8, 7, 6, hut, true, bandit_loot(), 1, true, 0);
        self.house(c.x + 10, c.y - 8, 7, 6, hut, true, bandit_loot(), 1, true, 1);
        self.house(c.x, c.y - 13, 7, 5, hut, true, None, 0, false, 2);
        self.chest(Vec3::new(c.x, c.y - 13, self.base_z), bandit_loot());
        // Watch fire and stores.
        self.sprite(Vec3::new(c.x, c.y - 1, self.base_z), SpriteKind::FireBowlGround, None);
        self.set(Vec3::new(c.x - 1, c.y - 2, self.base_z), "crate_oak");
        self.set(Vec3::new(c.x + 1, c.y - 2, self.base_z), "barrel_oak");
        self.lamp_post(c.x - 4, c.y + 4);
        self.lamp_post(c.x + 4, c.y + 4);
        self.sign(Vec3::new(c.x, c.y + half + 2, self.base_z), format!("{} - Bandit camp", self.name));
        let _ = place;
    }

    fn build_dungeon_entrance(&mut self, place: &Place) {
        let c = self.center;
        self.fill_ground(12, 12, "stonefam_cobble_block", "stonefam_mossy_block");
        self.path_line_x(0, 1, -12, 12, "path");
        let hall = HouseSpec {
            wall: "stonefam_slate_block",
            trim: "stonefam_granite_block",
            floor: "stonefam_slate_block",
            roof: "roof_ridge_slate",
            ridge: "roof_ridge_dark",
            door_lib: "stone_bricks_door",
            frame: "window_frame_dark",
            furnace: "table_oak",
            wall_h: 5,
        };
        self.house(c.x, c.y, 9, 7, hall, true, None, 0, false, 1);
        // Dark stairwell inside, with stone stairs going down.
        let sx = c.x;
        let sy = c.y - 1;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for z in (self.base_z - 5)..self.base_z {
                    self.clear(Vec3::new(sx + dx, sy + dy, z));
                }
            }
        }
        for step in 0..4 {
            self.set(
                Vec3::new(sx, sy + 2 - step, self.base_z - 1 - step),
                "stonefam_cobble_block",
            );
        }
        self.set(Vec3::new(sx, sy - 2, self.base_z - 5), "lantern_stone");
        self.set(Vec3::new(sx - 1, sy - 1, self.base_z - 5), "stonefam_cobble_block");
        // Loot and lighting near the entrance chamber.
        self.chest(Vec3::new(sx - 3, sy + 2, self.base_z), None);
        self.sprite(Vec3::new(sx - 3, sy + 2, self.base_z + 1), SpriteKind::DungeonChest0, None);
        self.set(Vec3::new(sx + 3, sy - 2, self.base_z), "lantern_iron");
        self.set(Vec3::new(sx + 3, sy - 2, self.base_z + 1), "banner_red");
        self.lamp_post(c.x + 6, c.y + 4);
        self.lamp_post(c.x - 6, c.y + 4);
        self.sign(Vec3::new(c.x, c.y + 5, self.base_z), format!("{} - Dungeon", self.name));
        let _ = place;
    }

    fn build_bridge(&mut self, place: &Place) {
        let c = self.center;
        self.fill_ground(18, 18, "stonefam_cobble_block", "stonefam_mossy_block");
        // A dry stone-cut channel under the span, then the bridge deck over it.
        for x in (c.x - 8)..=(c.x + 8) {
            for y in (c.y - 2)..=(c.y + 2) {
                for z in (self.base_z - 5)..self.base_z {
                    self.clear(Vec3::new(x, y, z));
                }
                self.set(Vec3::new(x, y, self.base_z - 6), "stonefam_cobble_block");
            }
        }
        for x in [c.x - 7, c.x, c.x + 7] {
            for y in (c.y - 2)..=(c.y + 2) {
                for z in (self.base_z - 5)..self.base_z {
                    self.set(Vec3::new(x, y, z), "stonefam_granite_block");
                }
            }
        }
        // Deck and railings.
        for x in (c.x - 12)..=(c.x + 12) {
            for y in (c.y - 2)..=(c.y + 2) {
                self.set(Vec3::new(x, y, self.base_z - 1), "stonefam_bricks_block");
            }
            for y in [c.y - 3, c.y + 3] {
                for z in self.base_z..(self.base_z + 2) {
                    self.set(Vec3::new(x, y, z), "stonefam_bricks_wall");
                }
            }
        }
        for x in [c.x - 12, c.x + 12] {
            for y in (c.y - 2)..=(c.y + 2) {
                self.set(Vec3::new(x, y, self.base_z - 1), "path");
            }
        }
        // Path approaches on both ends.
        self.path_line_x(0, 1, -18, -12, "path");
        self.path_line_x(0, 1, 12, 18, "path");
        // Toll post with door, lamp, chest and sign on one end.
        let toll = HouseSpec {
            wall: "stonefam_cobble_block",
            trim: "wood_oak_log",
            floor: "stonefam_cobble_block",
            roof: "roof_ridge_dark",
            ridge: "roof_ridge_tile",
            door_lib: "wood_oak_door",
            frame: "window_frame_oak",
            furnace: "table_oak",
            wall_h: 4,
        };
        self.house(c.x - 14, c.y + 8, 6, 5, toll, true, chest_loot(), 1, true, 2);
        self.lamp_post(c.x - 10, c.y + 4);
        self.lamp_post(c.x + 10, c.y + 4);
        self.lamp_post(c.x, c.y + 4);
        self.set(Vec3::new(c.x - 11, c.y + 3, self.base_z + 1), "lantern_iron");
        self.set(Vec3::new(c.x + 11, c.y + 3, self.base_z + 1), "lantern_iron");
        self.sign(Vec3::new(c.x + 5, c.y + 4, self.base_z), format!("{} - Bridge", self.name));
        let _ = place;
    }

    fn build_dock(&mut self, place: &Place) {
        let c = self.center;
        self.fill_ground(14, 14, "stonefam_cobble_block", "stonefam_mossy_block");
        let dir = if place.facing == Vec2::zero() { Vec2::new(1, 0) } else { place.facing };
        let perp = Vec2::new(-dir.y, dir.x);
        let dock = HouseSpec {
            wall: "wood_oak_planks",
            trim: "wood_oak_log",
            floor: "wood_oak_planks",
            roof: "roof_ridge_dark",
            ridge: "roof_ridge_tile",
            door_lib: "wood_pine_door",
            frame: "window_frame_oak",
            furnace: "barrel_oak",
            wall_h: 4,
        };
        // Dock house sits on land, away from the water.
        let back = c - dir * 6;
        self.house(
            back.x,
            back.y - 5,
            8,
            6,
            dock,
            true,
            chest_loot(),
            1,
            true,
            1,
        );
        self.path_tile(c.x, c.y, "path");
        // Wooden pier from the shore out over the water.
        for t in 4..=22 {
            for s in -2..=2 {
                let p = c + dir * t + perp * s;
                self.set(Vec3::new(p.x, p.y, self.base_z - 1), "wood_oak_planks");
                if s == -2 || s == 2 {
                    self.set(Vec3::new(p.x, p.y, self.base_z), "wood_oak_fence");
                }
                if t % 5 == 0 && (s == -2 || s == 2) {
                    for z in (self.base_z - 14)..self.base_z {
                        self.set(Vec3::new(p.x, p.y, z), "wood_oak_log");
                    }
                }
            }
        }
        let end = c + dir * 22;
        for s in [-2, 2] {
            let p = end + perp * s;
            for z in (self.base_z - 14)..(self.base_z + 3) {
                self.set(Vec3::new(p.x, p.y, z), "wood_oak_log");
            }
            self.set(Vec3::new(p.x, p.y, self.base_z + 3), "lantern_copper");
        }
        self.set(Vec3::new(end.x, end.y, self.base_z), "crate_oak");
        self.set(Vec3::new(end.x + perp.x, end.y + perp.y, self.base_z), "barrel_oak");
        self.chest(Vec3::new(end.x, end.y, self.base_z), chest_loot());
        self.lamp_post(back.x + 5, back.y);
        self.sign(Vec3::new(c.x - dir.x * 2, c.y - dir.y * 2, self.base_z), format!("{} - Dock", self.name));
        let _ = place;
    }
}

fn place_seed(place: &Place) -> u32 {
    (place.center.x as u32).wrapping_mul(73_856_093)
        ^ (place.center.y as u32).wrapping_mul(19_349_663)
        ^ id_seed(place.kind.id())
        ^ place.layout as u32
}

fn places_rect_overlap(a: Vec2<i32>, ahw: i32, ahd: i32, b: Vec2<i32>, bhw: i32, bhd: i32) -> bool {
    (a.x - b.x).abs() <= ahw + bhw && (a.y - b.y).abs() <= ahd + bhd
}

/// Apply the planned overworld places layer to one chunk.
pub fn apply_overworld_places_to(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    plan: &PlacesPlan,
) {
    let area = canvas.area();
    let chunk_size = Vec2::new(area.size().w as i32, area.size().h as i32);
    for place in &plan.places {
        let reach = place.radius + 24;
        if !overlaps_chunk(place.center, reach, chunk_wpos2d, chunk_size) {
            continue;
        }
        let base_z = canvas
            .col_or_gen(place.center)
            .map(|col| col.alt.max(col.water_level).floor() as i32 + 1)
            .unwrap_or(place.base_z);
        let mut builder = Builder::new(canvas, chunk_wpos2d, chunk_size, place, base_z);
        builder.build_place(place);
    }
}

/// Test helper: true if a block's color matches one of the library blocks used
/// by places.
pub fn is_place_library_block(block: &Block) -> bool {
    if block.is_air() {
        return false;
    }
    PLACE_BLOCK_IDS
        .iter()
        .filter(|id| **id != "path" && **id != "gravel")
        .any(|id| {
            let lib = lib_block(id);
            block.kind() == lib.kind() && block.get_color() == lib.get_color()
        })
}

/// Test helper: the square box of a place in world blocks.
pub fn place_bounds(place: &Place) -> (Vec2<i32>, Vec2<i32>) {
    (
        place.center - Vec2::broadcast(place.radius),
        place.center + Vec2::broadcast(place.radius),
    )
}

