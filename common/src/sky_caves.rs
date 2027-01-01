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
        BlockKind::MossLight => (ToolKind::Pick, 2, "common.items.crafting_ing.stones"),
        BlockKind::CrystalLight => (ToolKind::Pick, 2, "common.items.mineral.gem.amethyst"),
        BlockKind::FungalLight => (ToolKind::Pick, 2, "common.items.crafting_ing.stones"),
        BlockKind::IceLight => (ToolKind::Pick, 2, "common.items.mineral.gem.diamond"),
        BlockKind::LavaLight => (ToolKind::Pick, 2, "common.items.crafting_ing.living_embers"),
        BlockKind::AbyssLight => (ToolKind::Pick, 2, "common.items.mineral.ore.cobalt"),
        BlockKind::MineOre => (ToolKind::Pick, 5, "common.items.mineral.ore.iron"),
        BlockKind::CrystalCluster => (ToolKind::Pick, 4, "common.items.mineral.gem.amethyst"),
        BlockKind::MushroomShelf => (ToolKind::Pick, 2, "common.items.crafting_ing.animal_misc.viscous_ooze"),
        BlockKind::IceSpike => (ToolKind::Pick, 3, "common.items.crafting_ing.stones"),
        BlockKind::LavaCrust => (ToolKind::Pick, 3, "common.items.crafting_ing.living_embers"),
        BlockKind::HangingMoss => (ToolKind::Shovel, 2, "common.items.crafting_ing.stones"),
        BlockKind::AbyssPillar => (ToolKind::Pick, 5, "common.items.mineral.ore.cobalt"),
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
        BlockKind::GlowingCrystal | BlockKind::CrystalLight | BlockKind::IceLight => Some(16),
        BlockKind::GlowingFungus | BlockKind::FungalLight => Some(14),
        BlockKind::MossLight => Some(13),
        BlockKind::LavaLight => Some(18),
        BlockKind::AbyssLight => Some(12),
        BlockKind::CrystalCluster => Some(15),
        BlockKind::MushroomShelf => Some(10),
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

pub const SKY_ISLANDS: [SkyIslandDef; 6] = [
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
    SkyIslandDef {
        id: "duskhollow",
        name: "Duskhollow",
        biome: SkyBiome::Storm,
        center: [672, 632],
        radius: 19,
        altitude: 452,
        ruin_name: "Dusk Bell Tower",
        rare_ore: BlockKind::SkyOre,
        rare_ore_item: "common.items.mineral.gem.topaz",
        guardian: "storm_cockatrice",
        waystone_pos: [672, 660],
        wind_current: "duskhollow_updraft",
    },
    SkyIslandDef {
        id: "sunspire",
        name: "Sunspire",
        biome: SkyBiome::Verdant,
        center: [528, 662],
        radius: 18,
        altitude: 440,
        ruin_name: "Sun Ring",
        rare_ore: BlockKind::SkyOre,
        rare_ore_item: "common.items.mineral.gem.topaz",
        guardian: "verde_roc",
        waystone_pos: [528, 678],
        wind_current: "sunspire_updraft",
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

pub const WIND_CURRENTS: [WindCurrentDef; 6] = [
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
    WindCurrentDef {
        id: "duskhollow_updraft",
        center: [686, 632],
        radius: 24,
        min_y: 100,
        max_y: 462,
        target: [672, 632],
        target_y: 452,
        strength: 14.0,
        lift: 9.5,
    },
    WindCurrentDef {
        id: "sunspire_updraft",
        center: [516, 662],
        radius: 24,
        min_y: 100,
        max_y: 450,
        target: [528, 662],
        target_y: 440,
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
        light_block: BlockKind::MossLight,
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
        light_block: BlockKind::CrystalLight,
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
        light_block: BlockKind::FungalLight,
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
        light_block: BlockKind::IceLight,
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
        light_block: BlockKind::LavaLight,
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
        light_block: BlockKind::AbyssLight,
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
    glow_for_block(cave.light()).is_some()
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
    SkyLife,
    Village,
    CaveBoss,
    SkyBoss,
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

pub const SKY_MOBS: [SkyMobDef; 32] = [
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
        id: "sky_whale",
        name: "Cloud Whale",
        kind: SkyMobKind::SkyLife,
        entity_config: "common.entity.sky_caves.sky_whale",
        loot_table: "common.loot_tables.creature.sky_caves.sky_whale",
        level: 18,
        scale: 0.55,
        drops: &[
            ("common.items.crafting_ing.hide.carapace", 4, 8),
            ("common.items.crafting_ing.animal_misc.strong_pincer", 2, 4),
        ],
    },
    SkyMobDef {
        id: "sky_drifter",
        name: "Manta Drifter",
        kind: SkyMobKind::SkyLife,
        entity_config: "common.entity.sky_caves.sky_drifter",
        loot_table: "common.loot_tables.creature.sky_caves.sky_drifter",
        level: 15,
        scale: 0.7,
        drops: &[
            ("common.items.crafting_ing.animal_misc.venom_sac", 1, 3),
            ("common.items.mineral.gem.topaz", 1, 2),
        ],
    },
    SkyMobDef {
        id: "high_skylark",
        name: "High Skylark",
        kind: SkyMobKind::SkyLife,
        entity_config: "common.entity.sky_caves.high_skylark",
        loot_table: "common.loot_tables.creature.sky_caves.high_skylark",
        level: 5,
        scale: 0.65,
        drops: &[
            ("common.items.crafting_ing.animal_misc.feather", 1, 4),
            ("common.items.food.meat.bird_raw", 1, 2),
        ],
    },
    SkyMobDef {
        id: "sky_stalker",
        name: "Sky Stalker",
        kind: SkyMobKind::SkyLife,
        entity_config: "common.entity.sky_caves.sky_stalker",
        loot_table: "common.loot_tables.creature.sky_caves.sky_stalker",
        level: 24,
        scale: 0.9,
        drops: &[
            ("common.items.crafting_ing.animal_misc.strong_pincer", 2, 5),
            ("common.items.mineral.gem.sapphire", 1, 3),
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
    SkyMobDef {
        id: "windwright_sailmaker",
        name: "Mira Sailstitch",
        kind: SkyMobKind::Village,
        entity_config: "common.entity.sky_caves.windwright_sailmaker",
        loot_table: "common.loot_tables.creature.sky_caves.windwright_sailmaker",
        level: 5,
        scale: 1.0,
        drops: &[
            ("common.items.crafting_ing.cloth.linen", 1, 2),
            ("common.items.utility.coins", 5, 12),
        ],
    },
    SkyMobDef {
        id: "windwright_carpenter",
        name: "Corin Beamwright",
        kind: SkyMobKind::Village,
        entity_config: "common.entity.sky_caves.windwright_carpenter",
        loot_table: "common.loot_tables.creature.sky_caves.windwright_carpenter",
        level: 5,
        scale: 1.0,
        drops: &[
            ("common.items.log.wood", 1, 3),
            ("common.items.utility.coins", 5, 12),
        ],
    },
    SkyMobDef {
        id: "windwright_quartermaster",
        name: "Tessa Windvane",
        kind: SkyMobKind::Village,
        entity_config: "common.entity.sky_caves.windwright_quartermaster",
        loot_table: "common.loot_tables.creature.sky_caves.windwright_quartermaster",
        level: 5,
        scale: 1.0,
        drops: &[
            ("common.items.mineral.ingot.iron", 1, 1),
            ("common.items.utility.coins", 8, 16),
        ],
    },
    SkyMobDef {
        id: "windwright_elder",
        name: "Elder Windrose",
        kind: SkyMobKind::Village,
        entity_config: "common.entity.sky_caves.windwright_elder",
        loot_table: "common.loot_tables.creature.sky_caves.windwright_elder",
        level: 8,
        scale: 1.0,
        drops: &[
            ("common.items.utility.coins", 12, 24),
            ("common.items.mineral.gem.topaz", 1, 1),
        ],
    },
    SkyMobDef {
        id: "mossbound_colossus",
        name: "Mossbound Colossus",
        kind: SkyMobKind::CaveBoss,
        entity_config: "common.entity.sky_caves.mossbound_colossus",
        loot_table: "common.loot_tables.creature.sky_caves.mossbound_colossus",
        level: 26,
        scale: 1.8,
        drops: &[
            ("common.items.crafting_ing.animal_misc.colossus_heart", 1, 1),
            ("common.items.mineral.gem.emerald", 2, 4),
        ],
    },
    SkyMobDef {
        id: "rimewarden",
        name: "Rimewarden",
        kind: SkyMobKind::CaveBoss,
        entity_config: "common.entity.sky_caves.rimewarden",
        loot_table: "common.loot_tables.creature.sky_caves.rimewarden",
        level: 28,
        scale: 1.7,
        drops: &[
            ("common.items.crafting_ing.animal_misc.rime_core", 1, 1),
            ("common.items.mineral.gem.diamond", 2, 4),
        ],
    },
    SkyMobDef {
        id: "magma_tyrant",
        name: "Magma Tyrant",
        kind: SkyMobKind::CaveBoss,
        entity_config: "common.entity.sky_caves.magma_tyrant",
        loot_table: "common.loot_tables.creature.sky_caves.magma_tyrant",
        level: 30,
        scale: 1.9,
        drops: &[
            ("common.items.crafting_ing.animal_misc.tyrant_ember", 1, 1),
            ("common.items.mineral.gem.ruby", 2, 4),
        ],
    },
    SkyMobDef {
        id: "windwright_shipwright",
        name: "Doran Keelwright",
        kind: SkyMobKind::Village,
        entity_config: "common.entity.sky_caves.windwright_shipwright",
        loot_table: "common.loot_tables.creature.sky_caves.windwright_shipwright",
        level: 8,
        scale: 1.0,
        drops: &[
            ("common.items.log.wood", 1, 3),
            ("common.items.utility.coins", 8, 16),
        ],
    },
    SkyMobDef {
        id: "dusk_stormcaller",
        name: "Dusk Stormcaller",
        kind: SkyMobKind::SkyBoss,
        entity_config: "common.entity.sky_caves.dusk_stormcaller",
        loot_table: "common.loot_tables.creature.sky_caves.dusk_stormcaller",
        level: 34,
        scale: 1.8,
        drops: &[
            ("common.items.crafting_ing.animal_misc.dusk_storm_heart", 1, 1),
            ("common.items.mineral.gem.topaz", 2, 4),
        ],
    },
    SkyMobDef {
        id: "sunspire_abyss_warden",
        name: "Sunspire Abyss Warden",
        kind: SkyMobKind::SkyBoss,
        entity_config: "common.entity.sky_caves.sunspire_abyss_warden",
        loot_table: "common.loot_tables.creature.sky_caves.sunspire_abyss_warden",
        level: 38,
        scale: 1.9,
        drops: &[
            ("common.items.crafting_ing.animal_misc.sunspire_abyss_eye", 1, 1),
            ("common.items.mineral.gem.diamond", 2, 4),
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

// ---------------------------------------------------------------------------
// Themed cave props, block face textures and per-block drop tables
// ---------------------------------------------------------------------------

/// A themed cave prop: crystal cluster, mushroom shelf, ice spikes, lava crust,
/// hanging moss or abyss pillars.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CavePropKind {
    CrystalCluster,
    MushroomShelf,
    IceSpike,
    LavaCrust,
    HangingMoss,
    AbyssPillar,
}

impl CavePropKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::CrystalCluster => "crystal_cluster",
            Self::MushroomShelf => "mushroom_shelf",
            Self::IceSpike => "ice_spike",
            Self::LavaCrust => "lava_crust",
            Self::HangingMoss => "hanging_moss",
            Self::AbyssPillar => "abyss_pillar",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::CrystalCluster => "Crystal Cluster",
            Self::MushroomShelf => "Mushroom Shelf",
            Self::IceSpike => "Ice Spike",
            Self::LavaCrust => "Lava Crust",
            Self::HangingMoss => "Hanging Moss",
            Self::AbyssPillar => "Abyss Pillar",
        }
    }

    pub fn block(self) -> BlockKind {
        match self {
            Self::CrystalCluster => BlockKind::CrystalCluster,
            Self::MushroomShelf => BlockKind::MushroomShelf,
            Self::IceSpike => BlockKind::IceSpike,
            Self::LavaCrust => BlockKind::LavaCrust,
            Self::HangingMoss => BlockKind::HangingMoss,
            Self::AbyssPillar => BlockKind::AbyssPillar,
        }
    }
}

/// One prop for each cave theme.
#[derive(Clone, Copy, Debug)]
pub struct CavePropDef {
    pub cave_id: &'static str,
    pub theme: CaveThemeId,
    pub prop: CavePropKind,
    pub drop_item: &'static str,
    pub drop_count: u32,
}

pub const CAVE_PROPS: [CavePropDef; 6] = [
    CavePropDef {
        cave_id: "moss_cave",
        theme: CaveThemeId::Moss,
        prop: CavePropKind::HangingMoss,
        drop_item: "common.items.crafting_ing.stones",
        drop_count: 2,
    },
    CavePropDef {
        cave_id: "crystal_cave",
        theme: CaveThemeId::Crystal,
        prop: CavePropKind::CrystalCluster,
        drop_item: "common.items.mineral.gem.amethyst",
        drop_count: 2,
    },
    CavePropDef {
        cave_id: "fungal_glow_cave",
        theme: CaveThemeId::FungalGlow,
        prop: CavePropKind::MushroomShelf,
        drop_item: "common.items.crafting_ing.animal_misc.viscous_ooze",
        drop_count: 2,
    },
    CavePropDef {
        cave_id: "ice_cave",
        theme: CaveThemeId::Ice,
        prop: CavePropKind::IceSpike,
        drop_item: "common.items.crafting_ing.stones",
        drop_count: 2,
    },
    CavePropDef {
        cave_id: "lava_cave",
        theme: CaveThemeId::Lava,
        prop: CavePropKind::LavaCrust,
        drop_item: "common.items.crafting_ing.living_embers",
        drop_count: 2,
    },
    CavePropDef {
        cave_id: "deep_abyss_cave",
        theme: CaveThemeId::DeepAbyss,
        prop: CavePropKind::AbyssPillar,
        drop_item: "common.items.mineral.ore.cobalt",
        drop_count: 2,
    },
];

pub fn cave_prop(cave_id: &str) -> Option<&'static CavePropDef> {
    CAVE_PROPS.iter().find(|prop| prop.cave_id == cave_id)
}

/// Own drop table for every sky and cave block: (drop item, minimum, maximum).
/// Themed stone, light blocks, ore, props and mine blocks all have a row.
pub fn block_drop_table(kind: BlockKind) -> Option<(&'static str, u32, u32)> {
    Some(match kind {
        BlockKind::SkyStone => ("common.items.crafting_ing.stones", 1, 2),
        BlockKind::MossStone => ("common.items.blocks.earth", 1, 1),
        BlockKind::CrystalStone => ("common.items.crafting_ing.stones", 1, 2),
        BlockKind::FungalStone => ("common.items.blocks.earth", 1, 1),
        BlockKind::IceStone => ("common.items.blocks.ice", 1, 1),
        BlockKind::LavaStone => ("common.items.crafting_ing.stones", 1, 2),
        BlockKind::AbyssStone => ("common.items.crafting_ing.stones", 1, 2),
        BlockKind::MossLight => ("common.items.crafting_ing.stones", 1, 1),
        BlockKind::CrystalLight => ("common.items.mineral.gem.amethyst", 1, 1),
        BlockKind::FungalLight => ("common.items.crafting_ing.stones", 1, 1),
        BlockKind::IceLight => ("common.items.mineral.gem.diamond", 1, 1),
        BlockKind::LavaLight => ("common.items.crafting_ing.living_embers", 1, 2),
        BlockKind::AbyssLight => ("common.items.mineral.ore.cobalt", 1, 1),
        BlockKind::GlowingCrystal => ("common.items.mineral.gem.amethyst", 1, 1),
        BlockKind::GlowingFungus => ("common.items.crafting_ing.stones", 1, 1),
        BlockKind::SkyOre => ("common.items.mineral.gem.topaz", 1, 2),
        BlockKind::MossOre => ("common.items.mineral.ore.coal", 1, 3),
        BlockKind::CrystalOre => ("common.items.mineral.gem.amethyst", 1, 2),
        BlockKind::FungalOre => ("common.items.mineral.ore.iron", 1, 3),
        BlockKind::IceOre => ("common.items.mineral.gem.diamond", 1, 1),
        BlockKind::LavaOre => ("common.items.mineral.gem.ruby", 1, 1),
        BlockKind::AbyssOre => ("common.items.mineral.ore.cobalt", 1, 2),
        BlockKind::CrystalCluster => ("common.items.mineral.gem.amethyst", 1, 3),
        BlockKind::MushroomShelf => ("common.items.crafting_ing.animal_misc.viscous_ooze", 1, 2),
        BlockKind::IceSpike => ("common.items.crafting_ing.stones", 1, 2),
        BlockKind::LavaCrust => ("common.items.crafting_ing.living_embers", 1, 3),
        BlockKind::HangingMoss => ("common.items.crafting_ing.stones", 1, 2),
        BlockKind::AbyssPillar => ("common.items.mineral.ore.cobalt", 1, 2),
        BlockKind::MineOre => ("common.items.mineral.ore.iron", 1, 3),
        BlockKind::MineRail => ("common.items.log.wood", 1, 1),
        BlockKind::Minecart => ("common.items.log.wood", 1, 2),
        _ => return None,
    })
}

/// One textured block face set: id, block kind and texture files.
#[derive(Clone, Copy, Debug)]
pub struct SkyBlockArtDef {
    pub kind: BlockKind,
    pub id: &'static str,
}

/// All sky and cave blocks that have their own face textures: six theme
/// stones, six theme light blocks, six theme ores, six theme props, sky rock,
/// sky ore and mine ore.
pub const SKY_BLOCK_ART: [SkyBlockArtDef; 27] = [
    SkyBlockArtDef { kind: BlockKind::MossStone, id: "moss_stone" },
    SkyBlockArtDef { kind: BlockKind::CrystalStone, id: "crystal_stone" },
    SkyBlockArtDef { kind: BlockKind::FungalStone, id: "fungal_stone" },
    SkyBlockArtDef { kind: BlockKind::IceStone, id: "ice_stone" },
    SkyBlockArtDef { kind: BlockKind::LavaStone, id: "lava_stone" },
    SkyBlockArtDef { kind: BlockKind::AbyssStone, id: "abyss_stone" },
    SkyBlockArtDef { kind: BlockKind::MossLight, id: "moss_light" },
    SkyBlockArtDef { kind: BlockKind::CrystalLight, id: "crystal_light" },
    SkyBlockArtDef { kind: BlockKind::FungalLight, id: "fungal_light" },
    SkyBlockArtDef { kind: BlockKind::IceLight, id: "ice_light" },
    SkyBlockArtDef { kind: BlockKind::LavaLight, id: "lava_light" },
    SkyBlockArtDef { kind: BlockKind::AbyssLight, id: "abyss_light" },
    SkyBlockArtDef { kind: BlockKind::MossOre, id: "moss_ore" },
    SkyBlockArtDef { kind: BlockKind::CrystalOre, id: "crystal_ore" },
    SkyBlockArtDef { kind: BlockKind::FungalOre, id: "fungal_ore" },
    SkyBlockArtDef { kind: BlockKind::IceOre, id: "ice_ore" },
    SkyBlockArtDef { kind: BlockKind::LavaOre, id: "lava_ore" },
    SkyBlockArtDef { kind: BlockKind::AbyssOre, id: "abyss_ore" },
    SkyBlockArtDef { kind: BlockKind::CrystalCluster, id: "crystal_cluster" },
    SkyBlockArtDef { kind: BlockKind::MushroomShelf, id: "mushroom_shelf" },
    SkyBlockArtDef { kind: BlockKind::IceSpike, id: "ice_spike" },
    SkyBlockArtDef { kind: BlockKind::LavaCrust, id: "lava_crust" },
    SkyBlockArtDef { kind: BlockKind::HangingMoss, id: "hanging_moss" },
    SkyBlockArtDef { kind: BlockKind::AbyssPillar, id: "abyss_pillar" },
    SkyBlockArtDef { kind: BlockKind::SkyStone, id: "sky_stone" },
    SkyBlockArtDef { kind: BlockKind::SkyOre, id: "sky_ore" },
    SkyBlockArtDef { kind: BlockKind::MineOre, id: "mine_ore" },
];

pub fn sky_block_art(id: &str) -> Option<&'static SkyBlockArtDef> {
    SKY_BLOCK_ART.iter().find(|art| art.id == id)
}

/// Relative texture path for one block face: face is "top" or "side", map is
/// "albedo", "normal" or "roughness".
pub fn sky_block_face_path(id: &str, face: &str, map: &str) -> String {
    format!("assets/voxygen/texture/sky_caves/{id}_{face}_{map}.png")
}

// ---------------------------------------------------------------------------
// Island content: shrines, floating ruins, void waterfalls, hanging gardens,
// nests and bridges between islands
// ---------------------------------------------------------------------------

/// Extra structure placed on or around a sky island.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IslandFeatureKind {
    Shrine,
    FloatingRuin,
    VoidWaterfall,
    HangingGarden,
    Nest,
    WindwrightVillage,
    DungeonEntrance,
    TreasureCache,
    AirshipDock,
}

impl IslandFeatureKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::Shrine => "shrine",
            Self::FloatingRuin => "floating_ruin",
            Self::VoidWaterfall => "void_waterfall",
            Self::HangingGarden => "hanging_garden",
            Self::Nest => "nest",
            Self::WindwrightVillage => "windwright_village",
            Self::DungeonEntrance => "dungeon_entrance",
            Self::TreasureCache => "treasure_cache",
            Self::AirshipDock => "airship_dock",
        }
    }
}

