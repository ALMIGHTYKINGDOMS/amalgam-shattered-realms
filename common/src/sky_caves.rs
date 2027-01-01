//! Sky islands, island chains, themed caves, mines, underground lakes and
//! dungeon shafts.
//!
//! All rows are plain static data so world generation, server logic and the
//! headless tests share one source of truth. The module extends the existing
//! block, mob, loot and world-generation systems:
//! - blocks are new [`BlockKind`] variants with their own colour and mining drop,
//! - mobs use real entity configs under `assets/common/entity/sky_caves/` with
//!   their own loot tables under `assets/common/loot_tables/creature/sky_caves/`,
//! - each cave theme names its own 3D ambient loop (see `assets/voxygen/audio/sfx.ron`),
//! - every structure is placed by `world/src/layer/sky_caves.rs`.

use crate::{
    comp::inventory::item::tool::ToolKind,
    terrain::{Block, BlockKind, block::BlockMiningRule},
};
use vek::{Rgb, Vec3};

/// Cloud layer altitude. Sky islands sit above this height.
pub const CLOUD_ALTITUDE: i32 = 160;
/// A fall of at least this many blocks from a sky island is fatal.
pub const SKY_FALL_LETHAL_DROP: i32 = 40;
/// Damage per block of fall from the sky layer.
pub const SKY_FALL_DAMAGE_PER_BLOCK: f32 = 3.0;

// ---------------------------------------------------------------------------
// Blocks, mining rules and glow
// ---------------------------------------------------------------------------

/// Mining rule for a sky or cave themed block.
pub fn mining_rule_for_block(block: Block) -> Option<BlockMiningRule> {
    let (tool, hits, drop) = match block.kind() {
        BlockKind::SkyStone
        | BlockKind::CrystalStone
        | BlockKind::LavaStone
        | BlockKind::AbyssStone
        | BlockKind::Minecart => (ToolKind::Pick, 4, "common.items.crafting_ing.stones"),
        BlockKind::MossStone | BlockKind::FungalStone => {
            (ToolKind::Shovel, 2, "common.items.blocks.earth")
        },
        BlockKind::IceStone => (ToolKind::Pick, 3, "common.items.blocks.ice"),
        BlockKind::MineRail => (ToolKind::Axe, 2, "common.items.log.wood"),
        BlockKind::SkyOre => (ToolKind::Pick, 6, "common.items.mineral.gem.topaz"),
        BlockKind::MossOre => (ToolKind::Pick, 5, "common.items.mineral.ore.coal"),
        BlockKind::CrystalOre => (ToolKind::Pick, 6, "common.items.mineral.gem.amethyst"),
        BlockKind::FungalOre => (ToolKind::Pick, 5, "common.items.mineral.ore.iron"),
        BlockKind::IceOre => (ToolKind::Pick, 6, "common.items.mineral.gem.diamond"),
        BlockKind::LavaOre => (ToolKind::Pick, 6, "common.items.mineral.gem.ruby"),
        BlockKind::AbyssOre => (ToolKind::Pick, 6, "common.items.mineral.ore.cobalt"),
        _ => return None,
    };
    Some(BlockMiningRule {
        tool,
        required_hits: hits,
        drop: Some(drop),
    })
}

/// Light level for glowing crystal and fungus blocks.
pub fn glow_for_block(block: Block) -> Option<u8> {
    match block.kind() {
        BlockKind::GlowingCrystal => Some(16),
        BlockKind::GlowingFungus => Some(14),
        _ => None,
    }
}

/// Coloured block for a themed stone, ore or light block.
pub fn themed_block(kind: BlockKind, color: [u8; 3]) -> Block {
    Block::new(kind, Rgb::new(color[0], color[1], color[2]))
}

// ---------------------------------------------------------------------------
// Sky islands
// ---------------------------------------------------------------------------

/// One small biome for a hollow sky island.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyBiome {
    Verdant,
    Crystal,
    Storm,
    Ashen,
}

impl SkyBiome {
    pub fn id(self) -> &'static str {
        match self {
            Self::Verdant => "verdant",
            Self::Crystal => "crystal",
            Self::Storm => "storm",
            Self::Ashen => "ashen",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Verdant => "Verdant Sky",
            Self::Crystal => "Crystal Sky",
            Self::Storm => "Storm Sky",
            Self::Ashen => "Ashen Sky",
        }
    }

    /// Soil colour of the small biome.
    pub fn soil_color(self) -> [u8; 3] {
        match self {
            Self::Verdant => [98, 156, 82],
            Self::Crystal => [148, 176, 208],
            Self::Storm => [104, 124, 150],
            Self::Ashen => [128, 96, 74],
        }
    }

    /// Accent (grass, crystal or ash) colour of the small biome.
    pub fn accent_color(self) -> [u8; 3] {
        match self {
            Self::Verdant => [142, 210, 104],
            Self::Crystal => [196, 232, 255],
            Self::Storm => [168, 196, 228],
            Self::Ashen => [196, 128, 84],
        }
    }
}

/// One floating island above the clouds.
#[derive(Clone, Copy, Debug)]
pub struct SkyIslandDef {
    pub id: &'static str,
    pub name: &'static str,
    pub biome: SkyBiome,
    /// World column of the island centre.
    pub center: [i32; 2],
    pub radius: i32,
    /// World height of the walkable island top. Must be above [`CLOUD_ALTITUDE`].
    pub altitude: i32,
    /// Name of the ruin on the island.
    pub ruin_name: &'static str,
    /// Rare ore pocket block and its drop item.
    pub rare_ore: BlockKind,
    pub rare_ore_item: &'static str,
    /// Guardian mob id from [`SKY_MOBS`].
    pub guardian: &'static str,
    /// Waystone pad on the ground below the island.
    pub waystone_pos: [i32; 2],
    /// Wind current that carries a glider for this island.
    pub wind_current: &'static str,
}

impl SkyIslandDef {
    /// True when the island top is above the clouds.
    pub fn is_above_clouds(&self) -> bool { self.altitude >= CLOUD_ALTITUDE }

    /// Horizontal distance from a world position to the island centre.
    pub fn distance_to(&self, pos: Vec3<f32>) -> f32 {
        let dx = pos.x - self.center[0] as f32;
        let dy = pos.y - self.center[1] as f32;
        (dx * dx + dy * dy).sqrt()
    }
}

