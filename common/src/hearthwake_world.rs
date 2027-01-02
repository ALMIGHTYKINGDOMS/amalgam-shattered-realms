//! World content for Hearthwake Reach (realm 1).
//!
//! Ten land biomes, four sky islands above Ashen Ridge and five cave biomes
//! below the realm. Every row is static data so world generation, map markers
//! and tests share one source of truth. Every terrain and structure block is a
//! realm block from the realm content module.

use crate::{
    bosses::{
        BOSSES, REALM_HEARTHWAKE, REALM_PORTALS, REALMS, RealmDef, RealmPortalDef,
        hearthwake_delve_boss,
    },
    comp::Content,
    delves::{DELVES, DelveBlockSet, delve_block_set},
    hearthwake_story::{CHAPTERS, ChapterDef, StoryStage, StoryTask},
    map::{Marker, MarkerKind},
    realm_hearthwake,
    terrain::{Block, BlockKind},
};
use vek::Vec2;

pub const HEARTHWAKE_REALM_ID: &str = "hearthwake_reach";
pub const HEARTHWAKE_LAND_BIOME_COUNT: usize = 10;
pub const HEARTHWAKE_SKY_ISLAND_COUNT: usize = 4;
pub const HEARTHWAKE_CAVE_BIOME_COUNT: usize = 5;
/// Minimum island span in blocks along each axis.
pub const SKY_ISLAND_MIN_SPAN: i32 = 150;
/// The full walkable radius of Hearthwake Reach around its realm centre.
pub const HEARTHWAKE_REALM_RADIUS: i32 = 95;

/// One of the three settlements in Hearthwake Reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HearthPlaceKind {
    Village,
    Town,
    Capital,
}

impl HearthPlaceKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::Village => "village",
            Self::Town => "town",
            Self::Capital => "capital",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Village => "Village",
            Self::Town => "Town",
            Self::Capital => "Capital",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HearthPlaceDef {
    pub kind: HearthPlaceKind,
    pub name: &'static str,
    pub center: [i32; 2],
    pub radius: i32,
}

/// Fixed settlements of Hearthwake Reach, away from bosses, caves and portals.
pub const HEARTHWAKE_PLACES: [HearthPlaceDef; 3] = [
    HearthPlaceDef {
        kind: HearthPlaceKind::Village,
        name: "Hearthwake Village",
        center: [45, 44],
        radius: 12,
    },
    HearthPlaceDef {
        kind: HearthPlaceKind::Town,
        name: "Hearthwake Town",
        center: [175, 122],
        radius: 15,
    },
    HearthPlaceDef {
        kind: HearthPlaceKind::Capital,
        name: "Hearthwake Capital",
        center: [115, 172],
        radius: 18,
    },
];

/// True when a world position is inside Hearthwake Reach: the realm circle,
/// any land biome, any sky island footprint or any cave footprint.
pub fn hearthwake_contains(pos: Vec2<i32>) -> bool {
    let center = Vec2::new(realm().center[0], realm().center[1]);
    if (pos - center).magnitude_squared() <= HEARTHWAKE_REALM_RADIUS * HEARTHWAKE_REALM_RADIUS {
        return true;
    }
    for biome in LAND_BIOMES {
        let c = Vec2::new(biome.center[0], biome.center[1]);
        if (pos - c).magnitude_squared() <= (biome.radius + 2) * (biome.radius + 2) {
            return true;
        }
    }
    for island in SKY_ISLANDS {
        let c = Vec2::new(island.center[0], island.center[1]);
        if (pos - c).magnitude_squared() <= (island.radius + 2) * (island.radius + 2) {
            return true;
        }
        let way = Vec2::new(island.way_up_pos[0], island.way_up_pos[1]);
        if (pos - way).magnitude_squared() <= 8 * 8 {
            return true;
        }
    }
    for cave in CAVE_BIOMES {
        let c = Vec2::new(cave.center[0], cave.center[1]);
        let e = Vec2::new(cave.entrance_pos[0], cave.entrance_pos[1]);
        if (pos - c).magnitude_squared() <= (cave.radius + 2) * (cave.radius + 2)
            || (pos - e).magnitude_squared() <= 8 * 8
        {
            return true;
        }
    }
    for place in HEARTHWAKE_PLACES {
        let c = Vec2::new(place.center[0], place.center[1]);
        if (pos - c).magnitude_squared() <= (place.radius + 2) * (place.radius + 2) {
            return true;
        }
    }
    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HearthTerrainShape {
    RollingMeadows,
    AutumnWoodland,
    DeepForest,
    TerracedFarmland,
    RiverValley,
    ClayLimestoneHills,
    VolcanicRidge,
    SeaCliffs,
    Wetland,
    DryScrub,
}

impl HearthTerrainShape {
    pub fn id(self) -> &'static str {
        match self {
            Self::RollingMeadows => "rolling_meadows",
            Self::AutumnWoodland => "autumn_woodland",
            Self::DeepForest => "deep_forest",
            Self::TerracedFarmland => "terraced_farmland",
            Self::RiverValley => "river_valley",
            Self::ClayLimestoneHills => "clay_limestone_hills",
            Self::VolcanicRidge => "volcanic_ridge",
            Self::SeaCliffs => "sea_cliffs",
            Self::Wetland => "wetland",
            Self::DryScrub => "dry_scrub",
        }
    }

    /// Maximum added terrain height in blocks.
    pub fn height(self) -> i32 {
        match self {
            Self::RollingMeadows => 3,
            Self::AutumnWoodland => 5,
            Self::DeepForest => 4,
            Self::TerracedFarmland => 2,
            Self::RiverValley => 3,
            Self::ClayLimestoneHills => 10,
            Self::VolcanicRidge => 18,
            Self::SeaCliffs => 8,
            Self::Wetland => 1,
            Self::DryScrub => 4,
        }
    }

    /// Terrain roughness from 0.0 (flat) to 1.0 (jagged).
    pub fn roughness(self) -> f32 {
        match self {
            Self::RollingMeadows => 0.35,
            Self::AutumnWoodland => 0.45,
            Self::DeepForest => 0.40,
            Self::TerracedFarmland => 0.10,
            Self::RiverValley => 0.25,
            Self::ClayLimestoneHills => 0.75,
            Self::VolcanicRidge => 1.0,
            Self::SeaCliffs => 0.80,
            Self::Wetland => 0.08,
            Self::DryScrub => 0.50,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HearthPalette {
    pub floor: [u8; 3],
    pub grass: [u8; 3],
    pub stone: [u8; 3],
    pub dark: [u8; 3],
    pub accent: [u8; 3],
    pub glow: [u8; 3],
    pub wood: [u8; 3],
    pub ruin: [u8; 3],
    pub water: [u8; 3],
    pub sky: [u8; 3],
    pub fog: [u8; 3],
    pub light: [u8; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct HearthBiomeHooks {
    pub ambience_3d: &'static str,
    pub light_mood: &'static str,
    pub sky_mood: &'static str,
    pub music_cue: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct HearthBiomeDef {
    pub id: &'static str,
    pub name: &'static str,
    pub shape: HearthTerrainShape,
    pub palette: HearthPalette,
    pub center: [i32; 2],
    pub radius: i32,
    /// Realm block id used by the terrain hook when the realm set is present.
    pub realm_block_id: &'static str,
    pub mob_ids: &'static [&'static str],
    pub hooks: HearthBiomeHooks,
}

#[derive(Clone, Copy, Debug)]
pub struct SkyIslandDef {
    pub id: &'static str,
    pub name: &'static str,
    pub center: [i32; 2],
    /// Island radius. The island span is twice the radius.
    pub radius: i32,
    /// Height above the Ashen Ridge ground.
    pub height: i32,
    pub way_up_pos: [i32; 2],
    pub forge_ruin: &'static str,
    pub forge_pos: [i32; 2],
    pub ores: &'static [&'static str],
    pub fire_mobs: &'static [&'static str],
    pub marker_pos: [i32; 2],
}

impl SkyIslandDef {
    pub fn span(self) -> i32 { self.radius * 2 }

    pub fn reachable(self) -> bool {
        self.way_up_pos != [0, 0] && self.height > 0 && self.span() >= SKY_ISLAND_MIN_SPAN
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CaveBiomeDef {
    pub id: &'static str,
    pub name: &'static str,
    pub center: [i32; 2],
    pub entrance_pos: [i32; 2],
    pub radius: i32,
    /// Depth of the cavern floor below the surface.
    pub depth: i32,
    pub floor: [u8; 3],
    pub wall: [u8; 3],
    pub accent: [u8; 3],
    pub light: [u8; 3],
    pub glow: [u8; 3],
    pub block_ids: &'static [&'static str],
    pub light_blocks: &'static [&'static str],
    pub mob_ids: &'static [&'static str],
    pub ores: &'static [&'static str],
    pub loot: &'static [&'static str],
    pub marker_pos: [i32; 2],
}

