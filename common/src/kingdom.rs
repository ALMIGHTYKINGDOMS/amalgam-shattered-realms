//! Shared kingdom, land claim, permission, and farm rules.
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
    terrain::{Block, BlockKind},
};

/// Asset id for the kingdom configuration.
pub const KINGDOM_CONFIG_PATH: &str = "common.kingdom.config";

/// A kingdom army unit type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UnitKind {
    Militia,
    Archer,
    Knight,
}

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

/// Data-driven kingdom and land claim settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KingdomConfig {
    pub banner_item: String,
    pub farm_plot_item: String,
    pub banner_block: Block,
    pub farm_plot_block: Block,
    pub claim_half_extent: i32,
    pub min_claim_half_extent: i32,
    pub max_claim_half_extent: i32,
    pub min_claim_distance: i32,
    pub max_claims_per_player: u32,
    pub max_farms_per_claim: u32,
    pub max_villagers: u32,
    pub villager_recruit_cost: u64,
    pub villager_entity_config: String,
    pub level_treasury_step: u64,
    pub farm_yield: FarmYieldConfig,
}

impl Default for KingdomConfig {
    fn default() -> Self {
        Self {
            banner_item: "common.items.blocks.kingdom_banner".to_string(),
            farm_plot_item: "common.items.blocks.farm_plot".to_string(),
            banner_block: Block::new(BlockKind::Wood, Rgb::new(150, 32, 40)),
            farm_plot_block: Block::new(BlockKind::Earth, Rgb::new(74, 92, 42)),
            claim_half_extent: 24,
            min_claim_half_extent: 8,
            max_claim_half_extent: 48,
            min_claim_distance: 16,
            max_claims_per_player: 1,
            max_farms_per_claim: 16,
            max_villagers: 8,
            villager_recruit_cost: 0,
            villager_entity_config: "common.entity.village.farmer".to_string(),
            level_treasury_step: 100,
            farm_yield: FarmYieldConfig {
                treasury_coins_per_worker: 10,
                storehouse_item: "common.items.food.carrot".to_string(),
                storehouse_amount_per_worker: 2,
            },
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

    pub fn validate(&self) -> Result<(), String> {
        if self.banner_block == self.farm_plot_block {
            return Err("banner_block and farm_plot_block must be different".to_string());
        }
        if self.banner_item == self.farm_plot_item {
            return Err("banner_item and farm_plot_item must be different".to_string());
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
    pub level: u32,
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
        Self {
            id,
            name,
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
        }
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
        self.members.len() != before
    }

    pub fn contains_farm(&self, pos: Vec3<i32>) -> bool { self.farms.contains(&pos) }

    pub fn recompute_level(&mut self, config: &KingdomConfig) {
        let step = config.level_treasury_step.max(1);
        self.level = 1 + (self.treasury / step).min(u32::MAX as u64) as u32;
    }

    /// Apply one day of farm output. Each farm needs one villager to work it;
    /// worked farms pay the configured treasury and storehouse yield.
    ///
    /// Returns `None` when the day was already processed or when no villagers
    /// worked a farm. The day is still marked as processed.
    pub fn apply_daily_yield(
        &mut self,
        day: u64,
        config: &KingdomConfig,
    ) -> Option<FarmYieldReport> {
        if day <= self.last_yield_day {
            return None;
        }
        self.last_yield_day = day;
        let worked_farms = (self.farms.len() as u32).min(self.villagers);
        if worked_farms == 0 {
            self.recompute_level(config);
            return None;
        }
        let treasury_gained =
            u64::from(worked_farms).saturating_mul(config.farm_yield.treasury_coins_per_worker);
        let storehouse_gained = u64::from(worked_farms)
            .saturating_mul(u64::from(config.farm_yield.storehouse_amount_per_worker));
        self.treasury = self.treasury.saturating_add(treasury_gained);
        if storehouse_gained > 0 && !config.farm_yield.storehouse_item.is_empty() {
            let entry = self
                .storehouse
                .entry(config.farm_yield.storehouse_item.clone())
                .or_default();
            *entry = entry.saturating_add(storehouse_gained);
        }
        self.recompute_level(config);
        Some(FarmYieldReport {
            day,
            worked_farms,
            treasury_gained,
            storehouse_item: config.farm_yield.storehouse_item.clone(),
            storehouse_gained,
            level: self.level,
        })
    }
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
    pub viewer_role: Option<KingdomRole>,
    pub villager_recruit_cost: u64,
    pub farm_yield_treasury: u64,
    pub farm_yield_item: String,
    pub farm_yield_item_amount: u32,
}

impl KingdomView {
    pub fn from_kingdom(kingdom: &Kingdom, config: &KingdomConfig, viewer: Uuid) -> Self {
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
            viewer_role: kingdom.role_of(viewer),
            villager_recruit_cost: config.villager_recruit_cost,
            farm_yield_treasury: config.farm_yield.treasury_coins_per_worker,
            farm_yield_item: config.farm_yield.storehouse_item.clone(),
            farm_yield_item_amount: config.farm_yield.storehouse_amount_per_worker,
        }
    }
}

/// Client-to-server kingdom panel actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum KingdomAction {
    /// Request the current kingdom view for the panel.
    Request,
    /// Recruit one NPC villager into the player's kingdom.
    RecruitVillager,
}

/// Reasons a kingdom claim or farm action can be refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimError {
    AlreadyInKingdom,
    ClaimLimitReached,
    ClaimTooClose,
    InvalidClaimSize,
    FarmsOutsideClaim,
    FarmLimitReached,
    VillagerLimitReached,
    InsufficientTreasury,
    NoKingdom,
    NoClaim,
    NotOwner,
    TargetAlreadyInKingdom,
    TargetUnavailable,
    InvalidName,
    OwnerCannotLeave,
    StorageUnavailable,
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
        assert_eq!(report.worked_farms, 2);
        assert_eq!(report.treasury_gained, 20);
        assert_eq!(report.storehouse_gained, 4);
        assert_eq!(kingdom.treasury, 20);
        assert_eq!(
            kingdom
                .storehouse
                .get(&config.farm_yield.storehouse_item)
                .copied(),
            Some(4)
        );
        assert_eq!(kingdom.level, 1);
    }

    #[test]
    fn farm_yield_runs_once_per_day_and_skips_without_villagers() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        kingdom.farms = vec![Vec3::new(1, 1, 64)];
        // No villagers: day is consumed but no yield is paid.
        assert_eq!(kingdom.apply_daily_yield(11, &config), None);
        assert_eq!(kingdom.treasury, 0);
        assert_eq!(kingdom.last_yield_day, 11);
        kingdom.villagers = 1;
        let report = kingdom.apply_daily_yield(12, &config).unwrap();
        assert_eq!(report.worked_farms, 1);
        assert_eq!(kingdom.treasury, 10);
        // Same day cannot pay twice.
        assert_eq!(kingdom.apply_daily_yield(12, &config), None);
        assert_eq!(kingdom.treasury, 10);
        // Further days pay again.
        assert!(kingdom.apply_daily_yield(13, &config).is_some());
        assert_eq!(kingdom.treasury, 20);
    }

    #[test]
    fn treasury_income_raises_level() {
        let config = test_config();
        let owner = Uuid::new_v4();
        let mut kingdom = test_kingdom(owner);
        kingdom.treasury = config.level_treasury_step * 2 + 5;
        kingdom.recompute_level(&config);
        assert_eq!(kingdom.level, 3);
    }
}