pub const SKY_ISLANDS: [SkyIslandDef; 4] = [
    SkyIslandDef {
        id: "aerie_verde",
        name: "Aerie Verde",
        biome: SkyBiome::Verdant,
        center: [560, 560],
        radius: 22,
        altitude: 420,
        ruin_name: "Windward Bell Ruin",
        rare_ore: BlockKind::SkyOre,
        rare_ore_item: "common.items.mineral.gem.topaz",
        guardian: "verde_roc",
        waystone_pos: [530, 560],
        wind_current: "aerie_verde_updraft",
    },
    SkyIslandDef {
        id: "glass_crown",
        name: "Glass Crown",
        biome: SkyBiome::Crystal,
        center: [640, 560],
        radius: 20,
        altitude: 442,
        ruin_name: "Shardglass Court",
        rare_ore: BlockKind::SkyOre,
        rare_ore_item: "common.items.mineral.gem.topaz",
        guardian: "glass_wyvern",
        waystone_pos: [670, 560],
        wind_current: "glass_crown_updraft",
    },
    SkyIslandDef {
        id: "stormspire",
        name: "Stormspire",
        biome: SkyBiome::Storm,
        center: [600, 632],
        radius: 19,
        altitude: 468,
        ruin_name: "Thunderwatch Arch",
        rare_ore: BlockKind::SkyOre,
        rare_ore_item: "common.items.mineral.gem.topaz",
        guardian: "storm_cockatrice",
        waystone_pos: [600, 662],
        wind_current: "stormspire_updraft",
    },
    SkyIslandDef {
        id: "cinderfloat",
        name: "Cinderfloat",
        biome: SkyBiome::Ashen,
        center: [558, 634],
        radius: 19,
        altitude: 430,
        ruin_name: "Cinder Altar",
        rare_ore: BlockKind::SkyOre,
        rare_ore_item: "common.items.mineral.gem.topaz",
        guardian: "cinder_tarasque",
        waystone_pos: [558, 664],
        wind_current: "cinderfloat_updraft",
    },
];

pub fn sky_island(id: &str) -> Option<&'static SkyIslandDef> {
    SKY_ISLANDS.iter().find(|island| island.id == id)
}

pub fn sky_island_by_guardian(mob_id: &str) -> Option<&'static SkyIslandDef> {
    SKY_ISLANDS.iter().find(|island| island.guardian == mob_id)
}

// ---------------------------------------------------------------------------
// Wind currents, gliders and waystones
// ---------------------------------------------------------------------------

/// A vertical band of moving air that pushes a glider toward a target.
#[derive(Clone, Copy, Debug)]
pub struct WindCurrentDef {
    pub id: &'static str,
    /// Horizontal centre of the current column.
    pub center: [i32; 2],
    pub radius: i32,
    pub min_y: i32,
    pub max_y: i32,
    /// Horizontal goal the wind pushes toward.
    pub target: [i32; 2],
    /// Altitude of the target island edge.
    pub target_y: i32,
    pub strength: f32,
    /// Upward lift when the glider is below `target_y`.
    pub lift: f32,
}

pub const WIND_CURRENTS: [WindCurrentDef; 4] = [
    WindCurrentDef {
        id: "aerie_verde_updraft",
        center: [545, 560],
        radius: 26,
        min_y: 100,
        max_y: 430,
        target: [560, 560],
        target_y: 420,
        strength: 14.0,
        lift: 9.0,
    },
    WindCurrentDef {
        id: "glass_crown_updraft",
        center: [655, 560],
        radius: 24,
        min_y: 100,
        max_y: 452,
        target: [640, 560],
        target_y: 442,
        strength: 14.0,
        lift: 9.5,
    },
    WindCurrentDef {
        id: "stormspire_updraft",
        center: [600, 647],
        radius: 24,
        min_y: 100,
        max_y: 478,
        target: [600, 632],
        target_y: 468,
        strength: 15.0,
        lift: 10.0,
    },
    WindCurrentDef {
        id: "cinderfloat_updraft",
        center: [558, 649],
        radius: 24,
        min_y: 100,
        max_y: 440,
        target: [558, 634],
        target_y: 430,
        strength: 13.0,
        lift: 9.0,
    },
];

pub fn wind_current(id: &str) -> Option<&'static WindCurrentDef> {
    WIND_CURRENTS.iter().find(|current| current.id == id)
}

/// Push vector applied to a glider at `pos`. Zero when no current touches it.
pub fn glider_wind_push(pos: Vec3<f32>) -> Vec3<f32> {
    let mut push = Vec3::zero();
    for current in &WIND_CURRENTS {
        let dx = pos.x - current.center[0] as f32;
        let dy = pos.y - current.center[1] as f32;
        if (dx * dx + dy * dy).sqrt() > current.radius as f32 {
            continue;
        }
        if pos.z < current.min_y as f32 || pos.z > current.max_y as f32 {
            continue;
        }
        let tx = current.target[0] as f32 - pos.x;
        let ty = current.target[1] as f32 - pos.y;
        let len = (tx * tx + ty * ty).sqrt();
        if len > 0.01 {
            push.x += tx / len * current.strength;
            push.y += ty / len * current.strength;
        }
        if pos.z < current.target_y as f32 {
            push.z += current.lift;
        }
    }
    push
}

/// True when the glider at `pos` is inside at least one wind current.
pub fn in_wind_current(pos: Vec3<f32>) -> bool { glider_wind_push(pos).magnitude_squared() > 0.0 }

/// A gentle breeze around the sky islands above the clouds. It swirls around
/// each island and lifts a little. Zero below the clouds.
pub fn ambient_wind_push(pos: Vec3<f32>) -> Vec3<f32> {
    if pos.z <= CLOUD_ALTITUDE as f32 {
        return Vec3::zero();
    }
    let mut push = Vec3::zero();
    for island in &SKY_ISLANDS {
        let dx = pos.x - island.center[0] as f32;
        let dy = pos.y - island.center[1] as f32;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > island.radius as f32 + 16.0 {
            continue;
        }
        let inv = if dist > 0.1 { 1.0 / dist } else { 0.0 };
        push.x += -dy * inv * 1.6 + 0.35;
        push.y += dx * inv * 1.6 + 0.35;
        push.z += 1.2;
    }
    push
}

/// Full wind push on a glider: updraft currents plus the island breeze.
pub fn glider_total_push(pos: Vec3<f32>) -> Vec3<f32> {
    glider_wind_push(pos) + ambient_wind_push(pos)
}

/// Add one physics tick of wind push to a glider's velocity.
pub fn apply_glider_wind(vel: &mut Vec3<f32>, pos: Vec3<f32>, dt: f32) {
    let push = glider_total_push(pos);
    if push != Vec3::zero() {
        *vel += push * dt;
    }
}