/// A blessing offered at an island shrine.
#[derive(Clone, Copy, Debug)]
pub struct BlessingDef {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// How long the blessing lasts in seconds.
    pub duration_secs: u32,
    /// Extra damage multiplier for the blessed player (0.15 = +15%).
    pub damage_bonus: f32,
    /// Extra movement speed multiplier for the blessed player.
    pub speed_bonus: f32,
}

pub const BLESSINGS: [BlessingDef; 4] = [
    BlessingDef {
        id: "blessing_of_leaves",
        name: "Blessing of Leaves",
        description: "The wind carries you and your wounds close for a time.",
        duration_secs: 600,
        damage_bonus: 0.05,
        speed_bonus: 0.15,
    },
    BlessingDef {
        id: "blessing_of_shards",
        name: "Blessing of Shards",
        description: "Your strikes bite deeper while the crystal light holds.",
        duration_secs: 600,
        damage_bonus: 0.15,
        speed_bonus: 0.05,
    },
    BlessingDef {
        id: "blessing_of_storms",
        name: "Blessing of Storms",
        description: "Thunder lends speed to your feet and force to your blows.",
        duration_secs: 600,
        damage_bonus: 0.10,
        speed_bonus: 0.10,
    },
    BlessingDef {
        id: "blessing_of_embers",
        name: "Blessing of Embers",
        description: "Warm embers shield you from the cold of the high sky.",
        duration_secs: 600,
        damage_bonus: 0.12,
        speed_bonus: 0.03,
    },
];

/// The blessing offered by an island shrine, chosen by the island biome.
pub fn island_blessing(island: &SkyIslandDef) -> &'static BlessingDef {
    match island.biome {
        SkyBiome::Verdant => &BLESSINGS[0],
        SkyBiome::Crystal => &BLESSINGS[1],
        SkyBiome::Storm => &BLESSINGS[2],
        SkyBiome::Ashen => &BLESSINGS[3],
    }
}

/// One placed feature of a sky island. Offsets are relative to the island
/// centre in world blocks.
#[derive(Clone, Copy, Debug)]
pub struct IslandFeatureDef {
    pub id: &'static str,
    pub island: &'static str,
    pub kind: IslandFeatureKind,
    pub name: &'static str,
    pub offset: [i32; 2],
    /// Half-width or radius of the feature in blocks.
    pub size: i32,
    /// Loot item for ruins and nests.
    pub loot_item: &'static str,
    /// Loot stack count (0 for features with no loot).
    pub loot_count: u32,
}

/// Every island has a shrine, a floating ruin, a void waterfall, a hanging
/// garden and a sky creature nest.
pub const ISLAND_FEATURES: [IslandFeatureDef; 49] = [
    IslandFeatureDef {
        id: "aerie_verde_shrine",
        island: "aerie_verde",
        kind: IslandFeatureKind::Shrine,
        name: "Shrine of Leaves",
        offset: [0, -6],
        size: 3,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "aerie_verde_ruin",
        island: "aerie_verde",
        kind: IslandFeatureKind::FloatingRuin,
        name: "Windward Outlier",
        offset: [28, -8],
        size: 4,
        loot_item: "common.items.mineral.gem.topaz",
        loot_count: 3,
    },
    IslandFeatureDef {
        id: "aerie_verde_fall",
        island: "aerie_verde",
        kind: IslandFeatureKind::VoidWaterfall,
        name: "Leaping Fall",
        offset: [-10, 0],
        size: 2,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "aerie_verde_garden",
        island: "aerie_verde",
        kind: IslandFeatureKind::HangingGarden,
        name: "Hanging Garden",
        offset: [10, 6],
        size: 5,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "aerie_verde_nest",
        island: "aerie_verde",
        kind: IslandFeatureKind::Nest,
        name: "Skylark Nest",
        offset: [4, 9],
        size: 2,
        loot_item: "common.items.crafting_ing.animal_misc.feather",
        loot_count: 4,
    },
    IslandFeatureDef {
        id: "glass_crown_shrine",
        island: "glass_crown",
        kind: IslandFeatureKind::Shrine,
        name: "Shrine of Shards",
        offset: [0, -5],
        size: 3,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "glass_crown_ruin",
        island: "glass_crown",
        kind: IslandFeatureKind::FloatingRuin,
        name: "Shardglass Outlier",
        offset: [26, 6],
        size: 4,
        loot_item: "common.items.mineral.gem.amethyst",
        loot_count: 3,
    },
    IslandFeatureDef {
        id: "glass_crown_fall",
        island: "glass_crown",
        kind: IslandFeatureKind::VoidWaterfall,
        name: "Glass Fall",
        offset: [9, 0],
        size: 2,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "glass_crown_garden",
        island: "glass_crown",
        kind: IslandFeatureKind::HangingGarden,
        name: "Crystal Garden",
        offset: [-8, 8],
        size: 5,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "glass_crown_nest",
        island: "glass_crown",
        kind: IslandFeatureKind::Nest,
        name: "Manta Nest",
        offset: [-10, -6],
        size: 2,
        loot_item: "common.items.crafting_ing.hide.carapace",
        loot_count: 2,
    },
    IslandFeatureDef {
        id: "stormspire_shrine",
        island: "stormspire",
        kind: IslandFeatureKind::Shrine,
        name: "Shrine of Storms",
        offset: [0, -5],
        size: 3,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "stormspire_ruin",
        island: "stormspire",
        kind: IslandFeatureKind::FloatingRuin,
        name: "Thunderwatch Outlier",
        offset: [-26, 4],
        size: 4,
        loot_item: "common.items.mineral.gem.emerald",
        loot_count: 3,
    },
    IslandFeatureDef {
        id: "stormspire_fall",
        island: "stormspire",
        kind: IslandFeatureKind::VoidWaterfall,
        name: "Storm Fall",
        offset: [0, 10],
        size: 2,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "stormspire_garden",
        island: "stormspire",
        kind: IslandFeatureKind::HangingGarden,
        name: "Storm Garden",
        offset: [8, -6],
        size: 5,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "stormspire_nest",
        island: "stormspire",
        kind: IslandFeatureKind::Nest,
        name: "Cockatrice Nest",
        offset: [-7, -8],
        size: 2,
        loot_item: "common.items.crafting_ing.animal_misc.feather",
        loot_count: 4,
    },
    IslandFeatureDef {
        id: "cinderfloat_shrine",
        island: "cinderfloat",
        kind: IslandFeatureKind::Shrine,
        name: "Shrine of Embers",
        offset: [0, -5],
        size: 3,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "cinderfloat_ruin",
        island: "cinderfloat",
        kind: IslandFeatureKind::FloatingRuin,
        name: "Cinder Outlier",
        offset: [26, 4],
        size: 4,
        loot_item: "common.items.mineral.gem.ruby",
        loot_count: 3,
    },
    IslandFeatureDef {
        id: "cinderfloat_fall",
        island: "cinderfloat",
        kind: IslandFeatureKind::VoidWaterfall,
        name: "Ember Fall",
        offset: [0, 9],
        size: 2,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "cinderfloat_garden",
        island: "cinderfloat",
        kind: IslandFeatureKind::HangingGarden,
        name: "Ember Garden",
        offset: [-9, -4],
        size: 5,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "cinderfloat_nest",
        island: "cinderfloat",
        kind: IslandFeatureKind::Nest,
        name: "Ember Nest",
        offset: [6, 8],
        size: 2,
        loot_item: "common.items.crafting_ing.living_embers",
        loot_count: 2,
    },
    IslandFeatureDef {
        id: "aerie_verde_village",
        island: "aerie_verde",
        kind: IslandFeatureKind::WindwrightVillage,
        name: "Windwright Village",
        offset: [-10, 12],
        size: 6,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "aerie_verde_dungeon",
        island: "aerie_verde",
        kind: IslandFeatureKind::DungeonEntrance,
        name: "Windward Vault",
        offset: [12, -12],
        size: 5,
        loot_item: "common.items.mineral.gem.topaz",
        loot_count: 3,
    },
    IslandFeatureDef {
        id: "aerie_verde_cache",
        island: "aerie_verde",
        kind: IslandFeatureKind::TreasureCache,
        name: "Breeze Cache",
        offset: [-8, -14],
        size: 4,
        loot_item: "common.items.mineral.gem.diamond",
        loot_count: 5,
    },
    IslandFeatureDef {
        id: "glass_crown_village",
        island: "glass_crown",
        kind: IslandFeatureKind::WindwrightVillage,
        name: "Shardwright Village",
        offset: [-4, 13],
        size: 6,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "glass_crown_dungeon",
        island: "glass_crown",
        kind: IslandFeatureKind::DungeonEntrance,
        name: "Glass Sunk Hall",
        offset: [12, -10],
        size: 5,
        loot_item: "common.items.mineral.gem.amethyst",
        loot_count: 3,
    },
    IslandFeatureDef {
        id: "glass_crown_cache",
        island: "glass_crown",
        kind: IslandFeatureKind::TreasureCache,
        name: "Gale Cache",
        offset: [8, 12],
        size: 4,
        loot_item: "common.items.mineral.gem.diamond",
        loot_count: 5,
    },
    IslandFeatureDef {
        id: "stormspire_village",
        island: "stormspire",
        kind: IslandFeatureKind::WindwrightVillage,
        name: "Stormwright Village",
        offset: [-12, 6],
        size: 6,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "stormspire_dungeon",
        island: "stormspire",
        kind: IslandFeatureKind::DungeonEntrance,
        name: "Thunder Deep",
        offset: [11, 10],
        size: 5,
        loot_item: "common.items.mineral.gem.emerald",
        loot_count: 3,
    },
    IslandFeatureDef {
        id: "stormspire_cache",
        island: "stormspire",
        kind: IslandFeatureKind::TreasureCache,
        name: "Eye Cache",
        offset: [-9, 11],
        size: 4,
        loot_item: "common.items.mineral.gem.diamond",
        loot_count: 5,
    },
    IslandFeatureDef {
        id: "cinderfloat_village",
        island: "cinderfloat",
        kind: IslandFeatureKind::WindwrightVillage,
        name: "Cinderwright Village",
        offset: [-2, 13],
        size: 6,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "cinderfloat_dungeon",
        island: "cinderfloat",
        kind: IslandFeatureKind::DungeonEntrance,
        name: "Emberhold Hall",
        offset: [13, -8],
        size: 5,
        loot_item: "common.items.mineral.gem.ruby",
        loot_count: 3,
    },
    IslandFeatureDef {
        id: "cinderfloat_cache",
        island: "cinderfloat",
        kind: IslandFeatureKind::TreasureCache,
        name: "Ember Cache",
        offset: [-12, -9],
        size: 4,
        loot_item: "common.items.mineral.gem.diamond",
        loot_count: 5,
    },
    IslandFeatureDef {
        id: "duskhollow_shrine",
        island: "duskhollow",
        kind: IslandFeatureKind::Shrine,
        name: "Shrine of Dusk",
        offset: [0, -5],
        size: 3,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "duskhollow_ruin",
        island: "duskhollow",
        kind: IslandFeatureKind::FloatingRuin,
        name: "Dusk Bell Outlier",
        offset: [20, 12],
        size: 4,
        loot_item: "common.items.mineral.gem.sapphire",
        loot_count: 3,
    },
    IslandFeatureDef {
        id: "duskhollow_fall",
        island: "duskhollow",
        kind: IslandFeatureKind::VoidWaterfall,
        name: "Dusk Fall",
        offset: [-10, 0],
        size: 2,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "duskhollow_garden",
        island: "duskhollow",
        kind: IslandFeatureKind::HangingGarden,
        name: "Dusk Garden",
        offset: [-5, -12],
        size: 5,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "duskhollow_nest",
        island: "duskhollow",
        kind: IslandFeatureKind::Nest,
        name: "Cockatrice Nest",
        offset: [2, 11],
        size: 2,
        loot_item: "common.items.crafting_ing.animal_misc.feather",
        loot_count: 4,
    },
    IslandFeatureDef {
        id: "duskhollow_village",
        island: "duskhollow",
        kind: IslandFeatureKind::WindwrightVillage,
        name: "Duskwright Village",
        offset: [-7, 10],
        size: 6,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "duskhollow_dungeon",
        island: "duskhollow",
        kind: IslandFeatureKind::DungeonEntrance,
        name: "Dusk Deep",
        offset: [8, -10],
        size: 5,
        loot_item: "common.items.mineral.gem.sapphire",
        loot_count: 3,
    },
    IslandFeatureDef {
        id: "duskhollow_cache",
        island: "duskhollow",
        kind: IslandFeatureKind::TreasureCache,
        name: "Dusk Cache",
        offset: [10, 8],
        size: 4,
        loot_item: "common.items.mineral.gem.diamond",
        loot_count: 5,
    },
    IslandFeatureDef {
        id: "duskhollow_dock",
        island: "duskhollow",
        kind: IslandFeatureKind::AirshipDock,
        name: "Merchant Airship Dock",
        offset: [-13, 4],
        size: 5,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "sunspire_shrine",
        island: "sunspire",
        kind: IslandFeatureKind::Shrine,
        name: "Shrine of the Sun",
        offset: [0, -5],
        size: 3,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "sunspire_ruin",
        island: "sunspire",
        kind: IslandFeatureKind::FloatingRuin,
        name: "Sun Ring Outlier",
        offset: [21, -10],
        size: 4,
        loot_item: "common.items.mineral.gem.topaz",
        loot_count: 3,
    },
    IslandFeatureDef {
        id: "sunspire_fall",
        island: "sunspire",
        kind: IslandFeatureKind::VoidWaterfall,
        name: "Sun Fall",
        offset: [11, 0],
        size: 2,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "sunspire_garden",
        island: "sunspire",
        kind: IslandFeatureKind::HangingGarden,
        name: "Sun Garden",
        offset: [8, -7],
        size: 5,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "sunspire_nest",
        island: "sunspire",
        kind: IslandFeatureKind::Nest,
        name: "Roc Nest",
        offset: [0, 11],
        size: 2,
        loot_item: "common.items.crafting_ing.animal_misc.feather",
        loot_count: 4,
    },
    IslandFeatureDef {
        id: "sunspire_village",
        island: "sunspire",
        kind: IslandFeatureKind::WindwrightVillage,
        name: "Sunwright Village",
        offset: [8, 7],
        size: 6,
        loot_item: "",
        loot_count: 0,
    },
    IslandFeatureDef {
        id: "sunspire_dungeon",
        island: "sunspire",
        kind: IslandFeatureKind::DungeonEntrance,
        name: "Sunhold Hall",
        offset: [-9, -7],
        size: 5,
        loot_item: "common.items.mineral.gem.topaz",
        loot_count: 3,
    },
    IslandFeatureDef {
        id: "sunspire_cache",
        island: "sunspire",
        kind: IslandFeatureKind::TreasureCache,
        name: "Sun Cache",
        offset: [-9, 8],
        size: 4,
        loot_item: "common.items.mineral.gem.diamond",
        loot_count: 5,
    },
];

pub fn island_features(island_id: &str) -> impl Iterator<Item = &'static IslandFeatureDef> + '_ {
    ISLAND_FEATURES.iter().filter(move |f| f.island == island_id)
}

/// World column of an island feature.
pub fn feature_pos(island: &SkyIslandDef, feature: &IslandFeatureDef) -> [i32; 2] {
    [
        island.center[0] + feature.offset[0],
        island.center[1] + feature.offset[1],
    ]
}

/// Where a feature must sit relative to its island:
/// shrine, garden and nest on the island top, void waterfall on the rim,
/// floating ruin in the air outside the island edge.
pub fn feature_placement_ok(island: &SkyIslandDef, feature: &IslandFeatureDef) -> bool {
    let dx = feature.offset[0] as f32;
    let dy = feature.offset[1] as f32;
    let dist = (dx * dx + dy * dy).sqrt();
    match feature.kind {
        IslandFeatureKind::Shrine
        | IslandFeatureKind::HangingGarden
        | IslandFeatureKind::Nest
        | IslandFeatureKind::WindwrightVillage
        | IslandFeatureKind::DungeonEntrance
        | IslandFeatureKind::TreasureCache
        | IslandFeatureKind::AirshipDock => dist <= island.radius as f32 * 0.85,
        IslandFeatureKind::VoidWaterfall => {
            dist >= island.radius as f32 * 0.45 && dist <= island.radius as f32 + 2.0
        },
        IslandFeatureKind::FloatingRuin => dist > island.radius as f32 + 4.0,
    }
}

/// A bridge between two sky islands.
#[derive(Clone, Copy, Debug)]
pub struct SkyBridgeDef {
    pub id: &'static str,
    pub from: &'static str,
    pub to: &'static str,
    /// Half-width of the bridge deck in blocks.
    pub half_width: i32,
}

pub const SKY_BRIDGES: [SkyBridgeDef; 5] = [
    SkyBridgeDef {
        id: "verde_crown_bridge",
        from: "aerie_verde",
        to: "glass_crown",
        half_width: 1,
    },
    SkyBridgeDef {
        id: "crown_storm_bridge",
        from: "glass_crown",
        to: "stormspire",
        half_width: 1,
    },
    SkyBridgeDef {
        id: "verde_cinder_bridge",
        from: "aerie_verde",
        to: "cinderfloat",
        half_width: 1,
    },
    SkyBridgeDef {
        id: "storm_dusk_bridge",
        from: "stormspire",
        to: "duskhollow",
        half_width: 1,
    },
    SkyBridgeDef {
        id: "cinder_sun_bridge",
        from: "cinderfloat",
        to: "sunspire",
        half_width: 1,
    },
];

/// Height of the bridge deck between two islands. The deck sits at the lower
/// island top; the higher island end has steps down.
pub fn bridge_deck_y(from: &SkyIslandDef, to: &SkyIslandDef) -> i32 {
    from.altitude.min(to.altitude)
}

/// True when a bridge needs steps at one end (the islands are at different heights).
pub fn bridge_has_steps(from: &SkyIslandDef, to: &SkyIslandDef) -> bool {
    from.altitude != to.altitude
}

