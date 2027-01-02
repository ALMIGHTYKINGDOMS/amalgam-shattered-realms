//! Shared kingdom, land claim, permission, growth, and army rules.
//!
//! The server owns the authoritative state. This module contains the
//! data-driven configuration, serializable records, and pure rules that both
//! the server and the client can use.

use std::{
    collections::BTreeMap,
    sync::OnceLock,
};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vek::{Rgb, Vec2, Vec3};

use crate::{
    assets::{AssetExt, AssetHandle, Ron},
    bosses::{BOSSES, REALMS, realm_by_id},
    comp::{
        ability::CharacterAbility,
        melee::{MeleeConstructor, MeleeConstructorKind},
    },
    realm_portals::realm_has_content,
    terrain::{Block, BlockKind},
};

/// Asset id for the kingdom configuration.
pub const KINGDOM_CONFIG_PATH: &str = "common.kingdom.config";

/// Maximum number of log lines kept in a kingdom record.
pub const KINGDOM_LOG_LIMIT: usize = 64;

/// Baseline weapon hit damage used to convert a unit's `attack` stat into the
/// live combat damage modifier applied to spawned unit NPCs.
pub const UNIT_BASE_HIT_DAMAGE: f32 = 10.0;

/// Convert a unit's configured attack stat into the live attack damage
/// modifier so a baseline weapon hit deals exactly the panel's attack value.
pub fn unit_damage_modifier(attack: u32) -> f32 { attack as f32 / UNIT_BASE_HIT_DAMAGE }

/// Convert a unit's configured attack stat into a live attack damage modifier
/// against the base damage of its actual equipped primary ability. Falls back
/// to [`UNIT_BASE_HIT_DAMAGE`] if the base hit damage is unusable.
pub fn unit_damage_modifier_for_hit(attack: u32, base_hit_damage: f32) -> f32 {
    let base = if base_hit_damage.is_finite() && base_hit_damage > 0.0 {
        base_hit_damage
    } else {
        UNIT_BASE_HIT_DAMAGE
    };
    attack as f32 / base
}

fn melee_constructor_damage(melee: &MeleeConstructor) -> f32 {
    match &melee.kind {
        MeleeConstructorKind::Slash { damage, .. }
        | MeleeConstructorKind::Stab { damage, .. }
        | MeleeConstructorKind::Sear { damage, .. }
        | MeleeConstructorKind::Bash { damage, .. }
        | MeleeConstructorKind::Hook { damage, .. }
        | MeleeConstructorKind::NecroticVortex { damage, .. }
        | MeleeConstructorKind::SonicWave { damage, .. } => *damage,
    }
}

/// Base first-hit damage of a primary ability. Used to normalize a kingdom
/// unit's live attack so its actual equipped weapon hit matches the attack stat
/// shown in the kingdom panel.
pub fn primary_ability_hit_damage(ability: &CharacterAbility) -> Option<f32> {
    let damage = match ability {
        CharacterAbility::BasicMelee {
            melee_constructor, ..
        }
        | CharacterAbility::DashMelee {
            melee_constructor, ..
        }
        | CharacterAbility::LeapMelee {
            melee_constructor, ..
        }
        | CharacterAbility::ChargedMelee {
            melee_constructor, ..
        }
        | CharacterAbility::FinisherMelee {
            melee_constructor, ..
        }
        | CharacterAbility::DiveMelee {
            melee_constructor, ..
        }
        | CharacterAbility::RiposteMelee {
            melee_constructor, ..
        }
        | CharacterAbility::RapidMelee {
            melee_constructor, ..
        } => melee_constructor_damage(melee_constructor),
        CharacterAbility::ComboMelee2 { strikes, .. } => {
            melee_constructor_damage(&strikes.first()?.melee_constructor)
        },
        CharacterAbility::BasicRanged { projectile, .. }
        | CharacterAbility::RapidRanged { projectile, .. }
        | CharacterAbility::ChargedRanged { projectile, .. }
        | CharacterAbility::Throw { projectile, .. } => projectile.attack.as_ref()?.damage,
        CharacterAbility::BasicBeam { damage, .. } => *damage,
        _ => return None,
    };
    (damage.is_finite() && damage > 0.0).then_some(damage)
}

/// Convert a unit's configured defense stat into live armor damage reduction.
/// Uses the same protection curve as ordinary armor: `def / (60 + def)`.
pub fn unit_armor_reduction(defense: u32) -> f32 { defense as f32 / (60.0 + defense as f32) }

/// Role of a player inside a kingdom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KingdomRole {
    Owner,
    Officer,
    Member,
}

impl KingdomRole {
    fn officer() -> Self { Self::Officer }

    fn member() -> Self { Self::Member }
}

/// A non-owner member of a kingdom.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KingdomMember {
    pub uuid: Uuid,
    pub alias: String,
    pub role: KingdomRole,
}

/// A square land claim around a kingdom banner.
///
/// The claim covers the x/y square from `center - half_extent` through
/// `center + half_extent`, inclusive. Height is not limited.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LandClaim {
    pub center: Vec3<i32>,
    pub half_extent: i32,
}

impl LandClaim {
    pub fn new(center: Vec3<i32>, half_extent: i32) -> Self {
        Self {
            center,
            half_extent: half_extent.max(0),
        }
    }

    pub fn min_xy(&self) -> Vec2<i32> {
        self.center.xy() - Vec2::broadcast(self.half_extent)
    }

    pub fn max_xy(&self) -> Vec2<i32> {
        self.center.xy() + Vec2::broadcast(self.half_extent)
    }

    /// Side length in blocks (inclusive square).
    pub fn side_length(&self) -> i32 { self.half_extent.saturating_mul(2).saturating_add(1) }

    pub fn contains(&self, pos: Vec3<i32>) -> bool {
        let p = pos.xy();
        let min = self.min_xy();
        let max = self.max_xy();
        p.x >= min.x && p.x <= max.x && p.y >= min.y && p.y <= max.y
    }

    /// Edge-to-edge gap between the claim boundaries, measured along the
    /// larger axis difference. Returns 0 for touching or overlapping claims.
    pub fn gap_between(&self, other: &Self) -> i32 {
        let delta = self.center.xy() - other.center.xy();
        let center_distance = delta.x.abs().max(delta.y.abs());
        (center_distance - self.half_extent - other.half_extent).max(0)
    }
}

/// Data-driven farm output for one worker on one worked farm plot per day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FarmYieldConfig {
    pub treasury_coins_per_worker: u64,
    pub storehouse_item: String,
    pub storehouse_amount_per_worker: u32,
}

/// The three recruitable army unit types.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitKind {
    Militia,
    Archer,
    Knight,
}

impl UnitKind {
    pub const ALL: [UnitKind; 3] = [UnitKind::Militia, UnitKind::Archer, UnitKind::Knight];

    pub fn id(self) -> &'static str {
        match self {
            UnitKind::Militia => "militia",
            UnitKind::Archer => "archer",
            UnitKind::Knight => "knight",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "militia" => Some(UnitKind::Militia),
            "archer" => Some(UnitKind::Archer),
            "knight" => Some(UnitKind::Knight),
            _ => None,
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            UnitKind::Militia => "kingdom-unit-militia",
            UnitKind::Archer => "kingdom-unit-archer",
            UnitKind::Knight => "kingdom-unit-knight",
        }
    }
}

/// The five core buildings that upgrade from level 1 to the maximum level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildingKind {
    Farm,
    Mine,
    Storehouse,
    Barracks,
    TownHall,
}

impl BuildingKind {
    pub const ALL: [BuildingKind; 5] = [
        BuildingKind::Farm,
        BuildingKind::Mine,
        BuildingKind::Storehouse,
        BuildingKind::Barracks,
        BuildingKind::TownHall,
    ];

    pub fn id(self) -> &'static str {
        match self {
            BuildingKind::Farm => "farm",
            BuildingKind::Mine => "mine",
            BuildingKind::Storehouse => "storehouse",
            BuildingKind::Barracks => "barracks",
            BuildingKind::TownHall => "town_hall",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "farm" => Some(BuildingKind::Farm),
            "mine" => Some(BuildingKind::Mine),
            "storehouse" => Some(BuildingKind::Storehouse),
            "barracks" => Some(BuildingKind::Barracks),
            "town_hall" => Some(BuildingKind::TownHall),
            _ => None,
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            BuildingKind::Farm => "hud-kingdom-building-farm",
            BuildingKind::Mine => "hud-kingdom-building-mine",
            BuildingKind::Storehouse => "hud-kingdom-building-storehouse",
            BuildingKind::Barracks => "hud-kingdom-building-barracks",
            BuildingKind::TownHall => "hud-kingdom-building-town_hall",
        }
    }
}

/// Placeable claim buildings that are not part of the five upgrade lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StructureKind {
    Mine,
    Sawmill,
    Quarry,
    Tavern,
    WallSegment,
    Gate,
}

impl StructureKind {
    pub fn id(self) -> &'static str {
        match self {
            StructureKind::Mine => "mine",
            StructureKind::Sawmill => "sawmill",
            StructureKind::Quarry => "quarry",
            StructureKind::Tavern => "tavern",
            StructureKind::WallSegment => "wall_segment",
            StructureKind::Gate => "gate",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            StructureKind::Mine => "common-items-blocks-mine",
            StructureKind::Sawmill => "common-items-blocks-sawmill",
            StructureKind::Quarry => "common-items-blocks-quarry",
            StructureKind::Tavern => "common-items-blocks-tavern",
            StructureKind::WallSegment => "common-items-blocks-wall_segment",
            StructureKind::Gate => "common-items-blocks-gate",
        }
    }
}

/// Town buildings that are placed as plans and built by villagers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TownBuildingKind {
    FishingDock,
    GrainFarm,
    Orchard,
    Windmill,
    Well,
    Smithy,
    Bakery,
    Tailor,
    Alchemist,
    MagicShop,
    Enchanter,
    GeneralStore,
    MarketSquare,
    Warehouse,
    Inn,
    School,
    Library,
    DramaStage,
    FestivalGrounds,
    HealersClinic,
    Bathhouse,
    Shipyard,
}

impl TownBuildingKind {
    pub const ALL: [TownBuildingKind; 22] = [
        TownBuildingKind::FishingDock,
        TownBuildingKind::GrainFarm,
        TownBuildingKind::Orchard,
        TownBuildingKind::Windmill,
        TownBuildingKind::Well,
        TownBuildingKind::Smithy,
        TownBuildingKind::Bakery,
        TownBuildingKind::Tailor,
        TownBuildingKind::Alchemist,
        TownBuildingKind::MagicShop,
        TownBuildingKind::Enchanter,
        TownBuildingKind::GeneralStore,
        TownBuildingKind::MarketSquare,
        TownBuildingKind::Warehouse,
        TownBuildingKind::Inn,
        TownBuildingKind::School,
        TownBuildingKind::Library,
        TownBuildingKind::DramaStage,
        TownBuildingKind::FestivalGrounds,
        TownBuildingKind::HealersClinic,
        TownBuildingKind::Bathhouse,
        TownBuildingKind::Shipyard,
    ];

    pub fn id(self) -> &'static str {
        match self {
            TownBuildingKind::FishingDock => "fishing_dock",
            TownBuildingKind::GrainFarm => "grain_farm",
            TownBuildingKind::Orchard => "orchard",
            TownBuildingKind::Windmill => "windmill",
            TownBuildingKind::Well => "well",
            TownBuildingKind::Smithy => "smithy",
            TownBuildingKind::Bakery => "bakery",
            TownBuildingKind::Tailor => "tailor",
            TownBuildingKind::Alchemist => "alchemist",
            TownBuildingKind::MagicShop => "magic_shop",
            TownBuildingKind::Enchanter => "enchanter",
            TownBuildingKind::GeneralStore => "general_store",
            TownBuildingKind::MarketSquare => "market_square",
            TownBuildingKind::Warehouse => "warehouse",
            TownBuildingKind::Inn => "inn",
            TownBuildingKind::School => "school",
            TownBuildingKind::Library => "library",
            TownBuildingKind::DramaStage => "drama_stage",
            TownBuildingKind::FestivalGrounds => "festival_grounds",
            TownBuildingKind::HealersClinic => "healers_clinic",
            TownBuildingKind::Bathhouse => "bathhouse",
            TownBuildingKind::Shipyard => "shipyard",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            TownBuildingKind::FishingDock => "common-items-blocks-fishing_dock",
            TownBuildingKind::GrainFarm => "common-items-blocks-grain_farm",
            TownBuildingKind::Orchard => "common-items-blocks-orchard",
            TownBuildingKind::Windmill => "common-items-blocks-windmill",
            TownBuildingKind::Well => "common-items-blocks-well",
            TownBuildingKind::Smithy => "common-items-blocks-smithy",
            TownBuildingKind::Bakery => "common-items-blocks-bakery",
            TownBuildingKind::Tailor => "common-items-blocks-tailor",
            TownBuildingKind::Alchemist => "common-items-blocks-alchemist",
            TownBuildingKind::MagicShop => "common-items-blocks-magic_shop",
            TownBuildingKind::Enchanter => "common-items-blocks-enchanter",
            TownBuildingKind::GeneralStore => "common-items-blocks-general_store",
            TownBuildingKind::MarketSquare => "common-items-blocks-market_square",
            TownBuildingKind::Warehouse => "common-items-blocks-warehouse",
            TownBuildingKind::Inn => "common-items-blocks-inn",
            TownBuildingKind::School => "common-items-blocks-school",
            TownBuildingKind::Library => "common-items-blocks-library",
            TownBuildingKind::DramaStage => "common-items-blocks-drama_stage",
            TownBuildingKind::FestivalGrounds => "common-items-blocks-festival_grounds",
            TownBuildingKind::HealersClinic => "common-items-blocks-healers_clinic",
            TownBuildingKind::Bathhouse => "common-items-blocks-bathhouse",
            TownBuildingKind::Shipyard => "common-items-blocks-shipyard",
        }
    }

    pub fn item_id(self) -> &'static str {
        match self {
            TownBuildingKind::FishingDock => "common.items.blocks.fishing_dock",
            TownBuildingKind::GrainFarm => "common.items.blocks.grain_farm",
            TownBuildingKind::Orchard => "common.items.blocks.orchard",
            TownBuildingKind::Windmill => "common.items.blocks.windmill",
            TownBuildingKind::Well => "common.items.blocks.well",
            TownBuildingKind::Smithy => "common.items.blocks.smithy",
            TownBuildingKind::Bakery => "common.items.blocks.bakery",
            TownBuildingKind::Tailor => "common.items.blocks.tailor",
            TownBuildingKind::Alchemist => "common.items.blocks.alchemist",
            TownBuildingKind::MagicShop => "common.items.blocks.magic_shop",
            TownBuildingKind::Enchanter => "common.items.blocks.enchanter",
            TownBuildingKind::GeneralStore => "common.items.blocks.general_store",
            TownBuildingKind::MarketSquare => "common.items.blocks.market_square",
            TownBuildingKind::Warehouse => "common.items.blocks.warehouse",
            TownBuildingKind::Inn => "common.items.blocks.inn",
            TownBuildingKind::School => "common.items.blocks.school",
            TownBuildingKind::Library => "common.items.blocks.library",
            TownBuildingKind::DramaStage => "common.items.blocks.drama_stage",
            TownBuildingKind::FestivalGrounds => "common.items.blocks.festival_grounds",
            TownBuildingKind::HealersClinic => "common.items.blocks.healers_clinic",
            TownBuildingKind::Bathhouse => "common.items.blocks.bathhouse",
            TownBuildingKind::Shipyard => "common.items.blocks.shipyard",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id.trim().to_ascii_lowercase())
    }

    pub fn from_item(item: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.item_id() == item)
    }

    pub fn block(self) -> Block {
        let color = match self {
            TownBuildingKind::FishingDock => (90, 120, 140),
            TownBuildingKind::GrainFarm => (170, 150, 70),
            TownBuildingKind::Orchard => (90, 140, 70),
            TownBuildingKind::Windmill => (190, 180, 150),
            TownBuildingKind::Well => (110, 130, 150),
            TownBuildingKind::Smithy => (130, 80, 60),
            TownBuildingKind::Bakery => (200, 150, 90),
            TownBuildingKind::Tailor => (140, 90, 150),
            TownBuildingKind::Alchemist => (100, 160, 130),
            TownBuildingKind::MagicShop => (90, 70, 160),
            TownBuildingKind::Enchanter => (150, 90, 200),
            TownBuildingKind::GeneralStore => (170, 120, 80),
            TownBuildingKind::MarketSquare => (180, 140, 100),
            TownBuildingKind::Warehouse => (130, 100, 70),
            TownBuildingKind::Inn => (160, 110, 80),
            TownBuildingKind::School => (210, 180, 120),
            TownBuildingKind::Library => (160, 130, 100),
            TownBuildingKind::DramaStage => (180, 70, 80),
            TownBuildingKind::FestivalGrounds => (200, 110, 150),
            TownBuildingKind::HealersClinic => (210, 220, 220),
            TownBuildingKind::Bathhouse => (120, 170, 190),
            TownBuildingKind::Shipyard => (90, 110, 100),
        };
        let block_kind = match self {
            TownBuildingKind::GrainFarm
            | TownBuildingKind::Orchard
            | TownBuildingKind::MarketSquare
            | TownBuildingKind::FestivalGrounds => BlockKind::Earth,
            TownBuildingKind::Well
            | TownBuildingKind::Smithy
            | TownBuildingKind::Alchemist
            | TownBuildingKind::MagicShop
            | TownBuildingKind::Enchanter
            | TownBuildingKind::HealersClinic
            | TownBuildingKind::Bathhouse => BlockKind::Rock,
            _ => BlockKind::Wood,
        };
        Block::new(block_kind, Rgb::new(color.0, color.1, color.2))
    }

    pub fn from_block(block: Block) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| (1..=3).any(|level| kind.block_for_level(level) == block))
    }

    /// Real scaffold block placed on the building spot while its job runs.
    pub fn scaffold_block() -> Block {
        Block::new(BlockKind::Wood, Rgb::new(225, 205, 165))
    }

    /// Finished building block, with a visible color shift for levels 1 to 3.
    pub fn block_for_level(self, level: u32) -> Block {
        let base = self.block();
        let color = base.get_color().unwrap_or(Rgb::new(0, 0, 0));
        let shift = u16::from(level.saturating_sub(1).min(2) as u8) * 28;
        Block::new(
            base.kind(),
            Rgb::new(
                (u16::from(color.r) + shift).min(255) as u8,
                (u16::from(color.g) + shift / 2).min(255) as u8,
                (u16::from(color.b) + shift).min(255) as u8,
            ),
        )
    }

    pub fn is_shop(self) -> bool {
        matches!(
            self,
            TownBuildingKind::Bakery
                | TownBuildingKind::Tailor
                | TownBuildingKind::Alchemist
                | TownBuildingKind::MagicShop
                | TownBuildingKind::GeneralStore
                | TownBuildingKind::MarketSquare
                | TownBuildingKind::Inn
        )
    }

    pub fn is_school(self) -> bool { matches!(self, TownBuildingKind::School) }

    pub fn base_price(self) -> u64 {
        match self {
            TownBuildingKind::Bakery => 6,
            TownBuildingKind::Tailor => 12,
            TownBuildingKind::Alchemist => 15,
            TownBuildingKind::MagicShop => 30,
            TownBuildingKind::GeneralStore => 8,
            TownBuildingKind::MarketSquare => 5,
            TownBuildingKind::Inn => 7,
            _ => 0,
        }
    }

    pub fn stock_item(self) -> &'static str {
        match self {
            TownBuildingKind::Bakery | TownBuildingKind::Inn => "common.items.food.cheese",
            TownBuildingKind::Tailor | TownBuildingKind::MarketSquare => "common.items.food.carrot",
            TownBuildingKind::Alchemist => "common.items.consumable.potion_minor",
            TownBuildingKind::MagicShop | TownBuildingKind::GeneralStore => "common.items.food.apple",
            _ => "common.items.log.wood",
        }
    }
}

/// The kind of work a build job does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildJobKind {
    NewBuilding(TownBuildingKind),
    UpgradeBuilding(TownBuildingKind),
    ExpandClaim,
}

/// One active build job. Villagers walk to `pos` and add work over game days.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildJob {
    pub id: Uuid,
    pub kind: BuildJobKind,
    pub pos: Vec3<i32>,
    #[serde(default)]
    pub target_level: u32,
    #[serde(default)]
    pub target_half_extent: i32,
    pub required_work: u64,
    #[serde(default)]
    pub work_done: u64,
    pub paid_coins: u64,
    pub paid_goods: u64,
    pub started_day: u64,
    #[serde(default)]
    pub scaffold: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildCancelReport {
    pub refund_coins: u64,
    pub refund_goods: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DramaReport {
    pub event: String,
    pub boost: u32,
    pub until_day: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FestivalReport {
    pub boost: u32,
    pub until_day: u64,
    pub settlers: u32,
    pub cost_coins: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnchantReport {
    pub item: String,
    pub ability: String,
    pub cost_coins: u64,
}

impl BuildJob {
    pub fn progress_percent(&self) -> u32 {
        if self.required_work == 0 {
            return 100;
        }
        ((self.work_done.saturating_mul(100) / self.required_work).min(100)) as u32
    }

    pub fn label_key(&self) -> &'static str {
        match self.kind {
            BuildJobKind::NewBuilding(_) => "hud-kingdom-job-build",
            BuildJobKind::UpgradeBuilding(_) => "hud-kingdom-job-upgrade",
            BuildJobKind::ExpandClaim => "hud-kingdom-job-expand",
        }
    }
}

/// One completed town building with its level, shop stock, and price.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TownBuilding {
    pub kind: TownBuildingKind,
    pub pos: Vec3<i32>,
    #[serde(default = "default_building_level")]
    pub level: u32,
    #[serde(default)]
    pub price: u64,
    #[serde(default)]
    pub stock: BTreeMap<String, u64>,
    #[serde(default)]
    pub staffed: bool,
    #[serde(default)]
    pub last_magic_week: u64,
    #[serde(default)]
    pub completed_day: u64,
}

/// A town need shown in the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TownNeedKind {
    FoodLow,
    HappinessLow,
    NoDefence,
    CrimeHigh,
}

impl TownNeedKind {
    pub fn key(self) -> &'static str {
        match self {
            TownNeedKind::FoodLow => "hud-kingdom-need-food",
            TownNeedKind::HappinessLow => "hud-kingdom-need-happiness",
            TownNeedKind::NoDefence => "hud-kingdom-need-defence",
            TownNeedKind::CrimeHigh => "hud-kingdom-need-crime",
        }
    }
}

/// A school job that a villager can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum VillagerRole {
    Scholar,
    Healer,
    Mage,
    Officer,
}

impl VillagerRole {
    pub const ALL: [VillagerRole; 4] = [
        VillagerRole::Scholar,
        VillagerRole::Healer,
        VillagerRole::Mage,
        VillagerRole::Officer,
    ];

    pub fn id(self) -> &'static str {
        match self {
            VillagerRole::Scholar => "scholar",
            VillagerRole::Healer => "healer",
            VillagerRole::Mage => "mage",
            VillagerRole::Officer => "officer",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            VillagerRole::Scholar => "hud-kingdom-job-scholar",
            VillagerRole::Healer => "hud-kingdom-job-healer",
            VillagerRole::Mage => "hud-kingdom-job-mage",
            VillagerRole::Officer => "hud-kingdom-job-officer",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.id() == id.trim().to_ascii_lowercase())
    }

    /// Entity config that gives this role the right visible look.
    pub fn entity_config(self, config: &KingdomConfig) -> &str {
        match self {
            VillagerRole::Scholar => &config.scholar_entity_config,
            VillagerRole::Healer => &config.healer_entity_config,
            VillagerRole::Mage => &config.mage_entity_config,
            VillagerRole::Officer => &config.officer_entity_config,
        }
    }
}

/// Enchantment abilities rolled by the enchanter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnchantAbility {
    FireWard,
    SwiftStep,
    ManaSurge,
}

impl EnchantAbility {
    pub const ALL: [EnchantAbility; 3] = [
        EnchantAbility::FireWard,
        EnchantAbility::SwiftStep,
        EnchantAbility::ManaSurge,
    ];

    pub fn name(self) -> &'static str {
        match self {
            EnchantAbility::FireWard => "Fire Ward",
            EnchantAbility::SwiftStep => "Swift Step",
            EnchantAbility::ManaSurge => "Mana Surge",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|ability| ability.name() == name.trim())
    }

    /// Combat effect: damage the hit is reduced by, in percent.
    pub fn damage_reduction_percent(self) -> u32 {
        match self {
            EnchantAbility::FireWard => 20,
            EnchantAbility::SwiftStep => 0,
            EnchantAbility::ManaSurge => 0,
        }
    }

    /// Combat effect: energy gained on a hit.
    pub fn energy_on_hit(self) -> f32 {
        match self {
            EnchantAbility::FireWard => 0.0,
            EnchantAbility::SwiftStep => 8.0,
            EnchantAbility::ManaSurge => 14.0,
        }
    }

    /// Combat effect: health restored on a hit.
    pub fn healing_on_hit(self) -> f32 {
        match self {
            EnchantAbility::FireWard => 2.0,
            EnchantAbility::SwiftStep => 0.0,
            EnchantAbility::ManaSurge => 0.0,
        }
    }
}

/// A held kingdom office with a concrete unlock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum KingdomOffice {
    Steward,
    Captain,
    Scholar,
}

impl KingdomOffice {
    pub const ALL: [KingdomOffice; 3] = [
        KingdomOffice::Steward,
        KingdomOffice::Captain,
        KingdomOffice::Scholar,
    ];

    pub fn id(self) -> &'static str {
        match self {
            KingdomOffice::Steward => "steward",
            KingdomOffice::Captain => "captain",
            KingdomOffice::Scholar => "scholar",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            KingdomOffice::Steward => "hud-kingdom-office-steward",
            KingdomOffice::Captain => "hud-kingdom-office-captain",
            KingdomOffice::Scholar => "hud-kingdom-office-scholar",
        }
    }

    pub fn unlock_key(self) -> &'static str {
        match self {
            KingdomOffice::Steward => "hud-kingdom-office-steward-unlock",
            KingdomOffice::Captain => "hud-kingdom-office-captain-unlock",
            KingdomOffice::Scholar => "hud-kingdom-office-scholar-unlock",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|office| office.id() == id.trim().to_ascii_lowercase())
    }
}

/// One day line in the coin ledger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub day: u64,
    pub coins_in: u64,
    pub coins_out: u64,
    pub label: String,
}

/// Simple diplomacy state toward another kingdom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiplomacyState {
    Peace,
    Trade,
    War,
}

impl DiplomacyState {
    pub fn key(self) -> &'static str {
        match self {
            DiplomacyState::Peace => "hud-kingdom-diplomacy-peace",
            DiplomacyState::Trade => "hud-kingdom-diplomacy-trade",
            DiplomacyState::War => "hud-kingdom-diplomacy-war",
        }
    }

    pub fn from_flags(trade: bool, war: bool) -> Self {
        if war {
            Self::War
        } else if trade {
            Self::Trade
        } else {
            Self::Peace
        }
    }
}

/// Role actions during a raid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RoleRaidReport {
    pub mage_damage: u32,
    pub healed: u32,
    pub guards_raised: u32,
    pub spell_casts: u32,
}

/// Exact build spot suggested for a town need.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TownNeedTargetView {
    pub need: TownNeedKind,
    pub name_key: String,
    pub item_id: String,
    pub pos: Vec3<i32>,
    pub is_core_building: bool,
}

/// One role line in the panel with holder and unlock text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KingdomOfficeView {
    pub office: KingdomOffice,
    pub name_key: String,
    pub unlock_key: String,
    pub holder_alias: String,
}

/// One neighbouring kingdom line in the panel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiplomacyView {
    pub kingdom_id: Uuid,
    pub name: String,
    pub state: DiplomacyState,
    pub state_key: String,
}

/// Data-driven stats, cost, and upkeep for one unit type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitTypeConfig {
    pub kind: UnitKind,
    pub name_key: String,
    pub cost: u64,
    pub upkeep: u64,
    pub attack: u32,
    pub defense: u32,
    pub health: u32,
    pub entity_config: String,
}

/// A kind of event recorded in the kingdom log.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KingdomLogKind {
    Founded,
    CapitalSet,
    LevelUp,
    UnitRecruited,
    ClaimAttacked,
    WarDeclared,
    PeaceMade,
    ClaimCaptured,
    WarEnded,
    CapitalMoved,
    TradePactSigned,
    CaravanArrived,
    CaravanRaided,
    HeirSet,
    Abdicated,
    Succession,
    ContractCompleted,
    TaxChanged,
    BuildPlanPlaced,
    BuildCompleted,
    BuildingUpgraded,
    ClaimExpanded,
    DramaPlayed,
    FestivalHeld,
    Enchanted,
    WarHostRaised,
    RealmConquered,
    RealmLost,
    RealmTribute,
}

impl KingdomLogKind {
    pub fn key(self) -> &'static str {
        match self {
            KingdomLogKind::Founded => "hud-kingdom-log-founded",
            KingdomLogKind::CapitalSet => "hud-kingdom-log-capital_set",
            KingdomLogKind::LevelUp => "hud-kingdom-log-level_up",
            KingdomLogKind::UnitRecruited => "hud-kingdom-log-unit_recruited",
            KingdomLogKind::ClaimAttacked => "hud-kingdom-log-claim_attacked",
            KingdomLogKind::WarDeclared => "hud-kingdom-log-war_declared",
            KingdomLogKind::PeaceMade => "hud-kingdom-log-peace_made",
            KingdomLogKind::ClaimCaptured => "hud-kingdom-log-claim_captured",
            KingdomLogKind::WarEnded => "hud-kingdom-log-war_ended",
            KingdomLogKind::CapitalMoved => "hud-kingdom-log-capital_moved",
            KingdomLogKind::TradePactSigned => "hud-kingdom-log-trade_pact_signed",
            KingdomLogKind::CaravanArrived => "hud-kingdom-log-caravan_arrived",
            KingdomLogKind::CaravanRaided => "hud-kingdom-log-caravan_raided",
            KingdomLogKind::HeirSet => "hud-kingdom-log-heir_set",
            KingdomLogKind::Abdicated => "hud-kingdom-log-abdicated",
            KingdomLogKind::Succession => "hud-kingdom-log-succession",
            KingdomLogKind::ContractCompleted => "hud-kingdom-log-contract_completed",
            KingdomLogKind::TaxChanged => "hud-kingdom-log-tax_changed",
            KingdomLogKind::BuildPlanPlaced => "hud-kingdom-log-build_plan_placed",
            KingdomLogKind::BuildCompleted => "hud-kingdom-log-build_completed",
            KingdomLogKind::BuildingUpgraded => "hud-kingdom-log-building_upgraded",
            KingdomLogKind::ClaimExpanded => "hud-kingdom-log-claim_expanded",
            KingdomLogKind::DramaPlayed => "hud-kingdom-log-drama_played",
            KingdomLogKind::FestivalHeld => "hud-kingdom-log-festival_held",
            KingdomLogKind::Enchanted => "hud-kingdom-log-enchanted",
            KingdomLogKind::WarHostRaised => "hud-kingdom-log-war_host_raised",
            KingdomLogKind::RealmConquered => "hud-kingdom-log-realm_conquered",
            KingdomLogKind::RealmLost => "hud-kingdom-log-realm_lost",
            KingdomLogKind::RealmTribute => "hud-kingdom-log-realm_tribute",
        }
    }
}

/// One kingdom history line. `detail` holds the subject: kingdom name,
/// capital coordinates, level, unit id, or attacker name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KingdomLogEntry {
    pub day: u64,
    pub kind: KingdomLogKind,
    pub detail: String,
}

