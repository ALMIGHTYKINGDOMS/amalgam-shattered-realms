//! Usable overworld buildings: real voxel structures with floors, walls, doors,
//! windows, roofs and furnished interiors, plus markers for the living-world
//! household and shop hooks.
//!
//! The structures reuse the existing overworld block library and existing
//! sprites (doors, windows, beds, hearth, anvil, forge, chest, ladder). No new
//! block art was added. `BuildingTheme` is the realm theme hook: the overworld
//! uses the existing block palette, and Hearthwake Reach can supply its own
//! palette later without changing any building layout or marker.

use common::{
    terrain::{Block, SpriteKind},
    villagers::RealmStyle,
};
use vek::{Vec2, Vec3};

pub const CHEST_LOOT: Option<&str> = Some("common.loot_tables.sprite.chest");
pub const FOOD_LOOT: Option<&str> = Some("common.loot_tables.food.prepared");
pub const HORDE_LOOT: Option<&str> = Some("common.loot_tables.dungeon.haniwa.chest");
pub const MARKET_LOOT: Option<&str> = Some("common.loot_tables.weapons.tier-3");

/// Realm theme hook for building art. Overworld buildings use existing library
/// blocks; Hearthwake Reach gets its own palette here later.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BuildingTheme {
    Overworld,
    Hearthwake,
}

impl BuildingTheme {
    /// Pick the theme for a people-system realm.
    pub fn for_realm(realm: RealmStyle) -> Self {
        match realm {
            RealmStyle::Hearthwake => Self::Hearthwake,
            _ => Self::Overworld,
        }
    }

    pub fn palette(self) -> BuildingPalette { self.palette_for_level(1) }

    /// Building palette for a realm theme and building level (1..=5).
    pub fn palette_for_level(self, level: u8) -> BuildingPalette {
        match self {
            Self::Overworld => BuildingPalette::overworld_for_level(level),
            Self::Hearthwake => BuildingPalette::hearthwake_for_level(level),
        }
    }
}