/// Maximum horizontal gap two islands can have so a glider can cross between
/// them, and the maximum height difference.
pub const ISLAND_GLIDE_LINK_RANGE: f32 = 110.0;
pub const ISLAND_GLIDE_LINK_HEIGHT: i32 = 60;

/// True when a player can glide directly from one island to the other.
pub fn islands_glide_linked(a: &SkyIslandDef, b: &SkyIslandDef) -> bool {
    let dx = (a.center[0] - b.center[0]) as f32;
    let dy = (a.center[1] - b.center[1]) as f32;
    let gap = (dx * dx + dy * dy).sqrt() - a.radius as f32 - b.radius as f32;
    gap <= ISLAND_GLIDE_LINK_RANGE
        && (a.altitude - b.altitude).abs() <= ISLAND_GLIDE_LINK_HEIGHT
        && a.is_above_clouds()
        && b.is_above_clouds()
}

/// True when at least three islands exist above the clouds for any seed.
pub fn sky_islands_per_seed(_seed: u32) -> usize { SKY_ISLANDS.len() }

// ---------------------------------------------------------------------------
// Sky life: cloud whales, manta drifters, high bird flocks and the predator
// that hunts gliders
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SkyLifeRole {
    Drifter,
    Flock,
    Predator,
}

#[derive(Clone, Copy, Debug)]
pub struct SkyLifeRule {
    pub mob_id: &'static str,
    pub role: SkyLifeRole,
    /// Height above the island top where the creature flies.
    pub height_offset: i32,
    /// Horizontal ring radius around the island centre.
    pub ring_radius: i32,
    /// Group size range for flocks (1..=1 for single creatures).
    pub flock_min: u32,
    pub flock_max: u32,
    /// The predator dives at gliders in range.
    pub hunts_gliders: bool,
    /// Own looping call sound in `assets/voxygen/audio/sfx/ambient/`.
    pub sound: &'static str,
}

pub const SKY_LIFE_RULES: [SkyLifeRule; 4] = [
    SkyLifeRule {
        mob_id: "sky_whale",
        role: SkyLifeRole::Drifter,
        height_offset: 16,
        ring_radius: 12,
        flock_min: 1,
        flock_max: 1,
        hunts_gliders: false,
        sound: "voxygen.audio.sfx.ambient.sky_whale_call",
    },
    SkyLifeRule {
        mob_id: "sky_drifter",
        role: SkyLifeRole::Drifter,
        height_offset: 9,
        ring_radius: 8,
        flock_min: 2,
        flock_max: 3,
        hunts_gliders: false,
        sound: "voxygen.audio.sfx.ambient.sky_drifter_hum",
    },
    SkyLifeRule {
        mob_id: "high_skylark",
        role: SkyLifeRole::Flock,
        height_offset: 6,
        ring_radius: 6,
        flock_min: 5,
        flock_max: 8,
        hunts_gliders: false,
        sound: "voxygen.audio.sfx.ambient.high_birds_flock",
    },
    SkyLifeRule {
        mob_id: "sky_stalker",
        role: SkyLifeRole::Predator,
        height_offset: 11,
        ring_radius: 14,
        flock_min: 1,
        flock_max: 1,
        hunts_gliders: true,
        sound: "voxygen.audio.sfx.ambient.sky_predator_cry",
    },
];

pub fn sky_life_rule(mob_id: &str) -> Option<&'static SkyLifeRule> {
    SKY_LIFE_RULES.iter().find(|rule| rule.mob_id == mob_id)
}

/// Distance at which the sky predator starts to hunt a glider, and the closest
/// range it still dives at.
pub const SKY_PREDATOR_HUNT_RANGE: f32 = 56.0;
pub const SKY_PREDATOR_MIN_RANGE: f32 = 4.0;

/// True when the sky life rule reacts to a glider at `glider_pos`:
/// the predator dives at gliders above the clouds within its hunt range.
pub fn sky_life_hunts_glider(
    rule: &SkyLifeRule,
    mob_pos: Vec3<f32>,
    glider_pos: Vec3<f32>,
) -> bool {
    if !rule.hunts_gliders || glider_pos.z < CLOUD_ALTITUDE as f32 {
        return false;
    }
    let d = mob_pos.distance(glider_pos);
    d >= SKY_PREDATOR_MIN_RANGE && d <= SKY_PREDATOR_HUNT_RANGE
}

/// Target height of a sky life creature above an island.
pub fn sky_life_height(island: &SkyIslandDef, rule: &SkyLifeRule) -> i32 {
    island.altitude + rule.height_offset
}

// ---------------------------------------------------------------------------
// Cave water: flooded lower levels and ceiling waterfalls
// ---------------------------------------------------------------------------

/// True when a cave theme has water: flooded lower level and ceiling waterfall.
pub fn cave_theme_is_wet(theme: CaveThemeId) -> bool {
    matches!(
        theme,
        CaveThemeId::Moss
            | CaveThemeId::FungalGlow
            | CaveThemeId::Ice
            | CaveThemeId::DeepAbyss
    )
}

/// Depth of the flooded lower basin in a wet cave, in blocks.
pub const CAVE_FLOOD_DEPTH: i32 = 2;

/// Radius of the flooded lower basin in a wet cave.
pub const CAVE_FLOOD_RADIUS: i32 = 5;

/// Floor height of the flooded lower level, below the cave floor.
pub fn cave_flood_floor(floor_y: i32) -> i32 { floor_y - CAVE_FLOOD_DEPTH }

/// Water surface height of the flooded lower level: at the cave floor, so the
/// lower level is flooded and the rest of the cave stays dry.
pub fn cave_flood_level(floor_y: i32) -> i32 { floor_y }

/// A waterfall that drops from a cave ceiling into the cave floor or basin.
#[derive(Clone, Copy, Debug)]
pub struct CeilingWaterfallDef {
    pub id: &'static str,
    pub cave_id: &'static str,
    /// Offset from the cave centre.
    pub offset: [i32; 2],
    pub radius: i32,
}

pub const CEILING_WATERFALLS: [CeilingWaterfallDef; 4] = [
    CeilingWaterfallDef {
        id: "moss_ceiling_fall",
        cave_id: "moss_cave",
        offset: [4, 0],
        radius: 1,
    },
    CeilingWaterfallDef {
        id: "fungal_ceiling_fall",
        cave_id: "fungal_glow_cave",
        offset: [-4, 0],
        radius: 1,
    },
    CeilingWaterfallDef {
        id: "ice_ceiling_fall",
        cave_id: "ice_cave",
        offset: [0, 4],
        radius: 1,
    },
    CeilingWaterfallDef {
        id: "abyss_ceiling_fall",
        cave_id: "deep_abyss_cave",
        offset: [0, -4],
        radius: 1,
    },
];

pub fn ceiling_waterfall_for_cave(cave_id: &str) -> Option<&'static CeilingWaterfallDef> {
    CEILING_WATERFALLS.iter().find(|fall| fall.cave_id == cave_id)
}

/// A cave theme has a waterfall only when the theme is wet and a waterfall row
/// exists for the cave.
pub fn cave_has_ceiling_waterfall(cave: &CaveThemeDef) -> bool {
    cave_theme_is_wet(cave.theme) && ceiling_waterfall_for_cave(cave.id).is_some()
}

/// Depth of an underground lake at offset `(dx, dy)` from the centre: deepest in
/// the middle, shallow at the shoreline, zero outside the pool.
pub fn lake_depth_at(lake: &UndergroundLakeDef, dx: i32, dy: i32) -> i32 {
    let radius = lake.pool_radius() as f32;
    let dist = ((dx * dx + dy * dy) as f32).sqrt();
    if dist > radius {
        return 0;
    }
    let max_depth = (lake.water_depth / 3).clamp(4, 10);
    let t = 1.0 - dist / radius;
    ((t * max_depth as f32).ceil() as i32).clamp(1, max_depth)
}

/// Width of the shoreline ring of an underground lake.
pub const LAKE_SHORE_WIDTH: i32 = 3;

/// True when `(dx, dy)` is on the shoreline (just outside the water surface).
pub fn lake_is_shore(lake: &UndergroundLakeDef, dx: i32, dy: i32) -> bool {
    let radius = lake.pool_radius() as f32;
    let dist = ((dx * dx + dy * dy) as f32).sqrt();
    dist > radius - LAKE_SHORE_WIDTH as f32 && dist <= radius
}

/// Water current at a lake position: a slow swirl toward the lake centre and
/// the waterfall column. Zero outside the pool.
pub fn lake_current_at(lake: &UndergroundLakeDef, pos: Vec3<f32>) -> Vec3<f32> {
    let cx = lake.center[0] as f32;
    let cy = lake.center[1] as f32;
    let dx = pos.x - cx;
    let dy = pos.y - cy;
    let radius = lake.pool_radius() as f32;
    let dist = (dx * dx + dy * dy).sqrt();
    if dist > radius {
        return Vec3::zero();
    }
    let fall_x = (lake.waterfall_xy[0] - lake.center[0]) as f32;
    let fall_y = (lake.waterfall_xy[1] - lake.center[1]) as f32;
    let to_fall_x = fall_x - dx;
    let to_fall_y = fall_y - dy;
    let len = (to_fall_x * to_fall_x + to_fall_y * to_fall_y).sqrt().max(1.0);
    let strength = 1.6 * (1.0 - dist / radius).max(0.0);
    Vec3::new(to_fall_x / len * strength, to_fall_y / len * strength, 0.0)
}

// ---------------------------------------------------------------------------
// Mine rails, rolling carts and refilling ore veins
// ---------------------------------------------------------------------------

/// A straight rail line between two endpoints in a mine.
#[derive(Clone, Copy, Debug)]
pub struct MineRailDef {
    pub mine_id: &'static str,
    pub start: [i32; 2],
    pub end: [i32; 2],
    /// Where the cart sits at the start.
    pub cart_start: [i32; 2],
}

pub const MINE_RAILS: [MineRailDef; 2] = [
    MineRailDef {
        mine_id: "hollowpick_mine",
        start: [461, 422],
        end: [485, 422],
        cart_start: [470, 422],
    },
    MineRailDef {
        mine_id: "deepdelver_mine",
        start: [499, 422],
        end: [509, 422],
        cart_start: [503, 422],
    },
];

pub fn mine_rail(mine_id: &str) -> Option<&'static MineRailDef> {
    MINE_RAILS.iter().find(|rail| rail.mine_id == mine_id)
}

/// Length of a rail in blocks between its two endpoints.
pub fn rail_length(rail: &MineRailDef) -> i32 {
    (rail.end[0] - rail.start[0]).abs() + (rail.end[1] - rail.start[1]).abs()
}

/// World column of the rail at `distance` blocks from the start, clamped to the
/// rail ends.
pub fn rail_pos_at(rail: &MineRailDef, distance: i32) -> [i32; 2] {
    let dx = (rail.end[0] - rail.start[0]).signum();
    let dy = (rail.end[1] - rail.start[1]).signum();
    let d = distance.clamp(0, rail_length(rail));
    [rail.start[0] + dx * d, rail.start[1] + dy * d]
}

/// Distance along the rail from the start to a world column, if the column is
/// on the rail.
pub fn rail_distance_of(rail: &MineRailDef, pos: [i32; 2]) -> Option<i32> {
    let dx = rail.end[0] - rail.start[0];
    let dy = rail.end[1] - rail.start[1];
    let px = pos[0] - rail.start[0];
    let py = pos[1] - rail.start[1];
    let along = if dx != 0 { px * dx.signum() } else { py * dy.signum() };
    let off = if dx != 0 { py } else { px };
    (off == 0 && (0..=rail_length(rail)).contains(&along)).then_some(along)
}

pub const CART_MAX_SPEED: f32 = 8.0;
pub const CART_PUSH_IMPULSE: f32 = 3.5;
pub const CART_RIDE_SPEED: f32 = 4.0;
pub const CART_FRICTION: f32 = 0.35;

/// Speed after a player pushes a cart that currently rolls at `speed`.
pub fn cart_push(speed: f32, push_dir: f32) -> f32 {
    (speed + push_dir.signum() * CART_PUSH_IMPULSE).clamp(-CART_MAX_SPEED, CART_MAX_SPEED)
}

/// One tick of a rolling cart with friction. Returns the new speed.
pub fn cart_roll(speed: f32, dt: f32) -> f32 {
    let damped = speed * (1.0 - CART_FRICTION * dt).max(0.0);
    if damped.abs() < 0.05 { 0.0 } else { damped }
}

/// Advance a cart along its rail by one tick. Returns `(distance_along, speed)`
/// with the cart stopped when it reaches a rail end.
pub fn cart_step(rail: &MineRailDef, along: i32, speed: f32, dt: f32) -> (i32, f32) {
    let speed = cart_roll(speed, dt);
    let len = rail_length(rail);
    let next = along as f32 + speed * dt;
    if next <= 0.0 {
        return (0, 0.0);
    }
    if next >= len as f32 {
        return (len, 0.0);
    }
    (next.round() as i32, speed)
}

/// Speed of a cart that a player rides: rolls at ride speed toward `dir`.
pub fn cart_ride_speed(dir: f32) -> f32 { dir.signum() * CART_RIDE_SPEED }

/// Slow refill time of an ore vein, in seconds per ore block.
pub fn ore_refill_secs_for_block(kind: BlockKind) -> Option<f32> {
    match kind {
        BlockKind::MineOre => Some(60.0),
        BlockKind::MossOre | BlockKind::FungalOre => Some(75.0),
        BlockKind::CrystalOre | BlockKind::IceOre | BlockKind::LavaOre => Some(90.0),
        BlockKind::AbyssOre => Some(120.0),
        BlockKind::SkyOre => Some(150.0),
        _ => None,
    }
}

/// A slowly refilling ore vein. Each mined block comes back after
/// `refill_secs`, one block at a time, up to `capacity`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OreVein {
    pub kind: BlockKind,
    pub item: &'static str,
    pub capacity: u32,
    pub remaining: u32,
    pub refill_secs: f32,
    pub timer: f32,
}

impl OreVein {
    pub fn new(kind: BlockKind, item: &'static str, capacity: u32) -> Self {
        let refill_secs = ore_refill_secs_for_block(kind).unwrap_or(60.0);
        Self {
            kind,
            item,
            capacity: capacity.max(1),
            remaining: capacity.max(1),
            refill_secs,
            timer: 0.0,
        }
    }

    pub fn is_full(&self) -> bool { self.remaining >= self.capacity }

    /// Mine one ore block. Returns the drop item while the vein has ore left.
    pub fn mine_one(&mut self) -> Option<&'static str> {
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        Some(self.item)
    }

    /// Advance the refill timer. Returns `true` for every block that came back
    /// on this tick. A vein never refills faster than one block in `refill_secs`.
    pub fn tick(&mut self, dt: f32) -> bool {
        if self.is_full() {
            self.timer = 0.0;
            return false;
        }
        self.timer += dt.max(0.0);
        if self.timer >= self.refill_secs {
            self.timer -= self.refill_secs;
            self.remaining += 1;
            true
        } else {
            false
        }
    }
}

// ---------------------------------------------------------------------------
// Round 5: windwright villages, quests, treasure caches, cave bosses,
// mine hazards and cave hazards
// ---------------------------------------------------------------------------

/// NPC id of the windwright quest giver.
pub const WINDWRIGHT_QUEST_GIVER: &str = "windwright_elder";

/// A named village worker with a simple item trade.
#[derive(Clone, Copy, Debug)]
pub struct WindwrightWorkerDef {
    pub id: &'static str,
    pub name: &'static str,
    pub role: &'static str,
    /// Item the worker gives the player.
    pub gives_item: &'static str,
    pub gives_count: u32,
    /// Item the player gives the worker.
    pub wants_item: &'static str,
    pub wants_count: u32,
}

pub const WINDWRIGHT_WORKERS: [WindwrightWorkerDef; 3] = [
    WindwrightWorkerDef {
        id: "windwright_sailmaker",
        name: "Mira Sailstitch",
        role: "Sailmaker",
        gives_item: "common.items.crafting_ing.cloth.linen",
        gives_count: 2,
        wants_item: "common.items.crafting_ing.animal_misc.feather",
        wants_count: 2,
    },
    WindwrightWorkerDef {
        id: "windwright_carpenter",
        name: "Corin Beamwright",
        role: "Carpenter",
        gives_item: "common.items.log.wood",
        gives_count: 4,
        wants_item: "common.items.mineral.ingot.iron",
        wants_count: 1,
    },
    WindwrightWorkerDef {
        id: "windwright_quartermaster",
        name: "Tessa Windvane",
        role: "Quartermaster",
        gives_item: "common.items.mineral.ingot.iron",
        gives_count: 2,
        wants_item: "common.items.mineral.gem.topaz",
        wants_count: 1,
    },
];

pub fn windwright_worker(id: &str) -> Option<&'static WindwrightWorkerDef> {
    WINDWRIGHT_WORKERS.iter().find(|worker| worker.id == id)
}

/// One quest in the island quest giver's chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IslandQuestDef {
    pub id: &'static str,
    pub title: &'static str,
    pub giver: &'static str,
    pub objective_item: &'static str,
    pub objective_count: u32,
    pub reward_item: &'static str,
    pub reward_count: u32,
}

/// Three chained quests from Elder Windrose on every windwright village.
pub const ISLAND_QUESTS: [IslandQuestDef; 3] = [
    IslandQuestDef {
        id: "windwright_feathers",
        title: "Feathers for the Sails",
        giver: WINDWRIGHT_QUEST_GIVER,
        objective_item: "common.items.crafting_ing.animal_misc.feather",
        objective_count: 3,
        reward_item: "common.items.utility.coins",
        reward_count: 25,
    },
    IslandQuestDef {
        id: "windwright_spars",
        title: "Wood for the Spars",
        giver: WINDWRIGHT_QUEST_GIVER,
        objective_item: "common.items.log.wood",
        objective_count: 4,
        reward_item: "common.items.mineral.ingot.iron",
        reward_count: 2,
    },
    IslandQuestDef {
        id: "windwright_heart",
        title: "A Gem for the Windvane",
        giver: WINDWRIGHT_QUEST_GIVER,
        objective_item: "common.items.mineral.gem.topaz",
        objective_count: 1,
        reward_item: "common.items.mineral.gem.diamond",
        reward_count: 1,
    },
];

/// Per-player progress through the three chained island quests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct IslandQuestLog {
    pub index: usize,
    pub completed: u32,
}

impl IslandQuestLog {
    pub fn current(&self) -> Option<&'static IslandQuestDef> {
        ISLAND_QUESTS.get(self.index)
    }

    /// True when the player has enough of the current objective.
    pub fn can_turn_in(&self, have: u32) -> bool {
        self.current().is_some_and(|quest| have >= quest.objective_count)
    }

    /// Turn in the current quest. Returns the reward and moves to the next quest.
    pub fn turn_in(&mut self, have: u32) -> Option<(&'static str, u32)> {
        let quest = *self.current()?;
        if have < quest.objective_count {
            return None;
        }
        self.index += 1;
        self.completed += 1;
        Some((quest.reward_item, quest.reward_count))
    }

    pub fn is_complete(&self) -> bool { self.index >= ISLAND_QUESTS.len() }
}

/// Rare treasure cache behind the three-step wind puzzle.
pub const TREASURE_CACHE_ITEM: &str = "common.items.mineral.gem.diamond";
pub const TREASURE_CACHE_COUNT: u32 = 5;
/// Order of the three wind runes: Breeze, Gale, Eye.
pub const CACHE_PUZZLE_STEPS: [&str; 3] = ["Breeze", "Gale", "Eye"];

/// True when the player touched the three cache runes in the right order.
pub fn cache_puzzle_solved(order: &[u8]) -> bool {
    order.len() == CACHE_PUZZLE_STEPS.len()
        && order.iter().enumerate().all(|(i, step)| *step as usize == i)
}