/// Data-driven kingdom, building, growth, and army settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KingdomConfig {
    pub banner_item: String,
    pub farm_plot_item: String,
    pub town_hall_item: String,
    pub barracks_item: String,
    pub storehouse_upgrade_item: String,
    #[serde(default = "default_mine_item")]
    pub mine_item: String,
    #[serde(default = "default_sawmill_item")]
    pub sawmill_item: String,
    #[serde(default = "default_quarry_item")]
    pub quarry_item: String,
    #[serde(default = "default_tavern_item")]
    pub tavern_item: String,
    #[serde(default = "default_wall_segment_item")]
    pub wall_segment_item: String,
    #[serde(default = "default_gate_item")]
    pub gate_item: String,
    pub banner_block: Block,
    pub farm_plot_block: Block,
    pub town_hall_block: Block,
    pub barracks_block: Block,
    pub storehouse_upgrade_block: Block,
    #[serde(default = "default_mine_block")]
    pub mine_block: Block,
    #[serde(default = "default_sawmill_block")]
    pub sawmill_block: Block,
    #[serde(default = "default_quarry_block")]
    pub quarry_block: Block,
    #[serde(default = "default_tavern_block")]
    pub tavern_block: Block,
    #[serde(default = "default_wall_segment_block")]
    pub wall_segment_block: Block,
    #[serde(default = "default_gate_block")]
    pub gate_block: Block,
    pub claim_half_extent: i32,
    pub min_claim_half_extent: i32,
    pub max_claim_half_extent: i32,
    pub min_claim_distance: i32,
    pub max_claims_per_player: u32,
    pub max_farms_per_claim: u32,
    pub max_villagers: u32,
    pub villager_recruit_cost: u64,
    pub villager_entity_config: String,
    /// Extra villager capacity from a Town Hall.
    pub town_hall_villager_capacity: u32,
    /// Villagers added per day while the claim is below capacity.
    pub villager_growth_per_day: u32,
    /// Villagers needed, with a Town Hall, to raise the kingdom to level 2.
    pub town_villagers: u32,
    pub max_water_carriers: u32,
    pub water_storehouse_bonus: u32,
    pub hauler_storehouse_bonus: u32,
    pub max_units: u32,
    pub units: Vec<UnitTypeConfig>,
    pub level_treasury_step: u64,
    pub farm_yield: FarmYieldConfig,
    /// Base item storage capacity of a kingdom storehouse.
    pub base_store_capacity: u64,
    /// Extra storage capacity added by the Storehouse Upgrade building.
    pub storehouse_upgrade_capacity: u64,
    /// Maximum number of nearest units that answer one claim attack.
    pub max_defenders_per_attack: u32,
    /// Maximum distance from an attack for a unit to answer it.
    pub claim_defense_radius: i32,
    /// Coins paid from the treasury to declare war.
    pub war_declare_cost: u64,
    /// Days a war lasts before the defender keeps the land.
    pub war_duration_days: u64,
    /// Maximum claim gap at which another claim is visible for a war declaration.
    pub war_declare_range: i32,
    /// Maximum number of units that answer a rally order.
    pub army_max_units: u32,
    /// Breakable blocks needed to capture a war claim.
    pub siege_capture_score: u32,
    /// Siege score gained for each breakable block taken.
    pub siege_score_per_block: u32,
    /// Extra mining hits needed on blocks inside a war claim during a siege.
    pub siege_mining_hit_penalty: u8,
    /// Goods carried by each trade caravan.
    #[serde(default = "default_trade_goods_item")]
    pub trade_goods_item: String,
    #[serde(default = "default_trade_goods_amount")]
    pub trade_goods_amount: u32,
    /// Days between caravan departures on a trade route.
    #[serde(default = "default_caravan_interval_days")]
    pub caravan_interval_days: u64,
    /// Coins added to each treasury when a caravan arrives.
    #[serde(default = "default_caravan_payout_coins")]
    pub caravan_payout_coins: u64,
    /// Percent of caravan goods a raider can take.
    #[serde(default = "default_caravan_raid_percent")]
    pub caravan_raid_percent: u32,
    /// Maximum claim gap for offering a trade pact.
    #[serde(default = "default_trade_range")]
    pub trade_range: i32,
    /// Entity config used for the caravan NPC.
    #[serde(default = "default_caravan_entity_config")]
    pub caravan_entity_config: String,
    /// Days without a ruler before the heir takes the throne.
    #[serde(default = "default_heir_absent_days")]
    pub heir_absent_days: u64,
    /// Number of jobs kept on the town-hall contract board.
    #[serde(default = "default_contract_board_size")]
    pub contract_board_size: u32,
    #[serde(default = "default_contract_deliver_amount")]
    pub contract_deliver_amount: u32,
    #[serde(default = "default_contract_kill_count")]
    pub contract_kill_count: u32,
    #[serde(default = "default_contract_mine_count")]
    pub contract_mine_count: u32,
    #[serde(default = "default_contract_reward_coins")]
    pub contract_reward_coins: u64,
    #[serde(default = "default_contract_deliver_item")]
    pub contract_deliver_item: String,
    #[serde(default = "default_contract_kill_target")]
    pub contract_kill_target: String,
    #[serde(default = "default_contract_mine_target")]
    pub contract_mine_target: String,
    #[serde(default = "default_max_tax_rate")]
    pub max_tax_rate: u32,
    #[serde(default = "default_base_happiness")]
    pub base_happiness: u32,
    #[serde(default = "default_tax_happiness_penalty")]
    pub tax_happiness_penalty: u32,
    #[serde(default = "default_growth_happiness_threshold")]
    pub growth_happiness_threshold: u32,
    /// Highest level for the five core buildings.
    #[serde(default = "default_max_building_level")]
    pub max_building_level: u32,
    /// Coins for the first building upgrade (to level 2).
    #[serde(default = "default_upgrade_base_coins")]
    pub upgrade_base_coins: u64,
    /// Extra coins for each later upgrade step.
    #[serde(default = "default_upgrade_coin_step")]
    pub upgrade_coin_step: u64,
    /// Goods for the first building upgrade (to level 2).
    #[serde(default = "default_upgrade_base_goods")]
    pub upgrade_base_goods: u64,
    /// Extra goods for each later upgrade step.
    #[serde(default = "default_upgrade_goods_step")]
    pub upgrade_goods_step: u64,
    /// Extra unit capacity from each Barracks level above 1.
    #[serde(default = "default_barracks_unit_bonus")]
    pub barracks_unit_bonus_per_level: u32,
    /// Percent taken off contract job work per Town Hall level above 1.
    #[serde(default = "default_town_hall_job_time_step")]
    pub town_hall_job_time_percent_per_level: u32,
    /// Lowest contract job work percent a Town Hall can reach.
    #[serde(default = "default_town_hall_min_job_time")]
    pub town_hall_min_job_time_percent: u32,
    #[serde(default = "default_mine_yield_item")]
    pub mine_yield_item: String,
    #[serde(default = "default_mine_yield_amount")]
    pub mine_yield_amount_per_worker: u32,
    #[serde(default = "default_sawmill_yield_item")]
    pub sawmill_yield_item: String,
    #[serde(default = "default_sawmill_yield_amount")]
    pub sawmill_yield_amount_per_worker: u32,
    #[serde(default = "default_quarry_yield_item")]
    pub quarry_yield_item: String,
    #[serde(default = "default_quarry_yield_amount")]
    pub quarry_yield_amount_per_worker: u32,
    #[serde(default = "default_tavern_happiness")]
    pub tavern_happiness: u32,
    #[serde(default = "default_full_storehouse_happiness_penalty")]
    pub full_storehouse_happiness_penalty: u32,
    #[serde(default = "default_max_walls_per_claim")]
    pub max_walls_per_claim: u32,
    #[serde(default = "default_max_gates_per_claim")]
    pub max_gates_per_claim: u32,
    #[serde(default = "default_founding_cost_coins")]
    pub founding_cost_coins: u64,
    #[serde(default = "default_founding_cost_goods")]
    pub founding_cost_goods: u64,
    #[serde(default = "default_founding_goods_item")]
    pub founding_goods_item: String,
    #[serde(default = "default_max_invited_members")]
    pub max_invited_members: u32,
    #[serde(default = "default_build_base_coins")]
    pub build_base_coins: u64,
    #[serde(default = "default_build_coin_step")]
    pub build_coin_step: u64,
    #[serde(default = "default_build_base_goods")]
    pub build_base_goods: u64,
    #[serde(default = "default_build_goods_step")]
    pub build_goods_step: u64,
    #[serde(default = "default_build_work")]
    pub build_work: u64,
    #[serde(default = "default_build_work_per_villager")]
    pub build_work_per_villager: u64,
    #[serde(default = "default_build_max_workers_per_job")]
    pub build_max_workers_per_job: u32,
    #[serde(default = "default_cancel_refund_percent")]
    pub cancel_refund_percent: u32,
    #[serde(default = "default_build_goods_refund_item")]
    pub build_goods_refund_item: String,
    #[serde(default = "default_town_building_max_level")]
    pub town_building_max_level: u32,
    #[serde(default = "default_town_upgrade_work")]
    pub town_upgrade_work: u64,
    #[serde(default = "default_expansion_base_coins")]
    pub expansion_base_coins: u64,
    #[serde(default = "default_expansion_coin_step")]
    pub expansion_coin_step: u64,
    #[serde(default = "default_expansion_base_goods")]
    pub expansion_base_goods: u64,
    #[serde(default = "default_expansion_goods_step")]
    pub expansion_goods_step: u64,
    #[serde(default = "default_expansion_size_step")]
    pub expansion_size_step: i32,
    #[serde(default = "default_expansion_work_base")]
    pub expansion_work_base: u64,
    #[serde(default = "default_expansion_work_step")]
    pub expansion_work_step: u64,
    #[serde(default = "default_school_students_per_level")]
    pub school_students_per_level: u32,
    #[serde(default = "default_library_students_bonus")]
    pub library_students_bonus: u32,
    #[serde(default = "default_school_build_speed_percent")]
    pub school_build_speed_percent: u32,
    #[serde(default = "default_school_sales_percent")]
    pub school_sales_percent: u32,
    #[serde(default = "default_school_happiness")]
    pub school_happiness: u32,
    #[serde(default = "default_library_happiness")]
    pub library_happiness: u32,
    #[serde(default = "default_magic_class_spell")]
    pub magic_class_spell: String,
    #[serde(default = "default_drama_boost")]
    pub drama_boost: u32,
    #[serde(default = "default_drama_days")]
    pub drama_days: u64,
    #[serde(default = "default_drama_war_days")]
    pub drama_war_days: u64,
    #[serde(default = "default_big_harvest_threshold")]
    pub big_harvest_threshold: u64,
    #[serde(default = "default_festival_cost_coins")]
    pub festival_cost_coins: u64,
    #[serde(default = "default_festival_boost")]
    pub festival_boost: u32,
    #[serde(default = "default_festival_days")]
    pub festival_days: u64,
    #[serde(default = "default_festival_settler_percent")]
    pub festival_settler_percent: u32,
    #[serde(default = "default_shop_tax_percent")]
    pub shop_tax_percent: u32,
    #[serde(default = "default_shop_daily_sales")]
    pub shop_daily_sales: u32,
    #[serde(default = "default_shop_restock_amount")]
    pub shop_restock_amount: u32,
    #[serde(default = "default_shop_caravan_sales_bonus")]
    pub shop_caravan_sales_bonus: u32,
    #[serde(default = "default_magic_shop_week_days")]
    pub magic_shop_week_days: u64,
    #[serde(default = "default_magic_shop_stock")]
    pub magic_shop_stock: Vec<String>,
    #[serde(default = "default_enchant_cost_coins")]
    pub enchant_cost_coins: u64,
    #[serde(default = "default_enchant_material_item")]
    pub enchant_material_item: String,
    #[serde(default = "default_food_low_threshold")]
    pub food_low_threshold: u64,
    #[serde(default = "default_crime_villagers_threshold")]
    pub crime_villagers_threshold: u32,
    #[serde(default = "default_scholar_coins_per_day")]
    pub scholar_coins_per_day: u64,
    #[serde(default = "default_healer_heal_per_day")]
    pub healer_heal_per_day: u32,
    #[serde(default = "default_officer_guard_bonus")]
    pub officer_guard_bonus: u32,
    #[serde(default = "default_mage_raid_damage")]
    pub mage_raid_damage: u32,
    #[serde(default = "default_steward_tax_bonus_percent")]
    pub steward_tax_bonus_percent: u32,
    #[serde(default = "default_captain_unit_bonus")]
    pub captain_unit_bonus: u32,
    #[serde(default = "default_scholar_build_bonus_percent")]
    pub scholar_build_bonus_percent: u32,
    #[serde(default = "default_ledger_max_entries")]
    pub ledger_max_entries: usize,
    #[serde(default = "default_scholar_entity_config")]
    pub scholar_entity_config: String,
    #[serde(default = "default_healer_entity_config")]
    pub healer_entity_config: String,
    #[serde(default = "default_mage_entity_config")]
    pub mage_entity_config: String,
    #[serde(default = "default_officer_entity_config")]
    pub officer_entity_config: String,
}

fn default_build_base_coins() -> u64 { 40 }
fn default_build_coin_step() -> u64 { 4 }
fn default_build_base_goods() -> u64 { 4 }
fn default_build_goods_step() -> u64 { 1 }
fn default_build_work() -> u64 { 40 }
fn default_build_work_per_villager() -> u64 { 20 }
fn default_build_max_workers_per_job() -> u32 { 2 }
fn default_cancel_refund_percent() -> u32 { 50 }
fn default_build_goods_refund_item() -> String { "common.items.log.wood".to_string() }
fn default_town_building_max_level() -> u32 { 3 }
fn default_town_upgrade_work() -> u64 { 60 }
fn default_expansion_base_coins() -> u64 { 80 }
fn default_expansion_coin_step() -> u64 { 50 }
fn default_expansion_base_goods() -> u64 { 10 }
fn default_expansion_goods_step() -> u64 { 5 }
fn default_expansion_size_step() -> i32 { 4 }
fn default_expansion_work_base() -> u64 { 40 }
fn default_expansion_work_step() -> u64 { 20 }
fn default_school_students_per_level() -> u32 { 5 }
fn default_library_students_bonus() -> u32 { 5 }
fn default_school_build_speed_percent() -> u32 { 10 }
fn default_school_sales_percent() -> u32 { 10 }
fn default_school_happiness() -> u32 { 5 }
fn default_library_happiness() -> u32 { 10 }
fn default_magic_class_spell() -> String { "Ember Bolt".to_string() }
fn default_drama_boost() -> u32 { 10 }
fn default_drama_days() -> u64 { 3 }
fn default_drama_war_days() -> u64 { 30 }
fn default_big_harvest_threshold() -> u64 { 10 }
fn default_festival_cost_coins() -> u64 { 50 }
fn default_festival_boost() -> u32 { 20 }
fn default_festival_days() -> u64 { 2 }
fn default_festival_settler_percent() -> u32 { 50 }
fn default_shop_tax_percent() -> u32 { 10 }
fn default_shop_daily_sales() -> u32 { 2 }
fn default_shop_restock_amount() -> u32 { 4 }
fn default_shop_caravan_sales_bonus() -> u32 { 1 }
fn default_scholar_coins_per_day() -> u64 { 2 }
fn default_healer_heal_per_day() -> u32 { 1 }
fn default_officer_guard_bonus() -> u32 { 2 }
fn default_mage_raid_damage() -> u32 { 3 }
fn default_steward_tax_bonus_percent() -> u32 { 10 }
fn default_captain_unit_bonus() -> u32 { 1 }
fn default_scholar_build_bonus_percent() -> u32 { 5 }
fn default_ledger_max_entries() -> usize { 30 }
fn default_scholar_entity_config() -> String { "common.entity.village.merchant".to_string() }
fn default_healer_entity_config() -> String { "common.entity.village.herbalist".to_string() }
fn default_mage_entity_config() -> String { "common.entity.village.alchemist".to_string() }
fn default_officer_entity_config() -> String { "common.entity.village.captain".to_string() }
fn default_magic_shop_week_days() -> u64 { 7 }
fn default_magic_shop_stock() -> Vec<String> {
    vec![
        "Spell Book: Ember Bolt".to_string(),
        "Spell Book: Frost Ward".to_string(),
        "Spell Book: Stone Skin".to_string(),
        "Wand: Spark".to_string(),
        "Wand: Gloom".to_string(),
        "Wand: Gust".to_string(),
    ]
}
fn default_enchant_cost_coins() -> u64 { 40 }
fn default_enchant_material_item() -> String { "common.items.mineral.gem.diamond".to_string() }
fn default_food_low_threshold() -> u64 { 5 }
fn default_crime_villagers_threshold() -> u32 { 4 }

fn default_trade_goods_item() -> String { "common.items.food.carrot".to_string() }
fn default_trade_goods_amount() -> u32 { 4 }
fn default_caravan_interval_days() -> u64 { 2 }
fn default_caravan_payout_coins() -> u64 { 30 }
fn default_caravan_raid_percent() -> u32 { 50 }
fn default_trade_range() -> i32 { 128 }
fn default_caravan_entity_config() -> String { "common.entity.village.merchant".to_string() }
fn default_heir_absent_days() -> u64 { 7 }
fn default_contract_board_size() -> u32 { 3 }
fn default_contract_deliver_amount() -> u32 { 3 }
fn default_contract_kill_count() -> u32 { 2 }
fn default_contract_mine_count() -> u32 { 5 }
fn default_contract_reward_coins() -> u64 { 50 }
fn default_contract_deliver_item() -> String { "common.items.food.carrot".to_string() }
fn default_contract_kill_target() -> String { "realm mob".to_string() }
fn default_contract_mine_target() -> String { "node".to_string() }
fn default_max_tax_rate() -> u32 { 50 }
fn default_base_happiness() -> u32 { 100 }
fn default_tax_happiness_penalty() -> u32 { 2 }
fn default_growth_happiness_threshold() -> u32 { 40 }
fn default_building_level() -> u32 { 1 }
fn default_mine_item() -> String { "common.items.blocks.mine".to_string() }
fn default_sawmill_item() -> String { "common.items.blocks.sawmill".to_string() }
fn default_quarry_item() -> String { "common.items.blocks.quarry".to_string() }
fn default_tavern_item() -> String { "common.items.blocks.tavern".to_string() }
fn default_wall_segment_item() -> String { "common.items.blocks.wall_segment".to_string() }
fn default_gate_item() -> String { "common.items.blocks.gate".to_string() }
fn default_mine_block() -> Block { Block::new(BlockKind::Rock, Rgb::new(100, 85, 70)) }
fn default_sawmill_block() -> Block { Block::new(BlockKind::Wood, Rgb::new(175, 135, 75)) }
fn default_quarry_block() -> Block { Block::new(BlockKind::Rock, Rgb::new(105, 110, 125)) }
fn default_tavern_block() -> Block { Block::new(BlockKind::Wood, Rgb::new(165, 85, 95)) }
fn default_wall_segment_block() -> Block { Block::new(BlockKind::Rock, Rgb::new(85, 85, 95)) }
fn default_gate_block() -> Block { Block::new(BlockKind::Wood, Rgb::new(95, 60, 45)) }
fn default_max_building_level() -> u32 { 3 }
fn default_upgrade_base_coins() -> u64 { 60 }
fn default_upgrade_coin_step() -> u64 { 40 }
fn default_upgrade_base_goods() -> u64 { 8 }
fn default_upgrade_goods_step() -> u64 { 4 }
fn default_barracks_unit_bonus() -> u32 { 2 }
fn default_town_hall_job_time_step() -> u32 { 30 }
fn default_town_hall_min_job_time() -> u32 { 40 }
fn default_mine_yield_item() -> String { "common.items.mineral.ore.iron".to_string() }
fn default_mine_yield_amount() -> u32 { 2 }
fn default_sawmill_yield_item() -> String { "common.items.log.wood".to_string() }
fn default_sawmill_yield_amount() -> u32 { 2 }
fn default_quarry_yield_item() -> String { "common.items.blocks.stone".to_string() }
fn default_quarry_yield_amount() -> u32 { 2 }
fn default_tavern_happiness() -> u32 { 15 }
fn default_full_storehouse_happiness_penalty() -> u32 { 10 }
fn default_max_walls_per_claim() -> u32 { 32 }
fn default_max_gates_per_claim() -> u32 { 4 }
fn default_founding_cost_coins() -> u64 { 100 }
fn default_founding_cost_goods() -> u64 { 5 }
fn default_founding_goods_item() -> String { "common.items.log.wood".to_string() }
fn default_max_invited_members() -> u32 { 5 }

impl Default for KingdomConfig {
    fn default() -> Self {
        Self {
            banner_item: "common.items.blocks.kingdom_banner".to_string(),
            farm_plot_item: "common.items.blocks.farm_plot".to_string(),
            town_hall_item: "common.items.blocks.town_hall".to_string(),
            barracks_item: "common.items.blocks.barracks".to_string(),
            storehouse_upgrade_item: "common.items.blocks.storehouse_upgrade".to_string(),
            mine_item: default_mine_item(),
            sawmill_item: default_sawmill_item(),
            quarry_item: default_quarry_item(),
            tavern_item: default_tavern_item(),
            wall_segment_item: default_wall_segment_item(),
            gate_item: default_gate_item(),
            banner_block: Block::new(BlockKind::Wood, Rgb::new(150, 32, 40)),
            farm_plot_block: Block::new(BlockKind::Earth, Rgb::new(74, 92, 42)),
            town_hall_block: Block::new(BlockKind::Wood, Rgb::new(150, 110, 60)),
            barracks_block: Block::new(BlockKind::Wood, Rgb::new(110, 70, 50)),
            storehouse_upgrade_block: Block::new(BlockKind::Rock, Rgb::new(140, 140, 150)),
            mine_block: default_mine_block(),
            sawmill_block: default_sawmill_block(),
            quarry_block: default_quarry_block(),
            tavern_block: default_tavern_block(),
            wall_segment_block: default_wall_segment_block(),
            gate_block: default_gate_block(),
            claim_half_extent: 24,
            min_claim_half_extent: 8,
            max_claim_half_extent: 48,
            min_claim_distance: 16,
            max_claims_per_player: 1,
            max_farms_per_claim: 16,
            max_villagers: 8,
            villager_recruit_cost: 0,
            villager_entity_config: "common.entity.village.farmer".to_string(),
            town_hall_villager_capacity: 2,
            villager_growth_per_day: 1,
            town_villagers: 4,
            max_water_carriers: 2,
            water_storehouse_bonus: 1,
            hauler_storehouse_bonus: 1,
            max_units: 8,
            units: vec![
                UnitTypeConfig {
                    kind: UnitKind::Militia,
                    name_key: "kingdom-unit-militia".to_string(),
                    cost: 20,
                    upkeep: 2,
                    attack: 4,
                    defense: 5,
                    health: 60,
                    entity_config: "common.entity.village.guard".to_string(),
                },
                UnitTypeConfig {
                    kind: UnitKind::Archer,
                    name_key: "kingdom-unit-archer".to_string(),
                    cost: 30,
                    upkeep: 2,
                    attack: 6,
                    defense: 2,
                    health: 45,
                    entity_config: "common.entity.village.bowman".to_string(),
                },
                UnitTypeConfig {
                    kind: UnitKind::Knight,
                    name_key: "kingdom-unit-knight".to_string(),
                    cost: 50,
                    upkeep: 4,
                    attack: 9,
                    defense: 8,
                    health: 100,
                    entity_config: "common.entity.village.captain".to_string(),
                },
            ],
            level_treasury_step: 100,
            farm_yield: FarmYieldConfig {
                treasury_coins_per_worker: 10,
                storehouse_item: "common.items.food.carrot".to_string(),
                storehouse_amount_per_worker: 2,
            },
            base_store_capacity: 100,
            storehouse_upgrade_capacity: 100,
            max_defenders_per_attack: 3,
            claim_defense_radius: 64,
            war_declare_cost: 50,
            war_duration_days: 3,
            war_declare_range: 128,
            army_max_units: 8,
            siege_capture_score: 10,
            siege_score_per_block: 1,
            siege_mining_hit_penalty: 2,
            trade_goods_item: default_trade_goods_item(),
            trade_goods_amount: default_trade_goods_amount(),
            caravan_interval_days: default_caravan_interval_days(),
            caravan_payout_coins: default_caravan_payout_coins(),
            caravan_raid_percent: default_caravan_raid_percent(),
            trade_range: default_trade_range(),
            caravan_entity_config: default_caravan_entity_config(),
            heir_absent_days: default_heir_absent_days(),
            contract_board_size: default_contract_board_size(),
            contract_deliver_amount: default_contract_deliver_amount(),
            contract_kill_count: default_contract_kill_count(),
            contract_mine_count: default_contract_mine_count(),
            contract_reward_coins: default_contract_reward_coins(),
            contract_deliver_item: default_contract_deliver_item(),
            contract_kill_target: default_contract_kill_target(),
            contract_mine_target: default_contract_mine_target(),
            max_tax_rate: default_max_tax_rate(),
            base_happiness: default_base_happiness(),
            tax_happiness_penalty: default_tax_happiness_penalty(),
            growth_happiness_threshold: default_growth_happiness_threshold(),
            max_building_level: default_max_building_level(),
            upgrade_base_coins: default_upgrade_base_coins(),
            upgrade_coin_step: default_upgrade_coin_step(),
            upgrade_base_goods: default_upgrade_base_goods(),
            upgrade_goods_step: default_upgrade_goods_step(),
            barracks_unit_bonus_per_level: default_barracks_unit_bonus(),
            town_hall_job_time_percent_per_level: default_town_hall_job_time_step(),
            town_hall_min_job_time_percent: default_town_hall_min_job_time(),
            mine_yield_item: default_mine_yield_item(),
            mine_yield_amount_per_worker: default_mine_yield_amount(),
            sawmill_yield_item: default_sawmill_yield_item(),
            sawmill_yield_amount_per_worker: default_sawmill_yield_amount(),
            quarry_yield_item: default_quarry_yield_item(),
            quarry_yield_amount_per_worker: default_quarry_yield_amount(),
            tavern_happiness: default_tavern_happiness(),
            full_storehouse_happiness_penalty: default_full_storehouse_happiness_penalty(),
            max_walls_per_claim: default_max_walls_per_claim(),
            max_gates_per_claim: default_max_gates_per_claim(),
            founding_cost_coins: default_founding_cost_coins(),
            founding_cost_goods: default_founding_cost_goods(),
            founding_goods_item: default_founding_goods_item(),
            max_invited_members: default_max_invited_members(),
            build_base_coins: default_build_base_coins(),
            build_coin_step: default_build_coin_step(),
            build_base_goods: default_build_base_goods(),
            build_goods_step: default_build_goods_step(),
            build_work: default_build_work(),
            build_work_per_villager: default_build_work_per_villager(),
            build_max_workers_per_job: default_build_max_workers_per_job(),
            cancel_refund_percent: default_cancel_refund_percent(),
            build_goods_refund_item: default_build_goods_refund_item(),
            town_building_max_level: default_town_building_max_level(),
            town_upgrade_work: default_town_upgrade_work(),
            expansion_base_coins: default_expansion_base_coins(),
            expansion_coin_step: default_expansion_coin_step(),
            expansion_base_goods: default_expansion_base_goods(),
            expansion_goods_step: default_expansion_goods_step(),
            expansion_size_step: default_expansion_size_step(),
            expansion_work_base: default_expansion_work_base(),
            expansion_work_step: default_expansion_work_step(),
            school_students_per_level: default_school_students_per_level(),
            library_students_bonus: default_library_students_bonus(),
            school_build_speed_percent: default_school_build_speed_percent(),
            school_sales_percent: default_school_sales_percent(),
            school_happiness: default_school_happiness(),
            library_happiness: default_library_happiness(),
            magic_class_spell: default_magic_class_spell(),
            drama_boost: default_drama_boost(),
            drama_days: default_drama_days(),
            drama_war_days: default_drama_war_days(),
            big_harvest_threshold: default_big_harvest_threshold(),
            festival_cost_coins: default_festival_cost_coins(),
            festival_boost: default_festival_boost(),
            festival_days: default_festival_days(),
            festival_settler_percent: default_festival_settler_percent(),
            shop_tax_percent: default_shop_tax_percent(),
            shop_daily_sales: default_shop_daily_sales(),
            shop_restock_amount: default_shop_restock_amount(),
            shop_caravan_sales_bonus: default_shop_caravan_sales_bonus(),
            magic_shop_week_days: default_magic_shop_week_days(),
            magic_shop_stock: default_magic_shop_stock(),
            enchant_cost_coins: default_enchant_cost_coins(),
            enchant_material_item: default_enchant_material_item(),
            food_low_threshold: default_food_low_threshold(),
            crime_villagers_threshold: default_crime_villagers_threshold(),
            scholar_coins_per_day: default_scholar_coins_per_day(),
            healer_heal_per_day: default_healer_heal_per_day(),
            officer_guard_bonus: default_officer_guard_bonus(),
            mage_raid_damage: default_mage_raid_damage(),
            steward_tax_bonus_percent: default_steward_tax_bonus_percent(),
            captain_unit_bonus: default_captain_unit_bonus(),
            scholar_build_bonus_percent: default_scholar_build_bonus_percent(),
            ledger_max_entries: default_ledger_max_entries(),
            scholar_entity_config: default_scholar_entity_config(),
            healer_entity_config: default_healer_entity_config(),
            mage_entity_config: default_mage_entity_config(),
            officer_entity_config: default_officer_entity_config(),
        }
    }
}

impl KingdomConfig {
    /// Load the configuration from the common assets.
    pub fn load() -> AssetHandle<Ron<Self>> {
        Ron::<Self>::load_expect(KINGDOM_CONFIG_PATH)
    }

    /// Clamp a requested claim half-extent to the configured limits.
    pub fn clamp_claim_extent(&self, requested: i32) -> i32 {
        let min = self.min_claim_half_extent.max(0);
        let max = self.max_claim_half_extent.max(min);
        requested.clamp(min, max)
    }

    pub fn unit_config(&self, kind: UnitKind) -> Option<&UnitTypeConfig> {
        self.units.iter().find(|unit| unit.kind == kind)
    }

    /// Map a placeable building item id to its structure kind.
    pub fn structure_kind_for_item(&self, item: &str) -> Option<StructureKind> {
        if item == self.mine_item {
            Some(StructureKind::Mine)
        } else if item == self.sawmill_item {
            Some(StructureKind::Sawmill)
        } else if item == self.quarry_item {
            Some(StructureKind::Quarry)
        } else if item == self.tavern_item {
            Some(StructureKind::Tavern)
        } else if item == self.wall_segment_item {
            Some(StructureKind::WallSegment)
        } else if item == self.gate_item {
            Some(StructureKind::Gate)
        } else {
            None
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let items = [
            &self.banner_item,
            &self.farm_plot_item,
            &self.town_hall_item,
            &self.barracks_item,
            &self.storehouse_upgrade_item,
            &self.mine_item,
            &self.sawmill_item,
            &self.quarry_item,
            &self.tavern_item,
            &self.wall_segment_item,
            &self.gate_item,
        ];
        for (i, a) in items.iter().enumerate() {
            for b in items.iter().skip(i + 1) {
                if a == b {
                    return Err("kingdom building and block items must be different".to_string());
                }
            }
        }
        let blocks = [
            self.banner_block,
            self.farm_plot_block,
            self.town_hall_block,
            self.barracks_block,
            self.storehouse_upgrade_block,
            self.mine_block,
            self.sawmill_block,
            self.quarry_block,
            self.tavern_block,
            self.wall_segment_block,
            self.gate_block,
        ];
        for (i, a) in blocks.iter().enumerate() {
            for b in blocks.iter().skip(i + 1) {
                if a == b {
                    return Err("kingdom building and block types must be different".to_string());
                }
            }
        }
        if self.min_claim_half_extent < 1
            || self.max_claim_half_extent < self.min_claim_half_extent
            || self.claim_half_extent < self.min_claim_half_extent
            || self.claim_half_extent > self.max_claim_half_extent
        {
            return Err("claim half-extent limits are invalid".to_string());
        }
        if self.min_claim_distance < 0 {
            return Err("min_claim_distance must not be negative".to_string());
        }
        if self.max_claims_per_player == 0 || self.max_farms_per_claim == 0 {
            return Err("kingdom limits must be at least one".to_string());
        }
        if self.max_villagers == 0
            || self.town_villagers == 0
            || self.max_units == 0
            || self.villager_growth_per_day == 0
        {
            return Err("kingdom growth and army limits must be at least one".to_string());
        }
        if self.base_store_capacity == 0
            || self.max_defenders_per_attack == 0
            || self.claim_defense_radius <= 0
        {
            return Err("kingdom store and defense limits must be at least one".to_string());
        }
        if self.war_duration_days == 0
            || self.war_declare_range <= 0
            || self.army_max_units == 0
            || self.siege_capture_score == 0
            || self.siege_score_per_block == 0
        {
            return Err("kingdom war limits must be at least one".to_string());
        }
        if self.trade_goods_item.is_empty()
            || self.trade_goods_amount == 0
            || self.caravan_interval_days == 0
            || self.caravan_payout_coins == 0
            || self.caravan_raid_percent == 0
            || self.caravan_raid_percent > 100
            || self.trade_range <= 0
            || self.caravan_entity_config.is_empty()
        {
            return Err("kingdom trade settings are invalid".to_string());
        }
        if self.heir_absent_days == 0 {
            return Err("heir absence days must be at least one".to_string());
        }
        if self.contract_board_size == 0
            || self.contract_deliver_amount == 0
            || self.contract_kill_count == 0
            || self.contract_mine_count == 0
            || self.contract_reward_coins == 0
            || self.contract_deliver_item.is_empty()
            || self.contract_kill_target.is_empty()
            || self.contract_mine_target.is_empty()
        {
            return Err("kingdom contract settings are invalid".to_string());
        }
        if self.max_tax_rate == 0
            || self.max_tax_rate > 100
            || self.base_happiness == 0
            || self.tax_happiness_penalty == 0
            || self.growth_happiness_threshold > self.base_happiness
        {
            return Err("kingdom tax settings are invalid".to_string());
        }
        if self.max_building_level < 2
            || self.upgrade_base_coins == 0
            || self.upgrade_base_goods == 0
            || self.barracks_unit_bonus_per_level == 0
            || self.town_hall_job_time_percent_per_level == 0
            || self.town_hall_min_job_time_percent == 0
            || self.town_hall_min_job_time_percent > 100
            || self.mine_yield_item.is_empty()
            || self.mine_yield_amount_per_worker == 0
            || self.sawmill_yield_item.is_empty()
            || self.sawmill_yield_amount_per_worker == 0
            || self.quarry_yield_item.is_empty()
            || self.quarry_yield_amount_per_worker == 0
            || self.max_walls_per_claim == 0
            || self.max_gates_per_claim == 0
            || self.founding_cost_coins == 0
            || self.founding_goods_item.is_empty()
            || self.max_invited_members == 0
        {
            return Err("kingdom building and founding settings are invalid".to_string());
        }
        if self.units.len() != UnitKind::ALL.len() {
            return Err("kingdom config must define all three unit types".to_string());
        }
        for kind in UnitKind::ALL {
            let Some(unit) = self.unit_config(kind) else {
                return Err(format!("missing unit config for {}", kind.id()));
            };
            if unit.cost == 0 || unit.upkeep == 0 {
                return Err(format!("unit {} must have a cost and upkeep", kind.id()));
            }
            if unit.entity_config.is_empty() || unit.name_key.is_empty() {
                return Err(format!("unit {} needs a name key and entity config", kind.id()));
            }
        }
        Ok(())
    }
}

/// Cached configuration loaded from the common assets.
pub fn config() -> &'static KingdomConfig {
    static CONFIG: OnceLock<KingdomConfig> = OnceLock::new();
    CONFIG.get_or_init(load_global)
}