impl CaveBiomeDef {
    pub fn reachable(self) -> bool {
        self.depth > 0
            && self.radius > 0
            && self.entrance_pos != [0, 0]
            && self.marker_pos != [0, 0]
            && self.entrance_pos != self.center
    }
}

const ITEMS_IRON: &str = "common.items.mineral.ore.iron";
const ITEMS_COPPER: &str = "common.items.mineral.ore.copper";
const ITEMS_TIN: &str = "common.items.mineral.ore.tin";
const ITEMS_COAL: &str = "common.items.mineral.ore.coal";
const ITEMS_RUBY: &str = "common.items.mineral.gem.ruby";
const ITEMS_TOPAZ: &str = "common.items.mineral.gem.topaz";
const ITEMS_AMETHYST: &str = "common.items.mineral.gem.amethyst";
const ITEMS_LEATHER: &str = "common.items.crafting_ing.leather.thick_leather";
const ITEMS_STONES: &str = "common.items.crafting_ing.stones";
const ITEMS_POTION: &str = "common.items.consumable.potion_minor";

/// The ten land biomes of Hearthwake Reach.
pub const LAND_BIOMES: [HearthBiomeDef; HEARTHWAKE_LAND_BIOME_COUNT] = [
    HearthBiomeDef {
        id: "hearth_meadows",
        name: "Hearth Meadows",
        shape: HearthTerrainShape::RollingMeadows,
        palette: HearthPalette {
            floor: [92, 142, 64],
            grass: [110, 164, 72],
            stone: [132, 136, 120],
            dark: [64, 92, 46],
            accent: [190, 176, 88],
            glow: [255, 206, 112],
            wood: [112, 82, 48],
            ruin: [126, 118, 104],
            water: [68, 128, 152],
            sky: [126, 186, 232],
            fog: [188, 214, 210],
            light: [255, 232, 184],
        },
        center: [104, 96],
        radius: 42,
        realm_block_id: "hw_soil_block_raw",
        mob_ids: &["hearthwake_wolf", "hearthwake_bristleback"],
        hooks: HearthBiomeHooks {
            ambience_3d: "hearthwake.hearth_meadows.ambience.3d",
            light_mood: "hearthwake.hearth_meadows.light.clear_morning",
            sky_mood: "hearthwake.hearth_meadows.sky.open_blue",
            music_cue: "hearthwake.hearth_meadows.music.hearth_song",
        },
    },
    HearthBiomeDef {
        id: "emberwood_forest",
        name: "Emberwood Forest",
        shape: HearthTerrainShape::AutumnWoodland,
        palette: HearthPalette {
            floor: [126, 82, 44],
            grass: [178, 112, 48],
            stone: [150, 128, 100],
            dark: [82, 50, 32],
            accent: [224, 146, 60],
            glow: [255, 170, 74],
            wood: [118, 66, 38],
            ruin: [132, 108, 88],
            water: [84, 124, 128],
            sky: [196, 160, 132],
            fog: [224, 190, 150],
            light: [255, 196, 128],
        },
        center: [64, 72],
        radius: 34,
        realm_block_id: "hw_oak_block_raw",
        mob_ids: &["hearthwake_bear", "hearthwake_stag_beetle"],
        hooks: HearthBiomeHooks {
            ambience_3d: "hearthwake.emberwood_forest.ambience.3d",
            light_mood: "hearthwake.emberwood_forest.light.amber_leaf",
            sky_mood: "hearthwake.emberwood_forest.sky.gold_haze",
            music_cue: "hearthwake.emberwood_forest.music.ember_wood",
        },
    },
    HearthBiomeDef {
        id: "oldgrowth_woods",
        name: "Oldgrowth Woods",
        shape: HearthTerrainShape::DeepForest,
        palette: HearthPalette {
            floor: [54, 88, 52],
            grass: [64, 108, 58],
            stone: [98, 112, 94],
            dark: [34, 58, 40],
            accent: [122, 154, 84],
            glow: [170, 232, 140],
            wood: [78, 58, 36],
            ruin: [88, 96, 82],
            water: [54, 100, 112],
            sky: [92, 144, 138],
            fog: [146, 178, 158],
            light: [214, 240, 196],
        },
        center: [148, 74],
        radius: 32,
        realm_block_id: "hw_driftwood_block_raw",
        mob_ids: &["hearthwake_werewolf", "hearthwake_maneater"],
        hooks: HearthBiomeHooks {
            ambience_3d: "hearthwake.oldgrowth_woods.ambience.3d",
            light_mood: "hearthwake.oldgrowth_woods.light.dappled_green",
            sky_mood: "hearthwake.oldgrowth_woods.sky.canopy_break",
            music_cue: "hearthwake.oldgrowth_woods.music.old_roots",
        },
    },
    HearthBiomeDef {
        id: "hearthfire_farmlands",
        name: "Hearthfire Farmlands",
        shape: HearthTerrainShape::TerracedFarmland,
        palette: HearthPalette {
            floor: [142, 124, 66],
            grass: [176, 160, 74],
            stone: [156, 144, 112],
            dark: [96, 80, 44],
            accent: [226, 196, 92],
            glow: [255, 222, 128],
            wood: [128, 92, 52],
            ruin: [148, 134, 108],
            water: [78, 136, 150],
            sky: [150, 194, 226],
            fog: [214, 212, 176],
            light: [255, 240, 196],
        },
        center: [56, 120],
        radius: 30,
        realm_block_id: "hw_thatch_block_raw",
        mob_ids: &["hearthwake_goblin_ruffian", "hearthwake_goblin_thug"],
        hooks: HearthBiomeHooks {
            ambience_3d: "hearthwake.hearthfire_farmlands.ambience.3d",
            light_mood: "hearthwake.hearthfire_farmlands.light.golden_field",
            sky_mood: "hearthwake.hearthfire_farmlands.sky.harvest_sun",
            music_cue: "hearthwake.hearthfire_farmlands.music.field_work",
        },
    },
    HearthBiomeDef {
        id: "riverbend",
        name: "Riverbend",
        shape: HearthTerrainShape::RiverValley,
        palette: HearthPalette {
            floor: [82, 124, 98],
            grass: [94, 148, 110],
            stone: [130, 142, 136],
            dark: [52, 82, 70],
            accent: [128, 174, 170],
            glow: [140, 224, 232],
            wood: [102, 82, 58],
            ruin: [116, 124, 118],
            water: [58, 142, 168],
            sky: [110, 178, 226],
            fog: [176, 212, 216],
            light: [208, 240, 244],
        },
        center: [104, 142],
        radius: 32,
        realm_block_id: "hw_sand_block_raw",
        mob_ids: &["hearthwake_tursus", "hearthwake_weevil"],
        hooks: HearthBiomeHooks {
            ambience_3d: "hearthwake.riverbend.ambience.3d",
            light_mood: "hearthwake.riverbend.light.river_glint",
            sky_mood: "hearthwake.riverbend.sky.wide_water",
            music_cue: "hearthwake.riverbend.music.bend_flow",
        },
    },
    HearthBiomeDef {
        id: "kiln_hills",
        name: "Kiln Hills",
        shape: HearthTerrainShape::ClayLimestoneHills,
        palette: HearthPalette {
            floor: [164, 112, 78],
            grass: [182, 132, 92],
            stone: [198, 190, 168],
            dark: [112, 72, 52],
            accent: [224, 154, 88],
            glow: [255, 176, 96],
            wood: [104, 70, 42],
            ruin: [188, 166, 142],
            water: [86, 122, 132],
            sky: [196, 172, 146],
            fog: [228, 204, 178],
            light: [255, 214, 168],
        },
        center: [152, 124],
        radius: 30,
        realm_block_id: "hw_brick_block_raw",
        mob_ids: &["hearthwake_hyena", "hearthwake_horn_beetle"],
        hooks: HearthBiomeHooks {
            ambience_3d: "hearthwake.kiln_hills.ambience.3d",
            light_mood: "hearthwake.kiln_hills.light.kiln_warmth",
            sky_mood: "hearthwake.kiln_hills.sky.chalk_dust",
            music_cue: "hearthwake.kiln_hills.music.kiln_beat",
        },
    },
    HearthBiomeDef {
        id: "ashen_ridge",
        name: "Ashen Ridge",
        shape: HearthTerrainShape::VolcanicRidge,
        palette: HearthPalette {
            floor: [64, 58, 56],
            grass: [78, 72, 66],
            stone: [96, 90, 88],
            dark: [38, 34, 34],
            accent: [148, 64, 44],
            glow: [255, 108, 42],
            wood: [58, 42, 34],
            ruin: [86, 80, 78],
            water: [60, 54, 60],
            sky: [112, 66, 58],
            fog: [142, 102, 92],
            light: [255, 148, 92],
        },
        center: [104, 48],
        radius: 34,
        realm_block_id: "hw_basalt_block_raw",
        mob_ids: &["hearthwake_cockatrice", "hearthwake_goblin_chucker"],
        hooks: HearthBiomeHooks {
            ambience_3d: "hearthwake.ashen_ridge.ambience.3d",
            light_mood: "hearthwake.ashen_ridge.light.ember_ash",
            sky_mood: "hearthwake.ashen_ridge.sky.ash_cloud",
            music_cue: "hearthwake.ashen_ridge.music.ridge_fire",
        },
    },
    HearthBiomeDef {
        id: "tideglass_coast",
        name: "Tideglass Coast",
        shape: HearthTerrainShape::SeaCliffs,
        palette: HearthPalette {
            floor: [196, 176, 132],
            grass: [150, 172, 112],
            stone: [142, 158, 166],
            dark: [102, 102, 98],
            accent: [96, 188, 194],
            glow: [128, 238, 232],
            wood: [140, 116, 86],
            ruin: [162, 166, 164],
            water: [42, 132, 164],
            sky: [96, 178, 228],
            fog: [196, 222, 226],
            light: [244, 246, 228],
        },
        center: [166, 100],
        radius: 26,
        realm_block_id: "hw_coast_stone_block_raw",
        mob_ids: &["hearthwake_batfox", "hearthwake_mugger"],
        hooks: HearthBiomeHooks {
            ambience_3d: "hearthwake.tideglass_coast.ambience.3d",
            light_mood: "hearthwake.tideglass_coast.light.glass_glare",
            sky_mood: "hearthwake.tideglass_coast.sky.salt_blue",
            music_cue: "hearthwake.tideglass_coast.music.tide_chime",
        },
    },
    HearthBiomeDef {
        id: "mistfen_marsh",
        name: "Mistfen Marsh",
        shape: HearthTerrainShape::Wetland,
        palette: HearthPalette {
            floor: [76, 92, 64],
            grass: [88, 110, 70],
            stone: [104, 110, 98],
            dark: [46, 58, 42],
            accent: [128, 138, 86],
            glow: [168, 224, 132],
            wood: [74, 66, 48],
            ruin: [94, 100, 90],
            water: [64, 98, 76],
            sky: [136, 158, 150],
            fog: [176, 194, 178],
            light: [194, 222, 182],
        },
        center: [42, 98],
        radius: 28,
        realm_block_id: "hw_rope_block_raw",
        mob_ids: &["hearthwake_grolgar", "hearthwake_saber"],
        hooks: HearthBiomeHooks {
            ambience_3d: "hearthwake.mistfen_marsh.ambience.3d",
            light_mood: "hearthwake.mistfen_marsh.light.marsh_gloom",
            sky_mood: "hearthwake.mistfen_marsh.sky.low_mist",
            music_cue: "hearthwake.mistfen_marsh.music.fen_drone",
        },
    },
    HearthBiomeDef {
        id: "wildwood_scrub",
        name: "Wildwood Scrub",
        shape: HearthTerrainShape::DryScrub,
        palette: HearthPalette {
            floor: [154, 134, 82],
            grass: [164, 148, 88],
            stone: [142, 126, 102],
            dark: [100, 82, 52],
            accent: [198, 164, 86],
            glow: [238, 204, 128],
            wood: [112, 86, 52],
            ruin: [138, 124, 104],
            water: [102, 122, 104],
            sky: [186, 184, 150],
            fog: [216, 206, 172],
            light: [250, 234, 190],
        },
        center: [140, 44],
        radius: 22,
        realm_block_id: "hw_clay_block_raw",
        mob_ids: &["hearthwake_tiger", "hearthwake_logger"],
        hooks: HearthBiomeHooks {
            ambience_3d: "hearthwake.wildwood_scrub.ambience.3d",
            light_mood: "hearthwake.wildwood_scrub.light.dry_heat",
            sky_mood: "hearthwake.wildwood_scrub.sky.hard_sun",
            music_cue: "hearthwake.wildwood_scrub.music.scrub_reed",
        },
    },
];