/// One phase of a three-phase cave boss.
#[derive(Clone, Copy, Debug)]
pub struct CaveBossPhaseDef {
    pub name: &'static str,
    /// The phase starts while health is above this fraction.
    pub health_above: f32,
    pub ability: &'static str,
    /// Damage per hit in this phase.
    pub damage: f32,
}

/// A three-phase cave boss with its own model, lair room and unique drop.
#[derive(Clone, Copy, Debug)]
pub struct CaveBossDef {
    pub id: &'static str,
    pub name: &'static str,
    pub mob_id: &'static str,
    pub theme: CaveThemeId,
    /// Lair room centre offset from the cave centre.
    pub lair_offset: [i32; 2],
    pub lair_radius: i32,
    pub phases: [CaveBossPhaseDef; 3],
    pub unique_drop: &'static str,
    /// Own sound family in `mob_art.ron`.
    pub sound_family: &'static str,
}

pub const CAVE_BOSSES: [CaveBossDef; 3] = [
    CaveBossDef {
        id: "mossbound_colossus",
        name: "Mossbound Colossus",
        mob_id: "mossbound_colossus",
        theme: CaveThemeId::Moss,
        lair_offset: [-22, 16],
        lair_radius: 7,
        phases: [
            CaveBossPhaseDef { name: "Rooted Wake", health_above: 0.66, ability: "stomp", damage: 8.0 },
            CaveBossPhaseDef { name: "Thorn Frenzy", health_above: 0.33, ability: "thorn_volley", damage: 11.0 },
            CaveBossPhaseDef { name: "Last Bloom", health_above: 0.0, ability: "spore_burst", damage: 15.0 },
        ],
        unique_drop: "common.items.crafting_ing.animal_misc.colossus_heart",
        sound_family: "mossboundcolossus",
    },
    CaveBossDef {
        id: "rimewarden",
        name: "Rimewarden",
        mob_id: "rimewarden",
        theme: CaveThemeId::Ice,
        lair_offset: [-22, 16],
        lair_radius: 7,
        phases: [
            CaveBossPhaseDef { name: "Cold Grip", health_above: 0.66, ability: "frost_slam", damage: 9.0 },
            CaveBossPhaseDef { name: "Ice Shards", health_above: 0.33, ability: "shard_ring", damage: 12.0 },
            CaveBossPhaseDef { name: "Winter's End", health_above: 0.0, ability: "blizzard", damage: 16.0 },
        ],
        unique_drop: "common.items.crafting_ing.animal_misc.rime_core",
        sound_family: "rimewardenboss",
    },
    CaveBossDef {
        id: "magma_tyrant",
        name: "Magma Tyrant",
        mob_id: "magma_tyrant",
        theme: CaveThemeId::Lava,
        lair_offset: [12, 22],
        lair_radius: 7,
        phases: [
            CaveBossPhaseDef { name: "Molten Step", health_above: 0.66, ability: "lava_stomp", damage: 10.0 },
            CaveBossPhaseDef { name: "Eruption", health_above: 0.33, ability: "vent_burst", damage: 13.0 },
            CaveBossPhaseDef { name: "Caldera", health_above: 0.0, ability: "inferno", damage: 17.0 },
        ],
        unique_drop: "common.items.crafting_ing.animal_misc.tyrant_ember",
        sound_family: "magmatyrantboss",
    },
];

pub fn cave_boss(id: &str) -> Option<&'static CaveBossDef> {
    CAVE_BOSSES.iter().find(|boss| boss.id == id || boss.mob_id == id)
}

pub fn cave_boss_for_theme(theme: CaveThemeId) -> Option<&'static CaveBossDef> {
    CAVE_BOSSES.iter().find(|boss| boss.theme == theme)
}

/// Lair room centre for a boss in world blocks.
pub fn cave_boss_lair_center(cave: &CaveThemeDef, boss: &CaveBossDef) -> [i32; 2] {
    [
        cave.center[0] + boss.lair_offset[0],
        cave.center[1] + boss.lair_offset[1],
    ]
}

/// Phase index (0..=2) for a boss's current health fraction.
pub fn boss_phase_for_health(boss: &CaveBossDef, health_fraction: f32) -> usize {
    let fraction = health_fraction.clamp(0.0, 1.0);
    boss.phases
        .iter()
        .position(|phase| fraction > phase.health_above)
        .unwrap_or(boss.phases.len() - 1)
}

/// Per-theme cave hazard: a prop cluster that hurts a player who gets too close.
#[derive(Clone, Copy, Debug)]
pub struct CaveHazardDef {
    pub theme: CaveThemeId,
    pub id: &'static str,
    pub name: &'static str,
    pub block: BlockKind,
    pub damage: f32,
    pub effect: &'static str,
}

pub const CAVE_HAZARDS: [CaveHazardDef; 6] = [
    CaveHazardDef { theme: CaveThemeId::Moss, id: "spore_pods", name: "Spore Pods", block: BlockKind::MossLight, damage: 2.0, effect: "poison" },
    CaveHazardDef { theme: CaveThemeId::Crystal, id: "shard_spikes", name: "Shard Spikes", block: BlockKind::CrystalCluster, damage: 5.0, effect: "bleed" },
    CaveHazardDef { theme: CaveThemeId::FungalGlow, id: "spore_cloud", name: "Spore Cloud", block: BlockKind::MushroomShelf, damage: 3.0, effect: "poison" },
    CaveHazardDef { theme: CaveThemeId::Ice, id: "black_ice", name: "Black Ice", block: BlockKind::IceSpike, damage: 4.0, effect: "freeze" },
    CaveHazardDef { theme: CaveThemeId::Lava, id: "ember_vent", name: "Ember Vent", block: BlockKind::LavaCrust, damage: 6.0, effect: "burn" },
    CaveHazardDef { theme: CaveThemeId::DeepAbyss, id: "void_rift", name: "Void Rift", block: BlockKind::AbyssPillar, damage: 5.0, effect: "drain" },
];

pub fn cave_hazard(cave_id: &str) -> Option<&'static CaveHazardDef> {
    let cave = cave_theme(cave_id)?;
    CAVE_HAZARDS.iter().find(|hazard| hazard.theme == cave.theme)
}

/// Hazard cluster position in world blocks (inside the cave, away from the entry stair).
pub fn cave_hazard_pos(cave: &CaveThemeDef) -> [i32; 2] {
    [cave.center[0] - cave.radius / 2, cave.center[1] + cave.radius / 2]
}

/// True when a player is inside this cave's hazard cluster.
pub fn cave_hazard_hurts(cave: &CaveThemeDef, pos: Vec3<f32>) -> Option<&'static CaveHazardDef> {
    let hp = cave_hazard_pos(cave);
    let dx = pos.x - hp[0] as f32;
    let dy = pos.y - hp[1] as f32;
    if dx * dx + dy * dy <= 9.0 {
        CAVE_HAZARDS.iter().find(|hazard| hazard.theme == cave.theme)
    } else {
        None
    }
}

/// Gas pockets in the mines: each hurts a player inside it every second.
#[derive(Clone, Copy, Debug)]
pub struct MineGasDef {
    pub mine_id: &'static str,
    pub offset: [i32; 2],
    pub radius: i32,
    pub damage_per_sec: f32,
}

pub const MINE_GAS_POCKETS: [MineGasDef; 4] = [
    MineGasDef { mine_id: "hollowpick_mine", offset: [-6, 0], radius: 2, damage_per_sec: 4.0 },
    MineGasDef { mine_id: "hollowpick_mine", offset: [4, 0], radius: 2, damage_per_sec: 4.0 },
    MineGasDef { mine_id: "deepdelver_mine", offset: [-5, 0], radius: 2, damage_per_sec: 5.0 },
    MineGasDef { mine_id: "deepdelver_mine", offset: [4, 0], radius: 2, damage_per_sec: 5.0 },
];

pub fn mine_gas_pockets(mine_id: &str) -> impl Iterator<Item = &'static MineGasDef> {
    MINE_GAS_POCKETS.iter().filter(move |gas| gas.mine_id == mine_id)
}

/// Gas damage per second at a world position, if the player stands in a pocket.
pub fn mine_gas_damage_at(mine: &MineDef, pos: Vec3<f32>) -> Option<f32> {
    for gas in mine_gas_pockets(mine.id) {
        let gx = mine.center[0] as f32 + gas.offset[0] as f32 + 0.5;
        let gy = mine.center[1] as f32 + gas.offset[1] as f32 + 0.5;
        let dx = pos.x - gx;
        let dy = pos.y - gy;
        if dx * dx + dy * dy <= (gas.radius as f32 + 0.5).powi(2) {
            return Some(gas.damage_per_sec);
        }
    }
    None
}

/// All foreman hand-in quests. The first row is the foreman's main job.
pub const FOREMAN_HANDINS: [ForemanJobDef; 3] = [
    ForemanJobDef {
        id: "coal_run",
        title: "Coal for the Forge",
        gather_item: "common.items.mineral.ore.coal",
        gather_count: 4,
        reward_item: "common.items.mineral.ingot.iron",
        reward_count: 2,
    },
    ForemanJobDef {
        id: "iron_run",
        title: "Iron for the Rails",
        gather_item: "common.items.mineral.ore.iron",
        gather_count: 6,
        reward_item: "common.items.mineral.ingot.steel",
        reward_count: 2,
    },
    ForemanJobDef {
        id: "gem_run",
        title: "Gems for the Lamp Room",
        gather_item: "common.items.mineral.gem.topaz",
        gather_count: 2,
        reward_item: "common.items.utility.coins",
        reward_count: 40,
    },
];

/// Block kind of the collapsed tunnel plug. It is breakable by a pickaxe.
pub const COLLAPSED_TUNNEL_BLOCK: BlockKind = BlockKind::SkyStone;

/// First feature of a kind on an island.
pub fn island_feature(
    island_id: &str,
    kind: IslandFeatureKind,
) -> Option<&'static IslandFeatureDef> {
    island_features(island_id).find(|feature| feature.kind == kind)
}

/// World columns of the three wind rune pillars for an island's cache.
pub fn cache_puzzle_pillars(island: &SkyIslandDef, feature: &IslandFeatureDef) -> [[i32; 2]; 3] {
    let p = feature_pos(island, feature);
    [[p[0] - 2, p[1] + 2], [p[0], p[1] + 3], [p[0] + 2, p[1] + 2]]
}

/// World blocks of the stone doorway plug that hides the cache chest.
pub fn cache_plug_blocks(island: &SkyIslandDef, feature: &IslandFeatureDef) -> [[i32; 3]; 2] {
    let p = feature_pos(island, feature);
    [
        [p[0], p[1], island.altitude],
        [p[0], p[1], island.altitude + 1],
    ]
}

/// World position of a mine gas pocket centre.
pub fn mine_gas_pos(mine: &MineDef, gas: &MineGasDef) -> [i32; 2] {
    [
        mine.center[0] + gas.offset[0],
        mine.center[1] + gas.offset[1],
    ]
}

// ---------------------------------------------------------------------------
// Round 6: sky weather, island ruins, airship dock, sky dungeon floors,
// mine depth levels and the sky bestiary
// ---------------------------------------------------------------------------

/// Ruin style on one island. Every island has its own ruin layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IslandRuinStyle {
    BellRing,
    ShardCourt,
    ThunderArch,
    CinderAltar,
    BellTower,
    SunRing,
}

impl IslandRuinStyle {
    pub fn id(self) -> &'static str {
        match self {
            Self::BellRing => "bell_ring",
            Self::ShardCourt => "shard_court",
            Self::ThunderArch => "thunder_arch",
            Self::CinderAltar => "cinder_altar",
            Self::BellTower => "bell_tower",
            Self::SunRing => "sun_ring",
        }
    }
}

/// One ruin row per island: style, wall height and ruin radius.
#[derive(Clone, Copy, Debug)]
pub struct IslandRuinDef {
    pub island: &'static str,
    pub style: IslandRuinStyle,
    pub wall_height: i32,
    pub extent: i32,
}

pub const ISLAND_RUINS: [IslandRuinDef; 6] = [
    IslandRuinDef { island: "aerie_verde", style: IslandRuinStyle::BellRing, wall_height: 2, extent: 3 },
    IslandRuinDef { island: "glass_crown", style: IslandRuinStyle::ShardCourt, wall_height: 3, extent: 3 },
    IslandRuinDef { island: "stormspire", style: IslandRuinStyle::ThunderArch, wall_height: 4, extent: 4 },
    IslandRuinDef { island: "cinderfloat", style: IslandRuinStyle::CinderAltar, wall_height: 2, extent: 3 },
    IslandRuinDef { island: "duskhollow", style: IslandRuinStyle::BellTower, wall_height: 5, extent: 3 },
    IslandRuinDef { island: "sunspire", style: IslandRuinStyle::SunRing, wall_height: 2, extent: 4 },
];

pub fn island_ruin(island_id: &str) -> Option<&'static IslandRuinDef> {
    ISLAND_RUINS.iter().find(|ruin| ruin.island == island_id)
}

/// One depth level of a mine: its own ore tier and its own hazard.
#[derive(Clone, Copy, Debug)]
pub struct MineLevelDef {
    pub level: u8,
    pub name: &'static str,
    /// Floor offset below the mine entrance level, in blocks.
    pub depth_offset: i32,
    pub ore_block: BlockKind,
    pub ore_color: [u8; 3],
    pub ore_item: &'static str,
    pub hazard_name: &'static str,
    pub hazard_block: BlockKind,
    pub hazard_color: [u8; 3],
    pub hazard_damage: f32,
    /// Offsets from the mine centre for the level hazard.
    pub hazard_offset: [i32; 2],
}

pub const MINE_LEVELS: [MineLevelDef; 3] = [
    MineLevelDef {
        level: 0,
        name: "Upper Gallery",
        depth_offset: 0,
        ore_block: BlockKind::MineOre,
        ore_color: [184, 152, 96],
        ore_item: "common.items.mineral.ore.iron",
        hazard_name: "Gas Pocket",
        hazard_block: BlockKind::GlowingFungus,
        hazard_color: [112, 240, 216],
        hazard_damage: 4.0,
        hazard_offset: [8, 0],
    },
    MineLevelDef {
        level: 1,
        name: "Deep Stope",
        depth_offset: 8,
        ore_block: BlockKind::MossOre,
        ore_color: [92, 104, 80],
        ore_item: "common.items.mineral.ore.coal",
        hazard_name: "Rockfall",
        hazard_block: BlockKind::SkyStone,
        hazard_color: [150, 142, 130],
        hazard_damage: 5.0,
        hazard_offset: [-4, 0],
    },
    MineLevelDef {
        level: 2,
        name: "Crystal Deep",
        depth_offset: 16,
        ore_block: BlockKind::CrystalOre,
        ore_color: [158, 132, 216],
        ore_item: "common.items.mineral.gem.amethyst",
        hazard_name: "Shard Spikes",
        hazard_block: BlockKind::CrystalCluster,
        hazard_color: [188, 224, 255],
        hazard_damage: 7.0,
        hazard_offset: [4, 0],
    },
];

pub fn mine_level(level: u8) -> Option<&'static MineLevelDef> {
    MINE_LEVELS.iter().find(|row| row.level == level)
}

/// World floor height of a mine depth level.
pub fn mine_level_floor_y(mine: &MineDef, base_floor_y: i32, level: u8) -> i32 {
    let offset = mine_level(level).map(|l| l.depth_offset).unwrap_or(0);
    base_floor_y - offset.min(mine.depth - 6)
}

/// True when a player at `pos` stands in one of the mine's depth hazards.
pub fn mine_level_hazard_at(mine: &MineDef, pos: Vec3<f32>) -> Option<&'static MineLevelDef> {
    for level in &MINE_LEVELS {
        let hx = mine.center[0] as f32 + level.hazard_offset[0] as f32 + 0.5;
        let hy = mine.center[1] as f32 + level.hazard_offset[1] as f32 + 0.5;
        let dx = pos.x - hx;
        let dy = pos.y - hy;
        if dx * dx + dy * dy <= 2.25 {
            return Some(level);
        }
    }
    None
}

/// One floor of the sky dungeon. Floor 3 holds the boss.
#[derive(Clone, Copy, Debug)]
pub struct SkyDungeonFloorDef {
    pub level: u8,
    pub name: &'static str,
    /// Floor depth below the island top, in blocks.
    pub depth: i32,
    pub boss: Option<&'static str>,
    pub loot_item: &'static str,
    pub loot_count: u32,
}

pub const SKY_DUNGEON_FLOORS: [SkyDungeonFloorDef; 3] = [
    SkyDungeonFloorDef {
        level: 1,
        name: "Entry Hall",
        depth: 10,
        boss: None,
        loot_item: "common.items.mineral.gem.topaz",
        loot_count: 2,
    },
    SkyDungeonFloorDef {
        level: 2,
        name: "Sunken Gallery",
        depth: 20,
        boss: None,
        loot_item: "common.items.mineral.gem.emerald",
        loot_count: 2,
    },
    SkyDungeonFloorDef {
        level: 3,
        name: "Deep Vault",
        depth: 30,
        boss: Some("mossbound_colossus"),
        loot_item: "common.items.mineral.gem.diamond",
        loot_count: 3,
    },
];

/// Floor height of a sky dungeon floor on an island.
pub fn sky_dungeon_floor_z(island: &SkyIslandDef, level: u8) -> i32 {
    let depth = SKY_DUNGEON_FLOORS
        .iter()
        .find(|floor| floor.level == level)
        .map(|floor| floor.depth)
        .unwrap_or(10);
    island.altitude - depth
}

/// The boss row for the bottom dungeon floor.
pub fn sky_dungeon_boss() -> Option<&'static SkyMobDef> {
    SKY_DUNGEON_FLOORS
        .iter()
        .filter_map(|floor| floor.boss)
        .next()
        .and_then(sky_mob)
}

/// Build cost of the merchant airship dock on Duskhollow.
pub const AIRSHIP_DOCK_ISLAND: &str = "duskhollow";
pub const AIRSHIP_DOCK_COST: [(&str, u32); 2] = [
    ("common.items.log.wood", 8),
    ("common.items.crafting_ing.cloth.linen", 4),
];

/// Finished airship blocks the server places when the dock is built:
/// (dx, dy, dz, block kind, colour triple).
pub const AIRSHIP_SHIP_BLOCKS: [(i32, i32, i32, BlockKind, [u8; 3]); 12] = [
    (0, 0, 1, BlockKind::Wood, [112, 78, 42]),
    (0, 0, 2, BlockKind::Wood, [112, 78, 42]),
    (0, 0, 3, BlockKind::Wood, [112, 78, 42]),
    (0, 0, 4, BlockKind::GlowingCrystal, [196, 232, 255]),
    (0, 0, 5, BlockKind::GlowingCrystal, [196, 232, 255]),
    (1, 0, 5, BlockKind::GlowingCrystal, [196, 232, 255]),
    (-1, 0, 5, BlockKind::GlowingCrystal, [196, 232, 255]),
    (0, 1, 5, BlockKind::GlowingCrystal, [196, 232, 255]),
    (0, -1, 5, BlockKind::GlowingCrystal, [196, 232, 255]),
    (1, 0, 2, BlockKind::Wood, [112, 78, 42]),
    (-1, 0, 2, BlockKind::Wood, [112, 78, 42]),
    (0, 1, 2, BlockKind::Wood, [112, 78, 42]),
];

/// World column of the airship dock build point.
pub fn airship_dock_site() -> Option<[i32; 2]> {
    let island = sky_island(AIRSHIP_DOCK_ISLAND)?;
    let feature = island_feature(island.id, IslandFeatureKind::AirshipDock)?;
    Some(feature_pos(island, feature))
}

/// Sky weather kinds that hurt or push a traveller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SkyWeatherKind {
    Gust,
    LightningStorm,
    CloudBank,
}