fn load_global() -> KingdomConfig {
    let config = KingdomConfig::load().read().0.clone();
    if let Err(error) = config.validate() {
        panic!("Invalid kingdom configuration: {error}");
    }
    config
}

/// A farm yield added to a kingdom at a day boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FarmYieldReport {
    pub day: u64,
    pub worked_farms: u32,
    pub treasury_gained: u64,
    pub storehouse_item: String,
    pub storehouse_gained: u64,
    pub water_carriers: u32,
    pub haulers: u32,
    pub mine_workers: u32,
    pub sawmill_workers: u32,
    pub quarry_workers: u32,
    pub tavern_workers: u32,
    pub mine_item: String,
    pub mine_gained: u64,
    pub sawmill_item: String,
    pub sawmill_gained: u64,
    pub quarry_item: String,
    pub quarry_gained: u64,
    pub villagers_grown: u32,
    pub upkeep_paid: u64,
    pub units_deserted: u32,
    pub level: u32,
    pub leveled_up: bool,
    pub builders: u32,
    pub build_work_done: u64,
    pub jobs_completed: u32,
    pub shop_sales: u64,
    pub shop_tax: u64,
    pub school_students: u32,
    pub festival_settlers: u32,
    pub scholars: u32,
    pub healers: u32,
    pub mages: u32,
    pub officers: u32,
    pub healed: u32,
    pub guard_raised: u32,
    pub spell_casts: u32,
    pub role_coins: u64,
    pub ledger_in: u64,
    pub ledger_out: u64,
}

/// How one kingdom's happiness adds up from its sources.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HappinessBreakdown {
    pub base: i32,
    pub tax: i32,
    pub tavern: i32,
    pub full_storehouse: i32,
    pub school: i32,
    pub drama: i32,
    pub festival: i32,
    pub total: u32,
}

/// Worker counts for every job in one kingdom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VillagerJobs {
    pub farm: u32,
    pub mine: u32,
    pub sawmill: u32,
    pub quarry: u32,
    pub tavern: u32,
    pub build: u32,
    pub shop: u32,
    pub scholar: u32,
    pub healer: u32,
    pub mage: u32,
    pub officer: u32,
    pub water: u32,
    pub haul: u32,
}

impl VillagerJobs {
    pub fn total(self) -> u32 {
        self.farm
            .saturating_add(self.mine)
            .saturating_add(self.sawmill)
            .saturating_add(self.quarry)
            .saturating_add(self.tavern)
            .saturating_add(self.build)
            .saturating_add(self.shop)
            .saturating_add(self.scholar)
            .saturating_add(self.healer)
            .saturating_add(self.mage)
            .saturating_add(self.officer)
            .saturating_add(self.water)
            .saturating_add(self.haul)
    }

    pub fn role_count(self, role: VillagerRole) -> u32 {
        match role {
            VillagerRole::Scholar => self.scholar,
            VillagerRole::Healer => self.healer,
            VillagerRole::Mage => self.mage,
            VillagerRole::Officer => self.officer,
        }
    }
}

/// Result of a successful building upgrade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildingUpgradeReport {
    pub kind: BuildingKind,
    pub new_level: u32,
    pub cost_coins: u64,
    pub cost_goods: u64,
}

/// What defended a claim when it was attacked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClaimDefense {
    pub kingdom_id: Uuid,
    pub defenders: u32,
    pub defense_power: u32,
}

/// One additional captured town held by a kingdom. The home town stays in the
/// primary `Kingdom` fields; captured towns keep their claim and buildings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KingdomTown {
    pub claim: LandClaim,
    #[serde(default)]
    pub farms: Vec<Vec3<i32>>,
    #[serde(default)]
    pub villagers: u32,
    #[serde(default)]
    pub capital: Option<Vec3<i32>>,
    #[serde(default)]
    pub barracks: Option<Vec3<i32>>,
    #[serde(default)]
    pub storehouse_upgrade: Option<Vec3<i32>>,
    #[serde(default)]
    pub mine: Option<Vec3<i32>>,
    #[serde(default)]
    pub sawmill: Option<Vec3<i32>>,
    #[serde(default)]
    pub quarry: Option<Vec3<i32>>,
    #[serde(default)]
    pub tavern: Option<Vec3<i32>>,
    #[serde(default)]
    pub walls: Vec<Vec3<i32>>,
    #[serde(default)]
    pub gates: Vec<Vec3<i32>>,
}

/// One active war between two kingdoms.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KingdomWar {
    pub id: Uuid,
    pub attacker_id: Uuid,
    pub defender_id: Uuid,
    pub attacker_name: String,
    pub defender_name: String,
    pub started_day: u64,
    pub deadline_day: u64,
    pub siege_score: u32,
    pub capture_score: u32,
    pub target_claim: LandClaim,
}

/// A pending trade pact offer from one kingdom to another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeOffer {
    pub id: Uuid,
    pub from_id: Uuid,
    pub from_name: String,
    pub to_id: Uuid,
    pub to_name: String,
    pub day: u64,
}

/// An active trade pact between two kingdoms.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradePact {
    pub id: Uuid,
    pub kingdom_a: Uuid,
    pub kingdom_a_name: String,
    pub kingdom_b: Uuid,
    pub kingdom_b_name: String,
    pub signed_day: u64,
    pub next_caravan_day: u64,
}

/// Kind of town-hall contract job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContractKind {
    DeliverGoods,
    KillMob,
    MineNode,
}

impl ContractKind {
    pub fn id(self) -> &'static str {
        match self {
            ContractKind::DeliverGoods => "deliver_goods",
            ContractKind::KillMob => "kill_mob",
            ContractKind::MineNode => "mine_node",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            ContractKind::DeliverGoods => "hud-kingdom-contract-deliver_goods",
            ContractKind::KillMob => "hud-kingdom-contract-kill_mob",
            ContractKind::MineNode => "hud-kingdom-contract-mine_node",
        }
    }
}

/// One job on the town-hall contract board.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KingdomContract {
    pub id: Uuid,
    pub kind: ContractKind,
    pub target: String,
    pub required: u32,
    pub progress: u32,
    pub reward: u64,
}

/// A crown hand-over from one ruler to the heir.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KingdomSuccession {
    pub old_ruler: Uuid,
    pub old_ruler_alias: String,
    pub new_ruler: Uuid,
    pub new_ruler_alias: String,
}

/// The marching phase of a kingdom army.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArmyPhase {
    Rally,
    March,
}

/// A player kingdom and its land claim.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kingdom {
    pub id: Uuid,
    pub name: String,
    pub owner: Uuid,
    pub owner_alias: String,
    /// Non-owner members. The owner is stored in `owner`/`owner_alias`.
    pub members: Vec<KingdomMember>,
    pub treasury: u64,
    pub level: u32,
    /// Storehouse contents by item definition id.
    pub storehouse: BTreeMap<String, u64>,
    pub claim: LandClaim,
    /// Positions of all farm plots inside this claim.
    pub farms: Vec<Vec3<i32>>,
    pub villagers: u32,
    pub last_yield_day: u64,
    /// Position of the Town Hall, which is also the kingdom capital.
    #[serde(default)]
    pub capital: Option<Vec3<i32>>,
    /// Position of the single barracks, unlocked at town level.
    #[serde(default)]
    pub barracks: Option<Vec3<i32>>,
    /// Position of the single storehouse upgrade, unlocked at town level.
    #[serde(default)]
    pub storehouse_upgrade: Option<Vec3<i32>>,
    /// Position of the single mine building.
    #[serde(default)]
    pub mine: Option<Vec3<i32>>,
    /// Position of the single sawmill building.
    #[serde(default)]
    pub sawmill: Option<Vec3<i32>>,
    /// Position of the single quarry building.
    #[serde(default)]
    pub quarry: Option<Vec3<i32>>,
    /// Position of the single tavern building.
    #[serde(default)]
    pub tavern: Option<Vec3<i32>>,
    /// Wall segment positions inside the claim.
    #[serde(default)]
    pub walls: Vec<Vec3<i32>>,
    /// Gate positions inside the claim.
    #[serde(default)]
    pub gates: Vec<Vec3<i32>>,
    /// Levels of the five core buildings, from 1 to the config maximum.
    #[serde(default = "default_building_level")]
    pub farm_level: u32,
    #[serde(default = "default_building_level")]
    pub mine_level: u32,
    #[serde(default = "default_building_level")]
    pub storehouse_level: u32,
    #[serde(default = "default_building_level")]
    pub barracks_level: u32,
    #[serde(default = "default_building_level")]
    pub town_hall_level: u32,
    /// Recruited squad units.
    #[serde(default)]
    pub units: Vec<UnitKind>,
    /// Recent kingdom history lines.
    #[serde(default)]
    pub log: Vec<KingdomLogEntry>,
    /// Captured additional towns held by this kingdom.
    #[serde(default)]
    pub towns: Vec<KingdomTown>,
    /// Name of the ruling dynasty.
    #[serde(default)]
    pub dynasty_name: String,
    /// Chosen heir, who must be a kingdom member.
    #[serde(default)]
    pub heir: Option<Uuid>,
    #[serde(default)]
    pub heir_alias: String,
    /// Day the ruler was last seen.
    #[serde(default)]
    pub ruler_seen_day: u64,
    /// Tax rate in percent of farm coin yield added to the treasury.
    #[serde(default)]
    pub tax_rate: u32,
    /// Town-hall contract board jobs.
    #[serde(default)]
    pub contracts: Vec<KingdomContract>,
    /// Serial used to give contract ids a stable order.
    #[serde(default)]
    pub contract_serial: u64,
    /// Completed town buildings placed in the home claim.
    #[serde(default)]
    pub town_buildings: Vec<TownBuilding>,
    /// Active build, upgrade, and expansion jobs.
    #[serde(default)]
    pub build_jobs: Vec<BuildJob>,
    #[serde(default)]
    pub build_serial: u64,
    #[serde(default)]
    pub last_big_harvest_day: Option<u64>,
    #[serde(default)]
    pub last_war_win_day: Option<u64>,
    #[serde(default)]
    pub drama_boost_until: u64,
    #[serde(default)]
    pub drama_event: String,
    #[serde(default)]
    pub festival_boost_until: u64,
    #[serde(default)]
    pub learned_spells: Vec<String>,
    #[serde(default)]
    pub enchanted_abilities: Vec<String>,
    #[serde(default)]
    pub school_students: u32,
    #[serde(default)]
    pub trade_active: bool,
    /// Daily coin ledger, newest last.
    #[serde(default)]
    pub ledger: Vec<LedgerEntry>,
    /// Appointed kingdom offices and their holders.
    #[serde(default)]
    pub offices: BTreeMap<KingdomOffice, Uuid>,
    /// Terrain block changes queued for the world system (scaffold -> final).
    #[serde(skip)]
    pub pending_world_blocks: Vec<(Vec3<i32>, Block)>,
}

impl Kingdom {
    pub fn new(
        id: Uuid,
        name: String,
        owner: Uuid,
        owner_alias: String,
        claim: LandClaim,
        day: u64,
    ) -> Self {
        let dynasty_name = format!("House {owner_alias}");
        let mut kingdom = Self {
            id,
            name: name.clone(),
            owner,
            owner_alias,
            members: Vec::new(),
            treasury: 0,
            level: 1,
            storehouse: BTreeMap::new(),
            claim,
            farms: Vec::new(),
            villagers: 0,
            last_yield_day: day,
            capital: None,
            barracks: None,
            storehouse_upgrade: None,
            mine: None,
            sawmill: None,
            quarry: None,
            tavern: None,
            walls: Vec::new(),
            gates: Vec::new(),
            farm_level: 1,
            mine_level: 1,
            storehouse_level: 1,
            barracks_level: 1,
            town_hall_level: 1,
            units: Vec::new(),
            log: Vec::new(),
            towns: Vec::new(),
            dynasty_name,
            heir: None,
            heir_alias: String::new(),
            ruler_seen_day: day,
            tax_rate: 0,
            contracts: Vec::new(),
            contract_serial: 0,
            town_buildings: Vec::new(),
            build_jobs: Vec::new(),
            build_serial: 0,
            last_big_harvest_day: None,
            last_war_win_day: None,
            drama_boost_until: 0,
            drama_event: String::new(),
            festival_boost_until: 0,
            learned_spells: Vec::new(),
            enchanted_abilities: Vec::new(),
            school_students: 0,
            trade_active: false,
            ledger: Vec::new(),
            offices: BTreeMap::new(),
            pending_world_blocks: Vec::new(),
        };
        kingdom.push_log(day, KingdomLogKind::Founded, name);
        kingdom
    }

    pub fn push_log(&mut self, day: u64, kind: KingdomLogKind, detail: String) {
        if self.log.len() >= KINGDOM_LOG_LIMIT {
            self.log.remove(0);
        }
        self.log.push(KingdomLogEntry { day, kind, detail });
    }

    pub fn role_of(&self, uuid: Uuid) -> Option<KingdomRole> {
        if uuid == self.owner {
            Some(KingdomRole::Owner)
        } else {
            self.members.iter().find(|m| m.uuid == uuid).map(|m| m.role)
        }
    }

    pub fn is_member(&self, uuid: Uuid) -> bool { self.role_of(uuid).is_some() }

    /// Only the owner and officers can edit blocks or place farms in the claim.
    pub fn can_build(&self, uuid: Uuid) -> bool {
        matches!(
            self.role_of(uuid),
            Some(KingdomRole::Owner | KingdomRole::Officer)
        )
    }

    /// Defense power this kingdom adds to the capital of a realm it rules.
    pub fn realm_defense_power(&self, config: &KingdomConfig) -> u32 {
        let units = self
            .units
            .iter()
            .filter_map(|kind| config.unit_config(*kind))
            .fold(0u32, |total, unit| {
                total.saturating_add(unit.defense.saturating_add(unit.attack / 2))
            });
        let walls = (self.walls.len().min(24) as u32) / 4;
        let capital = if self.capital.is_some() { 2 } else { 0 };
        8u32.saturating_add(self.level.saturating_mul(2))
            .saturating_add(units)
            .saturating_add(walls)
            .saturating_add(capital)
    }

    pub fn add_member(&mut self, uuid: Uuid, alias: String) -> bool {
        if self.is_member(uuid) {
            return false;
        }
        self.members.push(KingdomMember {
            uuid,
            alias,
            role: KingdomRole::member(),
        });
        true
    }

    pub fn promote_officer(&mut self, uuid: Uuid) -> bool {
        if uuid == self.owner {
            return false;
        }
        if let Some(member) = self.members.iter_mut().find(|m| m.uuid == uuid) {
            member.role = KingdomRole::officer();
            true
        } else {
            false
        }
    }

    pub fn demote_officer(&mut self, uuid: Uuid) -> bool {
        if let Some(member) = self.members.iter_mut().find(|m| m.uuid == uuid) {
            member.role = KingdomRole::member();
            true
        } else {
            false
        }
    }

    pub fn remove_member(&mut self, uuid: Uuid) -> bool {
        let before = self.members.len();
        self.members.retain(|m| m.uuid != uuid);
        if self.heir == Some(uuid) {
            self.heir = None;
            self.heir_alias.clear();
        }
        self.members.len() != before
    }

    pub fn contains_farm(&self, pos: Vec3<i32>) -> bool { self.farms.contains(&pos) }

    /// Whether any claim owned by this kingdom covers `pos`.
    pub fn contains_claim(&self, pos: Vec3<i32>) -> bool {
        self.claim.contains(pos)
            || self.towns.iter().any(|town| town.claim.contains(pos))
    }

    /// All claims owned by this kingdom (home claim first, then captured towns).
    pub fn all_claims(&self) -> Vec<LandClaim> {
        let mut claims = Vec::with_capacity(1 + self.towns.len());
        claims.push(self.claim);
        claims.extend(self.towns.iter().map(|town| town.claim));
        claims
    }

    /// Town Hall positions of this kingdom, including captured towns.
    pub fn town_halls(&self) -> Vec<Vec3<i32>> {
        self.capital
            .into_iter()
            .chain(self.towns.iter().filter_map(|town| town.capital))
            .collect()
    }

    pub fn has_town_hall(&self) -> bool { self.capital.is_some() }

    /// Whether the core building exists in the home claim.
    pub fn has_building(&self, kind: BuildingKind) -> bool {
        match kind {
            BuildingKind::Farm => !self.farms.is_empty(),
            BuildingKind::Mine => self.mine.is_some(),
            BuildingKind::Storehouse => self.storehouse_upgrade.is_some(),
            BuildingKind::Barracks => self.barracks.is_some(),
            BuildingKind::TownHall => self.capital.is_some(),
        }
    }

    pub fn building_level(&self, kind: BuildingKind) -> u32 {
        match kind {
            BuildingKind::Farm => self.farm_level,
            BuildingKind::Mine => self.mine_level,
            BuildingKind::Storehouse => self.storehouse_level,
            BuildingKind::Barracks => self.barracks_level,
            BuildingKind::TownHall => self.town_hall_level,
        }
        .max(1)
    }

    pub fn set_building_level(&mut self, kind: BuildingKind, level: u32) {
        let level = level.max(1);
        match kind {
            BuildingKind::Farm => self.farm_level = level,
            BuildingKind::Mine => self.mine_level = level,
            BuildingKind::Storehouse => self.storehouse_level = level,
            BuildingKind::Barracks => self.barracks_level = level,
            BuildingKind::TownHall => self.town_hall_level = level,
        }
    }

    /// Next-level cost for a placed core building, or `None` at max level
    /// or when the building is not placed yet.
    pub fn next_upgrade_cost(
        &self,
        kind: BuildingKind,
        config: &KingdomConfig,
    ) -> Option<(u64, u64)> {
        if !self.has_building(kind) {
            return None;
        }
        let level = self.building_level(kind);
        if level >= config.max_building_level {
            return None;
        }
        let next = level.saturating_add(1);
        let step = next.saturating_sub(2) as u64;
        let coins = config
            .upgrade_base_coins
            .saturating_add(config.upgrade_coin_step.saturating_mul(step));
        let goods = config
            .upgrade_base_goods
            .saturating_add(config.upgrade_goods_step.saturating_mul(step));
        Some((coins, goods))
    }

    /// Remove up to `amount` total goods from the storehouse.
    pub fn spend_goods(&mut self, amount: u64) -> bool {
        if self.storehouse_used() < amount {
            return false;
        }
        let mut left = amount;
        let keys: Vec<String> = self.storehouse.keys().cloned().collect();
        for key in keys {
            if left == 0 {
                break;
            }
            let Some(entry) = self.storehouse.get_mut(&key) else {
                continue;
            };
            let taken = (*entry).min(left);
            *entry = entry.saturating_sub(taken);
            left -= taken;
        }
        self.storehouse.retain(|_, amount| *amount > 0);
        true
    }

    /// Effective army unit cap from the Barracks level.
    pub fn max_units(&self, config: &KingdomConfig) -> u32 {
        let level = self.barracks_level.max(1);
        let captain = if self.offices.contains_key(&KingdomOffice::Captain) {
            config.captain_unit_bonus
        } else {
            0
        };
        config
            .max_units
            .saturating_add(
                level
                    .saturating_sub(1)
                    .saturating_mul(config.barracks_unit_bonus_per_level),
            )
            .saturating_add(captain)
    }

    pub fn office_holder(&self, office: KingdomOffice) -> Option<Uuid> {
        self.offices.get(&office).copied()
    }

    pub fn office_holder_alias(&self, office: KingdomOffice) -> Option<String> {
        let holder = self.office_holder(office)?;
        if holder == self.owner {
            Some(self.owner_alias.clone())
        } else {
            self.members
                .iter()
                .find(|member| member.uuid == holder)
                .map(|member| member.alias.clone())
        }
    }

    /// Appoint a member (or the owner) to an office. Returns the holder alias.
    pub fn assign_office(&mut self, office: KingdomOffice, holder: Uuid) -> Option<String> {
        if holder == self.owner {
            self.offices.insert(office, holder);
            return Some(self.owner_alias.clone());
        }
        let alias = self
            .members
            .iter()
            .find(|member| member.uuid == holder)
            .map(|member| member.alias.clone())?;
        self.offices.insert(office, holder);
        Some(alias)
    }

    pub fn remove_office(&mut self, office: KingdomOffice) -> bool {
        self.offices.remove(&office).is_some()
    }

    pub fn office_tax_bonus(&self, base: u64, config: &KingdomConfig) -> u64 {
        if self.offices.contains_key(&KingdomOffice::Steward) {
            base.saturating_mul(u64::from(config.steward_tax_bonus_percent)) / 100
        } else {
            0
        }
    }

    pub fn roster_offices(&self) -> Vec<KingdomOfficeView> {
        KingdomOffice::ALL
            .into_iter()
            .map(|office| KingdomOfficeView {
                office,
                name_key: office.name_key().to_string(),
                unlock_key: office.unlock_key().to_string(),
                holder_alias: self.office_holder_alias(office).unwrap_or_default(),
            })
            .collect()
    }

    /// School role that the next spawned villager should wear.
    pub fn role_for_new_villager(
        &self,
        existing_spawned: usize,
        config: &KingdomConfig,
    ) -> Option<VillagerRole> {
        let jobs = self.job_assignment(config);
        let role_slots = [
            (VillagerRole::Scholar, jobs.scholar),
            (VillagerRole::Healer, jobs.healer),
            (VillagerRole::Mage, jobs.mage),
            (VillagerRole::Officer, jobs.officer),
        ];
        let role_total: usize = role_slots.iter().map(|(_, n)| *n as usize).sum();
        let index = existing_spawned.min(role_total.saturating_sub(1));
        if role_total == 0 {
            return None;
        }
        let mut cursor = 0usize;
        for (role, count) in role_slots {
            cursor += count as usize;
            if index < cursor {
                return Some(role);
            }
        }
        None
    }

    pub fn record_ledger(&mut self, entry: LedgerEntry, config: &KingdomConfig) {
        self.ledger.push(entry);
        let max = config.ledger_max_entries.max(1);
        if self.ledger.len() > max {
            let excess = self.ledger.len() - max;
            self.ledger.drain(0..excess);
        }
    }

    pub fn take_world_block_changes(&mut self) -> Vec<(Vec3<i32>, Block)> {
        std::mem::take(&mut self.pending_world_blocks)
    }

    /// Roles act during a raid: mages cast, healers heal, officers raise guards.
    pub fn role_raid_actions(&self, config: &KingdomConfig) -> RoleRaidReport {
        let jobs = self.job_assignment(config);
        let officer_bonus = if self.offices.contains_key(&KingdomOffice::Captain) {
            1
        } else {
            0
        };
        let spell_known = !self.learned_spells.is_empty();
        let spell_casts = if spell_known { jobs.mage } else { 0 };
        let mage_damage = if spell_known {
            spell_casts.saturating_mul(config.mage_raid_damage)
        } else {
            0
        };
        let healed = jobs
            .healer
            .saturating_mul(config.healer_heal_per_day)
            .saturating_mul(2);
        let guards_raised = (jobs.officer + officer_bonus)
            .saturating_mul(config.officer_guard_bonus);
        RoleRaidReport {
            mage_damage,
            healed,
            guards_raised,
            spell_casts,
        }
    }

    /// Contract work time percent after Town Hall upgrades.
    pub fn job_time_percent(&self, config: &KingdomConfig) -> u32 {
        let level = self.town_hall_level.max(1);
        let reduction = level
            .saturating_sub(1)
            .saturating_mul(config.town_hall_job_time_percent_per_level);
        100u32
            .saturating_sub(reduction)
            .max(config.town_hall_min_job_time_percent)
    }

    /// Contract work needed after the Town Hall job-time gain.
    pub fn contract_required(&self, config: &KingdomConfig, base: u32) -> u32 {
        let percent = u64::from(self.job_time_percent(config).min(100));
        let work = u64::from(base).saturating_mul(percent);
        ((work.saturating_add(99)) / 100).max(1) as u32
    }

    pub fn contains_structure_at(&self, pos: Vec3<i32>) -> bool {
        self.capital == Some(pos)
            || self.barracks == Some(pos)
            || self.storehouse_upgrade == Some(pos)
            || self.mine == Some(pos)
            || self.sawmill == Some(pos)
            || self.quarry == Some(pos)
            || self.tavern == Some(pos)
            || self.walls.contains(&pos)
            || self.gates.contains(&pos)
            || self.towns.iter().any(|town| {
                town.capital == Some(pos)
                    || town.barracks == Some(pos)
                    || town.storehouse_upgrade == Some(pos)
                    || town.mine == Some(pos)
                    || town.sawmill == Some(pos)
                    || town.quarry == Some(pos)
                    || town.tavern == Some(pos)
                    || town.walls.contains(&pos)
                    || town.gates.contains(&pos)
            })
    }

    /// Walls and gates block movement.
    pub fn blocks_movement_at(&self, pos: Vec3<i32>) -> bool {
        self.walls.contains(&pos)
            || self.gates.contains(&pos)
            || self
                .towns
                .iter()
                .any(|town| town.walls.contains(&pos) || town.gates.contains(&pos))
    }

    /// A Town Hall, at least the configured number of villagers, and level 2
    /// make the settlement a town.
    pub fn is_town(&self, config: &KingdomConfig) -> bool {
        self.capital.is_some()
            && self.villagers >= config.town_villagers
            && self.level >= 2
    }

    /// Claim villager cap: every farm adds one, and a Town Hall adds its
    /// configured capacity, all capped by `max_villagers`.
    pub fn villager_capacity(&self, config: &KingdomConfig) -> u32 {
        let farms = self.farms.len().min(u32::MAX as usize) as u32;
        let town = if self.capital.is_some() {
            config.town_hall_villager_capacity
        } else {
            0
        };
        farms.saturating_add(town).min(config.max_villagers)
    }

    /// Happiness with its sources: base, tax, tavern, and a full storehouse.
    pub fn happiness_breakdown(&self, config: &KingdomConfig) -> HappinessBreakdown {
        let base = config.base_happiness as i32;
        let tax = -(self.tax_rate as i32 * config.tax_happiness_penalty as i32);
        let tavern = if self.tavern.is_some() {
            config.tavern_happiness as i32
        } else {
            0
        };
        let full_storehouse = if self.storehouse_used() >= self.storehouse_capacity(config) {
            -(config.full_storehouse_happiness_penalty as i32)
        } else {
            0
        };
        let school_level = self.school_level();
        let school = school_level.saturating_mul(config.school_happiness) as i32
            + if school_level >= 2 {
                config.library_happiness as i32
            } else {
                0
            };
        let drama = if self.drama_boost_until > 0 {
            config.drama_boost as i32
        } else {
            0
        };
        let festival = if self.festival_boost_until > 0 {
            config.festival_boost as i32
        } else {
            0
        };
        let total = (base + tax + tavern + full_storehouse + school + drama + festival).max(0) as u32;
        HappinessBreakdown {
            base,
            tax,
            tavern,
            full_storehouse,
            school,
            drama,
            festival,
            total,
        }
    }

    /// Happiness from all current sources.
    pub fn happiness(&self, config: &KingdomConfig) -> u32 {
        self.happiness_breakdown(config).total
    }

    /// Villager growth is allowed only when happiness meets the gate.
    pub fn growth_allowed(&self, config: &KingdomConfig) -> bool {
        self.happiness(config) >= config.growth_happiness_threshold
    }

    /// Coin bonus added to farm yield by the tax rate.
    pub fn tax_bonus(&self, base_coins: u64) -> u64 {
        base_coins
            .saturating_mul(u64::from(self.tax_rate))
            / 100
    }

    /// Give the crown to the heir. Returns the old ruler and new ruler info.
    pub fn succeed_heir(&mut self, day: u64) -> Option<KingdomSuccession> {
        let heir = self.heir?;
        if heir == self.owner {
            return None;
        }
        let index = self.members.iter().position(|member| member.uuid == heir)?;
        let heir_member = self.members.remove(index);
        let old_ruler = self.owner;
        let old_ruler_alias = self.owner_alias.clone();
        self.owner = heir_member.uuid;
        self.owner_alias = heir_member.alias.clone();
        self.heir = None;
        self.heir_alias.clear();
        self.ruler_seen_day = day;
        self.members.push(KingdomMember {
            uuid: old_ruler,
            alias: old_ruler_alias.clone(),
            role: KingdomRole::member(),
        });
        Some(KingdomSuccession {
            old_ruler,
            old_ruler_alias,
            new_ruler: heir_member.uuid,
            new_ruler_alias: heir_member.alias,
        })
    }

    /// Set a member as the heir. Returns the heir alias.
    pub fn assign_heir(&mut self, heir: Uuid) -> Option<String> {
        if heir == self.owner {
            return None;
        }
        let alias = self
            .members
            .iter()
            .find(|member| member.uuid == heir)?
            .alias
            .clone();
        self.heir = Some(heir);
        self.heir_alias = alias.clone();
        Some(alias)
    }

    /// Fill the contract board to its configured size when a town hall exists.
    pub fn ensure_contract_board(&mut self, config: &KingdomConfig) {
        if self.capital.is_none() {
            return;
        }
        let kinds = [
            ContractKind::DeliverGoods,
            ContractKind::KillMob,
            ContractKind::MineNode,
        ];
        let mut added = 0u32;
        while self.contracts.len() < config.contract_board_size as usize {
            let kind = kinds[(self.contract_serial as usize + added as usize) % kinds.len()];
            let contract = self.next_contract(config, kind);
            self.contracts.push(contract);
            added += 1;
        }
    }

    fn next_contract(&mut self, config: &KingdomConfig, kind: ContractKind) -> KingdomContract {
        let (target, base_required) = match kind {
            ContractKind::DeliverGoods => (
                config.contract_deliver_item.clone(),
                config.contract_deliver_amount,
            ),
            ContractKind::KillMob => (
                config.contract_kill_target.clone(),
                config.contract_kill_count,
            ),
            ContractKind::MineNode => (
                config.contract_mine_target.clone(),
                config.contract_mine_count,
            ),
        };
        let required = self.contract_required(config, base_required);
        self.contract_serial = self.contract_serial.saturating_add(1);
        KingdomContract {
            id: Uuid::new_v4(),
            kind,
            target,
            required,
            progress: 0,
            reward: config.contract_reward_coins,
        }
    }

    /// Complete a contract, pay its reward, and add a replacement job.
    pub fn complete_contract(
        &mut self,
        contract_id: Uuid,
        config: &KingdomConfig,
    ) -> Option<(KingdomContract, u64)> {
        let index = self
            .contracts
            .iter()
            .position(|contract| contract.id == contract_id)?;
        let completed = self.contracts.remove(index);
        let reward = completed.reward;
        self.treasury = self.treasury.saturating_add(reward);
        let replacement_kind = completed.kind;
        let replacement = self.next_contract(config, replacement_kind);
        self.contracts.push(replacement);
        Some((completed, reward))
    }

    /// Each villager takes one job. Production buildings come first, then
    /// build jobs, shops, water carriers, then storehouse haulers.
    pub fn job_assignment(&self, config: &KingdomConfig) -> VillagerJobs {
        let mut remaining = self.villagers;
        let take = |remaining: &mut u32, cap: u32| {
            let amount = cap.min(*remaining);
            *remaining = remaining.saturating_sub(amount);
            amount
        };
        let farm = take(&mut remaining, self.farms.len().min(u32::MAX as usize) as u32);
        let mine = take(&mut remaining, u32::from(self.mine.is_some()));
        let sawmill = take(&mut remaining, u32::from(self.sawmill.is_some()));
        let quarry = take(&mut remaining, u32::from(self.quarry.is_some()));
        let tavern = take(&mut remaining, u32::from(self.tavern.is_some()));
        let build_cap = (self.build_jobs.len() as u32)
            .saturating_mul(config.build_max_workers_per_job);
        let build = take(&mut remaining, build_cap);
        let shop_cap = self
            .town_buildings
            .iter()
            .filter(|building| building.kind.is_shop())
            .count()
            .min(u32::MAX as usize) as u32;
        let shop = take(&mut remaining, shop_cap);
        let school_level = self.school_level();
        let scholar = take(&mut remaining, u32::from(school_level >= 2));
        let healer = take(&mut remaining, u32::from(school_level >= 3));
        let mage = take(&mut remaining, u32::from(school_level >= 3));
        let officer = take(&mut remaining, u32::from(school_level >= 3));
        let water = take(&mut remaining, config.max_water_carriers);
        VillagerJobs {
            farm,
            mine,
            sawmill,
            quarry,
            tavern,
            build,
            shop,
            scholar,
            healer,
            mage,
            officer,
            water,
            haul: remaining,
        }
    }

    pub fn town_building_at(&self, pos: Vec3<i32>) -> Option<&TownBuilding> {
        self.town_buildings.iter().find(|building| building.pos == pos)
    }

    pub fn town_building_mut_at(&mut self, pos: Vec3<i32>) -> Option<&mut TownBuilding> {
        self.town_buildings
            .iter_mut()
            .find(|building| building.pos == pos)
    }

    pub fn completed_building(&self, kind: TownBuildingKind) -> Option<&TownBuilding> {
        self.town_buildings.iter().find(|building| building.kind == kind)
    }

    pub fn completed_building_count(&self) -> usize { self.town_buildings.len() }

    /// A kingdom has a harbour when its claim holds a shipyard or fishing dock.
    pub fn has_harbour(&self) -> bool {
        self.completed_building(TownBuildingKind::Shipyard).is_some()
            || self.completed_building(TownBuildingKind::FishingDock).is_some()
    }