const FIRE_MOBS: [&str; 3] = [
    "hearthwake_cockatrice",
    "hearthwake_goblin_chucker",
    "hearthwake_stag_beetle",
];

/// Four floating sky islands above Ashen Ridge.
pub const SKY_ISLANDS: [SkyIslandDef; HEARTHWAKE_SKY_ISLAND_COUNT] = [
    SkyIslandDef {
        id: "emberforge_isle",
        name: "Emberforge Isle",
        center: [74, 40],
        radius: 92,
        height: 76,
        way_up_pos: [74, 128],
        forge_ruin: "Sunken Hearth Forge",
        forge_pos: [82, 42],
        ores: &[ITEMS_RUBY, ITEMS_TOPAZ, ITEMS_IRON],
        fire_mobs: &[FIRE_MOBS[0], FIRE_MOBS[1]],
        marker_pos: [74, 40],
    },
    SkyIslandDef {
        id: "cinder_crown",
        name: "Cinder Crown",
        center: [128, 34],
        radius: 80,
        height: 88,
        way_up_pos: [128, 108],
        forge_ruin: "Crown of Cinders Forge",
        forge_pos: [134, 36],
        ores: &[ITEMS_TOPAZ, ITEMS_AMETHYST, ITEMS_COPPER],
        fire_mobs: &[FIRE_MOBS[1], FIRE_MOBS[2]],
        marker_pos: [128, 34],
    },
    SkyIslandDef {
        id: "pyre_rock",
        name: "Pyre Rock",
        center: [152, 54],
        radius: 86,
        height: 70,
        way_up_pos: [152, 148],
        forge_ruin: "Pyre Anvil Ruin",
        forge_pos: [158, 54],
        ores: &[ITEMS_RUBY, ITEMS_COPPER, ITEMS_TIN],
        fire_mobs: &[FIRE_MOBS[2], FIRE_MOBS[0]],
        marker_pos: [152, 54],
    },
    SkyIslandDef {
        id: "ashfall_aerie",
        name: "Ashfall Aerie",
        center: [86, 66],
        radius: 82,
        height: 96,
        way_up_pos: [86, 152],
        forge_ruin: "Ashfall Bellows Ruin",
        forge_pos: [92, 68],
        ores: &[ITEMS_AMETHYST, ITEMS_COAL, ITEMS_TIN],
        fire_mobs: &[FIRE_MOBS[0], FIRE_MOBS[2]],
        marker_pos: [86, 66],
    },
];