#[derive(Clone, Copy, Debug)]
pub struct SkyWeatherDef {
    pub island: &'static str,
    pub kind: SkyWeatherKind,
    pub name: &'static str,
    /// Radius around the island centre where the weather acts.
    pub radius: i32,
    pub strength: f32,
    /// Seconds between the start of one weather window and the next.
    pub period_secs: f32,
    /// Seconds the weather window lasts.
    pub duration_secs: f32,
}

pub const SKY_WEATHER: [SkyWeatherDef; 6] = [
    SkyWeatherDef { island: "aerie_verde", kind: SkyWeatherKind::Gust, name: "Verde Gusts", radius: 30, strength: 18.0, period_secs: 24.0, duration_secs: 10.0 },
    SkyWeatherDef { island: "glass_crown", kind: SkyWeatherKind::CloudBank, name: "Crown Cloud Bank", radius: 28, strength: 12.0, period_secs: 40.0, duration_secs: 20.0 },
    SkyWeatherDef { island: "stormspire", kind: SkyWeatherKind::LightningStorm, name: "Spire Storm", radius: 26, strength: 22.0, period_secs: 18.0, duration_secs: 8.0 },
    SkyWeatherDef { island: "cinderfloat", kind: SkyWeatherKind::Gust, name: "Cinder Gusts", radius: 28, strength: 16.0, period_secs: 26.0, duration_secs: 10.0 },
    SkyWeatherDef { island: "duskhollow", kind: SkyWeatherKind::LightningStorm, name: "Dusk Storm", radius: 28, strength: 24.0, period_secs: 16.0, duration_secs: 8.0 },
    SkyWeatherDef { island: "sunspire", kind: SkyWeatherKind::CloudBank, name: "Sun Cloud Bank", radius: 26, strength: 10.0, period_secs: 36.0, duration_secs: 18.0 },
];

pub fn sky_weather_for_island(island_id: &str) -> Option<&'static SkyWeatherDef> {
    SKY_WEATHER.iter().find(|weather| weather.island == island_id)
}

/// Gust strength in blocks/second.
pub const GUST_PUSH: f32 = 18.0;
/// Damage of one lightning strike.
pub const LIGHTNING_DAMAGE: f32 = 20.0;
/// Visibility in blocks inside a cloud bank.
pub const CLOUD_BANK_VISIBILITY: f32 = 6.0;
/// Outward pull of the void wind near an island edge, blocks/second.
pub const VOID_WIND_PUSH: f32 = 12.0;
/// Distance from the island rim where the void wind pulls a traveller.
pub const VOID_WIND_BAND: f32 = 6.0;

/// True while the weather window of `def` is active at `time` (seconds).
pub fn sky_weather_active(def: &SkyWeatherDef, time: f64) -> bool {
    if def.period_secs <= 0.0 || def.duration_secs <= 0.0 {
        return false;
    }
    let t = time.rem_euclid(def.period_secs as f64) as f32;
    t < def.duration_secs
}

fn point_segment_distance(p: Vec3<f32>, a: Vec3<f32>, b: Vec3<f32>) -> f32 {
    let ab = b - a;
    let len2 = ab.magnitude_squared();
    let t = if len2 > 0.0 {
        ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p - (a + ab * t)).magnitude()
}

/// Gust wind push at `pos` at `time`. Pushes gliders and travellers sideways
/// on islands and bridges when a gust window is active.
pub fn gust_wind_push(pos: Vec3<f32>, time: f64) -> Vec3<f32> {
    let mut push = Vec3::zero();
    for weather in &SKY_WEATHER {
        if weather.kind != SkyWeatherKind::Gust || !sky_weather_active(weather, time) {
            continue;
        }
        let Some(island) = sky_island(weather.island) else {
            continue;
        };
        let dx = pos.x - island.center[0] as f32;
        let dy = pos.y - island.center[1] as f32;
        let dist = (dx * dx + dy * dy).sqrt();
        let near_island = dist <= weather.radius as f32
            && pos.z >= island.altitude as f32 - 14.0
            && pos.z <= island.altitude as f32 + 26.0;
        let mut on_bridge = false;
        for bridge in &SKY_BRIDGES {
            if bridge.from != island.id && bridge.to != island.id {
                continue;
            }
            let (Some(a), Some(b)) = (sky_island(bridge.from), sky_island(bridge.to)) else {
                continue;
            };
            let a3 = Vec3::new(a.center[0] as f32, a.center[1] as f32, bridge_deck_y(a, b) as f32);
            let b3 = Vec3::new(b.center[0] as f32, b.center[1] as f32, bridge_deck_y(a, b) as f32);
            if point_segment_distance(pos, a3, b3) <= 6.0 && (pos.z - a3.z).abs() <= 6.0 {
                on_bridge = true;
                break;
            }
        }
        if !near_island && !on_bridge {
            continue;
        }
        let angle = (time * 0.8).sin() as f32 * std::f32::consts::PI + id_seed_num(weather.island);
        let amp = weather.strength * (0.65 + 0.35 * (time * 1.7).sin().abs() as f32);
        push.x += angle.cos() * amp;
        push.y += angle.sin() * amp;
        push.z += 2.5;
    }
    push
}

fn id_seed_num(id: &str) -> f32 {
    let hash = id.bytes().fold(2_166_136_261u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    });
    (hash % 628) as f32 / 100.0
}

/// Lightning storm strikes the highest point. Returns true when a strike is
/// due at `time` for a storm island with this `step_secs` interval.
pub fn lightning_strike_due(island: &SkyIslandDef, time: f64, step_secs: f32) -> bool {
    let Some(weather) = sky_weather_for_island(island.id) else {
        return false;
    };
    if weather.kind != SkyWeatherKind::LightningStorm || !sky_weather_active(weather, time) {
        return false;
    }
    let step = step_secs.max(1.0) as f64;
    ((time / step).floor() as i64) % 4 == 0 && (time % step) < 0.15
}

/// The highest point among `points` that lies on the island. Lightning strikes it.
pub fn lightning_strike_target(
    island: &SkyIslandDef,
    points: &[Vec3<f32>],
) -> Option<Vec3<f32>> {
    points
        .iter()
        .copied()
        .filter(|p| island.distance_to(*p) <= island.radius as f32 + 2.0)
        .max_by(|a, b| a.z.total_cmp(&b.z))
}

/// True when a cloud bank covers `pos` on a cloud-bank island and hides the landing.
pub fn cloud_bank_covers(island: &SkyIslandDef, pos: Vec3<f32>) -> bool {
    let Some(weather) = sky_weather_for_island(island.id) else {
        return false;
    };
    if weather.kind != SkyWeatherKind::CloudBank {
        return false;
    }
    let dist = island.distance_to(pos);
    let r = island.radius as f32;
    dist >= r * 0.35
        && dist <= r + 12.0
        && pos.z >= island.altitude as f32 - 10.0
        && pos.z <= island.altitude as f32 + 4.0
}

/// Visibility in blocks at `pos`: short inside a cloud bank, clear elsewhere.
pub fn cloud_bank_visibility(pos: Vec3<f32>) -> f32 {
    for island in &SKY_ISLANDS {
        if cloud_bank_covers(island, pos) {
            return CLOUD_BANK_VISIBILITY;
        }
    }
    96.0
}

/// Void wind near an island rim: pulls a traveller outward toward the drop.
pub fn void_wind_push(pos: Vec3<f32>) -> Vec3<f32> {
    let mut push = Vec3::zero();
    for island in &SKY_ISLANDS {
        if pos.z < island.altitude as f32 - 14.0 || pos.z > island.altitude as f32 + 20.0 {
            continue;
        }
        let dx = pos.x - island.center[0] as f32;
        let dy = pos.y - island.center[1] as f32;
        let dist = (dx * dx + dy * dy).sqrt();
        let r = island.radius as f32;
        if dist < r - VOID_WIND_BAND || dist > r + VOID_WIND_BAND || dist < 0.5 {
            continue;
        }
        let closeness = 1.0 - ((dist - r).abs() / VOID_WIND_BAND).clamp(0.0, 1.0);
        let strength = VOID_WIND_PUSH * (0.4 + 0.6 * closeness);
        push.x += dx / dist * strength;
        push.y += dy / dist * strength;
    }
    push
}

/// Full sky weather push at `pos` at `time`: gusts plus the void wind.
pub fn sky_weather_push(pos: Vec3<f32>, time: f64) -> Vec3<f32> {
    gust_wind_push(pos, time) + void_wind_push(pos)
}

// ---------------------------------------------------------------------------
// Sky bestiary and lore, readable in game data
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkyBestiaryEntryDef {
    pub id: &'static str,
    pub name: &'static str,
    /// Cave boss, sky life or village.
    pub kind: &'static str,
    pub look: &'static str,
    pub habitat: &'static str,
    pub behavior: &'static str,
    /// How a player can meet or find it.
    pub first_find: &'static str,
}

pub const SKY_BESTIARY: [SkyBestiaryEntryDef; 8] = [
    SkyBestiaryEntryDef {
        id: "mossbound_colossus",
        name: "Mossbound Colossus",
        kind: "Cave Boss",
        look: "A broad walking mound of moss, root and old stone with a glowing green heart.",
        habitat: "The Moss Cave lair behind the cave mouth.",
        behavior: "Wakes with a stomp, throws thorn volleys, then bursts with spores near death.",
        first_find: "Enter the Moss Cave and follow the side corridor to the lair room.",
    },
    SkyBestiaryEntryDef {
        id: "rimewarden",
        name: "Rimewarden",
        kind: "Cave Boss",
        look: "A tall blue-white ice sentinel with a frozen core and long shard arms.",
        habitat: "The Ice Cave lair beside the flooded basin.",
        behavior: "Slams with frost, rings the room with ice shards, then calls a blizzard.",
        first_find: "Enter the Ice Cave and follow the side corridor to the lair room.",
    },
    SkyBestiaryEntryDef {
        id: "magma_tyrant",
        name: "Magma Tyrant",
        kind: "Cave Boss",
        look: "A hulking black-rock beast with burning seams and a molten crown.",
        habitat: "The Lava Cave lair beyond the lava pool.",
        behavior: "Stomps with molten fists, bursts vents, then turns the lair into a caldera.",
        first_find: "Enter the Lava Cave and follow the side corridor to the lair room.",
    },
    SkyBestiaryEntryDef {
        id: "sky_whale",
        name: "Cloud Whale",
        kind: "Sky Life",
        look: "A slow pale whale that swims above the clouds with long cloud-fin flukes.",
        habitat: "High above every sky island, in wide slow rings.",
        behavior: "Calm and harmless. It drifts on the wind and calls in low long notes.",
        first_find: "Craft a glider and rise above any sky island.",
    },
    SkyBestiaryEntryDef {
        id: "sky_drifter",
        name: "Manta Drifter",
        kind: "Sky Life",
        look: "A wide manta with blue back plates and trailing wind fins.",
        habitat: "Around sky islands above the cloud layer.",
        behavior: "Gentle school animal. It glides in small groups and avoids fights.",
        first_find: "Glide off the edge of a sky island and look for a slow school.",
    },
    SkyBestiaryEntryDef {
        id: "high_skylark",
        name: "High Skylark",
        kind: "Sky Life",
        look: "Small bright flock birds with long tails and high clear songs.",
        habitat: "Flocks of five or more over each sky island.",
        behavior: "Skittish. They scatter from gliders and drop feathers.",
        first_find: "Climb any sky island and listen for the flock.",
    },
    SkyBestiaryEntryDef {
        id: "sky_stalker",
        name: "Sky Stalker",
        kind: "Sky Life",
        look: "A dark hooked-wing hunter with bright eyes and long talons.",
        habitat: "It circles sky islands above the clouds.",
        behavior: "It dives at gliding players and strikes them in mid-air.",
        first_find: "Glide near a sky island and watch the sky for a diving shadow.",
    },
    SkyBestiaryEntryDef {
        id: "windwright_village",
        name: "Windwright Village",
        kind: "Village",
        look: "Three timber huts, a tall wind vane and named workers with trade goods.",
        habitat: "One village on each sky island.",
        behavior: "Mira trades cloth, Corin trades wood, Tessa trades iron. Elder Windrose gives three chained quests and tells old lore.",
        first_find: "Use a waystone or glide to any sky island and walk to the village lamps.",
    },
];

pub fn sky_bestiary_entry(id: &str) -> Option<&'static SkyBestiaryEntryDef> {
    SKY_BESTIARY.iter().find(|entry| entry.id == id)
}

// ---------------------------------------------------------------------------
// Round 7: real airship, living sky life, late quest chain, deep invasion,
// underground ecology
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct AirshipDef {
    pub hull_max: f32,
    pub cargo_cap: u32,
    pub passenger_cap: u32,
    pub speed: f32,
    pub turn_rate: f32,
    pub gust_damage_per_sec: f32,
    pub lightning_damage: f32,
}

pub const AIRSHIP: AirshipDef = AirshipDef {
    hull_max: 100.0,
    cargo_cap: 16,
    passenger_cap: 4,
    speed: 14.0,
    turn_rate: 1.2,
    gust_damage_per_sec: 7.0,
    lightning_damage: 35.0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirshipState {
    pub hull: f32,
    pub cargo: u32,
    pub passengers: u32,
    pub pos: [f32; 3],
    pub heading: f32,
    pub docked_at: Option<&'static str>,
    pub target: Option<&'static str>,
    pub wrecked: bool,
    pub hold: bool,
    pub lift: bool,
    pub lantern: bool,
    pub harpoon: bool,
    pub harpoon_ready_at: f64,
}

impl AirshipState {
    pub fn new(island: &SkyIslandDef) -> Self {
        let site = airship_dock_site().unwrap_or(island.center);
        Self {
            hull: AIRSHIP.hull_max,
            cargo: 0,
            passengers: 0,
            pos: [
                site[0] as f32 + 3.5,
                site[1] as f32 + 0.5,
                island.altitude as f32 + 5.0,
            ],
            heading: 0.0,
            docked_at: Some(island.id),
            target: None,
            wrecked: false,
            hold: false,
            lift: false,
            lantern: false,
            harpoon: false,
            harpoon_ready_at: 0.0,
        }
    }

    pub fn hull_fraction(&self) -> f32 {
        (self.hull / self.hull_max()).clamp(0.0, 1.0)
    }

    pub fn hull_max(&self) -> f32 {
        if self.lift { AIRSHIP.hull_max + 15.0 } else { AIRSHIP.hull_max }
    }

    pub fn cargo_cap(&self) -> u32 {
        if self.hold { AIRSHIP.cargo_cap + 8 } else { AIRSHIP.cargo_cap }
    }

    pub fn speed(&self) -> f32 {
        if self.lift { AIRSHIP.speed + 4.0 } else { AIRSHIP.speed }
    }

    pub fn purchase_upgrade(&mut self, id: &str) -> bool {
        if self.wrecked {
            return false;
        }
        match id {
            "bigger_hold" if !self.hold => { self.hold = true; true }
            "better_lift" if !self.lift => {
                self.lift = true;
                self.hull = (self.hull + 15.0).min(self.hull_max());
                true
            }
            "storm_lantern" if !self.lantern => { self.lantern = true; true }
            "sky_harpoon" if !self.harpoon => { self.harpoon = true; true }
            _ => false,
        }
    }

    pub fn fire_harpoon(&mut self, ship_pos: Vec3<f32>, target: Vec3<f32>, time: f64) -> bool {
        if self.wrecked || !self.harpoon || time < self.harpoon_ready_at {
            return false;
        }
        if ship_pos.distance(target) > 30.0 {
            return false;
        }
        self.harpoon_ready_at = time + 2.0;
        true
    }

    pub fn board(&mut self) -> bool {
        if self.wrecked || self.passengers >= AIRSHIP.passenger_cap {
            return false;
        }
        self.passengers += 1;
        true
    }

    pub fn leave(&mut self) {
        self.passengers = self.passengers.saturating_sub(1);
    }

    pub fn load_cargo(&mut self, amount: u32) -> u32 {
        if self.wrecked {
            return 0;
        }
        let room = self.cargo_cap().saturating_sub(self.cargo);
        let loaded = amount.min(room);
        self.cargo += loaded;
        loaded
    }

    pub fn unload_cargo(&mut self, amount: u32) -> u32 {
        let out = amount.min(self.cargo);
        self.cargo -= out;
        out
    }

    pub fn tick(&mut self, target: Option<&'static SkyIslandDef>, dt: f32) {
        if self.wrecked {
            return;
        }
        let Some(target) = target else {
            return;
        };
        self.target = Some(target.id);
        self.docked_at = None;
        let goal = Vec3::new(
            target.center[0] as f32 + 0.5,
            target.center[1] as f32 + 0.5,
            target.altitude as f32 + 5.0,
        );
        let cur = Vec3::new(self.pos[0], self.pos[1], self.pos[2]);
        let delta = goal - cur;
        let dist = delta.magnitude();
        if dist < 3.0 {
            self.pos = [goal.x, goal.y, goal.z];
            self.docked_at = Some(target.id);
            self.target = None;
            return;
        }
        let desired_heading = delta.y.atan2(delta.x);
        let mut diff = desired_heading - self.heading;
        while diff > std::f32::consts::PI {
            diff -= std::f32::consts::TAU;
        }
        while diff < -std::f32::consts::PI {
            diff += std::f32::consts::TAU;
        }
        let turn = diff.clamp(-AIRSHIP.turn_rate * dt, AIRSHIP.turn_rate * dt);
        self.heading += turn;
        let step = (self.speed() * dt).min(dist);
        self.pos[0] += self.heading.cos() * step;
        self.pos[1] += self.heading.sin() * step;
        self.pos[2] = goal.z;
    }

    pub fn apply_weather(&mut self, kind: SkyWeatherKind, dt: f32) -> bool {
        if self.wrecked {
            return false;
        }
        let shield = if self.lantern { 0.5 } else { 1.0 };
        match kind {
            SkyWeatherKind::Gust => {
                self.hull -= AIRSHIP.gust_damage_per_sec * shield * dt.max(0.0);
            }
            SkyWeatherKind::LightningStorm => {
                self.hull -= AIRSHIP.lightning_damage * shield;
            }
            SkyWeatherKind::CloudBank => {}
        }
        if self.hull <= 0.0 {
            self.hull = 0.0;
            self.wrecked = true;
            self.passengers = 0;
            self.cargo = 0;
            self.target = None;
            return true;
        }
        false
    }
}

pub fn airship_weather_hit(pos: Vec3<f32>, time: f64) -> Option<SkyWeatherKind> {
    for weather in &SKY_WEATHER {
        if !sky_weather_active(weather, time) {
            continue;
        }
        let Some(island) = sky_island(weather.island) else {
            continue;
        };
        let dx = pos.x - island.center[0] as f32;
        let dy = pos.y - island.center[1] as f32;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > weather.radius as f32 + 6.0 {
            continue;
        }
        match weather.kind {
            SkyWeatherKind::Gust => return Some(SkyWeatherKind::Gust),
            SkyWeatherKind::LightningStorm => {
                if lightning_strike_due(island, time, 6.0) {
                    return Some(SkyWeatherKind::LightningStorm);
                }
            }
            SkyWeatherKind::CloudBank => {}
        }
    }
    None
}

#[derive(Clone, Copy, Debug)]
pub struct SkyLifeRoutineDef {
    pub mob_id: &'static str,
    pub day_activity: &'static str,
    pub night_activity: &'static str,
    pub feed_item: &'static str,
    pub feed_interval_secs: f32,
    pub migration_period_secs: f32,
    pub roosts_at_night: bool,
    pub tameable_mount: bool,
}

pub const SKY_LIFE_ROUTINES: [SkyLifeRoutineDef; 4] = [
    SkyLifeRoutineDef {
        mob_id: "sky_whale",
        day_activity: "soaring",
        night_activity: "drifting low",
        feed_item: "common.items.crafting_ing.animal_misc.feather",
        feed_interval_secs: 45.0,
        migration_period_secs: 180.0,
        roosts_at_night: false,
        tameable_mount: false,
    },
    SkyLifeRoutineDef {
        mob_id: "sky_drifter",
        day_activity: "feeding",
        night_activity: "roosting",
        feed_item: "common.items.food.meat.bird_raw",
        feed_interval_secs: 30.0,
        migration_period_secs: 150.0,
        roosts_at_night: true,
        tameable_mount: true,
    },
    SkyLifeRoutineDef {
        mob_id: "high_skylark",
        day_activity: "singing",
        night_activity: "nesting",
        feed_item: "common.items.crafting_ing.animal_misc.feather",
        feed_interval_secs: 20.0,
        migration_period_secs: 120.0,
        roosts_at_night: true,
        tameable_mount: false,
    },
    SkyLifeRoutineDef {
        mob_id: "sky_stalker",
        day_activity: "circling",
        night_activity: "night hunt",
        feed_item: "common.items.food.meat.bird_raw",
        feed_interval_secs: 40.0,
        migration_period_secs: 210.0,
        roosts_at_night: false,
        tameable_mount: false,
    },
];

pub fn sky_life_routine(mob_id: &str) -> Option<&'static SkyLifeRoutineDef> {
    SKY_LIFE_ROUTINES.iter().find(|r| r.mob_id == mob_id)
}