/// Crafted glider item that can reach a sky island.
pub const SKY_GLIDER_ITEM: &str = "common.items.glider.woodraptor";
/// Crafted waystone item that teleports to an island's waystone pad.
pub const WAYSTONE_ITEM: &str = "common.items.utility.waystone";
/// Waystone recipe inputs (all existing items).
pub const WAYSTONE_RECIPE: [(&str, u32); 3] = [
    ("common.items.mineral.gem.topaz", 2),
    ("common.items.crafting_ing.stones", 8),
    ("common.items.mineral.ore.iron", 4),
];

/// True when a player can reach an island by glider alone: the island is above
/// the clouds and has a wind current that lifts from below.
pub fn island_reachable_by_glider(island: &SkyIslandDef) -> bool {
    island.is_above_clouds()
        && wind_current(island.wind_current)
            .is_some_and(|current| current.max_y >= island.altitude && current.lift > 0.0)
}

/// True when a player can reach an island by crafting a waystone.
pub fn island_reachable_by_waystone(island: &SkyIslandDef) -> bool {
    !WAYSTONE_RECIPE.is_empty() && island.waystone_pos != [0, 0]
}

/// True when the island's waystone pad sits on the ground below the island.
pub fn waystone_below_island(island: &SkyIslandDef, ground_y: i32) -> bool {
    let dx = (island.waystone_pos[0] - island.center[0]) as f32;
    let dy = (island.waystone_pos[1] - island.center[1]) as f32;
    let near = (dx * dx + dy * dy).sqrt() <= island.radius as f32 + 40.0;
    near && ground_y < island.altitude
}

/// Fall damage for a drop of `fall_blocks` blocks.
pub fn sky_fall_damage(fall_blocks: i32) -> f32 {
    fall_blocks.max(0) as f32 * SKY_FALL_DAMAGE_PER_BLOCK
}

/// Falling off a sky island is fatal.
pub fn sky_fall_is_fatal(from_y: i32, to_y: i32) -> bool {
    from_y - to_y >= SKY_FALL_LETHAL_DROP
}

/// Estimate how many blocks a fall covered from the landing speed.
pub fn sky_fall_drop_for_speed(impact_speed: f32) -> i32 {
    let g = 25.0_f32;
    (impact_speed.max(0.0).powi(2) / (2.0 * g)).round() as i32
}

/// Sky fall damage for a landing at `pos` with `impact_speed`. Returns `None`
/// when the fall did not start in the sky layer above the clouds, or is too
/// short to count. Otherwise it returns [`sky_fall_damage`] for the drop.
pub fn sky_fall_damage_at(pos: Vec3<f32>, impact_speed: f32) -> Option<f32> {
    let drop = sky_fall_drop_for_speed(impact_speed);
    if drop <= 3 {
        return None;
    }
    let start_z = pos.z as i32 + drop;
    let xy = [pos.x as i32, pos.y as i32];
    if start_z < CLOUD_ALTITUDE || !region_contains(xy) {
        return None;
    }
    Some(sky_fall_damage(drop))
}

/// Brightness of the lighthouse lamp at `hour`: lit at night, dark by day.
pub fn lighthouse_lamp_strength(hour: f32) -> f32 {
    if lighthouse_lit(hour) { 9.0 } else { 0.0 }
}

/// Unit direction of the lighthouse beam at `angle_rad` (turns with time).
pub fn lighthouse_beam_dir(angle_rad: f32) -> Vec3<f32> {
    Vec3::new(angle_rad.cos(), angle_rad.sin(), -0.05).normalized()
}

// ---------------------------------------------------------------------------
// Island chains and lighthouses
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainIsleKind {
    Lighthouse,
    Wreck,
    Anchorage,
}

#[derive(Clone, Copy, Debug)]
pub struct ChainIslandDef {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ChainIsleKind,
    pub center: [i32; 2],
    pub radius: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct LighthouseDef {
    pub position: [i32; 2],
    pub height: i32,
    /// Horizontal beam reach in blocks.
    pub beam_range: f32,
    /// Block kind of the lamp room: the lamp is lit at night via a glowing block.
    pub lamp: BlockKind,
}

#[derive(Clone, Copy, Debug)]
pub struct WreckDef {
    pub position: [i32; 2],
    /// Buried cargo chest position relative to the wreck.
    pub cargo_pos: [i32; 2],
    /// Blocks of sand/soil above the cargo.
    pub cargo_depth: i32,
    pub cargo_item: &'static str,
    pub cargo_count: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct IslandChainDef {
    pub id: &'static str,
    pub name: &'static str,
    pub islands: &'static [ChainIslandDef],
    pub lighthouse: LighthouseDef,
    pub wreck: WreckDef,
}

/// Dawn hour and dusk hour. The lighthouse is lit between dusk and dawn.
pub const LIGHTHOUSE_DUSK_HOUR: f32 = 19.0;
pub const LIGHTHOUSE_DAWN_HOUR: f32 = 6.0;

/// True when the lighthouse lamp is lit at `hour` (0.0..24.0).
pub fn lighthouse_lit(hour: f32) -> bool {
    let hour = hour.rem_euclid(24.0);
    hour >= LIGHTHOUSE_DUSK_HOUR || hour < LIGHTHOUSE_DAWN_HOUR
}

/// True when a sailor at `pos` is guided by the chain lighthouse at `hour`.
pub fn lighthouse_guides(chain: &IslandChainDef, pos: Vec3<f32>, hour: f32) -> bool {
    if !lighthouse_lit(hour) {
        return false;
    }
    let dx = pos.x - chain.lighthouse.position[0] as f32;
    let dy = pos.y - chain.lighthouse.position[1] as f32;
    (dx * dx + dy * dy).sqrt() <= chain.lighthouse.beam_range
}

const SALTWATCH_ISLANDS: [ChainIslandDef; 5] = [
    ChainIslandDef {
        id: "lantern_isle",
        name: "Lantern Isle",
        kind: ChainIsleKind::Lighthouse,
        center: [462, 560],
        radius: 8,
    },
    ChainIslandDef {
        id: "wreck_isle",
        name: "Wreck Isle",
        kind: ChainIsleKind::Wreck,
        center: [486, 576],
        radius: 9,
    },
    ChainIslandDef {
        id: "gull_rock",
        name: "Gull Rock",
        kind: ChainIsleKind::Anchorage,
        center: [474, 598],
        radius: 6,
    },
    ChainIslandDef {
        id: "bell_rock",
        name: "Bell Rock",
        kind: ChainIsleKind::Anchorage,
        center: [498, 604],
        radius: 6,
    },
    ChainIslandDef {
        id: "far_shoal",
        name: "Far Shoal",
        kind: ChainIsleKind::Anchorage,
        center: [462, 612],
        radius: 6,
    },
];

pub const ISLAND_CHAINS: [IslandChainDef; 1] = [IslandChainDef {
    id: "saltwatch_chain",
    name: "Saltwatch Chain",
    islands: &SALTWATCH_ISLANDS,
    lighthouse: LighthouseDef {
        position: [462, 560],
        height: 22,
        beam_range: 96.0,
        lamp: BlockKind::GlowingCrystal,
    },
    wreck: WreckDef {
        position: [486, 576],
        cargo_pos: [492, 582],
        cargo_depth: 3,
        cargo_item: "common.items.mineral.gem.emerald",
        cargo_count: 6,
    },
}];

pub fn island_chain(id: &str) -> Option<&'static IslandChainDef> {
    ISLAND_CHAINS.iter().find(|chain| chain.id == id)
}

pub fn chain_island(chain: &IslandChainDef, id: &str) -> Option<&'static ChainIslandDef> {
    chain.islands.iter().find(|island| island.id == id)
}