/// Five cave biomes under Hearthwake Reach.
pub const CAVE_BIOMES: [CaveBiomeDef; HEARTHWAKE_CAVE_BIOME_COUNT] = [
    CaveBiomeDef {
        id: "root_hollows",
        name: "Root Hollows",
        center: [82, 88],
        entrance_pos: [94, 88],
        radius: 18,
        depth: 28,
        floor: [68, 54, 38],
        wall: [94, 76, 52],
        accent: [126, 104, 66],
        light: [180, 230, 150],
        glow: [150, 220, 122],
        block_ids: &["hw_oak_block_raw", "hw_soil_block_raw", "hw_rope_block_raw"],
        light_blocks: &["hw_oak_lantern_glowing"],
        mob_ids: &[
            "hearthwake_stag_beetle",
            "hearthwake_weevil",
            "hearthwake_batfox",
        ],
        ores: &[ITEMS_COAL, ITEMS_COPPER, ITEMS_LEATHER],
        loot: &[ITEMS_LEATHER, ITEMS_STONES, ITEMS_POTION],
        marker_pos: [94, 88],
    },
    CaveBiomeDef {
        id: "ember_caves",
        name: "Ember Caves",
        center: [112, 62],
        entrance_pos: [112, 72],
        radius: 18,
        depth: 32,
        floor: [58, 46, 44],
        wall: [86, 72, 68],
        accent: [152, 62, 42],
        light: [255, 130, 62],
        glow: [255, 108, 42],
        block_ids: &[
            "hw_basalt_block_raw",
            "hw_brick_block_raw",
            "hw_tin_block_raw",
        ],
        light_blocks: &["hw_basalt_lantern_glowing", "hw_copper_block_glowing"],
        mob_ids: &[
            "hearthwake_cockatrice",
            "hearthwake_goblin_chucker",
            "hearthwake_horn_beetle",
        ],
        ores: &[ITEMS_TOPAZ, ITEMS_COAL, ITEMS_IRON],
        loot: &[ITEMS_TOPAZ, ITEMS_COAL, ITEMS_POTION],
        marker_pos: [112, 72],
    },
    CaveBiomeDef {
        id: "underground_springs",
        name: "Underground Springs",
        center: [118, 124],
        entrance_pos: [118, 114],
        radius: 20,
        depth: 26,
        floor: [62, 100, 104],
        wall: [88, 126, 130],
        accent: [128, 178, 176],
        light: [152, 232, 236],
        glow: [128, 224, 232],
        block_ids: &[
            "hw_coast_stone_block_raw",
            "hw_sand_block_raw",
            "hw_sea_glass_block_raw",
        ],
        light_blocks: &["hw_sea_glass_lantern_glowing"],
        mob_ids: &["hearthwake_tursus", "hearthwake_wolf", "hearthwake_batfox"],
        ores: &[ITEMS_COPPER, ITEMS_IRON, ITEMS_AMETHYST],
        loot: &[ITEMS_POTION, ITEMS_AMETHYST, ITEMS_LEATHER],
        marker_pos: [118, 114],
    },
    CaveBiomeDef {
        id: "deep_ore_vein_cave",
        name: "Deep Ore Vein Cave",
        center: [144, 92],
        entrance_pos: [136, 92],
        radius: 18,
        depth: 40,
        floor: [62, 60, 68],
        wall: [88, 86, 96],
        accent: [156, 128, 82],
        light: [224, 190, 120],
        glow: [255, 198, 104],
        block_ids: &[
            "hw_basalt_block_raw",
            "hw_dock_iron_block_raw",
            "hw_clay_block_raw",
        ],
        light_blocks: &["hw_copper_lantern_glowing", "hw_dock_iron_block_glowing"],
        mob_ids: &[
            "hearthwake_bear",
            "hearthwake_goblin_thug",
            "hearthwake_grolgar",
        ],
        ores: &[ITEMS_RUBY, ITEMS_AMETHYST, ITEMS_TIN],
        loot: &[ITEMS_RUBY, ITEMS_AMETHYST, ITEMS_STONES],
        marker_pos: [136, 92],
    },
    CaveBiomeDef {
        id: "glassroot_grotto",
        name: "Glassroot Grotto",
        center: [66, 112],
        entrance_pos: [76, 112],
        radius: 16,
        depth: 34,
        floor: [68, 86, 92],
        wall: [94, 118, 124],
        accent: [146, 188, 180],
        light: [180, 244, 232],
        glow: [142, 236, 218],
        block_ids: &[
            "hw_sea_glass_block_raw",
            "hw_clay_block_raw",
            "hw_rope_block_raw",
        ],
        light_blocks: &["hw_sea_glass_lantern_glowing"],
        mob_ids: &[
            "hearthwake_goblin_ruffian",
            "hearthwake_horn_beetle",
            "hearthwake_wolf",
        ],
        ores: &[ITEMS_TIN, ITEMS_IRON, ITEMS_COPPER],
        loot: &[ITEMS_TIN, ITEMS_COPPER, ITEMS_STONES],
        marker_pos: [76, 112],
    },
];

/// Realm definition for Hearthwake Reach from the shared realm table.
pub fn realm() -> &'static RealmDef {
    REALMS
        .iter()
        .find(|realm| realm.id == HEARTHWAKE_REALM_ID)
        .expect("Hearthwake Reach is in REALMS")
}

pub fn land_biome(id: &str) -> Option<&'static HearthBiomeDef> {
    LAND_BIOMES.iter().find(|biome| biome.id == id)
}

pub fn sky_island(id: &str) -> Option<&'static SkyIslandDef> {
    SKY_ISLANDS.iter().find(|island| island.id == id)
}

pub fn cave_biome(id: &str) -> Option<&'static CaveBiomeDef> {
    CAVE_BIOMES.iter().find(|cave| cave.id == id)
}

/// The realm mob spawn set for one land biome, sourced from the realm table.
pub fn biome_mob_set(biome: &HearthBiomeDef) -> &'static [&'static str] {
    let realm = realm();
    if biome
        .mob_ids
        .iter()
        .all(|id| realm.mobs.iter().any(|mob| mob.id == *id))
    {
        biome.mob_ids
    } else {
        &[]
    }
}

pub fn realm_mob_ids() -> impl Iterator<Item = &'static str> {
    realm().mobs.iter().map(|mob| mob.id)
}

/// The 3D ambience, light, sky and music hooks for one biome.
pub fn biome_hooks(biome: &HearthBiomeDef) -> HearthBiomeHooks { biome.hooks }

/// Clean terrain block-set hook. It starts from the realm's delve block set,
/// then applies the biome palette, then uses the realm block content when the
/// block id resolves in the realm content module.
pub fn hearthwake_block_set(biome: &HearthBiomeDef) -> DelveBlockSet {
    let realm_fallback = DELVES
        .iter()
        .find(|delve| delve.realm == REALM_HEARTHWAKE)
        .map(delve_block_set);
    let mut set = realm_fallback.unwrap_or(DelveBlockSet {
        floor: biome.palette.floor,
        stone: biome.palette.stone,
        dark: biome.palette.dark,
        accent: biome.palette.accent,
        wood: biome.palette.wood,
        glow: biome.palette.glow,
        ruin: biome.palette.ruin,
    });
    set.floor = biome.palette.floor;
    set.stone = biome.palette.stone;
    set.dark = biome.palette.dark;
    set.accent = biome.palette.accent;
    set.wood = biome.palette.wood;
    set.glow = biome.palette.glow;
    set.ruin = biome.palette.ruin;
    if let Some(def) = realm_hearthwake::block_by_id(biome.realm_block_id) {
        set.floor = [def.color.0, def.color.1, def.color.2];
    }
    set
}

/// Terrain block for a realm block definition, read through the realm content
/// module so it works before the shared realm block module lands.
pub fn realm_block_from_def(def: &realm_hearthwake::RealmBlockDef) -> Block {
    let kind = if def.glows {
        BlockKind::GlowingRealmBlock
    } else {
        BlockKind::RealmBlock
    };
    Block::new(kind, vek::Rgb::new(def.color.0, def.color.1, def.color.2))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HearthTerrainLayer {
    Top,
    Under,
    Stone,
    Accent,
    Glow,
    Wood,
    Ruin,
}

/// A named Hearthwake block by its realm block id. Falls back to the realm's
/// soil block so realm generation never places an overworld block.
pub fn hearthwake_named_block(id: &str) -> Block {
    if let Some(def) = crate::realm_buildings::building_block_by_id("hearthwake_reach", id) {
        return crate::realm_buildings::block_from_def(def);
    }
    let def = realm_hearthwake::block_by_id(id)
        .or_else(|| realm_hearthwake::block_by_id("hw_soil_block_raw"))
        .expect("Hearthwake realm block content");
    realm_block_from_def(def)
}

/// Resolve a block that belongs to the same material family as the biome's
/// terrain block.
pub fn hearthwake_biome_parts_block(
    biome: &HearthBiomeDef,
    shape: &str,
    finish: &str,
) -> Block {
    let material = biome
        .realm_block_id
        .strip_prefix("hw_")
        .and_then(|rest| rest.split('_').next())
        .unwrap_or("soil");
    let id = format!("hw_{material}_{shape}_{finish}");
    hearthwake_named_block(&id)
}

fn shape_hash_u32(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^= value >> 16;
    value
}

fn shape_id_seed(id: &str) -> u32 {
    id.bytes().fold(2_166_136_261u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    })
}