pub fn sky_life_is_night(hour: f32) -> bool {
    let h = hour.rem_euclid(24.0);
    h >= 20.0 || h < 5.0
}

pub fn sky_life_activity(mob_id: &str, hour: f32) -> &'static str {
    let Some(routine) = sky_life_routine(mob_id) else {
        return "soaring";
    };
    if sky_life_is_night(hour) {
        routine.night_activity
    } else {
        routine.day_activity
    }
}

pub fn sky_life_feeds(mob_id: &str, time: f64) -> bool {
    let Some(routine) = sky_life_routine(mob_id) else {
        return false;
    };
    let period = routine.feed_interval_secs.max(1.0) as f64;
    (time.rem_euclid(period)) < 5.0
}

pub fn sky_life_migration_target(current: usize, time: f64) -> usize {
    let period = SKY_LIFE_ROUTINES[1].migration_period_secs.max(1.0) as f64;
    let steps = (time / period).floor() as i64;
    let n = SKY_ISLANDS.len() as i64;
    ((current as i64 + steps).rem_euclid(n)) as usize
}

pub fn sky_life_migrating(mob_id: &str, time: f64) -> bool {
    let Some(routine) = sky_life_routine(mob_id) else {
        return false;
    };
    let period = routine.migration_period_secs.max(1.0) as f64;
    (time.rem_euclid(period)) < 8.0
}

pub fn sky_life_nest_pos(island: &SkyIslandDef) -> [i32; 2] {
    island_feature(island.id, IslandFeatureKind::Nest)
        .map(|f| feature_pos(island, f))
        .unwrap_or(island.center)
}

pub const TAME_MOUNT_MOB: &str = "sky_drifter";
pub const TAME_MOUNT_ITEM: &str = "common.items.food.meat.bird_raw";
pub const TAME_MOUNT_FOOD: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TameState {
    pub trust: f32,
    pub tamed: bool,
}

impl TameState {
    pub const fn new() -> Self {
        Self { trust: 0.0, tamed: false }
    }

    pub fn feed(&mut self, mob_id: &str) -> bool {
        if self.tamed || mob_id != TAME_MOUNT_MOB {
            return false;
        }
        self.trust += 1.0 / TAME_MOUNT_FOOD as f32;
        if self.trust >= 1.0 {
            self.trust = 1.0;
            self.tamed = true;
            return true;
        }
        false
    }

    pub fn can_ride(&self) -> bool { self.tamed }
}

impl Default for TameState {
    fn default() -> Self { Self::new() }
}

pub const CORIN_QUEST_GIVER: &str = "windwright_carpenter";

pub const LATE_ISLAND_QUESTS: [IslandQuestDef; 4] = [
    IslandQuestDef {
        id: "late_dock_timber",
        title: "Timber for the Dock",
        giver: CORIN_QUEST_GIVER,
        objective_item: "common.items.log.wood",
        objective_count: 6,
        reward_item: "common.items.utility.coins",
        reward_count: 30,
    },
    IslandQuestDef {
        id: "late_sail_cloth",
        title: "Cloth for the Envelope",
        giver: WINDWRIGHT_QUEST_GIVER,
        objective_item: "common.items.crafting_ing.cloth.linen",
        objective_count: 4,
        reward_item: "common.items.mineral.ingot.iron",
        reward_count: 3,
    },
    IslandQuestDef {
        id: "late_sky_iron",
        title: "Iron for the Keel",
        giver: CORIN_QUEST_GIVER,
        objective_item: "common.items.mineral.ingot.iron",
        objective_count: 2,
        reward_item: "common.items.mineral.gem.topaz",
        reward_count: 1,
    },
    IslandQuestDef {
        id: "late_final_choice",
        title: "The Windwright's Choice",
        giver: WINDWRIGHT_QUEST_GIVER,
        objective_item: "common.items.mineral.gem.topaz",
        objective_count: 2,
        reward_item: "",
        reward_count: 0,
    },
];

#[derive(Clone, Copy, Debug)]
pub struct QuestChoiceReward {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub reward_item: &'static str,
    pub reward_count: u32,
}

pub const LATE_QUEST_CHOICES: [QuestChoiceReward; 2] = [
    QuestChoiceReward {
        id: "chart_the_skies",
        label: "Chart the Skies",
        description: "Take the skyfarer's chart and a share of gems.",
        reward_item: "common.items.mineral.gem.diamond",
        reward_count: 3,
    },
    QuestChoiceReward {
        id: "pay_the_crew",
        label: "Pay the Crew",
        description: "Take the crew's purse in coins.",
        reward_item: "common.items.utility.coins",
        reward_count: 150,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct LateQuestLog {
    pub index: usize,
    pub choice: Option<u8>,
}

impl LateQuestLog {
    pub fn current(&self) -> Option<&'static IslandQuestDef> {
        LATE_ISLAND_QUESTS.get(self.index)
    }

    pub fn at_choice_point(&self) -> bool {
        self.index + 1 == LATE_ISLAND_QUESTS.len()
    }

    pub fn can_turn_in(&self, have: u32) -> bool {
        self.current().is_some_and(|q| have >= q.objective_count)
    }

    pub fn turn_in(&mut self, have: u32) -> Option<(&'static str, u32)> {
        let quest = *self.current()?;
        if self.at_choice_point() || have < quest.objective_count {
            return None;
        }
        self.index += 1;
        Some((quest.reward_item, quest.reward_count))
    }

    pub fn turn_in_choice(&mut self, have: u32, choice: usize) -> Option<(&'static str, u32)> {
        let quest = *self.current()?;
        if !self.at_choice_point() || have < quest.objective_count {
            return None;
        }
        let reward = LATE_QUEST_CHOICES.get(choice)?;
        self.choice = Some(choice as u8);
        self.index += 1;
        Some((reward.reward_item, reward.reward_count))
    }

    pub fn is_complete(&self) -> bool {
        self.index >= LATE_ISLAND_QUESTS.len() && self.choice.is_some()
    }

    pub fn chosen_reward(&self) -> Option<&'static QuestChoiceReward> {
        self.choice.and_then(|c| LATE_QUEST_CHOICES.get(c as usize))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct InvasionWaveDef {
    pub index: u8,
    pub mob_ids: &'static [&'static str],
    pub defender_ids: &'static [&'static str],
    pub clear_secs: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct BreachInvasionDef {
    pub id: &'static str,
    pub name: &'static str,
    pub cave_id: &'static str,
    pub target_island: &'static str,
    pub breach_offset: [i32; 2],
    pub waves: &'static [InvasionWaveDef],
    pub seal_item: &'static str,
    pub seal_count: u32,
}

pub const INVASION_WAVES: [InvasionWaveDef; 3] = [
    InvasionWaveDef {
        index: 1,
        mob_ids: &["abyss_snapper", "void_wraith"],
        defender_ids: &["delver_miner", "windwright_quartermaster"],
        clear_secs: 45.0,
    },
    InvasionWaveDef {
        index: 2,
        mob_ids: &["void_wraith", "mossdrake", "abyss_snapper"],
        defender_ids: &["delver_miner", "windwright_carpenter"],
        clear_secs: 60.0,
    },
    InvasionWaveDef {
        index: 3,
        mob_ids: &["magma_tyrant"],
        defender_ids: &["windwright_elder", "mine_foreman"],
        clear_secs: 90.0,
    },
];

pub const BREACH_INVASION: BreachInvasionDef = BreachInvasionDef {
    id: "deep_abyss_breach",
    name: "Deep Abyss Breach",
    cave_id: "deep_abyss_cave",
    target_island: "sunspire",
    breach_offset: [-6, 10],
    waves: &INVASION_WAVES,
    seal_item: "common.items.mineral.ore.cobalt",
    seal_count: 4,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvasionStage {
    Dormant,
    Wave(u8),
    Vulnerable,
    Sealed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InvasionState {
    pub stage: InvasionStage,
    pub timer: f32,
    pub wave_kills: u32,
}

impl InvasionState {
    pub const fn new() -> Self {
        Self { stage: InvasionStage::Dormant, timer: 0.0, wave_kills: 0 }
    }

    pub fn is_open(&self) -> bool {
        !matches!(self.stage, InvasionStage::Dormant | InvasionStage::Sealed)
    }

    pub fn start(&mut self) -> bool {
        if matches!(self.stage, InvasionStage::Dormant) {
            self.stage = InvasionStage::Wave(1);
            self.timer = INVASION_WAVES[0].clear_secs;
            self.wave_kills = 0;
            true
        } else {
            false
        }
    }

    pub fn tick(&mut self, dt: f32, defenders_present: bool) -> Option<InvasionStage> {
        let InvasionStage::Wave(n) = self.stage else {
            return None;
        };
        let rate = if defenders_present { 1.6 } else { 1.0 };
        self.timer -= dt.max(0.0) * rate;
        if self.timer <= 0.0 {
            if n as usize >= INVASION_WAVES.len() {
                self.stage = InvasionStage::Vulnerable;
            } else {
                let next = INVASION_WAVES[n as usize];
                self.stage = InvasionStage::Wave(next.index);
                self.timer = next.clear_secs;
                self.wave_kills += 1;
            }
            return Some(self.stage);
        }
        None
    }

    pub fn current_wave(&self) -> Option<&'static InvasionWaveDef> {
        match self.stage {
            InvasionStage::Wave(n) => INVASION_WAVES.iter().find(|w| w.index == n),
            _ => None,
        }
    }

    pub fn try_seal(&mut self, have: u32) -> bool {
        if self.stage == InvasionStage::Vulnerable && have >= BREACH_INVASION.seal_count {
            self.stage = InvasionStage::Sealed;
            true
        } else {
            false
        }
    }
}

impl Default for InvasionState {
    fn default() -> Self { Self::new() }
}

pub fn breach_pos() -> [i32; 2] {
    let island = sky_island(BREACH_INVASION.target_island).expect("breach island");
    [
        island.center[0] + BREACH_INVASION.breach_offset[0],
        island.center[1] + BREACH_INVASION.breach_offset[1],
    ]
}

#[derive(Clone, Copy, Debug)]
pub struct CaveLakeDef {
    pub id: &'static str,
    pub name: &'static str,
    pub cave_id: &'static str,
    pub offset: [i32; 2],
    pub radius: i32,
    pub fish_name: &'static str,
    pub fish_item: &'static str,
}

pub const CAVE_LAKES: [CaveLakeDef; 3] = [
    CaveLakeDef {
        id: "moss_fish_pool",
        name: "Moss Carp Pool",
        cave_id: "moss_cave",
        offset: [5, 2],
        radius: 3,
        fish_name: "Moss Carp",
        fish_item: "common.items.food.fish.river_minnow",
    },
    CaveLakeDef {
        id: "ice_fish_pool",
        name: "Ice Trout Pool",
        cave_id: "ice_cave",
        offset: [5, -2],
        radius: 3,
        fish_name: "Ice Trout",
        fish_item: "common.items.food.fish.silver_trout",
    },
    CaveLakeDef {
        id: "abyss_fish_pool",
        name: "Abyss Roach Pool",
        cave_id: "deep_abyss_cave",
        offset: [-6, 3],
        radius: 3,
        fish_name: "Abyss Roach",
        fish_item: "common.items.food.fish.lake_roach",
    },
];

pub fn cave_lake(id: &str) -> Option<&'static CaveLakeDef> {
    CAVE_LAKES.iter().find(|lake| lake.id == id)
}

#[derive(Clone, Copy, Debug)]
pub struct CavePlantDef {
    pub id: &'static str,
    pub name: &'static str,
    pub cave_id: &'static str,
    pub block: BlockKind,
    pub color: [u8; 3],
    pub seed_item: &'static str,
    pub produce_item: &'static str,
    pub grow_secs: f32,
}

pub const CAVE_PLANTS: [CavePlantDef; 3] = [
    CavePlantDef {
        id: "glowcap_mushroom",
        name: "Glowcap Mushroom",
        cave_id: "fungal_glow_cave",
        block: BlockKind::MushroomShelf,
        color: [112, 240, 216],
        seed_item: "common.items.crafting_ing.animal_misc.viscous_ooze",
        produce_item: "common.items.crafting_ing.animal_misc.viscous_ooze",
        grow_secs: 90.0,
    },
    CavePlantDef {
        id: "moss_shoot",
        name: "Moss Shoot",
        cave_id: "moss_cave",
        block: BlockKind::MossLight,
        color: [128, 168, 96],
        seed_item: "common.items.crafting_ing.stones",
        produce_item: "common.items.crafting_ing.stones",
        grow_secs: 60.0,
    },
    CavePlantDef {
        id: "crystal_bud",
        name: "Crystal Bud",
        cave_id: "crystal_cave",
        block: BlockKind::CrystalCluster,
        color: [188, 224, 255],
        seed_item: "common.items.mineral.gem.amethyst",
        produce_item: "common.items.mineral.gem.amethyst",
        grow_secs: 120.0,
    },
];

pub fn cave_plant(id: &str) -> Option<&'static CavePlantDef> {
    CAVE_PLANTS.iter().find(|plant| plant.id == id)
}

pub fn cave_plant_growth(plant: &CavePlantDef, elapsed: f32) -> f32 {
    (elapsed / plant.grow_secs.max(1.0)).clamp(0.0, 1.0)
}

pub fn cave_plant_ripe(plant: &CavePlantDef, elapsed: f32) -> bool {
    cave_plant_growth(plant, elapsed) >= 1.0
}

#[derive(Clone, Copy, Debug)]
pub struct CaveNightDef {
    pub mob_id: &'static str,
    pub cave_id: &'static str,
    pub active_from_hour: f32,
    pub active_until_hour: f32,
}

pub const CAVE_NIGHT_MOBS: [CaveNightDef; 4] = [
    CaveNightDef { mob_id: "void_wraith", cave_id: "deep_abyss_cave", active_from_hour: 20.0, active_until_hour: 5.0 },
    CaveNightDef { mob_id: "glowcap_spider", cave_id: "fungal_glow_cave", active_from_hour: 19.0, active_until_hour: 5.0 },
    CaveNightDef { mob_id: "rime_asp", cave_id: "ice_cave", active_from_hour: 21.0, active_until_hour: 4.0 },
    CaveNightDef { mob_id: "moss_crawler", cave_id: "moss_cave", active_from_hour: 20.0, active_until_hour: 5.0 },
];

pub fn cave_night_mob(mob_id: &str) -> Option<&'static CaveNightDef> {
    CAVE_NIGHT_MOBS.iter().find(|m| m.mob_id == mob_id)
}

pub fn cave_night_mob_active(mob_id: &str, hour: f32) -> bool {
    let Some(def) = cave_night_mob(mob_id) else {
        return false;
    };
    let h = hour.rem_euclid(24.0);
    if def.active_from_hour > def.active_until_hour {
        h >= def.active_from_hour || h < def.active_until_hour
    } else {
        h >= def.active_from_hour && h < def.active_until_hour
    }
}

// ---------------------------------------------------------------------------
// Round 8: use-key interactions, airship upgrades, sky homes, sky bosses and
// group behaviour for sky life
// ---------------------------------------------------------------------------

pub const SKY_SHIPWRIGHT_ID: &str = "windwright_shipwright";

#[derive(Clone, Copy, Debug)]
pub struct AirshipUpgradeDef {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub cost_item: &'static str,
    pub cost_count: u32,
}

pub const AIRSHIP_UPGRADES: [AirshipUpgradeDef; 4] = [
    AirshipUpgradeDef {
        id: "bigger_hold",
        name: "Bigger Hold",
        description: "Adds 8 cargo slots to the airship.",
        cost_item: "common.items.log.wood",
        cost_count: 8,
    },
    AirshipUpgradeDef {
        id: "better_lift",
        name: "Better Lift",
        description: "Adds 4 speed and 15 hull to the airship.",
        cost_item: "common.items.crafting_ing.cloth.linen",
        cost_count: 6,
    },
    AirshipUpgradeDef {
        id: "storm_lantern",
        name: "Storm Lantern",
        description: "Halves gust and lightning damage to the airship.",
        cost_item: "common.items.mineral.ingot.iron",
        cost_count: 4,
    },
    AirshipUpgradeDef {
        id: "sky_harpoon",
        name: "Sky Harpoon",
        description: "Fires a harpoon at a target within 30 blocks for 18 damage.",
        cost_item: "common.items.mineral.ore.cobalt",
        cost_count: 3,
    },
];

pub fn airship_upgrade(id: &str) -> Option<&'static AirshipUpgradeDef> {
    AIRSHIP_UPGRADES.iter().find(|u| u.id == id)
}

pub const AIRSHIP_HARPOON_RANGE: f32 = 30.0;
pub const AIRSHIP_HARPOON_DAMAGE: f32 = 18.0;

/// Result of pressing the use key next to a sky object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyUseResult {
    Fed,
    Tamed,
    Boarded,
    Left,
    Planted,
    Harvested(&'static str),
    TooFar,
    MissingItem,
    NotReady,
    NoRoom,
    WrongTarget,
}

/// Use key range for sky use interactions, in blocks.
pub const SKY_USE_RANGE: f32 = 4.0;

/// Use key on a skydrifter: feed one food item to raise trust and tame it.
pub fn use_feed_skydrifter(
    tame: &mut TameState,
    mob_id: &str,
    have_food: bool,
    distance: f32,
) -> SkyUseResult {
    if distance > SKY_USE_RANGE {
        return SkyUseResult::TooFar;
    }
    if mob_id != TAME_MOUNT_MOB {
        return SkyUseResult::WrongTarget;
    }
    if !have_food {
        return SkyUseResult::MissingItem;
    }
    if tame.tamed {
        return SkyUseResult::Fed;
    }
    if tame.feed(mob_id) {
        SkyUseResult::Tamed
    } else {
        SkyUseResult::Fed
    }
}

/// Use key next to the airship: board it as a passenger or pilot.
pub fn use_board_airship(ship: &mut AirshipState, distance: f32) -> SkyUseResult {
    if distance > 6.0 {
        return SkyUseResult::TooFar;
    }
    if ship.wrecked {
        return SkyUseResult::NotReady;
    }
    if ship.board() {
        SkyUseResult::Boarded
    } else {
        SkyUseResult::NoRoom
    }
}

/// Use key next to the airship while aboard: leave it.
pub fn use_leave_airship(ship: &mut AirshipState, distance: f32) -> SkyUseResult {
    if distance > 8.0 {
        return SkyUseResult::TooFar;
    }
    if ship.passengers == 0 {
        return SkyUseResult::NotReady;
    }
    ship.leave();
    SkyUseResult::Left
}