    pub fn school_level(&self) -> u32 {
        self.completed_building(TownBuildingKind::School)
            .map(|building| building.level.max(1))
            .unwrap_or(0)
    }

    pub fn school_students_total(&self, config: &KingdomConfig) -> u32 {
        let level = self.school_level();
        if level == 0 {
            return 0;
        }
        let base = level.saturating_mul(config.school_students_per_level);
        let library = if level >= 2 {
            config.library_students_bonus
        } else {
            0
        };
        base.saturating_add(library)
    }

    /// Jobs that smarter villagers can take, unlocked by the school.
    pub fn school_job_unlocks(&self, config: &KingdomConfig) -> Vec<&'static str> {
        let _ = config;
        match self.school_level() {
            0 => Vec::new(),
            1 => vec!["student"],
            2 => vec!["student", "scholar"],
            _ => vec!["student", "scholar", "healer", "mage", "officer"],
        }
    }

    pub fn town_build_cost(&self, kind: TownBuildingKind, config: &KingdomConfig) -> (u64, u64) {
        if kind.is_school() {
            return (0, 0);
        }
        let index = TownBuildingKind::ALL
            .iter()
            .position(|other| *other == kind)
            .unwrap_or(0) as u64;
        (
            config
                .build_base_coins
                .saturating_add(config.build_coin_step.saturating_mul(index)),
            config.build_base_goods.saturating_add(
                config
                    .build_goods_step
                    .saturating_mul(index / 5),
            ),
        )
    }

    pub fn town_upgrade_cost(
        &self,
        building: &TownBuilding,
        config: &KingdomConfig,
    ) -> Option<(u64, u64)> {
        let level = building.level.max(1);
        if level >= config.town_building_max_level {
            return None;
        }
        let index = TownBuildingKind::ALL
            .iter()
            .position(|other| *other == building.kind)
            .unwrap_or(0) as u64;
        let extra = u64::from(level.saturating_sub(1));
        Some((
            config
                .upgrade_base_coins
                .saturating_add(config.upgrade_coin_step.saturating_mul(extra))
                .saturating_add(index.saturating_mul(2)),
            config
                .upgrade_base_goods
                .saturating_add(config.upgrade_goods_step.saturating_mul(extra)),
        ))
    }

    pub fn next_expansion_target(&self, config: &KingdomConfig) -> Option<i32> {
        let target = self
            .claim
            .half_extent
            .saturating_add(config.expansion_size_step.max(1))
            .min(config.max_claim_half_extent);
        (target > self.claim.half_extent).then_some(target)
    }

    /// Expansion cost rises with the new claim size.
    pub fn expansion_cost(&self, target_half_extent: i32, config: &KingdomConfig) -> (u64, u64) {
        let step = config.expansion_size_step.max(1);
        let steps = ((target_half_extent - config.claim_half_extent) / step).max(1) as u64;
        (
            config
                .expansion_base_coins
                .saturating_add(config.expansion_coin_step.saturating_mul(steps)),
            config
                .expansion_base_goods
                .saturating_add(config.expansion_goods_step.saturating_mul(steps)),
        )
    }

    pub fn expansion_work(&self, target_half_extent: i32, config: &KingdomConfig) -> u64 {
        let step = config.expansion_size_step.max(1);
        let steps = ((target_half_extent - config.claim_half_extent) / step).max(1) as u64;
        config
            .expansion_work_base
            .saturating_add(config.expansion_work_step.saturating_mul(steps))
    }

    /// Build speed percent rises with happiness and school education.
    pub fn build_speed_percent(&self, config: &KingdomConfig) -> u32 {
        let school = self
            .school_level()
            .saturating_mul(config.school_build_speed_percent);
        let office = if self.offices.contains_key(&KingdomOffice::Scholar) {
            config.scholar_build_bonus_percent
        } else {
            0
        };
        100u32
            .saturating_add(self.happiness(config) / 2)
            .saturating_add(school)
            .saturating_add(office)
    }

    /// Daily shop sales units before stock and staff limits.
    pub fn shop_daily_units(&self, config: &KingdomConfig) -> u32 {
        let caravan = if self.trade_active {
            config.shop_caravan_sales_bonus
        } else {
            0
        };
        config.shop_daily_sales.saturating_add(caravan)
    }

    pub fn shop_sales_multiplier_percent(&self, config: &KingdomConfig) -> u32 {
        100u32.saturating_add(
            self.school_level()
                .saturating_mul(config.school_sales_percent),
        )
    }

    pub fn food_total(&self) -> u64 {
        self.storehouse
            .iter()
            .filter(|(item, _)| item.contains(".food."))
            .map(|(_, amount)| *amount)
            .sum()
    }

    /// Simple requests for the panel, pointing at what to build.
    pub fn town_needs(&self, config: &KingdomConfig) -> Vec<TownNeedKind> {
        let mut needs = Vec::new();
        if self.food_total() < config.food_low_threshold {
            needs.push(TownNeedKind::FoodLow);
        }
        if self.happiness(config) < config.growth_happiness_threshold {
            needs.push(TownNeedKind::HappinessLow);
        }
        let has_defence = self.barracks.is_some()
            || !self.units.is_empty()
            || !self.walls.is_empty()
            || !self.gates.is_empty();
        if !has_defence {
            needs.push(TownNeedKind::NoDefence);
        }
        let crime_high = self.villagers >= config.crime_villagers_threshold
            && self.school_level() == 0
            && self.units.len() as u32 <= 1;
        if crime_high {
            needs.push(TownNeedKind::CrimeHigh);
        }
        needs
    }

    fn free_build_spot_near(&self, center: Vec3<i32>) -> Vec3<i32> {
        let base = self.capital.unwrap_or(center);
        let max_radius = self.claim.half_extent.min(8);
        for radius in 2..=max_radius.max(2) {
            for dx in -radius..=radius {
                for dy in -radius..=radius {
                    if dx.abs() != radius && dy.abs() != radius {
                        continue;
                    }
                    let pos = Vec3::new(base.x + dx, base.y + dy, base.z);
                    let occupied = self.farms.contains(&pos)
                        || self.build_jobs.iter().any(|job| job.pos == pos)
                        || self.town_buildings.iter().any(|building| building.pos == pos)
                        || self.contains_structure_at(pos);
                    if self.claim.contains(pos) && !occupied {
                        return pos;
                    }
                }
            }
        }
        Vec3::new(base.x + 2, base.y + 2, base.z)
    }

    /// Exact build spots for each current need, shown and selected in the panel.
    pub fn town_need_targets(&self, config: &KingdomConfig) -> Vec<TownNeedTargetView> {
        let needs = self.town_needs(config);
        let mut targets = Vec::with_capacity(needs.len());
        for need in needs {
            let target = match need {
                TownNeedKind::FoodLow => {
                    let kind = TownBuildingKind::GrainFarm;
                    TownNeedTargetView {
                        need,
                        name_key: kind.name_key().to_string(),
                        item_id: kind.item_id().to_string(),
                        pos: self.free_build_spot_near(self.claim.center),
                        is_core_building: false,
                    }
                }
                TownNeedKind::HappinessLow => {
                    let kind = TownBuildingKind::Well;
                    TownNeedTargetView {
                        need,
                        name_key: kind.name_key().to_string(),
                        item_id: kind.item_id().to_string(),
                        pos: self.free_build_spot_near(self.claim.center),
                        is_core_building: false,
                    }
                }
                TownNeedKind::NoDefence => TownNeedTargetView {
                    need,
                    name_key: "hud-kingdom-building-barracks".to_string(),
                    item_id: config.barracks_item.clone(),
                    pos: self.free_build_spot_near(self.claim.center),
                    is_core_building: true,
                },
                TownNeedKind::CrimeHigh => {
                    let kind = TownBuildingKind::School;
                    TownNeedTargetView {
                        need,
                        name_key: kind.name_key().to_string(),
                        item_id: kind.item_id().to_string(),
                        pos: self.free_build_spot_near(self.claim.center),
                        is_core_building: false,
                    }
                }
            };
            targets.push(target);
        }
        targets
    }

    pub fn magic_shop_stock_for_week(config: &KingdomConfig, week: u64) -> BTreeMap<String, u64> {
        let mut stock = BTreeMap::new();
        let items = &config.magic_shop_stock;
        if items.is_empty() {
            return stock;
        }
        let start = (week as usize).wrapping_mul(3) % items.len();
        for offset in 0..3.min(items.len()) {
            let item = &items[(start + offset) % items.len()];
            stock.insert(item.clone(), 1);
        }
        stock
    }

    pub fn make_town_building(
        kind: TownBuildingKind,
        pos: Vec3<i32>,
        day: u64,
        config: &KingdomConfig,
    ) -> TownBuilding {
        let week = day / config.magic_shop_week_days.max(1);
        let stock = if kind == TownBuildingKind::MagicShop {
            Self::magic_shop_stock_for_week(config, week)
        } else if kind.is_shop() {
            let mut stock = BTreeMap::new();
            stock.insert(
                kind.stock_item().to_string(),
                u64::from(config.shop_daily_sales)
                    .saturating_mul(2)
                    .saturating_add(2),
            );
            stock
        } else {
            BTreeMap::new()
        };
        TownBuilding {
            kind,
            pos,
            level: 1,
            price: kind.base_price(),
            stock,
            staffed: false,
            last_magic_week: week,
            completed_day: day,
        }
    }

    /// Legacy farm, water, and hauling split.
    pub fn job_counts(&self, config: &KingdomConfig) -> (u32, u32, u32) {
        let jobs = self.job_assignment(config);
        (jobs.farm, jobs.water, jobs.haul)
    }

    /// Total items currently held in the kingdom storehouse.
    pub fn storehouse_used(&self) -> u64 {
        self.storehouse
            .values()
            .fold(0u64, |total, amount| total.saturating_add(*amount))
    }

    /// Total storage capacity. Each Storehouse level adds its configured
    /// capacity bonus.
    pub fn storehouse_capacity(&self, config: &KingdomConfig) -> u64 {
        let bonus = if self.storehouse_upgrade.is_some() {
            config
                .storehouse_upgrade_capacity
                .saturating_mul(self.storehouse_level.max(1) as u64)
        } else {
            0
        };
        config.base_store_capacity.saturating_add(bonus)
    }

    /// Free storage space left before items would overflow.
    pub fn storehouse_space_left(&self, config: &KingdomConfig) -> u64 {
        self.storehouse_capacity(config)
            .saturating_sub(self.storehouse_used())
    }

    /// Cheapest recruitable unit cost, or `None` when no units are configured.
    pub fn cheapest_unit_cost(&self, config: &KingdomConfig) -> Option<u64> {
        config.units.iter().map(|unit| unit.cost).min()
    }

    /// What the kingdom currently lacks. Empty means nothing is short.
    pub fn status_shortages(&self, config: &KingdomConfig) -> Vec<KingdomShortage> {
        let mut shortages = Vec::new();
        let capacity = self.villager_capacity(config);
        let needs_villagers = self.villagers < capacity
            || (self.capital.is_some() && self.villagers < config.town_villagers)
            || (capacity == 0 && self.villagers == 0);
        if needs_villagers {
            shortages.push(KingdomShortage::Villagers);
        }
        if self.daily_upkeep(config) > self.treasury {
            shortages.push(KingdomShortage::Upkeep);
        }
        if self
            .cheapest_unit_cost(config)
            .is_some_and(|cost| self.treasury < cost)
        {
            shortages.push(KingdomShortage::Treasury);
        }
        shortages
    }

    pub fn daily_upkeep(&self, config: &KingdomConfig) -> u64 {
        self.units
            .iter()
            .filter_map(|kind| config.unit_config(*kind))
            .fold(0u64, |total, unit| total.saturating_add(unit.upkeep))
    }

    /// Recompute the kingdom level from treasury income and town growth.
    /// Returns `true` when the level rises.
    pub fn recompute_level(&mut self, config: &KingdomConfig) -> bool {
        let step = config.level_treasury_step.max(1);
        let treasury_level = 1 + (self.treasury / step).min(u32::MAX as u64) as u32;
        let growth_level = if self.capital.is_some() && self.villagers >= config.town_villagers {
            2
        } else {
            1
        };
        let new_level = treasury_level.max(growth_level);
        let leveled_up = new_level > self.level;
        self.level = new_level;
        leveled_up
    }

    /// Apply one day: grow villagers, assign jobs, pay farm yield, pay unit
    /// upkeep (deserting unpaid units), and raise the level when the claim
    /// becomes a town.
    pub fn apply_daily_yield(
        &mut self,
        day: u64,
        config: &KingdomConfig,
    ) -> Option<FarmYieldReport> {
        if day <= self.last_yield_day {
            return None;
        }
        self.last_yield_day = day;
        if self.drama_boost_until > 0 && day > self.drama_boost_until {
            self.drama_boost_until = 0;
        }
        if self.festival_boost_until > 0 && day > self.festival_boost_until {
            self.festival_boost_until = 0;
        }

        let capacity = self.villager_capacity(config);
        let villagers_grown = if self.growth_allowed(config) {
            capacity
                .saturating_sub(self.villagers)
                .min(config.villager_growth_per_day)
        } else {
            0
        };
        self.villagers = self.villagers.saturating_add(villagers_grown);

        let jobs = self.job_assignment(config);
        // Villagers walk to active build jobs. More free villagers and higher
        // happiness (plus school education) finish the work faster.
        let mut builders = jobs.build;
        let mut build_work_done = 0u64;
        let mut jobs_completed = 0u32;
        if !self.build_jobs.is_empty() {
            let speed = u64::from(self.build_speed_percent(config).max(1));
            let total_work = u64::from(builders)
                .saturating_mul(config.build_work_per_villager)
                .saturating_mul(speed)
                / 100;
            let job_count = self.build_jobs.len() as u64;
            let per_job = total_work / job_count.max(1);
            let active = std::mem::take(&mut self.build_jobs);
            let mut next_jobs = Vec::new();
            for mut job in active {
                let before = job.work_done;
                job.work_done = job
                    .work_done
                    .saturating_add(per_job)
                    .min(job.required_work);
                build_work_done = build_work_done.saturating_add(job.work_done - before);
                if job.work_done >= job.required_work {
                    jobs_completed = jobs_completed.saturating_add(1);
                    match job.kind {
                        BuildJobKind::NewBuilding(kind) => {
                            let building = Self::make_town_building(kind, job.pos, day, config);
                            self.town_buildings.push(building);
                            self.pending_world_blocks
                                .push((job.pos, kind.block_for_level(1)));
                            self.push_log(
                                day,
                                KingdomLogKind::BuildCompleted,
                                kind.id().to_string(),
                            );
                        }
                        BuildJobKind::UpgradeBuilding(kind) => {
                            let mut learned = None;
                            let mut new_level = 1;
                            if let Some(building) = self.town_building_mut_at(job.pos) {
                                building.level = job.target_level.max(1);
                                new_level = building.level;
                                building.price = building
                                    .kind
                                    .base_price()
                                    .saturating_add(
                                        u64::from(building.level.saturating_sub(1)).saturating_mul(2),
                                    );
                                if building.kind.is_school() && building.level >= 3 {
                                    learned = Some(config.magic_class_spell.clone());
                                }
                            }
                            self.pending_world_blocks
                                .push((job.pos, kind.block_for_level(new_level)));
                            if let Some(spell) = learned
                                && !self.learned_spells.contains(&spell)
                            {
                                self.learned_spells.push(spell);
                            }
                            self.push_log(
                                day,
                                KingdomLogKind::BuildingUpgraded,
                                kind.id().to_string(),
                            );
                        }
                        BuildJobKind::ExpandClaim => {
                            self.claim.half_extent = job.target_half_extent;
                            self.push_log(
                                day,
                                KingdomLogKind::ClaimExpanded,
                                job.target_half_extent.to_string(),
                            );
                        }
                    }
                } else {
                    next_jobs.push(job);
                }
            }
            self.build_jobs = next_jobs;
            self.school_students = self.school_students_total(config);
            builders = jobs.build;
        }
        let worked_farms = jobs.farm;
        let water_carriers = jobs.water;
        let haulers = jobs.haul;
        let farm_level = u64::from(self.farm_level.max(1));
        let mine_level = u64::from(self.mine_level.max(1));
        let base_treasury = u64::from(worked_farms)
            .saturating_mul(config.farm_yield.treasury_coins_per_worker)
            .saturating_mul(farm_level);
        let treasury_gained = base_treasury.saturating_add(self.tax_bonus(base_treasury));
        let farm_storehouse = u64::from(worked_farms)
            .saturating_mul(u64::from(config.farm_yield.storehouse_amount_per_worker))
            .saturating_mul(farm_level);
        let water_storehouse = u64::from(water_carriers)
            .saturating_mul(u64::from(config.water_storehouse_bonus));
        let hauled_storehouse = u64::from(haulers)
            .saturating_mul(u64::from(config.hauler_storehouse_bonus));
        let crop_want = farm_storehouse
            .saturating_add(water_storehouse)
            .saturating_add(hauled_storehouse);
        let ore_want = u64::from(jobs.mine)
            .saturating_mul(u64::from(config.mine_yield_amount_per_worker))
            .saturating_mul(mine_level);
        let wood_want = u64::from(jobs.sawmill)
            .saturating_mul(u64::from(config.sawmill_yield_amount_per_worker));
        let stone_want = u64::from(jobs.quarry)
            .saturating_mul(u64::from(config.quarry_yield_amount_per_worker));
        self.treasury = self.treasury.saturating_add(treasury_gained);
        let mut free = self.storehouse_space_left(config);
        let add_goods = |storehouse: &mut BTreeMap<String, u64>,
                         free: &mut u64,
                         item: &str,
                         want: u64| {
            if item.is_empty() || want == 0 {
                return 0;
            }
            let added = want.min(*free);
            *free = free.saturating_sub(added);
            if added > 0 {
                let entry = storehouse.entry(item.to_string()).or_default();
                *entry = entry.saturating_add(added);
            }
            added
        };
        let storehouse_added = add_goods(
            &mut self.storehouse,
            &mut free,
            &config.farm_yield.storehouse_item,
            crop_want,
        );
        let mine_gained = add_goods(
            &mut self.storehouse,
            &mut free,
            &config.mine_yield_item,
            ore_want,
        );
        let sawmill_gained = add_goods(
            &mut self.storehouse,
            &mut free,
            &config.sawmill_yield_item,
            wood_want,
        );
        let quarry_gained = add_goods(
            &mut self.storehouse,
            &mut free,
            &config.quarry_yield_item,
            stone_want,
        );
        if storehouse_added
            .saturating_add(mine_gained)
            .saturating_add(sawmill_gained)
            .saturating_add(quarry_gained)
            >= config.big_harvest_threshold
        {
            self.last_big_harvest_day = Some(day);
        }

        // Staffed shops sell stock to villagers and visiting caravans, and pay
        // tax into the treasury. Magic shops rotate stock each week.
        let mut shop_sales = 0u64;
        let mut shop_tax = 0u64;
        let daily_units = self.shop_daily_units(config);
        let sales_mult = u64::from(self.shop_sales_multiplier_percent(config));
        let week = day / config.magic_shop_week_days.max(1);
        let mut staff_left = jobs.shop;
        let mut shop_coins = 0u64;
        for building in &mut self.town_buildings {
            if !building.kind.is_shop() {
                building.staffed = false;
                continue;
            }
            if building.kind == TownBuildingKind::MagicShop
                && building.last_magic_week != week
            {
                building.stock = Self::magic_shop_stock_for_week(config, week);
                building.last_magic_week = week;
            }
            let staffed = staff_left > 0;
            if staffed {
                staff_left -= 1;
            }
            building.staffed = staffed;
            if staffed {
                let available: u64 = building.stock.values().sum();
                let units_sold = u64::from(daily_units).min(available);
                let mut to_sell = units_sold;
                for amount in building.stock.values_mut() {
                    if to_sell == 0 {
                        break;
                    }
                    let take = (*amount).min(to_sell);
                    *amount -= take;
                    to_sell -= take;
                }
                building.stock.retain(|_, amount| *amount > 0);
                if units_sold > 0 {
                    let gross = units_sold
                        .saturating_mul(building.price)
                        .saturating_mul(sales_mult)
                        / 100;
                    let tax = gross
                        .saturating_mul(u64::from(config.shop_tax_percent))
                        / 100;
                    shop_sales = shop_sales.saturating_add(gross);
                    shop_tax = shop_tax.saturating_add(tax);
                    shop_coins = shop_coins.saturating_add(tax);
                }
            }
            if building.kind != TownBuildingKind::MagicShop {
                let current = building
                    .stock
                    .get(building.kind.stock_item())
                    .copied()
                    .unwrap_or(0);
                if current < u64::from(daily_units.max(1)) {
                    building.stock.insert(
                        building.kind.stock_item().to_string(),
                        u64::from(config.shop_restock_amount.max(2)),
                    );
                }
            }
        }
        let steward_tax = self.office_tax_bonus(shop_tax, config);
        self.treasury = self
            .treasury
            .saturating_add(shop_coins)
            .saturating_add(steward_tax);

        let scholars = jobs.scholar;
        let healers = jobs.healer;
        let mages = jobs.mage;
        let officers = jobs.officer;
        let role_coins = u64::from(scholars).saturating_mul(config.scholar_coins_per_day);
        let healed = u64::from(healers)
            .saturating_mul(u64::from(config.healer_heal_per_day))
            .min(u64::from(self.villagers)) as u32;
        let spell_casts = if !self.learned_spells.is_empty() {
            mages
        } else {
            0
        };
        let guard_raised = u64::from(officers)
            .saturating_mul(u64::from(config.officer_guard_bonus))
            .min(u64::from(u32::MAX)) as u32;
        self.treasury = self.treasury.saturating_add(role_coins);

        let mut upkeep_paid = 0u64;
        let mut units_deserted = 0u32;
        let mut kept_units = Vec::with_capacity(self.units.len());
        for kind in self.units.drain(..) {
            let Some(unit) = config.unit_config(kind) else {
                units_deserted = units_deserted.saturating_add(1);
                continue;
            };
            if self.treasury >= unit.upkeep {
                self.treasury -= unit.upkeep;
                upkeep_paid = upkeep_paid.saturating_add(unit.upkeep);
                kept_units.push(kind);
            } else {
                units_deserted = units_deserted.saturating_add(1);
            }
        }
        self.units = kept_units;

        let was_town = self.is_town(config);
        let leveled_up_level = self.recompute_level(config);
        let leveled_up = leveled_up_level || (self.is_town(config) && !was_town);
        if leveled_up {
            self.push_log(day, KingdomLogKind::LevelUp, self.level.to_string());
        }

        let ledger_in = treasury_gained
            .saturating_add(shop_tax)
            .saturating_add(steward_tax)
            .saturating_add(role_coins);
        let ledger_out = upkeep_paid;
        let had_activity = worked_farms > 0
            || jobs.mine > 0
            || jobs.sawmill > 0
            || jobs.quarry > 0
            || jobs.tavern > 0
            || jobs.build > 0
            || jobs.shop > 0
            || scholars > 0
            || healers > 0
            || mages > 0
            || officers > 0
            || !self.build_jobs.is_empty()
            || jobs_completed > 0
            || shop_sales > 0
            || villagers_grown > 0
            || water_carriers > 0
            || haulers > 0
            || upkeep_paid > 0
            || units_deserted > 0
            || leveled_up;
        if !had_activity {
            return None;
        }
        self.record_ledger(
            LedgerEntry {
                day,
                coins_in: ledger_in,
                coins_out: ledger_out,
                label: "daily".to_string(),
            },
            config,
        );
        Some(FarmYieldReport {
            day,
            worked_farms,
            treasury_gained,
            storehouse_item: config.farm_yield.storehouse_item.clone(),
            storehouse_gained: storehouse_added,
            water_carriers,
            haulers,
            mine_workers: jobs.mine,
            sawmill_workers: jobs.sawmill,
            quarry_workers: jobs.quarry,
            tavern_workers: jobs.tavern,
            mine_item: config.mine_yield_item.clone(),
            mine_gained,
            sawmill_item: config.sawmill_yield_item.clone(),
            sawmill_gained,
            quarry_item: config.quarry_yield_item.clone(),
            quarry_gained,
            villagers_grown,
            upkeep_paid,
            units_deserted,
            level: self.level,
            leveled_up,
            builders,
            build_work_done,
            jobs_completed,
            shop_sales,
            shop_tax,
            school_students: self.school_students_total(config),
            festival_settlers: 0,
            scholars,
            healers,
            mages,
            officers,
            healed,
            guard_raised,
            spell_casts,
            role_coins,
            ledger_in,
            ledger_out,
        })
    }
}

/// One recruitable unit option sent to the client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitView {
    pub kind: UnitKind,
    pub name_key: String,
    pub cost: u64,
    pub upkeep: u64,
    pub attack: u32,
    pub defense: u32,
    pub health: u32,
}

/// A shortage shown in the kingdom panel status row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KingdomShortage {
    Villagers,
    Treasury,
    Upkeep,
}

impl KingdomShortage {
    pub fn label_key(self) -> &'static str {
        match self {
            KingdomShortage::Villagers => "hud-kingdom-shortage-villagers",
            KingdomShortage::Treasury => "hud-kingdom-shortage-treasury",
            KingdomShortage::Upkeep => "hud-kingdom-shortage-upkeep",
        }
    }

    pub fn reason_key(self) -> &'static str {
        match self {
            KingdomShortage::Villagers => "hud-kingdom-shortage-villagers-reason",
            KingdomShortage::Treasury => "hud-kingdom-shortage-treasury-reason",
            KingdomShortage::Upkeep => "hud-kingdom-shortage-upkeep-reason",
        }
    }
}

/// Client-safe view of one war from a kingdom's side.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarView {
    pub enemy_id: Uuid,
    pub enemy_name: String,
    pub is_attacker: bool,
    pub started_day: u64,
    pub deadline_day: u64,
    pub siege_score: u32,
    pub capture_score: u32,
    pub target_claim: LandClaim,
}

/// Another claim visible for a war declaration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarTargetView {
    pub kingdom_id: Uuid,
    pub name: String,
    pub claim: LandClaim,
    pub gap: i32,
    pub at_war: bool,
}

/// Client-safe heir line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeirView {
    pub uuid: Uuid,
    pub alias: String,
}

/// Another kingdom visible for a trade pact offer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeTargetView {
    pub kingdom_id: Uuid,
    pub name: String,
    pub claim: LandClaim,
    pub gap: i32,
    pub at_war: bool,
    pub has_pact: bool,
    pub offer_pending: bool,
}

/// Client-safe pending trade offer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeOfferView {
    pub offer_id: Uuid,
    pub kingdom_id: Uuid,
    pub name: String,
    pub day: u64,
}

/// Client-safe active trade pact.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradePactView {
    pub pact_id: Uuid,
    pub partner_id: Uuid,
    pub partner_name: String,
    pub next_caravan_day: u64,
    pub goods_item: String,
    pub goods_amount: u32,
    pub payout_coins: u64,
}

/// One core building line in the kingdom panel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingView {
    pub kind: BuildingKind,
    pub level: u32,
    pub max_level: u32,
    pub built: bool,
    pub next_cost_coins: u64,
    pub next_cost_goods: u64,
}

/// Panel view of one active build job.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildJobView {
    pub id: Uuid,
    pub kind: BuildJobKind,
    pub label_key: String,
    pub name_key: String,
    pub pos: Vec3<i32>,
    pub target_level: u32,
    pub progress_percent: u32,
    pub work_done: u64,
    pub required_work: u64,
    pub scaffold: bool,
    pub is_expansion: bool,
    pub target_half_extent: i32,
    pub refund_coins: u64,
    pub refund_goods: u64,
}

/// Panel view of one completed town building.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TownBuildingView {
    pub kind: TownBuildingKind,
    pub name_key: String,
    pub pos: Vec3<i32>,
    pub level: u32,
    pub max_level: u32,
    pub price: u64,
    pub stock: Vec<(String, u64)>,
    pub staffed: bool,
    pub is_shop: bool,
    pub next_cost_coins: u64,
    pub next_cost_goods: u64,
    pub upgrade_work: u64,
}

/// A client-safe view of one kingdom.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KingdomView {
    pub id: Uuid,
    pub name: String,
    pub owner: Uuid,
    pub owner_alias: String,
    pub members: Vec<KingdomMember>,
    pub treasury: u64,
    pub level: u32,
    pub storehouse: BTreeMap<String, u64>,
    pub claim: LandClaim,
    pub farm_count: usize,
    pub max_farms: u32,
    pub villagers: u32,
    pub max_villagers: u32,
    pub villager_capacity: u32,
    pub town_villagers: u32,
    pub farm_workers: u32,
    pub water_carriers: u32,
    pub haulers: u32,
    pub capital: Option<Vec3<i32>>,
    pub barracks: Option<Vec3<i32>>,
    pub storehouse_upgrade: Option<Vec3<i32>>,
    pub units: Vec<UnitKind>,
    pub max_units: u32,
    pub unit_options: Vec<UnitView>,
    pub upkeep: u64,
    pub log: Vec<KingdomLogEntry>,
    pub viewer_role: Option<KingdomRole>,
    pub villager_recruit_cost: u64,
    pub farm_yield_treasury: u64,
    pub farm_yield_item: String,
    pub farm_yield_item_amount: u32,
    pub storehouse_used: u64,
    pub storehouse_capacity: u64,
    pub storehouse_upgrade_bonus: u64,
    #[serde(default)]
    pub mine_workers: u32,
    #[serde(default)]
    pub sawmill_workers: u32,
    #[serde(default)]
    pub quarry_workers: u32,
    #[serde(default)]
    pub tavern_workers: u32,
    #[serde(default)]
    pub mine: Option<Vec3<i32>>,
    #[serde(default)]
    pub sawmill: Option<Vec3<i32>>,
    #[serde(default)]
    pub quarry: Option<Vec3<i32>>,
    #[serde(default)]
    pub tavern: Option<Vec3<i32>>,
    #[serde(default)]
    pub wall_count: usize,
    #[serde(default)]
    pub gate_count: usize,
    #[serde(default)]
    pub max_walls: u32,
    #[serde(default)]
    pub max_gates: u32,
    #[serde(default)]
    pub building_levels: Vec<BuildingView>,
    #[serde(default)]
    pub base_happiness: u32,
    #[serde(default)]
    pub tax_happiness: i32,
    #[serde(default)]
    pub tavern_happiness: i32,
    #[serde(default)]
    pub full_storehouse_happiness: i32,
    #[serde(default)]
    pub job_time_percent: u32,
    #[serde(default)]
    pub founding_cost_coins: u64,
    #[serde(default)]
    pub founding_cost_goods: u64,
    #[serde(default)]
    pub founding_goods_item: String,
    #[serde(default)]
    pub max_invited_members: u32,
    pub min_unit_cost: u64,
    pub status_shortages: Vec<KingdomShortage>,
    /// Active war, if any.
    #[serde(default)]
    pub war: Option<WarView>,
    /// Other claims close enough to see and declare war on.
    #[serde(default)]
    pub war_targets: Vec<WarTargetView>,
    #[serde(default)]
    pub war_declare_cost: u64,
    #[serde(default)]
    pub war_duration_days: u64,
    #[serde(default)]
    pub siege_capture_score: u32,
    #[serde(default)]
    pub army_max_units: u32,
    /// Current army order phase and destination, if an army is rallying or marching.
    #[serde(default)]
    pub army_phase: Option<ArmyPhase>,
    #[serde(default)]
    pub army_target: Option<Vec3<i32>>,
    #[serde(default)]
    pub town_count: usize,
    #[serde(default)]
    pub dynasty_name: String,
    #[serde(default)]
    pub ruler_alias: String,
    #[serde(default)]
    pub heir: Option<HeirView>,
    #[serde(default)]
    pub heir_absent_days: u64,
    #[serde(default)]
    pub tax_rate: u32,
    #[serde(default)]
    pub happiness: u32,
    #[serde(default)]
    pub max_tax_rate: u32,
    #[serde(default)]
    pub growth_happiness_threshold: u32,
    #[serde(default)]
    pub growth_allowed: bool,
    #[serde(default)]
    pub contracts: Vec<KingdomContract>,
    #[serde(default)]
    pub trade_targets: Vec<TradeTargetView>,
    #[serde(default)]
    pub incoming_trade_offers: Vec<TradeOfferView>,
    #[serde(default)]
    pub outgoing_trade_offers: Vec<TradeOfferView>,
    #[serde(default)]
    pub trade_pacts: Vec<TradePactView>,
    #[serde(default)]
    pub is_foreign: bool,
    #[serde(default)]
    pub can_offer_trade: bool,
    #[serde(default)]
    pub build_jobs: Vec<BuildJobView>,
    #[serde(default)]
    pub builders: u32,
    #[serde(default)]
    pub build_speed_percent: u32,
    #[serde(default)]
    pub town_buildings: Vec<TownBuildingView>,
    #[serde(default)]
    pub school_level: u32,
    #[serde(default)]
    pub school_students: u32,
    #[serde(default)]
    pub school_job_unlocks: Vec<String>,
    #[serde(default)]
    pub learned_spells: Vec<String>,
    #[serde(default)]
    pub drama_boost_until: u64,
    #[serde(default)]
    pub drama_boost: u32,
    #[serde(default)]
    pub drama_event: String,
    #[serde(default)]
    pub festival_boost_until: u64,
    #[serde(default)]
    pub festival_boost: u32,
    #[serde(default)]
    pub festival_cost_coins: u64,
    #[serde(default)]
    pub expansion_cost_coins: u64,
    #[serde(default)]
    pub expansion_cost_goods: u64,
    #[serde(default)]
    pub expansion_target: Option<i32>,
    #[serde(default)]
    pub can_expand: bool,
    #[serde(default)]
    pub town_needs: Vec<TownNeedKind>,
    #[serde(default)]
    pub enchanted_abilities: Vec<String>,
    #[serde(default)]
    pub enchant_cost_coins: u64,
    #[serde(default)]
    pub enchant_material_item: String,
    #[serde(default)]
    pub shop_tax_percent: u32,
    #[serde(default)]
    pub scholar_workers: u32,
    #[serde(default)]
    pub healer_workers: u32,
    #[serde(default)]
    pub mage_workers: u32,
    #[serde(default)]
    pub officer_workers: u32,
    #[serde(default)]
    pub ledger: Vec<LedgerEntry>,
    #[serde(default)]
    pub offices: Vec<KingdomOfficeView>,
    #[serde(default)]
    pub diplomacy: Vec<DiplomacyView>,
    #[serde(default)]
    pub town_need_targets: Vec<TownNeedTargetView>,
    /// Number of ships owned by this kingdom (filled by the server).
    #[serde(default)]
    pub fleet_size: usize,
    /// Realms ruled by a kingdom, with their tax and tribute.
    #[serde(default)]
    pub realm_wars: Vec<RealmWarView>,
    /// War hosts that are marching, fighting, or defending a realm.
    #[serde(default)]
    pub war_hosts: Vec<WarHostView>,
}