// ---------------------------------------------------------------------------
// Themed caves
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CaveThemeId {
    Moss,
    Crystal,
    FungalGlow,
    Ice,
    Lava,
    DeepAbyss,
}

impl CaveThemeId {
    pub fn id(self) -> &'static str {
        match self {
            Self::Moss => "moss",
            Self::Crystal => "crystal",
            Self::FungalGlow => "fungal_glow",
            Self::Ice => "ice",
            Self::Lava => "lava",
            Self::DeepAbyss => "deep_abyss",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Moss => "Moss Cave",
            Self::Crystal => "Crystal Cave",
            Self::FungalGlow => "Fungal Glow Cave",
            Self::Ice => "Ice Cave",
            Self::Lava => "Lava Cave",
            Self::DeepAbyss => "Deep Abyss Cave",
        }
    }
}

/// One themed cave: own blocks, own ore, own mobs, own light block and own 3D
/// ambient loop.
#[derive(Clone, Copy, Debug)]
pub struct CaveThemeDef {
    pub theme: CaveThemeId,
    pub id: &'static str,
    pub name: &'static str,
    /// World column of the cave centre.
    pub center: [i32; 2],
    pub radius: i32,
    /// Depth of the cave floor below the surface at the centre.
    pub depth: i32,
    pub wall_block: BlockKind,
    pub wall_color: [u8; 3],
    pub floor_block: BlockKind,
    pub floor_color: [u8; 3],
    pub accent_block: BlockKind,
    pub accent_color: [u8; 3],
    /// Glowing crystal or fungus cluster used as the cave light source.
    pub light_block: BlockKind,
    pub light_color: [u8; 3],
    /// Own ore block and the item it drops.
    pub ore_block: BlockKind,
    pub ore_color: [u8; 3],
    pub ore_item: &'static str,
    /// Mob ids from [`SKY_MOBS`] that live in this cave.
    pub mobs: &'static [&'static str],
    /// 3D ambient loop id in `assets/voxygen/audio/sfx.ron`.
    pub ambient_loop: &'static str,
}

impl CaveThemeDef {
    pub fn wall(&self) -> Block { themed_block(self.wall_block, self.wall_color) }
    pub fn floor(&self) -> Block { themed_block(self.floor_block, self.floor_color) }
    pub fn accent(&self) -> Block { themed_block(self.accent_block, self.accent_color) }
    pub fn light(&self) -> Block { themed_block(self.light_block, self.light_color) }
    pub fn ore(&self) -> Block { themed_block(self.ore_block, self.ore_color) }
}

pub const CAVE_THEMES: [CaveThemeDef; 6] = [
    CaveThemeDef {
        theme: CaveThemeId::Moss,
        id: "moss_cave",
        name: "Moss Cave",
        center: [462, 462],
        radius: 16,
        depth: 28,
        wall_block: BlockKind::MossStone,
        wall_color: [72, 104, 62],
        floor_block: BlockKind::MossStone,
        floor_color: [86, 122, 70],
        accent_block: BlockKind::MossStone,
        accent_color: [128, 168, 96],
        light_block: BlockKind::GlowingFungus,
        light_color: [168, 232, 132],
        ore_block: BlockKind::MossOre,
        ore_color: [118, 150, 92],
        ore_item: "common.items.mineral.ore.coal",
        mobs: &["moss_crawler", "mossdrake"],
        ambient_loop: "voxygen.audio.sfx.ambient.cave_moss",
    },
    CaveThemeDef {
        theme: CaveThemeId::Crystal,
        id: "crystal_cave",
        name: "Crystal Cave",
        center: [494, 462],
        radius: 16,
        depth: 36,
        wall_block: BlockKind::CrystalStone,
        wall_color: [96, 108, 160],
        floor_block: BlockKind::CrystalStone,
        floor_color: [116, 128, 184],
        accent_block: BlockKind::CrystalStone,
        accent_color: [188, 204, 246],
        light_block: BlockKind::GlowingCrystal,
        light_color: [188, 224, 255],
        ore_block: BlockKind::CrystalOre,
        ore_color: [158, 132, 216],
        ore_item: "common.items.mineral.gem.amethyst",
        mobs: &["crystal_weaver", "shardback_beetle"],
        ambient_loop: "voxygen.audio.sfx.ambient.cave_crystal",
    },
    CaveThemeDef {
        theme: CaveThemeId::FungalGlow,
        id: "fungal_glow_cave",
        name: "Fungal Glow Cave",
        center: [526, 462],
        radius: 16,
        depth: 30,
        wall_block: BlockKind::FungalStone,
        wall_color: [58, 70, 82],
        floor_block: BlockKind::FungalStone,
        floor_color: [72, 86, 98],
        accent_block: BlockKind::FungalStone,
        accent_color: [96, 170, 178],
        light_block: BlockKind::GlowingFungus,
        light_color: [112, 240, 216],
        ore_block: BlockKind::FungalOre,
        ore_color: [98, 142, 130],
        ore_item: "common.items.mineral.ore.iron",
        mobs: &["glowcap_spider", "spore_gnasher"],
        ambient_loop: "voxygen.audio.sfx.ambient.cave_fungal",
    },
    CaveThemeDef {
        theme: CaveThemeId::Ice,
        id: "ice_cave",
        name: "Ice Cave",
        center: [462, 498],
        radius: 16,
        depth: 40,
        wall_block: BlockKind::IceStone,
        wall_color: [150, 188, 218],
        floor_block: BlockKind::IceStone,
        floor_color: [178, 212, 236],
        accent_block: BlockKind::IceStone,
        accent_color: [214, 238, 252],
        light_block: BlockKind::GlowingCrystal,
        light_color: [176, 224, 255],
        ore_block: BlockKind::IceOre,
        ore_color: [206, 236, 250],
        ore_item: "common.items.mineral.gem.diamond",
        mobs: &["frostfang_prowler", "rime_asp"],
        ambient_loop: "voxygen.audio.sfx.ambient.cave_ice",
    },
    CaveThemeDef {
        theme: CaveThemeId::Lava,
        id: "lava_cave",
        name: "Lava Cave",
        center: [494, 498],
        radius: 16,
        depth: 44,
        wall_block: BlockKind::LavaStone,
        wall_color: [58, 40, 36],
        floor_block: BlockKind::LavaStone,
        floor_color: [76, 48, 40],
        accent_block: BlockKind::LavaStone,
        accent_color: [190, 78, 42],
        light_block: BlockKind::Lava,
        light_color: [255, 96, 24],
        ore_block: BlockKind::LavaOre,
        ore_color: [158, 74, 48],
        ore_item: "common.items.mineral.gem.ruby",
        mobs: &["magma_salamander", "ember_lizard"],
        ambient_loop: "voxygen.audio.sfx.ambient.cave_lava",
    },
    CaveThemeDef {
        theme: CaveThemeId::DeepAbyss,
        id: "deep_abyss_cave",
        name: "Deep Abyss Cave",
        center: [526, 498],
        radius: 18,
        depth: 70,
        wall_block: BlockKind::AbyssStone,
        wall_color: [24, 26, 40],
        floor_block: BlockKind::AbyssStone,
        floor_color: [32, 34, 52],
        accent_block: BlockKind::AbyssStone,
        accent_color: [64, 58, 104],
        light_block: BlockKind::GlowingCrystal,
        light_color: [120, 104, 224],
        ore_block: BlockKind::AbyssOre,
        ore_color: [52, 44, 88],
        ore_item: "common.items.mineral.ore.cobalt",
        mobs: &["abyss_snapper", "void_wraith"],
        ambient_loop: "voxygen.audio.sfx.ambient.cave_abyss",
    },
];