/// Added terrain height and water flag for one land biome column. World
/// generation and the realm portal exit share this exact calculation.
pub fn hearthwake_shape_height(biome: &HearthBiomeDef, wpos: Vec2<i32>) -> (i32, bool) {
    let center = Vec2::new(biome.center[0], biome.center[1]);
    let shape = biome.shape;
    let max_h = shape.height();
    if max_h <= 0 {
        return (0, false);
    }
    let dist = (wpos - center).map(|e| e as f32).magnitude();
    let hash = shape_hash_u32(
        (wpos.x as u32).wrapping_mul(73_856_093)
            ^ (wpos.y as u32).wrapping_mul(19_349_663)
            ^ shape_id_seed(biome.id),
    );
    let noise = ((hash & 0xffff) as f32 / 65_535.0) * 2.0 - 1.0;
    let fine = (((hash >> 16) & 0xff) as f32 / 255.0) * 2.0 - 1.0;
    let raw = ((noise * 0.65 + fine * 0.35) * 0.5 + 0.5).clamp(0.0, 1.0);
    let mut h = (raw * max_h as f32 * (0.45 + shape.roughness() * 0.55)).round() as i32;
    let mut water = false;
    match shape {
        HearthTerrainShape::RiverValley => {
            let bend = ((dist / 18.0) * 2.2).sin() * 6.0;
            let across = ((wpos.y - center.y) as f32 - bend).abs();
            if across < 5.0 {
                h = -1;
                water = true;
            } else {
                h = h.min(2);
            }
        }
        HearthTerrainShape::VolcanicRidge => {
            let cone = (1.0 - dist / biome.radius.max(1) as f32).max(0.0);
            h += (cone * 12.0).round() as i32;
        }
        HearthTerrainShape::SeaCliffs => {
            if dist > biome.radius as f32 * 0.62 {
                h += 5;
            }
        }
        HearthTerrainShape::TerracedFarmland => {
            h = (h / 2) * 2;
        }
        HearthTerrainShape::Wetland => {
            if raw < 0.32 {
                h = -1;
                water = true;
            }
        }
        _ => {},
    }
    (h, water)
}

/// Nearest land biome to a world position, used to resolve Hearthwake ground.
pub fn hearthwake_nearest_land_biome(wpos: Vec2<i32>) -> &'static HearthBiomeDef {
    LAND_BIOMES
        .iter()
        .min_by_key(|biome| {
            let center = Vec2::new(biome.center[0], biome.center[1]);
            (wpos - center).magnitude_squared() - biome.radius * biome.radius
        })
        .expect("Hearthwake land biomes")
}

/// Height offset of the Hearthwake land surface above the base terrain.
pub fn hearthwake_surface_offset(wpos: Vec2<i32>) -> i32 {
    let biome = hearthwake_nearest_land_biome(wpos);
    let (h, water) = hearthwake_shape_height(biome, wpos);
    if water { 0 } else { h }
}

/// Terrain block for a biome. Every layer resolves to a block id in the
/// Hearthwake realm block set.
pub fn hearthwake_terrain_block(biome: &HearthBiomeDef, layer: HearthTerrainLayer) -> Block {
    match layer {
        HearthTerrainLayer::Top => {
            hearthwake_named_block(biome.realm_block_id)
        },
        HearthTerrainLayer::Under => hearthwake_biome_parts_block(biome, "block", "carved"),
        HearthTerrainLayer::Stone => hearthwake_biome_parts_block(biome, "block", "weathered"),
        HearthTerrainLayer::Accent => hearthwake_biome_parts_block(biome, "tile", "carved"),
        HearthTerrainLayer::Glow => hearthwake_biome_parts_block(biome, "lantern", "glowing"),
        HearthTerrainLayer::Wood => hearthwake_biome_parts_block(biome, "beam", "raw"),
        HearthTerrainLayer::Ruin => hearthwake_biome_parts_block(biome, "block", "smooth"),
    }
}

pub fn biome_ambience_hook(biome: &HearthBiomeDef) -> &'static str { biome.hooks.ambience_3d }
pub fn biome_light_mood(biome: &HearthBiomeDef) -> &'static str { biome.hooks.light_mood }
pub fn biome_sky_mood(biome: &HearthBiomeDef) -> &'static str { biome.hooks.sky_mood }
pub fn biome_music_cue(biome: &HearthBiomeDef) -> &'static str { biome.hooks.music_cue }

/// Map markers for the sky islands and the cave biomes. The ten land biomes
/// also get plain region markers with their names.
pub fn hearthwake_map_markers() -> Vec<Marker> {
    let mut markers = Vec::new();
    for biome in LAND_BIOMES {
        markers.push(
            Marker::at(Vec2::new(biome.center[0] as f32, biome.center[1] as f32))
                .with_kind(MarkerKind::Unknown)
                .with_label(Content::Plain(format!("Hearthwake: {}", biome.name)))
                .with_desc(Content::Plain(format!(
                    "{}: {} biome.",
                    biome.name,
                    biome.shape.id().replace('_', " ")
                )))
                .with_quest_flag(true),
        );
    }
    for island in SKY_ISLANDS {
        markers.push(
            Marker::at(Vec2::new(
                island.marker_pos[0] as f32,
                island.marker_pos[1] as f32,
            ))
            .with_kind(MarkerKind::Cave)
            .with_label(Content::Plain(format!("Sky island: {}", island.name)))
            .with_desc(Content::Plain(format!(
                "{} above Ashen Ridge. {} at the forge ruin.",
                island.name, island.forge_ruin
            )))
            .with_quest_flag(true),
        );
    }
    for cave in CAVE_BIOMES {
        markers.push(
            Marker::at(Vec2::new(
                cave.marker_pos[0] as f32,
                cave.marker_pos[1] as f32,
            ))
            .with_kind(MarkerKind::Cave)
            .with_label(Content::Plain(format!("Cave: {}", cave.name)))
            .with_desc(Content::Plain(format!(
                "{}: a cave biome under Hearthwake Reach.",
                cave.name
            )))
            .with_quest_flag(true),
        );
    }
    for place in HEARTHWAKE_PLACES {
        markers.push(
            Marker::at(Vec2::new(place.center[0] as f32, place.center[1] as f32))
                .with_kind(match place.kind {
                    HearthPlaceKind::Capital => MarkerKind::Castle,
                    HearthPlaceKind::Village | HearthPlaceKind::Town => MarkerKind::Town,
                })
                .with_label(Content::Plain(place.name.to_owned()))
                .with_desc(Content::Plain(format!(
                    "{} {} built with Hearthwake materials and Hearthwake folk.",
                    place.kind.label(),
                    place.name
                )))
                .with_quest_flag(true),
        );
    }
    markers
}

/// Map position for a story chapter: the giver settlement for talk chapters,
/// or the named boss arena for hunt chapters.
pub fn hearthwake_chapter_target(chapter: &ChapterDef) -> Vec2<f32> {
    let boss_id = match chapter.task {
        StoryTask::Talk => None,
        StoryTask::SlayBoss(boss_id) => Some(boss_id),
        StoryTask::SlayBossWithItem { boss_id, .. } => Some(boss_id),
    };
    if let Some(boss_id) = boss_id {
        let boss = BOSSES
            .iter()
            .find(|boss| boss.id == boss_id)
            .or_else(|| hearthwake_delve_boss(boss_id));
        if let Some(boss) = boss {
            return Vec2::new(boss.arena_pos[0] as f32, boss.arena_pos[1] as f32);
        }
    }
    let suffix = chapter.giver_place.id();
    let place = HEARTHWAKE_PLACES
        .iter()
        .find(|place| place.kind.id() == suffix)
        .expect("every story place is a Hearthwake settlement");
    Vec2::new(place.center[0] as f32, place.center[1] as f32)
}