impl KingdomView {
    pub fn from_kingdom(kingdom: &Kingdom, config: &KingdomConfig, viewer: Uuid) -> Self {
        let capacity = kingdom.villager_capacity(config);
        let jobs = kingdom.job_assignment(config);
        let happiness = kingdom.happiness_breakdown(config);
        let building_levels = BuildingKind::ALL
            .iter()
            .map(|kind| {
                let cost = kingdom.next_upgrade_cost(*kind, config);
                BuildingView {
                    kind: *kind,
                    level: kingdom.building_level(*kind),
                    max_level: config.max_building_level,
                    built: kingdom.has_building(*kind),
                    next_cost_coins: cost.map(|cost| cost.0).unwrap_or(0),
                    next_cost_goods: cost.map(|cost| cost.1).unwrap_or(0),
                }
            })
            .collect();
        Self {
            id: kingdom.id,
            name: kingdom.name.clone(),
            owner: kingdom.owner,
            owner_alias: kingdom.owner_alias.clone(),
            members: kingdom.members.clone(),
            treasury: kingdom.treasury,
            level: kingdom.level,
            storehouse: kingdom.storehouse.clone(),
            claim: kingdom.claim,
            farm_count: kingdom.farms.len(),
            max_farms: config.max_farms_per_claim,
            villagers: kingdom.villagers,
            max_villagers: config.max_villagers,
            villager_capacity: capacity,
            town_villagers: config.town_villagers,
            farm_workers: jobs.farm,
            water_carriers: jobs.water,
            haulers: jobs.haul,
            mine_workers: jobs.mine,
            sawmill_workers: jobs.sawmill,
            quarry_workers: jobs.quarry,
            tavern_workers: jobs.tavern,
            mine: kingdom.mine,
            sawmill: kingdom.sawmill,
            quarry: kingdom.quarry,
            tavern: kingdom.tavern,
            wall_count: kingdom.walls.len(),
            gate_count: kingdom.gates.len(),
            max_walls: config.max_walls_per_claim,
            max_gates: config.max_gates_per_claim,
            building_levels,
            base_happiness: happiness.base.max(0) as u32,
            tax_happiness: happiness.tax,
            tavern_happiness: happiness.tavern,
            full_storehouse_happiness: happiness.full_storehouse,
            job_time_percent: kingdom.job_time_percent(config),
            founding_cost_coins: config.founding_cost_coins,
            founding_cost_goods: config.founding_cost_goods,
            founding_goods_item: config.founding_goods_item.clone(),
            max_invited_members: config.max_invited_members,
            capital: kingdom.capital,
            barracks: kingdom.barracks,
            storehouse_upgrade: kingdom.storehouse_upgrade,
            units: kingdom.units.clone(),
            max_units: kingdom.max_units(config),
            unit_options: config
                .units
                .iter()
                .map(|unit| UnitView {
                    kind: unit.kind,
                    name_key: unit.name_key.clone(),
                    cost: unit.cost,
                    upkeep: unit.upkeep,
                    attack: unit.attack,
                    defense: unit.defense,
                    health: unit.health,
                })
                .collect(),
            upkeep: kingdom.daily_upkeep(config),
            log: kingdom.log.clone(),
            viewer_role: kingdom.role_of(viewer),
            villager_recruit_cost: config.villager_recruit_cost,
            farm_yield_treasury: config.farm_yield.treasury_coins_per_worker,
            farm_yield_item: config.farm_yield.storehouse_item.clone(),
            farm_yield_item_amount: config.farm_yield.storehouse_amount_per_worker,
            storehouse_used: kingdom.storehouse_used(),
            storehouse_capacity: kingdom.storehouse_capacity(config),
            storehouse_upgrade_bonus: config.storehouse_upgrade_capacity,
            min_unit_cost: kingdom.cheapest_unit_cost(config).unwrap_or(0),
            status_shortages: kingdom.status_shortages(config),
            war: None,
            war_targets: Vec::new(),
            war_declare_cost: config.war_declare_cost,
            war_duration_days: config.war_duration_days,
            siege_capture_score: config.siege_capture_score,
            army_max_units: config.army_max_units,
            army_phase: None,
            army_target: None,
            town_count: 1 + kingdom.towns.len(),
            dynasty_name: if kingdom.dynasty_name.is_empty() {
                format!("House {}", kingdom.owner_alias)
            } else {
                kingdom.dynasty_name.clone()
            },
            ruler_alias: kingdom.owner_alias.clone(),
            heir: kingdom.heir.and_then(|uuid| {
                let alias = if kingdom.heir_alias.is_empty() {
                    kingdom
                        .members
                        .iter()
                        .find(|member| member.uuid == uuid)
                        .map(|member| member.alias.clone())?
                } else {
                    kingdom.heir_alias.clone()
                };
                Some(HeirView { uuid, alias })
            }),
            heir_absent_days: config.heir_absent_days,
            tax_rate: kingdom.tax_rate,
            happiness: happiness.total,
            max_tax_rate: config.max_tax_rate,
            growth_happiness_threshold: config.growth_happiness_threshold,
            growth_allowed: kingdom.growth_allowed(config),
            contracts: kingdom.contracts.clone(),
            trade_targets: Vec::new(),
            incoming_trade_offers: Vec::new(),
            outgoing_trade_offers: Vec::new(),
            trade_pacts: Vec::new(),
            fleet_size: 0,
            is_foreign: false,
            can_offer_trade: false,
            build_jobs: kingdom
                .build_jobs
                .iter()
                .map(|job| {
                    let name_key = match job.kind {
                        BuildJobKind::NewBuilding(kind) | BuildJobKind::UpgradeBuilding(kind) => {
                            kind.name_key().to_string()
                        }
                        BuildJobKind::ExpandClaim => "hud-kingdom-job-expand".to_string(),
                    };
                    BuildJobView {
                        id: job.id,
                        kind: job.kind,
                        label_key: job.label_key().to_string(),
                        name_key,
                        pos: job.pos,
                        target_level: job.target_level,
                        progress_percent: job.progress_percent(),
                        work_done: job.work_done,
                        required_work: job.required_work,
                        scaffold: job.scaffold,
                        is_expansion: matches!(job.kind, BuildJobKind::ExpandClaim),
                        target_half_extent: job.target_half_extent,
                        refund_coins: job.paid_coins
                            * u64::from(config.cancel_refund_percent.min(100))
                            / 100,
                        refund_goods: job.paid_goods
                            * u64::from(config.cancel_refund_percent.min(100))
                            / 100,
                    }
                })
                .collect(),
            builders: jobs.build,
            build_speed_percent: kingdom.build_speed_percent(config),
            town_buildings: kingdom
                .town_buildings
                .iter()
                .map(|building| {
                    let cost = kingdom.town_upgrade_cost(building, config);
                    TownBuildingView {
                        kind: building.kind,
                        name_key: building.kind.name_key().to_string(),
                        pos: building.pos,
                        level: building.level,
                        max_level: config.town_building_max_level,
                        price: building.price,
                        stock: building
                            .stock
                            .iter()
                            .map(|(item, amount)| (item.clone(), *amount))
                            .collect(),
                        staffed: building.staffed,
                        is_shop: building.kind.is_shop(),
                        next_cost_coins: cost.map(|cost| cost.0).unwrap_or(0),
                        next_cost_goods: cost.map(|cost| cost.1).unwrap_or(0),
                        upgrade_work: config.town_upgrade_work,
                    }
                })
                .collect(),
            school_level: kingdom.school_level(),
            school_students: kingdom.school_students_total(config),
            school_job_unlocks: kingdom
                .school_job_unlocks(config)
                .into_iter()
                .map(str::to_string)
                .collect(),
            learned_spells: kingdom.learned_spells.clone(),
            drama_boost_until: kingdom.drama_boost_until,
            drama_boost: config.drama_boost,
            drama_event: kingdom.drama_event.clone(),
            festival_boost_until: kingdom.festival_boost_until,
            festival_boost: config.festival_boost,
            festival_cost_coins: config.festival_cost_coins,
            expansion_cost_coins: kingdom
                .next_expansion_target(config)
                .map(|target| kingdom.expansion_cost(target, config).0)
                .unwrap_or(0),
            expansion_cost_goods: kingdom
                .next_expansion_target(config)
                .map(|target| kingdom.expansion_cost(target, config).1)
                .unwrap_or(0),
            expansion_target: kingdom.next_expansion_target(config),
            can_expand: kingdom.next_expansion_target(config).is_some()
                && !kingdom
                    .build_jobs
                    .iter()
                    .any(|job| matches!(job.kind, BuildJobKind::ExpandClaim)),
            town_needs: kingdom.town_needs(config),
            enchanted_abilities: kingdom.enchanted_abilities.clone(),
            enchant_cost_coins: config.enchant_cost_coins,
            enchant_material_item: config.enchant_material_item.clone(),
            shop_tax_percent: config.shop_tax_percent,
            scholar_workers: jobs.scholar,
            healer_workers: jobs.healer,
            mage_workers: jobs.mage,
            officer_workers: jobs.officer,
            ledger: kingdom.ledger.clone(),
            offices: kingdom.roster_offices(),
            diplomacy: Vec::new(),
            town_need_targets: kingdom.town_need_targets(config),
            realm_wars: Vec::new(),
            war_hosts: Vec::new(),
        }
    }
}

/// Client-to-server kingdom panel actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KingdomAction {
    /// Request the current kingdom view for the panel.
    Request,
    /// Request a view of the kingdom claiming a block position.
    RequestAt(Vec3<i32>),
    /// Recruit one NPC villager into the player's kingdom.
    RecruitVillager,
    /// Recruit one army unit at the barracks from the treasury.
    RecruitUnit(UnitKind),
    /// Declare war on another visible claim.
    DeclareWar(Uuid),
    /// Make peace in the kingdom's active war.
    MakePeace,
    /// Gather the army at the town hall and march on the war target claim.
    RallyArmy,
    /// Offer a trade pact to another kingdom.
    OfferTradePact(Uuid),
    /// Accept a pending trade pact offer.
    AcceptTradePact(Uuid),
    /// Cancel an active trade pact.
    CancelTradePact(Uuid),
    /// Set the kingdom heir from its members.
    SetHeir(Uuid),
    /// Hand the crown to the heir.
    Abdicate,
    /// Set the tax rate in percent.
    SetTaxRate(u32),
    /// Deliver goods for a town-hall contract.
    DeliverContract(Uuid),
    /// Found a kingdom from the panel with a chosen name.
    FoundKingdom(String),
    /// Upgrade a core kingdom building by one level.
    UpgradeBuilding(BuildingKind),
    /// Start a villager build job to expand the home claim.
    StartExpansion,
    /// Cancel an active build job and refund part of its cost.
    CancelBuildJob(Uuid),
    /// Queue a second build job to upgrade a town building on its spot.
    UpgradeTownBuilding(Vec3<i32>),
    /// Put on a short play at the drama stage.
    PutOnPlay,
    /// Hold a paid festival day at the festival grounds.
    HoldFestival,
    /// Use the enchanter on a Rare or better item in the player inventory.
    EnchantGear,
    /// Appoint a member (or the owner when None) to a kingdom office.
    AssignOffice(KingdomOffice, Option<Uuid>),
    /// Remove the holder from a kingdom office.
    UnassignOffice(KingdomOffice),
    /// Select a town need and point at its exact build spot.
    FocusNeed(TownNeedKind),
    /// Raise a war host to march on a realm portal and invade that realm.
    RaiseWarHost(String),
}

/// Reasons a kingdom claim, farm, building, or unit action can be refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimError {
    AlreadyInKingdom,
    ClaimLimitReached,
    ClaimTooClose,
    InvalidClaimSize,
    FarmsOutsideClaim,
    BuildingsOutsideClaim,
    FarmLimitReached,
    VillagerLimitReached,
    InsufficientTreasury,
    NoKingdom,
    NoClaim,
    NotOwner,
    OwnerOnly,
    LevelTooLow,
    BuildingLimitReached,
    BarracksRequired,
    UnitLimitReached,
    UnknownUnit,
    TargetAlreadyInKingdom,
    TargetUnavailable,
    InvalidName,
    OwnerCannotLeave,
    StorageUnavailable,
    AlreadyAtWar,
    NotAtWar,
    WarTargetUnavailable,
    NoUnits,
    TradeUnavailable,
    TradeOfferUnavailable,
    TradeAlreadyExists,
    TradeOfferExists,
    InvalidTaxRate,
    HeirUnavailable,
    NoHeir,
    InvalidContract,
    MissingGoods,
    CaravanUnavailable,
    InsufficientResources,
    InvalidBuilding,
    BuildingRequired,
    BuildingMaxLevel,
    KingdomFull,
    BuildJobRequired,
    NotRareGear,
    MissingMaterial,
    FestivalUnavailable,
    EnchantUnavailable,
    InvalidUpgrade,
    RealmAlreadyOwned,
    WarHostExists,
    UnknownRealm,
}

/// Cost in treasury coins to raise a realm war host.
pub const REALM_WAR_HOST_COST: u64 = 40;
/// Base troop count of a war host before the kingdom level bonus.
pub const REALM_WAR_HOST_BASE_TROOPS: u32 = 48;
/// Maximum extra troops a kingdom level adds to a new host.
pub const REALM_WAR_HOST_LEVEL_TROOPS: u32 = 12;
/// Distance a marching host moves per advance step, in blocks.
pub const REALM_WAR_MARCH_STEP: f32 = 128.0;
/// Attack power of one war host troop.
pub const REALM_WAR_ATTACK_PER_TROOP: u32 = 6;
/// Defense power of one defending host troop.
pub const REALM_WAR_DEFENDER_PER_TROOP: u32 = 4;
/// Divisor for attacker losses when a place falls.
pub const REALM_WAR_LOSS_DIVISOR: u32 = 12;
/// Divisor for attacker losses when a place holds.
pub const REALM_WAR_REPEL_DIVISOR: u32 = 8;
/// Share of realm income taken as tax, in percent.
pub const REALM_TAX_PERCENT: u32 = 20;
/// Advance steps a war host waits inside the realm to gather before it attacks.
pub const REALM_WAR_GATHER_STEPS: u32 = 2;
/// Advance steps between one claimed site and the next attempt.
pub const REALM_CLAIM_DELAY_STEPS: u32 = 2;
/// Soldiers that walk through the portal in one advance step, in order.
pub const REALM_WAR_ENTRY_PER_STEP: u32 = 6;
/// Loyalty lost by a previous owner toward the kingdom that liberated a realm.
pub const REALM_GRUDGE_LOYALTY_PENALTY: i32 = 25;
/// Loyalty a kingdom starts with toward every other kingdom.
pub const REALM_BASE_LOYALTY: i32 = 100;

/// One place inside a realm that a war host can claim. Boss arenas come
/// first, then the realm capital at the realm centre.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealmPlace {
    pub name: String,
    pub pos: Vec3<i32>,
    pub is_capital: bool,
}

/// One open player-built realm portal, as seen by a marching host.
#[derive(Clone, Debug, PartialEq)]
pub struct PortalTarget {
    pub realm: String,
    pub entry: Vec3<f32>,
    pub exit: Vec3<f32>,
}

/// What a war host is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WarHostPhase {
    /// Marching on the overworld to a realm portal.
    Marching,
    /// Inside the realm, fighting mobs and defenders and claiming places.
    InRealm,
    /// The realm is taken; the host defends its capital.
    Garrisoned,
    /// The host lost all troops.
    Defeated,
}

impl WarHostPhase {
    pub fn key(self) -> &'static str {
        match self {
            WarHostPhase::Marching => "hud-kingdom-war-host-marching",
            WarHostPhase::InRealm => "hud-kingdom-war-host-in_realm",
            WarHostPhase::Garrisoned => "hud-kingdom-war-host-garrisoned",
            WarHostPhase::Defeated => "hud-kingdom-war-host-defeated",
        }
    }
}

/// Live battle state of a realm invasion host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RealmBattleState {
    /// Host has not reached the realm yet.
    #[default]
    None,
    /// Host is fighting waves inside the realm.
    Battle,
    /// Host holds the conquered realm as its garrison.
    Holding,
    /// Host lost the battle.
    Defeated,
}

impl RealmBattleState {
    pub fn key(self) -> &'static str {
        match self {
            Self::None => "hud-kingdom-battle-none",
            Self::Battle => "hud-kingdom-battle-battle",
            Self::Holding => "hud-kingdom-battle-holding",
            Self::Defeated => "hud-kingdom-battle-defeated",
        }
    }
}

/// Tax and daily tribute a conquered realm sends to its owner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealmTributeTerms {
    pub tax_percent: u32,
    pub coins_per_day: u64,
    pub goods_item: String,
    pub goods_per_day: u64,
}

/// Daily output of a realm from its own blocks, crops and tier. Tribute is
/// taken as a share of this real production, not from a flat number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealmProduction {
    pub coins_per_day: u64,
    pub goods_item: String,
    pub goods_per_day: u64,
}

/// One named soldier (or the captain) of a war host. Soldiers keep their
/// ordinal order for the whole life of the host.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WarHostSoldier {
    pub id: Uuid,
    pub ordinal: u32,
    pub name: String,
    pub captain: bool,
    #[serde(default)]
    pub entered: bool,
    #[serde(default = "default_alive")]
    pub alive: bool,
    pub pos: Vec3<f32>,
}

fn default_alive() -> bool { true }

/// A grudge one kingdom keeps toward another after losing a realm to it.
/// It lowers the owner's loyalty toward the liberator.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealmGrudge {
    pub from_kingdom_id: Uuid,
    pub toward_kingdom_id: Uuid,
    pub realm: String,
    pub day: u64,
    pub loyalty_penalty: i32,
}

/// A war host raised by a kingdom, led by a captain. It marches to a realm
/// portal, enters the realm, claims places, and garrisons the capital on a win.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WarHost {
    pub id: Uuid,
    pub kingdom_id: Uuid,
    pub kingdom_name: String,
    pub captain: String,
    /// Realm id the host attacks.
    pub realm: String,
    pub phase: WarHostPhase,
    pub troops: u32,
    pub start_troops: u32,
    pub pos: Vec3<f32>,
    #[serde(default)]
    pub entry: Option<Vec3<f32>>,
    #[serde(default)]
    pub exit: Option<Vec3<f32>>,
    #[serde(default)]
    pub claimed: Vec<String>,
    pub day_raised: u64,
    #[serde(default)]
    pub day_conquered: Option<u64>,
    #[serde(default)]
    pub locked_warned: bool,
    #[serde(default)]
    pub last_repelled: Option<String>,
    /// Current invasion wave, 1-based once the host is inside the realm.
    #[serde(default)]
    pub wave: u32,
    /// Total waves in this invasion.
    #[serde(default)]
    pub waves_total: u32,
    /// Live battle state for the HUD and server notices.
    #[serde(default)]
    pub battle_state: RealmBattleState,
    /// Named soldiers and captain in stable order (ordinal 0 is the captain).
    #[serde(default)]
    pub soldiers: Vec<WarHostSoldier>,
    /// Advance steps left gathering inside the realm before the first attack.
    #[serde(default)]
    pub gather_steps_left: u32,
    /// Advance steps left before the current site claim resolves.
    #[serde(default)]
    pub claim_steps_left: u32,
    /// Site the host is currently working to claim.
    #[serde(default)]
    pub claiming_place: Option<String>,
}

/// Rule of a conquered realm: owner kingdom, tax, tribute, and defender.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealmControl {
    pub realm: String,
    pub owner_id: Uuid,
    pub owner_name: String,
    pub day_conquered: u64,
    pub tribute: RealmTributeTerms,
    #[serde(default)]
    pub defender_host_id: Option<Uuid>,
    #[serde(default)]
    pub claimed_places: Vec<String>,
    #[serde(default)]
    pub capital_held: bool,
    #[serde(default)]
    pub last_tribute_day: Option<u64>,
    #[serde(default)]
    pub tribute_paid_total: u64,
}

/// One realm war change for logs and player notices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RealmWarEvent {
    HostEntered {
        kingdom_id: Uuid,
        host_id: Uuid,
        realm: String,
        captain: String,
        troops: u32,
    },
    WaveArrived {
        kingdom_id: Uuid,
        host_id: Uuid,
        realm: String,
        captain: String,
        wave: u32,
        waves_total: u32,
        troops: u32,
    },
    RealmLocked {
        kingdom_id: Uuid,
        host_id: Uuid,
        realm: String,
        captain: String,
    },
    PlaceClaimed {
        kingdom_id: Uuid,
        host_id: Uuid,
        realm: String,
        place: String,
        troops: u32,
    },
    HostRepelled {
        kingdom_id: Uuid,
        host_id: Uuid,
        realm: String,
        place: String,
        troops: u32,
    },
    HostDefeated {
        kingdom_id: Uuid,
        host_id: Uuid,
        realm: String,
        captain: String,
    },
    RealmConquered {
        kingdom_id: Uuid,
        host_id: Uuid,
        realm: String,
        previous_owner_id: Option<Uuid>,
        troops: u32,
    },
    RealmLiberated {
        realm: String,
        previous_owner_id: Uuid,
        previous_owner_name: String,
        /// Kingdom that freed the realm, if a kingdom did instead of its people.
        liberator_kingdom_id: Option<Uuid>,
    },
    TributePaid {
        kingdom_id: Uuid,
        realm: String,
        coins: u64,
        goods_item: String,
        goods: u64,
    },
}

/// One site in a realm as a page shows it: who holds it and whether a host
/// is working to claim it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealmSiteView {
    pub realm: String,
    pub place: String,
    pub pos: Vec3<i32>,
    pub is_capital: bool,
    pub claimed: bool,
    pub owner_kingdom_id: Option<Uuid>,
    pub owner_name: Option<String>,
    pub contested: bool,
    pub claim_steps_left: u32,
}

/// Panel view of one ruled realm.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealmWarView {
    pub realm: String,
    pub name: String,
    pub owner_id: Uuid,
    pub owner_name: String,
    pub tax_percent: u32,
    pub tribute_coins: u64,
    pub tribute_item: String,
    pub tribute_amount: u64,
    pub tribute_paid_total: u64,
    pub defender_host_id: Option<Uuid>,
    pub defender_captain: String,
    pub defender_troops: u32,
    pub places_total: usize,
    pub places_claimed: usize,
    pub capital_held: bool,
    /// Sites held by the owner by name.
    #[serde(default)]
    pub sites_claimed: Vec<String>,
    /// Sites of this realm not yet claimed by the owner.
    #[serde(default)]
    pub sites_left: Vec<String>,
    /// Kingdom currently invading this realm, if any.
    #[serde(default)]
    pub invading_kingdom_id: Option<Uuid>,
    #[serde(default)]
    pub invading_kingdom_name: Option<String>,
    #[serde(default)]
    pub invading_phase: Option<WarHostPhase>,
    /// Daily tribute actually produced by this realm before the tax share.
    #[serde(default)]
    pub production_coins: u64,
    #[serde(default)]
    pub production_goods: u64,
}

/// Panel view of one war host.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarHostView {
    pub id: Uuid,
    pub kingdom_id: Uuid,
    pub kingdom_name: String,
    pub captain: String,
    pub realm: String,
    pub realm_name: String,
    pub phase: WarHostPhase,
    pub phase_key: String,
    pub troops: u32,
    pub start_troops: u32,
    pub claimed: usize,
    pub places: usize,
    pub pos: Vec3<i32>,
    #[serde(default)]
    pub wave: u32,
    #[serde(default)]
    pub waves_total: u32,
    #[serde(default)]
    pub battle_state: RealmBattleState,
    #[serde(default)]
    pub battle_state_key: String,
    #[serde(default)]
    pub soldiers_total: usize,
    #[serde(default)]
    pub soldiers_entered: usize,
    #[serde(default)]
    pub soldier_names: Vec<String>,
    #[serde(default)]
    pub sites_claimed: Vec<String>,
    #[serde(default)]
    pub sites_left: Vec<String>,
    #[serde(default)]
    pub target_entry: Option<[i32; 3]>,
    #[serde(default)]
    pub target_exit: Option<[i32; 3]>,
}

/// Saved realm war state: owners, tribute, and war hosts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RealmWars {
    #[serde(default)]
    pub hosts: Vec<WarHost>,
    #[serde(default)]
    pub controls: Vec<RealmControl>,
    #[serde(default)]
    pub grudges: Vec<RealmGrudge>,
}

/// Everything a UI page needs for the realm war screen: holdings, war hosts
/// and site claims. The server sends this state; another client page draws it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealmWarPageState {
    pub realms: Vec<RealmWarView>,
    pub hosts: Vec<WarHostView>,
    pub sites: Vec<RealmSiteView>,
}

/// Defense power one player adds to a realm site in a single fight step.
pub const REALM_DEFENSE_POWER_PER_PLAYER: u32 = 24;
/// Coins paid to a player who drives an invading host out of the realm.
pub const REALM_DEFENSE_REWARD_COINS: u64 = 60;
/// Coins paid for a partial defensive step while the host still fights.
pub const REALM_DEFENSE_PARTIAL_COINS: u64 = 15;
/// Number of waves in a realm invasion.
pub const REALM_WAR_WAVES: u32 = 3;
/// Fresh attackers that join the host when the next wave arrives.
pub const REALM_WAR_WAVE_REINFORCEMENTS: u32 = 12;

/// Result of a player defending a realm site against a war host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RealmDefenseOutcome {
    pub realm: String,
    pub host_id: Uuid,
    pub host_kingdom_id: Uuid,
    pub troops_left: u32,
    pub host_defeated: bool,
    pub reward_coins: u64,
}

/// Find a realm id from a command word, realm id, or display name.
pub fn realm_id_from_arg(arg: &str) -> Option<&'static str> {
    let trimmed = arg.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let underscored = lower.replace([' ', '-'], "_");
    REALMS
        .iter()
        .find(|realm| {
            realm.id.eq_ignore_ascii_case(trimmed)
                || realm.id == underscored
                || realm.name.eq_ignore_ascii_case(trimmed)
        })
        .map(|realm| realm.id)
}

/// Boss arenas and the capital of one realm.
pub fn realm_places(realm_id: &str) -> Vec<RealmPlace> {
    let Some(realm) = realm_by_id(realm_id) else {
        return Vec::new();
    };
    let mut places: Vec<RealmPlace> = Vec::new();
    for boss in BOSSES.iter().filter(|boss| boss.realm == realm.name) {
        if places.iter().any(|place| place.name == boss.arena_place) {
            continue;
        }
        places.push(RealmPlace {
            name: boss.arena_place.to_string(),
            pos: Vec3::new(boss.arena_pos[0], boss.arena_pos[1], 0),
            is_capital: false,
        });
    }
    places.push(RealmPlace {
        name: format!("{} Capital", realm.name),
        pos: Vec3::new(realm.center[0], realm.center[1], 0),
        is_capital: true,
    });
    places
}

/// Defense of one realm place from its own mobs. Kept for older callers; the
/// live battle uses `realm_place_defense` which also counts realm guards.
pub fn realm_place_mob_defense(tier: u16, is_capital: bool) -> u32 {
    if is_capital {
        16 + u32::from(tier) * 2
    } else {
        8 + u32::from(tier)
    }
}

/// Defense breakdown of one realm site. Realm mobs and the realm's own guards
/// always count. On the capital, the ruling kingdom's defenders and garrison
/// add to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealmDefenseBreakdown {
    pub mobs: u32,
    pub guards: u32,
    pub owner: u32,
    pub garrison: u32,
    pub total: u32,
}

fn realm_block_and_crop_counts(realm_id: &str) -> (u64, u64) {
    let Some(content) = crate::realm_blocks::realm_content(realm_id) else {
        return (0, 0);
    };
    (
        content.blocks.blocks.len() as u64,
        content.crops.crops.len() as u64,
    )
}

/// Mobs and guards of a realm from its tier, blocks and crops.
pub fn realm_guard_and_mob_defense(realm_id: &str, is_capital: bool) -> (u32, u32) {
    let tier = realm_by_id(realm_id).map(|realm| u32::from(realm.tier)).unwrap_or(0);
    let (blocks, crops) = realm_block_and_crop_counts(realm_id);
    let tier_factor = tier.min(100);
    let base_mobs = 6u32
        .saturating_add(tier_factor.saturating_mul(3))
        .saturating_add((crops / 4) as u32)
        .saturating_add((blocks / 300) as u32);
    let base_guards = 2u32
        .saturating_add(tier_factor.saturating_mul(2))
        .saturating_add((crops / 3) as u32);
    if is_capital {
        (
            base_mobs.saturating_add(tier_factor / 2),
            base_guards.saturating_sub(tier_factor / 2).max(4),
        )
    } else {
        (base_mobs, base_guards)
    }
}

/// Total defense of one realm site including owner defenders and a garrison
/// host on the capital.
pub fn realm_place_defense(
    realm_id: &str,
    is_capital: bool,
    owner: Option<&Kingdom>,
    defender_troops: u32,
    config: &KingdomConfig,
) -> RealmDefenseBreakdown {
    let (mobs, guards) = realm_guard_and_mob_defense(realm_id, is_capital);
    let (owner_power, garrison) = if is_capital {
        (
            owner
                .map(|kingdom| kingdom.realm_defense_power(config))
                .unwrap_or(0),
            defender_troops.saturating_mul(REALM_WAR_DEFENDER_PER_TROOP),
        )
    } else {
        (0, 0)
    };
    RealmDefenseBreakdown {
        mobs,
        guards,
        owner: owner_power,
        garrison,
        total: mobs
            .saturating_add(guards)
            .saturating_add(owner_power)
            .saturating_add(garrison),
    }
}

/// Raw daily coin and goods output of a realm from its own blocks, crops and
/// tier. A UI can show this without a kingdom config.
pub fn realm_production_counts(realm_id: &str) -> (u64, u64) {
    let tier = realm_by_id(realm_id).map(|realm| u64::from(realm.tier)).unwrap_or(0);
    let (blocks, crops) = realm_block_and_crop_counts(realm_id);
    let coins_per_day = 24u64
        .saturating_add(tier.saturating_mul(3))
        .saturating_add(blocks / 100)
        .saturating_add(crops);
    let goods_per_day = 6u64
        .saturating_add(tier / 2)
        .saturating_add(crops / 2)
        .saturating_add(blocks / 300);
    (coins_per_day, goods_per_day)
}

/// Daily production of a realm from its own blocks, crops and tier.
pub fn realm_production(realm_id: &str, config: &KingdomConfig) -> RealmProduction {
    let (coins_per_day, goods_per_day) = realm_production_counts(realm_id);
    let goods_item = if config.founding_goods_item.is_empty() {
        "common.items.log.wood".to_string()
    } else {
        config.founding_goods_item.clone()
    };
    RealmProduction {
        coins_per_day,
        goods_item,
        goods_per_day,
    }
}

/// Tax share of one realm's real daily production, as daily tribute terms.
pub fn realm_tribute_terms_for(realm_id: &str, config: &KingdomConfig) -> RealmTributeTerms {
    let production = realm_production(realm_id, config);
    let coins_per_day =
        (production.coins_per_day * u64::from(REALM_TAX_PERCENT) / 100).max(1);
    let goods_per_day =
        (production.goods_per_day * u64::from(REALM_TAX_PERCENT) / 100).max(1);
    RealmTributeTerms {
        tax_percent: REALM_TAX_PERCENT,
        coins_per_day,
        goods_item: production.goods_item,
        goods_per_day,
    }
}

/// Tax and daily tribute terms from a tier alone (legacy helper).
pub fn realm_tribute_terms(tier: u16, config: &KingdomConfig) -> RealmTributeTerms {
    let base = 20 + u64::from(tier) * 2;
    let coins_per_day = base + base * u64::from(REALM_TAX_PERCENT) / 100;
    let goods_per_day = 2 + u64::from(tier) / 8;
    let goods_item = if config.founding_goods_item.is_empty() {
        "common.items.log.wood".to_string()
    } else {
        config.founding_goods_item.clone()
    };
    RealmTributeTerms {
        tax_percent: REALM_TAX_PERCENT,
        coins_per_day,
        goods_item,
        goods_per_day,
    }
}

impl RealmWars {
    pub fn host(&self, host_id: Uuid) -> Option<&WarHost> {
        self.hosts.iter().find(|host| host.id == host_id)
    }

    pub fn host_mut(&mut self, host_id: Uuid) -> Option<&mut WarHost> {
        self.hosts.iter_mut().find(|host| host.id == host_id)
    }