pub fn cave_theme(id: &str) -> Option<&'static CaveThemeDef> {
    CAVE_THEMES.iter().find(|cave| cave.id == id)
}

pub fn cave_theme_by_id(theme: CaveThemeId) -> &'static CaveThemeDef {
    CAVE_THEMES
        .iter()
        .find(|cave| cave.theme == theme)
        .expect("every cave theme has a row")
}

/// True when the cave's light block really glows (crystal, fungus or lava).
pub fn cave_has_light_source(cave: &CaveThemeDef) -> bool {
    matches!(
        cave.light_block,
        BlockKind::GlowingCrystal | BlockKind::GlowingFungus | BlockKind::Lava
    )
}

// ---------------------------------------------------------------------------
// Mines
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MineKind {
    Abandoned,
    Active,
}

/// A small foreman job: bring the requested items to get the reward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForemanJobDef {
    pub id: &'static str,
    pub title: &'static str,
    pub gather_item: &'static str,
    pub gather_count: u32,
    pub reward_item: &'static str,
    pub reward_count: u32,
}

/// Delivery state of one foreman job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForemanJobState {
    pub accepted: bool,
    pub delivered: u32,
    pub completed: bool,
}

impl ForemanJobState {
    pub const fn new() -> Self {
        Self {
            accepted: false,
            delivered: 0,
            completed: false,
        }
    }

    pub fn accept(&mut self) { self.accepted = true; }

    /// Hand in `amount` items. Returns the reward when the job completes.
    pub fn deliver(&mut self, amount: u32, job: &ForemanJobDef) -> Option<(&'static str, u32)> {
        if !self.accepted || self.completed {
            return None;
        }
        self.delivered = self.delivered.saturating_add(amount);
        if self.delivered >= job.gather_count {
            self.completed = true;
            Some((job.reward_item, job.reward_count))
        } else {
            None
        }
    }
}

impl Default for ForemanJobState {
    fn default() -> Self { Self::new() }
}

#[derive(Clone, Copy, Debug)]
pub struct ForemanDef {
    pub npc_id: &'static str,
    pub name: &'static str,
    pub position: [i32; 2],
    pub job: ForemanJobDef,
}

#[derive(Clone, Copy, Debug)]
pub struct MineDef {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: MineKind,
    pub center: [i32; 2],
    pub radius: i32,
    pub entrance_pos: [i32; 2],
    pub depth: i32,
    /// Half-length of the main tunnel along +x.
    pub tunnel_length: i32,
    /// Mob ids from [`SKY_MOBS`] that work or lurk in this mine.
    pub miners: &'static [&'static str],
    pub foreman: Option<ForemanDef>,
    /// Relative offset (x, z) of the collapsed tunnel plug.
    pub collapsed_at: [i32; 2],
}

impl MineDef {
    pub fn is_active(&self) -> bool { self.kind == MineKind::Active }
}

pub const MINES: [MineDef; 2] = [
    MineDef {
        id: "hollowpick_mine",
        name: "Hollowpick Mine",
        kind: MineKind::Abandoned,
        center: [478, 422],
        radius: 14,
        entrance_pos: [466, 422],
        depth: 26,
        tunnel_length: 18,
        miners: &[],
        foreman: None,
        collapsed_at: [10, 0],
    },
    MineDef {
        id: "deepdelver_mine",
        name: "Deepdelver Mine",
        kind: MineKind::Active,
        center: [518, 422],
        radius: 15,
        entrance_pos: [504, 422],
        depth: 30,
        tunnel_length: 20,
        miners: &["delver_miner", "delver_miner"],
        foreman: Some(ForemanDef {
            npc_id: "mine_foreman",
            name: "Foreman Harel",
            position: [507, 419],
            job: ForemanJobDef {
                id: "coal_run",
                title: "Coal for the Forge",
                gather_item: "common.items.mineral.ore.coal",
                gather_count: 4,
                reward_item: "common.items.mineral.ingot.iron",
                reward_count: 2,
            },
        }),
        collapsed_at: [-8, 0],
    },
];

pub fn mine(id: &str) -> Option<&'static MineDef> {
    MINES.iter().find(|mine| mine.id == id)
}

/// True when the mine needs timber supports, rails and a cart.
pub fn mine_has_timber_and_cart(mine: &MineDef) -> bool {
    mine.tunnel_length >= 8 && mine.depth >= 10
}