fn chapter_marker_kind(chapter: &ChapterDef) -> MarkerKind {
    match chapter.task {
        StoryTask::Talk => match chapter.giver_place {
            crate::hearthwake_story::StoryPlace::Capital => MarkerKind::Castle,
            _ => MarkerKind::Town,
        },
        StoryTask::SlayBossWithItem { .. } => MarkerKind::BossStory,
        StoryTask::SlayBoss(_) => MarkerKind::BossMini,
    }
}

/// Map marker for one story chapter. When `current_chapter` matches, the
/// marker says "Go here next" and carries the quest flag.
pub fn hearthwake_chapter_marker(
    chapter: &ChapterDef,
    current_chapter: Option<u8>,
) -> Marker {
    let is_current = current_chapter == Some(chapter.number);
    let label = if is_current {
        format!("Go here next: Chapter {} - {}", chapter.number, chapter.title)
    } else {
        format!("Chapter {}: {}", chapter.number, chapter.title)
    };
    let desc = format!(
        "{} Next: {}",
        chapter.objective, chapter.next_step
    );
    Marker::at(hearthwake_chapter_target(chapter))
        .with_id(("hearthwake_chapter", chapter.id))
        .with_kind(chapter_marker_kind(chapter))
        .with_label(Content::Plain(label))
        .with_desc(Content::Plain(desc))
        .with_quest_flag(is_current)
}

/// All twelve chapter markers for a story stage. Only the current chapter has
/// the quest flag; after chapter 12 none are flagged.
pub fn hearthwake_chapter_markers(stage: StoryStage) -> Vec<Marker> {
    let current = match stage {
        StoryStage::NotStarted => Some(1),
        StoryStage::Completed => None,
        other => other.chapter().map(|chapter| chapter.number),
    };
    CHAPTERS
        .iter()
        .map(|chapter| hearthwake_chapter_marker(chapter, current))
        .collect()
}

/// Every Hearthwake map marker the world map needs: delve entrances, the
/// settlements including the capital, and the Hearthwake realm portal.
pub fn hearthwake_required_map_markers() -> Vec<Marker> {
    let mut markers = hearthwake_map_markers();
    markers.extend(
        crate::delves::DELVES
            .iter()
            .filter(|delve| delve.realm == crate::bosses::REALM_HEARTHWAKE)
            .map(|delve| crate::delves::delve_marker(delve, false)),
    );
    if let Some(portal) = crate::bosses::REALM_PORTALS
        .iter()
        .find(|portal| portal.realm == crate::bosses::REALM_HEARTHWAKE)
    {
        markers.push(
            Marker::at(Vec2::new(portal.frame_pos[0] as f32, portal.frame_pos[1] as f32))
                .with_kind(MarkerKind::Unknown)
                .with_label(Content::Plain(format!("Realm portal: {}", portal.name)))
                .with_desc(Content::Plain(format!(
                    "The {} portal in Hearthwake Reach. It opens {}. You can build a gate at any chosen frame spot.",
                    portal.name, portal.opens_realm
                )))
                .with_quest_flag(true),
        );
    }
    // Named Hearthwake boss lairs so the realm map shows the Ashen Warden,
    // the tier 50 Forge-Heart lair and the wilds Kiln-Wraith hollow.
    for boss in crate::bosses::BOSSES
        .iter()
        .filter(|boss| boss.realm == crate::bosses::REALM_HEARTHWAKE)
    {
        markers.push(
            Marker::at(Vec2::new(boss.arena_pos[0] as f32, boss.arena_pos[1] as f32))
                .with_kind(match boss.kind {
                    crate::bosses::BossKind::StoryBoss => MarkerKind::BossStory,
                    crate::bosses::BossKind::WorldBoss => MarkerKind::BossWorld,
                    crate::bosses::BossKind::MiniBoss => MarkerKind::BossMini,
                })
                .with_label(Content::Plain(format!("{} ({})", boss.name, boss.arena_place)))
                .with_desc(Content::Plain(boss.description.to_owned()))
                .with_quest_flag(true),
        );
    }
    markers
}

/// Hearthwake's own map layer. It carries the capital, settlements, delves,
/// portal, biome and sky/cave markers, named places and boss lairs so the map
/// screen is useful inside the realm without overworld markers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HearthwakeMapLayer;

impl HearthwakeMapLayer {
    pub const fn new() -> Self { Self }

    /// All base markers in the Hearthwake map layer.
    pub fn markers(&self) -> Vec<Marker> { hearthwake_required_map_markers() }

    /// The twelve story chapter markers for the given stage.
    pub fn chapter_markers(&self, stage: StoryStage) -> Vec<Marker> {
        hearthwake_chapter_markers(stage)
    }

    /// Base markers plus all twelve chapter markers for a story stage, with
    /// the next chapter flagged and labelled for the player.
    pub fn markers_for_stage(&self, stage: StoryStage) -> Vec<Marker> {
        let mut markers = self.markers();
        markers.extend(hearthwake_chapter_markers(stage));
        markers
    }

    pub fn marker_count(&self) -> usize { self.markers().len() }

    /// True when the marker belongs to the Hearthwake realm footprint.
    pub fn contains(&self, wpos: Vec2<f32>) -> bool {
        hearthwake_contains(wpos.map(|e| e.floor() as i32))
    }
}

pub fn hearthwake_map_layer() -> HearthwakeMapLayer { HearthwakeMapLayer }

/// Portal frame built by a player at a fixed spot the player chooses.
///
/// This is only the hook; the crafting path comes later. World generation must
/// never pick a random spot for a realm gate. The caller passes the exact
/// chosen frame position.
#[derive(Clone, Copy, Debug)]
pub struct BuiltPortalFrameSite {
    pub portal: &'static RealmPortalDef,
    pub frame_pos: [i32; 2],
}

impl BuiltPortalFrameSite {
    pub fn portal_id(&self) -> &'static str { self.portal.id }

    pub fn realm(&self) -> &'static str { self.portal.realm }

    pub fn opens_realm(&self) -> &'static str { self.portal.opens_realm }
}

/// Resolve a player built frame hook for a portal and a fixed chosen spot.
/// The spot must be explicit and non-zero; no random position is accepted.
pub fn built_portal_frame_hook(
    portal_id: &str,
    chosen_frame_pos: [i32; 2],
) -> Option<BuiltPortalFrameSite> {
    if chosen_frame_pos == [0, 0] {
        return None;
    }
    let portal = REALM_PORTALS.iter().find(|portal| portal.id == portal_id)?;
    Some(BuiltPortalFrameSite {
        portal,
        frame_pos: chosen_frame_pos,
    })
}

/// True if world generation may spawn realm portals at random points.
/// Always false: realm gates only open at a player built frame.
pub const fn random_portal_spawn_allowed() -> bool { false }