    pub fn control(&self, realm: &str) -> Option<&RealmControl> {
        self.controls.iter().find(|control| control.realm == realm)
    }

    fn control_mut(&mut self, realm: &str) -> Option<&mut RealmControl> {
        self.controls.iter_mut().find(|control| control.realm == realm)
    }

    /// Troops a new host starts with at a kingdom level.
    pub fn host_troops_for(level: u32) -> u32 {
        REALM_WAR_HOST_BASE_TROOPS + level.min(REALM_WAR_HOST_LEVEL_TROOPS)
    }

    /// View of every ruled realm with owner, tax, tribute, defender, sites
    /// and the invading kingdom if one is inside.
    pub fn realm_views(&self) -> Vec<RealmWarView> {
        let mut views = Vec::new();
        for realm in REALMS.iter() {
            let Some(control) = self.control(realm.id) else {
                continue;
            };
            let defender = control
                .defender_host_id
                .and_then(|id| self.host(id))
                .or_else(|| {
                    self.hosts.iter().find(|host| {
                        host.realm == realm.id && host.phase == WarHostPhase::Garrisoned
                    })
                });
            let places = realm_places(realm.id);
            let sites_claimed = control.claimed_places.clone();
            let sites_left: Vec<String> = places
                .iter()
                .filter(|place| !sites_claimed.contains(&place.name))
                .map(|place| place.name.clone())
                .collect();
            let invader = self
                .hosts
                .iter()
                .find(|host| {
                    host.realm == realm.id
                        && matches!(host.phase, WarHostPhase::InRealm | WarHostPhase::Marching)
                });
            let (production_coins, production_goods) = realm_production_counts(realm.id);
            views.push(RealmWarView {
                realm: realm.id.to_string(),
                name: realm.name.to_string(),
                owner_id: control.owner_id,
                owner_name: control.owner_name.clone(),
                tax_percent: control.tribute.tax_percent,
                tribute_coins: control.tribute.coins_per_day,
                tribute_item: control.tribute.goods_item.clone(),
                tribute_amount: control.tribute.goods_per_day,
                tribute_paid_total: control.tribute_paid_total,
                defender_host_id: control.defender_host_id,
                defender_captain: defender
                    .map(|host| host.captain.clone())
                    .unwrap_or_default(),
                defender_troops: defender.map(|host| host.troops).unwrap_or(0),
                places_total: places.len(),
                places_claimed: sites_claimed.len(),
                capital_held: control.capital_held,
                sites_claimed,
                sites_left,
                invading_kingdom_id: invader.map(|host| host.kingdom_id),
                invading_kingdom_name: invader.map(|host| host.kingdom_name.clone()),
                invading_phase: invader.map(|host| host.phase),
                production_coins,
                production_goods,
            });
        }
        views
    }

    /// View of every war host with its named soldiers, entry progress and
    /// site claim progress.
    pub fn host_views(&self) -> Vec<WarHostView> {
        self.hosts
            .iter()
            .map(|host| {
                let realm_name = realm_by_id(&host.realm)
                    .map(|realm| realm.name)
                    .unwrap_or(host.realm.as_str());
                let places = realm_places(&host.realm);
                let sites_left: Vec<String> = places
                    .iter()
                    .filter(|place| !host.claimed.contains(&place.name))
                    .map(|place| place.name.clone())
                    .collect();
                let mut soldier_names: Vec<String> = host
                    .soldiers
                    .iter()
                    .map(|soldier| soldier.name.clone())
                    .collect();
                if soldier_names.is_empty() {
                    soldier_names.push(host.captain.clone());
                }
                WarHostView {
                    id: host.id,
                    kingdom_id: host.kingdom_id,
                    kingdom_name: host.kingdom_name.clone(),
                    captain: host.captain.clone(),
                    realm: host.realm.clone(),
                    realm_name: realm_name.to_string(),
                    phase: host.phase,
                    phase_key: host.phase.key().to_string(),
                    troops: host.troops,
                    start_troops: host.start_troops,
                    claimed: host.claimed.len(),
                    places: places.len(),
                    pos: host.pos.map(|value| value.round() as i32),
                    wave: host.wave,
                    waves_total: host.waves_total,
                    battle_state: host.battle_state,
                    battle_state_key: host.battle_state.key().to_string(),
                    soldiers_total: if host.soldiers.is_empty() {
                        1
                    } else {
                        host.soldiers.len()
                    },
                    soldiers_entered: host
                        .soldiers
                        .iter()
                        .filter(|soldier| soldier.entered)
                        .count(),
                    soldier_names,
                    sites_claimed: host.claimed.clone(),
                    sites_left,
                    target_entry: host.entry.map(|pos| [
                        pos.x.round() as i32,
                        pos.y.round() as i32,
                        pos.z.round() as i32,
                    ]),
                    target_exit: host.exit.map(|pos| [
                        pos.x.round() as i32,
                        pos.y.round() as i32,
                        pos.z.round() as i32,
                    ]),
                }
            })
            .collect()
    }

    /// View of every site in playable realms: who holds it, and whether a
    /// host is working to claim it right now.
    pub fn site_views(&self) -> Vec<RealmSiteView> {
        let mut views = Vec::new();
        for realm in REALMS.iter() {
            if !realm_has_content(realm.id) {
                continue;
            }
            let control = self.control(realm.id);
            for place in realm_places(realm.id) {
                let claiming_host = self.hosts.iter().find(|host| {
                    host.realm == realm.id
                        && matches!(host.phase, WarHostPhase::InRealm | WarHostPhase::Marching)
                });
                let claimed_by = self.hosts.iter().find(|host| {
                    host.realm == realm.id
                        && (host.phase == WarHostPhase::Garrisoned
                            || host.phase == WarHostPhase::InRealm
                            || host.phase == WarHostPhase::Marching)
                        && host.claimed.contains(&place.name)
                });
                let (claimed, owner_kingdom_id, owner_name) = if let Some(host) = claimed_by {
                    (
                        true,
                        Some(host.kingdom_id),
                        Some(host.kingdom_name.clone()),
                    )
                } else if let Some(control) = control {
                    if control.claimed_places.contains(&place.name) {
                        (
                            true,
                            Some(control.owner_id),
                            Some(control.owner_name.clone()),
                        )
                    } else {
                        (false, Some(control.owner_id), Some(control.owner_name.clone()))
                    }
                } else {
                    (false, None, None)
                };
                let contested = claiming_host.is_some_and(|host| {
                    host.phase == WarHostPhase::InRealm
                        && host.claiming_place.as_deref() == Some(place.name.as_str())
                });
                let claim_steps_left = claiming_host
                    .filter(|_| contested)
                    .map(|host| host.claim_steps_left)
                    .unwrap_or(0);
                views.push(RealmSiteView {
                    realm: realm.id.to_string(),
                    place: place.name,
                    pos: place.pos,
                    is_capital: place.is_capital,
                    claimed,
                    owner_kingdom_id,
                    owner_name,
                    contested,
                    claim_steps_left,
                });
            }
        }
        views
    }

    /// Complete state for a realm war UI page.
    pub fn page_state(&self) -> RealmWarPageState {
        RealmWarPageState {
            realms: self.realm_views(),
            hosts: self.host_views(),
            sites: self.site_views(),
        }
    }

    /// Current loyalty of one kingdom toward another. Grudges lower it.
    pub fn loyalty_toward(&self, from_kingdom_id: Uuid, toward_kingdom_id: Uuid) -> i32 {
        let penalty: i32 = self
            .grudges
            .iter()
            .filter(|grudge| {
                grudge.from_kingdom_id == from_kingdom_id
                    && grudge.toward_kingdom_id == toward_kingdom_id
            })
            .map(|grudge| grudge.loyalty_penalty)
            .sum();
        (REALM_BASE_LOYALTY - penalty).clamp(0, REALM_BASE_LOYALTY)
    }

    /// Raise a host from a kingdom claim. It starts marching toward a realm
    /// portal to the target realm.
    pub fn raise_host(
        &mut self,
        kingdom: &mut Kingdom,
        realm_id: &str,
        day: u64,
    ) -> Result<WarHost, ClaimError> {
        let Some(realm) = realm_by_id(realm_id) else {
            return Err(ClaimError::UnknownRealm);
        };
        if self
            .controls
            .iter()
            .any(|control| control.realm == realm_id && control.owner_id == kingdom.id)
        {
            return Err(ClaimError::RealmAlreadyOwned);
        }
        if self.hosts.iter().any(|host| {
            host.kingdom_id == kingdom.id
                && host.realm == realm_id
                && host.phase != WarHostPhase::Defeated
        }) {
            return Err(ClaimError::WarHostExists);
        }
        if kingdom.treasury < REALM_WAR_HOST_COST {
            return Err(ClaimError::InsufficientTreasury);
        }
        kingdom.treasury -= REALM_WAR_HOST_COST;
        let troops = Self::host_troops_for(kingdom.level);
        let captain = format!("Captain {}", kingdom.name);
        let start_pos =
            kingdom.claim.center.map(|value| value as f32) + Vec3::new(0.5, 0.5, 1.0);
        let realm_short = realm.name.split_whitespace().next().unwrap_or("Realm");
        let soldiers = Self::build_soldier_roster(troops, &captain, realm_short, start_pos);
        let host = WarHost {
            id: Uuid::new_v4(),
            kingdom_id: kingdom.id,
            kingdom_name: kingdom.name.clone(),
            captain,
            realm: realm.id.to_string(),
            phase: WarHostPhase::Marching,
            troops,
            start_troops: troops,
            pos: start_pos,
            entry: None,
            exit: None,
            claimed: Vec::new(),
            day_raised: day,
            day_conquered: None,
            locked_warned: false,
            last_repelled: None,
            wave: 0,
            waves_total: REALM_WAR_WAVES,
            battle_state: RealmBattleState::None,
            soldiers,
            gather_steps_left: 0,
            claim_steps_left: 0,
            claiming_place: None,
        };
        self.hosts.push(host.clone());
        Ok(host)
    }

    /// Build the named war host roster: ordinal 0 is the captain, the rest
    /// are named soldiers. Names are unique and the order is stable.
    pub fn build_soldier_roster(
        troops: u32,
        captain_name: &str,
        realm_short: &str,
        origin: Vec3<f32>,
    ) -> Vec<WarHostSoldier> {
        const FIRST: [&str; 12] = [
            "Bran", "Cael", "Dara", "Edda", "Fenn", "Gale", "Hale", "Ivo", "Jori", "Kest",
            "Linn", "Mira",
        ];
        const LAST: [&str; 12] = [
            "Ashford", "Brook", "Cairn", "Dale", "Ember", "Fell", "Grove", "Harrow", "Iver",
            "Kell", "Lark", "Moor",
        ];
        let total = (troops as usize).max(1);
        let mut roster = Vec::with_capacity(total);
        for index in 0..total {
            let ordinal = index as u32;
            let angle = ordinal as f32 * 0.9;
            let radius = if index == 0 { 0.0 } else { 2.5 };
            let pos = Vec3::new(
                origin.x + angle.cos() * radius,
                origin.y + angle.sin() * radius,
                origin.z,
            );
            if index == 0 {
                roster.push(WarHostSoldier {
                    id: Uuid::new_v4(),
                    ordinal,
                    name: captain_name.to_string(),
                    captain: true,
                    entered: false,
                    alive: true,
                    pos,
                });
            } else {
                let soldier_index = index - 1;
                let first = FIRST[soldier_index % FIRST.len()];
                let last = LAST[(soldier_index / FIRST.len()) % LAST.len()];
                let suffix = if soldier_index >= FIRST.len() * LAST.len() {
                    format!(" {}", ordinal)
                } else {
                    String::new()
                };
                roster.push(WarHostSoldier {
                    id: Uuid::new_v4(),
                    ordinal,
                    name: format!("{first} {last} of {realm_short}{suffix}"),
                    captain: false,
                    entered: false,
                    alive: true,
                    pos,
                });
            }
        }
        roster
    }

    fn place_soldiers_around(soldiers: &mut [WarHostSoldier], center: Vec3<f32>, only_entered: bool) {
        for soldier in soldiers.iter_mut() {
            if only_entered && !soldier.entered {
                continue;
            }
            let angle = soldier.ordinal as f32 * 0.9;
            let radius = if soldier.captain { 0.0 } else { 2.5 };
            soldier.pos = Vec3::new(
                center.x + angle.cos() * radius,
                center.y + angle.sin() * radius,
                center.z,
            );
        }
    }

    /// Fill a missing roster for hosts loaded from older saves, so they also
    /// have names and soldiers to walk into the realm.
    pub fn ensure_host_roster(host: &mut WarHost) {
        if host.soldiers.is_empty() {
            let realm_short = realm_by_id(&host.realm)
                .map(|realm| realm.name.split_whitespace().next().unwrap_or("Realm"))
                .unwrap_or("Realm");
            host.soldiers = Self::build_soldier_roster(
                host.start_troops.max(host.troops),
                &host.captain,
                realm_short,
                host.pos,
            );
            if matches!(host.phase, WarHostPhase::InRealm | WarHostPhase::Garrisoned) {
                for soldier in &mut host.soldiers {
                    soldier.entered = true;
                }
            }
        }
    }

    /// A kingdom or the realm's own people free an occupied realm. Tribute
    /// stops at once. If a kingdom did it, the previous owner keeps a grudge
    /// that lowers its loyalty toward the liberator.
    pub fn liberate_realm(
        &mut self,
        realm_id: &str,
        liberator_kingdom_id: Option<Uuid>,
        day: u64,
    ) -> Option<RealmWarEvent> {
        let control = self
            .controls
            .iter()
            .find(|control| control.realm == realm_id)
            .cloned()?;
        self.controls.retain(|control| control.realm != realm_id);
        for host in &mut self.hosts {
            if host.realm == realm_id
                && host.kingdom_id == control.owner_id
                && host.phase != WarHostPhase::Defeated
            {
                host.phase = WarHostPhase::Defeated;
                host.troops = 0;
                host.battle_state = RealmBattleState::Defeated;
            }
        }
        if let Some(liberator) = liberator_kingdom_id {
            if liberator != control.owner_id {
                self.grudges.push(RealmGrudge {
                    from_kingdom_id: control.owner_id,
                    toward_kingdom_id: liberator,
                    realm: realm_id.to_string(),
                    day,
                    loyalty_penalty: REALM_GRUDGE_LOYALTY_PENALTY,
                });
            }
        }
        Some(RealmWarEvent::RealmLiberated {
            realm: realm_id.to_string(),
            previous_owner_id: control.owner_id,
            previous_owner_name: control.owner_name,
            liberator_kingdom_id,
        })
    }

    /// A player fights an invading host inside a realm site. The player's
    /// defense power kills host troops; driving the host to zero defeats it
    /// and pays the full reward, while a partial step pays a smaller reward.
    /// Returns `None` when no hostile host is currently fighting in the realm.
    pub fn defend_realm_site(
        &mut self,
        realm_id: &str,
        power: u32,
    ) -> Option<RealmDefenseOutcome> {
        let index = self.hosts.iter().position(|host| {
            host.realm == realm_id && host.phase == WarHostPhase::InRealm && host.troops > 0
        })?;
        let host = &mut self.hosts[index];
        let losses = (power.max(1) / REALM_WAR_ATTACK_PER_TROOP).max(1);
        host.troops = host.troops.saturating_sub(losses);
        let host_defeated = host.troops == 0;
        if host_defeated {
            host.phase = WarHostPhase::Defeated;
            host.battle_state = RealmBattleState::Defeated;
            host.last_repelled = Some("realm defenders".to_string());
        } else {
            host.battle_state = RealmBattleState::Battle;
            host.last_repelled = Some("realm defenders".to_string());
        }
        Some(RealmDefenseOutcome {
            realm: host.realm.clone(),
            host_id: host.id,
            host_kingdom_id: host.kingdom_id,
            troops_left: host.troops,
            host_defeated,
            reward_coins: if host_defeated {
                REALM_DEFENSE_REWARD_COINS
            } else {
                REALM_DEFENSE_PARTIAL_COINS
            },
        })
    }

    /// Hearthwake's own people push back against a kingdom that took their
    /// realm. Each step spends `power` against the occupying garrison. When the
    /// garrison falls to zero (or there is no garrison host left), the realm is
    /// liberated and becomes unclaimed again so its people rule themselves.
    pub fn hearthwake_uprising(&mut self, day: u64, power: u32) -> Option<RealmWarEvent> {
        let _ = day;
        let (owner_id, owner_name) = self
            .controls
            .iter()
            .find(|control| control.realm == "hearthwake_reach")
            .map(|control| (control.owner_id, control.owner_name.clone()))?;
        let defender_idx = self.hosts.iter().position(|host| {
            host.realm == "hearthwake_reach"
                && host.kingdom_id == owner_id
                && host.phase != WarHostPhase::Defeated
                && (host.phase == WarHostPhase::Garrisoned
                    || host.battle_state == RealmBattleState::Holding)
        });
        let mut liberated = defender_idx.is_none();
        if let Some(idx) = defender_idx {
            let host = &mut self.hosts[idx];
            let losses = (power.max(1) / REALM_WAR_ATTACK_PER_TROOP).max(1);
            host.troops = host.troops.saturating_sub(losses);
            host.last_repelled = Some("Hearthwake people".to_string());
            if host.troops == 0 {
                host.phase = WarHostPhase::Defeated;
                host.battle_state = RealmBattleState::Defeated;
                liberated = true;
            } else {
                host.battle_state = RealmBattleState::Battle;
            }
        }
        if liberated {
            self.controls.retain(|control| control.realm != "hearthwake_reach");
            Some(RealmWarEvent::RealmLiberated {
                realm: "hearthwake_reach".to_string(),
                previous_owner_id: owner_id,
                previous_owner_name: owner_name,
                liberator_kingdom_id: None,
            })
        } else {
            None
        }
    }

    /// Advance every marching and fighting host by one step. Marching hosts
    /// walk to the open portal of their realm; hosts in a realm fight the next
    /// unclaimed place, then the capital. Returns events for logs and notices.
    pub fn advance(
        &mut self,
        day: u64,
        portals: &[PortalTarget],
        kingdoms: &[Kingdom],
        config: &KingdomConfig,
    ) -> Vec<RealmWarEvent> {
        let mut events = Vec::new();
        let host_ids: Vec<Uuid> = self
            .hosts
            .iter()
            .filter(|host| matches!(host.phase, WarHostPhase::Marching | WarHostPhase::InRealm))
            .map(|host| host.id)
            .collect();
        for host_id in host_ids {
            let Some(host) = self.host(host_id).cloned() else {
                continue;
            };
            if !kingdoms
                .iter()
                .any(|kingdom| kingdom.id == host.kingdom_id)
            {
                let mut host = host;
                host.phase = WarHostPhase::Defeated;
                host.troops = 0;
                host.battle_state = RealmBattleState::Defeated;
                if let Some(stored) = self.host_mut(host_id) {
                    *stored = host;
                }
                continue;
            }
            match host.phase {
                WarHostPhase::Marching => {
                    let Some(portal) = portals.iter().find(|portal| portal.realm == host.realm)
                    else {
                        // A coming soon realm has no open portal. Warn once so
                        // the owner knows why the host waits at home.
                        if !realm_has_content(&host.realm) && !host.locked_warned {
                            let mut host = host;
                            host.locked_warned = true;
                            events.push(RealmWarEvent::RealmLocked {
                                kingdom_id: host.kingdom_id,
                                host_id: host.id,
                                realm: host.realm.clone(),
                                captain: host.captain.clone(),
                            });
                            if let Some(stored) = self.host_mut(host_id) {
                                *stored = host;
                            }
                        }
                        continue;
                    };
                    let mut host = host;
                    Self::ensure_host_roster(&mut host);
                    host.entry = Some(portal.entry);
                    host.exit = Some(portal.exit);
                    let delta = portal.entry - host.pos;
                    let distance = delta.magnitude();
                    if distance > REALM_WAR_MARCH_STEP {
                        host.pos += delta.normalized() * REALM_WAR_MARCH_STEP;
                        Self::place_soldiers_around(&mut host.soldiers, host.pos, false);
                        if let Some(stored) = self.host_mut(host_id) {
                            *stored = host;
                        }
                        continue;
                    }
                    host.pos = portal.entry;
                    if !realm_has_content(&host.realm) {
                        if !host.locked_warned {
                            host.locked_warned = true;
                            events.push(RealmWarEvent::RealmLocked {
                                kingdom_id: host.kingdom_id,
                                host_id: host.id,
                                realm: host.realm.clone(),
                                captain: host.captain.clone(),
                            });
                        }
                        if let Some(stored) = self.host_mut(host_id) {
                            *stored = host;
                        }
                        continue;
                    }
                    // The host waits at the portal and the soldiers walk
                    // through it in ordinal order, a few per step.
                    Self::place_soldiers_around(&mut host.soldiers, portal.entry, false);
                    let next_ordinal = host
                        .soldiers
                        .iter()
                        .filter(|soldier| soldier.entered)
                        .count() as u32;
                    let mut entering = 0u32;
                    for soldier in &mut host.soldiers {
                        if soldier.entered || soldier.ordinal < next_ordinal {
                            continue;
                        }
                        if entering >= REALM_WAR_ENTRY_PER_STEP {
                            break;
                        }
                        soldier.entered = true;
                        let angle = soldier.ordinal as f32 * 0.9;
                        let radius = if soldier.captain { 0.0 } else { 2.5 };
                        soldier.pos = Vec3::new(
                            portal.exit.x + angle.cos() * radius,
                            portal.exit.y + angle.sin() * radius,
                            portal.exit.z,
                        );
                        entering += 1;
                    }
                    let all_entered = host.soldiers.iter().all(|soldier| soldier.entered);
                    if !all_entered {
                        if let Some(stored) = self.host_mut(host_id) {
                            *stored = host;
                        }
                        continue;
                    }
                    host.phase = WarHostPhase::InRealm;
                    host.pos = portal.exit;
                    host.waves_total = REALM_WAR_WAVES;
                    host.wave = 1;
                    host.battle_state = RealmBattleState::Battle;
                    host.gather_steps_left = REALM_WAR_GATHER_STEPS;
                    host.claiming_place = None;
                    host.claim_steps_left = 0;
                    events.push(RealmWarEvent::HostEntered {
                        kingdom_id: host.kingdom_id,
                        host_id: host.id,
                        realm: host.realm.clone(),
                        captain: host.captain.clone(),
                        troops: host.troops,
                    });
                    events.push(RealmWarEvent::WaveArrived {
                        kingdom_id: host.kingdom_id,
                        host_id: host.id,
                        realm: host.realm.clone(),
                        captain: host.captain.clone(),
                        wave: host.wave,
                        waves_total: host.waves_total,
                        troops: host.troops,
                    });
                    if let Some(stored) = self.host_mut(host_id) {
                        *stored = host;
                    }
                }
                WarHostPhase::InRealm => {
                    let mut host = host;
                    let Some(realm) = realm_by_id(&host.realm) else {
                        host.phase = WarHostPhase::Defeated;
                        host.troops = 0;
                        host.battle_state = RealmBattleState::Defeated;
                        if let Some(stored) = self.host_mut(host_id) {
                            *stored = host;
                        }
                        continue;
                    };
                    let places = realm_places(&host.realm);
                    let next = places
                        .iter()
                        .find(|place| !host.claimed.contains(&place.name))
                        .cloned();
                    let Some(place) = next else {
                        host.phase = WarHostPhase::Garrisoned;
                        host.battle_state = RealmBattleState::Holding;
                        host.claiming_place = None;
                        host.claim_steps_left = 0;
                        if let Some(stored) = self.host_mut(host_id) {
                            *stored = host;
                        }
                        continue;
                    };
                    // Gather inside the realm before the first attack.
                    if host.gather_steps_left > 0 {
                        host.gather_steps_left = host.gather_steps_left.saturating_sub(1);
                        Self::place_soldiers_around(&mut host.soldiers, host.pos, true);
                        if let Some(stored) = self.host_mut(host_id) {
                            *stored = host;
                        }
                        continue;
                    }
                    // Work on one site at a time, with a delay per claim.
                    if host.claiming_place.as_deref() != Some(place.name.as_str()) {
                        host.claiming_place = Some(place.name.clone());
                        host.claim_steps_left = REALM_CLAIM_DELAY_STEPS;
                        host.pos = Vec3::new(
                            place.pos.x as f32 + 0.5,
                            place.pos.y as f32 + 0.5,
                            host.pos.z,
                        );
                        if let Some(stored) = self.host_mut(host_id) {
                            *stored = host;
                        }
                        continue;
                    }
                    if host.claim_steps_left > 0 {
                        host.claim_steps_left = host.claim_steps_left.saturating_sub(1);
                        if let Some(stored) = self.host_mut(host_id) {
                            *stored = host;
                        }
                        continue;
                    }
                    host.pos = Vec3::new(
                        place.pos.x as f32 + 0.5,
                        place.pos.y as f32 + 0.5,
                        host.pos.z,
                    );
                    Self::place_soldiers_around(&mut host.soldiers, host.pos, true);
                    let control_before = self.control(&host.realm).cloned();
                    let owner_kingdom = control_before.as_ref().and_then(|control| {
                        kingdoms
                            .iter()
                            .find(|kingdom| kingdom.id == control.owner_id)
                    });
                    let defender_troops = control_before
                        .as_ref()
                        .and_then(|control| {
                            control
                                .defender_host_id
                                .and_then(|id| self.host(id))
                                .filter(|defender| defender.phase == WarHostPhase::Garrisoned)
                                .map(|defender| defender.troops)
                        })
                        .unwrap_or(0);
                    let defense = realm_place_defense(
                        &host.realm,
                        place.is_capital,
                        owner_kingdom,
                        defender_troops,
                        config,
                    )
                    .total;
                    let attack = host.troops.saturating_mul(REALM_WAR_ATTACK_PER_TROOP);
                    if attack > defense {
                        let losses = defense / REALM_WAR_LOSS_DIVISOR + 1;
                        host.troops = host.troops.saturating_sub(losses);
                        host.claimed.push(place.name.clone());
                        host.last_repelled = None;
                        host.claiming_place = None;
                        host.claim_steps_left = 0;
                        host.pos = Vec3::new(
                            place.pos.x as f32 + 0.5,
                            place.pos.y as f32 + 0.5,
                            host.pos.z,
                        );
                        events.push(RealmWarEvent::PlaceClaimed {
                            kingdom_id: host.kingdom_id,
                            host_id: host.id,
                            realm: host.realm.clone(),
                            place: place.name.clone(),
                            troops: host.troops,
                        });
                        if !place.is_capital && host.wave < host.waves_total {
                            host.wave += 1;
                            host.troops = host.troops
                                .saturating_add(REALM_WAR_WAVE_REINFORCEMENTS);
                            host.battle_state = RealmBattleState::Battle;
                            events.push(RealmWarEvent::WaveArrived {
                                kingdom_id: host.kingdom_id,
                                host_id: host.id,
                                realm: host.realm.clone(),
                                captain: host.captain.clone(),
                                wave: host.wave,
                                waves_total: host.waves_total,
                                troops: host.troops,
                            });
                        }
                        if place.is_capital {
                            let previous_owner_id = control_before
                                .as_ref()
                                .map(|control| control.owner_id);
                            if let Some(old_defender_id) = control_before
                                .as_ref()
                                .and_then(|control| control.defender_host_id)
                            {
                                if old_defender_id != host.id {
                                    if let Some(old_defender) = self.host_mut(old_defender_id) {
                                        if old_defender.kingdom_id != host.kingdom_id
                                            && old_defender.phase == WarHostPhase::Garrisoned
                                        {
                                            old_defender.phase = WarHostPhase::Defeated;
                                            old_defender.troops = 0;
                                            old_defender.battle_state = RealmBattleState::Defeated;
                                            events.push(RealmWarEvent::HostDefeated {
                                                kingdom_id: old_defender.kingdom_id,
                                                host_id: old_defender.id,
                                                realm: old_defender.realm.clone(),
                                                captain: old_defender.captain.clone(),
                                            });
                                        }
                                    }
                                }
                            }
                            let tribute = realm_tribute_terms_for(&host.realm, config);
                            let control = RealmControl {
                                realm: host.realm.clone(),
                                owner_id: host.kingdom_id,
                                owner_name: host.kingdom_name.clone(),
                                day_conquered: day,
                                tribute,
                                defender_host_id: if host.troops > 0 {
                                    Some(host.id)
                                } else {
                                    None
                                },
                                claimed_places: host.claimed.clone(),
                                capital_held: true,
                                last_tribute_day: Some(day),
                                tribute_paid_total: 0,
                            };
                            self.controls.retain(|existing| existing.realm != host.realm);
                            self.controls.push(control);
                            host.phase = if host.troops > 0 {
                                WarHostPhase::Garrisoned
                            } else {
                                WarHostPhase::Defeated
                            };
                            host.battle_state = if host.troops > 0 {
                                RealmBattleState::Holding
                            } else {
                                RealmBattleState::Defeated
                            };
                            host.day_conquered = Some(day);
                            events.push(RealmWarEvent::RealmConquered {
                                kingdom_id: host.kingdom_id,
                                host_id: host.id,
                                realm: host.realm.clone(),
                                previous_owner_id,
                                troops: host.troops,
                            });
                            if host.troops == 0 {
                                events.push(RealmWarEvent::HostDefeated {
                                    kingdom_id: host.kingdom_id,
                                    host_id: host.id,
                                    realm: host.realm.clone(),
                                    captain: host.captain.clone(),
                                });
                            }
                        }
                    } else {
                        let losses = (defense.saturating_sub(attack)
                            / REALM_WAR_REPEL_DIVISOR)
                            .max(1);
                        host.troops = host.troops.saturating_sub(losses);
                        let first_repel =
                            host.last_repelled.as_deref() != Some(place.name.as_str());
                        host.last_repelled = Some(place.name.clone());
                        if first_repel || host.troops == 0 {
                            events.push(RealmWarEvent::HostRepelled {
                                kingdom_id: host.kingdom_id,
                                host_id: host.id,
                                realm: host.realm.clone(),
                                place: place.name.clone(),
                                troops: host.troops,
                            });
                        }
                        if host.troops == 0 {
                            host.phase = WarHostPhase::Defeated;
                            host.battle_state = RealmBattleState::Defeated;
                            events.push(RealmWarEvent::HostDefeated {
                                kingdom_id: host.kingdom_id,
                                host_id: host.id,
                                realm: host.realm.clone(),
                                captain: host.captain.clone(),
                            });
                            let host_realm = host.realm.clone();
                            let host_id_value = host.id;
                            if let Some(control) = self.control_mut(&host_realm) {
                                if control.defender_host_id == Some(host_id_value) {
                                    control.defender_host_id = None;
                                }
                            }
                        }
                    }
                    if let Some(stored) = self.host_mut(host_id) {
                        *stored = host;
                    }
                }
                _ => {}
            }
        }
        events
    }

    /// Remove all realm war state of a kingdom that left the game. Its realm
    /// controls are released and its living hosts are defeated. Returns the
    /// ids of hosts that changed to Defeated.
    pub fn remove_kingdom(&mut self, kingdom_id: Uuid) -> Vec<Uuid> {
        let mut defeated = Vec::new();
        for host in &mut self.hosts {
            if host.kingdom_id == kingdom_id && host.phase != WarHostPhase::Defeated {
                host.phase = WarHostPhase::Defeated;
                host.troops = 0;
                host.battle_state = RealmBattleState::Defeated;
                defeated.push(host.id);
            }
        }
        self.controls
            .retain(|control| control.owner_id != kingdom_id);
        defeated
    }