/// Use key on a cave plant patch: plant a seed when the patch is empty.
pub fn use_plant_cave(
    plant: &CavePlantDef,
    elapsed: &mut Option<f32>,
    have_seed: bool,
    distance: f32,
) -> SkyUseResult {
    if distance > SKY_USE_RANGE {
        return SkyUseResult::TooFar;
    }
    if elapsed.is_some() {
        return SkyUseResult::NotReady;
    }
    if !have_seed {
        return SkyUseResult::MissingItem;
    }
    *elapsed = Some(0.0);
    SkyUseResult::Planted
}

/// Use key on a cave plant patch: harvest it when ripe, then clear the patch.
pub fn use_harvest_cave(
    plant: &CavePlantDef,
    elapsed: &mut Option<f32>,
    distance: f32,
) -> SkyUseResult {
    if distance > SKY_USE_RANGE {
        return SkyUseResult::TooFar;
    }
    let Some(age) = *elapsed else {
        return SkyUseResult::WrongTarget;
    };
    if !cave_plant_ripe(plant, age) {
        return SkyUseResult::NotReady;
    }
    *elapsed = None;
    SkyUseResult::Harvested(plant.produce_item)
}

pub fn tick_cave_plant(elapsed: &mut Option<f32>, dt: f32) {
    if let Some(age) = elapsed {
        *age += dt.max(0.0);
    }
}

// Sky homes ------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct SkyHomePlotDef {
    pub island: &'static str,
    pub name: &'static str,
    pub offset: [i32; 2],
}

pub const SKY_HOME_PLOTS: [SkyHomePlotDef; 6] = [
    SkyHomePlotDef { island: "aerie_verde", name: "Verde Roost", offset: [-10, 8] },
    SkyHomePlotDef { island: "glass_crown", name: "Crown Terrace", offset: [10, 8] },
    SkyHomePlotDef { island: "stormspire", name: "Spire Landing", offset: [-8, 10] },
    SkyHomePlotDef { island: "cinderfloat", name: "Cinder Shelf", offset: [8, 10] },
    SkyHomePlotDef { island: "duskhollow", name: "Dusk Hollow Home", offset: [10, -8] },
    SkyHomePlotDef { island: "sunspire", name: "Sunspire Home", offset: [-10, -8] },
];

pub const HOME_CLAIM_COST: [(&str, u32); 2] = [
    ("common.items.log.wood", 8),
    ("common.items.crafting_ing.stones", 6),
];
pub const HOME_CHEST_COST: [(&str, u32); 2] = [
    ("common.items.log.wood", 4),
    ("common.items.mineral.ingot.iron", 1),
];
pub const HOME_BED_COST: [(&str, u32); 2] = [
    ("common.items.crafting_ing.cloth.linen", 2),
    ("common.items.log.wood", 3),
];
pub const HOME_WAYSTONE_COST: [(&str, u32); 2] = [
    ("common.items.mineral.gem.topaz", 1),
    ("common.items.crafting_ing.stones", 4),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct HomeState {
    pub claimed: bool,
    pub chest: bool,
    pub bed: bool,
    pub waystone: bool,
}

impl HomeState {
    pub fn claim(&mut self) -> bool {
        if self.claimed { false } else { self.claimed = true; true }
    }
    pub fn build_chest(&mut self) -> bool {
        if self.claimed && !self.chest { self.chest = true; true } else { false }
    }
    pub fn build_bed(&mut self) -> bool {
        if self.claimed && !self.bed { self.bed = true; true } else { false }
    }
    pub fn build_waystone(&mut self) -> bool {
        if self.claimed && !self.waystone { self.waystone = true; true } else { false }
    }
    pub fn is_complete(&self) -> bool {
        self.claimed && self.chest && self.bed && self.waystone
    }
    /// True when the player can come back to the home waystone.
    pub fn can_return(&self) -> bool {
        self.claimed && self.waystone
    }
}

pub fn sky_home_plot(island_id: &str) -> Option<&'static SkyHomePlotDef> {
    SKY_HOME_PLOTS.iter().find(|plot| plot.island == island_id)
}

/// World column of an island's home plot.
pub fn sky_home_plot_pos(island_id: &str) -> Option<[i32; 2]> {
    let island = sky_island(island_id)?;
    let plot = sky_home_plot(island_id)?;
    Some([island.center[0] + plot.offset[0], island.center[1] + plot.offset[1]])
}

/// Return point of a claimed home waystone: (x, y, z).
pub fn sky_home_return_pos(island_id: &str, home: &HomeState) -> Option<[i32; 3]> {
    if !home.can_return() {
        return None;
    }
    let island = sky_island(island_id)?;
    let plot = sky_home_plot_pos(island_id)?;
    Some([plot[0], plot[1], island.altitude + 1])
}

// Sky bosses -----------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct SkyBossDef {
    pub id: &'static str,
    pub name: &'static str,
    pub mob_id: &'static str,
    pub island: &'static str,
    pub spawn_offset: [i32; 2],
    pub spawn_at_breach: bool,
    pub phases: [CaveBossPhaseDef; 3],
    pub unique_drop: &'static str,
    pub sound_family: &'static str,
    pub model: &'static str,
}

pub const SKY_BOSSES: [SkyBossDef; 2] = [
    SkyBossDef {
        id: "dusk_stormcaller",
        name: "Dusk Stormcaller",
        mob_id: "dusk_stormcaller",
        island: "duskhollow",
        spawn_offset: [8, -10],
        spawn_at_breach: false,
        phases: [
            CaveBossPhaseDef { name: "Storm Rise", health_above: 0.66, ability: "gust_slam", damage: 12.0 },
            CaveBossPhaseDef { name: "Thunder Ring", health_above: 0.33, ability: "lightning_ring", damage: 16.0 },
            CaveBossPhaseDef { name: "Dusk Tempest", health_above: 0.0, ability: "tempest", damage: 22.0 },
        ],
        unique_drop: "common.items.crafting_ing.animal_misc.dusk_storm_heart",
        sound_family: "duskstormcaller",
        model: "assets/voxygen/voxel/overworld_mobs/dusk_stormcaller.vox",
    },
    SkyBossDef {
        id: "sunspire_abyss_warden",
        name: "Sunspire Abyss Warden",
        mob_id: "sunspire_abyss_warden",
        island: "sunspire",
        spawn_offset: [0, 0],
        spawn_at_breach: true,
        phases: [
            CaveBossPhaseDef { name: "Breach Guard", health_above: 0.66, ability: "abyss_slam", damage: 14.0 },
            CaveBossPhaseDef { name: "Void Ring", health_above: 0.33, ability: "void_ring", damage: 18.0 },
            CaveBossPhaseDef { name: "Sunfall", health_above: 0.0, ability: "sunfall", damage: 24.0 },
        ],
        unique_drop: "common.items.crafting_ing.animal_misc.sunspire_abyss_eye",
        sound_family: "sunspirewarden",
        model: "assets/voxygen/voxel/overworld_mobs/sunspire_abyss_warden.vox",
    },
];

pub fn sky_boss(id: &str) -> Option<&'static SkyBossDef> {
    SKY_BOSSES.iter().find(|boss| boss.id == id || boss.mob_id == id)
}

pub fn sky_boss_phase_for_health(boss: &SkyBossDef, health_fraction: f32) -> usize {
    let fraction = health_fraction.clamp(0.0, 1.0);
    boss.phases
        .iter()
        .position(|phase| fraction > phase.health_above)
        .unwrap_or(boss.phases.len() - 1)
}

pub fn sky_boss_spawn_pos(boss: &SkyBossDef) -> [i32; 2] {
    if boss.spawn_at_breach {
        return breach_pos();
    }
    let island = sky_island(boss.island).expect("sky boss island");
    [
        island.center[0] + boss.spawn_offset[0],
        island.center[1] + boss.spawn_offset[1],
    ]
}

// Group behaviour for sky life -----------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct SkyGroupDef {
    pub mob_id: &'static str,
    pub formation: &'static str,
    pub spacing: f32,
    pub cohesion: f32,
    pub scatter_radius: f32,
    pub panic_radius: f32,
}

pub const SKY_GROUPS: [SkyGroupDef; 4] = [
    SkyGroupDef { mob_id: "sky_whale", formation: "pod", spacing: 9.0, cohesion: 0.6, scatter_radius: 18.0, panic_radius: 30.0 },
    SkyGroupDef { mob_id: "sky_drifter", formation: "herd", spacing: 5.0, cohesion: 0.8, scatter_radius: 14.0, panic_radius: 24.0 },
    SkyGroupDef { mob_id: "high_skylark", formation: "flock", spacing: 3.0, cohesion: 1.0, scatter_radius: 12.0, panic_radius: 20.0 },
    SkyGroupDef { mob_id: "sky_stalker", formation: "pack", spacing: 7.0, cohesion: 0.7, scatter_radius: 16.0, panic_radius: 28.0 },
];

pub fn sky_group(mob_id: &str) -> Option<&'static SkyGroupDef> {
    SKY_GROUPS.iter().find(|group| group.mob_id == mob_id)
}

/// Offset of a group member around the leader. Members keep formation as the
/// leader moves, so the herd or flock moves as one.
pub fn sky_group_offset(group: &SkyGroupDef, index: usize, time: f32) -> Vec3<f32> {
    let n = SKY_GROUPS.len().max(1) as f32;
    let angle = if group.formation == "flock" {
        (index as f32 * 2.4 + time * 0.3) % std::f32::consts::TAU
    } else {
        index as f32 / n * std::f32::consts::TAU + time * 0.1
    };
    let r = group.spacing * (1.0 + (index / 4) as f32 * 0.55);
    Vec3::new(angle.cos() * r, angle.sin() * r, (index % 3) as f32 * 0.8 - 0.8)
}

/// Push away from the airship when it flies near the group. None outside range.
pub fn sky_group_scatter(group: &SkyGroupDef, member_pos: Vec3<f32>, airship_pos: Vec3<f32>) -> Option<Vec3<f32>> {
    let away = member_pos - airship_pos;
    if away.magnitude() > group.scatter_radius {
        return None;
    }
    away.try_normalized().map(|dir| dir * group.cohesion * 12.0)
}

/// Push away in panic when lightning strikes near the group.
pub fn sky_group_panic(group: &SkyGroupDef, member_pos: Vec3<f32>, lightning_pos: Vec3<f32>) -> Option<Vec3<f32>> {
    let away = member_pos - lightning_pos;
    if away.magnitude() > group.panic_radius {
        return None;
    }
    away.try_normalized().map(|dir| dir * group.cohesion * 18.0)
}

// ---------------------------------------------------------------------------
// Round 9: client-bound sky content, pirates, island looks, docks/routes and
// moving air
// ---------------------------------------------------------------------------

/// A pirate airship that hunts a trade route.
#[derive(Clone, Copy, Debug)]
pub struct SkyPirateDef {
    pub id: &'static str,
    pub name: &'static str,
    pub route_id: &'static str,
    pub hull_max: f32,
    pub speed: f32,
    pub attack_range: f32,
    pub damage_per_sec: f32,
    pub board_range: f32,
    pub loot_item: &'static str,
    pub loot_count: u32,
    pub bounty_coins: u32,
}

pub const SKY_PIRATES: [SkyPirateDef; 3] = [
    SkyPirateDef {
        id: "red_keel",
        name: "Red Keel",
        route_id: "verde_crown_run",
        hull_max: 60.0,
        speed: 7.0,
        attack_range: 28.0,
        damage_per_sec: 5.0,
        board_range: 7.0,
        loot_item: "common.items.crafting_ing.cloth.linen",
        loot_count: 3,
        bounty_coins: 35,
    },
    SkyPirateDef {
        id: "storm_jackdaw",
        name: "Storm Jackdaw",
        route_id: "storm_dusk_run",
        hull_max: 80.0,
        speed: 8.0,
        attack_range: 32.0,
        damage_per_sec: 7.0,
        board_range: 7.0,
        loot_item: "common.items.mineral.gem.topaz",
        loot_count: 2,
        bounty_coins: 55,
    },
    SkyPirateDef {
        id: "ash_hook",
        name: "Ash Hook",
        route_id: "cinder_sun_run",
        hull_max: 100.0,
        speed: 6.0,
        attack_range: 30.0,
        damage_per_sec: 9.0,
        board_range: 7.0,
        loot_item: "common.items.mineral.ingot.iron",
        loot_count: 3,
        bounty_coins: 70,
    },
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyPirateState {
    pub id: &'static str,
    pub hull: f32,
    pub pos: [f32; 3],
    pub heading: f32,
    pub attacking: bool,
    pub boarded: bool,
    pub taken: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PirateReward {
    pub item: &'static str,
    pub count: u32,
    pub coins: u32,
}

pub fn sky_pirate(id: &str) -> Option<&'static SkyPirateDef> {
    SKY_PIRATES.iter().find(|pirate| pirate.id == id)
}

/// Mid-point of the pirate's route, high above the islands.
pub fn sky_pirate_spawn_pos(def: &SkyPirateDef) -> [f32; 3] {
    let route = trade_route(def.route_id);
    let (a, b) = route
        .and_then(|r| Some((sky_island(r.from)?, sky_island(r.to)?)))
        .unwrap_or_else(|| {
            let isl = &SKY_ISLANDS[0];
            (isl, isl)
        });
    [
        (a.center[0] + b.center[0]) as f32 / 2.0 + 12.0,
        (a.center[1] + b.center[1]) as f32 / 2.0 + 12.0,
        (a.altitude + b.altitude) as f32 / 2.0 + 18.0,
    ]
}

pub fn sky_pirate_state(def: &SkyPirateDef) -> SkyPirateState {
    SkyPirateState {
        id: def.id,
        hull: def.hull_max,
        pos: sky_pirate_spawn_pos(def),
        heading: 0.0,
        attacking: false,
        boarded: false,
        taken: false,
    }
}

/// Move a pirate toward a target and return the damage it deals this tick.
pub fn sky_pirate_tick(
    def: &SkyPirateDef,
    state: &mut SkyPirateState,
    target_pos: Option<Vec3<f32>>,
    dt: f32,
) -> f32 {
    if state.taken || dt <= 0.0 {
        state.attacking = false;
        return 0.0;
    }
    let Some(target) = target_pos else {
        state.attacking = false;
        return 0.0;
    };
    let cur = Vec3::from(state.pos);
    let delta = target - cur;
    let dist = delta.magnitude();
    if dist > def.attack_range {
        let step = def.speed * dt.min(0.25);
        let new_pos = cur + delta.try_normalized().unwrap_or(Vec3::zero()) * step.min(dist);
        state.pos = [new_pos.x, new_pos.y, new_pos.z];
        state.heading = delta.y.atan2(delta.x);
        state.attacking = false;
        0.0
    } else {
        state.heading = delta.y.atan2(delta.x);
        state.attacking = true;
        def.damage_per_sec * dt.min(0.25)
    }
}

/// Fire on a pirate from the player's deck. Returns hull damage applied.
pub fn sky_pirate_deck_fire(
    def: &SkyPirateDef,
    state: &mut SkyPirateState,
    from_pos: Vec3<f32>,
    range: f32,
    damage: f32,
) -> Option<f32> {
    if state.taken || damage <= 0.0 {
        return None;
    }
    if Vec3::from(state.pos).distance(from_pos) > range {
        return None;
    }
    let applied = damage.min(state.hull.max(0.0));
    state.hull = (state.hull - applied).max(0.0);
    Some(applied)
}

/// Board a pirate ship after its hull is broken below half. Returns true on success.
pub fn sky_pirate_board(def: &SkyPirateDef, state: &mut SkyPirateState, player_pos: Vec3<f32>) -> bool {
    if state.taken || state.boarded {
        return false;
    }
    if state.hull > def.hull_max * 0.5 {
        return false;
    }
    if Vec3::from(state.pos).distance(player_pos) > def.board_range {
        return false;
    }
    state.boarded = true;
    true
}

/// Take a boarded pirate ship for its loot and bounty.
pub fn sky_pirate_take(def: &SkyPirateDef, state: &mut SkyPirateState) -> Option<PirateReward> {
    if state.taken || !state.boarded {
        return None;
    }
    state.taken = true;
    Some(PirateReward {
        item: def.loot_item,
        count: def.loot_count,
        coins: def.bounty_coins,
    })
}

/// One scheduled trade run between two sky islands.
#[derive(Clone, Copy, Debug)]
pub struct TradeRouteDef {
    pub id: &'static str,
    pub name: &'static str,
    pub from: &'static str,
    pub to: &'static str,
    pub depart_interval_secs: f32,
    pub depart_offset_secs: f32,
    pub duration_secs: f32,
    pub cargo_item: &'static str,
    pub cargo_amount: u32,
    pub cargo_price: u32,
    pub pay_coins: u32,
}

pub const TRADE_ROUTES: [TradeRouteDef; 6] = [
    TradeRouteDef {
        id: "verde_crown_run",
        name: "Verde Crown Cloth Run",
        from: "aerie_verde",
        to: "glass_crown",
        depart_interval_secs: 180.0,
        depart_offset_secs: 20.0,
        duration_secs: 90.0,
        cargo_item: "common.items.crafting_ing.cloth.linen",
        cargo_amount: 2,
        cargo_price: 12,
        pay_coins: 30,
    },
    TradeRouteDef {
        id: "storm_dusk_run",
        name: "Storm Dusk Gem Run",
        from: "stormspire",
        to: "duskhollow",
        depart_interval_secs: 240.0,
        depart_offset_secs: 60.0,
        duration_secs: 110.0,
        cargo_item: "common.items.mineral.gem.topaz",
        cargo_amount: 1,
        cargo_price: 25,
        pay_coins: 55,
    },
    TradeRouteDef {
        id: "cinder_sun_run",
        name: "Cinder Sun Iron Run",
        from: "cinderfloat",
        to: "sunspire",
        depart_interval_secs: 210.0,
        depart_offset_secs: 100.0,
        duration_secs: 100.0,
        cargo_item: "common.items.mineral.ingot.iron",
        cargo_amount: 2,
        cargo_price: 20,
        pay_coins: 45,
    },
    TradeRouteDef {
        id: "crown_verde_run",
        name: "Crown Verde Timber Run",
        from: "glass_crown",
        to: "aerie_verde",
        depart_interval_secs: 200.0,
        depart_offset_secs: 40.0,
        duration_secs: 90.0,
        cargo_item: "common.items.log.wood",
        cargo_amount: 4,
        cargo_price: 10,
        pay_coins: 26,
    },
    TradeRouteDef {
        id: "dusk_storm_run",
        name: "Dusk Storm Emerald Run",
        from: "duskhollow",
        to: "stormspire",
        depart_interval_secs: 260.0,
        depart_offset_secs: 80.0,
        duration_secs: 115.0,
        cargo_item: "common.items.mineral.gem.emerald",
        cargo_amount: 1,
        cargo_price: 30,
        pay_coins: 65,
    },
    TradeRouteDef {
        id: "sun_cinder_run",
        name: "Sun Cinder Meat Run",
        from: "sunspire",
        to: "cinderfloat",
        depart_interval_secs: 230.0,
        depart_offset_secs: 130.0,
        duration_secs: 105.0,
        cargo_item: "common.items.food.meat.bird_raw",
        cargo_amount: 2,
        cargo_price: 8,
        pay_coins: 24,
    },
];

pub fn trade_route(id: &str) -> Option<&'static TradeRouteDef> {
    TRADE_ROUTES.iter().find(|route| route.id == id)
}

/// Routes that leave from a dock on `island`.
pub fn trade_routes_from(island: &str) -> impl Iterator<Item = &'static TradeRouteDef> {
    TRADE_ROUTES.iter().filter(move |route| route.from == island)
}

/// Absolute time of the next departure at or after `time`.
pub fn route_departure_at(route: &TradeRouteDef, time: f64) -> f64 {
    let period = route.depart_interval_secs.max(1.0) as f64;
    let shifted = (time - route.depart_offset_secs as f64).rem_euclid(period);
    let wait = (period - shifted).rem_euclid(period);
    time + wait
}