// ---------------------------------------------------------------------------
// Underground lakes, waterfalls and dungeon shafts
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct DungeonShaftDef {
    pub id: &'static str,
    pub dungeon: &'static str,
    /// Visible opening on the surface.
    pub surface_pos: [i32; 2],
    pub shaft_radius: i32,
    /// Depth of the dungeon entrance floor below the surface.
    pub depth: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct UndergroundLakeDef {
    pub id: &'static str,
    pub name: &'static str,
    pub center: [i32; 2],
    pub radius: i32,
    /// Lake water surface depth below the surface at the lake centre.
    pub water_depth: i32,
    /// Preferred waterfall column at the lake edge.
    pub waterfall_xy: [i32; 2],
    /// Surface river reach searched for the river that feeds the waterfall.
    pub river_search_radius: i32,
    pub shaft: DungeonShaftDef,
}

impl UndergroundLakeDef {
    /// Radius of the underground pool.
    pub fn pool_radius(&self) -> i32 { self.radius.max(8) }
    /// Waterfall must fall at least this far to count as a waterfall.
    pub fn has_waterfall(&self) -> bool { self.water_depth >= 8 }
}

pub const UNDERGROUND_LAKES: [UndergroundLakeDef; 1] = [UndergroundLakeDef {
    id: "mirror_lake",
    name: "Mirror Lake",
    center: [486, 360],
    radius: 13,
    water_depth: 24,
    waterfall_xy: [486, 346],
    river_search_radius: 28,
    shaft: DungeonShaftDef {
        id: "pitgate_shaft",
        dungeon: "pitgate_hall",
        surface_pos: [486, 360],
        shaft_radius: 1,
        depth: 36,
    },
}];

pub fn underground_lake(id: &str) -> Option<&'static UndergroundLakeDef> {
    UNDERGROUND_LAKES.iter().find(|lake| lake.id == id)
}

// ---------------------------------------------------------------------------
// Mobs: sky guardians, cave mobs, active-mine crew and the foreman
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyMobKind {
    Cave,
    Guardian,
    Mine,
    Foreman,
}

#[derive(Clone, Copy, Debug)]
pub struct SkyMobDef {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: SkyMobKind,
    pub entity_config: &'static str,
    pub loot_table: &'static str,
    pub level: u16,
    pub scale: f32,
    /// Own drop list: (item id, min, max).
    pub drops: &'static [(&'static str, u32, u32)],
}

pub const SKY_MOBS: [SkyMobDef; 18] = [
    SkyMobDef {
        id: "moss_crawler",
        name: "Moss Crawler",
        kind: SkyMobKind::Cave,
        entity_config: "common.entity.sky_caves.moss_crawler",
        loot_table: "common.loot_tables.creature.sky_caves.moss_crawler",
        level: 8,
        scale: 0.95,
        drops: &[
            ("common.items.crafting_ing.hide.carapace", 1, 3),
            ("common.items.crafting_ing.animal_misc.strong_pincer", 1, 2),
        ],
    },
    SkyMobDef {
        id: "mossdrake",
        name: "Moss Drake",
        kind: SkyMobKind::Cave,
        entity_config: "common.entity.sky_caves.mossdrake",
        loot_table: "common.loot_tables.creature.sky_caves.mossdrake",
        level: 10,
        scale: 1.0,
        drops: &[
            ("common.items.crafting_ing.animal_misc.venom_sac", 1, 2),
            ("common.items.crafting_ing.hide.carapace", 2, 4),
        ],
    },
    SkyMobDef {
        id: "crystal_weaver",
        name: "Crystal Weaver",
        kind: SkyMobKind::Cave,
        entity_config: "common.entity.sky_caves.crystal_weaver",
        loot_table: "common.loot_tables.creature.sky_caves.crystal_weaver",
        level: 12,
        scale: 1.0,
        drops: &[
            ("common.items.crafting_ing.sticky_thread", 2, 5),
            ("common.items.mineral.gem.amethyst", 1, 2),
        ],
    },
    SkyMobDef {
        id: "shardback_beetle",
        name: "Shardback Beetle",
        kind: SkyMobKind::Cave,
        entity_config: "common.entity.sky_caves.shardback_beetle",
        loot_table: "common.loot_tables.creature.sky_caves.shardback_beetle",
        level: 11,
        scale: 1.0,
        drops: &[
            ("common.items.crafting_ing.hide.carapace", 2, 4),
            ("common.items.mineral.gem.topaz", 1, 2),
        ],
    },
    SkyMobDef {
        id: "glowcap_spider",
        name: "Glowcap Spider",
        kind: SkyMobKind::Cave,
        entity_config: "common.entity.sky_caves.glowcap_spider",
        loot_table: "common.loot_tables.creature.sky_caves.glowcap_spider",
        level: 10,
        scale: 0.95,
        drops: &[
            ("common.items.crafting_ing.sticky_thread", 2, 4),
            ("common.items.crafting_ing.animal_misc.viscous_ooze", 1, 3),
        ],
    },
    SkyMobDef {
        id: "spore_gnasher",
        name: "Spore Gnasher",
        kind: SkyMobKind::Cave,
        entity_config: "common.entity.sky_caves.spore_gnasher",
        loot_table: "common.loot_tables.creature.sky_caves.spore_gnasher",
        level: 9,
        scale: 0.9,
        drops: &[
            ("common.items.crafting_ing.animal_misc.viscous_ooze", 2, 4),
            ("common.items.crafting_ing.stones", 2, 4),
        ],
    },
    SkyMobDef {
        id: "frostfang_prowler",
        name: "Frostfang Prowler",
        kind: SkyMobKind::Cave,
        entity_config: "common.entity.sky_caves.frostfang_prowler",
        loot_table: "common.loot_tables.creature.sky_caves.frostfang_prowler",
        level: 14,
        scale: 1.05,
        drops: &[
            ("common.items.crafting_ing.hide.carapace", 2, 4),
            ("common.items.crafting_ing.animal_misc.strong_pincer", 2, 3),
        ],
    },
    SkyMobDef {
        id: "rime_asp",
        name: "Rime Asp",
        kind: SkyMobKind::Cave,
        entity_config: "common.entity.sky_caves.rime_asp",
        loot_table: "common.loot_tables.creature.sky_caves.rime_asp",
        level: 13,
        scale: 0.95,
        drops: &[
            ("common.items.crafting_ing.animal_misc.venom_sac", 1, 3),
            ("common.items.mineral.gem.sapphire", 1, 2),
        ],
    },
    SkyMobDef {
        id: "magma_salamander",
        name: "Magma Salamander",
        kind: SkyMobKind::Cave,
        entity_config: "common.entity.sky_caves.magma_salamander",
        loot_table: "common.loot_tables.creature.sky_caves.magma_salamander",
        level: 15,
        scale: 1.05,
        drops: &[
            ("common.items.crafting_ing.living_embers", 2, 4),
            ("common.items.mineral.ore.iron", 1, 3),
        ],
    },
    SkyMobDef {
        id: "ember_lizard",
        name: "Ember Lizard",
        kind: SkyMobKind::Cave,
        entity_config: "common.entity.sky_caves.ember_lizard",
        loot_table: "common.loot_tables.creature.sky_caves.ember_lizard",
        level: 14,
        scale: 1.0,
        drops: &[
            ("common.items.crafting_ing.living_embers", 2, 3),
            ("common.items.mineral.gem.ruby", 1, 2),
        ],
    },
    SkyMobDef {
        id: "abyss_snapper",
        name: "Abyss Snapper",
        kind: SkyMobKind::Cave,
        entity_config: "common.entity.sky_caves.abyss_snapper",
        loot_table: "common.loot_tables.creature.sky_caves.abyss_snapper",
        level: 18,
        scale: 1.1,
        drops: &[
            ("common.items.crafting_ing.hide.carapace", 3, 5),
            ("common.items.mineral.ore.cobalt", 1, 3),
        ],
    },
    SkyMobDef {
        id: "void_wraith",
        name: "Void Wraith",
        kind: SkyMobKind::Cave,
        entity_config: "common.entity.sky_caves.void_wraith",
        loot_table: "common.loot_tables.creature.sky_caves.void_wraith",
        level: 20,
        scale: 1.15,
        drops: &[
            ("common.items.crafting_ing.animal_misc.venom_sac", 2, 4),
            ("common.items.mineral.gem.diamond", 1, 1),
        ],
    },
    SkyMobDef {
        id: "verde_roc",
        name: "Verde Roc",
        kind: SkyMobKind::Guardian,
        entity_config: "common.entity.sky_caves.verde_roc",
        loot_table: "common.loot_tables.creature.sky_caves.verde_roc",
        level: 22,
        scale: 1.25,
        drops: &[
            ("common.items.mineral.gem.diamond", 1, 2),
            ("common.items.mineral.gem.emerald", 1, 2),
        ],
    },
    SkyMobDef {
        id: "glass_wyvern",
        name: "Glass Wyvern",
        kind: SkyMobKind::Guardian,
        entity_config: "common.entity.sky_caves.glass_wyvern",
        loot_table: "common.loot_tables.creature.sky_caves.glass_wyvern",
        level: 24,
        scale: 1.25,
        drops: &[
            ("common.items.mineral.gem.sapphire", 1, 2),
            ("common.items.mineral.gem.topaz", 2, 3),
        ],
    },
    SkyMobDef {
        id: "storm_cockatrice",
        name: "Storm Cockatrice",
        kind: SkyMobKind::Guardian,
        entity_config: "common.entity.sky_caves.storm_cockatrice",
        loot_table: "common.loot_tables.creature.sky_caves.storm_cockatrice",
        level: 23,
        scale: 1.2,
        drops: &[
            ("common.items.mineral.gem.emerald", 1, 2),
            ("common.items.mineral.gem.amethyst", 2, 3),
        ],
    },
    SkyMobDef {
        id: "cinder_tarasque",
        name: "Cinder Tarasque",
        kind: SkyMobKind::Guardian,
        entity_config: "common.entity.sky_caves.cinder_tarasque",
        loot_table: "common.loot_tables.creature.sky_caves.cinder_tarasque",
        level: 25,
        scale: 1.3,
        drops: &[
            ("common.items.mineral.gem.ruby", 2, 3),
            ("common.items.crafting_ing.living_embers", 3, 6),
        ],
    },
    SkyMobDef {
        id: "delver_miner",
        name: "Delver Miner",
        kind: SkyMobKind::Mine,
        entity_config: "common.entity.sky_caves.delver_miner",
        loot_table: "common.loot_tables.creature.sky_caves.delver_miner",
        level: 6,
        scale: 1.0,
        drops: &[
            ("common.items.mineral.ore.coal", 1, 3),
            ("common.items.utility.coins", 5, 12),
        ],
    },
    SkyMobDef {
        id: "mine_foreman",
        name: "Foreman Harel",
        kind: SkyMobKind::Foreman,
        entity_config: "common.entity.sky_caves.mine_foreman",
        loot_table: "common.loot_tables.creature.sky_caves.mine_foreman",
        level: 8,
        scale: 1.0,
        drops: &[
            ("common.items.mineral.ingot.iron", 1, 2),
            ("common.items.utility.coins", 10, 20),
        ],
    },
];