    /// Pay one day of tribute from every ruled realm to its owner kingdom,
    /// taken from the realm's real daily production. Coins go to the treasury.
    /// Goods go to the storehouse up to free space.
    pub fn collect_tribute(
        &mut self,
        day: u64,
        kingdoms: &mut [Kingdom],
        config: &KingdomConfig,
    ) -> Vec<RealmWarEvent> {
        let mut events = Vec::new();
        for control in &mut self.controls {
            if control.last_tribute_day == Some(day) {
                continue;
            }
            let tax_percent = control.tribute.tax_percent.max(1);
            let production = realm_production(&control.realm, config);
            let coins = (production.coins_per_day * u64::from(tax_percent) / 100).max(1);
            let goods_want =
                (production.goods_per_day * u64::from(tax_percent) / 100).max(1);
            let goods_item = if production.goods_item.is_empty() {
                control.tribute.goods_item.clone()
            } else {
                production.goods_item
            };
            control.tribute = RealmTributeTerms {
                tax_percent,
                coins_per_day: coins,
                goods_item: goods_item.clone(),
                goods_per_day: goods_want,
            };
            let Some(kingdom) = kingdoms
                .iter_mut()
                .find(|kingdom| kingdom.id == control.owner_id)
            else {
                continue;
            };
            kingdom.treasury = kingdom.treasury.saturating_add(coins);
            let free = kingdom.storehouse_space_left(config);
            let goods = goods_want.min(free);
            if goods > 0 && !goods_item.is_empty() {
                let entry = kingdom.storehouse.entry(goods_item.clone()).or_default();
                *entry = entry.saturating_add(goods);
            }
            control.last_tribute_day = Some(day);
            control.tribute_paid_total = control.tribute_paid_total.saturating_add(coins);
            events.push(RealmWarEvent::TributePaid {
                kingdom_id: control.owner_id,
                realm: control.realm.clone(),
                coins,
                goods_item,
                goods,
            });
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn test_config() -> KingdomConfig { KingdomConfig::default() }

    fn test_kingdom(owner: Uuid) -> Kingdom {
        Kingdom::new(
            Uuid::new_v4(),
            "Test Kingdom".to_string(),
            owner,
            "Owner".to_string(),
            LandClaim::new(Vec3::new(0, 0, 64), 24),
            10,
        )
    }

    #[test]
    fn land_claim_is_a_square_with_expected_bounds() {
        let claim = LandClaim::new(Vec3::new(100, -50, 20), 8);
        assert_eq!(claim.min_xy(), Vec2::new(92, -58));
        assert_eq!(claim.max_xy(), Vec2::new(108, -42));
        assert_eq!(claim.side_length(), 17);
        assert!(claim.contains(Vec3::new(92, -58, -100)));
        assert!(claim.contains(Vec3::new(108, -42, 500)));
        assert!(!claim.contains(Vec3::new(91, -50, 20)));
        assert!(!claim.contains(Vec3::new(100, -41, 20)));
    }

    #[test]
    fn claim_distance_is_the_gap_between_square_edges() {
        let a = LandClaim::new(Vec3::new(0, 0, 64), 24);
        let b = LandClaim::new(Vec3::new(40, 0, 64), 24);
        // Center distance 40, halves 24 + 24 => overlap; gap clamps to 0.
        assert_eq!(a.gap_between(&b), 0);
        let c = LandClaim::new(Vec3::new(65, 0, 64), 24);
        // Center distance 65, halves 48 => 17 block gap.
        assert_eq!(a.gap_between(&c), 17);
        assert_eq!(a.gap_between(&a), 0);
    }

    #[test]
    fn claim_extent_is_clamped_to_configured_limits() {
        let config = test_config();
        assert_eq!(config.clamp_claim_extent(1), 8);
        assert_eq!(config.clamp_claim_extent(24), 24);
        assert_eq!(config.clamp_claim_extent(500), 48);
        assert_eq!(config.validate(), Ok(()));
        assert_eq!(config.units.len(), 3);
        for kind in UnitKind::ALL {
            let unit = config.unit_config(kind).unwrap();
            assert!(unit.cost > 0 && unit.upkeep > 0);
            assert!(unit.attack > 0 && unit.defense > 0 && unit.health > 0);
        }
    }

    #[test]
    fn owner_and_officers_can_build_members_and_outsiders_cannot() {
        let owner = Uuid::new_v4();
        let officer = Uuid::new_v4();
        let member = Uuid::new_v4();
        let outsider = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        assert!(kingdom.add_member(officer, "Officer".to_string()));
        assert!(kingdom.add_member(member, "Member".to_string()));
        assert!(kingdom.promote_officer(officer));
        assert!(kingdom.can_build(owner));
        assert!(kingdom.can_build(officer));
        assert!(!kingdom.can_build(member));
        assert!(!kingdom.can_build(outsider));
        assert_eq!(kingdom.role_of(member), Some(KingdomRole::Member));
        assert!(kingdom.demote_officer(officer));
        assert!(!kingdom.can_build(officer));
        assert!(kingdom.remove_member(member));
        assert!(!kingdom.is_member(member));
    }

    #[test]
    fn farm_yield_requires_villagers_and_pays_treasury_and_storehouse() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        kingdom.farms = vec![Vec3::new(1, 1, 64), Vec3::new(2, 2, 64), Vec3::new(3, 3, 64)];
        kingdom.villagers = 2;
        let report = kingdom.apply_daily_yield(11, &config).unwrap();
        assert_eq!(report.day, 11);
        assert_eq!(report.villagers_grown, 1);
        assert_eq!(report.worked_farms, 3);
        assert_eq!(report.treasury_gained, 30);
        assert_eq!(report.storehouse_gained, 6);
        assert_eq!(kingdom.treasury, 30);
        assert_eq!(kingdom.villagers, 3);
        assert_eq!(
            kingdom
                .storehouse
                .get(&config.farm_yield.storehouse_item)
                .copied(),
            Some(6)
        );
        assert_eq!(kingdom.level, 1);
    }

    #[test]
    fn villagers_grow_over_time_to_capacity_and_cap() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        // No farms or Town Hall: no capacity, no growth.
        assert_eq!(kingdom.villager_capacity(&config), 0);
        assert_eq!(kingdom.apply_daily_yield(11, &config), None);
        assert_eq!(kingdom.villagers, 0);

        // Two farms give a capacity of two villagers.
        kingdom.farms = vec![Vec3::new(1, 1, 64), Vec3::new(2, 2, 64)];
        assert_eq!(kingdom.villager_capacity(&config), 2);
        let first = kingdom.apply_daily_yield(12, &config).unwrap();
        assert_eq!(first.villagers_grown, 1);
        assert_eq!(kingdom.villagers, 1);
        let second = kingdom.apply_daily_yield(13, &config).unwrap();
        assert_eq!(second.villagers_grown, 1);
        assert_eq!(kingdom.villagers, 2);
        // Further days do not grow past the claim capacity.
        let capped = kingdom.apply_daily_yield(14, &config).unwrap();
        assert_eq!(capped.villagers_grown, 0);
        assert_eq!(kingdom.villagers, 2);

        // A Town Hall adds villager capacity.
        kingdom.capital = Some(Vec3::new(0, 0, 64));
        assert_eq!(kingdom.villager_capacity(&config), 4);

        // Many farms and a Town Hall still obey the global claim cap.
        kingdom.farms = (0..20).map(|i| Vec3::new(i, 0, 64)).collect();
        assert_eq!(kingdom.villager_capacity(&config), config.max_villagers);
        for day in 15..40 {
            kingdom.apply_daily_yield(day, &config);
        }
        assert_eq!(kingdom.villagers, config.max_villagers);
    }

    #[test]
    fn water_carriers_and_haulers_take_extra_villagers() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        kingdom.farms = vec![Vec3::new(1, 1, 64)];
        kingdom.capital = Some(Vec3::new(0, 0, 64));
        // Capacity is 3 (1 farm + 2 Town Hall), start with 3 villagers so all
        // three job types are filled.
        kingdom.villagers = 3;
        assert_eq!(kingdom.job_counts(&config), (1, 2, 0));
        let report = kingdom.apply_daily_yield(11, &config).unwrap();
        assert_eq!(report.worked_farms, 1);
        assert_eq!(report.water_carriers, 2);
        assert_eq!(report.haulers, 0);
        // 1 farm worker * 2 carrots + 2 water carriers * 1 = 4.
        assert_eq!(report.storehouse_gained, 4);

        kingdom.villagers = 6;
        kingdom.farms = vec![Vec3::new(1, 1, 64)];
        assert_eq!(kingdom.job_counts(&config), (1, 2, 3));
        let report = kingdom.apply_daily_yield(12, &config).unwrap();
        assert_eq!(report.haulers, 3);
        assert_eq!(report.storehouse_gained, 2 + 2 + 3);
    }

    #[test]
    fn farm_yield_runs_once_per_day_and_skips_without_villagers() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        kingdom.farms = vec![Vec3::new(1, 1, 64)];
        // One farm grows one villager on the first day, who then works it.
        let first = kingdom.apply_daily_yield(11, &config).unwrap();
        assert_eq!(first.villagers_grown, 1);
        assert_eq!(first.worked_farms, 1);
        assert_eq!(kingdom.treasury, 10);
        assert_eq!(kingdom.villagers, 1);
        // Same day cannot pay twice.
        assert_eq!(kingdom.apply_daily_yield(11, &config), None);
        assert_eq!(kingdom.treasury, 10);
        // Next day pays again without extra growth.
        let second = kingdom.apply_daily_yield(12, &config).unwrap();
        assert_eq!(second.villagers_grown, 0);
        assert_eq!(kingdom.treasury, 20);
    }

    #[test]
    fn treasury_income_raises_level() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        kingdom.treasury = config.level_treasury_step * 2 + 5;
        assert!(kingdom.recompute_level(&config));
        assert_eq!(kingdom.level, 3);
        assert!(!kingdom.recompute_level(&config));
    }

    #[test]
    fn town_hall_and_enough_villagers_raise_level_to_two() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        // Villagers alone do not make a town.
        kingdom.villagers = config.town_villagers;
        assert_eq!(kingdom.recompute_level(&config), false);
        assert_eq!(kingdom.level, 1);

        // A Town Hall with too few villagers is still level 1.
        kingdom.capital = Some(Vec3::new(0, 0, 64));
        kingdom.villagers = config.town_villagers - 1;
        assert_eq!(kingdom.recompute_level(&config), false);
        assert_eq!(kingdom.level, 1);
        assert!(!kingdom.is_town(&config));

        // Two farms plus a Town Hall hold four villagers; growth raises the
        // level to town and writes a level-up log line.
        let mut kingdom = test_kingdom(owner);
        kingdom.capital = Some(Vec3::new(0, 0, 64));
        kingdom.farms = vec![Vec3::new(1, 1, 64), Vec3::new(2, 2, 64)];
        kingdom.villagers = 2;
        let day_one = kingdom.apply_daily_yield(11, &config).unwrap();
        assert!(!day_one.leveled_up);
        assert_eq!(kingdom.level, 1);
        let day_two = kingdom.apply_daily_yield(12, &config).unwrap();
        assert!(day_two.leveled_up);
        assert_eq!(kingdom.level, 2);
        assert!(kingdom.is_town(&config));
        assert!(
            kingdom
                .log
                .iter()
                .any(|entry| entry.kind == KingdomLogKind::LevelUp && entry.detail == "2")
        );
    }

    #[test]
    fn unit_cost_upkeep_and_desertion() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        let militia = config.unit_config(UnitKind::Militia).unwrap().clone();
        let archer = config.unit_config(UnitKind::Archer).unwrap().clone();
        assert_eq!(militia.kind, UnitKind::Militia);
        assert_eq!(archer.kind, UnitKind::Archer);
        assert_ne!(militia.cost, archer.cost);
        assert_eq!(kingdom.daily_upkeep(&config), 0);
        kingdom.units = vec![UnitKind::Militia, UnitKind::Archer];
        assert_eq!(
            kingdom.daily_upkeep(&config),
            militia.upkeep + archer.upkeep
        );
        kingdom.treasury = 10;
        let report = kingdom.apply_daily_yield(11, &config).unwrap();
        assert_eq!(report.upkeep_paid, 4);
        assert_eq!(report.units_deserted, 0);
        assert_eq!(kingdom.treasury, 6);
        assert_eq!(kingdom.units.len(), 2);
        // Day 12 pays 4, leaving 2. Day 13 pays the militia and the archer
        // deserts when the treasury cannot cover its upkeep.
        let report = kingdom.apply_daily_yield(12, &config).unwrap();
        assert_eq!(report.upkeep_paid, 4);
        assert_eq!(kingdom.treasury, 2);
        let report = kingdom.apply_daily_yield(13, &config).unwrap();
        assert_eq!(report.upkeep_paid, 2);
        assert_eq!(report.units_deserted, 1);
        assert_eq!(kingdom.treasury, 0);
        assert_eq!(kingdom.units, vec![UnitKind::Militia]);
    }

    #[test]
    fn storehouse_capacity_grows_with_upgrade_and_yield_is_clamped() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        assert_eq!(kingdom.storehouse_capacity(&config), config.base_store_capacity);
        assert_eq!(kingdom.storehouse_used(), 0);
        kingdom.farms = vec![Vec3::new(1, 1, 64)];
        kingdom.villagers = 1;
        kingdom.storehouse.insert(
            config.farm_yield.storehouse_item.clone(),
            config.base_store_capacity - 1,
        );
        // Daily yield is clamped to the one free storage slot.
        let report = kingdom.apply_daily_yield(11, &config).unwrap();
        assert_eq!(report.storehouse_gained, 1);
        assert_eq!(kingdom.storehouse_used(), config.base_store_capacity);
        assert_eq!(kingdom.storehouse_space_left(&config), 0);
        // Full storage blocks further gains.
        let report = kingdom.apply_daily_yield(12, &config).unwrap();
        assert_eq!(report.storehouse_gained, 0);
        // The Storehouse Upgrade adds its configured bonus capacity.
        kingdom.storehouse_upgrade = Some(Vec3::new(0, 0, 64));
        assert_eq!(
            kingdom.storehouse_capacity(&config),
            config.base_store_capacity + config.storehouse_upgrade_capacity
        );
        let report = kingdom.apply_daily_yield(13, &config).unwrap();
        assert_eq!(report.storehouse_gained, 2);
        let view = KingdomView::from_kingdom(&kingdom, &config, owner);
        assert_eq!(view.storehouse_used, config.base_store_capacity + 2);
        assert_eq!(view.storehouse_capacity, config.base_store_capacity + config.storehouse_upgrade_capacity);
    }

    #[test]
    fn status_shortages_report_villagers_treasury_and_upkeep() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        // Empty claim with no farms: villagers are short.
        let shortages = kingdom.status_shortages(&config);
        assert!(shortages.contains(&KingdomShortage::Villagers));
        assert!(shortages.contains(&KingdomShortage::Treasury));
        assert!(!shortages.contains(&KingdomShortage::Upkeep));

        // A staffed claim, enough treasury, and no units: nothing is short.
        kingdom.farms = vec![Vec3::new(1, 1, 64)];
        kingdom.villagers = 1;
        kingdom.treasury = config.level_treasury_step;
        assert!(kingdom.status_shortages(&config).is_empty());

        // Units can create an upkeep shortage even when treasury is positive.
        kingdom.units = vec![UnitKind::Knight];
        kingdom.treasury = 2;
        let shortages = kingdom.status_shortages(&config);
        assert!(shortages.contains(&KingdomShortage::Upkeep));
        assert!(shortages.contains(&KingdomShortage::Treasury));
        let view = KingdomView::from_kingdom(&kingdom, &config, owner);
        assert!(view.status_shortages.contains(&KingdomShortage::Upkeep));
        assert_eq!(view.min_unit_cost, config.unit_config(UnitKind::Militia).unwrap().cost);
    }

    #[test]
    fn live_unit_stats_use_the_panel_numbers() {
        let config = test_config();
        for kind in UnitKind::ALL {
            let unit = config.unit_config(kind).unwrap();
            let live_hit = UNIT_BASE_HIT_DAMAGE * unit_damage_modifier(unit.attack);
            assert!((live_hit - unit.attack as f32).abs() < 0.001);
            let scaled_hit = 8.0 * unit_damage_modifier_for_hit(unit.attack, 8.0);
            assert!((scaled_hit - unit.attack as f32).abs() < 0.001);
            let armor = unit_armor_reduction(unit.defense);
            assert!(armor > 0.0 && armor < 1.0);
            assert!((armor - unit.defense as f32 / (60.0 + unit.defense as f32)).abs() < 0.0001);
        }
        // The default ability is a 1.0 damage slash; extraction returns it.
        let default_hit = primary_ability_hit_damage(&CharacterAbility::default());
        assert_eq!(default_hit, Some(1.0));
        assert_eq!(unit_damage_modifier_for_hit(4, 0.0), unit_damage_modifier(4));
    }

    #[test]
    fn log_entries_are_recorded_and_bounded() {
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        assert_eq!(kingdom.log.len(), 1);
        assert_eq!(kingdom.log[0].kind, KingdomLogKind::Founded);
        kingdom.push_log(11, KingdomLogKind::CapitalSet, "1,2,64".to_string());
        kingdom.push_log(12, KingdomLogKind::UnitRecruited, "militia".to_string());
        kingdom.push_log(13, KingdomLogKind::ClaimAttacked, "Raider".to_string());
        assert_eq!(kingdom.log.len(), 4);
        assert_eq!(kingdom.log[1].kind, KingdomLogKind::CapitalSet);
        assert_eq!(kingdom.log[3].detail, "Raider");
        for i in 0..KINGDOM_LOG_LIMIT + 10 {
            kingdom.push_log(20 + i as u64, KingdomLogKind::ClaimAttacked, "x".to_string());
        }
        assert_eq!(kingdom.log.len(), KINGDOM_LOG_LIMIT);
    }

    #[test]
    fn enchant_abilities_have_real_combat_effects() {
        assert_eq!(EnchantAbility::ALL.len(), 3);
        for ability in EnchantAbility::ALL {
            assert_eq!(EnchantAbility::from_name(ability.name()), Some(ability));
            assert!(ability.healing_on_hit() > 0.0 || ability.energy_on_hit() > 0.0);
        }
        assert!(EnchantAbility::FireWard.damage_reduction_percent() > 0);
        assert!(EnchantAbility::FireWard.healing_on_hit() > 0.0);
        assert!(EnchantAbility::SwiftStep.energy_on_hit() > 0.0);
        assert!(EnchantAbility::ManaSurge.energy_on_hit() > EnchantAbility::SwiftStep.energy_on_hit());
    }

    #[test]
    fn school_roles_take_jobs_and_act_daily_and_in_raids() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        kingdom.capital = Some(Vec3::new(0, 0, 64));
        kingdom.villagers = 8;
        kingdom.town_buildings.push(TownBuilding {
            kind: TownBuildingKind::School,
            pos: Vec3::new(1, 0, 64),
            level: 2,
            price: 0,
            stock: BTreeMap::new(),
            staffed: false,
            last_magic_week: 0,
            completed_day: 10,
        });
        let jobs = kingdom.job_assignment(&config);
        assert_eq!(jobs.scholar, 1);
        assert_eq!(jobs.healer, 0);
        assert_eq!(kingdom.school_job_unlocks(&config), vec!["student", "scholar"]);
        kingdom.town_buildings[0].level = 3;
        let jobs = kingdom.job_assignment(&config);
        assert_eq!((jobs.scholar, jobs.healer, jobs.mage, jobs.officer), (1, 1, 1, 1));
        assert!(kingdom.school_job_unlocks(&config).contains(&"officer"));
        assert_eq!(kingdom.role_for_new_villager(0, &config), Some(VillagerRole::Scholar));
        assert_eq!(kingdom.role_for_new_villager(1, &config), Some(VillagerRole::Healer));
        assert_eq!(kingdom.role_for_new_villager(2, &config), Some(VillagerRole::Mage));
        assert_eq!(kingdom.role_for_new_villager(3, &config), Some(VillagerRole::Officer));
        assert!(VillagerRole::Scholar.entity_config(&config).contains("merchant"));
        assert!(VillagerRole::Officer.entity_config(&config).contains("captain"));
        let report = kingdom.apply_daily_yield(11, &config).unwrap();
        assert_eq!(report.scholars, 1);
        assert_eq!(report.healers, 1);
        assert_eq!(report.mages, 1);
        assert_eq!(report.officers, 1);
        assert_eq!(report.role_coins, config.scholar_coins_per_day);
        assert_eq!(report.guard_raised, config.officer_guard_bonus);
        assert_eq!(report.spell_casts, 0);
        kingdom.learned_spells = vec![config.magic_class_spell.clone()];
        let raid = kingdom.role_raid_actions(&config);
        assert_eq!(raid.spell_casts, 1);
        assert_eq!(raid.mage_damage, config.mage_raid_damage);
        assert_eq!(raid.healed, config.healer_heal_per_day * 2);
        assert_eq!(raid.guards_raised, config.officer_guard_bonus);
    }

    #[test]
    fn town_need_targets_point_at_free_build_spots() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        kingdom.capital = Some(Vec3::new(0, 0, 64));
        let targets = kingdom.town_need_targets(&config);
        assert!(targets.iter().any(|target| target.need == TownNeedKind::FoodLow));
        assert!(targets.iter().any(|target| target.need == TownNeedKind::NoDefence));
        for target in &targets {
            assert!(kingdom.claim.contains(target.pos));
            assert!(!kingdom.contains_structure_at(target.pos));
            assert!(!target.item_id.is_empty());
            assert!(!target.name_key.is_empty());
        }
        let food = targets
            .iter()
            .find(|target| target.need == TownNeedKind::FoodLow)
            .unwrap()
            .clone();
        kingdom.farms.push(food.pos);
        let again = kingdom.town_need_targets(&config);
        let food_again = again
            .iter()
            .find(|target| target.need == TownNeedKind::FoodLow)
            .unwrap();
        assert_ne!(food_again.pos, food.pos);
        assert!(!kingdom.farms.contains(&food_again.pos));
    }

    #[test]
    fn ledger_offices_and_diplomacy_state_track_actions() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let member = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        assert!(kingdom.add_member(member, "Member".to_string()));
        kingdom.capital = Some(Vec3::new(0, 0, 64));
        kingdom.farms = vec![Vec3::new(1, 1, 64)];
        kingdom.villagers = 2;
        let base_max_units = kingdom.max_units(&config);
        let base_speed = kingdom.build_speed_percent(&config);
        assert_eq!(kingdom.assign_office(KingdomOffice::Steward, owner).as_deref(), Some("Owner"));
        assert_eq!(kingdom.assign_office(KingdomOffice::Captain, member).as_deref(), Some("Member"));
        assert_eq!(kingdom.assign_office(KingdomOffice::Scholar, owner).as_deref(), Some("Owner"));
        assert_eq!(kingdom.assign_office(KingdomOffice::Steward, Uuid::new_v4()), None);
        assert!(kingdom.office_holder_alias(KingdomOffice::Captain).is_some());
        assert_eq!(kingdom.max_units(&config), base_max_units + config.captain_unit_bonus);
        assert_eq!(
            kingdom.build_speed_percent(&config),
            base_speed + config.scholar_build_bonus_percent
        );
        let roster = kingdom.roster_offices();
        assert_eq!(roster.len(), 3);
        assert!(roster.iter().all(|line| !line.unlock_key.is_empty()));
        assert!(!roster.iter().any(|line| line.holder_alias.is_empty()));
        let report = kingdom.apply_daily_yield(11, &config).unwrap();
        assert!(report.ledger_in > 0);
        assert_eq!(kingdom.ledger.len(), 1);
        assert_eq!(kingdom.ledger[0].day, 11);
        assert_eq!(kingdom.ledger[0].coins_in, report.ledger_in);
        assert_eq!(kingdom.ledger[0].coins_out, report.ledger_out);
        assert_eq!(DiplomacyState::from_flags(false, false), DiplomacyState::Peace);
        assert_eq!(DiplomacyState::from_flags(true, false), DiplomacyState::Trade);
        assert_eq!(DiplomacyState::from_flags(true, true), DiplomacyState::War);
        assert_eq!(DiplomacyState::War.key(), "hud-kingdom-diplomacy-war");
    }

    #[test]
    fn scaffold_block_and_building_levels_change_in_world() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        assert_ne!(TownBuildingKind::scaffold_block(), TownBuildingKind::GrainFarm.block());
        assert_eq!(
            TownBuildingKind::GrainFarm.block_for_level(1),
            TownBuildingKind::GrainFarm.block()
        );
        assert_ne!(
            TownBuildingKind::GrainFarm.block_for_level(1),
            TownBuildingKind::GrainFarm.block_for_level(2)
        );
        assert_ne!(
            TownBuildingKind::GrainFarm.block_for_level(2),
            TownBuildingKind::GrainFarm.block_for_level(3)
        );
        assert_eq!(
            TownBuildingKind::from_block(TownBuildingKind::GrainFarm.block_for_level(2)),
            Some(TownBuildingKind::GrainFarm)
        );
        assert_eq!(
            TownBuildingKind::from_block(TownBuildingKind::GrainFarm.block_for_level(3)),
            Some(TownBuildingKind::GrainFarm)
        );
        let pos = Vec3::new(2, 2, 64);
        kingdom.villagers = 2;
        kingdom.build_jobs.push(BuildJob {
            id: Uuid::new_v4(),
            kind: BuildJobKind::NewBuilding(TownBuildingKind::GrainFarm),
            pos,
            target_level: 0,
            target_half_extent: 0,
            required_work: 1,
            work_done: 0,
            paid_coins: 0,
            paid_goods: 0,
            started_day: 10,
            scaffold: true,
        });
        kingdom.apply_daily_yield(11, &config).unwrap();
        assert!(kingdom.town_building_at(pos).is_some());
        let changes = kingdom.take_world_block_changes();
        assert_eq!(changes, vec![(pos, TownBuildingKind::GrainFarm.block_for_level(1))]);
        assert!(kingdom.take_world_block_changes().is_empty());
        kingdom.build_jobs.push(BuildJob {
            id: Uuid::new_v4(),
            kind: BuildJobKind::UpgradeBuilding(TownBuildingKind::GrainFarm),
            pos,
            target_level: 2,
            target_half_extent: 0,
            required_work: 1,
            work_done: 0,
            paid_coins: 0,
            paid_goods: 0,
            started_day: 11,
            scaffold: true,
        });
        kingdom.apply_daily_yield(12, &config).unwrap();
        assert_eq!(kingdom.town_building_at(pos).unwrap().level, 2);
        let changes = kingdom.take_world_block_changes();
        assert_eq!(changes, vec![(pos, TownBuildingKind::GrainFarm.block_for_level(2))]);
    }

    pub(super) fn realm_test_portal(realm: &str, entry: Vec3<f32>, exit: Vec3<f32>) -> PortalTarget {
        PortalTarget {
            realm: realm.to_string(),
            entry,
            exit,
        }
    }

    #[test]
    fn player_defends_realm_site_for_partial_and_full_reward() {
        let mut wars = RealmWars::default();
        let host_id = Uuid::new_v4();
        wars.hosts.push(WarHost {
            id: host_id,
            kingdom_id: Uuid::new_v4(),
            kingdom_name: "Raiders".to_string(),
            captain: "Captain".to_string(),
            realm: "hearthwake_reach".to_string(),
            phase: WarHostPhase::InRealm,
            troops: 8,
            start_troops: 8,
            pos: Vec3::new(100.0, 80.0, 65.0),
            entry: None,
            exit: None,
            claimed: Vec::new(),
            day_raised: 1,
            day_conquered: None,
            locked_warned: false,
            last_repelled: None,
            wave: 1,
            waves_total: REALM_WAR_WAVES,
            battle_state: RealmBattleState::Battle,
            soldiers: Vec::new(),
            gather_steps_left: 0,
            claim_steps_left: 0,
            claiming_place: None,
        });
        assert!(wars.defend_realm_site("broken_throne", 24).is_none());
        let first = wars
            .defend_realm_site("hearthwake_reach", REALM_DEFENSE_POWER_PER_PLAYER)
            .expect("first defense step");
        assert_eq!(first.host_id, host_id);
        assert_eq!(first.troops_left, 4);
        assert!(!first.host_defeated);
        assert_eq!(first.reward_coins, REALM_DEFENSE_PARTIAL_COINS);
        assert_eq!(wars.hosts[0].phase, WarHostPhase::InRealm);
        let second = wars
            .defend_realm_site("hearthwake_reach", REALM_DEFENSE_POWER_PER_PLAYER)
            .expect("second defense step");
        assert_eq!(second.troops_left, 0);
        assert!(second.host_defeated);
        assert_eq!(second.reward_coins, REALM_DEFENSE_REWARD_COINS);
        assert_eq!(wars.hosts[0].phase, WarHostPhase::Defeated);
        assert!(wars.defend_realm_site("hearthwake_reach", 24).is_none());
    }

    #[test]
    fn realm_invasion_headless_two_kingdoms_save_reload() {
        let config = test_config();
        assert!(realm_has_content("hearthwake_reach"));
        assert!(!realm_has_content("broken_throne"));
        assert_eq!(realm_id_from_arg("Hearthwake Reach"), Some("hearthwake_reach"));
        assert_eq!(
            realm_id_from_arg("cinderfall_marches"),
            Some("cinderfall_marches")
        );
        assert_eq!(realm_id_from_arg(""), None);
        let places = realm_places("hearthwake_reach");
        assert!(places.len() >= 3);
        assert!(places.last().unwrap().is_capital);
        assert!(places.iter().filter(|p| !p.is_capital).all(|p| !p.name.is_empty()));

        // Two kingdoms, one realm.
        let owner_a = Uuid::new_v4();
        let owner_b = Uuid::new_v4();
        let mut a = Kingdom::new(
            Uuid::new_v4(),
            "Kingdom A".to_string(),
            owner_a,
            "Alice".to_string(),
            LandClaim::new(Vec3::new(0, 0, 64), 24),
            1,
        );
        a.treasury = 500;
        a.capital = Some(Vec3::new(0, 0, 64));
        let mut b = Kingdom::new(
            Uuid::new_v4(),
            "Kingdom B".to_string(),
            owner_b,
            "Bob".to_string(),
            LandClaim::new(Vec3::new(500, 0, 64), 24),
            1,
        );
        b.treasury = 500;
        b.capital = Some(Vec3::new(500, 0, 64));
        let mut kingdoms = vec![a, b];
        let mut wars = RealmWars::default();
        let portal_a = realm_test_portal(
            "hearthwake_reach",
            Vec3::new(10.5, 0.5, 65.0),
            Vec3::new(104.5, 96.5, 65.0),
        );
        let portal_b = realm_test_portal(
            "hearthwake_reach",
            Vec3::new(510.5, 0.5, 65.0),
            Vec3::new(104.5, 96.5, 65.0),
        );
        let portals = vec![portal_a, portal_b];

        // Kingdom A raises a host, marches to a player-built portal, and enters.
        let host_a = wars
            .raise_host(&mut kingdoms[0], "hearthwake_reach", 1)
            .unwrap();
        assert_eq!(kingdoms[0].treasury, 500 - REALM_WAR_HOST_COST);
        assert_eq!(host_a.phase, WarHostPhase::Marching);
        assert_eq!(host_a.troops, RealmWars::host_troops_for(1));
        assert_eq!(
            wars.raise_host(&mut kingdoms[0], "hearthwake_reach", 1),
            Err(ClaimError::WarHostExists)
        );
        let mut events = Vec::new();
        let mut entered = false;
        for _ in 0..200 {
            for event in wars.advance(1, &portals, &kingdoms, &config) {
                if matches!(event, RealmWarEvent::HostEntered { kingdom_id, .. }
                    if kingdom_id == host_a.kingdom_id)
                {
                    entered = true;
                }
                events.push(event);
            }
            if entered && wars.control("hearthwake_reach").is_some() {
                break;
            }
        }
        assert!(entered, "host must enter the open portal");
        let control = wars
            .control("hearthwake_reach")
            .cloned()
            .expect("realm control");
        assert_eq!(control.owner_id, host_a.kingdom_id);
        assert_eq!(control.owner_name, "Kingdom A");
        assert_eq!(control.tribute, realm_tribute_terms_for("hearthwake_reach", &config));
        assert_eq!(control.tribute.tax_percent, REALM_TAX_PERCENT);
        assert!(control.tribute.coins_per_day > 0 && control.tribute.goods_per_day > 0);
        assert_eq!(control.defender_host_id, Some(host_a.id));
        assert!(control.capital_held);
        assert_eq!(control.claimed_places.len(), places.len());
        assert!(events.iter().any(|event| matches!(event,
            RealmWarEvent::RealmConquered { previous_owner_id: None, kingdom_id, .. }
                if *kingdom_id == host_a.kingdom_id)));
        let garrison = wars.host(host_a.id).unwrap();
        assert_eq!(garrison.phase, WarHostPhase::Garrisoned);
        assert!(garrison.troops > 0 && garrison.troops <= host_a.start_troops + REALM_WAR_WAVES * REALM_WAR_WAVE_REINFORCEMENTS);

        // Tribute arrives the next day: coins and goods go to the owner.
        let treasury_before = kingdoms[0].treasury;
        let goods_before = *kingdoms[0]
            .storehouse
            .get(&control.tribute.goods_item)
            .unwrap_or(&0);
        let tribute_events = wars.collect_tribute(2, &mut kingdoms, &config);
        assert!(tribute_events.iter().any(|event| matches!(event,
            RealmWarEvent::TributePaid { coins, goods, .. }
                if *coins == control.tribute.coins_per_day && *goods > 0)));
        assert_eq!(
            kingdoms[0].treasury,
            treasury_before + control.tribute.coins_per_day
        );
        assert_eq!(
            *kingdoms[0]
                .storehouse
                .get(&control.tribute.goods_item)
                .unwrap_or(&0),
            goods_before + control.tribute.goods_per_day
        );
        let paid_total = wars.control("hearthwake_reach").unwrap().tribute_paid_total;
        assert_eq!(paid_total, control.tribute.coins_per_day);
        assert!(wars.collect_tribute(2, &mut kingdoms, &config).is_empty());
        // The owner cannot raise a host against its own realm.
        assert_eq!(
            wars.raise_host(&mut kingdoms[0], "hearthwake_reach", 2),
            Err(ClaimError::RealmAlreadyOwned)
        );

        // Kingdom B attacks later. The owner loses it when the capital falls.
        let host_b = wars
            .raise_host(&mut kingdoms[1], "hearthwake_reach", 2)
            .unwrap();
        let mut owner_changed = false;
        for _ in 0..200 {
            for event in wars.advance(2, &portals, &kingdoms, &config) {
                if let RealmWarEvent::RealmConquered {
                    previous_owner_id,
                    kingdom_id,
                    ..
                } = &event
                {
                    if *kingdom_id == host_b.kingdom_id
                        && *previous_owner_id == Some(host_a.kingdom_id)
                    {
                        owner_changed = true;
                    }
                }
            }
            if owner_changed {
                break;
            }
        }
        assert!(owner_changed, "second kingdom must take the realm");
        let control = wars.control("hearthwake_reach").expect("realm control");
        assert_eq!(control.owner_id, host_b.kingdom_id);
        assert_eq!(control.owner_name, "Kingdom B");
        assert_eq!(control.defender_host_id, Some(host_b.id));
        assert_eq!(wars.host(host_a.id).unwrap().phase, WarHostPhase::Defeated);
        assert_eq!(wars.host(host_a.id).unwrap().troops, 0);
        let garrison_b = wars.host(host_b.id).unwrap();
        assert_eq!(garrison_b.phase, WarHostPhase::Garrisoned);
        assert!(garrison_b.troops > 0, "attacker must keep a surviving host");
        let surviving_b = garrison_b.troops;

        // B collects tribute the next day.
        let treasury_b_before = kingdoms[1].treasury;
        assert!(!wars.collect_tribute(3, &mut kingdoms, &config).is_empty());
        assert!(kingdoms[1].treasury > treasury_b_before);

        // Save and reload keep the owner, tribute, and surviving host.
        let encoded = ron::ser::to_string(&wars).unwrap();
        let loaded: RealmWars = ron::from_str(&encoded).unwrap();
        assert_eq!(loaded, wars);
        let control = loaded.control("hearthwake_reach").unwrap();
        assert_eq!(control.owner_id, host_b.kingdom_id);
        assert_eq!(control.owner_name, "Kingdom B");
        assert_eq!(control.tribute, realm_tribute_terms_for("hearthwake_reach", &config));
        assert_eq!(control.last_tribute_day, Some(3));
        assert!(control.tribute_paid_total >= control.tribute.coins_per_day);
        let loaded_host = loaded.host(host_b.id).unwrap();
        assert_eq!(loaded_host.phase, WarHostPhase::Garrisoned);
        assert_eq!(loaded_host.troops, surviving_b);
        let view = loaded
            .realm_views()
            .into_iter()
            .find(|view| view.realm == "hearthwake_reach")
            .unwrap();
        assert_eq!(view.owner_name, "Kingdom B");
        assert_eq!(view.defender_troops, surviving_b);
        assert_eq!(view.places_claimed, places.len());
    }

    #[test]
    fn realm_host_does_not_enter_coming_soon_realm() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = Kingdom::new(
            Uuid::new_v4(),
            "Kingdom A".to_string(),
            owner,
            "Alice".to_string(),
            LandClaim::new(Vec3::new(0, 0, 64), 24),
            1,
        );
        kingdom.treasury = 500;
        let mut wars = RealmWars::default();
        assert_eq!(
            wars.raise_host(&mut kingdom, "not_a_realm", 1),
            Err(ClaimError::UnknownRealm)
        );
        assert!(!realm_has_content("broken_throne"));
        let host = wars
            .raise_host(&mut kingdom, "broken_throne", 1)
            .unwrap();
        let portal = realm_test_portal(
            "broken_throne",
            Vec3::new(10.5, 0.5, 65.0),
            Vec3::new(272.5, 224.5, 65.0),
        );
        let kingdoms = vec![kingdom];
        let mut events = Vec::new();
        for _ in 0..20 {
            events.extend(wars.advance(1, &[portal.clone()], &kingdoms, &config));
        }
        let stored = wars.host(host.id).unwrap();
        assert_eq!(stored.phase, WarHostPhase::Marching);
        assert!(stored.locked_warned);
        assert!(wars.controls.is_empty(), "a coming soon realm cannot be conquered");
        assert!(wars.host_views().iter().all(|view| view.phase == WarHostPhase::Marching));
        let locked = events
            .iter()
            .filter(|event| matches!(event, RealmWarEvent::RealmLocked { .. }))
            .count();
        assert_eq!(locked, 1);
        assert!(!events.iter().any(|event| matches!(
            event,
            RealmWarEvent::HostEntered { .. } | RealmWarEvent::RealmConquered { .. }
        )));

        // Without any open portal the host still warns once, and never enters.
        let mut no_portal = RealmWars::default();
        let mut lone = Kingdom::new(
            Uuid::new_v4(),
            "Kingdom B".to_string(),
            Uuid::new_v4(),
            "Bob".to_string(),
            LandClaim::new(Vec3::new(500, 0, 64), 24),
            1,
        );
        lone.treasury = 500;
        let lone_host = no_portal.raise_host(&mut lone, "broken_throne", 1).unwrap();
        let lone_kingdoms = vec![lone];
        let mut lock_events = 0;
        for _ in 0..5 {
            lock_events += no_portal
                .advance(1, &[], &lone_kingdoms, &config)
                .iter()
                .filter(|event| matches!(event, RealmWarEvent::RealmLocked { .. }))
                .count();
        }
        assert_eq!(lock_events, 1);
        assert_eq!(no_portal.host(lone_host.id).unwrap().phase, WarHostPhase::Marching);
        assert!(no_portal.controls.is_empty());
    }

    #[test]
    fn realm_owner_keeps_realm_when_attacker_fails() {
        let config = test_config();
        let owner_a = Uuid::new_v4();
        let owner_b = Uuid::new_v4();
        let mut a = Kingdom::new(
            Uuid::new_v4(),
            "Kingdom A".to_string(),
            owner_a,
            "Alice".to_string(),
            LandClaim::new(Vec3::new(0, 0, 64), 24),
            1,
        );
        a.treasury = 500;
        a.capital = Some(Vec3::new(0, 0, 64));
        let mut b = Kingdom::new(
            Uuid::new_v4(),
            "Kingdom B".to_string(),
            owner_b,
            "Bob".to_string(),
            LandClaim::new(Vec3::new(500, 0, 64), 24),
            1,
        );
        b.treasury = 500;
        b.capital = Some(Vec3::new(500, 0, 64));
        let mut kingdoms = vec![a, b];
        let mut wars = RealmWars::default();
        let portal_a = realm_test_portal(
            "hearthwake_reach",
            Vec3::new(10.5, 0.5, 65.0),
            Vec3::new(104.5, 96.5, 65.0),
        );
        let portal_b = realm_test_portal(
            "hearthwake_reach",
            Vec3::new(510.5, 0.5, 65.0),
            Vec3::new(104.5, 96.5, 65.0),
        );
        let portals = vec![portal_a, portal_b];
        let host_a = wars
            .raise_host(&mut kingdoms[0], "hearthwake_reach", 1)
            .unwrap();
        for _ in 0..200 {
            wars.advance(1, &portals, &kingdoms, &config);
            if wars.control("hearthwake_reach").is_some() {
                break;
            }
        }
        assert_eq!(
            wars.control("hearthwake_reach").unwrap().defender_host_id,
            Some(host_a.id)
        );
        // Make the owner too strong for a fresh enemy host to defeat.
        kingdoms[0].level = 200;
        let host_b = wars
            .raise_host(&mut kingdoms[1], "hearthwake_reach", 2)
            .unwrap();
        let mut conquered = false;
        for _ in 0..200 {
            for event in wars.advance(2, &portals, &kingdoms, &config) {
                if matches!(event, RealmWarEvent::RealmConquered { .. }) {
                    conquered = true;
                }
            }
            if wars.host(host_b.id).unwrap().phase == WarHostPhase::Defeated {
                break;
            }
        }
        assert!(!conquered, "a failed attack must not change the owner");
        assert_eq!(wars.host(host_b.id).unwrap().phase, WarHostPhase::Defeated);
        assert_eq!(wars.host(host_b.id).unwrap().troops, 0);
        let control = wars.control("hearthwake_reach").unwrap();
        assert_eq!(control.owner_id, host_a.kingdom_id);
        assert_eq!(control.defender_host_id, Some(host_a.id));
        let garrison = wars.host(host_a.id).unwrap();
        assert_eq!(garrison.phase, WarHostPhase::Garrisoned);
        assert!(garrison.troops > 0);
    }

    #[test]
    fn realm_invasion_arrives_in_waves_loss_and_retake_path() {
        let config = test_config();
        let mut a = Kingdom::new(
            Uuid::new_v4(),
            "Kingdom A".to_string(),
            Uuid::new_v4(),
            "Alice".to_string(),
            LandClaim::new(Vec3::new(0, 0, 64), 24),
            1,
        );
        a.treasury = 500;
        a.capital = Some(Vec3::new(0, 0, 64));
        let mut b = Kingdom::new(
            Uuid::new_v4(),
            "Kingdom B".to_string(),
            Uuid::new_v4(),
            "Bob".to_string(),
            LandClaim::new(Vec3::new(500, 0, 64), 24),
            1,
        );
        b.treasury = 500;
        b.capital = Some(Vec3::new(500, 0, 64));
        let mut kingdoms = vec![a, b];
        let mut wars = RealmWars::default();
        let portals = vec![
            realm_test_portal(
                "hearthwake_reach",
                Vec3::new(10.5, 0.5, 65.0),
                Vec3::new(104.5, 96.5, 65.0),
            ),
            realm_test_portal(
                "hearthwake_reach",
                Vec3::new(510.5, 0.5, 65.0),
                Vec3::new(104.5, 96.5, 65.0),
            ),
        ];
        // A takes the realm. The invasion must arrive in three waves and end
        // in Holding battle state.
        let host_a = wars
            .raise_host(&mut kingdoms[0], "hearthwake_reach", 1)
            .unwrap();
        assert_eq!(host_a.battle_state, RealmBattleState::None);
        assert_eq!(host_a.waves_total, REALM_WAR_WAVES);
        let mut waves_seen = Vec::new();
        let mut battle_seen = false;
        for _ in 0..200 {
            for event in wars.advance(1, &portals, &kingdoms, &config) {
                if let RealmWarEvent::WaveArrived { wave, .. } = event {
                    waves_seen.push(wave);
                }
            }
            if let Some(host) = wars.host(host_a.id) {
                if host.phase == WarHostPhase::InRealm {
                    battle_seen = true;
                    assert_eq!(host.battle_state, RealmBattleState::Battle);
                }
            }
            if wars.control("hearthwake_reach").is_some() {
                break;
            }
        }
        assert!(battle_seen, "host shows a live battle state in the realm");
        assert_eq!(waves_seen, vec![1, 2, 3], "three waves arrive in order");
        assert_eq!(wars.control("hearthwake_reach").unwrap().owner_id, host_a.kingdom_id);
        let garrison_a = wars.host(host_a.id).unwrap().clone();
        assert_eq!(garrison_a.phase, WarHostPhase::Garrisoned);
        assert_eq!(garrison_a.wave, REALM_WAR_WAVES);
        assert_eq!(garrison_a.battle_state, RealmBattleState::Holding);

        // B invades the owned realm and conquers it: A loses the realm.
        kingdoms[0].level = 1;
        wars.host_mut(host_a.id).unwrap().troops = 1;
        let host_b = wars
            .raise_host(&mut kingdoms[1], "hearthwake_reach", 2)
            .unwrap();
        let mut b_conquered = false;
        let mut b_prev = None;
        for _ in 0..200 {
            for event in wars.advance(2, &portals, &kingdoms, &config) {
                if let RealmWarEvent::RealmConquered {
                    kingdom_id,
                    previous_owner_id,
                    ..
                } = event
                {
                    if kingdom_id == host_b.kingdom_id {
                        b_conquered = true;
                        b_prev = previous_owner_id;
                    }
                }
            }
            if wars.host(host_b.id).unwrap().phase != WarHostPhase::InRealm
                && wars.host(host_b.id).unwrap().phase != WarHostPhase::Marching
            {
                break;
            }
        }
        assert!(b_conquered, "B must take the owned realm");
        assert_eq!(b_prev, Some(host_a.kingdom_id), "A loses the realm");
        let control = wars.control("hearthwake_reach").unwrap();
        assert_eq!(control.owner_id, host_b.kingdom_id);
        assert_eq!(wars.host(host_a.id).unwrap().phase, WarHostPhase::Defeated);

        // A raises a new host and retakes its lost realm.
        let retake = wars
            .raise_host(&mut kingdoms[0], "hearthwake_reach", 3)
            .expect("a kingdom can retake a realm it lost");
        wars.host_mut(host_b.id).unwrap().troops = 1;
        let mut a_retook = false;
        let mut a_prev = None;
        for _ in 0..200 {
            for event in wars.advance(3, &portals, &kingdoms, &config) {
                if let RealmWarEvent::RealmConquered {
                    kingdom_id,
                    previous_owner_id,
                    ..
                } = event
                {
                    if kingdom_id == retake.kingdom_id {
                        a_retook = true;
                        a_prev = previous_owner_id;
                    }
                }
            }
            if wars.host(retake.id).unwrap().phase != WarHostPhase::InRealm
                && wars.host(retake.id).unwrap().phase != WarHostPhase::Marching
            {
                break;
            }
        }
        assert!(a_retook, "A must be able to retake the realm");
        assert_eq!(a_prev, Some(host_b.kingdom_id), "B loses the realm");
        assert_eq!(wars.control("hearthwake_reach").unwrap().owner_id, retake.kingdom_id);
        assert_eq!(wars.host(retake.id).unwrap().battle_state, RealmBattleState::Holding);
    }
}