/// Empty list kept as a stable hook for any caller that asks which portal
/// spawn points are random. There are none.
pub fn random_portal_spawn_points() -> &'static [[i32; 2]] { &[] }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::realm_content::HEARTHWAKE_MOBS;
    use std::collections::HashSet;

    #[test]
    fn ten_land_biomes_exist_with_own_palette_shape_and_hooks() {
        assert_eq!(LAND_BIOMES.len(), HEARTHWAKE_LAND_BIOME_COUNT);
        let expected = [
            "Hearth Meadows",
            "Emberwood Forest",
            "Oldgrowth Woods",
            "Hearthfire Farmlands",
            "Riverbend",
            "Kiln Hills",
            "Ashen Ridge",
            "Tideglass Coast",
            "Mistfen Marsh",
            "Wildwood Scrub",
        ];
        let mut ids = HashSet::new();
        let mut shapes = HashSet::new();
        let mut palettes = HashSet::new();
        let mut hooks = HashSet::new();
        for biome in LAND_BIOMES {
            assert!(ids.insert(biome.id), "duplicate biome id {}", biome.id);
            assert!(
                expected.contains(&biome.name),
                "unexpected biome {}",
                biome.name
            );
            assert!(biome.radius > 0);
            assert!(
                shapes.insert(biome.shape.id()),
                "duplicate shape {}",
                biome.shape.id()
            );
            assert!(
                palettes.insert(biome.palette.floor),
                "duplicate biome floor palette for {}",
                biome.id
            );
            let hook_set = (
                biome.hooks.ambience_3d,
                biome.hooks.light_mood,
                biome.hooks.sky_mood,
                biome.hooks.music_cue,
            );
            assert!(
                hooks.insert(hook_set),
                "duplicate biome hooks for {}",
                biome.id
            );
            assert!(!biome_ambience_hook(&biome).is_empty());
            assert!(!biome_light_mood(&biome).is_empty());
            assert!(!biome_sky_mood(&biome).is_empty());
            assert!(!biome_music_cue(&biome).is_empty());
            assert!(
                realm_hearthwake::block_by_id(biome.realm_block_id).is_some(),
                "{} realm block hint {} is missing",
                biome.id,
                biome.realm_block_id
            );
            let _ = hearthwake_terrain_block(&biome, HearthTerrainLayer::Top);
        }
        for name in expected {
            assert!(
                LAND_BIOMES.iter().any(|biome| biome.name == name),
                "missing {name}"
            );
        }
    }

    #[test]
    fn land_biome_mob_sets_come_from_the_realm_table() {
        let realm_mobs: HashSet<&str> = realm().mobs.iter().map(|mob| mob.id).collect();
        let all_table: HashSet<&str> = HEARTHWAKE_MOBS.iter().map(|mob| mob.id).collect();
        assert_eq!(realm_mobs, all_table);
        let mut seen = HashSet::new();
        for biome in LAND_BIOMES {
            assert!(!biome.mob_ids.is_empty(), "{} has no mob set", biome.id);
            for id in biome_mob_set(&biome) {
                assert!(
                    realm_mobs.contains(id),
                    "{} mob {} is not in the realm table",
                    biome.id,
                    id
                );
                assert!(seen.insert(*id), "mob {id} is used by more than one biome");
            }
        }
        assert_eq!(
            seen.len(),
            realm_mobs.len(),
            "every realm mob must have a biome"
        );
    }

    #[test]
    fn four_sky_islands_above_ashen_ridge_are_large_and_reachable() {
        assert_eq!(SKY_ISLANDS.len(), HEARTHWAKE_SKY_ISLAND_COUNT);
        let ridge = land_biome("ashen_ridge").expect("Ashen Ridge biome");
        let ridge_center = Vec2::new(ridge.center[0], ridge.center[1]);
        let realm_mobs: HashSet<&str> = realm_mob_ids().collect();
        let mut ids = HashSet::new();
        for island in SKY_ISLANDS {
            assert!(ids.insert(island.id), "duplicate sky island {}", island.id);
            assert!(
                island.span() >= SKY_ISLAND_MIN_SPAN,
                "{} span {} is under {} blocks",
                island.id,
                island.span(),
                SKY_ISLAND_MIN_SPAN
            );
            assert!(island.radius >= SKY_ISLAND_MIN_SPAN / 2);
            assert!(island.height > 0);
            assert!(island.reachable(), "{} is not reachable", island.id);
            assert!(island.way_up_pos != [0, 0]);
            assert_ne!(island.way_up_pos, island.center);
            let center = Vec2::new(island.center[0], island.center[1]);
            let ridge_dist = (center - ridge_center).map(|e| e as f32).magnitude();
            assert!(
                ridge_dist <= ridge.radius as f32 + 32.0,
                "{} is not above Ashen Ridge (distance {ridge_dist})",
                island.id
            );
            let forge = Vec2::new(island.forge_pos[0], island.forge_pos[1]);
            assert!((forge - center).map(|e| e as f32).magnitude() <= island.radius as f32);
            assert!(!island.forge_ruin.is_empty());
            assert!(!island.ores.is_empty());
            for item in island.ores {
                assert!(item.starts_with("common.items."), "bad ore item {item}");
            }
            assert!(!island.fire_mobs.is_empty());
            for mob in island.fire_mobs {
                assert!(
                    realm_mobs.contains(mob),
                    "{} fire mob {} is not in realm",
                    island.id,
                    mob
                );
            }
            assert_eq!(island.marker_pos, island.center);
        }
    }

    #[test]
    fn five_cave_biomes_exist_reachable_with_own_blocks_lights_mobs_ores_loot() {
        assert_eq!(CAVE_BIOMES.len(), HEARTHWAKE_CAVE_BIOME_COUNT);
        let expected = [
            "Root Hollows",
            "Ember Caves",
            "Underground Springs",
            "Deep Ore Vein Cave",
            "Glassroot Grotto",
        ];
        let realm_mobs: HashSet<&str> = realm_mob_ids().collect();
        let mut ids = HashSet::new();
        let mut floors = HashSet::new();
        for cave in CAVE_BIOMES {
            assert!(ids.insert(cave.id), "duplicate cave id {}", cave.id);
            assert!(
                expected.contains(&cave.name),
                "unexpected cave name {}",
                cave.name
            );
            assert!(cave.reachable(), "{} is not reachable", cave.id);
            assert!(cave.depth > 0 && cave.radius > 0);
            assert!(
                floors.insert(cave.floor),
                "duplicate cave floor {}",
                cave.id
            );
            for block in cave.block_ids.iter().chain(cave.light_blocks) {
                assert!(
                    realm_hearthwake::block_by_id(block).is_some(),
                    "{} block {} is missing from realm content",
                    cave.id,
                    block
                );
            }
            assert!(!cave.block_ids.is_empty());
            assert!(!cave.light_blocks.is_empty());
            assert!(!cave.mob_ids.is_empty());
            for mob in cave.mob_ids {
                assert!(
                    realm_mobs.contains(mob),
                    "{} mob {} is not in realm",
                    cave.id,
                    mob
                );
            }
            assert!(!cave.ores.is_empty());
            assert!(!cave.loot.is_empty());
            for item in cave.ores.iter().chain(cave.loot) {
                assert!(item.starts_with("common.items."), "bad cave item {item}");
            }
            assert_ne!(cave.marker_pos, [0, 0]);
        }
        for name in expected {
            assert!(
                CAVE_BIOMES.iter().any(|cave| cave.name == name),
                "missing {name}"
            );
        }
    }

    #[test]
    fn hearthwake_map_marks_every_delve_capital_and_realm_portal() {
        let markers = hearthwake_required_map_markers();
        let delve_markers: Vec<_> = markers
            .iter()
            .filter(|marker| marker.kind == MarkerKind::Delve)
            .collect();
        assert_eq!(delve_markers.len(), 10, "one delve marker per Hearthwake biome");
        for def in crate::delves::DELVES
            .iter()
            .filter(|def| def.realm == crate::bosses::REALM_HEARTHWAKE)
        {
            assert!(
                delve_markers.iter().any(|marker| {
                    marker.wpos == Vec2::new(def.marker_pos[0] as f32, def.marker_pos[1] as f32)
                }),
                "missing delve marker for {}",
                def.id
            );
        }
        let capital = markers
            .iter()
            .find(|marker| {
                matches!(&marker.label, Some(Content::Plain(text)) if text == "Hearthwake Capital")
            })
            .expect("capital marker");
        assert_eq!(capital.kind, MarkerKind::Castle);
        let portal = markers
            .iter()
            .find(|marker| {
                matches!(&marker.label, Some(Content::Plain(text)) if text == "Realm portal: Ashen Gate")
            })
            .expect("realm portal marker");
        assert_eq!(portal.wpos, Vec2::new(208.0, 48.0));
        assert!(portal.desc.is_some());
    }

    #[test]
    fn sky_islands_and_caves_are_marked_on_the_map() {
        let markers = hearthwake_map_markers();
        for island in SKY_ISLANDS {
            assert!(markers.iter().any(|marker| {
                marker.wpos == Vec2::new(island.marker_pos[0] as f32, island.marker_pos[1] as f32)
            }));
        }
        for cave in CAVE_BIOMES {
            assert!(markers.iter().any(|marker| {
                marker.wpos == Vec2::new(cave.marker_pos[0] as f32, cave.marker_pos[1] as f32)
            }));
        }
        assert!(markers.len() >= LAND_BIOMES.len() + SKY_ISLANDS.len() + CAVE_BIOMES.len());
    }

    #[test]
    fn hearthwake_map_layer_has_capital_delves_portal_places_and_boss_lairs() {
        let layer = hearthwake_map_layer();
        let markers = layer.markers();
        assert!(layer.marker_count() >= 30);
        assert!(markers.iter().any(|m| m.kind == MarkerKind::Castle));
        assert_eq!(
            markers.iter().filter(|m| m.kind == MarkerKind::Delve).count(),
            10
        );
        assert!(markers.iter().any(|m| {
            matches!(&m.label, Some(Content::Plain(text)) if text.contains("Ashen Gate"))
        }));
        for place in HEARTHWAKE_PLACES {
            assert!(markers.iter().any(|m| {
                m.wpos == Vec2::new(place.center[0] as f32, place.center[1] as f32)
            }));
        }
        for boss_name in ["Ashen Warden", "Kiln-Wraith of the Wilds", "Forge-Heart Warden"] {
            assert!(markers.iter().any(|m| {
                matches!(&m.label, Some(Content::Plain(text)) if text.contains(boss_name))
            }), "missing map lair for {boss_name}");
        }
        assert!(layer.contains(Vec2::new(115.0, 172.0)));
    }

    #[test]
    fn no_random_portal_spawns_and_built_frame_hook_uses_chosen_spot() {
        assert!(!random_portal_spawn_allowed());
        assert!(random_portal_spawn_points().is_empty());
        for portal in REALM_PORTALS {
            assert_ne!(
                portal.frame_pos,
                [0, 0],
                "{} has no fixed frame spot",
                portal.id
            );
        }
        let mut frame_positions = HashSet::new();
        for portal in REALM_PORTALS {
            assert!(
                frame_positions.insert(portal.frame_pos),
                "portal {} shares a fixed frame spot",
                portal.id
            );
        }
        let chosen = [120, 132];
        let site = built_portal_frame_hook("ashen_gate", chosen).expect("built frame hook");
        assert_eq!(site.portal_id(), "ashen_gate");
        assert_eq!(site.frame_pos, chosen);
        assert_ne!(site.frame_pos, REALM_PORTALS[0].frame_pos);
        assert!(built_portal_frame_hook("ashen_gate", [0, 0]).is_none());
        assert!(built_portal_frame_hook("missing_portal", chosen).is_none());
    }

    #[test]
    fn block_set_hook_falls_back_cleanly_and_matches_realm_content() {
        let set = hearthwake_block_set(&LAND_BIOMES[0]);
        let block = hearthwake_terrain_block(&LAND_BIOMES[0], HearthTerrainLayer::Top);
        assert!(block.is_filled());
        assert_ne!(set.floor, [0, 0, 0]);
        let fallback = DELVES
            .iter()
            .find(|delve| delve.realm == REALM_HEARTHWAKE)
            .map(delve_block_set)
            .expect("Hearthwake delve");
        assert_eq!(fallback.glow, realm().palette.glow);
    }

    #[test]
    fn hearthwake_map_layer_has_every_named_place_and_twelve_chapter_markers() {
        let layer = hearthwake_map_layer();
        let markers = layer.markers();
        let content_text = |content: &Content| -> Option<String> {
            match content {
                Content::Plain(text) => Some(text.clone()),
                Content::WithFallback(_, plain) => match &**plain {
                    Content::Plain(text) => Some(text.clone()),
                    _ => None,
                },
                _ => None,
            }
        };
        let labels: Vec<String> = markers
            .iter()
            .filter_map(|marker| marker.label.as_ref().and_then(content_text))
            .collect();
        for biome in LAND_BIOMES {
            assert!(labels.iter().any(|label| label.contains(biome.name)), "missing biome {}", biome.name);
        }
        for island in SKY_ISLANDS {
            assert!(labels.iter().any(|label| label.contains(island.name)), "missing sky island {}", island.name);
        }
        for cave in CAVE_BIOMES {
            assert!(labels.iter().any(|label| label.contains(cave.name)), "missing cave {}", cave.name);
        }
        for place in HEARTHWAKE_PLACES {
            assert!(labels.iter().any(|label| label == place.name), "missing place {}", place.name);
        }
        for delve in DELVES.iter().filter(|delve| delve.realm == REALM_HEARTHWAKE) {
            assert!(labels.iter().any(|label| label == delve.name), "missing delve {}", delve.name);
        }
        for portal in REALM_PORTALS.iter().filter(|portal| portal.realm == REALM_HEARTHWAKE) {
            assert!(labels.iter().any(|label| label.contains(portal.name)), "missing portal {}", portal.name);
        }

        // All twelve chapters have their own marker tied to the chapter data.
        let not_started = layer.markers_for_stage(StoryStage::NotStarted);
        assert_eq!(not_started.len(), markers.len() + 12);
        let chapter_markers: Vec<_> = layer.chapter_markers(StoryStage::NotStarted);
        assert_eq!(chapter_markers.len(), 12);
        for (i, a) in chapter_markers.iter().enumerate() {
            for b in chapter_markers.iter().skip(i + 1) {
                assert!(!a.is_same(b), "chapter markers must have distinct ids");
            }
        }
        for chapter in CHAPTERS {
            let marker = hearthwake_chapter_marker(&chapter, Some(chapter.number));
            let label = match marker.label.as_ref().expect("chapter marker label") {
                Content::Plain(text) => text.clone(),
                _ => panic!("plain chapter label"),
            };
            assert!(label.contains(chapter.title), "chapter {} label", chapter.number);
            assert!(label.contains("Go here next"), "current chapter {} not marked next", chapter.number);
            assert!(marker.flags.contains(crate::map::MarkerFlags::IS_QUEST));
            let desc = match marker.desc.as_ref().expect("chapter marker desc") {
                Content::Plain(text) => text.clone(),
                _ => panic!("plain chapter desc"),
            };
            assert!(desc.contains(chapter.objective));
            assert_eq!(marker.wpos, hearthwake_chapter_target(&chapter));
            match chapter.task {
                StoryTask::Talk => {
                    let expected = HEARTHWAKE_PLACES
                        .iter()
                        .find(|place| place.kind.id() == chapter.giver_place.id())
                        .unwrap();
                    assert_eq!(marker.wpos, Vec2::new(expected.center[0] as f32, expected.center[1] as f32));
                }
                StoryTask::SlayBoss(boss_id) | StoryTask::SlayBossWithItem { boss_id, .. } => {
                    let boss = BOSSES.iter().find(|boss| boss.id == boss_id).unwrap();
                    assert_eq!(marker.wpos, Vec2::new(boss.arena_pos[0] as f32, boss.arena_pos[1] as f32));
                }
            }
        }
        // Only the current chapter carries the quest flag.
        for stage in [
            StoryStage::NotStarted,
            StoryStage::Chapter1,
            StoryStage::Chapter7,
            StoryStage::Chapter12,
        ] {
            let current = match stage {
                StoryStage::NotStarted => 1,
                other => other.chapter().unwrap().number,
            };
            let flagged: Vec<_> = layer
                .markers_for_stage(stage)
                .into_iter()
                .filter(|marker| marker.flags.contains(crate::map::MarkerFlags::IS_QUEST))
                .filter_map(|marker| match marker.label {
                    Some(Content::Plain(text)) if text.starts_with("Chapter ") || text.starts_with("Go here next:") => Some(text),
                    _ => None,
                })
                .collect();
            assert_eq!(flagged.len(), 1, "stage {:?} must flag one chapter", stage);
            assert!(flagged[0].contains(&format!("Chapter {current}")), "wrong next chapter at {:?}", stage);
        }
        let done = layer
            .markers_for_stage(StoryStage::Completed)
            .into_iter()
            .filter(|marker| marker.flags.contains(crate::map::MarkerFlags::IS_QUEST))
            .filter(|marker| matches!(&marker.label, Some(Content::Plain(text)) if text.contains("Chapter ") || text.starts_with("Go here next:")))
            .count();
        assert_eq!(done, 0);
    }
}