pub fn sky_mob(id: &str) -> Option<&'static SkyMobDef> {
    SKY_MOBS.iter().find(|mob| mob.id == id)
}

/// All mob ids that belong to a sky island, cave theme or mine.
pub fn new_mob_ids() -> impl Iterator<Item = &'static str> {
    SKY_MOBS.iter().map(|mob| mob.id)
}

/// World column regions covered by sky/cave generation, used by the server to
/// pick the cave ambient loop and to skip foreign features.
pub fn region_contains(pos: [i32; 2]) -> bool {
    let [x, y] = pos;
    let in_rect = |x0: i32, y0: i32, x1: i32, y1: i32| x >= x0 && x <= x1 && y >= y0 && y <= y1;
    // Sky islands and their waystone pads.
    in_rect(515, 540, 690, 680)
        // Island chain.
        || in_rect(450, 550, 505, 625)
        // Themed caves.
        || in_rect(440, 440, 550, 525)
        // Mines.
        || in_rect(450, 405, 545, 440)
        // Underground lake, waterfall and dungeon shaft.
        || in_rect(450, 325, 530, 395)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sky_islands_are_above_clouds_and_have_ore_and_guardian() {
        assert_eq!(SKY_ISLANDS.len(), 4);
        for island in SKY_ISLANDS {
            assert!(island.is_above_clouds(), "{} below clouds", island.id);
            assert!(island.altitude > CLOUD_ALTITUDE);
            assert!(island.radius >= 16);
            assert!(island_reachable_by_glider(&island), "{} no wind", island.id);
            assert!(island_reachable_by_waystone(&island));
            let guardian = sky_mob(island.guardian).expect("guardian row");
            assert_eq!(guardian.kind, SkyMobKind::Guardian);
            assert!(!guardian.drops.is_empty());
            assert!(!island.ruin_name.is_empty());
            assert!(!mining_rule_for_block(themed_block(island.rare_ore, [1, 2, 3]))
                .unwrap()
                .drop
                .is_none());
        }
    }

    #[test]
    fn wind_pushes_gliders_and_falls_from_sky_are_fatal() {
        let current = &WIND_CURRENTS[0];
        let inside = Vec3::new(
            current.center[0] as f32,
            current.center[1] as f32,
            (current.min_y + current.max_y) as f32 / 2.0,
        );
        let push = glider_wind_push(inside);
        assert!(push.z > 0.0, "below target gets lift");
        assert!(push.xy().magnitude() > 0.0, "push toward island");
        assert!(!in_wind_current(Vec3::new(0.0, 0.0, 50.0)));

        let island = &SKY_ISLANDS[0];
        for ground in [0, 40, 120] {
            assert!(sky_fall_is_fatal(island.altitude, ground));
        }
        assert!(!sky_fall_is_fatal(island.altitude, island.altitude - 3));
        assert!(sky_fall_damage(island.altitude) > 100.0);
    }

    #[test]
    fn island_chain_lighthouse_lights_at_night_and_guides() {
        let chain = &ISLAND_CHAINS[0];
        assert!(chain.islands.len() >= 5);
        assert!(chain.islands.iter().any(|i| i.kind == ChainIsleKind::Lighthouse));
        let wreck_isle = chain.islands.iter().find(|i| i.kind == ChainIsleKind::Wreck);
        assert!(wreck_isle.is_some());
        assert!(chain.wreck.cargo_depth > 0);
        assert!(chain.wreck.cargo_count > 0);
        assert!(!lighthouse_lit(12.0));
        assert!(lighthouse_lit(22.0));
        assert!(lighthouse_lit(2.0));
        let sailor = Vec3::new(
            chain.lighthouse.position[0] as f32 + 30.0,
            chain.lighthouse.position[1] as f32,
            10.0,
        );
        assert!(lighthouse_guides(chain, sailor, 23.0));
        assert!(!lighthouse_guides(chain, sailor, 12.0));
        let far = Vec3::new(
            chain.lighthouse.position[0] as f32 + chain.lighthouse.beam_range + 10.0,
            chain.lighthouse.position[1] as f32,
            10.0,
        );
        assert!(!lighthouse_guides(chain, far, 23.0));
    }

    #[test]
    fn each_cave_theme_places_own_blocks_ore_mobs_and_sound() {
        assert_eq!(CAVE_THEMES.len(), 6);
        let themes: std::collections::HashSet<CaveThemeId> =
            CAVE_THEMES.iter().map(|cave| cave.theme).collect();
        assert_eq!(themes.len(), 6);
        let mut loops = std::collections::HashSet::new();
        let mut ores = std::collections::HashSet::new();
        let mut walls = std::collections::HashSet::new();
        for cave in CAVE_THEMES {
            assert!(cave_has_light_source(&cave), "{} no light block", cave.id);
            assert!(glow_for_block(cave.light()).is_some() || cave.light_block == BlockKind::Lava);
            assert!(mining_rule_for_block(cave.wall()).is_some());
            assert!(mining_rule_for_block(cave.ore()).is_some());
            assert_eq!(
                mining_rule_for_block(cave.ore()).unwrap().drop,
                Some(cave.ore_item)
            );
            assert!(loops.insert(cave.ambient_loop));
            assert!(ores.insert(cave.ore_block));
            assert!(walls.insert(cave.wall_block));
            assert!(cave.mobs.len() >= 2);
            for mob in cave.mobs {
                let row = sky_mob(mob).expect("cave mob row");
                assert_eq!(row.kind, SkyMobKind::Cave);
                assert!(!row.drops.is_empty());
            }
        }
        for block in [
            BlockKind::GlowingCrystal,
            BlockKind::GlowingFungus,
        ] {
            assert!(glow_for_block(themed_block(block, [255, 255, 255])).is_some());
        }
    }

    #[test]
    fn mines_have_timber_carts_and_active_crew_with_foreman_job() {
        let abandoned = mine("hollowpick_mine").unwrap();
        let active = mine("deepdelver_mine").unwrap();
        assert!(!abandoned.is_active());
        assert!(active.is_active());
        for m in MINES {
            assert!(mine_has_timber_and_cart(&m));
            assert!(m.radius > 0 && m.depth > 0);
        }
        assert!(abandoned.miners.is_empty() && abandoned.foreman.is_none());
        assert!(!active.miners.is_empty());
        for miner in active.miners {
            let row = sky_mob(miner).unwrap();
            assert_eq!(row.kind, SkyMobKind::Mine);
            assert!(!row.drops.is_empty());
        }
        let foreman = active.foreman.expect("active mine needs a foreman");
        let row = sky_mob(foreman.npc_id).unwrap();
        assert_eq!(row.kind, SkyMobKind::Foreman);
        assert!(!row.drops.is_empty());
        let mut state = ForemanJobState::new();
        assert!(state.deliver(2, &foreman.job).is_none());
        state.accept();
        assert!(state.deliver(2, &foreman.job).is_none());
        let reward = state.deliver(2, &foreman.job).expect("job completes");
        assert_eq!(reward, (foreman.job.reward_item, foreman.job.reward_count));
        assert!(state.completed);
        assert!(state.deliver(4, &foreman.job).is_none());
    }

    #[test]
    fn underground_lake_has_waterfall_and_surface_dungeon_shaft() {
        assert!(!UNDERGROUND_LAKES.is_empty());
        for lake in UNDERGROUND_LAKES {
            assert!(lake.has_waterfall());
            assert!(lake.pool_radius() >= 8);
            assert!(lake.shaft.depth > 10);
            assert!(lake.shaft.shaft_radius >= 1);
            assert!(lake.river_search_radius > 0);
        }
    }

    #[test]
    fn every_new_mob_has_own_drops_and_unique_id() {
        let mut ids = std::collections::HashSet::new();
        for mob in SKY_MOBS {
            assert!(ids.insert(mob.id), "duplicate mob id {}", mob.id);
            assert!(!mob.drops.is_empty(), "{} has no drops", mob.id);
            assert!(mob.entity_config.starts_with("common.entity.sky_caves."));
            assert!(mob.loot_table.starts_with("common.loot_tables.creature.sky_caves."));
        }
        assert_eq!(SKY_MOBS.len(), 18);
    }

    #[test]
    fn region_contains_every_sky_cave_feature() {
        for island in SKY_ISLANDS {
            assert!(region_contains(island.center), "{}", island.id);
            assert!(region_contains(island.waystone_pos), "{}", island.id);
        }
        for chain in ISLAND_CHAINS {
            for isle in chain.islands {
                assert!(region_contains(isle.center), "{}", isle.id);
            }
        }
        for cave in CAVE_THEMES {
            assert!(region_contains(cave.center), "{}", cave.id);
        }
        for m in MINES {
            assert!(region_contains(m.center));
            assert!(region_contains(m.entrance_pos));
        }
        for lake in UNDERGROUND_LAKES {
            assert!(region_contains(lake.center));
            assert!(region_contains(lake.shaft.surface_pos));
        }
    }
}