#[cfg(test)]
mod round7_hearthwake_retake_tests {
    use super::*;
    use super::tests::{realm_test_portal, test_config};

    #[test]
    fn hearthwake_people_retake_realm_from_occupier() {
        let mut wars = RealmWars::default();
        let owner_id = Uuid::new_v4();
        let host_id = Uuid::new_v4();
        wars.controls.push(RealmControl {
            realm: "hearthwake_reach".to_string(),
            owner_id,
            owner_name: "Invaders".to_string(),
            day_conquered: 3,
            tribute: RealmTributeTerms {
                tax_percent: REALM_TAX_PERCENT,
                coins_per_day: 10,
                goods_item: "common.items.realm.bars.hearthwake_emberbark_iron_bar".to_string(),
                goods_per_day: 2,
            },
            defender_host_id: Some(host_id),
            claimed_places: vec!["Hearthwake Capital".to_string()],
            capital_held: true,
            last_tribute_day: None,
            tribute_paid_total: 0,
        });
        wars.hosts.push(WarHost {
            id: host_id,
            kingdom_id: owner_id,
            kingdom_name: "Invaders".to_string(),
            captain: "Captain Invaders".to_string(),
            realm: "hearthwake_reach".to_string(),
            phase: WarHostPhase::Garrisoned,
            troops: 8,
            start_troops: 8,
            pos: Vec3::new(104.0, 96.0, 65.0),
            entry: None,
            exit: None,
            claimed: vec!["Hearthwake Capital".to_string()],
            day_raised: 1,
            day_conquered: Some(3),
            locked_warned: false,
            last_repelled: None,
            wave: REALM_WAR_WAVES,
            waves_total: REALM_WAR_WAVES,
            battle_state: RealmBattleState::Holding,
            soldiers: Vec::new(),
            gather_steps_left: 0,
            claim_steps_left: 0,
            claiming_place: None,
        });
        // First push weakens the garrison but does not yet free the realm.
        let mut push = 16;
        let mut events = Vec::new();
        for _ in 0..20 {
            if let Some(event) = wars.hearthwake_uprising(5, push) {
                events.push(event);
                break;
            }
            push += 8;
        }
        assert!(events.iter().any(|event| matches!(event, RealmWarEvent::RealmLiberated { previous_owner_id, .. } if *previous_owner_id == owner_id)));
        assert!(wars.control("hearthwake_reach").is_none(), "realm returns to its people");
        assert_eq!(wars.host(host_id).unwrap().phase, WarHostPhase::Defeated);
        assert_eq!(wars.host(host_id).unwrap().battle_state, RealmBattleState::Defeated);
        assert_eq!(wars.host(host_id).unwrap().last_repelled.as_deref(), Some("Hearthwake people"));
        assert!(wars.hearthwake_uprising(6, 100).is_none(), "no occupier left");
    }

    fn round2_kingdom(name: &str, level: u64, x: i32) -> Kingdom {
        let mut kingdom = Kingdom::new(
            Uuid::new_v4(),
            name.to_string(),
            Uuid::new_v4(),
            format!("{name} Owner"),
            LandClaim::new(Vec3::new(x, 0, 64), 24),
            0,
        );
        kingdom.level = level as u32;
        kingdom.treasury = 5000;
        kingdom.capital = Some(Vec3::new(x, 0, 64));
        kingdom
    }

    fn round2_portal(x: i32, exit: Vec3<f32>) -> PortalTarget {
        realm_test_portal(
            "hearthwake_reach",
            Vec3::new(x as f32 + 10.5, 0.5, 65.0),
            exit,
        )
    }

    fn occupy_hearthwake(wars: &mut RealmWars, owner: &mut Kingdom, day: u64, troops: u32) {
        let config = test_config();
        let places = realm_places("hearthwake_reach");
        let host_id = Uuid::new_v4();
        let mut host = WarHost {
            id: host_id,
            kingdom_id: owner.id,
            kingdom_name: owner.name.clone(),
            captain: format!("Captain {}", owner.name),
            realm: "hearthwake_reach".to_string(),
            phase: WarHostPhase::Garrisoned,
            troops,
            start_troops: troops.max(1),
            pos: Vec3::new(104.0, 96.0, 65.0),
            entry: None,
            exit: None,
            claimed: places.iter().map(|place| place.name.clone()).collect(),
            day_raised: day.saturating_sub(2),
            day_conquered: Some(day),
            locked_warned: false,
            last_repelled: None,
            wave: REALM_WAR_WAVES,
            waves_total: REALM_WAR_WAVES,
            battle_state: RealmBattleState::Holding,
            soldiers: Vec::new(),
            gather_steps_left: 0,
            claim_steps_left: 0,
            claiming_place: None,
        };
        RealmWars::ensure_host_roster(&mut host);
        for soldier in &mut host.soldiers {
            soldier.entered = true;
        }
        wars.hosts.push(host);
        wars.controls.push(RealmControl {
            realm: "hearthwake_reach".to_string(),
            owner_id: owner.id,
            owner_name: owner.name.clone(),
            day_conquered: day,
            tribute: realm_tribute_terms_for("hearthwake_reach", &config),
            defender_host_id: Some(host_id),
            claimed_places: places.iter().map(|place| place.name.clone()).collect(),
            capital_held: true,
            last_tribute_day: Some(day),
            tribute_paid_total: 0,
        });
    }

    #[test]
    fn visible_war_host_spawns_soldiers_walks_through_portal_in_order_and_gathers() {
        let config = test_config();
        let mut a = round2_kingdom("Kingdom A", 2, 0);
        let mut wars = RealmWars::default();
        let portal = round2_portal(0, Vec3::new(104.5, 96.5, 65.0));
        let portals = vec![portal.clone()];
        let host = wars
            .raise_host(&mut a, "hearthwake_reach", 1)
            .expect("host raised");
        let kingdoms = vec![a];

        assert_eq!(host.soldiers.len(), host.start_troops as usize);
        assert!(host.soldiers.len() > 10);
        assert_eq!(host.soldiers[0].ordinal, 0);
        assert!(host.soldiers[0].captain);
        assert_eq!(host.soldiers[0].name, host.captain);
        let names: std::collections::HashSet<&str> =
            host.soldiers.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names.len(), host.soldiers.len(), "every soldier has a unique name");
        let ids: std::collections::HashSet<Uuid> =
            host.soldiers.iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), host.soldiers.len(), "soldier ids are unique");
        for (index, soldier) in host.soldiers.iter().enumerate() {
            assert_eq!(soldier.ordinal, index as u32, "ordinals are sequential");
            assert!(soldier.pos.distance(host.pos) <= 3.0, "spawn near the host");
            assert!(soldier.alive && !soldier.entered);
        }
        let order: Vec<(Uuid, u32, String)> = host
            .soldiers
            .iter()
            .map(|s| (s.id, s.ordinal, s.name.clone()))
            .collect();

        let mut moved = false;
        let mut saw_enter = false;
        let mut saw_gather = false;
        let mut last_pos = host.pos;
        for _ in 0..80 {
            let events = wars.advance(1, &portals, &kingdoms, &config);
            let h = wars.host(host.id).unwrap().clone();
            let now_order: Vec<(Uuid, u32, String)> = h
                .soldiers
                .iter()
                .map(|s| (s.id, s.ordinal, s.name.clone()))
                .collect();
            assert_eq!(now_order, order, "host order stays stable");
            if h.pos != last_pos {
                moved = true;
                last_pos = h.pos;
            }
            // Entered soldiers are always a prefix in ordinal order.
            let entered: Vec<u32> = h
                .soldiers
                .iter()
                .filter(|s| s.entered)
                .map(|s| s.ordinal)
                .collect();
            let prefix: Vec<u32> = (0..entered.len() as u32).collect();
            assert_eq!(entered, prefix, "soldiers enter in ordinal order");
            if h.phase == WarHostPhase::Marching && h.entry.is_some() {
                for soldier in h.soldiers.iter().filter(|s| !s.entered) {
                    assert!(
                        soldier.pos.distance(portal.entry) <= 4.0,
                        "waiting soldiers stand near the portal"
                    );
                }
            }
            if events
                .iter()
                .any(|event| matches!(event, RealmWarEvent::HostEntered { .. }))
            {
                assert!(h.soldiers.iter().all(|s| s.entered));
                assert_eq!(h.phase, WarHostPhase::InRealm);
                assert_eq!(h.pos, portal.exit);
                assert_eq!(h.gather_steps_left, REALM_WAR_GATHER_STEPS);
                saw_enter = true;
            }
            if saw_enter && h.phase == WarHostPhase::InRealm && h.gather_steps_left > 0 {
                saw_gather = true;
                assert!(h.claimed.is_empty(), "no site is claimed while gathering");
            }
            if !h.claimed.is_empty() {
                break;
            }
        }
        assert!(moved, "host walks toward the portal");
        assert!(saw_enter, "host and all soldiers enter the portal");
        assert!(saw_gather, "host gathers inside before attacking");
        assert_eq!(wars.host(host.id).unwrap().claimed.len(), 1);
    }

    #[test]
    fn claim_delay_is_respected_and_stopped_host_claims_fewer_sites() {
        let config = test_config();
        let mut a = round2_kingdom("Kingdom A", 1, 0);
        let mut wars = RealmWars::default();
        let portal = round2_portal(0, Vec3::new(104.5, 96.5, 65.0));
        let portals = vec![portal.clone()];
        let host = wars
            .raise_host(&mut a, "hearthwake_reach", 1)
            .expect("host raised");
        let kingdoms = vec![a];
        let total_places = realm_places("hearthwake_reach").len();
        let mut claim_steps: Vec<usize> = Vec::new();
        let mut saw_contested = false;
        let mut saw_claimed_site = false;
        for step in 0..200 {
            let events = wars.advance(1, &portals, &kingdoms, &config);
            for event in &events {
                if matches!(event, RealmWarEvent::PlaceClaimed { .. }) {
                    claim_steps.push(step);
                }
            }
            let page = wars.page_state();
            if page.sites.iter().any(|site| {
                site.realm == "hearthwake_reach"
                    && site.contested
                    && site.claim_steps_left > 0
            }) {
                saw_contested = true;
            }
            if page.sites.iter().any(|site| {
                site.realm == "hearthwake_reach"
                    && site.claimed
                    && site.owner_name.as_deref() == Some("Kingdom A")
            }) {
                saw_claimed_site = true;
            }
            if wars.host(host.id).unwrap().phase == WarHostPhase::Garrisoned {
                break;
            }
        }
        assert_eq!(claim_steps.len(), total_places, "host claims every site one by one");
        for pair in claim_steps.windows(2) {
            assert!(
                pair[1] - pair[0] > REALM_CLAIM_DELAY_STEPS as usize,
                "claims are separated by a per-site delay"
            );
        }
        assert!(saw_contested, "a site shows active claim progress");
        assert!(saw_claimed_site, "a claimed site shows its owning kingdom");
        let unopposed_claims = wars.host(host.id).unwrap().claimed.len();

        // A second host is stopped by a defender during its first claim.
        let mut b = round2_kingdom("Kingdom B", 1, 600);
        let mut wars2 = RealmWars::default();
        let portal2 = round2_portal(600, Vec3::new(104.5, 96.5, 65.0));
        let portals2 = vec![portal2];
        let host2 = wars2
            .raise_host(&mut b, "hearthwake_reach", 1)
            .expect("second host raised");
        let kingdoms2 = vec![b];
        let mut defeated = false;
        for _ in 0..100 {
            wars2.advance(1, &portals2, &kingdoms2, &config);
            if wars2.host(host2.id).unwrap().phase == WarHostPhase::InRealm {
                // Advance once to start a claim, then the defender wins.
                wars2.advance(1, &portals2, &kingdoms2, &config);
                let outcome = wars2
                    .defend_realm_site("hearthwake_reach", 100_000)
                    .expect("host in realm");
                assert!(outcome.host_defeated);
                defeated = true;
                break;
            }
        }
        assert!(defeated, "defender stops the host");
        let stopped = wars2.host(host2.id).unwrap();
        assert_eq!(stopped.phase, WarHostPhase::Defeated);
        assert!(
            stopped.claimed.len() < unopposed_claims,
            "stopped host claims fewer sites ({} < {})",
            stopped.claimed.len(),
            unopposed_claims
        );
        assert!(!wars2
            .page_state()
            .sites
            .iter()
            .any(|site| site.realm == "hearthwake_reach" && site.contested));
    }

    #[test]
    fn tribute_uses_realm_production_and_liberation_stops_it_and_keeps_grudge() {
        let config = test_config();
        let mut a = round2_kingdom("Kingdom A", 1, 0);
        let mut b = round2_kingdom("Kingdom B", 1, 600);
        let mut wars = RealmWars::default();
        let portal = round2_portal(0, Vec3::new(104.5, 96.5, 65.0));
        let portals = vec![portal];
        let host = wars
            .raise_host(&mut a, "hearthwake_reach", 1)
            .expect("host raised");
        let mut kingdoms = vec![a, b];
        for _ in 0..200 {
            wars.advance(1, &portals, &kingdoms, &config);
            if wars.control("hearthwake_reach").is_some() {
                break;
            }
        }
        let prev_owner = host.kingdom_id;
        let liberator = kingdoms[1].id;
        let control = wars
            .control("hearthwake_reach")
            .cloned()
            .expect("realm conquered");
        let production = realm_production("hearthwake_reach", &config);
        assert!(production.coins_per_day > 0 && production.goods_per_day > 0);
        let expected_coins =
            (production.coins_per_day * u64::from(REALM_TAX_PERCENT) / 100).max(1);
        let expected_goods =
            (production.goods_per_day * u64::from(REALM_TAX_PERCENT) / 100).max(1);
        assert_eq!(control.tribute.coins_per_day, expected_coins);
        assert_eq!(control.tribute.goods_per_day, expected_goods);
        assert_eq!(control.tribute.goods_item, production.goods_item);

        let treasury_before = kingdoms[0].treasury;
        let goods_before = *kingdoms[0]
            .storehouse
            .get(&control.tribute.goods_item)
            .unwrap_or(&0);
        let paid = wars.collect_tribute(2, &mut kingdoms, &config);
        assert!(paid.iter().any(|event| {
            if let RealmWarEvent::TributePaid {
                realm,
                coins,
                goods,
                ..
            } = event
            {
                realm == "hearthwake_reach" && *coins == expected_coins && *goods > 0
            } else {
                false
            }
        }));
        assert_eq!(kingdoms[0].treasury, treasury_before + expected_coins);
        assert!(*kingdoms[0]
            .storehouse
            .get(&control.tribute.goods_item)
            .unwrap_or(&0) >= goods_before);

        let event = wars
            .liberate_realm("hearthwake_reach", Some(liberator), 3)
            .expect("realm liberated");
        assert!(matches!(
            event,
            RealmWarEvent::RealmLiberated {
                previous_owner_id,
                liberator_kingdom_id: Some(id),
                ..
            } if previous_owner_id == prev_owner && id == liberator
        ));
        assert!(wars.control("hearthwake_reach").is_none());

        // Tribute stops at once.
        let treasury_a = kingdoms[0].treasury;
        let treasury_b = kingdoms[1].treasury;
        assert!(wars.collect_tribute(4, &mut kingdoms, &config).is_empty());
        assert_eq!(kingdoms[0].treasury, treasury_a);
        assert_eq!(kingdoms[1].treasury, treasury_b);
        assert!(wars
            .realm_views()
            .iter()
            .all(|view| view.realm != "hearthwake_reach"));

        // The previous owner keeps a grudge: loyalty toward the liberator drops.
        assert_eq!(
            wars.loyalty_toward(prev_owner, liberator),
            REALM_BASE_LOYALTY - REALM_GRUDGE_LOYALTY_PENALTY
        );
        assert!(wars.loyalty_toward(prev_owner, liberator) < REALM_BASE_LOYALTY);
        assert_eq!(
            wars.loyalty_toward(liberator, prev_owner),
            REALM_BASE_LOYALTY
        );
    }

    fn invasion_outcome(attacker_level: u32, owner_level: Option<u32>) -> bool {
        let config = test_config();
        let mut attacker = round2_kingdom("Attacker", attacker_level as u64, 0);
        let mut defender =
            owner_level.map(|level| round2_kingdom("Defender", level as u64, 600));
        let mut wars = RealmWars::default();
        if let Some(defender) = defender.as_mut() {
            occupy_hearthwake(&mut wars, defender, 1, 24);
        }
        let host = wars
            .raise_host(&mut attacker, "hearthwake_reach", 2)
            .expect("host raised");
        let mut kingdoms = vec![attacker];
        if let Some(defender) = defender {
            kingdoms.push(defender);
        }
        let portals = vec![round2_portal(0, Vec3::new(104.5, 96.5, 65.0))];
        for _ in 0..400 {
            wars.advance(2, &portals, &kingdoms, &config);
            let phase = wars.host(host.id).unwrap().phase;
            if matches!(phase, WarHostPhase::Garrisoned | WarHostPhase::Defeated) {
                break;
            }
        }
        wars.control("hearthwake_reach")
            .is_some_and(|control| control.owner_id == host.kingdom_id)
    }

    #[test]
    fn strong_realm_defenders_repel_host_and_seeded_balance_report() {
        // Realm guards and mobs count: a strong owner repels a weak host.
        let weak_realm_host_wins = invasion_outcome(1, None);
        assert!(weak_realm_host_wins, "level 1 host takes an unowned realm");
        let strong_realm_repels = !invasion_outcome(1, Some(60));
        assert!(strong_realm_repels, "strong realm defenders repel the host");

        // 20 seeded invasions across attacker and defender strengths.
        let mut wins = 0;
        let mut losses = 0;
        let mut rows = Vec::new();
        for seed in 0..20u32 {
            let attacker_level = 1 + (seed % 4);
            let owner_level = if seed % 2 == 1 {
                Some(8 + (seed * 7) % 45)
            } else {
                None
            };
            let win = invasion_outcome(attacker_level, owner_level);
            if win {
                wins += 1;
            } else {
                losses += 1;
            }
            rows.push(format!(
                "seed {seed:02}: attacker lvl {attacker_level}, defender {:?} -> {}",
                owner_level,
                if win { "WIN" } else { "LOSE" }
            ));
        }
        println!("Realm invasion balance over 20 seeds: {wins} wins, {losses} losses");
        for row in &rows {
            println!("{row}");
        }
        assert_eq!(wins + losses, 20);
        assert!(wins > 0, "attackers must win some invasions");
        assert!(losses > 0, "defenders must win some invasions");
    }

    #[test]
    fn page_state_exposes_portal_host_claims_and_holdings() {
        let config = test_config();
        let mut a = round2_kingdom("Kingdom A", 1, 0);
        let mut wars = RealmWars::default();
        let portal = round2_portal(0, Vec3::new(104.5, 96.5, 65.0));
        let portals = vec![portal];
        let host = wars
            .raise_host(&mut a, "hearthwake_reach", 1)
            .expect("host raised");
        let kingdoms = vec![a];
        let mut saw_host_view = false;
        let mut saw_site_view = false;
        for _ in 0..80 {
            wars.advance(1, &portals, &kingdoms, &config);
            let page = wars.page_state();
            if let Some(host_view) = page.hosts.iter().find(|view| view.id == host.id) {
                assert_eq!(host_view.kingdom_name, "Kingdom A");
                assert_eq!(host_view.soldiers_total, host.soldiers.len());
                assert!(host_view.soldier_names.contains(&host.captain));
                assert_eq!(host_view.sites_claimed.len(), host_view.claimed);
                if !host_view.sites_claimed.is_empty() {
                    assert_eq!(
                        host_view.sites_claimed.len() + host_view.sites_left.len(),
                        host_view.places
                    );
                    saw_host_view = true;
                }
            }
            if let Some(realm_view) = page.realms.iter().find(|v| v.realm == "hearthwake_reach") {
                // After the capital falls, the holder and its tribute appear.
                assert_eq!(realm_view.owner_name, "Kingdom A");
                if matches!(
                    realm_view.invading_phase,
                    Some(WarHostPhase::InRealm | WarHostPhase::Marching)
                ) {
                    assert_eq!(realm_view.invading_kingdom_name.as_deref(), Some("Kingdom A"));
                }
                assert!(realm_view.production_coins > 0);
                assert!(realm_view.tribute_coins > 0);
                assert_eq!(
                    realm_view.sites_claimed.len() + realm_view.sites_left.len(),
                    realm_view.places_total
                );
            }
            if page.sites.iter().any(|site| {
                site.realm == "hearthwake_reach"
                    && site.claimed
                    && site.owner_kingdom_id == Some(host.kingdom_id)
                    && site.owner_name.as_deref() == Some("Kingdom A")
            }) {
                saw_site_view = true;
            }
            if wars.host(host.id).unwrap().phase == WarHostPhase::Garrisoned {
                break;
            }
        }
        assert!(saw_host_view, "host view exposes claimed and remaining sites");
        assert!(saw_site_view, "site view exposes which kingdom holds it");
        let page = wars.page_state();
        let realm_view = page
            .realms
            .iter()
            .find(|view| view.realm == "hearthwake_reach")
            .expect("held realm view");
        assert_eq!(realm_view.places_claimed, realm_view.places_total);
        assert_eq!(realm_view.owner_name, "Kingdom A");
        assert_eq!(realm_view.tribute_coins, realm_tribute_terms_for("hearthwake_reach", &config).coins_per_day);
        assert_eq!(realm_view.tribute_amount, realm_tribute_terms_for("hearthwake_reach", &config).goods_per_day);
    }
}