/// Seconds until the next scheduled departure.
pub fn route_departure_in(route: &TradeRouteDef, time: f64) -> f32 {
    (route_departure_at(route, time) - time) as f32
}

/// Price of one unit of cargo on a route.
pub fn route_cargo_price(route: &TradeRouteDef, item: &str) -> Option<u32> {
    (route.cargo_item == item).then_some(route.cargo_price)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunJoinError {
    UnknownRoute,
    NotAtDock,
    NoCargo,
    AlreadyRunning,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TradeRunState {
    pub route_id: &'static str,
    pub started_at: f64,
    pub arrives_at: f64,
    pub paid: bool,
}

impl TradeRunState {
    pub fn new(route: &TradeRouteDef, time: f64) -> Self {
        Self {
            route_id: route.id,
            started_at: time,
            arrives_at: time + route.duration_secs as f64,
            paid: false,
        }
    }

    pub fn remaining(&self, time: f64) -> f32 {
        (self.arrives_at - time).max(0.0) as f32
    }

    pub fn arrival_time(&self) -> f64 {
        self.arrives_at
    }

    pub fn is_done(&self, time: f64) -> bool {
        time >= self.arrives_at
    }
}

/// Join a scheduled trade run from a dock. The cargo must be in the hold.
pub fn join_trade_run(
    route: &TradeRouteDef,
    time: f64,
    at_from_dock: bool,
    cargo_loaded: bool,
    already_running: bool,
) -> Result<TradeRunState, RunJoinError> {
    if already_running {
        return Err(RunJoinError::AlreadyRunning);
    }
    if !at_from_dock {
        return Err(RunJoinError::NotAtDock);
    }
    if !cargo_loaded {
        return Err(RunJoinError::NoCargo);
    }
    Ok(TradeRunState::new(route, time))
}

/// Collect the run pay once when the ship reaches the destination dock.
pub fn collect_trade_run_pay(run: &mut TradeRunState, time: f64) -> Option<u32> {
    if run.paid || !run.is_done(time) {
        return None;
    }
    run.paid = true;
    trade_route(run.route_id).map(|route| route.pay_coins)
}

/// One moving vertical wind column. Updrafts lift a glider and airship;
/// downdrafts push them down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerticalWindKind {
    Updraft,
    Downdraft,
}

#[derive(Clone, Copy, Debug)]
pub struct VerticalWindDef {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: VerticalWindKind,
    pub center: [i32; 2],
    pub radius: i32,
    pub min_y: i32,
    pub max_y: i32,
    pub strength: f32,
}

pub const VERTICAL_WINDS: [VerticalWindDef; 6] = [
    VerticalWindDef { id: "verde_lift", name: "Verde Updraft", kind: VerticalWindKind::Updraft, center: [585, 520], radius: 12, min_y: 170, max_y: 430, strength: 8.0 },
    VerticalWindDef { id: "crown_drop", name: "Crown Downdraft", kind: VerticalWindKind::Downdraft, center: [612, 512], radius: 12, min_y: 180, max_y: 445, strength: 7.0 },
    VerticalWindDef { id: "spire_lift", name: "Spire Updraft", kind: VerticalWindKind::Updraft, center: [632, 650], radius: 12, min_y: 170, max_y: 478, strength: 9.0 },
    VerticalWindDef { id: "cinder_drop", name: "Cinder Downdraft", kind: VerticalWindKind::Downdraft, center: [520, 620], radius: 12, min_y: 180, max_y: 435, strength: 8.0 },
    VerticalWindDef { id: "dusk_lift", name: "Dusk Updraft", kind: VerticalWindKind::Updraft, center: [705, 650], radius: 12, min_y: 170, max_y: 460, strength: 8.5 },
    VerticalWindDef { id: "sun_drop", name: "Sun Downdraft", kind: VerticalWindKind::Downdraft, center: [500, 685], radius: 12, min_y: 180, max_y: 445, strength: 7.5 },
];

pub fn vertical_wind(id: &str) -> Option<&'static VerticalWindDef> {
    VERTICAL_WINDS.iter().find(|w| w.id == id)
}

/// Vertical push at `pos` in blocks/second. Positive z is up.
pub fn vertical_wind_at(pos: Vec3<f32>) -> Vec3<f32> {
    let mut push = 0.0;
    for wind in &VERTICAL_WINDS {
        let dx = pos.x - wind.center[0] as f32;
        let dy = pos.y - wind.center[1] as f32;
        if (dx * dx + dy * dy).sqrt() > wind.radius as f32 {
            continue;
        }
        if pos.z < wind.min_y as f32 || pos.z > wind.max_y as f32 {
            continue;
        }
        push += match wind.kind {
            VerticalWindKind::Updraft => wind.strength,
            VerticalWindKind::Downdraft => -wind.strength,
        };
    }
    Vec3::new(0.0, 0.0, push)
}

/// Apply moving air to a glider or airship velocity.
pub fn apply_vertical_wind(vel: &mut Vec3<f32>, pos: Vec3<f32>, dt: f32) {
    vel.z += vertical_wind_at(pos).z * dt;
}

/// A solid cloud platform high in the sky. The player can land on it.
#[derive(Clone, Copy, Debug)]
pub struct CloudPlatformDef {
    pub id: &'static str,
    pub name: &'static str,
    pub island: &'static str,
    pub center: [i32; 2],
    pub radius: i32,
    pub top_y: i32,
    pub thickness: i32,
    pub color: [u8; 3],
}

pub const CLOUD_PLATFORMS: [CloudPlatformDef; 4] = [
    CloudPlatformDef { id: "verde_cloud_step", name: "Verde Cloud Step", island: "aerie_verde", center: [585, 520], radius: 8, top_y: 380, thickness: 3, color: [236, 240, 248] },
    CloudPlatformDef { id: "crown_cloud_step", name: "Crown Cloud Step", island: "glass_crown", center: [612, 512], radius: 7, top_y: 400, thickness: 3, color: [224, 236, 250] },
    CloudPlatformDef { id: "spire_cloud_step", name: "Spire Cloud Step", island: "stormspire", center: [632, 650], radius: 8, top_y: 420, thickness: 3, color: [210, 222, 238] },
    CloudPlatformDef { id: "dusk_cloud_step", name: "Dusk Cloud Step", island: "duskhollow", center: [705, 650], radius: 7, top_y: 410, thickness: 3, color: [196, 204, 224] },
];

pub fn cloud_platform(id: &str) -> Option<&'static CloudPlatformDef> {
    CLOUD_PLATFORMS.iter().find(|platform| platform.id == id)
}

/// The cloud platform under a position when the position is at its top.
pub fn cloud_platform_at(pos: Vec3<f32>) -> Option<&'static CloudPlatformDef> {
    CLOUD_PLATFORMS.iter().find(|platform| {
        let dx = pos.x - platform.center[0] as f32;
        let dy = pos.y - platform.center[1] as f32;
        let horizontal = (dx * dx + dy * dy).sqrt() <= platform.radius as f32
            && pos.z >= (platform.top_y - platform.thickness) as f32
            && pos.z <= platform.top_y as f32 + 0.6;
        horizontal
    })
}

/// One distinct look for each sky island: its own ground block and texture,
/// plant texture and creature set. No two islands share a set.
#[derive(Clone, Copy, Debug)]
pub struct IslandLookDef {
    pub island: &'static str,
    pub ground_block: BlockKind,
    pub ground_art: &'static str,
    pub ground_color: [u8; 3],
    pub accent_color: [u8; 3],
    pub plant_id: &'static str,
    pub plant_name: &'static str,
    pub plant_texture: &'static str,
    pub plant_item: &'static str,
    pub creatures: &'static [&'static str],
}

pub const ISLAND_LOOKS: [IslandLookDef; 6] = [
    IslandLookDef {
        island: "aerie_verde",
        ground_block: BlockKind::MossStone,
        ground_art: "moss_stone",
        ground_color: [92, 142, 78],
        accent_color: [142, 210, 104],
        plant_id: "windbell_reed",
        plant_name: "Windbell Reed",
        plant_texture: "assets/voxygen/texture/sky_islands/aerie_verde_plant.png",
        plant_item: "common.items.crafting_ing.cloth.linen",
        creatures: &["high_skylark", "sky_drifter"],
    },
    IslandLookDef {
        island: "glass_crown",
        ground_block: BlockKind::CrystalStone,
        ground_art: "crystal_stone",
        ground_color: [140, 168, 204],
        accent_color: [196, 232, 255],
        plant_id: "glassbloom",
        plant_name: "Glassbloom",
        plant_texture: "assets/voxygen/texture/sky_islands/glass_crown_plant.png",
        plant_item: "common.items.mineral.gem.topaz",
        creatures: &["sky_whale"],
    },
    IslandLookDef {
        island: "stormspire",
        ground_block: BlockKind::FungalStone,
        ground_art: "fungal_stone",
        ground_color: [86, 108, 124],
        accent_color: [168, 196, 228],
        plant_id: "stormthistle",
        plant_name: "Stormthistle",
        plant_texture: "assets/voxygen/texture/sky_islands/stormspire_plant.png",
        plant_item: "common.items.crafting_ing.animal_misc.viscous_ooze",
        creatures: &["sky_stalker"],
    },
    IslandLookDef {
        island: "cinderfloat",
        ground_block: BlockKind::LavaStone,
        ground_art: "lava_stone",
        ground_color: [112, 82, 66],
        accent_color: [214, 132, 82],
        plant_id: "cinderroot",
        plant_name: "Cinderroot",
        plant_texture: "assets/voxygen/texture/sky_islands/cinderfloat_plant.png",
        plant_item: "common.items.mineral.ingot.iron",
        creatures: &["mossdrake"],
    },
    IslandLookDef {
        island: "duskhollow",
        ground_block: BlockKind::IceStone,
        ground_art: "ice_stone",
        ground_color: [108, 130, 158],
        accent_color: [184, 208, 236],
        plant_id: "duskcap",
        plant_name: "Duskcap",
        plant_texture: "assets/voxygen/texture/sky_islands/duskhollow_plant.png",
        plant_item: "common.items.mineral.gem.sapphire",
        creatures: &["dusk_stormcaller"],
    },
    IslandLookDef {
        island: "sunspire",
        ground_block: BlockKind::AbyssStone,
        ground_art: "abyss_stone",
        ground_color: [72, 64, 92],
        accent_color: [150, 128, 200],
        plant_id: "sunpetal",
        plant_name: "Sunpetal",
        plant_texture: "assets/voxygen/texture/sky_islands/sunspire_plant.png",
        plant_item: "common.items.mineral.gem.emerald",
        creatures: &["sunspire_abyss_warden"],
    },
];

pub fn island_look(island_id: &str) -> Option<&'static IslandLookDef> {
    ISLAND_LOOKS.iter().find(|look| look.island == island_id)
}

/// Client art entry for an island creature's own model and texture.
pub fn island_creature_art(mob_id: &str) -> Option<&'static crate::overworld_art::MobArtEntry> {
    crate::overworld_art::resolve_mob_art(mob_id)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sky_islands_are_above_clouds_and_have_ore_and_guardian() {
        assert_eq!(SKY_ISLANDS.len(), 6);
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
        assert_eq!(SKY_MOBS.len(), 32);
        for rule in SKY_LIFE_RULES {
            let row = sky_mob(rule.mob_id).expect("sky life mob row");
            assert_eq!(row.kind, SkyMobKind::SkyLife);
            assert!(row.drops.len() >= 2, "{} drops", rule.mob_id);
            assert!(!rule.sound.is_empty());
        }
        assert!(SKY_LIFE_RULES.iter().any(|r| r.role == SkyLifeRole::Drifter));
        assert!(SKY_LIFE_RULES.iter().any(|r| r.role == SkyLifeRole::Flock));
        assert!(SKY_LIFE_RULES.iter().any(|r| r.role == SkyLifeRole::Predator && r.hunts_gliders));
    }

    #[test]
    fn islands_have_content_features_bridges_and_blessings() {
        assert!(SKY_ISLANDS.len() >= 3);
        for island in SKY_ISLANDS {
            let features: Vec<_> = island_features(island.id).collect();
            for kind in [
                IslandFeatureKind::Shrine,
                IslandFeatureKind::FloatingRuin,
                IslandFeatureKind::VoidWaterfall,
                IslandFeatureKind::HangingGarden,
                IslandFeatureKind::Nest,
            ] {
                let feature = features.iter().find(|f| f.kind == kind).expect("feature kind");
                assert!(feature_placement_ok(&island, feature), "{} {}", island.id, feature.id);
                let pos = feature_pos(&island, feature);
                assert!(region_contains(pos) || region_contains(island.center));
                if !feature.loot_item.is_empty() {
                    assert!(feature.loot_count > 0);
                }
            }
            let blessing = island_blessing(&island);
            assert!(blessing.duration_secs > 0);
            assert!(blessing.damage_bonus > 0.0 || blessing.speed_bonus > 0.0);
        }
        let mut blessings = std::collections::HashSet::new();
        for island in SKY_ISLANDS {
            blessings.insert(island_blessing(&island).id);
            assert!(island_ruin(island.id).is_some(), "{} needs its own ruin", island.id);
        }
        assert!(blessings.len() >= 4);
        for bridge in SKY_BRIDGES {
            let from = sky_island(bridge.from).expect("bridge start");
            let to = sky_island(bridge.to).expect("bridge end");
            assert!(islands_glide_linked(from, &to), "{} not glide linked", bridge.id);
            assert!(bridge_deck_y(from, &to) >= CLOUD_ALTITUDE);
            assert!(bridge.half_width >= 1);
        }
        assert!(SKY_BRIDGES.len() >= 1);
        // At least three islands are linked into one glide network.
        let linked = SKY_ISLANDS
            .iter()
            .filter(|a| SKY_ISLANDS.iter().any(|b| a.id != b.id && islands_glide_linked(a, b)))
            .count();
        assert!(linked >= 3, "only {linked} islands glide-linked");
        assert!(sky_islands_per_seed(12345) >= 3);
    }

    #[test]
    fn sky_life_spawn_rules_and_predator_hunt_gliders() {
        let island = &SKY_ISLANDS[0];
        for rule in SKY_LIFE_RULES {
            assert!(sky_life_height(island, &rule) > island.altitude);
            assert!(rule.ring_radius > 0);
            assert!(rule.flock_min >= 1 && rule.flock_max >= rule.flock_min);
        }
        let flock = SKY_LIFE_RULES.iter().find(|r| r.role == SkyLifeRole::Flock).unwrap();
        assert!(flock.flock_max >= 4);
        let predator = SKY_LIFE_RULES.iter().find(|r| r.hunts_gliders).unwrap();
        let mob_pos = Vec3::new(island.center[0] as f32, island.center[1] as f32, 450.0);
        let near_glider = Vec3::new(island.center[0] as f32 + 10.0, island.center[1] as f32, 440.0);
        assert!(sky_life_hunts_glider(predator, mob_pos, near_glider));
        assert!(!sky_life_hunts_glider(predator, mob_pos, Vec3::new(0.0, 0.0, 20.0)));
        let far_glider = Vec3::new(island.center[0] as f32 + 200.0, island.center[1] as f32, 440.0);
        assert!(!sky_life_hunts_glider(predator, mob_pos, far_glider));
        let drifter = SKY_LIFE_RULES.iter().find(|r| r.role == SkyLifeRole::Drifter).unwrap();
        assert!(!sky_life_hunts_glider(drifter, mob_pos, near_glider));
    }

    #[test]
    fn cave_water_flood_waterfalls_and_lake_depth_current_work() {
        for cave in CAVE_THEMES {
            if cave_theme_is_wet(cave.theme) {
                assert!(cave_has_ceiling_waterfall(&cave), "{} needs a waterfall", cave.id);
                let fall = ceiling_waterfall_for_cave(cave.id).unwrap();
                let dist = ((fall.offset[0] * fall.offset[0] + fall.offset[1] * fall.offset[1]) as f32).sqrt();
                assert!(dist < cave.radius as f32 - 3.0);
            } else {
                assert!(!cave_has_ceiling_waterfall(&cave));
            }
            assert!(cave_flood_floor(100) < cave_flood_level(100));
        }
        let wet: Vec<_> = CAVE_THEMES
            .iter()
            .filter(|c| cave_theme_is_wet(c.theme))
            .collect();
        assert!(wet.len() >= 4);
        let lake = underground_lake("mirror_lake").unwrap();
        let center_depth = lake_depth_at(&lake, 0, 0);
        let edge_depth = lake_depth_at(&lake, lake.radius - 1, 0);
        assert!(center_depth >= edge_depth && edge_depth >= 1);
        assert!(center_depth >= 4);
        assert_eq!(lake_depth_at(&lake, lake.radius + 4, 0), 0);
        assert!(lake_is_shore(&lake, lake.radius - 1, 0));
        assert!(!lake_is_shore(&lake, 0, 0));
        let pos = Vec3::new(lake.center[0] as f32 + 2.0, lake.center[1] as f32, 0.0);
        let cur = lake_current_at(&lake, pos);
        assert!(cur.xy().magnitude() > 0.0 && cur.z == 0.0);
        assert_eq!(lake_current_at(&lake, Vec3::new(0.0, 0.0, 0.0)), Vec3::zero());
    }

    #[test]
    fn mine_rails_carts_and_refilling_ore_veins_work() {
        for m in MINES {
            let rail = mine_rail(m.id).expect("rail for every mine");
            assert!(rail_length(&rail) >= 8);
            assert!(rail_distance_of(&rail, rail.start) == Some(0));
            assert_eq!(rail_distance_of(&rail, rail.end), Some(rail_length(&rail)));
            assert_eq!(rail_pos_at(&rail, 0), rail.start);
            assert_eq!(rail_pos_at(&rail, rail_length(&rail)), rail.end);
            assert!(rail_distance_of(&rail, [rail.start[0], rail.start[1] + 2]).is_none());
            assert!(region_contains(rail.start) && region_contains(rail.end));
            let along = rail_distance_of(&rail, rail.cart_start).expect("cart on rail");
            assert!(along > 0 && along < rail_length(&rail));
            // Push a resting cart: it rolls, slows and stops at the rail end.
            let v = cart_push(0.0, 1.0);
            assert!(v > 0.0 && v <= CART_MAX_SPEED);
            let (next, v2) = cart_step(&rail, along, v, 0.5);
            assert!(next > along && v2 > 0.0 && v2 < v);
            let mut speed = v;
            let mut at = along;
            for _ in 0..600 {
                let (n, s) = cart_step(&rail, at, speed, 0.1);
                at = n;
                speed = s;
                if speed == 0.0 {
                    break;
                }
            }
            assert_eq!(speed, 0.0, "cart should stop");
            assert!((0..=rail_length(&rail)).contains(&at));
            assert_eq!(cart_roll(0.0, 1.0), 0.0);
            assert!(cart_ride_speed(1.0) > 0.0 && cart_ride_speed(-1.0) < 0.0);
        }
        // Ore vein refills slowly, one block at a time.
        assert_eq!(ore_refill_secs_for_block(BlockKind::MineOre), Some(60.0));
        assert!(ore_refill_secs_for_block(BlockKind::MossOre).unwrap() > 30.0);
        assert!(ore_refill_secs_for_block(BlockKind::Earth).is_none());
        let mut vein = OreVein::new(BlockKind::MineOre, "common.items.mineral.ore.iron", 3);
        assert!(vein.is_full());
        assert_eq!(vein.mine_one(), Some("common.items.mineral.ore.iron"));
        assert_eq!(vein.mine_one(), Some("common.items.mineral.ore.iron"));
        assert_eq!(vein.remaining, 1);
        assert!(!vein.tick(59.0), "vein must not refill early");
        assert!(vein.tick(1.5), "vein refills one block after refill_secs");
        assert_eq!(vein.remaining, 2);
        assert!(!vein.tick(59.0));
        assert!(vein.tick(1.0));
        assert!(vein.is_full());
        assert!(!vein.tick(1000.0));
        assert_eq!(vein.remaining, 3);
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
