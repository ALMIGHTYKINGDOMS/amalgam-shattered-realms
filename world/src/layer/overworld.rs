//! Overworld caves and sky islands.
//!
//! Four named cave biomes sit below the overworld and five sky islands float
//! above it. Placement is deterministic for a given world seed and is searched
//! on land far from every settlement, boss arena and realm portal, so a feature
//! never sits on a village or a spawn.

use common::{
    bosses::{BOSSES, REALM_PORTALS},
    calendar::Calendar,
    comp::Content,
    generation::{EntityInfo, EntitySpawn},
    lottery::LootSpec,
    resources::TimeOfDay,
    terrain::{BiomeKind, Block, BlockKind, SpriteKind},
    vol::ReadVol,
};
use rand::{Rng, RngExt};
use vek::{Rgb, Vec2, Vec3};

use crate::{Canvas, CONFIG, Land};

pub const CAVE_BIOME_COUNT: usize = 4;
pub const SKY_ISLAND_COUNT: usize = 5;
pub const SITE_CLEARANCE: i32 = 320;
const LANDMARK_CLEARANCE: i32 = 160;
const WORLD_EDGE_MARGIN: i32 = 280;
const MOBS_PER_TYPE: usize = 2;

fn rgb(color: [u8; 3]) -> Rgb<u8> { Rgb::new(color[0], color[1], color[2]) }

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

fn column_hash(id: &str, wpos: Vec2<i32>) -> u32 {
    hash_u32(
        (wpos.x as u32).wrapping_mul(73_856_093)
            ^ (wpos.y as u32).wrapping_mul(19_349_663)
            ^ id_seed(id),
    )
}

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

fn ground_z(col: &crate::column::ColumnSample<'_>) -> i32 {
    col.alt.max(col.water_level).floor() as i32 + 1
}

#[derive(Clone, Copy, Debug)]
pub struct OverworldMob {
    pub asset: &'static str,
    pub name: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaveHazard {
    CrystalSpires,
    Spores,
    Ice,
    Lava,
}

impl CaveHazard {
    pub fn id(self) -> &'static str {
        match self {
            CaveHazard::CrystalSpires => "crystal_spires",
            CaveHazard::Spores => "spores",
            CaveHazard::Ice => "ice",
            CaveHazard::Lava => "lava",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OverworldCaveDef {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub radius: i32,
    pub depth: i32,
    pub ceiling: i32,
    pub floor: [u8; 3],
    pub wall: [u8; 3],
    pub accent: [u8; 3],
    pub glow: [u8; 3],
    pub light: [u8; 3],
    pub floor_kind: BlockKind,
    pub wall_kind: BlockKind,
    pub accent_kind: BlockKind,
    pub glow_kind: BlockKind,
    pub light_kind: BlockKind,
    /// Names of the blocks used in this cave's own palette.
    pub block_ids: &'static [&'static str],
    pub light_blocks: &'static [&'static str],
    pub plants: &'static [SpriteKind],
    pub ores: &'static [&'static str],
    pub mobs: &'static [OverworldMob],
    pub loot: &'static [&'static str],
    pub ambient_sound_set: &'static str,
    pub ambient_sounds: &'static [&'static str],
    pub danger: &'static str,
    pub danger_level: u8,
    pub hazard: CaveHazard,
}