fn hw_bld(level: u8, role: &'static str) -> &'static str {
    macro_rules! level_id {
        ($l:literal) => {
            match role {
                "wall" => concat!("hw_bld_l", stringify!($l), "_wall"),
                "wall_alt" => concat!("hw_bld_l", stringify!($l), "_wall_alt"),
                "wall_civic" => concat!("hw_bld_l", stringify!($l), "_wall_civic"),
                "floor" => concat!("hw_bld_l", stringify!($l), "_floor"),
                "floor_alt" => concat!("hw_bld_l", stringify!($l), "_floor_alt"),
                "floor_civic" => concat!("hw_bld_l", stringify!($l), "_floor_civic"),
                "roof" => concat!("hw_bld_l", stringify!($l), "_roof"),
                "roof_alt" => concat!("hw_bld_l", stringify!($l), "_roof_alt"),
                "ridge" => concat!("hw_bld_l", stringify!($l), "_ridge"),
                "beam" => concat!("hw_bld_l", stringify!($l), "_beam"),
                "pillar" => concat!("hw_bld_l", stringify!($l), "_pillar"),
                "door" => concat!("hw_bld_l", stringify!($l), "_door"),
                "window" => concat!("hw_bld_l", stringify!($l), "_window"),
                "stain" => concat!("hw_bld_l", stringify!($l), "_stain"),
                "trim" => concat!("hw_bld_l", stringify!($l), "_trim"),
                "foundation" => concat!("hw_bld_l", stringify!($l), "_foundation"),
                _ => concat!("hw_bld_l", stringify!($l), "_wall"),
            }
        };
    }
    match level.clamp(1, 5) {
        1 => level_id!(1),
        2 => level_id!(2),
        3 => level_id!(3),
        4 => level_id!(4),
        _ => level_id!(5),
    }
}

#[derive(Clone, Copy)]
pub struct BuildingPalette {
    pub wall_cobble: &'static str,
    pub wall_brick: &'static str,
    pub wall_plaster: &'static str,
    pub wall_wood: &'static str,
    pub wall_sandstone: &'static str,
    pub wall_granite: &'static str,
    pub wall_marble: &'static str,
    pub wall_limestone: &'static str,
    pub trim: &'static str,
    pub floor_wood: &'static str,
    pub floor_stone: &'static str,
    pub floor_civic: &'static str,
    pub floor_marble: &'static str,
    pub floor_slab: &'static str,
    pub roof_tile: &'static str,
    pub roof_slate: &'static str,
    pub roof_dark: &'static str,
    pub roof_copper: &'static str,
    pub ridge: &'static str,
    pub ridge_dark: &'static str,
    pub door_wood: &'static str,
    pub door_pine: &'static str,
    pub door_stone: &'static str,
    pub frame: &'static str,
    pub frame_dark: &'static str,
    pub foundation: &'static str,
    pub ladder: &'static str,
    pub pillar: &'static str,
}

impl BuildingPalette {
    /// Hearthwake Reach building palette. Every id is a Hearthwake realm
    /// building block with its own per-face PBR textures.
    pub fn hearthwake_for_level(level: u8) -> Self {
        Self {
            wall_cobble: hw_bld(level, "wall"),
            wall_brick: hw_bld(level, "wall_civic"),
            wall_plaster: hw_bld(level, "wall_alt"),
            wall_wood: hw_bld(level, "wall"),
            wall_sandstone: hw_bld(level, "wall_alt"),
            wall_granite: hw_bld(level, "wall_civic"),
            wall_marble: hw_bld(level, "wall_civic"),
            wall_limestone: hw_bld(level, "wall_alt"),
            trim: hw_bld(level, "trim"),
            floor_wood: hw_bld(level, "floor"),
            floor_stone: hw_bld(level, "floor_alt"),
            floor_civic: hw_bld(level, "floor_civic"),
            floor_marble: hw_bld(level, "floor_civic"),
            floor_slab: hw_bld(level, "floor"),
            roof_tile: hw_bld(level, "roof"),
            roof_slate: hw_bld(level, "roof_alt"),
            roof_dark: hw_bld(level, "roof_alt"),
            roof_copper: hw_bld(level, "roof"),
            ridge: hw_bld(level, "ridge"),
            ridge_dark: hw_bld(level, "ridge"),
            door_wood: hw_bld(level, "door"),
            door_pine: hw_bld(level, "door"),
            door_stone: hw_bld(level, "door"),
            frame: hw_bld(level, "window"),
            frame_dark: hw_bld(level, "window"),
            foundation: hw_bld(level, "foundation"),
            ladder: hw_bld(level, "beam"),
            pillar: hw_bld(level, "pillar"),
        }
    }

    /// Overworld building palette at a level: timber and thatch at level 1 up
    /// to stone, copper and slate at level 5.
    pub fn overworld_for_level(level: u8) -> Self {
        match level.clamp(1, 5) {
            1 => Self {
                wall_cobble: "planks_oak",
                wall_brick: "planks_oak",
                wall_plaster: "wattle",
                wall_wood: "wood_oak_planks",
                wall_sandstone: "planks_oak",
                wall_granite: "planks_dark",
                wall_marble: "planks_oak",
                wall_limestone: "wattle",
                trim: "wood_oak_log",
                floor_wood: "wood_oak_planks",
                floor_stone: "cobble",
                floor_civic: "planks_oak",
                floor_marble: "planks_oak",
                floor_slab: "wood_oak_planks",
                roof_tile: "thatch",
                roof_slate: "thatch",
                roof_dark: "thatch",
                roof_copper: "thatch",
                ridge: "thatch",
                ridge_dark: "thatch",
                door_wood: "wood_oak_door",
                door_pine: "planks_oak_door",
                door_stone: "planks_oak_door",
                frame: "window_frame_oak",
                frame_dark: "window_frame_oak",
                foundation: "cobble",
                ladder: "ladder_oak",
                pillar: "wood_oak_log",
            },
            2 => Self {
                wall_cobble: "wood_oak_planks",
                wall_brick: "plaster",
                wall_plaster: "plaster",
                wall_wood: "wood_oak_planks",
                wall_sandstone: "planks_light",
                wall_granite: "planks_dark",
                wall_marble: "plaster",
                wall_limestone: "plaster",
                trim: "wood_oak_log",
                floor_wood: "wood_oak_planks",
                floor_stone: "planks_dark",
                floor_civic: "planks_oak",
                floor_marble: "wood_oak_planks",
                floor_slab: "wood_oak_planks",
                roof_tile: "roof_tiles",
                roof_slate: "roof_tiles",
                roof_dark: "roof_tiles",
                roof_copper: "roof_tiles",
                ridge: "roof_tiles",
                ridge_dark: "roof_tiles",
                door_wood: "wood_oak_door",
                door_pine: "wood_pine_door",
                door_stone: "wood_pine_door",
                frame: "window_frame_oak",
                frame_dark: "window_frame_pine",
                foundation: "cobble",
                ladder: "ladder_oak",
                pillar: "wood_oak_log",
            },
            3 => Self {
                wall_cobble: "stonefam_cobble_block",
                wall_brick: "stonefam_bricks_block",
                wall_plaster: "stonefam_limestone_block",
                wall_wood: "wood_oak_planks",
                wall_sandstone: "stonefam_sandstone_block",
                wall_granite: "stonefam_granite_block",
                wall_marble: "stonefam_marble_block",
                wall_limestone: "stonefam_limestone_block",
                trim: "wood_oak_log",
                floor_wood: "wood_oak_planks",
                floor_stone: "stonefam_cobble_block",
                floor_civic: "stonefam_polished_block",
                floor_marble: "stonefam_marble_block",
                floor_slab: "wood_oak_planks",
                roof_tile: "roof_ridge_tile",
                roof_slate: "roof_ridge_tile",
                roof_dark: "roof_ridge_dark",
                roof_copper: "roof_ridge_copper",
                ridge: "roof_ridge_tile",
                ridge_dark: "roof_ridge_dark",
                door_wood: "wood_oak_door",
                door_pine: "wood_pine_door",
                door_stone: "stone_bricks_door",
                frame: "window_frame_oak",
                frame_dark: "window_frame_dark",
                foundation: "stonefam_cobble_block",
                ladder: "ladder_oak",
                pillar: "wood_oak_log",
            },
            4 => Self {
                wall_cobble: "stonefam_cobble_block",
                wall_brick: "stonefam_bricks_block",
                wall_plaster: "stonefam_limestone_block",
                wall_wood: "stonefam_limestone_block",
                wall_sandstone: "stonefam_sandstone_block",
                wall_granite: "stonefam_granite_block",
                wall_marble: "stonefam_marble_block",
                wall_limestone: "stonefam_limestone_block",
                trim: "wood_oak_log",
                floor_wood: "wood_oak_planks",
                floor_stone: "stonefam_cobble_block",
                floor_civic: "stonefam_polished_block",
                floor_marble: "stonefam_marble_block",
                floor_slab: "wood_oak_planks",
                roof_tile: "roof_ridge_copper",
                roof_slate: "roof_ridge_copper",
                roof_dark: "roof_ridge_copper",
                roof_copper: "roof_ridge_copper",
                ridge: "roof_ridge_dark",
                ridge_dark: "roof_ridge_dark",
                door_wood: "wood_oak_door",
                door_pine: "wood_pine_door",
                door_stone: "stone_bricks_door",
                frame: "window_frame_dark",
                frame_dark: "window_frame_dark",
                foundation: "stonefam_cobble_block",
                ladder: "ladder_oak",
                pillar: "wood_oak_log",
            },
            _ => Self {
                wall_cobble: "stonefam_granite_block",
                wall_brick: "stonefam_bricks_block",
                wall_plaster: "stonefam_limestone_block",
                wall_wood: "stonefam_limestone_block",
                wall_sandstone: "stonefam_sandstone_block",
                wall_granite: "stonefam_granite_block",
                wall_marble: "stonefam_marble_block",
                wall_limestone: "stonefam_limestone_block",
                trim: "stonefam_polished_block",
                floor_wood: "stonefam_polished_block",
                floor_stone: "stonefam_polished_block",
                floor_civic: "stonefam_polished_block",
                floor_marble: "stonefam_marble_block",
                floor_slab: "stonefam_polished_block",
                roof_tile: "roof_ridge_slate",
                roof_slate: "roof_ridge_slate",
                roof_dark: "roof_ridge_slate",
                roof_copper: "roof_ridge_slate",
                ridge: "roof_ridge_dark",
                ridge_dark: "roof_ridge_dark",
                door_wood: "wood_oak_door",
                door_pine: "wood_pine_door",
                door_stone: "stone_bricks_door",
                frame: "window_frame_dark",
                frame_dark: "window_frame_dark",
                foundation: "stonefam_polished_block",
                ladder: "stonefam_polished_block",
                pillar: "stonefam_polished_block",
            },
        }
    }

    pub const OVERWORLD: Self = Self {
        wall_cobble: "stonefam_cobble_block",
        wall_brick: "stonefam_bricks_block",
        wall_plaster: "stonefam_limestone_block",
        wall_wood: "wood_oak_planks",
        wall_sandstone: "stonefam_sandstone_block",
        wall_granite: "stonefam_granite_block",
        wall_marble: "stonefam_marble_block",
        wall_limestone: "stonefam_limestone_block",
        trim: "wood_oak_log",
        floor_wood: "wood_oak_planks",
        floor_stone: "stonefam_cobble_block",
        floor_civic: "stonefam_polished_block",
        floor_marble: "stonefam_marble_block",
        floor_slab: "wood_oak_planks",
        roof_tile: "roof_ridge_tile",
        roof_slate: "roof_ridge_slate",
        roof_dark: "roof_ridge_dark",
        roof_copper: "roof_ridge_copper",
        ridge: "roof_ridge_tile",
        ridge_dark: "roof_ridge_dark",
        door_wood: "wood_oak_door",
        door_pine: "wood_pine_door",
        door_stone: "stone_bricks_door",
        frame: "window_frame_oak",
        frame_dark: "window_frame_dark",
        foundation: "stonefam_cobble_block",
        ladder: "ladder_oak",
        pillar: "wood_oak_log",
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BuildingKind {
    Cottage,
    Townhouse,
    Shop,
    MarketStall,
    Smithy,
    Tavern,
    Bakery,
    Storehouse,
    TownHall,
    Chapel,
    Mill,
    Watchtower,
    Well,
    WallSegment,
    Gate,
    Manor,
    CastleKeep,
}

impl BuildingKind {
    pub const ALL: [Self; 17] = [
        Self::Cottage,
        Self::Townhouse,
        Self::Shop,
        Self::MarketStall,
        Self::Smithy,
        Self::Tavern,
        Self::Bakery,
        Self::Storehouse,
        Self::TownHall,
        Self::Chapel,
        Self::Mill,
        Self::Watchtower,
        Self::Well,
        Self::WallSegment,
        Self::Gate,
        Self::Manor,
        Self::CastleKeep,
    ];

    /// Core buildings that every town must have.
    pub const TOWN_CORE: [Self; 13] = [
        Self::Cottage,
        Self::Townhouse,
        Self::Shop,
        Self::MarketStall,
        Self::Smithy,
        Self::Tavern,
        Self::Bakery,
        Self::Storehouse,
        Self::TownHall,
        Self::Chapel,
        Self::Mill,
        Self::Watchtower,
        Self::Well,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Cottage => "cottage",
            Self::Townhouse => "townhouse",
            Self::Shop => "shop",
            Self::MarketStall => "market_stall",
            Self::Smithy => "smithy",
            Self::Tavern => "tavern",
            Self::Bakery => "bakery",
            Self::Storehouse => "storehouse",
            Self::TownHall => "town_hall",
            Self::Chapel => "chapel",
            Self::Mill => "mill",
            Self::Watchtower => "watchtower",
            Self::Well => "well",
            Self::WallSegment => "wall_segment",
            Self::Gate => "gate",
            Self::Manor => "manor",
            Self::CastleKeep => "castle_keep",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cottage => "Cottage",
            Self::Townhouse => "Townhouse",
            Self::Shop => "Shop",
            Self::MarketStall => "Market stall",
            Self::Smithy => "Smithy",
            Self::Tavern => "Tavern",
            Self::Bakery => "Bakery",
            Self::Storehouse => "Storehouse",
            Self::TownHall => "Town hall",
            Self::Chapel => "Chapel",
            Self::Mill => "Mill",
            Self::Watchtower => "Watchtower",
            Self::Well => "Well",
            Self::WallSegment => "Stone wall",
            Self::Gate => "Gate",
            Self::Manor => "Manor",
            Self::CastleKeep => "Castle keep",
        }
    }

    pub fn is_home(self) -> bool { matches!(self, Self::Cottage | Self::Townhouse | Self::Manor) }

    pub fn is_shop(self) -> bool {
        matches!(
            self,
            Self::Shop | Self::MarketStall | Self::Smithy | Self::Tavern | Self::Bakery
        )
    }

    /// Buildings that are open to the sky (no closed roof check).
    pub fn is_open(self) -> bool {
        matches!(self, Self::MarketStall | Self::Well | Self::WallSegment | Self::Gate)
    }

    pub fn has_door_sprite(self) -> bool {
        !matches!(self, Self::MarketStall | Self::Well | Self::WallSegment)
    }

    /// Footprint size at a building level (1..=5). Higher levels are larger.
    pub fn size_for_level(self, level: u8) -> Vec2<i32> {
        let base = self.default_size();
        let grow = match level.clamp(1, 5) {
            1 => 0,
            2 => 0,
            3 => 1,
            4 => 1,
            _ => 2,
        };
        let grow_y = match level.clamp(1, 5) {
            1 | 2 => 0,
            3 | 4 => 1,
            _ => 2,
        };
        Vec2::new(base.x + grow, base.y + grow_y)
    }

    pub fn default_size(self) -> Vec2<i32> {
        match self {
            Self::Cottage => Vec2::new(7, 6),
            Self::Townhouse => Vec2::new(7, 8),
            Self::Shop => Vec2::new(8, 6),
            Self::MarketStall => Vec2::new(5, 3),
            Self::Smithy => Vec2::new(8, 7),
            Self::Tavern => Vec2::new(13, 9),
            Self::Bakery => Vec2::new(8, 6),
            Self::Storehouse => Vec2::new(9, 7),
            Self::TownHall => Vec2::new(14, 10),
            Self::Chapel => Vec2::new(10, 14),
            Self::Mill => Vec2::new(10, 10),
            Self::Watchtower => Vec2::new(7, 7),
            Self::Well => Vec2::new(5, 5),
            Self::WallSegment => Vec2::new(9, 2),
            Self::Gate => Vec2::new(9, 3),
            Self::Manor => Vec2::new(13, 9),
            Self::CastleKeep => Vec2::new(18, 22),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoomKind {
    Hall,
    LivingRoom,
    Bedroom,
    ShopFloor,
    SmithyFloor,
    Bar,
    Kitchen,
    Storage,
    CouncilRoom,
    WorshipHall,
    MillFloor,
    GuardRoom,
    ThroneRoom,
    Treasury,
    Courtyard,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildingRoom {
    pub kind: RoomKind,
    pub name: &'static str,
    /// Inclusive world XY bounds.
    pub min: Vec2<i32>,
    pub max: Vec2<i32>,
}

/// Data marker for one generated building. The living-world NPC chat can use
/// these markers to place households and stock shops later.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildingMarker {
    pub kind: BuildingKind,
    pub building_id: String,
    pub place_id: String,
    pub home_id: Option<String>,
    pub shop_id: Option<String>,
    pub owner_household_id: String,
    pub sleep_spots: Vec<Vec3<i32>>,
    pub stock_spots: Vec<Vec3<i32>>,
    /// Counters, forges, ovens, altars and thrones where a worker stands.
    pub work_spots: Vec<Vec3<i32>>,
    pub rooms: Vec<BuildingRoom>,
    pub theme: BuildingTheme,
    pub realm: RealmStyle,
    /// Building level 1..=5: changes materials, size and furnishing.
    pub level: u8,
    pub base_z: i32,
    pub center: Vec2<i32>,
    pub size: Vec2<i32>,
    pub door_south: bool,
    pub variant: u8,
    pub door: Option<Vec3<i32>>,
    /// Set while the building is under construction. None or Complete means
    /// the finished building is rendered.
    pub construction: Option<common::building_plan::BuildStage>,
}

impl BuildingMarker {
    /// Change the building level and refresh its palette, size, door and
    /// interior spots so the finished upgrade renders with new materials at once.
    pub fn set_level(&mut self, level: u8) {
        let level = level.clamp(1, 5);
        self.level = level;
        self.size = self.kind.size_for_level(level);
        let layout = building_layout(
            self.kind,
            self.center,
            self.size,
            self.base_z,
            self.door_south,
            self.variant,
            &self.building_id,
            self.theme,
            level,
        );
        self.sleep_spots = layout.sleep_spots;
        self.stock_spots = layout.stock_spots;
        self.work_spots = layout.work_spots;
        self.rooms = layout.rooms;
        self.door = layout.door;
    }

    pub fn footprint(&self) -> (i32, i32, i32, i32) {
        let x0 = self.center.x - self.size.x / 2;
        let y0 = self.center.y - self.size.y / 2;
        (x0, x0 + self.size.x - 1, y0, y0 + self.size.y - 1)
    }

    /// Inclusive world block bounds.
    pub fn bounds(&self) -> (Vec2<i32>, Vec2<i32>) {
        let (x0, x1, y0, y1) = self.footprint();
        (Vec2::new(x0, y0), Vec2::new(x1, y1))
    }

    /// True when this marker is a household home.
    pub fn is_home(&self) -> bool { self.kind.is_home() }

    /// True when this marker is a shop or service counter.
    pub fn is_shop(&self) -> bool { self.kind.is_shop() }
}

/// Sink used by the building renderer. `Builder` filters to the current chunk;
/// tests use an in-memory map.
pub trait BuildingWriter {
    fn set_id(&mut self, pos: Vec3<i32>, id: &'static str);
    fn set_block(&mut self, pos: Vec3<i32>, block: Block);
    fn clear(&mut self, pos: Vec3<i32>) { self.set_block(pos, Block::empty()); }
    fn chest(&mut self, pos: Vec3<i32>, loot: Option<&str>);
    fn sign(&mut self, pos: Vec3<i32>, text: String);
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

#[derive(Clone, Debug)]
enum Furnishing {
    BedHead,
    BedTail,
    Table,
    Chair,
    Chest(Option<&'static str>),
    Hearth,
    Shelf,
    Bookshelf,
    Counter,
    Oven,
    Barrel,
    Crate,
    Lantern(&'static str),
    Banner(&'static str),
    Anvil,
    Forge,
    Bellows,
    Quench,
    Grindstone,
    SmithingTable,
    Millstone,
    WindmillBearing,
    WindmillSail(&'static str),
    Bench,
    Altar,
    Throne,
    Wall(&'static str),
}

#[derive(Clone, Debug)]
struct FurnishingPlacement {
    pos: Vec3<i32>,
    furnishing: Furnishing,
}

#[derive(Clone, Debug)]
struct ShellSpec {
    wall_h: i32,
    wall: &'static str,
    trim: &'static str,
    floor: &'static str,
    roof: &'static str,
    ridge: &'static str,
    door_lib: &'static str,
    frame: &'static str,
    foundation: &'static str,
    ladder: &'static str,
    /// Absolute Z of intermediate floor slabs (two-storey houses).
    mid_floors: Vec<i32>,
    ladder_pos: Option<Vec2<i32>>,
    chimney: bool,
}

#[derive(Clone, Debug)]
struct BuildingLayout {
    shell: ShellSpec,
    furnishings: Vec<FurnishingPlacement>,
    sleep_spots: Vec<Vec3<i32>>,
    stock_spots: Vec<Vec3<i32>>,
    work_spots: Vec<Vec3<i32>>,
    rooms: Vec<BuildingRoom>,
    door: Option<Vec3<i32>>,
}

fn put(furn: &mut Vec<FurnishingPlacement>, pos: Vec3<i32>, furnishing: Furnishing) {
    furn.push(FurnishingPlacement { pos, furnishing });
}

fn push_partition(
    furn: &mut Vec<FurnishingPlacement>,
    x: i32,
    y: i32,
    z0: i32,
    z1: i32,
    id: &'static str,
) {
    for z in z0..=z1 {
        put(furn, Vec3::new(x, y, z), Furnishing::Wall(id));
    }
}

/// Map hard-coded overworld decoration and furniture ids to Hearthwake realm
/// blocks when the Hearthwake theme is active.
fn themed_id(theme: BuildingTheme, level: u8, id: &'static str) -> &'static str {
    if theme == BuildingTheme::Overworld || id.starts_with("hw_") {
        return id;
    }
    let p = theme.palette_for_level(level);
    match id {
        "stonefam_cobble_block" => p.foundation,
        "stonefam_granite_block" => p.wall_granite,
        "stonefam_bricks_block" => p.wall_brick,
        "stonefam_bricks_wall" => p.wall_brick,
        "stonefam_polished_block" => p.floor_civic,
        "stonefam_marble_block" => p.floor_marble,
        "roof_ridge_tile" => p.ridge,
        "roof_ridge_dark" => p.ridge_dark,
        "roof_ridge_slate" => p.ridge,
        "roof_ridge_copper" => p.ridge,
        "wood_oak_log" => p.pillar,
        "wood_oak_fence" => p.trim,
        "wood_oak_slab" => p.roof_tile,
        "wood_oak_planks" => p.floor_wood,
        "scaffolding_oak" | "scaffolding_pine" | "scaffolding_light" => "hw_oak_beam_raw",
        "table_oak" => "hw_oak_beam_raw",
        "chair_oak" => "hw_oak_beam_smooth",
        "shelf_oak" => "hw_oak_block_smooth",
        "bookshelf_oak" => "hw_oak_block_smooth",
        "barrel_oak" | "crate_oak" => "hw_driftwood_block_smooth",
        "oven_brick" => "hw_brick_block_weathered",
        "lantern_iron" | "lantern_copper" | "lantern_gold" | "lantern_stone" => {
            "hw_copper_lantern_glowing"
        }
        "banner_purple" | "banner_red" | "banner_green" | "banner_blue" | "banner_white" => {
            "hw_decor_hearth_banner"
        }
        "smithing_bellows" | "smithing_quench" | "smithing_grindstone"
        | "smithing_smithing_table" => "hw_tin_beam_smooth",
        "millstone" => "hw_coast_stone_block_smooth",
        "windmill_bearing" => "hw_tin_beam_smooth",
        "windmill_sail" | "windmill_sail_white" => "hw_thatch_roof_raw",
        "chimney_stone" | "chimney_brick" => {
            if theme == BuildingTheme::Hearthwake {
                hw_bld(level, "stain")
            } else {
                p.wall_brick
            }
        }
        _ => id,
    }
}

fn shell_for(kind: BuildingKind, variant: u8, theme: BuildingTheme, level: u8) -> ShellSpec {
    let p = theme.palette_for_level(level);
    let roof_cycle = [
        p.roof_tile,
        p.roof_slate,
        p.roof_dark,
        p.roof_copper,
    ];
    let roof = roof_cycle[variant as usize % roof_cycle.len()];
    match kind {
        BuildingKind::Cottage => ShellSpec {
            wall_h: 4,
            wall: match variant % 4 {
                0 => p.wall_cobble,
                1 => p.wall_plaster,
                2 => p.wall_wood,
                _ => p.wall_sandstone,
            },
            trim: p.trim,
            floor: p.floor_wood,
            roof,
            ridge: p.ridge,
            door_lib: p.door_wood,
            frame: p.frame,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: true,
        },
        BuildingKind::Townhouse => ShellSpec {
            wall_h: 8,
            wall: match variant % 3 {
                0 => p.wall_brick,
                1 => p.wall_plaster,
                _ => p.wall_wood,
            },
            trim: p.trim,
            floor: p.floor_wood,
            roof,
            ridge: p.ridge_dark,
            door_lib: p.door_pine,
            frame: p.frame_dark,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: true,
        },
        BuildingKind::Shop => ShellSpec {
            wall_h: 4,
            wall: p.wall_plaster,
            trim: p.trim,
            floor: p.floor_wood,
            roof,
            ridge: p.ridge,
            door_lib: p.door_wood,
            frame: p.frame,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: false,
        },
        BuildingKind::Smithy => ShellSpec {
            wall_h: 5,
            wall: p.wall_granite,
            trim: p.trim,
            floor: p.floor_stone,
            roof: p.roof_dark,
            ridge: p.ridge,
            door_lib: p.door_pine,
            frame: p.frame_dark,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: true,
        },
        BuildingKind::Tavern => ShellSpec {
            wall_h: 5,
            wall: match variant % 2 {
                0 => p.wall_wood,
                _ => p.wall_cobble,
            },
            trim: p.trim,
            floor: p.floor_wood,
            roof: p.roof_dark,
            ridge: p.ridge,
            door_lib: p.door_pine,
            frame: p.frame,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: true,
        },
        BuildingKind::Bakery => ShellSpec {
            wall_h: 4,
            wall: p.wall_sandstone,
            trim: p.trim,
            floor: p.floor_stone,
            roof: p.roof_tile,
            ridge: p.ridge_dark,
            door_lib: p.door_pine,
            frame: p.frame,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: true,
        },
        BuildingKind::Storehouse => ShellSpec {
            wall_h: 5,
            wall: p.wall_brick,
            trim: p.trim,
            floor: p.floor_stone,
            roof: p.roof_dark,
            ridge: p.ridge,
            door_lib: p.door_wood,
            frame: p.frame_dark,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: false,
        },
        BuildingKind::TownHall => ShellSpec {
            wall_h: 6,
            wall: p.wall_brick,
            trim: p.trim,
            floor: p.floor_civic,
            roof: p.roof_slate,
            ridge: p.ridge,
            door_lib: p.door_stone,
            frame: p.frame,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: false,
        },
        BuildingKind::Chapel => ShellSpec {
            wall_h: 7,
            wall: p.wall_marble,
            trim: p.wall_limestone,
            floor: p.floor_marble,
            roof: p.roof_slate,
            ridge: p.ridge,
            door_lib: p.door_stone,
            frame: p.frame,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: false,
        },
        BuildingKind::Mill => ShellSpec {
            wall_h: 10,
            wall: p.wall_cobble,
            trim: p.trim,
            floor: p.floor_stone,
            roof: p.roof_tile,
            ridge: p.ridge_dark,
            door_lib: p.door_pine,
            frame: p.frame_dark,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: false,
        },
        BuildingKind::Watchtower => ShellSpec {
            wall_h: 13,
            wall: p.wall_brick,
            trim: p.wall_granite,
            floor: p.floor_stone,
            roof: p.roof_slate,
            ridge: p.ridge_dark,
            door_lib: p.door_stone,
            frame: p.frame_dark,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: false,
        },
        BuildingKind::Manor => ShellSpec {
            wall_h: 7,
            wall: p.wall_granite,
            trim: p.trim,
            floor: p.floor_wood,
            roof: p.roof_copper,
            ridge: p.ridge_dark,
            door_lib: p.door_wood,
            frame: p.frame,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: true,
        },
        BuildingKind::CastleKeep => ShellSpec {
            wall_h: 10,
            wall: p.wall_granite,
            trim: p.wall_brick,
            floor: p.floor_civic,
            roof: p.roof_dark,
            ridge: p.ridge,
            door_lib: p.door_stone,
            frame: p.frame_dark,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: false,
        },
        _ => ShellSpec {
            wall_h: 4,
            wall: p.wall_cobble,
            trim: p.trim,
            floor: p.floor_stone,
            roof,
            ridge: p.ridge,
            door_lib: p.door_wood,
            frame: p.frame,
            foundation: p.foundation,
            ladder: p.ladder,
            mid_floors: vec![],
            ladder_pos: None,
            chimney: false,
        },
    }
}

fn room(kind: RoomKind, name: &'static str, x0: i32, y0: i32, x1: i32, y1: i32) -> BuildingRoom {
    BuildingRoom {
        kind,
        name,
        min: Vec2::new(x0, y0),
        max: Vec2::new(x1, y1),
    }
}

fn building_layout(
    kind: BuildingKind,
    center: Vec2<i32>,
    size: Vec2<i32>,
    base_z: i32,
    door_south: bool,
    variant: u8,
    name: &str,
    theme: BuildingTheme,
    level: u8,
) -> BuildingLayout {
    let (x0, x1, y0, y1) = (
        center.x - size.x / 2,
        center.x - size.x / 2 + size.x - 1,
        center.y - size.y / 2,
        center.y - size.y / 2 + size.y - 1,
    );
    let ix0 = x0 + 1;
    let ix1 = x1 - 1;
    let iy0 = y0 + 1;
    let iy1 = y1 - 1;
    let door_y = if door_south { y1 } else { y0 };
    let bz = base_z;
    let level = level.clamp(1, 5);
    let mut shell = shell_for(kind, variant, theme, level);
    let mut furn: Vec<FurnishingPlacement> = Vec::new();
    let mut rooms: Vec<BuildingRoom> = Vec::new();
    let mut door = Some(Vec3::new(center.x, door_y, bz));

    match kind {
        BuildingKind::Cottage => {
            // Bed, table, chair, chest, hearth and shelf.
            put(&mut furn, Vec3::new(ix0, iy0, bz), Furnishing::BedHead);
            put(&mut furn, Vec3::new(ix0, iy0 + 1, bz), Furnishing::BedTail);
            put(&mut furn, Vec3::new(ix1, iy0, bz), Furnishing::Hearth);
            put(&mut furn, Vec3::new(ix0 + 1, iy0, bz), Furnishing::Table);
            put(&mut furn, Vec3::new(ix0 + 1, iy0 + 1, bz), Furnishing::Chair);
            put(&mut furn, Vec3::new(ix1, iy1, bz), Furnishing::Chest(CHEST_LOOT));
            put(&mut furn, Vec3::new(ix1, iy0 + 1, bz), Furnishing::Shelf);
            put(&mut furn, Vec3::new(ix0 + 1, iy1, bz), Furnishing::Lantern("lantern_copper"));
            rooms.push(room(RoomKind::LivingRoom, "Cottage", ix0, iy0, ix1, iy1));
        }
        BuildingKind::Townhouse => {
            let mid = bz + 4;
            let top = mid + 1;
            let ladder = Vec2::new(ix0, iy0);
            shell.mid_floors = vec![mid];
            shell.ladder_pos = Some(ladder);
            // Ground floor: hearth, table, chair, chest, shelf.
            put(&mut furn, Vec3::new(ix0 + 1, iy0, bz), Furnishing::Hearth);
            put(&mut furn, Vec3::new(ix1, iy0 + 1, bz), Furnishing::Table);
            put(&mut furn, Vec3::new(ix1, iy0 + 2, bz), Furnishing::Chair);
            put(&mut furn, Vec3::new(ix1, iy1, bz), Furnishing::Chest(CHEST_LOOT));
            put(&mut furn, Vec3::new(ix0 + 1, iy1, bz), Furnishing::Shelf);
            put(&mut furn, Vec3::new(ix1 - 1, iy0, bz), Furnishing::Counter);
            // Upper floor: bed, table, chest, shelf.
            put(&mut furn, Vec3::new(ix0 + 1, iy0 + 1, top), Furnishing::BedHead);
            put(&mut furn, Vec3::new(ix0 + 1, iy0 + 2, top), Furnishing::BedTail);
            put(&mut furn, Vec3::new(ix1, iy0 + 1, top), Furnishing::Table);
            put(&mut furn, Vec3::new(ix1, iy1, top), Furnishing::Chest(CHEST_LOOT));
            put(&mut furn, Vec3::new(ix1 - 1, iy0, top), Furnishing::Shelf);
            put(&mut furn, Vec3::new(ix0 + 1, iy1, top), Furnishing::Chair);
            rooms.push(room(RoomKind::LivingRoom, "Ground floor", ix0, iy0, ix1, iy1));
            rooms.push(room(RoomKind::Bedroom, "Upper floor", ix0, iy0, ix1, iy1));
        }
        BuildingKind::Shop => {
            // Counter and shelves, one chest for stock.
            for dx in 0..4 {
                put(&mut furn, Vec3::new(ix0 + dx, iy0, bz), Furnishing::Counter);
            }
            put(&mut furn, Vec3::new(ix1, iy0, bz), Furnishing::Bookshelf);
            put(&mut furn, Vec3::new(ix1, iy1, bz), Furnishing::Shelf);
            put(&mut furn, Vec3::new(ix0, iy1, bz), Furnishing::Shelf);
            put(&mut furn, Vec3::new(ix0 + 1, iy1, bz), Furnishing::Crate);
            put(&mut furn, Vec3::new(ix1, iy0 + 1, bz), Furnishing::Lantern("lantern_iron"));
            put(&mut furn, Vec3::new(ix0 + 1, iy0 + 2, bz), Furnishing::Chest(CHEST_LOOT));
            rooms.push(room(RoomKind::ShopFloor, "Shop", ix0, iy0, ix1, iy1));
        }
        BuildingKind::Smithy => {
            put(&mut furn, Vec3::new(ix0, iy0, bz), Furnishing::Forge);
            put(&mut furn, Vec3::new(ix0 + 1, iy0, bz), Furnishing::Bellows);
            put(&mut furn, Vec3::new(ix1 - 1, iy0, bz), Furnishing::Quench);
            put(&mut furn, Vec3::new(ix1, iy0, bz), Furnishing::Anvil);
            put(&mut furn, Vec3::new(ix0, iy1, bz), Furnishing::Crate);
            put(&mut furn, Vec3::new(ix1, iy1, bz), Furnishing::SmithingTable);
            put(&mut furn, Vec3::new(ix1, iy0 + 1, bz), Furnishing::Grindstone);
            put(&mut furn, Vec3::new(ix0 + 1, iy1, bz), Furnishing::Shelf);
            put(&mut furn, Vec3::new(ix0 + 2, iy1 - 1, bz), Furnishing::Chest(CHEST_LOOT));
            put(&mut furn, Vec3::new(ix0 + 1, iy0 + 1, bz), Furnishing::Lantern("lantern_iron"));
            rooms.push(room(RoomKind::SmithyFloor, "Smithy", ix0, iy0, ix1, iy1));
        }
        BuildingKind::Tavern => {
            // West wing: two small rentable bedrooms. Main hall: bar.
            let part_x = center.x - 2;
            let split_y = center.y;
            let wz0 = bz;
            let wz1 = bz + shell.wall_h - 1;
            for y in iy0..=iy1 {
                let doorway = y == center.y - 1 || y == center.y + 1;
                for z in wz0..=wz1 {
                    if doorway && z < bz + 2 {
                        continue;
                    }
                    put(&mut furn, Vec3::new(part_x, y, z), Furnishing::Wall(shell.wall));
                }
            }
            for x in ix0..=(part_x - 1) {
                for z in wz0..=wz1 {
                    put(&mut furn, Vec3::new(x, split_y, z), Furnishing::Wall(shell.wall));
                }
            }
            // Beds in the two rooms.
            put(&mut furn, Vec3::new(ix0, iy0, bz), Furnishing::BedHead);
            put(&mut furn, Vec3::new(ix0, iy0 + 1, bz), Furnishing::BedTail);
            put(&mut furn, Vec3::new(ix0, split_y + 1, bz), Furnishing::BedHead);
            put(&mut furn, Vec3::new(ix0, split_y + 2, bz), Furnishing::BedTail);
            // Bar counter and shelves on the north wall of the hall.
            put(&mut furn, Vec3::new(center.x + 1, iy0, bz), Furnishing::Barrel);
            put(&mut furn, Vec3::new(center.x + 2, iy0, bz), Furnishing::Shelf);
            put(&mut furn, Vec3::new(center.x + 3, iy0, bz), Furnishing::Counter);
            put(&mut furn, Vec3::new(center.x + 4, iy0, bz), Furnishing::Counter);
            put(&mut furn, Vec3::new(ix1, iy0, bz), Furnishing::Bookshelf);
            // Tables and chairs in the hall.
            put(&mut furn, Vec3::new(center.x + 2, split_y, bz), Furnishing::Table);
            put(&mut furn, Vec3::new(center.x + 2, split_y - 1, bz), Furnishing::Chair);
            put(&mut furn, Vec3::new(center.x + 2, split_y + 1, bz), Furnishing::Chair);
            put(&mut furn, Vec3::new(center.x + 3, iy1, bz), Furnishing::Table);
            put(&mut furn, Vec3::new(center.x + 2, iy1, bz), Furnishing::Chair);
            put(&mut furn, Vec3::new(ix1, iy1, bz), Furnishing::Chest(FOOD_LOOT));
            put(&mut furn, Vec3::new(center.x + 1, split_y, bz), Furnishing::Lantern("lantern_copper"));
            put(&mut furn, Vec3::new(ix1, split_y, bz), Furnishing::Hearth);
            put(&mut furn, Vec3::new(center.x + 1, iy1, bz), Furnishing::Barrel);
            rooms.push(room(RoomKind::Bar, "Taproom", part_x + 1, iy0, ix1, iy1));
            rooms.push(room(RoomKind::Bedroom, "North room", ix0, iy0, part_x - 1, split_y - 1));
            rooms.push(room(RoomKind::Bedroom, "South room", ix0, split_y + 1, part_x - 1, iy1));
        }
        BuildingKind::Bakery => {
            put(&mut furn, Vec3::new(ix0, iy0, bz), Furnishing::Oven);
            put(&mut furn, Vec3::new(ix0 + 1, iy0, bz), Furnishing::Oven);
            put(&mut furn, Vec3::new(ix0, iy1, bz), Furnishing::Shelf);
            put(&mut furn, Vec3::new(ix0 + 1, iy1, bz), Furnishing::Counter);
            put(&mut furn, Vec3::new(ix1, iy0, bz), Furnishing::Table);
            put(&mut furn, Vec3::new(ix1 - 1, iy0, bz), Furnishing::Table);
            put(&mut furn, Vec3::new(ix1, iy1, bz), Furnishing::Barrel);
            put(&mut furn, Vec3::new(ix1, iy0 + 1, bz), Furnishing::Crate);
            put(&mut furn, Vec3::new(ix1 - 1, iy1, bz), Furnishing::Chest(FOOD_LOOT));
            put(&mut furn, Vec3::new(ix1 - 1, iy0 + 1, bz), Furnishing::Lantern("lantern_copper"));
            rooms.push(room(RoomKind::Kitchen, "Bakery", ix0, iy0, ix1, iy1));
        }
        BuildingKind::Storehouse => {
            for (x, y, f) in [
                (ix0, iy0, Furnishing::Crate),
                (ix0 + 2, iy0, Furnishing::Crate),
                (ix1, iy0, Furnishing::Crate),
                (ix0, iy0 + 2, Furnishing::Barrel),
                (ix1, iy0 + 2, Furnishing::Barrel),
                (ix0, iy1, Furnishing::Crate),
                (ix1, iy1, Furnishing::Barrel),
                (ix0 + 1, iy0, Furnishing::Shelf),
                (center.x, iy0, Furnishing::Chest(CHEST_LOOT)),
                (ix1 - 1, iy1, Furnishing::Crate),
                (ix0 + 2, iy1, Furnishing::Barrel),
                (ix1, iy1 - 2, Furnishing::Shelf),
                (ix0, iy0 + 1, Furnishing::Lantern("lantern_iron")),
            ] {
                put(&mut furn, Vec3::new(x, y, bz), f);
            }
            rooms.push(room(RoomKind::Storage, "Storehouse", ix0, iy0, ix1, iy1));
        }
        BuildingKind::TownHall => {
            // Long council table with chairs, hearth, shelves, chests, banners.
            for x in [center.x - 2, center.x, center.x + 2] {
                put(&mut furn, Vec3::new(x, center.y, bz), Furnishing::Table);
                put(&mut furn, Vec3::new(x, center.y - 1, bz), Furnishing::Chair);
                put(&mut furn, Vec3::new(x, center.y + 1, bz), Furnishing::Chair);
            }
            put(&mut furn, Vec3::new(center.x, iy0, bz), Furnishing::Table);
            put(&mut furn, Vec3::new(center.x, iy0 + 1, bz), Furnishing::Chair);
            put(&mut furn, Vec3::new(ix0, iy0 + 1, bz), Furnishing::Hearth);
            put(&mut furn, Vec3::new(ix0, iy0, bz), Furnishing::Bookshelf);
            put(&mut furn, Vec3::new(ix1, iy0, bz), Furnishing::Bookshelf);
            put(&mut furn, Vec3::new(ix0, iy1, bz), Furnishing::Banner("banner_blue"));
            put(&mut furn, Vec3::new(ix1, iy1, bz), Furnishing::Banner("banner_blue"));
            put(&mut furn, Vec3::new(ix0, iy1 - 1, bz), Furnishing::Chest(CHEST_LOOT));
            put(&mut furn, Vec3::new(ix1, iy1 - 1, bz), Furnishing::Chest(CHEST_LOOT));
            put(&mut furn, Vec3::new(ix0 + 1, iy0 + 2, bz), Furnishing::Lantern("lantern_copper"));
            put(&mut furn, Vec3::new(ix1 - 1, iy0 + 2, bz), Furnishing::Lantern("lantern_copper"));
            put(&mut furn, Vec3::new(ix0 + 1, iy1, bz), Furnishing::Shelf);
            put(&mut furn, Vec3::new(ix1 - 1, iy1, bz), Furnishing::Shelf);
            rooms.push(room(RoomKind::CouncilRoom, "Council hall", ix0, iy0, ix1, iy1));
        }
        BuildingKind::Chapel => {
            // Aisle down the middle to the altar, benches on both sides.
            for row in [center.y - 2, center.y, center.y + 2] {
                for x in ix0..=(center.x - 2) {
                    put(&mut furn, Vec3::new(x, row, bz), Furnishing::Bench);
                }
                for x in (center.x + 1)..=ix1 {
                    put(&mut furn, Vec3::new(x, row, bz), Furnishing::Bench);
                }
            }
            put(&mut furn, Vec3::new(center.x, iy0, bz), Furnishing::Altar);
            put(&mut furn, Vec3::new(center.x - 1, iy0, bz), Furnishing::Altar);
            put(&mut furn, Vec3::new(ix0, iy0, bz), Furnishing::Lantern("lantern_stone"));
            put(&mut furn, Vec3::new(ix1, iy0, bz), Furnishing::Lantern("lantern_stone"));
            put(&mut furn, Vec3::new(ix0, iy1, bz), Furnishing::Banner("banner_blue"));
            put(&mut furn, Vec3::new(ix1, iy1, bz), Furnishing::Banner("banner_white"));
            put(&mut furn, Vec3::new(ix1, iy1 - 1, bz), Furnishing::Chest(CHEST_LOOT));
            rooms.push(room(RoomKind::WorshipHall, "Chapel", ix0, iy0, ix1, iy1));
        }
        BuildingKind::Mill => {
            let ladder = Vec2::new(ix0, iy0);
            shell.ladder_pos = Some(ladder);
            put(&mut furn, Vec3::new(ix0 + 1, iy0 + 1, bz), Furnishing::Millstone);
            put(&mut furn, Vec3::new(ix1, iy0, bz), Furnishing::Crate);
            put(&mut furn, Vec3::new(ix1, iy1, bz), Furnishing::Barrel);
            put(&mut furn, Vec3::new(ix0 + 1, iy1 - 1, bz), Furnishing::Crate);
            put(&mut furn, Vec3::new(ix0 + 2, iy1, bz), Furnishing::Chest(CHEST_LOOT));
            put(&mut furn, Vec3::new(ix1 - 1, iy0 + 2, bz), Furnishing::Shelf);
            put(&mut furn, Vec3::new(center.x, center.y, bz), Furnishing::Table);
            put(&mut furn, Vec3::new(center.x, center.y + 1, bz), Furnishing::Chair);
            // Windmill sails outside the east wall, joined by a bearing block.
            let bearing = Vec3::new(x1 + 1, center.y, bz + 8);
            put(&mut furn, bearing, Furnishing::WindmillBearing);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                put(
                    &mut furn,
                    bearing + Vec3::new(dx, dy, 0),
                    Furnishing::WindmillSail("windmill_sail"),
                );
            }
            put(
                &mut furn,
                bearing + Vec3::new(1, 1, 0),
                Furnishing::WindmillSail("windmill_sail_white"),
            );
            rooms.push(room(RoomKind::MillFloor, "Mill", ix0, iy0, ix1, iy1));
        }
        BuildingKind::Watchtower => {
            let mid1 = bz + 4;
            let mid2 = bz + 9;
            let ladder = Vec2::new(ix0, iy0);
            shell.mid_floors = vec![mid1, mid2];
            shell.ladder_pos = Some(ladder);
            put(&mut furn, Vec3::new(ix1, iy0, bz), Furnishing::Chest(CHEST_LOOT));
            put(&mut furn, Vec3::new(ix1, iy1, bz), Furnishing::Crate);
            put(&mut furn, Vec3::new(ix0 + 1, iy1, bz), Furnishing::Lantern("lantern_iron"));
            put(&mut furn, Vec3::new(ix1, iy0, mid1 + 1), Furnishing::Table);
            put(&mut furn, Vec3::new(ix1, iy1, mid1 + 1), Furnishing::BedHead);
            put(&mut furn, Vec3::new(ix1 - 1, iy1, mid1 + 1), Furnishing::BedTail);
            put(&mut furn, Vec3::new(ix1, iy0, mid2 + 1), Furnishing::Lantern("lantern_iron"));
            put(&mut furn, Vec3::new(center.x, iy0, mid2 + 1), Furnishing::Banner("banner_red"));
            rooms.push(room(RoomKind::GuardRoom, "Watch floor", ix0, iy0, ix1, iy1));
        }
        BuildingKind::Well => {
            door = Some(Vec3::new(center.x, center.y + 3, bz));
        }
        BuildingKind::MarketStall => {
            // Back counter along the north edge, shelves and crates, open front.
            put(&mut furn, Vec3::new(ix0, y0, bz), Furnishing::Counter);
            put(&mut furn, Vec3::new(ix0 + 1, y0, bz), Furnishing::Counter);
            put(&mut furn, Vec3::new(center.x, y0, bz), Furnishing::Counter);
            put(&mut furn, Vec3::new(ix1 - 1, y0, bz), Furnishing::Counter);
            put(&mut furn, Vec3::new(ix1, y0, bz), Furnishing::Shelf);
            put(&mut furn, Vec3::new(ix0, y0 + 1, bz), Furnishing::Crate);
            put(&mut furn, Vec3::new(ix1, y0 + 1, bz), Furnishing::Barrel);
            put(&mut furn, Vec3::new(center.x, y0, bz + 2), Furnishing::Banner("banner_red"));
            put(&mut furn, Vec3::new(center.x, y0 + 1, bz), Furnishing::Chest(CHEST_LOOT));
            put(&mut furn, Vec3::new(center.x, center.y, bz), Furnishing::Lantern("lantern_iron"));
            door = Some(Vec3::new(center.x, y1, bz));
            rooms.push(room(RoomKind::ShopFloor, "Market stall", x0, y0, x1, y1));
        }
        BuildingKind::WallSegment => {
            door = None;
        }
        BuildingKind::Gate => {
            door = Some(Vec3::new(center.x, center.y, bz));
        }
        BuildingKind::Manor => {
            // West wing: master and guest bedrooms. East wing: great hall.
            let part_x = center.x - 2;
            let split_y = center.y;
            let wz0 = bz;
            let wz1 = bz + shell.wall_h - 1;
            for y in iy0..=iy1 {
                let doorway = y == center.y - 1 || y == center.y + 1;
                for z in wz0..=wz1 {
                    if doorway && z < bz + 2 {
                        continue;
                    }
                    put(&mut furn, Vec3::new(part_x, y, z), Furnishing::Wall(shell.wall));
                }
            }
            for x in ix0..=(part_x - 1) {
                for z in wz0..=wz1 {
                    put(&mut furn, Vec3::new(x, split_y, z), Furnishing::Wall(shell.wall));
                }
            }
            // Master bedroom.
            put(&mut furn, Vec3::new(ix0, iy0, bz), Furnishing::BedHead);
            put(&mut furn, Vec3::new(ix0, iy0 + 1, bz), Furnishing::BedTail);
            put(&mut furn, Vec3::new(ix0 + 2, iy0, bz), Furnishing::Chest(CHEST_LOOT));
            put(&mut furn, Vec3::new(ix0, split_y - 1, bz), Furnishing::Shelf);
            // Guest bedroom.
            put(&mut furn, Vec3::new(ix0, split_y + 1, bz), Furnishing::BedHead);
            put(&mut furn, Vec3::new(ix0, split_y + 2, bz), Furnishing::BedTail);
            put(&mut furn, Vec3::new(ix0 + 2, split_y + 1, bz), Furnishing::Shelf);
            // Great hall.
            put(&mut furn, Vec3::new(ix1, iy0, bz), Furnishing::Hearth);
            put(&mut furn, Vec3::new(center.x + 1, iy0, bz), Furnishing::Bookshelf);
            put(&mut furn, Vec3::new(center.x, iy0, bz), Furnishing::Table);
            put(&mut furn, Vec3::new(center.x, iy0 + 1, bz), Furnishing::Chair);
            put(&mut furn, Vec3::new(center.x + 1, center.y, bz), Furnishing::Table);
            put(&mut furn, Vec3::new(center.x + 1, center.y - 1, bz), Furnishing::Chair);
            put(&mut furn, Vec3::new(center.x + 1, center.y + 1, bz), Furnishing::Chair);
            put(&mut furn, Vec3::new(ix1, iy1, bz), Furnishing::Chest(CHEST_LOOT));
            put(&mut furn, Vec3::new(ix1, iy0 + 1, bz), Furnishing::Lantern("lantern_copper"));
            put(&mut furn, Vec3::new(ix1, iy1 - 1, bz), Furnishing::Banner("banner_green"));
            rooms.push(room(RoomKind::LivingRoom, "Great hall", part_x + 1, iy0, ix1, iy1));
            rooms.push(room(RoomKind::Bedroom, "Master bedroom", ix0, iy0, part_x - 1, split_y - 1));
            rooms.push(room(RoomKind::Bedroom, "Guest bedroom", ix0, split_y + 1, part_x - 1, iy1));
        }
        BuildingKind::CastleKeep => {
            // Keep occupies the north 14 rows, walled courtyard the south 8.
            let keep_y1 = y0 + 13;
            let court_y0 = keep_y1 + 1;
            let court_y1 = y1;
            let part_x = center.x - 4;
            let split_y = y0 + 6;
            let wz0 = bz;
            let wz1 = bz + shell.wall_h - 1;
            // West wing: treasury north, guard room south.
            for y in iy0..=keep_y1 - 1 {
                let doorway = y == split_y - 1 || y == split_y + 1;
                for z in wz0..=wz1 {
                    if doorway && z < bz + 2 {
                        continue;
                    }
                    put(&mut furn, Vec3::new(part_x, y, z), Furnishing::Wall(shell.wall));
                }
            }
            for x in ix0..=(part_x - 1) {
                for z in wz0..=wz1 {
                    put(&mut furn, Vec3::new(x, split_y, z), Furnishing::Wall(shell.wall));
                }
            }
            // Treasury: chests and shelves.
            for (x, y) in [
                (ix0, iy0),
                (ix0 + 1, iy0),
                (ix0 + 2, iy0),
                (ix0, split_y - 1),
            ] {
                put(&mut furn, Vec3::new(x, y, bz), Furnishing::Chest(HORDE_LOOT));
            }
            put(&mut furn, Vec3::new(ix0 + 2, split_y - 1, bz), Furnishing::Shelf);
            put(&mut furn, Vec3::new(ix0, iy0 + 2, bz), Furnishing::Lantern("lantern_gold"));
            // Guard room: table, chairs, weapon shelf and a chest.
            put(&mut furn, Vec3::new(ix0, split_y + 1, bz), Furnishing::Table);
            put(&mut furn, Vec3::new(ix0, split_y + 2, bz), Furnishing::Chair);
            put(&mut furn, Vec3::new(ix0 + 2, split_y + 1, bz), Furnishing::Chest(CHEST_LOOT));
            put(&mut furn, Vec3::new(ix0, keep_y1 - 2, bz), Furnishing::Shelf);
            put(&mut furn, Vec3::new(ix0, keep_y1 - 1, bz), Furnishing::Crate);
            // Throne room: dais, throne, banners, tables, shelves, chests.
            let dais_y = iy0 + 1;
            for x in (center.x - 2)..=(center.x + 2) {
                for y in iy0..=dais_y {
                    put(&mut furn, Vec3::new(x, y, bz), Furnishing::Counter);
                }
            }
            put(&mut furn, Vec3::new(center.x, iy0, bz + 1), Furnishing::Throne);
            put(&mut furn, Vec3::new(center.x - 3, iy0, bz), Furnishing::Banner("banner_purple"));
            put(&mut furn, Vec3::new(center.x + 3, iy0, bz), Furnishing::Banner("banner_purple"));
            put(&mut furn, Vec3::new(center.x + 4, iy0, bz), Furnishing::Bookshelf);
            put(&mut furn, Vec3::new(ix1, iy0, bz), Furnishing::Hearth);
            put(&mut furn, Vec3::new(center.x, split_y, bz), Furnishing::Table);
            put(&mut furn, Vec3::new(center.x, split_y - 1, bz), Furnishing::Chair);
            put(&mut furn, Vec3::new(center.x, split_y + 1, bz), Furnishing::Chair);
            put(&mut furn, Vec3::new(ix1, keep_y1 - 1, bz), Furnishing::Chest(HORDE_LOOT));
            put(&mut furn, Vec3::new(ix1, split_y, bz), Furnishing::Shelf);
            put(&mut furn, Vec3::new(ix1 - 1, keep_y1 - 1, bz), Furnishing::Banner("banner_red"));
            put(&mut furn, Vec3::new(part_x + 1, keep_y1 - 1, bz), Furnishing::Lantern("lantern_copper"));
            // Keep door opens south into the courtyard (renderer uses y = keep_y1).
            door = Some(Vec3::new(center.x, keep_y1, bz));
            // Courtyard walls with a south gate opening, crates and a chest.
            for x in x0..=x1 {
                for z in bz..=(bz + 2) {
                    let gate = (center.x - 1..=center.x + 1).contains(&x);
                    if !(gate && z < bz + 2) {
                        put(&mut furn, Vec3::new(x, court_y1, z), Furnishing::Wall(shell.wall));
                    }
                }
            }
            for y in court_y0..=court_y1 {
                for z in bz..=(bz + 2) {
                    put(&mut furn, Vec3::new(x0, y, z), Furnishing::Wall(shell.wall));
                    put(&mut furn, Vec3::new(x1, y, z), Furnishing::Wall(shell.wall));
                }
            }
            put(&mut furn, Vec3::new(x0 + 1, court_y0 + 1, bz), Furnishing::Crate);
            put(&mut furn, Vec3::new(x0 + 1, court_y0 + 2, bz), Furnishing::Barrel);
            put(&mut furn, Vec3::new(x1 - 1, court_y1 - 1, bz), Furnishing::Chest(CHEST_LOOT));
            put(&mut furn, Vec3::new(center.x, court_y0 + 3, bz), Furnishing::Lantern("lantern_iron"));
            rooms.push(room(RoomKind::ThroneRoom, "Throne room", part_x + 1, iy0, ix1, keep_y1 - 1));
            rooms.push(room(RoomKind::Treasury, "Treasury", ix0, iy0, part_x - 1, split_y - 1));
            rooms.push(room(RoomKind::GuardRoom, "Guard room", ix0, split_y + 1, part_x - 1, keep_y1 - 1));
            rooms.push(room(RoomKind::Courtyard, "Courtyard", x0, court_y0, x1, court_y1));
        }
    }

    // Higher building levels add extra furnishing in the free interior space.
    if !matches!(
        kind,
        BuildingKind::Well | BuildingKind::WallSegment | BuildingKind::Gate | BuildingKind::CastleKeep
    ) {
        let extras = (level.saturating_sub(1) * 2) as usize;
        if extras > 0 && ix1 > ix0 && iy1 > iy0 {
            let mut occupied: std::collections::HashSet<(i32, i32, i32)> = furn
                .iter()
                .filter(|p| matches!(p.furnishing, Furnishing::Wall(_)) || p.pos.z == bz)
                .map(|p| (p.pos.x, p.pos.y, p.pos.z))
                .collect();
            let door_pos = door.map(|d| (d.x, d.y));
            let extra_kinds = [
                Furnishing::Shelf,
                Furnishing::Crate,
                Furnishing::Lantern("lantern_copper"),
                Furnishing::Bookshelf,
                Furnishing::Barrel,
                Furnishing::Chair,
                Furnishing::Table,
                Furnishing::Chest(CHEST_LOOT),
            ];
            let mut added = 0usize;
            'outer: for y in iy0..=iy1 {
                for x in ix0..=ix1 {
                    if added >= extras {
                        break 'outer;
                    }
                    if door_pos.is_some_and(|(dx, dy)| dx == x && dy == y) {
                        continue;
                    }
                    if let Some((dx, dy)) = door_pos {
                        let inside_y = if door_south { dy - 1 } else { dy + 1 };
                        if x == dx && y == inside_y {
                            continue;
                        }
                    }
                    let key = (x, y, bz);
                    if occupied.contains(&key) {
                        continue;
                    }
                    // Stay off partition walls at this height.
                    if furn.iter().any(|p| {
                        matches!(p.furnishing, Furnishing::Wall(_))
                            && p.pos.x == x
                            && p.pos.y == y
                            && p.pos.z == bz
                    }) {
                        continue;
                    }
                    let furnishing = extra_kinds[added % extra_kinds.len()].clone();
                    // Higher levels also add a second storage spot near the walls.
                    if added % 3 == 2 {
                        for zoff in 0..=2 {
                            occupied.insert((x, y, bz + zoff));
                        }
                    }
                    occupied.insert(key);
                    put(&mut furn, Vec3::new(x, y, bz), furnishing);
                    added += 1;
                }
            }
        }
    }

    let mut sleep_spots = Vec::new();
    let mut stock_spots = Vec::new();
    let mut work_spots = Vec::new();
    for p in &furn {
        match p.furnishing {
            Furnishing::BedHead => sleep_spots.push(p.pos),
            Furnishing::Shelf | Furnishing::Bookshelf | Furnishing::Counter => {
                stock_spots.push(p.pos)
            }
            Furnishing::Counter | Furnishing::Anvil | Furnishing::Forge | Furnishing::Oven
            | Furnishing::Altar | Furnishing::Throne => work_spots.push(p.pos),
            Furnishing::Chest(_) => {}
            _ => {}
        }
    }
    // Structural partition walls stay in `furnishings` as wall entries; they
    // are rendered with the building and ignored by furniture checks.
    let _ = name;
    BuildingLayout {
        shell,
        furnishings: furn,
        sleep_spots,
        stock_spots,
        work_spots,
        rooms,
        door,
    }
}

/// Build one deterministic building marker (type, shop/home id, household id).
pub fn make_marker(
    place_id: &str,
    place_key: &str,
    kind: BuildingKind,
    center: Vec2<i32>,
    base_z: i32,
    door_south: bool,
    variant: u8,
    index: usize,
    theme: BuildingTheme,
    realm: RealmStyle,
    name: &str,
    level: u8,
) -> BuildingMarker {
    let level = level.clamp(1, 5);
    let size = kind.size_for_level(level);
    let layout = building_layout(kind, center, size, base_z, door_south, variant, name, theme, level);
    let household = if kind.is_home() || kind.is_shop() || matches!(kind, BuildingKind::CastleKeep) {
        format!("{place_key}-household-{index:02}")
    } else {
        format!("{place_key}-household-civic")
    };
    let home_id = if kind.is_home() {
        Some(format!("{place_key}-home-{index:02}"))
    } else {
        None
    };
    let shop_id = if kind.is_shop() {
        Some(format!("{place_key}-shop-{index:02}"))
    } else {
        None
    };
    BuildingMarker {
        kind,
        building_id: format!("{place_key}-{}-{index:02}", kind.id()),
        place_id: place_id.to_string(),
        home_id,
        shop_id,
        owner_household_id: household,
        sleep_spots: layout.sleep_spots,
        stock_spots: layout.stock_spots,
        work_spots: layout.work_spots,
        rooms: layout.rooms,
        theme,
        realm,
        level,
        base_z,
        center,
        size,
        door_south,
        variant,
        door: layout.door,
        construction: None,
    }
}

fn write_furnishing<W: BuildingWriter>(
    w: &mut W,
    p: &FurnishingPlacement,
    theme: BuildingTheme,
    level: u8,
) {
    let pos = p.pos;
    let id = |id: &'static str| themed_id(theme, level, id);
    match p.furnishing {
        Furnishing::BedHead => w.set_block(pos, Block::air(SpriteKind::BedWoodWoodlandHead)),
        Furnishing::BedTail => w.set_block(pos, Block::air(SpriteKind::BedWoodWoodlandTail)),
        Furnishing::Table => w.set_id(pos, id("table_oak")),
        Furnishing::Chair => w.set_id(pos, id("chair_oak")),
        Furnishing::Chest(loot) => w.chest(pos, loot),
        Furnishing::Hearth => w.set_block(pos, Block::air(SpriteKind::Hearth)),
        Furnishing::Shelf => w.set_id(pos, id("shelf_oak")),
        Furnishing::Bookshelf => w.set_id(pos, id("bookshelf_oak")),
        Furnishing::Counter => w.set_id(pos, id("wood_oak_planks")),
        Furnishing::Oven => w.set_id(pos, id("oven_brick")),
        Furnishing::Barrel => w.set_id(pos, id("barrel_oak")),
        Furnishing::Crate => w.set_id(pos, id("crate_oak")),
        Furnishing::Lantern(lantern) => w.set_id(pos, id(lantern)),
        Furnishing::Banner(banner) => w.set_id(pos, id(banner)),
        Furnishing::Anvil => w.set_block(pos, Block::air(SpriteKind::Anvil)),
        Furnishing::Forge => w.set_block(pos, Block::air(SpriteKind::Forge)),
        Furnishing::Bellows => w.set_id(pos, id("smithing_bellows")),
        Furnishing::Quench => w.set_id(pos, id("smithing_quench")),
        Furnishing::Grindstone => w.set_id(pos, id("smithing_grindstone")),
        Furnishing::SmithingTable => w.set_id(pos, id("smithing_smithing_table")),
        Furnishing::Millstone => w.set_id(pos, id("millstone")),
        Furnishing::WindmillBearing => w.set_id(pos, id("windmill_bearing")),
        Furnishing::WindmillSail(sail) => w.set_id(pos, id(sail)),
        Furnishing::Bench => w.set_block(pos, Block::air(SpriteKind::BenchWoodWoodland)),
        Furnishing::Altar => w.set_id(pos, id("stonefam_marble_block")),
        Furnishing::Throne => w.set_id(pos, id("chair_oak")),
        Furnishing::Wall(wall) => w.set_id(pos, wall),
    }
}

fn render_shell<W: BuildingWriter>(
    w: &mut W,
    shell: &ShellSpec,
    b: &BuildingMarker,
    door_override: Option<(i32, i32)>,
) {
    let (x0, x1, y0, y1) = b.footprint();
    let bz = b.base_z;
    let (door_x, door_y) = door_override.unwrap_or_else(|| {
        (
            b.center.x,
            if b.door_south {
                y1
            } else {
                y0
            },
        )
    });
    // Foundation, floor and cleared interior volume (no building buried in a
    // hill, even on a slope outside the settlement pad).
    for y in y0..=y1 {
        for x in x0..=x1 {
            for z in (bz - 8)..bz {
                w.set_id(Vec3::new(x, y, z), shell.foundation);
            }
            w.set_id(Vec3::new(x, y, bz - 1), shell.floor);
            for z in bz..(bz + 26) {
                w.clear(Vec3::new(x, y, z));
            }
        }
    }
    // Walls and corner trim.
    for z in bz..(bz + shell.wall_h) {
        for x in x0..=x1 {
            w.set_id(Vec3::new(x, y0, z), shell.wall);
            w.set_id(Vec3::new(x, y1, z), shell.wall);
        }
        for y in (y0 + 1)..y1 {
            w.set_id(Vec3::new(x0, y, z), shell.wall);
            w.set_id(Vec3::new(x1, y, z), shell.wall);
        }
        for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
            w.set_id(Vec3::new(x, y, z), shell.trim);
        }
    }
    // Interior clear.
    for y in (y0 + 1)..y1 {
        for x in (x0 + 1)..x1 {
            for z in bz..(bz + shell.wall_h) {
                w.clear(Vec3::new(x, y, z));
            }
        }
    }
    // Interior floors for two-storey buildings.
    for &mid in &shell.mid_floors {
        for y in (y0 + 1)..y1 {
            for x in (x0 + 1)..x1 {
                if shell.ladder_pos == Some(Vec2::new(x, y)) {
                    w.clear(Vec3::new(x, y, mid));
                } else {
                    w.set_id(Vec3::new(x, y, mid), shell.floor);
                }
            }
        }
    }
    // Ladder column.
    if let Some(l) = shell.ladder_pos {
        for z in bz..(bz + shell.wall_h) {
            w.set_id(Vec3::new(l.x, l.y, z), shell.ladder);
        }
    }
    // Door opening with real door sprites, plus a clear step outside.
    let door_ori = if door_override.is_some() || b.door_south {
        0
    } else {
        2
    };
    w.set_block(Vec3::new(door_x, door_y, bz), door_block(door_ori));
    w.set_block(Vec3::new(door_x, door_y, bz + 1), door_block(door_ori));
    if shell.wall_h > 2 {
        w.set_id(Vec3::new(door_x, door_y, bz + 2), shell.door_lib);
    }
    let approach_y = if door_override.is_some() || b.door_south {
        door_y + 1
    } else {
        door_y - 1
    };
    // Solid door step outside the footprint so the threshold is never floating.
    w.set_id(Vec3::new(door_x, approach_y, bz - 1), shell.floor);
    for z in bz..(bz + 3) {
        w.clear(Vec3::new(door_x, approach_y, z));
    }
    // Windows on all walls (two rows on two-storey buildings).
    let door_on_north = match door_override {
        Some((_, dy)) => dy == y0,
        None => !b.door_south,
    };
    for x in ((x0 + 2)..=(x1 - 2)).step_by(2) {
        for (wy, is_door_wall) in [(y0, door_on_north), (y1, !door_on_north)] {
            if is_door_wall && (x - door_x).abs() <= 1 {
                continue;
            }
            let z = bz + 1;
            if z < bz + shell.wall_h {
                w.set_id(Vec3::new(x, wy, bz), shell.frame);
                w.set_block(Vec3::new(x, wy, z), window_block());
            }
            if shell.wall_h >= 8 {
                w.set_id(Vec3::new(x, wy, bz + 5), shell.frame);
                w.set_block(Vec3::new(x, wy, bz + 6), window_block());
            }
        }
    }
    for y in ((y0 + 2)..=(y1 - 2)).step_by(2) {
        for wx in [x0, x1] {
            w.set_id(Vec3::new(wx, y, bz), shell.frame);
            w.set_block(Vec3::new(wx, y, bz + 1), window_block());
            if shell.wall_h >= 8 {
                w.set_id(Vec3::new(wx, y, bz + 5), shell.frame);
                w.set_block(Vec3::new(wx, y, bz + 6), window_block());
            }
        }
    }
    // Gable roof with overhang, closed gable ends and a ridge. The outer rows
    // rest on the wall top so the roof is connected and closed.
    let roof_base = bz + shell.wall_h;
    let max_k = (y1 - y0) / 2;
    for y in (y0 - 1)..=(y1 + 1) {
        let k = (y - y0).min(y1 - y).max(0);
        let rz = roof_base + k;
        for x in (x0 - 1)..=(x1 + 1) {
            let id = if k == max_k { shell.ridge } else { shell.roof };
            w.set_id(Vec3::new(x, y, rz), id);
        }
        if rz > roof_base {
            for z in roof_base..rz {
                w.set_id(Vec3::new(x0, y, z), shell.wall);
                w.set_id(Vec3::new(x1, y, z), shell.wall);
            }
        }
    }
    // Chimney sits on the roof.
    if shell.chimney {
        let ch_x = x0 + 2;
        let ch_y = y0 + 2;
        let k = (ch_y - y0).min(y1 - ch_y).max(0);
        let rz = roof_base + k;
        let id = if b.variant % 2 == 0 { "chimney_stone" } else { "chimney_brick" };
        let id = themed_id(b.theme, b.level, id);
        w.set_id(Vec3::new(ch_x, ch_y, rz + 1), id);
        w.set_id(Vec3::new(ch_x, ch_y, rz + 2), id);
    }
}

fn render_well<W: BuildingWriter>(w: &mut W, b: &BuildingMarker) {
    let (x0, x1, y0, y1) = b.footprint();
    let bz = b.base_z;
    let cx = b.center.x;
    let cy = b.center.y;
    for y in y0..=y1 {
        for x in x0..=x1 {
            for z in (bz - 4)..bz {
                w.set_id(Vec3::new(x, y, z), themed_id(b.theme, b.level, "stonefam_cobble_block"));
            }
            w.set_id(Vec3::new(x, y, bz - 1), themed_id(b.theme, b.level, "stonefam_cobble_block"));
            for z in bz..(bz + 4) {
                w.clear(Vec3::new(x, y, z));
            }
        }
    }
    for dy in -1..=1 {
        for dx in -1..=1 {
            if dx == 0 && dy == 0 {
                w.set_block(Vec3::new(cx, cy, bz), Block::water(SpriteKind::Empty));
                w.set_block(Vec3::new(cx, cy, bz - 1), Block::water(SpriteKind::Empty));
            } else {
                w.set_id(Vec3::new(cx + dx, cy + dy, bz), themed_id(b.theme, b.level, "stonefam_cobble_block"));
            }
        }
    }
    for (dx, dy) in [(-2, 0), (2, 0), (0, -2), (0, 2)] {
        w.set_id(Vec3::new(cx + dx, cy + dy, bz), themed_id(b.theme, b.level, "stonefam_cobble_block"));
        w.set_id(Vec3::new(cx + dx, cy + dy, bz + 1), themed_id(b.theme, b.level, "wood_oak_fence"));
        w.set_id(Vec3::new(cx + dx, cy + dy, bz + 2), themed_id(b.theme, b.level, "roof_ridge_tile"));
        w.set_id(Vec3::new(cx + dx, cy + dy, bz + 3), themed_id(b.theme, b.level, "roof_ridge_tile"));
    }
    w.set_id(Vec3::new(cx, cy - 1, bz + 3), themed_id(b.theme, b.level, "roof_ridge_tile"));
    w.set_id(Vec3::new(cx, cy + 1, bz + 3), themed_id(b.theme, b.level, "roof_ridge_tile"));
    // Clear a walk-up tile on the south side.
    w.set_id(Vec3::new(cx, cy + 3, bz - 1), themed_id(b.theme, b.level, "stonefam_cobble_block"));
    for z in bz..(bz + 3) {
        w.clear(Vec3::new(cx, cy + 3, z));
    }
}

fn render_market_stall<W: BuildingWriter>(w: &mut W, b: &BuildingMarker, layout: &BuildingLayout) {
    let (x0, x1, y0, y1) = b.footprint();
    let bz = b.base_z;
    let cx = b.center.x;
    for y in y0..=y1 {
        for x in x0..=x1 {
            for z in (bz - 4)..bz {
                w.set_id(Vec3::new(x, y, z), themed_id(b.theme, b.level, "stonefam_cobble_block"));
            }
            w.set_id(Vec3::new(x, y, bz - 1), themed_id(b.theme, b.level, "stonefam_cobble_block"));
            for z in bz..(bz + 5) {
                w.clear(Vec3::new(x, y, z));
            }
        }
    }
    for (px, py) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
        for z in bz..(bz + 3) {
            w.set_id(Vec3::new(px, py, z), themed_id(b.theme, b.level, "wood_oak_log"));
        }
    }
    for y in y0..=y1 {
        for x in x0..=x1 {
            w.set_id(Vec3::new(x, y, bz + 3), themed_id(b.theme, b.level, "wood_oak_slab"));
        }
    }
    let _ = cx;
    for p in &layout.furnishings {
        write_furnishing(w, p, b.theme, b.level);
    }
}

fn render_wall_segment<W: BuildingWriter>(w: &mut W, b: &BuildingMarker) {
    let (x0, x1, y0, y1) = b.footprint();
    let bz = b.base_z;
    for y in y0..=y1 {
        for x in x0..=x1 {
            for z in (bz - 4)..bz {
                w.set_id(Vec3::new(x, y, z), themed_id(b.theme, b.level, "stonefam_cobble_block"));
            }
            for z in bz..(bz + 6) {
                w.clear(Vec3::new(x, y, z));
            }
            for z in bz..(bz + 4) {
                let id = if (x + y) % 5 == 0 {
                    themed_id(b.theme, b.level, "stonefam_granite_block")
                } else {
                    themed_id(b.theme, b.level, "stonefam_bricks_block")
                };
                w.set_id(Vec3::new(x, y, z), id);
            }
            if (x & 1) == 0 {
                w.set_id(Vec3::new(x, y, bz + 4), themed_id(b.theme, b.level, "stonefam_bricks_wall"));
            }
        }
    }
}

fn render_gate<W: BuildingWriter>(w: &mut W, b: &BuildingMarker) {
    let (x0, x1, y0, y1) = b.footprint();
    let bz = b.base_z;
    let cx = b.center.x;
    let cy = b.center.y;
    for y in y0..=y1 {
        for x in x0..=x1 {
            for z in (bz - 4)..bz {
                w.set_id(Vec3::new(x, y, z), themed_id(b.theme, b.level, "stonefam_cobble_block"));
            }
            for z in bz..(bz + 10) {
                w.clear(Vec3::new(x, y, z));
            }
        }
    }
    let open_lo = cx - 2;
    let open_hi = cx + 2;
    let _ = cy;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let in_opening = x >= open_lo && x <= open_hi;
            if in_opening {
                // Walk-through gate: two high wide door sprites, arch above.
                w.set_block(Vec3::new(x, y, bz), wide_door_block(0));
                w.set_block(Vec3::new(x, y, bz + 1), wide_door_block(0));
                for z in (bz + 2)..(bz + 6) {
                    w.set_id(Vec3::new(x, y, z), themed_id(b.theme, b.level, "stonefam_bricks_wall"));
                }
                continue;
            }
            let tower = (x <= x0 + 1) || (x >= x1 - 1);
            let height = if tower { 8 } else { 7 };
            for z in bz..(bz + height) {
                let id = if (x + y + z) % 7 == 0 && tower {
                    themed_id(b.theme, b.level, "stonefam_granite_block")
                } else {
                    themed_id(b.theme, b.level, "stonefam_bricks_block")
                };
                w.set_id(Vec3::new(x, y, z), id);
            }
            if tower && (x + y) % 2 == 0 {
                w.set_id(Vec3::new(x, y, bz + height), themed_id(b.theme, b.level, "stonefam_bricks_wall"));
            }
        }
    }
}

fn render_castle_courtyard<W: BuildingWriter>(w: &mut W, b: &BuildingMarker, layout: &BuildingLayout) {
    let (x0, x1, y0, y1) = b.footprint();
    let bz = b.base_z;
    let keep_y1 = y0 + 13;
    let court_y0 = keep_y1 + 1;
    for y in court_y0..=y1 {
        for x in x0..=x1 {
            for z in (bz - 8)..bz {
                w.set_id(Vec3::new(x, y, z), themed_id(b.theme, b.level, "stonefam_cobble_block"));
            }
            w.set_id(Vec3::new(x, y, bz - 1), themed_id(b.theme, b.level, "stonefam_cobble_block"));
            for z in bz..(bz + 26) {
                w.clear(Vec3::new(x, y, z));
            }
        }
    }
    // Courtyard furnishings (walls, crates, chest, lantern) are already in the
    // layout; render only the ones in the courtyard so the keep shell stays
    // handled by the normal shell renderer.
    for p in &layout.furnishings {
        if p.pos.y >= court_y0 && p.pos.y <= y1 {
            write_furnishing(w, p, b.theme, b.level);
        }
    }
    // Clear the courtyard gate opening and the keep doorway.
    for x in (b.center.x - 1)..=(b.center.x + 1) {
        for z in bz..(bz + 2) {
            w.clear(Vec3::new(x, y1, z));
        }
    }
    for z in bz..(bz + 2) {
        w.clear(Vec3::new(b.center.x, court_y0, z));
    }
    // Ensure the keep approach tile is floor.
}

/// Render a building site with scaffolding and a visible stage that changes
/// as construction progresses. Finishing shows the complete building with the
/// scaffolding still around it; Complete renders the normal finished building.
fn render_construction_site<W: BuildingWriter>(
    w: &mut W,
    b: &BuildingMarker,
    theme: BuildingTheme,
    stage: common::building_plan::BuildStage,
) {
    use common::building_plan::BuildStage;
    let (x0, x1, y0, y1) = b.footprint();
    let bz = b.base_z;
    let shell = shell_for(b.kind, b.variant, theme, b.level);
    let wall_h = shell.wall_h.max(4);
    let scaffold_id = if theme == BuildingTheme::Hearthwake {
        themed_id(theme, b.level, "scaffolding_oak")
    } else {
        // Overworld libraries have no dedicated scaffolding block.
        "wood_oak_fence"
    };
    let platform_id = themed_id(theme, b.level, "wood_oak_planks");

    // Clear the site and lay the foundation slab.
    for y in y0..=y1 {
        for x in x0..=x1 {
            for z in (bz - 4)..bz {
                w.set_id(Vec3::new(x, y, z), shell.foundation);
            }
            w.set_id(Vec3::new(x, y, bz - 1), shell.foundation);
            for z in bz..(bz + 28) {
                w.clear(Vec3::new(x, y, z));
            }
        }
    }

    if stage == BuildStage::Finishing {
        // Nearly done: full building with its final level materials, plus
        // scaffolding that is still being taken down.
        let mut finished = b.clone();
        finished.construction = None;
        render_building(w, &finished, theme);
    } else {
        let wall_top = match stage {
            BuildStage::Foundation => bz,
            BuildStage::Walls => bz + (wall_h / 2).max(2),
            BuildStage::Roof => bz + wall_h,
            BuildStage::Finishing | BuildStage::Complete => bz + wall_h,
        };
        // Perimeter foundation and walls up to this stage's height.
        for z in bz..=wall_top {
            for x in x0..=x1 {
                for y in [y0, y1] {
                    let corner = x == x0 || x == x1;
                    let id = if corner { shell.trim } else { shell.wall };
                    w.set_id(Vec3::new(x, y, z), id);
                }
            }
            for y in (y0 + 1)..y1 {
                for x in [x0, x1] {
                    w.set_id(Vec3::new(x, y, z), shell.wall);
                }
            }
        }
        if stage == BuildStage::Foundation {
            // Low foundation walls and a pile of materials at the centre.
            for y in y0..=y1 {
                for x in x0..=x1 {
                    w.set_id(Vec3::new(x, y, bz), shell.foundation);
                }
            }
            let pile = themed_id(theme, b.level, "wood_oak_planks");
            w.set_id(Vec3::new(b.center.x, b.center.y, bz), pile);
            w.set_id(Vec3::new(b.center.x + 1, b.center.y, bz), pile);
            w.set_id(Vec3::new(b.center.x, b.center.y, bz - 1), shell.foundation);
        } else {
            // Open interior so the half-built walls read clearly.
            for y in (y0 + 1)..y1 {
                for x in (x0 + 1)..x1 {
                    for z in bz..=(wall_top + 2) {
                        w.clear(Vec3::new(x, y, z));
                    }
                }
            }
        }
        if stage == BuildStage::Roof {
            // Wall plate and roof frame beams waiting for the roof tiles.
            for x in x0..=x1 {
                for y in [y0, y1] {
                    w.set_id(Vec3::new(x, y, bz + wall_h), shell.ridge);
                }
            }
            for y in (y0 + 1)..y1 {
                for x in [x0, x1] {
                    w.set_id(Vec3::new(x, y, bz + wall_h), shell.ridge);
                }
            }
            // Window frames and door opening appear at roof stage.
            for x in ((x0 + 2)..=(x1 - 2)).step_by(2) {
                for wy in [y0, y1] {
                    w.set_id(Vec3::new(x, wy, bz + 1), shell.frame);
                    w.set_block(Vec3::new(x, wy, bz + 2), window_block());
                }
            }
            let door_y = if b.door_south { y1 } else { y0 };
            w.set_block(Vec3::new(b.center.x, door_y, bz), door_block(if b.door_south { 0 } else { 2 }));
            w.set_block(Vec3::new(b.center.x, door_y, bz + 1), door_block(if b.door_south { 0 } else { 2 }));
        } else if stage == BuildStage::Walls {
            // Mid-wall scaffold platform and a doorway gap.
            let door_y = if b.door_south { y1 } else { y0 };
            for z in bz..=bz + 1 {
                w.clear(Vec3::new(b.center.x, door_y, z));
            }
        }
    }

    // Scaffolding around the outside. It is taller at later stages and has
    // wooden work platforms at each lift.
    let scaffold_h = match stage {
        BuildStage::Foundation => 4,
        BuildStage::Walls => (wall_h / 2).max(2) + 3,
        BuildStage::Roof => wall_h + 3,
        BuildStage::Finishing => wall_h + 4,
        BuildStage::Complete => 0,
    };
    if scaffold_h == 0 {
        return;
    }
    let sx0 = x0 - 1;
    let sx1 = x1 + 1;
    let sy0 = y0 - 1;
    let sy1 = y1 + 1;
    let mut posts: Vec<Vec2<i32>> = Vec::new();
    for x in (sx0..=sx1).step_by(2) {
        posts.push(Vec2::new(x, sy0));
        posts.push(Vec2::new(x, sy1));
    }
    for y in ((sy0 + 1)..sy1).step_by(2) {
        posts.push(Vec2::new(sx0, y));
        posts.push(Vec2::new(sx1, y));
    }
    // Keep the doorway side open at ground level.
    let door_x = b.center.x;
    let door_side_y = if b.door_south { sy1 } else { sy0 };
    for p in &posts {
        let blocks_door = p.x == door_x && p.y == door_side_y;
        let top = if blocks_door { bz + 2 } else { bz + scaffold_h };
        for z in bz..=top {
            if blocks_door && z >= bz + 2 {
                w.set_id(Vec3::new(p.x, p.y, z), scaffold_id);
            } else if blocks_door {
                w.clear(Vec3::new(p.x, p.y, z));
            } else {
                w.set_id(Vec3::new(p.x, p.y, z), scaffold_id);
            }
        }
    }
    // Horizontal work platforms and rails every two blocks.
    let mut z = bz + 2;
    while z <= bz + scaffold_h {
        for x in sx0..=sx1 {
            for y in [sy0, sy1] {
                if x == door_x && y == door_side_y && z <= bz + 2 {
                    continue;
                }
                w.set_id(Vec3::new(x, y, z), platform_id);
            }
        }
        for y in (sy0 + 1)..sy1 {
            for x in [sx0, sx1] {
                w.set_id(Vec3::new(x, y, z), platform_id);
            }
        }
        z += 2;
    }
}

/// Render one building marker into the writer.
pub fn render_building<W: BuildingWriter>(
    w: &mut W,
    b: &BuildingMarker,
    theme: BuildingTheme,
) {
    if let Some(stage) = b.construction {
        if stage != common::building_plan::BuildStage::Complete {
            render_construction_site(w, b, theme, stage);
            return;
        }
    }
    let layout = building_layout(
        b.kind,
        b.center,
        b.size,
        b.base_z,
        b.door_south,
        b.variant,
        &b.building_id,
        theme,
        b.level,
    );
    match b.kind {
        BuildingKind::Well => render_well(w, b),
        BuildingKind::MarketStall => render_market_stall(w, b, &layout),
        BuildingKind::WallSegment => render_wall_segment(w, b),
        BuildingKind::Gate => render_gate(w, b),
        BuildingKind::CastleKeep => {
            let (x0, _, y0, _) = b.footprint();
            let keep_y1 = y0 + 13;
            let keep_center = Vec2::new(b.center.x, y0 + 7);
            let mut keep_marker = b.clone();
            keep_marker.center = keep_center;
            keep_marker.size = Vec2::new(b.size.x, 14);
            // Render the keep building with the keep shell and doorway at keep_y1.
            let keep_layout = building_layout(
                BuildingKind::TownHall,
                keep_center,
                keep_marker.size,
                b.base_z,
                true,
                b.variant,
                &b.building_id,
                theme,
                b.level,
            );
            let mut shell = layout.shell.clone();
            shell.wall_h = keep_layout.shell.wall_h.max(10);
            shell.wall = layout.shell.wall;
            shell.trim = layout.shell.trim;
            shell.floor = layout.shell.floor;
            shell.roof = layout.shell.roof;
            shell.ridge = layout.shell.ridge;
            shell.door_lib = layout.shell.door_lib;
            shell.frame = layout.shell.frame;
            shell.foundation = layout.shell.foundation;
            shell.chimney = false;
            render_shell(w, &shell, &keep_marker.clone(), Some((b.center.x, keep_y1)));
            // Keep partitions and furniture (north of courtyard).
            for p in &layout.furnishings {
                if p.pos.y < keep_y1 + 1 && !matches!(p.furnishing, Furnishing::Wall(_)) {
                    write_furnishing(w, p, theme, b.level);
                }
            }
            let mut wall_layout = layout.clone();
            wall_layout.furnishings.retain(|p| matches!(p.furnishing, Furnishing::Wall(_)));
            for p in &wall_layout.furnishings {
                if p.pos.y < keep_y1 {
                    write_furnishing(w, p, theme, b.level);
                }
            }
            let _ = (x0, keep_layout);
            render_castle_courtyard(w, b, &layout);
        }
        _ => {
            render_shell(w, &layout.shell, b, None);
            for p in &layout.furnishings {
                write_furnishing(w, p, theme, b.level);
            }
        }
    }
    if let Some(door) = b.door {
        let bz = b.base_z;
        if b.kind.has_door_sprite() {
            // Keep the tiles directly inside and outside the doorway clear so
            // furniture or a partition never blocks the entrance.
            let s = if b.door_south { 1 } else { -1 };
            for z in bz..(bz + 2) {
                w.clear(Vec3::new(door.x, door.y + s, z));
                w.clear(Vec3::new(door.x, door.y - s, z));
            }
        } else {
            // Open structures keep their entry tile clear and on the floor.
            for z in bz..(bz + 2) {
                w.clear(Vec3::new(door.x, door.y, z));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Settlement planning
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettlementKind {
    Village,
    Town,
    City,
    Capital,
}

impl SettlementKind {
    pub fn from_label(id: &str) -> Option<Self> {
        match id {
            "village" => Some(Self::Village),
            "town" => Some(Self::Town),
            "city" => Some(Self::City),
            "capital" => Some(Self::Capital),
            _ => None,
        }
    }
}

fn mix(mut x: u32, tag: u32) -> u32 {
    x ^= tag.wrapping_mul(0x9e37_79b9);
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb_352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

struct Placer {
    center: Vec2<i32>,
    base_z: i32,
    radius: i32,
    street_half: i32,
    place_id: String,
    place_key: String,
    theme: BuildingTheme,
    realm: RealmStyle,
    occupied: Vec<(Vec2<i32>, i32, i32)>,
    markers: Vec<BuildingMarker>,
    next_index: usize,
    settlement: SettlementKind,
}

impl Placer {
    #[allow(clippy::too_many_arguments)]
    fn new(
        center: Vec2<i32>,
        base_z: i32,
        radius: i32,
        street_half: i32,
        place_id: String,
        place_key: String,
        theme: BuildingTheme,
        realm: RealmStyle,
        settlement: SettlementKind,
    ) -> Self {
        Self {
            center,
            base_z,
            radius,
            street_half,
            place_id,
            place_key,
            theme,
            realm,
            settlement,
            occupied: Vec::new(),
            markers: Vec::new(),
            next_index: 0,
        }
    }

    /// Pick a building level for the settlement kind. Villages stay low, towns
    /// mix, cities and capitals get the highest levels.
    fn level_for(&self, kind: BuildingKind, variant: u8, index: usize) -> u8 {
        let civic = matches!(
            kind,
            BuildingKind::TownHall
                | BuildingKind::Chapel
                | BuildingKind::Manor
                | BuildingKind::CastleKeep
                | BuildingKind::Watchtower
        );
        let roll = (mix(self.place_id.len() as u32 ^ (variant as u32) << 8, index as u32) % 5) as u8;
        let level = match self.settlement {
            SettlementKind::Village => {
                if civic || kind == BuildingKind::Storehouse { 2 } else if roll == 4 { 2 } else { 1 }
            }
            SettlementKind::Town => {
                if civic { 3 } else { 1 + roll.min(2) }
            }
            SettlementKind::City => {
                if civic { 4 } else { 2 + roll.min(2) }
            }
            SettlementKind::Capital => {
                if civic { 5 } else { 3 + roll.min(2) }
            }
        };
        level.clamp(1, 5)
    }

    fn reserve(&mut self, offset: Vec2<i32>, hw: i32, hd: i32) {
        self.occupied.push((self.center + offset, hw, hd));
    }

    fn try_place(
        &mut self,
        kind: BuildingKind,
        offset: Vec2<i32>,
        variant: u8,
        ignore_street: bool,
    ) -> bool {
        let idx = self.next_index;
        let level = self.level_for(kind, variant, idx);
        let size = kind.size_for_level(level);
        let c = self.center + offset;
        let hw = size.x / 2;
        let hd = size.y / 2;
        if offset.x.abs() + hw + 2 > self.radius || offset.y.abs() + hd + 2 > self.radius {
            return false;
        }
        if !ignore_street
            && self.street_half > 0
            && ((offset.x - hw <= self.street_half && offset.x + hw >= -self.street_half)
                || (offset.y - hd <= self.street_half && offset.y + hd >= -self.street_half))
        {
            return false;
        }
        if self.occupied.iter().any(|(oc, ohw, ohd)| {
            (c.x - oc.x).abs() <= hw + ohw + 1 && (c.y - oc.y).abs() <= hd + ohd + 1
        }) {
            return false;
        }
        let door_south = offset.y <= 0;
        let marker = make_marker(
            &self.place_id,
            &self.place_key,
            kind,
            c,
            self.base_z,
            door_south,
            variant,
            idx,
            self.theme,
            self.realm,
            &self.place_id,
            level,
        );
        self.occupied.push((c, hw, hd));
        self.markers.push(marker);
        self.next_index += 1;
        true
    }

    fn place_first(
        &mut self,
        kind: BuildingKind,
        candidates: &[Vec2<i32>],
        variant: u8,
        ignore_street: bool,
    ) -> bool {
        for offset in candidates {
            if self.try_place(kind, *offset, variant, ignore_street) {
                return true;
            }
        }
        false
    }

    fn add_wall_marker(&mut self, kind: BuildingKind, offset: Vec2<i32>, door_south: bool) {
        let idx = self.next_index;
        let level = match self.settlement {
            SettlementKind::Capital => 5,
            SettlementKind::City => 4,
            SettlementKind::Town => 3,
            SettlementKind::Village => 2,
        };
        let size = kind.size_for_level(level);
        let marker = make_marker(
            &self.place_id,
            &self.place_key,
            kind,
            self.center + offset,
            self.base_z,
            door_south,
            0,
            idx,
            self.theme,
            self.realm,
            &self.place_id,
            level,
        );
        self.markers.push(marker);
        self.next_index += 1;
    }
}

fn self_gate_level(kind: SettlementKind) -> u8 {
    match kind {
        SettlementKind::Capital => 5,
        SettlementKind::City => 4,
        SettlementKind::Town => 3,
        SettlementKind::Village => 2,
    }
}

fn grid_offsets(xs: &[i32], ys: &[i32], seed: u32) -> Vec<Vec2<i32>> {
    let mut out = Vec::new();
    for &x in xs {
        for &y in ys {
            out.push(Vec2::new(x, y));
        }
    }
    out.sort_by_key(|o| mix(seed, (o.x as u32).wrapping_mul(73_856_093) ^ (o.y as u32).wrapping_mul(19_349_663)));
    out
}

fn fill_homes(p: &mut Placer, candidates: &[Vec2<i32>], target: usize, seed: u32) {
    let current_homes = p.markers.iter().filter(|m| m.kind.is_home()).count();
    let mut need = target.saturating_sub(current_homes);
    let mut n = 0usize;
    for offset in candidates {
        if need == 0 {
            break;
        }
        let variant = (mix(seed, (offset.x as u32).wrapping_mul(97) ^ (offset.y as u32).wrapping_mul(193)) & 0xff) as u8;
        let kind = if n % 2 == 0 {
            BuildingKind::Cottage
        } else {
            BuildingKind::Townhouse
        };
        if p.try_place(kind, *offset, variant, false) {
            need -= 1;
            n += 1;
        }
    }
}

/// Plan every building in a settlement. Deterministic from the place values;
/// the same plan drives both block rendering and living-world markers.
#[allow(clippy::too_many_arguments)]
pub fn plan_settlement(
    kind: SettlementKind,
    center: Vec2<i32>,
    radius: i32,
    base_z: i32,
    layout: u8,
    seed: u32,
    place_name: &str,
    place_key: &str,
    theme: BuildingTheme,
    realm: RealmStyle,
) -> Vec<BuildingMarker> {
    let place_id = place_key.to_string();
    match kind {
        SettlementKind::Village => {
            let mut p = Placer::new(center, base_z, radius, 1, place_id, place_key.to_string(), theme, realm, SettlementKind::Village);
            // Well and two market stalls around the cross roads.
            p.try_place(BuildingKind::Well, Vec2::new(0, 0), 0, true);
            p.try_place(BuildingKind::MarketStall, Vec2::new(-9, -5), 0, true);
            p.try_place(BuildingKind::MarketStall, Vec2::new(9, 5), 1, true);
            // Reserve the farm plot area so no building lands on it.
            p.reserve(Vec2::new(-20, 20), 4, 3);
            let slots = [
                Vec2::new(-20, -12),
                Vec2::new(-10, -12),
                Vec2::new(10, -12),
                Vec2::new(20, -12),
                Vec2::new(-20, 12),
                Vec2::new(-10, 12),
                Vec2::new(10, 12),
                Vec2::new(20, 12),
            ];
            p.place_first(BuildingKind::Storehouse, &slots, 1, false);
            p.place_first(BuildingKind::Shop, &slots, 2, false);
            p.place_first(BuildingKind::Cottage, &slots, 0, false);
            p.place_first(BuildingKind::Cottage, &slots, 1, false);
            p.place_first(BuildingKind::Townhouse, &slots, 0, false);
            let mut rest: Vec<Vec2<i32>> = slots
                .iter()
                .copied()
                .filter(|o| !p.occupied.iter().any(|(oc, hw, hd)| {
                    let c = center + *o;
                    (c.x - oc.x).abs() <= hw + 3 && (c.y - oc.y).abs() <= hd + 3
                }))
                .collect();
            rest.sort_by_key(|o| mix(seed, (o.x as u32).wrapping_mul(31) ^ (o.y as u32).wrapping_mul(57)));
            fill_homes(&mut p, &rest, 5 + (mix(seed, 7 + layout as u32) % 2) as usize, seed);
            let _ = place_name;
            p.markers
        }
        SettlementKind::Town => {
            let mut p = Placer::new(center, base_z, radius, 2, place_id, place_key.to_string(), theme, realm, SettlementKind::Town);
            p.try_place(BuildingKind::Well, Vec2::new(0, 0), 0, true);
            for (o, v) in [
                (Vec2::new(-6, -6), 0),
                (Vec2::new(6, -6), 1),
                (Vec2::new(-6, 6), 2),
                (Vec2::new(6, 6), 3),
            ] {
                p.try_place(BuildingKind::MarketStall, o, v, true);
            }
            p.reserve(Vec2::new(0, 0), 10, 10);
            let grid = grid_offsets(
                &[-42, -29, -16, 16, 29, 42],
                &[-42, -29, -16, 16, 29, 42],
                seed,
            );
            let first = |kind: BuildingKind, p: &mut Placer, preferred: &[Vec2<i32>], grid: &[Vec2<i32>]| {
                if !p.place_first(kind, preferred, 0, false) {
                    p.place_first(kind, grid, 0, false);
                }
            };
            first(BuildingKind::TownHall, &mut p, &[Vec2::new(-29, -42), Vec2::new(29, 42), Vec2::new(-42, -29), Vec2::new(42, 29)], &grid);
            first(BuildingKind::Chapel, &mut p, &[Vec2::new(29, -42), Vec2::new(-29, 42), Vec2::new(42, -29), Vec2::new(-42, 29)], &grid);
            first(BuildingKind::Mill, &mut p, &[Vec2::new(-42, -16), Vec2::new(16, -42), Vec2::new(42, 16), Vec2::new(-16, 42)], &grid);
            first(BuildingKind::Smithy, &mut p, &[Vec2::new(16, -29), Vec2::new(-16, 29), Vec2::new(29, 16), Vec2::new(-29, -16)], &grid);
            first(BuildingKind::Tavern, &mut p, &[Vec2::new(42, 29), Vec2::new(-42, -29), Vec2::new(29, -42), Vec2::new(-29, 42)], &grid);
            first(BuildingKind::Bakery, &mut p, &[Vec2::new(-16, 16), Vec2::new(16, -16), Vec2::new(29, 29), Vec2::new(-29, -29)], &grid);
            first(BuildingKind::Storehouse, &mut p, &[Vec2::new(29, 29), Vec2::new(-29, -29), Vec2::new(42, -42), Vec2::new(-42, 42)], &grid);
            first(BuildingKind::Watchtower, &mut p, &[Vec2::new(16, 42), Vec2::new(-42, 16), Vec2::new(42, -16)], &grid);
            p.place_first(BuildingKind::Shop, &[Vec2::new(-16, -29), Vec2::new(16, 16), Vec2::new(29, -16), Vec2::new(-29, 29)], 1, false);
            p.place_first(BuildingKind::Shop, &[Vec2::new(16, -16), Vec2::new(-29, 29), Vec2::new(29, 29), Vec2::new(-16, 16)], 2, false);
            // Guarantee a townhouse even if the preferred slots were taken.
            p.place_first(BuildingKind::Townhouse, &grid, 0, false);
            fill_homes(&mut p, &grid, 8, seed);
            p.markers
        }
        SettlementKind::City | SettlementKind::Capital => {
            let capital = kind == SettlementKind::Capital;
            let mut p = Placer::new(center, base_z, radius, 2, place_id, place_key.to_string(), theme, realm, kind);
            let wall_half = if capital { 96 } else { 88 };
            let market_half = if capital { 20 } else { 15 };
            p.try_place(BuildingKind::Well, Vec2::new(0, 0), 0, true);
            let stalls: &[Vec2<i32>] = if capital {
                &[
                    Vec2::new(-12, -12),
                    Vec2::new(12, -12),
                    Vec2::new(-12, 12),
                    Vec2::new(12, 12),
                    Vec2::new(0, -14),
                    Vec2::new(0, 14),
                    Vec2::new(-14, 0),
                    Vec2::new(14, 0),
                ]
            } else {
                &[
                    Vec2::new(-8, -8),
                    Vec2::new(8, -8),
                    Vec2::new(-8, 8),
                    Vec2::new(8, 8),
                    Vec2::new(0, -10),
                    Vec2::new(0, 10),
                ]
            };
            for (i, o) in stalls.iter().enumerate() {
                p.try_place(BuildingKind::MarketStall, *o, i as u8, true);
            }
            p.reserve(Vec2::new(0, 0), market_half, market_half);
            let xs = [-72, -59, -46, -33, -20, 20, 33, 46, 59, 72];
            let ys = [-72, -59, -46, -33, -20, 20, 33, 46, 59, 72];
            let grid = grid_offsets(&xs, &ys, seed);
            let first = |kind: BuildingKind, p: &mut Placer, preferred: &[Vec2<i32>], grid: &[Vec2<i32>]| {
                if !p.place_first(kind, preferred, 0, false) {
                    p.place_first(kind, grid, 0, false);
                }
            };
            if capital {
                first(BuildingKind::CastleKeep, &mut p, &[Vec2::new(-48, -50), Vec2::new(-48, 40)], &grid);
                first(BuildingKind::Manor, &mut p, &[Vec2::new(-48, 50), Vec2::new(40, 40), Vec2::new(-48, -46)], &grid);
            } else {
                first(BuildingKind::Manor, &mut p, &[Vec2::new(-48, -50), Vec2::new(50, -48), Vec2::new(-48, 48)], &grid);
            }
            first(BuildingKind::TownHall, &mut p, &[Vec2::new(59, -59), Vec2::new(-59, 59), Vec2::new(59, 59), Vec2::new(-59, -59)], &grid);
            first(BuildingKind::Chapel, &mut p, &[Vec2::new(59, 59), Vec2::new(-59, -59), Vec2::new(59, -20), Vec2::new(-59, 20)], &grid);
            first(BuildingKind::Mill, &mut p, &[Vec2::new(-59, -20), Vec2::new(59, 20), Vec2::new(-20, 59), Vec2::new(20, -59)], &grid);
            first(BuildingKind::Smithy, &mut p, &[Vec2::new(-59, 59), Vec2::new(59, -20), Vec2::new(-20, -59), Vec2::new(20, 59)], &grid);
            first(BuildingKind::Tavern, &mut p, &[Vec2::new(46, 46), Vec2::new(-46, -20), Vec2::new(46, -20), Vec2::new(-46, 46), Vec2::new(20, -46)], &grid);
            first(BuildingKind::Bakery, &mut p, &[Vec2::new(-20, 46), Vec2::new(20, -46), Vec2::new(46, -20), Vec2::new(-46, 20)], &grid);
            first(BuildingKind::Storehouse, &mut p, &[Vec2::new(20, 59), Vec2::new(-59, 20), Vec2::new(59, -20), Vec2::new(-20, -59)], &grid);
            first(BuildingKind::Watchtower, &mut p, &[Vec2::new(72, -72), Vec2::new(-72, 72)], &grid);
            first(BuildingKind::Watchtower, &mut p, &[Vec2::new(-72, 72), Vec2::new(72, 72), Vec2::new(-72, -72)], &grid);
            for i in 0..3 {
                let pref = [
                    Vec2::new(-20, -33),
                    Vec2::new(20, 33),
                    Vec2::new(-33, 20),
                    Vec2::new(33, -20),
                    Vec2::new(-33, -46),
                    Vec2::new(33, 46),
                    Vec2::new(-46, -20),
                    Vec2::new(46, -20),
                ];
                let rotated: Vec<Vec2<i32>> = pref.iter().cycle().skip(i).take(pref.len()).copied().collect();
                p.place_first(BuildingKind::Shop, &rotated, i as u8, false);
            }
            fill_homes(&mut p, &grid, if capital { 12 } else { 14 }, seed);
            // City wall and gate markers for the living-world hooks.
            let gx = wall_half;
            for side in [-1, 1] {
                p.add_wall_marker(BuildingKind::WallSegment, Vec2::new(0, side * (gx - 1)), false);
                p.add_wall_marker(BuildingKind::WallSegment, Vec2::new(side * (gx - 1), 0), false);
            }
            // South wall with its gate opening.
            let gate_center = Vec2::new(0, gx);
            let gate_idx = p.next_index;
            let mut gate = make_marker(
                &p.place_id,
                &p.place_key,
                BuildingKind::Gate,
                center + gate_center,
                base_z,
                true,
                0,
                gate_idx,
                theme,
                realm,
                &p.place_id,
                self_gate_level(kind),
            );
            gate.door = Some(Vec3::new(center.x, center.y + gx, base_z));
            p.markers.push(gate);
            p.next_index += 1;
            p.markers
        }
    }
}
