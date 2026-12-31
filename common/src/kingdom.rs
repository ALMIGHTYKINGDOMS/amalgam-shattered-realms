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
    comp::{
        ability::CharacterAbility,
        melee::{MeleeConstructor, MeleeConstructorKind},
    },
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
}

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
}

/// How one kingdom's happiness adds up from its sources.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HappinessBreakdown {
    pub base: i32,
    pub tax: i32,
    pub tavern: i32,
    pub full_storehouse: i32,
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
            .saturating_add(self.water)
            .saturating_add(self.haul)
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
        config.max_units.saturating_add(
            level
                .saturating_sub(1)
                .saturating_mul(config.barracks_unit_bonus_per_level),
        )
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
        let total = (base + tax + tavern + full_storehouse).max(0) as u32;
        HappinessBreakdown {
            base,
            tax,
            tavern,
            full_storehouse,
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

    /// Each villager takes one job. Building jobs fill first, then water
    /// carriers, then storehouse haulers.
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
        let water = take(&mut remaining, config.max_water_carriers);
        VillagerJobs {
            farm,
            mine,
            sawmill,
            quarry,
            tavern,
            water,
            haul: remaining,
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

        let had_activity = worked_farms > 0
            || jobs.mine > 0
            || jobs.sawmill > 0
            || jobs.quarry > 0
            || jobs.tavern > 0
            || villagers_grown > 0
            || water_carriers > 0
            || haulers > 0
            || upkeep_paid > 0
            || units_deserted > 0
            || leveled_up;
        if !had_activity {
            return None;
        }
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
            is_foreign: false,
            can_offer_trade: false,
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_config() -> KingdomConfig { KingdomConfig::default() }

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
}