impl OverworldCaveDef {
    pub fn reachable(&self) -> bool {
        self.depth > 0 && self.radius > 0 && !self.block_ids.is_empty() && !self.loot.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IslandShape {
    Round,
    Crescent,
    Twin,
    Ring,
    Spire,
}

impl IslandShape {
    pub fn id(self) -> &'static str {
        match self {
            IslandShape::Round => "round",
            IslandShape::Crescent => "crescent",
            IslandShape::Twin => "twin",
            IslandShape::Ring => "ring",
            IslandShape::Spire => "spire",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WayUpKind {
    WindLift,
    ChainLift,
    Beanstalk,
}

impl WayUpKind {
    pub fn id(self) -> &'static str {
        match self {
            WayUpKind::WindLift => "wind_lift",
            WayUpKind::ChainLift => "chain_lift",
            WayUpKind::Beanstalk => "beanstalk",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IslandStructure {
    Shrine,
    Watchtower,
    Windmill,
    Camp,
}

impl IslandStructure {
    pub fn id(self) -> &'static str {
        match self {
            IslandStructure::Shrine => "shrine",
            IslandStructure::Watchtower => "watchtower",
            IslandStructure::Windmill => "windmill",
            IslandStructure::Camp => "camp",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OverworldIslandDef {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub shape: IslandShape,
    pub radius: i32,
    pub height: i32,
    pub top: [u8; 3],
    pub soil: [u8; 3],
    pub rock: [u8; 3],
    pub dark: [u8; 3],
    pub accent: [u8; 3],
    pub glow: [u8; 3],
    pub top_kind: BlockKind,
    pub soil_kind: BlockKind,
    pub rock_kind: BlockKind,
    pub accent_kind: BlockKind,
    pub glow_kind: BlockKind,
    pub block_ids: &'static [&'static str],
    pub plants: &'static [SpriteKind],
    pub structure: Option<IslandStructure>,
    pub structure_name: Option<&'static str>,
    pub way_up: WayUpKind,
    pub way_up_name: &'static str,
    pub reward: &'static str,
    pub loot: &'static [&'static str],
    pub mobs: &'static [OverworldMob],
    pub ambient_sound_set: &'static str,
    pub danger: &'static str,
}

const ITEMS_IRON: &str = "common.items.mineral.ore.iron";
const ITEMS_COAL: &str = "common.items.mineral.ore.coal";
const ITEMS_GOLD: &str = "common.items.mineral.ore.gold";
const ITEMS_RUBY: &str = "common.items.mineral.gem.ruby";
const ITEMS_TOPAZ: &str = "common.items.mineral.gem.topaz";
const ITEMS_AMETHYST: &str = "common.items.mineral.gem.amethyst";
const ITEMS_SAPPHIRE: &str = "common.items.mineral.gem.sapphire";
const ITEMS_EMERALD: &str = "common.items.mineral.gem.emerald";
const ITEMS_DIAMOND: &str = "common.items.mineral.gem.diamond";
const ITEMS_LEATHER: &str = "common.items.crafting_ing.leather.thick_leather";
const ITEMS_STONES: &str = "common.items.crafting_ing.stones";
const ITEMS_POTION: &str = "common.items.consumable.potion_minor";
const ITEMS_POTION_FREEZING: &str = "common.items.consumable.potion_freezing";
const ITEMS_POTION_COMBUSTION: &str = "common.items.consumable.potion_combustion";
const ITEMS_MUSHROOM: &str = "common.items.food.mushroom";

/// Four named cave biomes below the overworld.
pub const CAVE_BIOMES: [OverworldCaveDef; CAVE_BIOME_COUNT] = [
    OverworldCaveDef {
        id: "crystal_caverns",
        name: "Crystal Caverns",
        description: "A violet-blue cavern of glowing crystal spires, prism walls and gem veins.",
        radius: 22,
        depth: 30,
        ceiling: 12,
        floor: [46, 40, 78],
        wall: [74, 66, 116],
        accent: [120, 96, 170],
        glow: [120, 232, 255],
        light: [210, 244, 255],
        floor_kind: BlockKind::Rock,
        wall_kind: BlockKind::WeakRock,
        accent_kind: BlockKind::GlowingWeakRock,
        glow_kind: BlockKind::GlowingRock,
        light_kind: BlockKind::GlowingRock,
        block_ids: &[
            "overworld.crystal_caverns.crystal_floor",
            "overworld.crystal_caverns.quartz_wall",
            "overworld.crystal_caverns.prism_accent",
            "overworld.crystal_caverns.glow_shard",
        ],
        light_blocks: &["overworld.crystal_caverns.glow_shard"],
        plants: &[
            SpriteKind::CrystalHigh,
            SpriteKind::CrystalLow,
            SpriteKind::Moonbell,
        ],
        ores: &[ITEMS_SAPPHIRE, ITEMS_RUBY, ITEMS_AMETHYST],
        mobs: &[
            OverworldMob {
                asset: "common.entity.wild.aggressive.blue_oni",
                name: "Prism Oni",
            },
            OverworldMob {
                asset: "common.entity.wild.aggressive.batfox",
                name: "Crystal Batfox",
            },
            OverworldMob {
                asset: "common.entity.wild.aggressive.cave_spider",
                name: "Shard Spider",
            },
        ],
        loot: &[
            ITEMS_SAPPHIRE,
            ITEMS_RUBY,
            ITEMS_AMETHYST,
            ITEMS_POTION,
            ITEMS_STONES,
        ],
        ambient_sound_set: "crystal_caverns.chimes_and_echo",
        ambient_sounds: &["crystal_chime_low", "crystal_chime_high", "cave_drip_echo"],
        danger: "Crystal spires and spider ambushes in the dark",
        danger_level: 2,
        hazard: CaveHazard::CrystalSpires,
    },
    OverworldCaveDef {
        id: "fungal_caves",
        name: "Fungal Caves",
        description: "A damp mossy cavern lit by giant glow mushrooms and spore reeds.",
        radius: 24,
        depth: 25,
        ceiling: 11,
        floor: [44, 58, 38],
        wall: [64, 84, 58],
        accent: [96, 124, 76],
        glow: [142, 255, 156],
        light: [202, 255, 180],
        floor_kind: BlockKind::Earth,
        wall_kind: BlockKind::WeakRock,
        accent_kind: BlockKind::GlowingMushroom,
        glow_kind: BlockKind::GlowingMushroom,
        light_kind: BlockKind::GlowingWeakRock,
        block_ids: &[
            "overworld.fungal_caves.moss_floor",
            "overworld.fungal_caves.mycelium_wall",
            "overworld.fungal_caves.cap_accent",
            "overworld.fungal_caves.spore_light",
        ],
        light_blocks: &["overworld.fungal_caves.spore_light"],
        plants: &[
            SpriteKind::GlowMushroom,
            SpriteKind::Mushroom,
            SpriteKind::CaveMushroom,
            SpriteKind::SporeReed,
            SpriteKind::MycelBlue,
            SpriteKind::CeilingMushroom,
        ],
        ores: &[ITEMS_IRON, ITEMS_COAL, ITEMS_AMETHYST],
        mobs: &[
            OverworldMob {
                asset: "common.entity.wild.aggressive.green_legoom",
                name: "Spore Legooms",
            },
            OverworldMob {
                asset: "common.entity.wild.aggressive.purple_legoom",
                name: "Cap Legooms",
            },
            OverworldMob {
                asset: "common.entity.wild.aggressive.weevil",
                name: "Giant Weevils",
            },
        ],
        loot: &[
            ITEMS_MUSHROOM,
            ITEMS_LEATHER,
            ITEMS_STONES,
            ITEMS_POTION,
            ITEMS_AMETHYST,
        ],
        ambient_sound_set: "fungal_caves.dripping_spores",
        ambient_sounds: &["spore_puff", "fungal_drip", "hollow_buzz"],
        danger: "Toxic spore clouds and lurking legooms",
        danger_level: 2,
        hazard: CaveHazard::Spores,
    },
    OverworldCaveDef {
        id: "frozen_caves",
        name: "Frozen Caves",
        description: "A blue ice cavern with frosted pillars, frozen shelves and cold shards.",
        radius: 21,
        depth: 28,
        ceiling: 13,
        floor: [168, 204, 236],
        wall: [118, 156, 204],
        accent: [96, 132, 190],
        glow: [168, 238, 255],
        light: [226, 248, 255],
        floor_kind: BlockKind::Ice,
        wall_kind: BlockKind::WeakRock,
        accent_kind: BlockKind::Ice,
        glow_kind: BlockKind::GlowingWeakRock,
        light_kind: BlockKind::GlowingRock,
        block_ids: &[
            "overworld.frozen_caves.ice_floor",
            "overworld.frozen_caves.frost_wall",
            "overworld.frozen_caves.glacier_accent",
            "overworld.frozen_caves.aurora_light",
        ],
        light_blocks: &["overworld.frozen_caves.aurora_light"],
        plants: &[
            SpriteKind::GrassBlueShort,
            SpriteKind::GrassBlueMedium,
            SpriteKind::Moonbell,
            SpriteKind::CrystalLow,
        ],
        ores: &[ITEMS_TOPAZ, ITEMS_RUBY, ITEMS_IRON],
        mobs: &[
            OverworldMob {
                asset: "common.entity.wild.aggressive.frostfang",
                name: "Frostfangs",
            },
            OverworldMob {
                asset: "common.entity.wild.aggressive.wendigo",
                name: "Cave Wendigo",
            },
            OverworldMob {
                asset: "common.entity.wild.aggressive.icepike",
                name: "Icepike",
            },
        ],
        loot: &[
            ITEMS_TOPAZ,
            ITEMS_POTION_FREEZING,
            ITEMS_LEATHER,
            ITEMS_STONES,
        ],
        ambient_sound_set: "frozen_caves.hollow_wind",
        ambient_sounds: &["ice_crack", "hollow_wind", "frozen_drip"],
        danger: "Slick ice shelves and freezing hollow wind",
        danger_level: 3,
        hazard: CaveHazard::Ice,
    },
    OverworldCaveDef {
        id: "lava_tunnels",
        name: "Lava Tunnels",
        description: "A hot basalt tunnel of open lava pools, burning vents and fire drakes.",
        radius: 20,
        depth: 32,
        ceiling: 10,
        floor: [48, 36, 34],
        wall: [82, 52, 44],
        accent: [156, 62, 38],
        glow: [255, 132, 54],
        light: [255, 204, 120],
        floor_kind: BlockKind::Rock,
        wall_kind: BlockKind::Rock,
        accent_kind: BlockKind::GlowingRock,
        glow_kind: BlockKind::Lava,
        light_kind: BlockKind::GlowingRock,
        block_ids: &[
            "overworld.lava_tunnels.basalt_floor",
            "overworld.lava_tunnels.obsidian_wall",
            "overworld.lava_tunnels.ember_accent",
            "overworld.lava_tunnels.magma_glow",
        ],
        light_blocks: &["overworld.lava_tunnels.magma_glow"],
        plants: &[SpriteKind::Pyrebloom],
        ores: &[ITEMS_RUBY, ITEMS_COAL, ITEMS_IRON, ITEMS_TOPAZ],
        mobs: &[
            OverworldMob {
                asset: "common.entity.wild.aggressive.cave_salamander",
                name: "Lava Salamanders",
            },
            OverworldMob {
                asset: "common.entity.wild.aggressive.lavadrake",
                name: "Lava Drakes",
            },
            OverworldMob {
                asset: "common.entity.dungeon.dwarven_quarry.lavathrower",
                name: "Lava Thrower",
            },
        ],
        loot: &[
            ITEMS_RUBY,
            ITEMS_COAL,
            ITEMS_IRON,
            ITEMS_POTION_COMBUSTION,
            ITEMS_STONES,
        ],
        ambient_sound_set: "lava_tunnels.deep_rumble",
        ambient_sounds: &["lava_bubble", "deep_rumble", "ember_crackle"],
        danger: "Open lava pools, burns and fire-breathing drakes",
        danger_level: 4,
        hazard: CaveHazard::Lava,
    },
];

/// Five floating sky islands with five shapes, own palettes, plants, way up
/// structures and a reward chest each.
pub const SKY_ISLANDS: [OverworldIslandDef; SKY_ISLAND_COUNT] = [
    OverworldIslandDef {
        id: "verdant_crown",
        name: "Verdant Crown",
        description: "A round garden island with a sunlit shrine and an updraft wind lift.",
        shape: IslandShape::Round,
        radius: 58,
        height: 58,
        top: [96, 160, 82],
        soil: [112, 82, 52],
        rock: [118, 114, 104],
        dark: [70, 66, 62],
        accent: [152, 194, 96],
        glow: [255, 224, 132],
        top_kind: BlockKind::Grass,
        soil_kind: BlockKind::Earth,
        rock_kind: BlockKind::Rock,
        accent_kind: BlockKind::GlowingWeakRock,
        glow_kind: BlockKind::GlowingRock,
        block_ids: &[
            "overworld.verdant_crown.sky_grass",
            "overworld.verdant_crown.garden_soil",
            "overworld.verdant_crown.cloud_rock",
            "overworld.verdant_crown.sun_bloom",
        ],
        plants: &[
            SpriteKind::LongGrass,
            SpriteKind::MediumGrass,
            SpriteKind::Sunflower,
            SpriteKind::BlueFlower,
        ],
        structure: Some(IslandStructure::Shrine),
        structure_name: Some("Sunlit Shrine"),
        way_up: WayUpKind::WindLift,
        way_up_name: "Updraft Wind Lift",
        reward: ITEMS_EMERALD,
        loot: &[ITEMS_EMERALD, ITEMS_POTION, ITEMS_STONES],
        mobs: &[OverworldMob {
            asset: "common.entity.wild.aggressive.horn_beetle",
            name: "Sky Horn Beetles",
        }],
        ambient_sound_set: "sky_islands.soft_breeze",
        danger: "Strong winds and horn beetles near the rim",
    },
    OverworldIslandDef {
        id: "moonlit_crescent",
        name: "Moonlit Crescent",
        description: "A crescent moon island with a moongate arch and a chain lift.",
        shape: IslandShape::Crescent,
        radius: 62,
        height: 68,
        top: [136, 150, 186],
        soil: [84, 92, 128],
        rock: [96, 104, 136],
        dark: [54, 60, 86],
        accent: [170, 186, 232],
        glow: [196, 224, 255],
        top_kind: BlockKind::ArtSnow,
        soil_kind: BlockKind::Earth,
        rock_kind: BlockKind::Rock,
        accent_kind: BlockKind::GlowingWeakRock,
        glow_kind: BlockKind::GlowingRock,
        block_ids: &[
            "overworld.moonlit_crescent.moon_dust",
            "overworld.moonlit_crescent.night_soil",
            "overworld.moonlit_crescent.star_rock",
            "overworld.moonlit_crescent.moon_glow",
        ],
        plants: &[
            SpriteKind::Moonbell,
            SpriteKind::GrassBlueLong,
            SpriteKind::WhiteFlower,
        ],
        structure: Some(IslandStructure::Shrine),
        structure_name: Some("Moongate Arch"),
        way_up: WayUpKind::ChainLift,
        way_up_name: "Moonchain Lift",
        reward: ITEMS_SAPPHIRE,
        loot: &[ITEMS_SAPPHIRE, ITEMS_POTION, ITEMS_STONES],
        mobs: &[OverworldMob {
            asset: "common.entity.wild.aggressive.batfox",
            name: "Moon Batfoxes",
        }],
        ambient_sound_set: "sky_islands.night_chimes",
        danger: "Thin crescent ledges and batfox swoops",
    },
    OverworldIslandDef {
        id: "ember_spire",
        name: "Ember Spire",
        description: "A jagged ember rock spire with a cinder watchtower and an updraft lift.",
        shape: IslandShape::Spire,
        radius: 54,
        height: 84,
        top: [84, 62, 54],
        soil: [64, 48, 44],
        rock: [54, 46, 48],
        dark: [36, 32, 34],
        accent: [178, 76, 46],
        glow: [255, 128, 48],
        top_kind: BlockKind::Rock,
        soil_kind: BlockKind::Earth,
        rock_kind: BlockKind::Rock,
        accent_kind: BlockKind::GlowingRock,
        glow_kind: BlockKind::GlowingRock,
        block_ids: &[
            "overworld.ember_spire.cinder_top",
            "overworld.ember_spire.ash_soil",
            "overworld.ember_spire.basalt_rock",
            "overworld.ember_spire.ember_glow",
        ],
        plants: &[SpriteKind::Pyrebloom, SpriteKind::DeadBush],
        structure: Some(IslandStructure::Watchtower),
        structure_name: Some("Cinder Watchtower"),
        way_up: WayUpKind::WindLift,
        way_up_name: "Flame Updraft Wind Lift",
        reward: ITEMS_RUBY,
        loot: &[ITEMS_RUBY, ITEMS_COAL, ITEMS_POTION_COMBUSTION],
        mobs: &[OverworldMob {
            asset: "common.entity.wild.aggressive.cockatrice",
            name: "Ember Cockatrices",
        }],
        ambient_sound_set: "sky_islands.hot_wind",
        danger: "High spire drops and ember burns",
    },
    OverworldIslandDef {
        id: "twin_gardens",
        name: "Twin Gardens",
        description: "Two joined green lobes with a gardener camp and a climbable beanstalk.",
        shape: IslandShape::Twin,
        radius: 66,
        height: 62,
        top: [78, 152, 106],
        soil: [86, 74, 48],
        rock: [108, 112, 98],
        dark: [62, 68, 62],
        accent: [150, 216, 140],
        glow: [214, 255, 176],
        top_kind: BlockKind::Grass,
        soil_kind: BlockKind::Earth,
        rock_kind: BlockKind::Rock,
        accent_kind: BlockKind::GlowingWeakRock,
        glow_kind: BlockKind::GlowingRock,
        block_ids: &[
            "overworld.twin_gardens.twin_grass",
            "overworld.twin_gardens.garden_soil",
            "overworld.twin_gardens.twin_rock",
            "overworld.twin_gardens.glow_petal",
        ],
        plants: &[
            SpriteKind::Fern,
            SpriteKind::LushFlower,
            SpriteKind::BlueFlower,
            SpriteKind::GlowMushroom,
        ],
        structure: Some(IslandStructure::Camp),
        structure_name: Some("Gardener's Camp"),
        way_up: WayUpKind::Beanstalk,
        way_up_name: "Sky Beanstalk",
        reward: ITEMS_AMETHYST,
        loot: &[ITEMS_AMETHYST, ITEMS_EMERALD, ITEMS_LEATHER],
        mobs: &[OverworldMob {
            asset: "common.entity.wild.peaceful.fungome",
            name: "Garden Fungomes",
        }],
        ambient_sound_set: "sky_islands.bird_song",
        danger: "Narrow central bridge between the twin lobes",
    },
    OverworldIslandDef {
        id: "ancient_ring",
        name: "Ancient Ring",
        description: "A weathered stone ring with a central void and a winding beanstalk.",
        shape: IslandShape::Ring,
        radius: 64,
        height: 74,
        top: [196, 170, 118],
        soil: [142, 112, 78],
        rock: [132, 124, 110],
        dark: [82, 76, 68],
        accent: [220, 188, 102],
        glow: [255, 230, 152],
        top_kind: BlockKind::Sand,
        soil_kind: BlockKind::Earth,
        rock_kind: BlockKind::Rock,
        accent_kind: BlockKind::GlowingWeakRock,
        glow_kind: BlockKind::GlowingRock,
        block_ids: &[
            "overworld.ancient_ring.ring_sand",
            "overworld.ancient_ring.ruin_soil",
            "overworld.ancient_ring.old_rock",
            "overworld.ancient_ring.sun_disc",
        ],
        plants: &[
            SpriteKind::ShortGrass,
            SpriteKind::YellowFlower,
            SpriteKind::ShortCactus,
        ],
        structure: None,
        structure_name: None,
        way_up: WayUpKind::Beanstalk,
        way_up_name: "Ring Beanstalk",
        reward: ITEMS_GOLD,
        loot: &[ITEMS_GOLD, ITEMS_DIAMOND, ITEMS_POTION],
        mobs: &[OverworldMob {
            asset: "common.entity.wild.aggressive.rocksnapper",
            name: "Ring Rock Snappers",
        }],
        ambient_sound_set: "sky_islands.high_wind",
        danger: "The open central void and gusting high wind",
    },
];

pub fn ore_sprite_for_test(item: &str) -> Option<SpriteKind> { ore_sprite(item) }

fn ore_sprite(item: &str) -> Option<SpriteKind> {
    match item {
        ITEMS_IRON => Some(SpriteKind::Iron),
        ITEMS_COAL => Some(SpriteKind::Coal),
        ITEMS_GOLD => Some(SpriteKind::Gold),
        ITEMS_RUBY => Some(SpriteKind::Ruby),
        ITEMS_TOPAZ => Some(SpriteKind::Topaz),
        ITEMS_AMETHYST => Some(SpriteKind::Amethyst),
        ITEMS_SAPPHIRE => Some(SpriteKind::Sapphire),
        ITEMS_EMERALD => Some(SpriteKind::Emerald),
        ITEMS_DIAMOND => Some(SpriteKind::Diamond),
        _ => None,
    }
}

impl OverworldIslandDef {
    pub fn island_palette_unique(&self) -> bool {
        let colors = [
            self.top,
            self.soil,
            self.rock,
            self.dark,
            self.accent,
            self.glow,
        ];
        colors
            .iter()
            .enumerate()
            .all(|(i, color)| colors.iter().skip(i + 1).all(|other| other != color))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CavePlacement {
    pub biome_index: usize,
    pub center: Vec2<i32>,
    pub entrance: Vec2<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IslandPlacement {
    pub island_index: usize,
    pub center: Vec2<i32>,
    pub way_up: Vec2<i32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OverworldPlan {
    pub seed: u32,
    pub caves: Vec<CavePlacement>,
    pub islands: Vec<IslandPlacement>,
}

impl OverworldPlan {
    pub fn cave(&self, id: &str) -> Option<(&CavePlacement, &'static OverworldCaveDef)> {
        self.caves.iter().find_map(|placement| {
            let def = CAVE_BIOMES.get(placement.biome_index)?;
            (def.id == id).then_some((placement, def))
        })
    }

    pub fn island(&self, id: &str) -> Option<(&IslandPlacement, &'static OverworldIslandDef)> {
        self.islands.iter().find_map(|placement| {
            let def = SKY_ISLANDS.get(placement.island_index)?;
            (def.id == id).then_some((placement, def))
        })
    }

    pub fn markers(&self) -> Vec<common::map::Marker> {
        use common::map::{Marker, MarkerKind};

        let mut markers = Vec::new();
        for placement in &self.caves {
            if let Some(def) = CAVE_BIOMES.get(placement.biome_index) {
                markers.push(
                    Marker::at(placement.entrance.map(|e| e as f32))
                        .with_kind(MarkerKind::Cave)
                        .with_label(Content::Plain(format!("Cave: {}", def.name)))
                        .with_desc(Content::Plain(format!(
                            "{} Ambience: {}. Danger ({}): {}.",
                            def.description, def.ambient_sound_set, def.danger_level, def.danger
                        ))),
                );
            }
        }
        for placement in &self.islands {
            if let Some(def) = SKY_ISLANDS.get(placement.island_index) {
                let structure = def
                    .structure_name
                    .map(|name| format!("{} ({})", name, def.structure.map(|s| s.id()).unwrap_or("natural")))
                    .unwrap_or_else(|| "natural monument".to_string());
                markers.push(
                    Marker::at(placement.center.map(|e| e as f32))
                        .with_kind(MarkerKind::Cave)
                        .with_label(Content::Plain(format!("Sky island: {}", def.name)))
                        .with_desc(Content::Plain(format!(
                            "{} Shape: {}. Structure: {}. Way up: {}. Reward: {}.",
                            def.description,
                            def.shape.id(),
                            structure,
                            def.way_up_name,
                            def.reward
                        ))),
                );
            }
        }
        markers
    }
}

fn chunk_is_land(land: &Land, pos: Vec2<i32>, min_alt: f32) -> bool {
    land.get_chunk_wpos(pos).is_some_and(|chunk| {
        !chunk.is_underwater()
            && !chunk.river.is_ocean()
            && !chunk.river.is_lake()
            && !chunk.river.is_river()
            && !matches!(chunk.get_biome(), BiomeKind::Ocean | BiomeKind::Lake)
            && chunk.alt > CONFIG.sea_level + min_alt
    })
}

fn land_disc_ok(land: &Land, center: Vec2<i32>, radius: i32, min_alt: f32) -> bool {
    if !chunk_is_land(land, center, min_alt) {
        return false;
    }
    for i in 0..8 {
        let angle = i as f32 * std::f32::consts::TAU / 8.0;
        let p = center
            + Vec2::new(
                (angle.cos() * radius as f32).round() as i32,
                (angle.sin() * radius as f32).round() as i32,
            );
        if !chunk_is_land(land, p, min_alt) {
            return false;
        }
    }
    true
}

fn far_enough(a: Vec2<i32>, b: Vec2<i32>, distance: i32) -> bool {
    let dx = (a.x - b.x) as i64;
    let dy = (a.y - b.y) as i64;
    dx * dx + dy * dy > (distance as i64) * (distance as i64)
}

fn clear_of_sites(pos: Vec2<i32>, radius: i32, sites: &[Vec2<i32>]) -> bool {
    sites
        .iter()
        .all(|site| far_enough(pos, *site, SITE_CLEARANCE + radius))
}

fn clear_of_landmarks(pos: Vec2<i32>, radius: i32) -> bool {
    let clear = LANDMARK_CLEARANCE + radius;
    !BOSSES.iter().any(|boss| {
        !far_enough(
            pos,
            Vec2::new(boss.arena_pos[0], boss.arena_pos[1]),
            clear,
        )
    }) && !REALM_PORTALS.iter().any(|portal| {
        !far_enough(
            pos,
            Vec2::new(portal.frame_pos[0], portal.frame_pos[1]),
            clear,
        )
    })
}

fn pick_spot(
    seed: u32,
    feature_id: &str,
    land: &Land,
    sites: &[Vec2<i32>],
    min_alt: f32,
    radius: i32,
    sample_radius: i32,
    placed: &[(Vec2<i32>, i32)],
) -> Option<Vec2<i32>> {
    let size = land.size(); // chunks
    let world_size = size.map(|e| e as i32 * 32);
    let margin = WORLD_EDGE_MARGIN + sample_radius + 16;
    let min_dim = size.x.min(size.y) as i32;
    let step = (min_dim / 16).max(4);
    let cols = (size.x as i32 / step).max(1);
    let rows = (size.y as i32 / step).max(1);
    let feature_hash = id_seed(feature_id);

    let valid = |pos: Vec2<i32>| -> bool {
        if pos.x < margin
            || pos.y < margin
            || pos.x >= world_size.x - margin
            || pos.y >= world_size.y - margin
        {
            return false;
        }
        if !land_disc_ok(land, pos, sample_radius, min_alt) {
            return false;
        }
        if !clear_of_sites(pos, sample_radius, sites)
            || !clear_of_landmarks(pos, sample_radius)
        {
            return false;
        }
        placed
            .iter()
            .all(|(other, other_radius)| far_enough(pos, *other, radius + *other_radius + 48))
    };

    let jitter = (step / 4).max(1);
    let mut cells = Vec::with_capacity((cols * rows) as usize);
    for cy in 0..rows {
        for cx in 0..cols {
            let key = hash_u32(
                seed ^ feature_hash
                    ^ (cx as u32).wrapping_mul(0x9e37_79b9)
                    ^ (cy as u32).wrapping_mul(0x85eb_ca6b),
            );
            cells.push((key, cx, cy));
        }
    }
    cells.sort_by_key(|(key, cx, cy)| (*key, *cx, *cy));

    for (key, cx, cy) in cells {
        let jx = (hash_u32(key ^ 0x51ed_2701) % (2 * jitter as u32 + 1)) as i32 - jitter;
        let jy = (hash_u32(key ^ 0xa3c5_9b17) % (2 * jitter as u32 + 1)) as i32 - jitter;
        let chunk_x = cx * step + step / 2 + jx;
        let chunk_y = cy * step + step / 2 + jy;
        let pos = Vec2::new(chunk_x * 32 + 16, chunk_y * 32 + 16);
        if valid(pos) {
            return Some(pos);
        }
    }

    // Dense deterministic fallback for maps where the coarse grid misses land.
    let inner_w = (world_size.x - 2 * margin).max(1);
    let inner_h = (world_size.y - 2 * margin).max(1);
    for attempt in 0..60_000u32 {
        let h1 = hash_u32(seed ^ feature_hash ^ attempt.wrapping_mul(0x9e37_79b9) ^ 0x1234_5678);
        let h2 = hash_u32(h1 ^ 0x85eb_ca6b ^ attempt);
        let pos = Vec2::new(
            margin + (h1 % inner_w as u32) as i32,
            margin + (h2 % inner_h as u32) as i32,
        );
        if valid(pos) {
            return Some(pos);
        }
    }
    None
}

/// Plan the positions of all overworld caves and sky islands for a world.
/// The result depends only on the seed, the land and the settlement positions.
pub fn plan_overworld_features(seed: u32, land: &Land, site_centers: &[Vec2<i32>]) -> OverworldPlan {
    let mut plan = OverworldPlan {
        seed,
        caves: Vec::with_capacity(CAVE_BIOME_COUNT),
        islands: Vec::with_capacity(SKY_ISLAND_COUNT),
    };
    let mut placed: Vec<(Vec2<i32>, i32)> = Vec::new();

    for (biome_index, cave) in CAVE_BIOMES.iter().enumerate() {
        let min_alt = cave.depth as f32 + 18.0;
        let Some(center) = pick_spot(
            seed,
            cave.id,
            land,
            site_centers,
            min_alt,
            cave.radius,
            cave.radius + 4,
            &placed,
        ) else {
            continue;
        };
        let entrance = center + Vec2::new(cave.radius - 6, 0);
        placed.push((center, cave.radius));
        plan.caves.push(CavePlacement {
            biome_index,
            center,
            entrance,
        });
    }

    for (island_index, island) in SKY_ISLANDS.iter().enumerate() {
        let Some(center) = pick_spot(
            seed,
            island.id,
            land,
            site_centers,
            14.0,
            island.radius,
            island.radius + 20,
            &placed,
        ) else {
            continue;
        };
        let offsets = [
            Vec2::new(island.radius + 14, 0),
            Vec2::new(-(island.radius + 14), 0),
            Vec2::new(0, island.radius + 14),
            Vec2::new(0, -(island.radius + 14)),
        ];
        let way_up = offsets
            .into_iter()
            .map(|offset| center + offset)
            .find(|pos| chunk_is_land(land, *pos, 4.0))
            .unwrap_or(center + Vec2::new(island.radius + 14, 0));
        placed.push((center, island.radius));
        plan.islands.push(IslandPlacement {
            island_index,
            center,
            way_up,
        });
    }

    plan
}

fn cave_floor_z(
    def: &OverworldCaveDef,
    center: Vec2<i32>,
    base_floor: i32,
    wpos: Vec2<i32>,
) -> i32 {
    let dist = (wpos - center).map(|e| e as f32).magnitude();
    let hash = column_hash(def.id, wpos);
    let mut floor = base_floor + ((hash % 5) as i32 - 2);
    if dist > def.radius as f32 * 0.82 {
        floor += 1;
    }
    floor
}

fn cave_ceiling_z(def: &OverworldCaveDef, center: Vec2<i32>, floor_z: i32, wpos: Vec2<i32>) -> i32 {
    let dist = (wpos - center).map(|e| e as f32).magnitude();
    let t = (dist / def.radius as f32).clamp(0.0, 1.0);
    let dome = ((1.0 - t * t) * 5.0).round() as i32;
    let hash = column_hash(def.id, wpos);
    floor_z + def.ceiling + dome + (((hash >> 8) % 3) as i32 - 1)
}

/// Peaceful herd animals that spawn in groups.
pub const PEACEFUL_HERD_ASSETS: [&str; 5] = [
    "common.entity.wild.peaceful.cattle",
    "common.entity.wild.peaceful.sheep",
    "common.entity.wild.peaceful.goat",
    "common.entity.wild.peaceful.pig",
    "common.entity.wild.peaceful.chicken",
];

/// Returns (herd size, baby count). Size is 3 to 6, babies are 1 or 2.
pub fn herd_profile(rng: &mut impl Rng) -> (usize, usize) {
    let size = rng.random_range(3..=6);
    let babies = if size >= 5 { 2 } else { 1 };
    (size, babies)
}

fn spawn_overworld_mob(
    canvas: &mut Canvas,
    mob: &OverworldMob,
    pos2: Vec2<i32>,
    z: f32,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
    loot: &[&str],
) {
    if !in_chunk(pos2, chunk_wpos2d, chunk_size) {
        return;
    }
    let offsets: Vec<Vec2<i32>> = if PEACEFUL_HERD_ASSETS.contains(&mob.asset) {
        let (size, _babies) = herd_profile(rng);
        let mut offsets = Vec::with_capacity(size);
        for i in 0..size {
            let angle = (i as f32 / size as f32) * std::f32::consts::TAU + rng.random_range(0.0..0.5);
            let r = if i == 0 { 0.0 } else { 1.5 + rng.random_range(0.0..1.5) };
            offsets.push(Vec2::new((angle.cos() * r).round() as i32, (angle.sin() * r).round() as i32));
        }
        offsets
    } else {
        vec![Vec2::new(0, 0)]
    };
    // Whole group must stay in this chunk and stand on open, dry ground.
    let valid = offsets.iter().all(|off| {
        let p = pos2 + *off;
        in_chunk(p, chunk_wpos2d, chunk_size)
            && canvas.find_spawn_pos(Vec3::new(p.x, p.y, z.round() as i32)).is_some()
            && !canvas.get(Vec3::new(p.x, p.y, z.round() as i32)).is_liquid()
    });
    if !valid {
        return;
    }
    let (_, babies) = if PEACEFUL_HERD_ASSETS.contains(&mob.asset) {
        let size = offsets.len();
        (size, if size >= 5 { 2 } else { 1 })
    } else {
        (1, 0)
    };
    for (i, off) in offsets.iter().enumerate() {
        let p = pos2 + *off;
        let pos = Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, z + 0.1);
        let mut entity = EntityInfo::at(pos).with_asset_expect(mob.asset, rng, time);
        entity.name = Some(Content::Plain(mob.name.to_string()));
        if i < babies {
            entity.scale = 0.6;
            let kind = match mob.asset {
                "common.entity.wild.peaceful.cattle" => Some(common::animals::AnimalKind::Cow),
                "common.entity.wild.peaceful.sheep" => Some(common::animals::AnimalKind::Sheep),
                "common.entity.wild.peaceful.goat" => Some(common::animals::AnimalKind::Goat),
                "common.entity.wild.peaceful.pig" => Some(common::animals::AnimalKind::Pig),
                "common.entity.wild.peaceful.chicken" => Some(common::animals::AnimalKind::Chicken),
                _ => None,
            };
            entity.animal_age = kind.map(common::animals::AnimalAge::new_baby);
        }
        if !loot.is_empty() {
            entity.loot = LootSpec::All(
                loot.iter()
                    .map(|item| LootSpec::Item((*item).to_owned()))
                    .collect(),
            );
        }
        entity.aggro_range_multiplier = 1.25;
        canvas.spawn(EntitySpawn::Entity(Box::new(entity)));
    }
}

fn build_cave(
    canvas: &mut Canvas,
    def: &OverworldCaveDef,
    placement: &CavePlacement,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let center = placement.center;
    let entrance = placement.entrance;
    let radius = def.radius;
    if !overlaps_chunk(center, radius + 6, chunk_wpos2d, chunk_size)
        && !overlaps_chunk(entrance, 6, chunk_wpos2d, chunk_size)
    {
        return;
    }
    let Some(center_col) = canvas.col_or_gen(center).map(|col| col.into_owned()) else {
        return;
    };
    let surface = ground_z(&center_col);
    let base_floor = (surface - def.depth).max(8);

    let floor_block = Block::new(def.floor_kind, rgb(def.floor));
    let wall_block = Block::new(def.wall_kind, rgb(def.wall));
    let accent_block = Block::new(def.accent_kind, rgb(def.accent));
    let glow_block = Block::new(def.glow_kind, rgb(def.glow));
    let light_block = Block::new(def.light_kind, rgb(def.light));
    let crystal_spire_stem = Block::new(def.accent_kind, rgb(def.accent));
    let crystal_spire_tip = Block::new(def.glow_kind, rgb(def.glow));

    // Chamber shell, floor, ceiling and air.
    for dy in 0..chunk_size.y {
        for dx in 0..chunk_size.x {
            let wpos = chunk_wpos2d + Vec2::new(dx, dy);
            let dist = (wpos - center).map(|e| e as f32).magnitude();
            if dist > radius as f32 {
                continue;
            }
            let hash = column_hash(def.id, wpos);
            let floor_z = cave_floor_z(def, center, base_floor, wpos);
            let ceil_z = cave_ceiling_z(def, center, floor_z, wpos);
            let rim = dist > radius as f32 - 2.2;
            for z in (floor_z - 2)..=(ceil_z + 3) {
                let block = if z < floor_z {
                    if z == floor_z - 1 {
                        floor_block
                    } else {
                        wall_block
                    }
                } else if z == floor_z {
                    match def.hazard {
                        CaveHazard::Lava => {
                            if dist > 5.5 && dist < radius as f32 * 0.68 && hash % 7 == 0 {
                                Block::new(BlockKind::Lava, rgb(def.glow))
                            } else if hash % 23 == 0 {
                                accent_block
                            } else {
                                floor_block
                            }
                        },
                        CaveHazard::Ice => {
                            if dist > 4.0 && hash % 6 == 0 {
                                Block::new(BlockKind::Ice, rgb(def.floor))
                            } else if hash % 17 == 0 {
                                accent_block
                            } else {
                                floor_block
                            }
                        },
                        CaveHazard::Spores => {
                            if hash % 19 == 0 {
                                accent_block
                            } else {
                                floor_block
                            }
                        },
                        CaveHazard::CrystalSpires => {
                            if hash % 13 == 0 {
                                accent_block
                            } else {
                                floor_block
                            }
                        },
                    }
                } else if z == ceil_z {
                    if hash % 19 == 0 {
                        light_block
                    } else if hash % 7 == 0 {
                        accent_block
                    } else {
                        wall_block
                    }
                } else if z > ceil_z {
                    wall_block
                } else if rim {
                    if hash % 29 == 0 {
                        accent_block
                    } else {
                        wall_block
                    }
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
        }
    }

    // Plants, crystal spires, shadowy rim glow and ore veins.
    for dy in 0..chunk_size.y {
        for dx in 0..chunk_size.x {
            let wpos = chunk_wpos2d + Vec2::new(dx, dy);
            let dist = (wpos - center).map(|e| e as f32).magnitude();
            if dist > radius as f32 - 2.5 {
                continue;
            }
            let near_chest = (wpos - center).magnitude_squared() < 36;
            let near_entrance = (wpos - entrance).magnitude_squared() < 25;
            if near_chest || near_entrance {
                continue;
            }
            let hash = column_hash(def.id, wpos);
            let floor_z = cave_floor_z(def, center, base_floor, wpos);

            let spire_here = matches!(
                def.hazard,
                CaveHazard::CrystalSpires | CaveHazard::Ice | CaveHazard::Lava
            ) && hash % 61 == 0
                && dist > 5.0
                && dist < radius as f32 - 5.0;
            if spire_here {
                let height = 2 + ((hash >> 4) % 3) as i32;
                for h in 1..=height {
                    let block = if h == height {
                        if def.hazard == CaveHazard::Ice {
                            glow_block
                        } else {
                            crystal_spire_tip
                        }
                    } else {
                        crystal_spire_stem
                    };
                    set_in_chunk(
                        canvas,
                        Vec3::new(wpos.x, wpos.y, floor_z + h),
                        block,
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            } else if !def.plants.is_empty() && hash % 11 == 0 {
                let sprite = def.plants[((hash >> 10) as usize) % def.plants.len()];
                set_in_chunk(
                    canvas,
                    Vec3::new(wpos.x, wpos.y, floor_z + 1),
                    Block::air(sprite),
                    chunk_wpos2d,
                    chunk_size,
                );
            }

            if !def.ores.is_empty() && hash % 17 == 0 {
                let item = def.ores[((hash >> 12) as usize) % def.ores.len()];
                if let Some(sprite) = ore_sprite(item) {
                    set_in_chunk(
                        canvas,
                        Vec3::new(wpos.x, wpos.y, floor_z + 1),
                        Block::air(sprite),
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            }

            // Bright accent embedded in the rim wall.
            if dist > radius as f32 - 4.0 && hash % 37 == 0 {
                let ceil_z = cave_ceiling_z(def, center, floor_z, wpos);
                set_in_chunk(
                    canvas,
                    Vec3::new(wpos.x, wpos.y, floor_z + 2),
                    glow_block,
                    chunk_wpos2d,
                    chunk_size,
                );
                set_in_chunk(
                    canvas,
                    Vec3::new(wpos.x, wpos.y, ceil_z),
                    light_block,
                    chunk_wpos2d,
                    chunk_size,
                );
            }
        }
    }

    // Flat safe platform and loot chest at the chamber centre.
    for dx in -1..=1 {
        for dy in -1..=1 {
            set_in_chunk(
                canvas,
                Vec3::new(center.x + dx, center.y + dy, base_floor),
                floor_block,
                chunk_wpos2d,
                chunk_size,
            );
            for z in (base_floor + 1)..=(base_floor + 5) {
                set_in_chunk(
                    canvas,
                    Vec3::new(center.x + dx, center.y + dy, z),
                    Block::empty(),
                    chunk_wpos2d,
                    chunk_size,
                );
            }
        }
    }
    set_in_chunk(
        canvas,
        Vec3::new(center.x, center.y, base_floor + 1),
        Block::air(SpriteKind::DungeonChest0),
        chunk_wpos2d,
        chunk_size,
    );

    // Spiral entrance shaft from the surface down into the chamber.
    if let Some(entrance_col) = canvas.col_or_gen(entrance).map(|col| col.into_owned()) {
        let surface_z = ground_z(&entrance_col);
        let shaft_top = surface_z + 2;
        for dx in -2..=2 {
            for dy in -2..=2 {
                if dx * dx + dy * dy > 5 {
                    continue;
                }
                for z in (base_floor - 1)..=shaft_top {
                    set_in_chunk(
                        canvas,
                        Vec3::new(entrance.x + dx, entrance.y + dy, z),
                        Block::empty(),
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            }
        }
        let steps = (surface_z - base_floor).max(0);
        for h in 0..=steps {
            let z = base_floor + h;
            let angle = h as f32 * 0.55;
            let step_pos = entrance
                + Vec2::new(
                    (angle.cos() * 2.0).round() as i32,
                    (angle.sin() * 2.0).round() as i32,
                );
            set_in_chunk(
                canvas,
                Vec3::new(step_pos.x, step_pos.y, z),
                accent_block,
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
    for (mob_index, mob) in def.mobs.iter().enumerate() {
        for copy in 0..MOBS_PER_TYPE {
            let seed = hash_u32(
                id_seed(def.id)
                    ^ (mob_index as u32).wrapping_mul(0x9e37_79b9)
                    ^ (copy as u32).wrapping_mul(0x85eb_ca6b)
                    ^ 0x000c_0001,
            );
            let angle = (seed & 0xffff) as f32 / 65_536.0 * std::f32::consts::TAU;
            let ring = 4.0 + ((seed >> 16) & 0xffff) as f32 / 65_536.0 * (radius as f32 * 0.45);
            let pos2 = center
                + Vec2::new(
                    (angle.cos() * ring).round() as i32,
                    (angle.sin() * ring).round() as i32,
                );
            spawn_overworld_mob(
                canvas,
                mob,
                pos2,
                (base_floor + 1) as f32,
                chunk_wpos2d,
                chunk_size,
                rng,
                time,
                def.loot,
            );
        }
    }
}

fn shape_coverage(shape: IslandShape, dx: i32, dy: i32, radius: i32) -> Option<f32> {
    let r = radius as f32;
    let x = dx as f32;
    let y = dy as f32;
    let d = (x * x + y * y).sqrt();
    match shape {
        IslandShape::Round => {
            if d > r {
                None
            } else {
                Some(((r - d) / r).clamp(0.0, 1.0))
            }
        },
        IslandShape::Crescent => {
            if d > r {
                return None;
            }
            let cut_cx = r * 0.38;
            let cut_r = r * 0.72;
            let cut_d = ((x - cut_cx) * (x - cut_cx) + y * y).sqrt();
            if cut_d < cut_r {
                return None;
            }
            let margin = (r - d).min(cut_d - cut_r);
            Some((margin / r).clamp(0.0, 1.0))
        },
        IslandShape::Twin => {
            let lobe_r = r * 0.60;
            let lobe_cx = r * 0.38;
            let d1 = ((x + lobe_cx) * (x + lobe_cx) + y * y).sqrt();
            let d2 = ((x - lobe_cx) * (x - lobe_cx) + y * y).sqrt();
            let m1 = lobe_r - d1;
            let m2 = lobe_r - d2;
            let bridge = if x.abs() < lobe_cx {
                r * 0.26 - y.abs()
            } else {
                -1.0
            };
            let margin = m1.max(m2).max(bridge);
            if margin <= 0.0 {
                None
            } else {
                Some((margin / lobe_r).clamp(0.0, 1.0))
            }
        },
        IslandShape::Ring => {
            let inner_r = r * 0.40;
            if d > r || d < inner_r {
                None
            } else {
                Some(((r - d).min(d - inner_r) / r).clamp(0.0, 1.0))
            }
        },
        IslandShape::Spire => {
            let angle = y.atan2(x);
            let r_eff = r * (0.55 + 0.35 * (angle * 3.0).sin().abs());
            if d > r_eff {
                None
            } else {
                Some(((r_eff - d) / r_eff).clamp(0.0, 1.0))
            }
        },
    }
}

pub fn island_anchor(shape: IslandShape, center: Vec2<i32>, radius: i32) -> Vec2<i32> {
    match shape {
        IslandShape::Round | IslandShape::Spire => center,
        IslandShape::Crescent => center + Vec2::new(-(radius * 45 / 100), 0),
        IslandShape::Twin => center + Vec2::new(-(radius * 38 / 100), 0),
        IslandShape::Ring => center + Vec2::new(radius * 70 / 100, 0),
    }
}

fn fill_solid(
    canvas: &mut Canvas,
    pos: Vec3<i32>,
    block: Block,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    set_in_chunk(canvas, pos, block, chunk_wpos2d, chunk_size);
}

fn build_structure(
    canvas: &mut Canvas,
    def: &OverworldIslandDef,
    anchor: Vec2<i32>,
    top_z: i32,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) -> Vec2<i32> {
    let Some(structure) = def.structure else {
        return anchor;
    };
    let rock = Block::new(def.rock_kind, rgb(def.rock));
    let dark = Block::new(BlockKind::Rock, rgb(def.dark));
    let accent = Block::new(def.accent_kind, rgb(def.accent));
    let glow = Block::new(def.glow_kind, rgb(def.glow));

    let chest_pos = match structure {
        IslandStructure::Shrine => {
            // 7x7 paved shrine with four pillars, glowing altar and roof.
            for dx in -3..=3 {
                for dy in -3..=3 {
                    fill_solid(
                        canvas,
                        Vec3::new(anchor.x + dx, anchor.y + dy, top_z - 1),
                        dark,
                        chunk_wpos2d,
                        chunk_size,
                    );
                    if dx.abs() == 3 || dy.abs() == 3 {
                        for h in 0..4 {
                            let corner = dx.abs() == 3 && dy.abs() == 3;
                            let block = if corner && h == 3 { glow } else { rock };
                            fill_solid(
                                canvas,
                                Vec3::new(anchor.x + dx, anchor.y + dy, top_z + h),
                                block,
                                chunk_wpos2d,
                                chunk_size,
                            );
                        }
                    }
                }
            }
            for dx in -2..=2 {
                for dy in -2..=2 {
                    fill_solid(
                        canvas,
                        Vec3::new(anchor.x + dx, anchor.y + dy, top_z + 4),
                        if dx.abs() <= 1 && dy.abs() <= 1 { glow } else { accent },
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            }
            fill_solid(
                canvas,
                Vec3::new(anchor.x, anchor.y - 2, top_z),
                glow,
                chunk_wpos2d,
                chunk_size,
            );
            anchor
        },
        IslandStructure::Watchtower => {
            // 5x5 hollow tower with a doorway, battlements and beacon.
            for dx in -2i32..=2 {
                for dy in -2i32..=2 {
                    let wall = dx.abs() == 2 || dy.abs() == 2;
                    let doorway = dx == 2 && dy == 0;
                    fill_solid(
                        canvas,
                        Vec3::new(anchor.x + dx, anchor.y + dy, top_z - 1),
                        dark,
                        chunk_wpos2d,
                        chunk_size,
                    );
                    if wall && !doorway {
                        for h in 0..7 {
                            fill_solid(
                                canvas,
                                Vec3::new(anchor.x + dx, anchor.y + dy, top_z + h),
                                if h == 6 && (dx + dy).rem_euclid(2) == 0 {
                                    accent
                                } else {
                                    rock
                                },
                                chunk_wpos2d,
                                chunk_size,
                            );
                        }
                    }
                }
            }
            fill_solid(
                canvas,
                Vec3::new(anchor.x, anchor.y, top_z + 7),
                glow,
                chunk_wpos2d,
                chunk_size,
            );
            anchor
        },
        IslandStructure::Windmill => {
            // 5x5 base, roof and four blocky sails.
            for dx in -2i32..=2 {
                for dy in -2i32..=2 {
                    let wall = dx.abs() == 2 || dy.abs() == 2;
                    let doorway = dx == 2 && dy == 0;
                    fill_solid(
                        canvas,
                        Vec3::new(anchor.x + dx, anchor.y + dy, top_z - 1),
                        dark,
                        chunk_wpos2d,
                        chunk_size,
                    );
                    if wall && !doorway {
                        for h in 0..4 {
                            fill_solid(
                                canvas,
                                Vec3::new(anchor.x + dx, anchor.y + dy, top_z + h),
                                rock,
                                chunk_wpos2d,
                                chunk_size,
                            );
                        }
                    } else if doorway && dy == 0 {
                        for h in 0..3 {
                            set_in_chunk(
                                canvas,
                                Vec3::new(anchor.x + dx, anchor.y + dy, top_z + h),
                                Block::empty(),
                                chunk_wpos2d,
                                chunk_size,
                            );
                        }
                    }
                    fill_solid(
                        canvas,
                        Vec3::new(anchor.x + dx, anchor.y + dy, top_z + 4),
                        accent,
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            }
            let hub = Vec3::new(anchor.x + 3, anchor.y, top_z + 3);
            fill_solid(canvas, hub, glow, chunk_wpos2d, chunk_size);
            for arm in 1..=4 {
                for (sx, sz) in [(0, arm), (0, -arm), (arm, 0), (-arm, 0)] {
                    fill_solid(
                        canvas,
                        Vec3::new(hub.x, hub.y + sx, hub.z + sz),
                        if arm <= 2 { accent } else { dark },
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            }
            anchor
        },
        IslandStructure::Camp => {
            // Palisade posts around a small hut with a campfire.
            for dx in -4i32..=4 {
                for dy in -4i32..=4 {
                    let ring = dx.abs() == 4 || dy.abs() == 4;
                    if ring && (dx + dy).rem_euclid(2) == 0 {
                        let h = 2 + ((dx * 3 + dy * 5).unsigned_abs() % 2) as i32;
                        for z in 0..h {
                            fill_solid(
                                canvas,
                                Vec3::new(anchor.x + dx, anchor.y + dy, top_z + z),
                                dark,
                                chunk_wpos2d,
                                chunk_size,
                            );
                        }
                    }
                }
            }
            for dx in -2i32..=2 {
                for dy in -2i32..=2 {
                    let wall = dx.abs() == 2 || dy.abs() == 2;
                    let doorway = dx == 2 && dy == 0;
                    fill_solid(
                        canvas,
                        Vec3::new(anchor.x + dx, anchor.y + dy, top_z - 1),
                        dark,
                        chunk_wpos2d,
                        chunk_size,
                    );
                    if wall && !doorway {
                        for h in 0..3 {
                            fill_solid(
                                canvas,
                                Vec3::new(anchor.x + dx, anchor.y + dy, top_z + h),
                                rock,
                                chunk_wpos2d,
                                chunk_size,
                            );
                        }
                    }
                    fill_solid(
                        canvas,
                        Vec3::new(anchor.x + dx, anchor.y + dy, top_z + 3),
                        accent,
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            }
            let fire = Vec3::new(anchor.x - 3, anchor.y, top_z);
            fill_solid(canvas, fire, glow, chunk_wpos2d, chunk_size);
            anchor
        },
    };
    chest_pos
}

fn build_way_up(
    canvas: &mut Canvas,
    def: &OverworldIslandDef,
    placement: &IslandPlacement,
    top_z: i32,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
) {
    let center = placement.center;
    let way_up = placement.way_up;
    let radius = def.radius;
    if !overlaps_chunk(center, radius + 24, chunk_wpos2d, chunk_size)
        && !overlaps_chunk(way_up, 6, chunk_wpos2d, chunk_size)
    {
        return;
    }
    let Some(way_col) = canvas.col_or_gen(way_up).map(|col| col.into_owned()) else {
        return;
    };
    let natural_ground = ground_z(&way_col);
    let base = natural_ground.min(top_z - 8).max(2);

    let soil = Block::new(def.soil_kind, rgb(def.soil));
    let rock = Block::new(def.rock_kind, rgb(def.rock));
    let dark = Block::new(BlockKind::Rock, rgb(def.dark));
    let accent = Block::new(def.accent_kind, rgb(def.accent));
    let glow = Block::new(def.glow_kind, rgb(def.glow));
    let leaf = Block::new(BlockKind::Leaves, rgb([78, 154, 74]));
    let stem = Block::new(BlockKind::Wood, rgb([72, 116, 58]));

    // Clear a small shaft around the way up and build the climb.
    let shaft_r = match def.way_up {
        WayUpKind::WindLift => 4,
        WayUpKind::ChainLift => 4,
        WayUpKind::Beanstalk => 5,
    };
    for dx in -shaft_r..=shaft_r {
        for dy in -shaft_r..=shaft_r {
            if dx * dx + dy * dy > shaft_r * shaft_r + 1 {
                continue;
            }
            for z in base..=(top_z + 5) {
                set_in_chunk(
                    canvas,
                    Vec3::new(way_up.x + dx, way_up.y + dy, z),
                    Block::empty(),
                    chunk_wpos2d,
                    chunk_size,
                );
            }
            set_in_chunk(
                canvas,
                Vec3::new(way_up.x + dx, way_up.y + dy, base - 1),
                soil,
                chunk_wpos2d,
                chunk_size,
            );
        }
    }

    match def.way_up {
        WayUpKind::WindLift => {
            // Open updraft shaft with wind-worn pillars and a spiral of steps.
            for dx in [-3, 3] {
                for dy in [-3, 3] {
                    for z in base..=top_z {
                        if (z - base) % 8 == 0 {
                            fill_solid(
                                canvas,
                                Vec3::new(way_up.x + dx, way_up.y + dy, z),
                                glow,
                                chunk_wpos2d,
                                chunk_size,
                            );
                        } else if (z - base) % 2 == 0 {
                            fill_solid(
                                canvas,
                                Vec3::new(way_up.x + dx, way_up.y + dy, z),
                                rock,
                                chunk_wpos2d,
                                chunk_size,
                            );
                        }
                    }
                }
            }
            for h in 0..(top_z - base) {
                let z = base + h;
                let angle = h as f32 * 0.48;
                let step_pos = way_up
                    + Vec2::new(
                        (angle.cos() * 2.4).round() as i32,
                        (angle.sin() * 2.4).round() as i32,
                    );
                set_in_chunk(
                    canvas,
                    Vec3::new(step_pos.x, step_pos.y, z),
                    if h % 10 == 0 { accent } else { soil },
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
        },
        WayUpKind::ChainLift => {
            // Dark central chain post with broad linked platforms.
            for z in base..top_z {
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        fill_solid(
                            canvas,
                            Vec3::new(way_up.x + dx, way_up.y + dy, z),
                            if z % 6 == 0 { glow } else { dark },
                            chunk_wpos2d,
                            chunk_size,
                        );
                    }
                }
                if (z - base) % 6 == 3 {
                    for dx in [-2, 2] {
                        for dy in -2..=2 {
                            fill_solid(
                                canvas,
                                Vec3::new(way_up.x + dx, way_up.y + dy, z),
                                accent,
                                chunk_wpos2d,
                                chunk_size,
                            );
                        }
                    }
                }
                let angle = z as f32 * 0.42;
                let step_pos = way_up
                    + Vec2::new(
                        (angle.cos() * 3.3).round() as i32,
                        (angle.sin() * 3.3).round() as i32,
                    );
                set_in_chunk(
                    canvas,
                    Vec3::new(step_pos.x, step_pos.y, z),
                    rock,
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
        },
        WayUpKind::Beanstalk => {
            // Thick green stalk with spiral leaves that act as steps.
            for z in base..top_z {
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        if dx * dx + dy * dy <= 2 {
                            fill_solid(
                                canvas,
                                Vec3::new(way_up.x + dx, way_up.y + dy, z),
                                stem,
                                chunk_wpos2d,
                                chunk_size,
                            );
                        }
                    }
                }
                let angle = z as f32 * 0.52;
                let step_pos = way_up
                    + Vec2::new(
                        (angle.cos() * 3.4).round() as i32,
                        (angle.sin() * 3.4).round() as i32,
                    );
                for (sx, sy) in [(0, 0), (1, 0), (0, 1)] {
                    set_in_chunk(
                        canvas,
                        Vec3::new(step_pos.x + sx, step_pos.y + sy, z),
                        if z % 9 == 0 { glow } else { leaf },
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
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
        },
    }
    // Top landing at the way up so the bridge joins the island surface.
    for dx in -2..=2 {
        for dy in -2..=2 {
            fill_solid(
                canvas,
                Vec3::new(way_up.x + dx, way_up.y + dy, top_z - 1),
                accent,
                chunk_wpos2d,
                chunk_size,
            );
            for z in top_z..=(top_z + 3) {
                set_in_chunk(
                    canvas,
                    Vec3::new(way_up.x + dx, way_up.y + dy, z),
                    Block::empty(),
                    chunk_wpos2d,
                    chunk_size,
                );
            }
        }
    }

    // A short bridge from the top landing to the island edge.
    let dir = (center - way_up).map(|e| e as f32);
    let len = dir.magnitude().max(1.0);
    let step = dir / len;
    let mut t = 0.0_f32;
    while t <= len {
        let p = way_up.map(|e| e as f32) + step * t;
        let p2 = Vec2::new(p.x.round() as i32, p.y.round() as i32);
        if shape_coverage(def.shape, p2.x - center.x, p2.y - center.y, radius).is_some() {
            break;
        }
        let perp = Vec2::new(-step.y, step.x);
        for side in -1..=1 {
            let b = p2 + Vec2::new((perp.x * side as f32).round() as i32, (perp.y * side as f32).round() as i32);
            set_in_chunk(
                canvas,
                Vec3::new(b.x, b.y, top_z - 1),
                accent,
                chunk_wpos2d,
                chunk_size,
            );
            for z in top_z..=(top_z + 2) {
                set_in_chunk(
                    canvas,
                    Vec3::new(b.x, b.y, z),
                    Block::empty(),
                    chunk_wpos2d,
                    chunk_size,
                );
            }
        }
        t += 1.0;
    }
}

fn build_island(
    canvas: &mut Canvas,
    def: &OverworldIslandDef,
    placement: &IslandPlacement,
    chunk_wpos2d: Vec2<i32>,
    chunk_size: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
) {
    let center = placement.center;
    let way_up = placement.way_up;
    let radius = def.radius;
    if !overlaps_chunk(center, radius + 24, chunk_wpos2d, chunk_size)
        && !overlaps_chunk(way_up, 6, chunk_wpos2d, chunk_size)
    {
        return;
    }
    let Some(center_col) = canvas.col_or_gen(center).map(|col| col.into_owned()) else {
        return;
    };
    let ground_at_center = ground_z(&center_col);
    let top_z = ground_at_center + def.height;
    let shape = def.shape;

    let top_block = Block::new(def.top_kind, rgb(def.top));
    let soil_block = Block::new(def.soil_kind, rgb(def.soil));
    let rock_block = Block::new(def.rock_kind, rgb(def.rock));
    let dark_block = Block::new(BlockKind::Rock, rgb(def.dark));
    let accent_block = Block::new(def.accent_kind, rgb(def.accent));
    let glow_block = Block::new(def.glow_kind, rgb(def.glow));

    let anchor = island_anchor(shape, center, radius);

    for dy in 0..chunk_size.y {
        for dx in 0..chunk_size.x {
            let wpos = chunk_wpos2d + Vec2::new(dx, dy);
            let Some(cov) = shape_coverage(shape, wpos.x - center.x, wpos.y - center.y, radius)
            else {
                continue;
            };
            let hash = column_hash(def.id, wpos);
            let top = top_z - if cov < 0.05 { 1 } else { 0 };
            let thickness = 4 + (cov * 12.0).round() as i32 + (hash % 3) as i32;
            for z in (top - thickness)..top {
                let block = if z == top - 1 {
                    if cov < 0.12 && hash % 5 == 0 {
                        accent_block
                    } else {
                        top_block
                    }
                } else if z >= top - 4 {
                    soil_block
                } else if z >= top - thickness / 2 {
                    rock_block
                } else {
                    dark_block
                };
                fill_solid(
                    canvas,
                    Vec3::new(wpos.x, wpos.y, z),
                    block,
                    chunk_wpos2d,
                    chunk_size,
                );
            }
            if hash % 43 == 0 && thickness > 6 {
                fill_solid(
                    canvas,
                    Vec3::new(wpos.x, wpos.y, top - thickness + 2),
                    glow_block,
                    chunk_wpos2d,
                    chunk_size,
                );
            }
            for z in top..(top + 10) {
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

    // Plants on the island top, away from the structure and way up.
    for dy in 0..chunk_size.y {
        for dx in 0..chunk_size.x {
            let wpos = chunk_wpos2d + Vec2::new(dx, dy);
            if shape_coverage(shape, wpos.x - center.x, wpos.y - center.y, radius).is_none() {
                continue;
            }
            if (wpos - anchor).magnitude_squared() < 81 || (wpos - way_up).magnitude_squared() < 100
            {
                continue;
            }
            let hash = column_hash(def.id, wpos);
            if !def.plants.is_empty() && hash % 9 == 0 {
                let sprite = def.plants[((hash >> 9) as usize) % def.plants.len()];
                set_in_chunk(
                    canvas,
                    Vec3::new(wpos.x, wpos.y, top_z),
                    Block::air(sprite),
                    chunk_wpos2d,
                    chunk_size,
                );
            }
        }
    }

    let chest_pos = build_structure(canvas, def, anchor, top_z, chunk_wpos2d, chunk_size);
    // Make sure the reward chest stands on a block.
    if in_chunk(chest_pos, chunk_wpos2d, chunk_size)
        && shape_coverage(shape, chest_pos.x - center.x, chest_pos.y - center.y, radius)
            .is_some()
    {
        if def.structure.is_none() {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    fill_solid(
                        canvas,
                        Vec3::new(chest_pos.x + dx, chest_pos.y + dy, top_z - 1),
                        accent_block,
                        chunk_wpos2d,
                        chunk_size,
                    );
                }
            }
        }
        set_in_chunk(
            canvas,
            Vec3::new(chest_pos.x, chest_pos.y, top_z),
            Block::air(SpriteKind::DungeonChest0),
            chunk_wpos2d,
            chunk_size,
        );
        for z in 1..=2 {
            set_in_chunk(
                canvas,
                Vec3::new(chest_pos.x, chest_pos.y, top_z + z),
                Block::empty(),
                chunk_wpos2d,
                chunk_size,
            );
        }
    }

    build_way_up(canvas, def, placement, top_z, chunk_wpos2d, chunk_size);

    // Island guardians.
    for (mob_index, mob) in def.mobs.iter().enumerate() {
        let seed = hash_u32(
            id_seed(def.id) ^ (mob_index as u32).wrapping_mul(0x9e37_79b9) ^ 0x0005_0005,
        );
        let angle = (seed & 0xffff) as f32 / 65_536.0 * std::f32::consts::TAU;
        let ring = radius as f32 * 0.35;
        let pos2 = center
            + Vec2::new(
                (angle.cos() * ring).round() as i32,
                (angle.sin() * ring).round() as i32,
            );
        if shape_coverage(shape, pos2.x - center.x, pos2.y - center.y, radius).is_some()
            && (pos2 - anchor).magnitude_squared() > 49
        {
            spawn_overworld_mob(
                canvas,
                mob,
                pos2,
                top_z as f32,
                chunk_wpos2d,
                chunk_size,
                rng,
                time,
                def.loot,
            );
        }
    }
}

/// Apply the overworld caves and sky islands layer to one chunk.
pub fn apply_overworld_features_to(
    canvas: &mut Canvas,
    chunk_wpos2d: Vec2<i32>,
    rng: &mut impl Rng,
    time: Option<&(TimeOfDay, Calendar)>,
    plan: &OverworldPlan,
) {
    let area = canvas.area();
    let chunk_size = Vec2::new(area.size().w as i32, area.size().h as i32);
    for placement in &plan.caves {
        if let Some(def) = CAVE_BIOMES.get(placement.biome_index) {
            build_cave(
                canvas,
                def,
                placement,
                chunk_wpos2d,
                chunk_size,
                rng,
                time,
            );
        }
    }
    for placement in &plan.islands {
        if let Some(def) = SKY_ISLANDS.get(placement.island_index) {
            build_island(
                canvas,
                def,
                placement,
                chunk_wpos2d,
                chunk_size,
                rng,
                time,
            );
        }
    }
}

/// World-space sample helper used by the headless preview renderer.
pub fn block_at(
    chunks: &std::collections::HashMap<Vec2<i32>, common::terrain::TerrainChunk>,
    wpos: Vec3<i32>,
) -> Option<Block> {
    let chunk_pos = wpos.xy().map(|e| e.div_euclid(32));
    let local = Vec3::new(wpos.x.rem_euclid(32), wpos.y.rem_euclid(32), wpos.z);
    chunks.get(&chunk_pos)?.get(local).ok().copied()
}
