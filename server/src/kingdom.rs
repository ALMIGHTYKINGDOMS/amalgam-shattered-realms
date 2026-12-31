//! Authoritative kingdom state: land claims, membership, farms, daily yield,
//! and persistence.

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use atomicwrites::{AtomicFile, OverwriteBehavior};
use common::{
    comp::{Content, Player},
    kingdom::{
        ClaimDefense, ClaimError, FarmYieldReport, Kingdom, KingdomConfig, KingdomLogKind, KingdomRole,
        KingdomView, LandClaim, UnitKind, UnitTypeConfig,
    },
};
use common_net::msg::{ServerGeneral, server::TerrainEditRejectReason};
use serde::{Deserialize, Serialize};
use specs::{Join, ReadStorage};
use tracing::{info, warn};
use common::{uid::Uid, uuid::Uuid};
use vek::Vec3;

use crate::client::Client;

const KINGDOM_STATE_FILE: &str = "state.ron";
const KINGDOM_SCHEMA_VERSION: u32 = 1;
const MAX_KINGDOM_NAME_LEN: usize = 40;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PersistedKingdoms {
    schema_version: u32,
    last_processed_day: u64,
    kingdoms: Vec<Kingdom>,
}

impl Default for PersistedKingdoms {
    fn default() -> Self {
        Self {
            schema_version: KINGDOM_SCHEMA_VERSION,
            last_processed_day: 0,
            kingdoms: Vec::new(),
        }
    }
}

/// Result of a successful barracks recruitment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecruitedUnit {
    pub kingdom_id: Uuid,
    pub spawn_pos: Vec3<i32>,
    pub unit_count: u32,
    pub max_units: u32,
    pub cost: u64,
    pub unit: UnitTypeConfig,
}

/// A villager NPC spawned from a kingdom counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingVillagerSpawn {
    pub kingdom_id: Uuid,
    pub pos: Vec3<i32>,
}

/// An army unit NPC restored for a persisted or unloaded roster entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingUnitSpawn {
    pub kingdom_id: Uuid,
    pub kind: UnitKind,
    pub pos: Vec3<i32>,
    pub owner: Uuid,
}

/// A claim attack that the nearest units should answer.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingDefense {
    pub kingdom_id: Uuid,
    pub attacker: Uuid,
    pub pos: Vec3<f32>,
    pub day: u64,
}

/// Counts of tracked NPCs removed when they died.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReconcileReport {
    pub villagers_removed: u32,
    pub units_removed: u32,
}

impl ReconcileReport {
    pub fn changed(self) -> bool {
        self.villagers_removed > 0 || self.units_removed > 0
    }
}

/// The job a spawned villager walks to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VillagerJob {
    Farm,
    Water,
    Haul,
}

#[derive(Clone, Copy, Debug)]
struct TrackedVillager {
    kingdom_id: Uuid,
}

#[derive(Clone, Copy, Debug)]
struct TrackedUnit {
    kingdom_id: Uuid,
    kind: UnitKind,
    owner: Uuid,
}

#[derive(Clone, Debug)]
struct PendingInvite {
    kingdom_id: Uuid,
    kingdom_name: String,
    inviter_alias: String,
}

/// Server-side kingdom manager. One instance lives in the ECS `World`.
pub struct KingdomManager {
    config: KingdomConfig,
    path: PathBuf,
    kingdoms: Vec<Kingdom>,
    last_processed_day: u64,
    pending_invites: HashMap<Uuid, PendingInvite>,
    /// Live villager NPCs, keyed by their entity Uid. Runtime only.
    villager_entities: HashMap<Uid, TrackedVillager>,
    /// Live army unit NPCs, keyed by their entity Uid. Runtime only.
    unit_entities: HashMap<Uid, TrackedUnit>,
    /// Villagers that still need a spawn event.
    pending_villager_spawns: Vec<PendingVillagerSpawn>,
    /// Army units that still need a spawn event.
    pending_unit_spawns: Vec<PendingUnitSpawn>,
    /// Claim attacks waiting for the nearest units to retaliate.
    pending_defenses: Vec<PendingDefense>,
    /// Last damage instance a villager reacted to, to avoid repeat alerts.
    villager_attack_marks: HashMap<Uid, (u64, Uuid)>,
}

impl KingdomManager {
    /// Load persisted kingdom data from `<data_dir>/kingdoms/state.ron`.
    /// Corrupt state files are kept aside so new state can be written safely.
    pub fn new(data_dir: &Path, config: KingdomConfig) -> Self {
        if let Err(error) = config.validate() {
            warn!("Invalid kingdom config: {error}; using defaults");
            return Self::new(data_dir, KingdomConfig::default());
        }
        let directory = data_dir.join("kingdoms");
        if let Err(error) = fs::create_dir_all(&directory) {
            warn!(
                "Could not create kingdom data directory {}: {error}",
                directory.display()
            );
        }
        let path = directory.join(KINGDOM_STATE_FILE);
        let mut manager = Self {
            config,
            path: path.clone(),
            kingdoms: Vec::new(),
            last_processed_day: 0,
            pending_invites: HashMap::new(),
            villager_entities: HashMap::new(),
            unit_entities: HashMap::new(),
            pending_villager_spawns: Vec::new(),
            pending_unit_spawns: Vec::new(),
            pending_defenses: Vec::new(),
            villager_attack_marks: HashMap::new(),
        };
        if path.exists() {
            match fs::read_to_string(&path)
                .map_err(|error| error.to_string())
                .and_then(|text| ron::from_str::<PersistedKingdoms>(&text).map_err(|error| error.to_string()))
            {
                Ok(state) => {
                    if state.schema_version > KINGDOM_SCHEMA_VERSION {
                        warn!(
                            "Kingdom state schema {} is newer than supported {}; keeping file untouched",
                            state.schema_version, KINGDOM_SCHEMA_VERSION
                        );
                    } else {
                        manager.kingdoms = state.kingdoms;
                        manager.last_processed_day = state.last_processed_day;
                        manager.recompute_levels();
                        info!(
                            "Loaded {} kingdom(s) from {}",
                            manager.kingdoms.len(),
                            path.display()
                        );
                    }
                },
                Err(error) => {
                    let millis = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|duration| duration.as_millis())
                        .unwrap_or(0);
                    let backup = directory.join(format!("state.ron.corrupt-{millis}"));
                    warn!(
                        "Could not parse kingdom state {}: {error}; preserving it as {}",
                        path.display(),
                        backup.display()
                    );
                    if let Err(move_error) = fs::rename(&path, &backup) {
                        warn!("Could not move corrupt kingdom state: {move_error}");
                    }
                },
            }
        }
        manager.queue_restore_spawns();
        manager
    }

    /// Queue spawn events for persisted villager counts after a restart so
    /// the counter and the live NPCs stay together.
    fn queue_restore_spawns(&mut self) {
        let pending: Vec<_> = self
            .kingdoms
            .iter()
            .flat_map(|kingdom| {
                let base = kingdom.capital.unwrap_or(kingdom.claim.center);
                (0..kingdom.villagers).map(move |index| PendingVillagerSpawn {
                    kingdom_id: kingdom.id,
                    pos: villager_spawn_pos(base, index),
                })
            })
            .collect();
        self.pending_villager_spawns.extend(pending);
        let units: Vec<_> = self
            .kingdoms
            .iter()
            .flat_map(|kingdom| {
                let base = kingdom.barracks.unwrap_or(kingdom.claim.center);
                kingdom.units.iter().enumerate().map(move |(index, kind)| {
                    PendingUnitSpawn {
                        kingdom_id: kingdom.id,
                        kind: *kind,
                        pos: base + Vec3::new(index as i32 % 5 - 2, 0, 0),
                        owner: kingdom.owner,
                    }
                })
            })
            .collect();
        self.pending_unit_spawns.extend(units);
    }

    pub fn config(&self) -> &KingdomConfig { &self.config }

    pub fn path(&self) -> &Path { &self.path }

    fn recompute_levels(&mut self) {
        let config = self.config.clone();
        for kingdom in &mut self.kingdoms {
            let _ = kingdom.recompute_level(&config);
        }
    }

    fn save(&self) -> io::Result<()> {
        let state = PersistedKingdoms {
            schema_version: KINGDOM_SCHEMA_VERSION,
            last_processed_day: self.last_processed_day,
            kingdoms: self.kingdoms.clone(),
        };
        let encoded = ron::ser::to_string_pretty(&state, ron::ser::PrettyConfig::default())
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        AtomicFile::new(&self.path, OverwriteBehavior::AllowOverwrite)
            .write(|file| file.write_all(encoded.as_bytes()))
            .map_err(|error| match error {
                atomicwrites::Error::Internal(error) | atomicwrites::Error::User(error) => error,
            })
    }

    fn save_best_effort(&self) {
        if let Err(error) = self.save() {
            warn!("Could not save kingdom state: {error}");
        }
    }

    pub fn kingdoms(&self) -> &[Kingdom] { &self.kingdoms }

    pub fn kingdom_by_id(&self, id: Uuid) -> Option<&Kingdom> {
        self.kingdoms.iter().find(|kingdom| kingdom.id == id)
    }

    fn kingdom_by_id_mut(&mut self, id: Uuid) -> Option<&mut Kingdom> {
        self.kingdoms.iter_mut().find(|kingdom| kingdom.id == id)
    }

    pub fn kingdom_of(&self, player: Uuid) -> Option<&Kingdom> {
        self.kingdoms.iter().find(|kingdom| kingdom.is_member(player))
    }

    pub fn claim_at(&self, pos: Vec3<i32>) -> Option<&Kingdom> {
        self.kingdoms
            .iter()
            .find(|kingdom| kingdom.claim.contains(pos))
    }

    pub fn view_for(&self, player: Uuid) -> Option<KingdomView> {
        self.kingdom_of(player)
            .map(|kingdom| KingdomView::from_kingdom(kingdom, &self.config, player))
    }

    /// Validate claim size, one-claim-per-player (or configured limit), and
    /// minimum distance from every other claim.
    pub fn validate_new_claim(
        &self,
        player: Uuid,
        center: Vec3<i32>,
        requested_half_extent: i32,
    ) -> Result<i32, ClaimError> {
        if self.kingdom_of(player).is_some() {
            return Err(ClaimError::AlreadyInKingdom);
        }
        let owned = self
            .kingdoms
            .iter()
            .filter(|kingdom| kingdom.owner == player)
            .count() as u32;
        if owned >= self.config.max_claims_per_player {
            return Err(ClaimError::ClaimLimitReached);
        }
        let half_extent = self.config.clamp_claim_extent(requested_half_extent);
        let candidate = LandClaim::new(center, half_extent);
        for other in &self.kingdoms {
            if candidate.gap_between(&other.claim) < self.config.min_claim_distance {
                return Err(ClaimError::ClaimTooClose);
            }
        }
        Ok(half_extent)
    }

    /// Found a kingdom with a claim centered on the banner position.
    pub fn found_kingdom(
        &mut self,
        owner: Uuid,
        owner_alias: String,
        center: Vec3<i32>,
        requested_half_extent: i32,
        day: u64,
    ) -> Result<Kingdom, ClaimError> {
        let half_extent = self.validate_new_claim(owner, center, requested_half_extent)?;
        let name = format!("{owner_alias}'s Kingdom");
        let kingdom = Kingdom::new(
            Uuid::new_v4(),
            name,
            owner,
            owner_alias,
            LandClaim::new(center, half_extent),
            day,
        );
        self.kingdoms.push(kingdom.clone());
        if let Err(error) = self.save() {
            self.kingdoms.pop();
            warn!("Could not save new kingdom: {error}");
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(kingdom)
    }

    pub fn find_kingdom_by_banner(&self, pos: Vec3<i32>) -> Option<&Kingdom> {
        self.kingdoms
            .iter()
            .find(|kingdom| kingdom.claim.center == pos)
    }

    /// Disband the kingdom whose banner is at `pos`.
    pub fn disband_at_banner(&mut self, pos: Vec3<i32>) -> Option<Kingdom> {
        let index = self
            .kingdoms
            .iter()
            .position(|kingdom| kingdom.claim.center == pos)?;
        let kingdom = self.kingdoms.remove(index);
        self.pending_invites
            .retain(|_, invite| invite.kingdom_id != kingdom.id);
        if let Err(error) = self.save() {
            warn!("Could not save kingdom disband: {error}");
        }
        Some(kingdom)
    }

    /// Validate a claim resize request from the owner.
    pub fn validate_resize(&self, actor: Uuid, requested_half_extent: i32) -> Result<Uuid, ClaimError> {
        let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
        if kingdom.owner != actor {
            return Err(ClaimError::NotOwner);
        }
        if requested_half_extent < self.config.min_claim_half_extent
            || requested_half_extent > self.config.max_claim_half_extent
        {
            return Err(ClaimError::InvalidClaimSize);
        }
        let candidate = LandClaim::new(kingdom.claim.center, requested_half_extent);
        for other in &self.kingdoms {
            if other.id != kingdom.id
                && candidate.gap_between(&other.claim) < self.config.min_claim_distance
            {
                return Err(ClaimError::ClaimTooClose);
            }
        }
        if kingdom
            .farms
            .iter()
            .any(|farm| !candidate.contains(*farm))
        {
            return Err(ClaimError::FarmsOutsideClaim);
        }
        if [
            kingdom.capital,
            kingdom.barracks,
            kingdom.storehouse_upgrade,
        ]
        .into_iter()
        .flatten()
        .any(|building| !candidate.contains(building))
        {
            return Err(ClaimError::BuildingsOutsideClaim);
        }
        Ok(kingdom.id)
    }

    pub fn resize_claim(&mut self, actor: Uuid, requested_half_extent: i32) -> Result<i32, ClaimError> {
        let kingdom_id = self.validate_resize(actor, requested_half_extent)?;
        let kingdom = self
            .kingdom_by_id_mut(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?;
        let old = kingdom.claim.half_extent;
        kingdom.claim.half_extent = requested_half_extent;
        if let Err(error) = self.save() {
            warn!("Could not save claim resize: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                kingdom.claim.half_extent = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(requested_half_extent)
    }

    pub fn rename_kingdom(&mut self, actor: Uuid, name: &str) -> Result<String, ClaimError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_KINGDOM_NAME_LEN {
            return Err(ClaimError::InvalidName);
        }
        let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
        if kingdom.owner != actor {
            return Err(ClaimError::NotOwner);
        }
        let kingdom_id = kingdom.id;
        let old_name = kingdom.name.clone();
        if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
            kingdom.name = name.to_string();
        }
        if let Err(error) = self.save() {
            warn!("Could not save kingdom rename: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                kingdom.name = old_name;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(name.to_string())
    }

    /// Invite an online player to the actor's kingdom. The target accepts the
    /// invite with `/kingdom accept`.
    pub fn invite_player(
        &mut self,
        actor: Uuid,
        target: Uuid,
        _target_alias: String,
    ) -> Result<String, ClaimError> {
        if actor == target {
            return Err(ClaimError::TargetUnavailable);
        }
        if self.kingdom_of(target).is_some() {
            return Err(ClaimError::TargetAlreadyInKingdom);
        }
        let (kingdom_id, kingdom_name, inviter_alias) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !matches!(
                kingdom.role_of(actor),
                Some(KingdomRole::Owner | KingdomRole::Officer)
            ) {
                return Err(ClaimError::NotOwner);
            }
            (
                kingdom.id,
                kingdom.name.clone(),
                kingdom
                    .role_of(actor)
                    .map(|role| match role {
                        KingdomRole::Owner => kingdom.owner_alias.clone(),
                        _ => kingdom
                            .members
                            .iter()
                            .find(|member| member.uuid == actor)
                            .map(|member| member.alias.clone())
                            .unwrap_or_default(),
                    })
                    .unwrap_or_default(),
            )
        };
        self.pending_invites.insert(
            target,
            PendingInvite {
                kingdom_id,
                kingdom_name: kingdom_name.clone(),
                inviter_alias,
            },
        );
        Ok(kingdom_name)
    }

    pub fn pending_invite_for(&self, target: Uuid) -> Option<(String, String)> {
        self.pending_invites
            .get(&target)
            .map(|invite| (invite.kingdom_name.clone(), invite.inviter_alias.clone()))
    }

    pub fn decline_invite(&mut self, target: Uuid) -> bool {
        self.pending_invites.remove(&target).is_some()
    }

    pub fn accept_invite(&mut self, target: Uuid, alias: &str) -> Result<Uuid, ClaimError> {
        let invite = self
            .pending_invites
            .remove(&target)
            .ok_or(ClaimError::NoKingdom)?;
        if self.kingdom_of(target).is_some() {
            return Err(ClaimError::AlreadyInKingdom);
        }
        let kingdom = self
            .kingdom_by_id_mut(invite.kingdom_id)
            .ok_or(ClaimError::NoKingdom)?;
        if !kingdom.add_member(target, alias.to_string()) {
            return Err(ClaimError::TargetAlreadyInKingdom);
        }
        let kingdom_id = kingdom.id;
        if let Err(error) = self.save() {
            warn!("Could not save kingdom member: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                kingdom.remove_member(target);
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(kingdom_id)
    }

    pub fn leave_kingdom(&mut self, actor: Uuid) -> Result<String, ClaimError> {
        let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
        if kingdom.owner == actor {
            return Err(ClaimError::OwnerCannotLeave);
        }
        let kingdom_id = kingdom.id;
        let name = kingdom.name.clone();
        self.kingdom_by_id_mut(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .remove_member(actor);
        self.save_best_effort();
        Ok(name)
    }

    pub fn promote_officer(&mut self, actor: Uuid, target: Uuid) -> Result<(), ClaimError> {
        let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
        if kingdom.owner != actor {
            return Err(ClaimError::NotOwner);
        }
        let kingdom_id = kingdom.id;
        let changed = self
            .kingdom_by_id_mut(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .promote_officer(target);
        if !changed {
            return Err(ClaimError::TargetUnavailable);
        }
        self.save_best_effort();
        Ok(())
    }

    pub fn demote_officer(&mut self, actor: Uuid, target: Uuid) -> Result<(), ClaimError> {
        let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
        if kingdom.owner != actor {
            return Err(ClaimError::NotOwner);
        }
        let kingdom_id = kingdom.id;
        let changed = self
            .kingdom_by_id_mut(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .demote_officer(target);
        if !changed {
            return Err(ClaimError::TargetUnavailable);
        }
        self.save_best_effort();
        Ok(())
    }

    /// Recruit one NPC villager. Returns the spawn position (claim center) and
    /// the new villager count.
    pub fn recruit_villager(&mut self, actor: Uuid) -> Result<(Vec3<i32>, u32), ClaimError> {
        let (kingdom_id, spawn_pos, capacity) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !matches!(
                kingdom.role_of(actor),
                Some(KingdomRole::Owner | KingdomRole::Officer)
            ) {
                return Err(ClaimError::NotOwner);
            }
            (
                kingdom.id,
                kingdom.claim.center,
                kingdom.villager_capacity(&self.config),
            )
        };
        let cost = self.config.villager_recruit_cost;
        let mut deducted = false;
        let new_count = {
            let kingdom = self
                .kingdom_by_id_mut(kingdom_id)
                .ok_or(ClaimError::NoKingdom)?;
            if kingdom.villagers >= capacity {
                return Err(ClaimError::VillagerLimitReached);
            }
            if kingdom.treasury < cost {
                return Err(ClaimError::InsufficientTreasury);
            }
            if cost > 0 {
                kingdom.treasury -= cost;
                deducted = true;
            }
            kingdom.villagers += 1;
            kingdom.villagers
        };
        if let Err(error) = self.save() {
            warn!("Could not save recruited villager: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                kingdom.villagers = kingdom.villagers.saturating_sub(1);
                if deducted {
                    kingdom.treasury = kingdom.treasury.saturating_add(cost);
                }
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok((spawn_pos, new_count))
    }

    /// Add a farm plot at `pos`. The plot must be inside the actor's own claim
    /// and the actor must be its owner or an officer.
    pub fn add_farm(&mut self, actor: Uuid, pos: Vec3<i32>) -> Result<Uuid, ClaimError> {
        let (kingdom_id, max_farms) = {
            let kingdom = self.claim_at(pos).ok_or(ClaimError::NoClaim)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if kingdom.contains_farm(pos) {
                return Err(ClaimError::FarmLimitReached);
            }
            (kingdom.id, self.config.max_farms_per_claim)
        };
        let kingdom = self
            .kingdom_by_id_mut(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?;
        if kingdom.farms.len() as u32 >= max_farms {
            return Err(ClaimError::FarmLimitReached);
        }
        kingdom.farms.push(pos);
        if let Err(error) = self.save() {
            warn!("Could not save farm plot: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                kingdom.farms.retain(|farm| *farm != pos);
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(kingdom_id)
    }

    pub fn remove_farm_at(&mut self, pos: Vec3<i32>) -> Option<Uuid> {
        let kingdom = self
            .kingdoms
            .iter_mut()
            .find(|kingdom| kingdom.contains_farm(pos))?;
        kingdom.farms.retain(|farm| *farm != pos);
        let kingdom_id = kingdom.id;
        self.save_best_effort();
        Some(kingdom_id)
    }

    /// Place the kingdom's single Town Hall inside its claim. Only the owner
    /// may place it. It sets the kingdom capital and can raise the level to 2.
    /// Returns `(kingdom_id, leveled_up, level)`.
    pub fn add_town_hall(
        &mut self,
        actor: Uuid,
        pos: Vec3<i32>,
        day: u64,
    ) -> Result<(Uuid, bool, u32), ClaimError> {
        let config = self.config.clone();
        let kingdom_id = {
            let kingdom = self.claim_at(pos).ok_or(ClaimError::NoClaim)?;
            if kingdom.owner != actor {
                return Err(ClaimError::OwnerOnly);
            }
            if kingdom.capital.is_some() {
                return Err(ClaimError::BuildingLimitReached);
            }
            kingdom.id
        };
        let detail = format!("{}, {}, {}", pos.x, pos.y, pos.z);
        let (old_level, old_log_len, leveled_up, level) = {
            let kingdom = self
                .kingdom_by_id_mut(kingdom_id)
                .ok_or(ClaimError::NoKingdom)?;
            let old_level = kingdom.level;
            let old_log_len = kingdom.log.len();
            let was_town = kingdom.is_town(&config);
            kingdom.capital = Some(pos);
            kingdom.push_log(day, KingdomLogKind::CapitalSet, detail);
            let leveled_up_level = kingdom.recompute_level(&config);
            let now_town = kingdom.is_town(&config);
            let leveled_up = leveled_up_level || (now_town && !was_town);
            if leveled_up {
                let level_text = kingdom.level.to_string();
                kingdom.push_log(day, KingdomLogKind::LevelUp, level_text);
            }
            (old_level, old_log_len, leveled_up, kingdom.level)
        };
        if let Err(error) = self.save() {
            warn!("Could not save town hall: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                kingdom.capital = None;
                kingdom.level = old_level;
                kingdom.log.truncate(old_log_len);
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok((kingdom_id, leveled_up, level))
    }

    /// Place the single barracks, unlocked once the claim is a town.
    pub fn add_barracks(&mut self, actor: Uuid, pos: Vec3<i32>) -> Result<Uuid, ClaimError> {
        let kingdom_id = {
            let kingdom = self.claim_at(pos).ok_or(ClaimError::NoClaim)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if !kingdom.is_town(&self.config) {
                return Err(ClaimError::LevelTooLow);
            }
            if kingdom.barracks.is_some() {
                return Err(ClaimError::BuildingLimitReached);
            }
            kingdom.id
        };
        self.kingdom_by_id_mut(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .barracks = Some(pos);
        if let Err(error) = self.save() {
            warn!("Could not save barracks: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                kingdom.barracks = None;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(kingdom_id)
    }

    /// Place the single storehouse upgrade, unlocked once the claim is a town.
    pub fn add_storehouse_upgrade(
        &mut self,
        actor: Uuid,
        pos: Vec3<i32>,
    ) -> Result<Uuid, ClaimError> {
        let kingdom_id = {
            let kingdom = self.claim_at(pos).ok_or(ClaimError::NoClaim)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if !kingdom.is_town(&self.config) {
                return Err(ClaimError::LevelTooLow);
            }
            if kingdom.storehouse_upgrade.is_some() {
                return Err(ClaimError::BuildingLimitReached);
            }
            kingdom.id
        };
        self.kingdom_by_id_mut(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .storehouse_upgrade = Some(pos);
        if let Err(error) = self.save() {
            warn!("Could not save storehouse upgrade: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                kingdom.storehouse_upgrade = None;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(kingdom_id)
    }

    /// Remove the building at `pos` (Town Hall, barracks, or storehouse
    /// upgrade). Breaking the Town Hall clears the capital and recomputes the
    /// level. Used both for mining and for terrain-commit rollback.
    pub fn remove_building_at(&mut self, pos: Vec3<i32>) -> Option<Uuid> {
        let config = self.config.clone();
        let index = self.kingdoms.iter().position(|kingdom| {
            kingdom.capital == Some(pos)
                || kingdom.barracks == Some(pos)
                || kingdom.storehouse_upgrade == Some(pos)
        })?;
        let kingdom = &mut self.kingdoms[index];
        let kingdom_id = kingdom.id;
        if kingdom.capital == Some(pos) {
            kingdom.capital = None;
            let detail = format!("{}, {}, {}", pos.x, pos.y, pos.z);
            let rollback = kingdom.log.last().is_some_and(|entry| {
                entry.kind == KingdomLogKind::CapitalSet && entry.detail == detail
            }) || (kingdom.log.len() >= 2
                && kingdom.log[kingdom.log.len() - 1].kind == KingdomLogKind::LevelUp
                && kingdom.log[kingdom.log.len() - 2].kind == KingdomLogKind::CapitalSet
                && kingdom.log[kingdom.log.len() - 2].detail == detail);
            if rollback {
                if kingdom.log.last().is_some_and(|entry| entry.kind == KingdomLogKind::LevelUp) {
                    kingdom.log.pop();
                }
                if kingdom.log.last().is_some_and(|entry| entry.kind == KingdomLogKind::CapitalSet) {
                    kingdom.log.pop();
                }
            }
            let _ = kingdom.recompute_level(&config);
        }
        if kingdom.barracks == Some(pos) {
            kingdom.barracks = None;
        }
        if kingdom.storehouse_upgrade == Some(pos) {
            kingdom.storehouse_upgrade = None;
        }
        self.save_best_effort();
        Some(kingdom_id)
    }

    /// Recruit one army unit at the barracks from the treasury. The unit costs
    /// coins up front and adds daily upkeep until it deserts.
    pub fn recruit_unit(
        &mut self,
        actor: Uuid,
        kind: UnitKind,
        day: u64,
    ) -> Result<RecruitedUnit, ClaimError> {
        let config = self.config.clone();
        let unit = config.unit_config(kind).cloned().ok_or(ClaimError::UnknownUnit)?;
        let (kingdom_id, spawn_pos) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            let Some(barracks) = kingdom.barracks else {
                return Err(ClaimError::BarracksRequired);
            };
            if kingdom.units.len() as u32 >= config.max_units {
                return Err(ClaimError::UnitLimitReached);
            }
            (
                kingdom.id,
                barracks,
            )
        };
        let old_treasury;
        let old_level;
        let old_log_len;
        {
            let kingdom = self
                .kingdom_by_id_mut(kingdom_id)
                .ok_or(ClaimError::NoKingdom)?;
            if kingdom.treasury < unit.cost {
                return Err(ClaimError::InsufficientTreasury);
            }
            old_treasury = kingdom.treasury;
            old_level = kingdom.level;
            old_log_len = kingdom.log.len();
            kingdom.treasury -= unit.cost;
            kingdom.units.push(kind);
            kingdom.push_log(day, KingdomLogKind::UnitRecruited, kind.id().to_string());
            let _ = kingdom.recompute_level(&config);
        }
        let unit_count = self
            .kingdom_by_id(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .units
            .len() as u32;
        if let Err(error) = self.save() {
            warn!("Could not save recruited unit: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                kingdom.treasury = old_treasury;
                kingdom.level = old_level;
                kingdom.log.truncate(old_log_len);
                kingdom.units.pop();
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(RecruitedUnit {
            kingdom_id,
            spawn_pos,
            unit_count,
            max_units: config.max_units,
            cost: unit.cost,
            unit,
        })
    }

    /// Register a spawned villager NPC so its death can lower the count.
    pub fn register_villager_entity(&mut self, uid: Uid, kingdom_id: Uuid) {
        if self.kingdom_by_id(kingdom_id).is_some() {
            self.villager_entities.insert(uid, TrackedVillager { kingdom_id });
        }
    }

    /// Register a spawned unit NPC so live stats, defense orders, and death
    /// reconciliation can find it.
    pub fn register_unit_entity(
        &mut self,
        uid: Uid,
        kingdom_id: Uuid,
        kind: UnitKind,
        owner: Uuid,
    ) {
        if self.kingdom_by_id(kingdom_id).is_some() {
            self.unit_entities.insert(
                uid,
                TrackedUnit {
                    kingdom_id,
                    kind,
                    owner,
                },
            );
        }
    }

    pub fn tracked_villagers(&self) -> Vec<(Uid, Uuid)> {
        self.villager_entities
            .iter()
            .map(|(uid, tracked)| (*uid, tracked.kingdom_id))
            .collect()
    }

    pub fn tracked_units(&self) -> Vec<(Uid, Uuid, UnitKind)> {
        self.unit_entities
            .iter()
            .map(|(uid, tracked)| (*uid, tracked.kingdom_id, tracked.kind))
            .collect()
    }

    pub fn tracked_unit_owner(&self, uid: Uid) -> Option<Uuid> {
        self.unit_entities.get(&uid).map(|tracked| tracked.owner)
    }

    pub fn take_pending_villager_spawns(&mut self) -> Vec<PendingVillagerSpawn> {
        std::mem::take(&mut self.pending_villager_spawns)
    }

    pub fn push_pending_villager_spawn(&mut self, spawn: PendingVillagerSpawn) {
        self.pending_villager_spawns.push(spawn);
    }

    pub fn pending_villager_spawn_count(&self) -> usize { self.pending_villager_spawns.len() }

    pub fn take_pending_unit_spawns(&mut self) -> Vec<PendingUnitSpawn> {
        std::mem::take(&mut self.pending_unit_spawns)
    }

    pub fn push_pending_unit_spawn(&mut self, spawn: PendingUnitSpawn) {
        self.pending_unit_spawns.push(spawn);
    }

    pub fn pending_unit_spawn_count(&self) -> usize { self.pending_unit_spawns.len() }

    pub fn take_pending_defenses(&mut self) -> Vec<PendingDefense> {
        std::mem::take(&mut self.pending_defenses)
    }

    pub fn pending_defense_count(&self) -> usize { self.pending_defenses.len() }

    /// Resolve the job and world destination of a tracked villager, based on
    /// its stable order among the kingdom's villagers and the current job
    /// split from `job_counts`: farm plot, well, or storehouse.
    pub fn villager_job_target(&self, uid: Uid) -> Option<(VillagerJob, Vec3<f32>)> {
        let tracked = self.villager_entities.get(&uid)?;
        let kingdom = self.kingdom_by_id(tracked.kingdom_id)?;
        let mut uids: Vec<Uid> = self
            .villager_entities
            .iter()
            .filter(|(_, other)| other.kingdom_id == kingdom.id)
            .map(|(uid, _)| *uid)
            .collect();
        uids.sort_by_key(|uid| uid.0);
        let index = uids.iter().position(|other| *other == uid)? as u32;
        let (farm_workers, water_carriers, _) = kingdom.job_counts(&self.config);
        let (job, target) = if index < farm_workers {
            let farm = kingdom
                .farms
                .get(index as usize)
                .copied()
                .unwrap_or(kingdom.claim.center);
            (VillagerJob::Farm, Vec3::new(farm.x, farm.y, farm.z))
        } else if index < farm_workers.saturating_add(water_carriers) {
            // The claim's well stands at the Town Hall (or claim center).
            let well = kingdom.capital.unwrap_or(kingdom.claim.center);
            (VillagerJob::Water, Vec3::new(well.x, well.y, well.z))
        } else {
            let storehouse = kingdom
                .storehouse_upgrade
                .or(kingdom.capital)
                .unwrap_or(kingdom.claim.center);
            (VillagerJob::Haul, Vec3::new(storehouse.x, storehouse.y, storehouse.z))
        };
        Some((
            job,
            target.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0),
        ))
    }

    /// Reconcile tracked NPCs against an alive-Uid set. Dead villagers lower
    /// `villagers`; dead units are removed from the roster.
    pub fn reconcile_entities(&mut self, alive: &HashSet<Uid>) -> ReconcileReport {
        let dead: HashSet<Uid> = self
            .villager_entities
            .keys()
            .chain(self.unit_entities.keys())
            .filter(|uid| !alive.contains(uid))
            .copied()
            .collect();
        let empty = HashSet::new();
        self.reconcile_deaths_and_unloads(&dead, &empty, &empty)
    }

    /// Reconcile tracked NPCs. `dead` lowers counters and removes roster
    /// entries. `unloaded_*` are entities removed only because their chunk or
    /// owner unloaded: their counters stay, and they are queued to respawn
    /// when a player comes back near them.
    pub fn reconcile_deaths_and_unloads(
        &mut self,
        dead: &HashSet<Uid>,
        unloaded_villagers: &HashSet<Uid>,
        unloaded_units: &HashSet<Uid>,
    ) -> ReconcileReport {
        let dead_villagers: Vec<(Uid, Uuid)> = self
            .villager_entities
            .iter()
            .filter(|(uid, _)| dead.contains(uid))
            .map(|(uid, tracked)| (*uid, tracked.kingdom_id))
            .collect();
        let mut report = ReconcileReport::default();
        for (uid, kingdom_id) in dead_villagers {
            self.villager_entities.remove(&uid);
            self.villager_attack_marks.remove(&uid);
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                kingdom.villagers = kingdom.villagers.saturating_sub(1);
                report.villagers_removed = report.villagers_removed.saturating_add(1);
            }
        }
        let dead_units: Vec<(Uid, Uuid, UnitKind)> = self
            .unit_entities
            .iter()
            .filter(|(uid, _)| dead.contains(uid))
            .map(|(uid, tracked)| (*uid, tracked.kingdom_id, tracked.kind))
            .collect();
        for (uid, kingdom_id, kind) in dead_units {
            self.unit_entities.remove(&uid);
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                if let Some(index) = kingdom.units.iter().position(|entry| *entry == kind) {
                    kingdom.units.remove(index);
                    report.units_removed = report.units_removed.saturating_add(1);
                }
            }
        }
        if report.changed() {
            self.save_best_effort();
        }
        let mut respawn_villagers = Vec::new();
        let unloaded_villagers: Vec<(Uid, Uuid)> = self
            .villager_entities
            .iter()
            .filter(|(uid, _)| unloaded_villagers.contains(uid))
            .map(|(uid, tracked)| (*uid, tracked.kingdom_id))
            .collect();
        for (uid, kingdom_id) in unloaded_villagers {
            self.villager_entities.remove(&uid);
            if let Some(kingdom) = self.kingdom_by_id(kingdom_id) {
                let base = kingdom.capital.unwrap_or(kingdom.claim.center);
                respawn_villagers.push(PendingVillagerSpawn {
                    kingdom_id,
                    pos: villager_spawn_pos(base, uid.0.get() as u32 % 25),
                });
            }
        }
        self.pending_villager_spawns.extend(respawn_villagers);
        let mut respawn_units = Vec::new();
        let unloaded_units: Vec<(Uid, Uuid, UnitKind, Uuid)> = self
            .unit_entities
            .iter()
            .filter(|(uid, _)| unloaded_units.contains(uid))
            .map(|(uid, tracked)| (*uid, tracked.kingdom_id, tracked.kind, tracked.owner))
            .collect();
        for (uid, kingdom_id, kind, owner) in unloaded_units {
            self.unit_entities.remove(&uid);
            if let Some(kingdom) = self.kingdom_by_id(kingdom_id) {
                let base = kingdom.barracks.unwrap_or(kingdom.claim.center);
                respawn_units.push(PendingUnitSpawn {
                    kingdom_id,
                    kind,
                    pos: base + Vec3::new(uid.0.get() as i32 % 5 - 2, 0, 0),
                    owner,
                });
            }
        }
        self.pending_unit_spawns.extend(respawn_units);
        report
    }

    /// Queue a villager damage event as a claim attack if the attacker is not
    /// a member of the villager's kingdom. Returns the defense record once per
    /// damage instance.
    pub fn note_villager_attack(
        &mut self,
        villager_uid: Uid,
        attacker: Uuid,
        attacker_alias: &str,
        day: u64,
        change_instance: u64,
        villager_pos: Vec3<f32>,
    ) -> Option<ClaimDefense> {
        let tracked = *self.villager_entities.get(&villager_uid)?;
        let kingdom = self.kingdom_by_id(tracked.kingdom_id)?;
        if kingdom.is_member(attacker) {
            return None;
        }
        if self.villager_attack_marks.get(&villager_uid) == Some(&(change_instance, attacker)) {
            return None;
        }
        let claimed_pos = villager_pos.map(|e| e.floor() as i32);
        let claim_pos = if kingdom.claim.contains(claimed_pos) {
            claimed_pos
        } else {
            kingdom.claim.center
        };
        self.villager_attack_marks
            .insert(villager_uid, (change_instance, attacker));
        self.record_claim_attack_from(claim_pos, attacker_alias, attacker, day, Some(villager_pos))
    }

    /// Record a claim attack with its attacker UUID and queue nearby units to
    /// respond. Members of the kingdom do not trigger the unit response.
    fn record_claim_attack_from(
        &mut self,
        pos: Vec3<i32>,
        attacker: &str,
        attacker_uuid: Uuid,
        day: u64,
        defense_pos: Option<Vec3<f32>>,
    ) -> Option<ClaimDefense> {
        let defense = self.record_claim_attack(pos, attacker, day)?;
        let is_member = self
            .kingdom_by_id(defense.kingdom_id)
            .is_some_and(|kingdom| kingdom.is_member(attacker_uuid));
        if !is_member {
            self.pending_defenses.push(PendingDefense {
                kingdom_id: defense.kingdom_id,
                attacker: attacker_uuid,
                pos: defense_pos
                    .unwrap_or_else(|| pos.map(|e| e as f32) + Vec3::new(0.5, 0.5, 0.5)),
                day,
            });
        }
        Some(defense)
    }

    /// Record an unauthorized edit inside a claim as a claim attack, queue a
    /// real unit response for the attacker, and report the defenders (units and
    /// summed defense stat). Repeated attempts by the same attacker on the same
    /// day share one log line.
    pub fn record_claim_attack_for(
        &mut self,
        pos: Vec3<i32>,
        attacker: &str,
        attacker_uuid: Uuid,
        day: u64,
    ) -> Option<ClaimDefense> {
        self.record_claim_attack_from(pos, attacker, attacker_uuid, day, None)
    }

    /// Record an unauthorized edit inside a claim as a claim attack and report
    /// the defenders (units and summed defense stat). Repeated attempts by the
    /// same attacker on the same day share one log line.
    pub fn record_claim_attack(
        &mut self,
        pos: Vec3<i32>,
        attacker: &str,
        day: u64,
    ) -> Option<ClaimDefense> {
        let config = self.config.clone();
        let index = self.kingdoms.iter().position(|kingdom| kingdom.claim.contains(pos))?;
        let kingdom = &mut self.kingdoms[index];
        let defenders = kingdom.units.len().min(u32::MAX as usize) as u32;
        let defense_power = kingdom
            .units
            .iter()
            .filter_map(|kind| config.unit_config(*kind))
            .fold(0u32, |total, unit| total.saturating_add(unit.defense));
        let already_logged = kingdom.log.last().is_some_and(|entry| {
            entry.day == day
                && entry.kind == KingdomLogKind::ClaimAttacked
                && entry.detail == attacker
        });
        if !already_logged {
            kingdom.push_log(day, KingdomLogKind::ClaimAttacked, attacker.to_string());
        }
        let defense = ClaimDefense {
            kingdom_id: kingdom.id,
            defenders,
            defense_power,
        };
        self.save_best_effort();
        Some(defense)
    }

    /// Process a day boundary once: every kingdom pays farm yield based on its
    /// farms and villagers. Returns whether the day advanced and the reports.
    pub fn process_day(&mut self, day: u64) -> (bool, Vec<(Uuid, FarmYieldReport)>) {
        if day <= self.last_processed_day {
            return (false, Vec::new());
        }
        self.last_processed_day = day;
        let config = self.config.clone();
        let mut reports = Vec::new();
        for kingdom in &mut self.kingdoms {
            if let Some(report) = kingdom.apply_daily_yield(day, &config) {
                reports.push((kingdom.id, report));
            }
        }
        // Spawn real NPCs for villagers grown at this day boundary.
        let mut new_spawns = Vec::new();
        for (kingdom_id, report) in &reports {
            if report.villagers_grown == 0 {
                continue;
            }
            let Some(kingdom) = self.kingdom_by_id(*kingdom_id) else {
                continue;
            };
            let base = kingdom.capital.unwrap_or(kingdom.claim.center);
            let start = kingdom.villagers.saturating_sub(report.villagers_grown);
            for offset in 0..report.villagers_grown {
                new_spawns.push(PendingVillagerSpawn {
                    kingdom_id: *kingdom_id,
                    pos: villager_spawn_pos(base, start + offset),
                });
            }
        }
        self.pending_villager_spawns.extend(new_spawns);
        self.save_best_effort();
        (true, reports)
    }

    /// Check whether a player can edit a block at `pos`. Returns `Some(true)`
    /// for owner/officers of the claim at `pos`, `Some(false)` for anyone else,
    /// and `None` when no claim covers `pos`.
    pub fn claim_build_permission(&self, player: Uuid, pos: Vec3<i32>) -> Option<bool> {
        self.claim_at(pos).map(|kingdom| kingdom.can_build(player))
    }
}

fn villager_spawn_pos(base: Vec3<i32>, index: u32) -> Vec3<i32> {
    let x = (index % 5) as i32 - 2;
    let y = (index / 5) as i32 - 1;
    base + Vec3::new(x, y, 0)
}

/// Localized chat message for a claim or kingdom action error.
pub fn claim_error_message(error: ClaimError) -> Content {
    Content::localized(match error {
        ClaimError::AlreadyInKingdom => "command-kingdom-error-already_in_kingdom",
        ClaimError::ClaimLimitReached => "command-kingdom-error-claim_limit",
        ClaimError::ClaimTooClose => "command-kingdom-error-too_close",
        ClaimError::InvalidClaimSize => "command-kingdom-error-invalid_size",
        ClaimError::FarmsOutsideClaim => "command-kingdom-error-farms_outside",
        ClaimError::BuildingsOutsideClaim => "command-kingdom-error-buildings_outside",
        ClaimError::FarmLimitReached => "command-kingdom-error-farm_limit",
        ClaimError::VillagerLimitReached => "command-kingdom-error-villager_limit",
        ClaimError::InsufficientTreasury => "command-kingdom-error-treasury",
        ClaimError::NoKingdom => "command-kingdom-error-no_kingdom",
        ClaimError::NoClaim => "command-kingdom-error-no_claim",
        ClaimError::NotOwner => "command-kingdom-error-not_officer",
        ClaimError::OwnerOnly => "command-kingdom-error-owner_only",
        ClaimError::LevelTooLow => "command-kingdom-error-level",
        ClaimError::BuildingLimitReached => "command-kingdom-error-building_limit",
        ClaimError::BarracksRequired => "command-kingdom-error-barracks",
        ClaimError::UnitLimitReached => "command-kingdom-error-unit_limit",
        ClaimError::UnknownUnit => "command-kingdom-error-unknown_unit",
        ClaimError::TargetAlreadyInKingdom => "command-kingdom-error-target_busy",
        ClaimError::TargetUnavailable => "command-kingdom-error-target_unavailable",
        ClaimError::InvalidName => "command-kingdom-error-invalid_name",
        ClaimError::OwnerCannotLeave => "command-kingdom-error-owner_cannot_leave",
        ClaimError::StorageUnavailable => "command-kingdom-error-storage",
    })
}

/// Map a claim error to the client-facing terrain edit refusal reason.
pub fn claim_error_to_reject_reason(error: ClaimError) -> TerrainEditRejectReason {
    match error {
        ClaimError::AlreadyInKingdom => TerrainEditRejectReason::AlreadyInKingdom,
        ClaimError::ClaimLimitReached => TerrainEditRejectReason::ClaimLimitReached,
        ClaimError::ClaimTooClose => TerrainEditRejectReason::ClaimTooClose,
        ClaimError::NoClaim => TerrainEditRejectReason::ClaimRequired,
        ClaimError::FarmLimitReached => TerrainEditRejectReason::ClaimLimitReached,
        ClaimError::StorageUnavailable => TerrainEditRejectReason::StorageUnavailable,
        _ => TerrainEditRejectReason::ClaimDenied,
    }
}

/// Send the current kingdom view (or `None`) to every online player.
pub fn broadcast_kingdom_views(
    kingdoms: &KingdomManager,
    players: &ReadStorage<'_, Player>,
    clients: &ReadStorage<'_, Client>,
) {
    for (player, client) in (players, clients).join() {
        client.send_fallible(ServerGeneral::KingdomUpdate(
            kingdoms.view_for(player.uuid()),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{settings::PlayerEditPolicy, terrain_editing::check_edit_permission};
    use common_state::AreasContainer;

    fn temp_data_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("amalgam-kingdom-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn manager_at(dir: &Path) -> KingdomManager {
        KingdomManager::new(dir, KingdomConfig::default())
    }

    #[test]
    fn land_claim_limits_one_per_player_size_and_distance() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner_a = Uuid::new_v4();
        let owner_b = Uuid::new_v4();
        let first = manager
            .found_kingdom(
                owner_a,
                "Alice".to_string(),
                Vec3::new(0, 0, 64),
                24,
                10,
            )
            .unwrap();
        assert_eq!(first.claim.half_extent, 24);
        assert_eq!(
            manager.found_kingdom(
                owner_a,
                "Alice".to_string(),
                Vec3::new(500, 500, 64),
                24,
                10
            ),
            Err(ClaimError::AlreadyInKingdom)
        );
        // Overlaps first claim (gap 0 < 16).
        assert_eq!(
            manager.found_kingdom(
                owner_b,
                "Bob".to_string(),
                Vec3::new(30, 0, 64),
                24,
                10
            ),
            Err(ClaimError::ClaimTooClose)
        );
        // Gap = 65 - 24 - 24 = 17 >= 16.
        let second = manager
            .found_kingdom(
                owner_b,
                "Bob".to_string(),
                Vec3::new(65, 0, 64),
                24,
                10,
            )
            .unwrap();
        assert_eq!(second.claim.center, Vec3::new(65, 0, 64));
        // Resize beyond the configured maximum is rejected.
        assert_eq!(
            manager.resize_claim(owner_a, 99),
            Err(ClaimError::InvalidClaimSize)
        );
        // Gap = 65 - half_extent - 24: 26 leaves 15 (< 16) and is rejected,
        // while 25 leaves 16 and is accepted.
        assert_eq!(
            manager.resize_claim(owner_a, 26),
            Err(ClaimError::ClaimTooClose)
        );
        assert_eq!(manager.resize_claim(owner_a, 25), Ok(25));
        // A resize cannot leave existing farm plots outside the claim.
        manager.add_farm(owner_a, Vec3::new(20, 0, 64)).unwrap();
        assert_eq!(
            manager.resize_claim(owner_a, 16),
            Err(ClaimError::FarmsOutsideClaim)
        );
        // Spawning with an excessive size is clamped to the maximum.
        let owner_c = Uuid::new_v4();
        let clamped = manager
            .found_kingdom(
                owner_c,
                "Carol".to_string(),
                Vec3::new(2000, 2000, 64),
                1000,
                10,
            )
            .unwrap();
        assert_eq!(clamped.claim.half_extent, 48);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn permissions_allow_owner_and_officers_only_inside_claim() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        let officer = Uuid::new_v4();
        let member = Uuid::new_v4();
        let stranger = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Owner".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let kingdom_id = manager.kingdom_of(owner).unwrap().id;
        manager
            .kingdom_by_id_mut(kingdom_id)
            .unwrap()
            .add_member(officer, "Officer".to_string());
        manager
            .kingdom_by_id_mut(kingdom_id)
            .unwrap()
            .add_member(member, "Member".to_string());
        manager.promote_officer(owner, officer).unwrap();
        let areas = AreasContainer::default();
        let inside = Vec3::new(10, -5, 64);
        let outside = Vec3::new(100, 100, 64);
        assert_eq!(
            check_edit_permission(
                PlayerEditPolicy::Disabled,
                None,
                &areas,
                &manager,
                Some(owner),
                inside
            ),
            Ok(())
        );
        assert_eq!(
            check_edit_permission(
                PlayerEditPolicy::Disabled,
                None,
                &areas,
                &manager,
                Some(officer),
                inside
            ),
            Ok(())
        );
        assert_eq!(
            check_edit_permission(
                PlayerEditPolicy::Disabled,
                None,
                &areas,
                &manager,
                Some(member),
                inside
            ),
            Err(TerrainEditRejectReason::ClaimDenied)
        );
        assert_eq!(
            check_edit_permission(
                PlayerEditPolicy::Disabled,
                None,
                &areas,
                &manager,
                Some(stranger),
                inside
            ),
            Err(TerrainEditRejectReason::ClaimDenied)
        );
        // Outside any claim, the normal edit policy still applies.
        assert_eq!(
            check_edit_permission(
                PlayerEditPolicy::Disabled,
                None,
                &areas,
                &manager,
                Some(stranger),
                outside
            ),
            Err(TerrainEditRejectReason::NoPermission)
        );
        assert_eq!(
            check_edit_permission(
                PlayerEditPolicy::ServerWide,
                None,
                &areas,
                &manager,
                Some(stranger),
                inside
            ),
            Err(TerrainEditRejectReason::ClaimDenied)
        );
        // Admin CanBuild bypasses claim restrictions.
        let admin_build = common::comp::CanBuild {
            enabled: true,
            build_areas: Default::default(),
        };
        assert_eq!(
            check_edit_permission(
                PlayerEditPolicy::Disabled,
                Some(&admin_build),
                &areas,
                &manager,
                Some(stranger),
                inside
            ),
            Ok(())
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn farms_yield_once_per_day_based_on_villagers() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Owner".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let farm_pos = Vec3::new(2, 2, 64);
        manager.add_farm(owner, farm_pos).unwrap();
        // One farm grows one villager on the first day, who then works it.
        let (advanced, reports) = manager.process_day(11);
        assert!(advanced);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].1.villagers_grown, 1);
        assert_eq!(reports[0].1.worked_farms, 1);
        assert_eq!(reports[0].1.treasury_gained, 10);
        assert_eq!(reports[0].1.storehouse_gained, 2);
        let view = manager.view_for(owner).unwrap();
        assert_eq!(view.treasury, 10);
        assert_eq!(view.villagers, 1);
        assert_eq!(view.villager_capacity, 1);
        assert_eq!(view.storehouse.values().sum::<u64>(), 2);
        // Same day cannot yield twice.
        let (advanced, reports) = manager.process_day(11);
        assert!(!advanced);
        assert!(reports.is_empty());
        assert_eq!(manager.view_for(owner).unwrap().treasury, 10);
        // Next day yields again without extra growth past capacity.
        let (advanced, reports) = manager.process_day(12);
        assert!(advanced);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].1.villagers_grown, 0);
        assert_eq!(manager.view_for(owner).unwrap().treasury, 20);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn town_hall_owner_only_levels_up_and_unlocks_town_buildings() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        let officer = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Owner".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let kingdom_id = manager.kingdom_of(owner).unwrap().id;
        manager
            .kingdom_by_id_mut(kingdom_id)
            .unwrap()
            .add_member(officer, "Officer".to_string());
        manager.promote_officer(owner, officer).unwrap();
        // Only the owner can place a Town Hall, and only inside a claim.
        assert_eq!(
            manager.add_town_hall(officer, Vec3::new(1, 1, 64), 10),
            Err(ClaimError::OwnerOnly)
        );
        assert_eq!(
            manager.add_town_hall(owner, Vec3::new(300, 300, 64), 10),
            Err(ClaimError::NoClaim)
        );
        // Barracks and storehouse upgrade stay locked at hamlet level.
        assert_eq!(
            manager.add_barracks(owner, Vec3::new(2, 2, 64)),
            Err(ClaimError::LevelTooLow)
        );
        assert_eq!(
            manager.add_storehouse_upgrade(owner, Vec3::new(3, 3, 64)),
            Err(ClaimError::LevelTooLow)
        );
        let (_, leveled_up, level) = manager
            .add_town_hall(owner, Vec3::new(1, 1, 64), 10)
            .unwrap();
        assert!(!leveled_up);
        assert_eq!(level, 1);
        assert_eq!(manager.kingdom_of(owner).unwrap().capital, Some(Vec3::new(1, 1, 64)));
        assert!(manager.kingdom_of(owner).unwrap().has_town_hall());
        assert!(
            manager
                .kingdom_of(owner)
                .unwrap()
                .log
                .iter()
                .any(|entry| entry.kind == KingdomLogKind::CapitalSet)
        );
        // A second Town Hall is refused.
        assert_eq!(
            manager.add_town_hall(owner, Vec3::new(4, 4, 64), 10),
            Err(ClaimError::BuildingLimitReached)
        );
        // Two farms plus the Town Hall hold four villagers; daily growth
        // raises the level to 2, which writes a level-up log line.
        manager.add_farm(owner, Vec3::new(2, 2, 64)).unwrap();
        manager.add_farm(owner, Vec3::new(3, 2, 64)).unwrap();
        let view = manager.view_for(owner).unwrap();
        assert_eq!(view.villager_capacity, 4);
        for day in 11..=13 {
            let (_, reports) = manager.process_day(day);
            assert!(reports.iter().all(|(_, report)| !report.leveled_up));
            assert_eq!(manager.view_for(owner).unwrap().level, 1);
        }
        let (_, reports) = manager.process_day(14);
        assert_eq!(reports.len(), 1);
        assert!(reports[0].1.leveled_up);
        let view = manager.view_for(owner).unwrap();
        assert_eq!(view.level, 2);
        assert_eq!(view.villagers, 4);
        assert!(
            manager
                .kingdom_of(owner)
                .unwrap()
                .log
                .iter()
                .any(|entry| entry.kind == KingdomLogKind::LevelUp && entry.detail == "2")
        );
        // Town level unlocks the two town buildings, one each.
        assert_eq!(manager.add_barracks(owner, Vec3::new(2, 2, 64)), Ok(kingdom_id));
        assert_eq!(
            manager.add_barracks(owner, Vec3::new(5, 5, 64)),
            Err(ClaimError::BuildingLimitReached)
        );
        assert_eq!(
            manager.add_storehouse_upgrade(owner, Vec3::new(3, 2, 64)),
            Ok(kingdom_id)
        );
        assert_eq!(
            manager.add_storehouse_upgrade(owner, Vec3::new(6, 6, 64)),
            Err(ClaimError::BuildingLimitReached)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn barracks_units_cost_upkeep_cap_and_claim_attack_log() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Owner".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        // Without a barracks, unit recruitment is refused.
        assert_eq!(
            manager.recruit_unit(owner, UnitKind::Militia, 10),
            Err(ClaimError::BarracksRequired)
        );
        manager
            .add_town_hall(owner, Vec3::new(1, 1, 64), 10)
            .unwrap();
        manager.add_farm(owner, Vec3::new(2, 2, 64)).unwrap();
        manager.add_farm(owner, Vec3::new(3, 2, 64)).unwrap();
        for day in 11..=14 {
            manager.process_day(day);
        }
        assert_eq!(manager.view_for(owner).unwrap().level, 2);
        assert_eq!(manager.add_barracks(owner, Vec3::new(2, 2, 64)), Ok(manager.kingdom_of(owner).unwrap().id));
        // Treasury has 70 coins from four days of farm yield.
        assert_eq!(manager.view_for(owner).unwrap().treasury, 70);
        // Knight costs 50: with only 40 coins in the treasury it is refused.
        manager
            .kingdom_by_id_mut(manager.kingdom_of(owner).unwrap().id)
            .unwrap()
            .treasury = 40;
        assert_eq!(
            manager.recruit_unit(owner, UnitKind::Knight, 14),
            Err(ClaimError::InsufficientTreasury)
        );
        // Give the test treasury enough to recruit all three unit types.
        manager.kingdom_by_id_mut(manager.kingdom_of(owner).unwrap().id).unwrap().treasury = 1000;
        let militia = manager.recruit_unit(owner, UnitKind::Militia, 14).unwrap();
        assert_eq!(militia.cost, 20);
        assert_eq!(militia.unit.kind, UnitKind::Militia);
        assert_eq!(militia.unit_count, 1);
        let archer = manager.recruit_unit(owner, UnitKind::Archer, 14).unwrap();
        assert_eq!(archer.cost, 30);
        let knight = manager.recruit_unit(owner, UnitKind::Knight, 14).unwrap();
        assert_eq!(knight.cost, 50);
        let view = manager.view_for(owner).unwrap();
        assert_eq!(view.treasury, 900);
        assert_eq!(view.units, vec![UnitKind::Militia, UnitKind::Archer, UnitKind::Knight]);
        assert_eq!(view.upkeep, 8);
        assert_eq!(view.max_units, 3);
        assert_eq!(
            manager.recruit_unit(owner, UnitKind::Militia, 14),
            Err(ClaimError::UnitLimitReached)
        );
        assert!(
            manager
                .kingdom_of(owner)
                .unwrap()
                .log
                .iter()
                .any(|entry| entry.kind == KingdomLogKind::UnitRecruited && entry.detail == "militia")
        );
        // Low treasury with no farm income: the militia is paid and the other
        // two units desert when upkeep cannot be covered.
        {
            let kingdom = manager.kingdom_by_id_mut(view.id).unwrap();
            kingdom.treasury = 3;
            kingdom.farms.clear();
        }
        let (_, reports) = manager.process_day(15);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].1.upkeep_paid, 2);
        assert_eq!(reports[0].1.units_deserted, 2);
        let view = manager.view_for(owner).unwrap();
        assert_eq!(view.treasury, 1);
        assert_eq!(view.units, vec![UnitKind::Militia]);
        // An unauthorized claim edit records a claim-attack log line and
        // reports the remaining defender and its defense power.
        let defense = manager
            .record_claim_attack(Vec3::new(4, 4, 64), "Raider", 16)
            .unwrap();
        assert_eq!(defense.defenders, 1);
        assert_eq!(defense.defense_power, militia.unit.defense);
        let log_count = manager
            .kingdom_of(owner)
            .unwrap()
            .log
            .iter()
            .filter(|entry| entry.kind == KingdomLogKind::ClaimAttacked)
            .count();
        assert_eq!(log_count, 1);
        assert_eq!(manager.kingdom_of(owner).unwrap().log.last().unwrap().detail, "Raider");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn town_hall_units_and_log_survive_restart() {
        let dir = temp_data_dir();
        let owner = Uuid::new_v4();
        let capital = Vec3::new(1, 1, 64);
        let barracks = Vec3::new(2, 2, 64);
        {
            let mut manager = manager_at(&dir);
            manager
                .found_kingdom(owner, "Owner".to_string(), Vec3::new(0, 0, 64), 24, 10)
                .unwrap();
            manager.add_town_hall(owner, capital, 10).unwrap();
            manager.add_farm(owner, Vec3::new(3, 2, 64)).unwrap();
            manager.add_farm(owner, Vec3::new(4, 2, 64)).unwrap();
            for day in 11..=14 {
                manager.process_day(day);
            }
            manager.add_barracks(owner, barracks).unwrap();
            manager.recruit_unit(owner, UnitKind::Militia, 14).unwrap();
        }
        let manager = manager_at(&dir);
        let kingdom = manager.kingdom_of(owner).expect("kingdom persisted");
        assert_eq!(kingdom.capital, Some(capital));
        assert_eq!(kingdom.barracks, Some(barracks));
        assert_eq!(kingdom.level, 2);
        assert_eq!(kingdom.units, vec![UnitKind::Militia]);
        assert_eq!(manager.pending_unit_spawn_count(), 1);
        assert!(kingdom.log.iter().any(|entry| entry.kind == KingdomLogKind::Founded));
        assert!(kingdom.log.iter().any(|entry| entry.kind == KingdomLogKind::CapitalSet));
        assert!(kingdom.log.iter().any(|entry| entry.kind == KingdomLogKind::LevelUp));
        assert!(kingdom.log.iter().any(|entry| entry.kind == KingdomLogKind::UnitRecruited));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn claim_membership_and_yield_survive_restart() {
        let dir = temp_data_dir();
        let owner = Uuid::new_v4();
        let member = Uuid::new_v4();
        {
            let mut manager = manager_at(&dir);
            manager
                .found_kingdom(owner, "Owner".to_string(), Vec3::new(0, 0, 64), 24, 10)
                .unwrap();
            manager
                .rename_kingdom(owner, "Amalgam")
                .unwrap();
            manager
                .invite_player(owner, member, "Member".to_string())
                .unwrap();
            manager.accept_invite(member, "Member").unwrap();
            manager.promote_officer(owner, member).unwrap();
            let farm_pos = Vec3::new(3, 4, 64);
            manager.add_farm(owner, farm_pos).unwrap();
            manager.recruit_villager(owner).unwrap();
            let (advanced, reports) = manager.process_day(11);
            assert!(advanced);
            assert_eq!(reports.len(), 1);
        }
        // Reload from the same directory.
        let mut manager = manager_at(&dir);
        let kingdom = manager.kingdom_of(owner).expect("kingdom persisted");
        assert_eq!(kingdom.name, "Amalgam");
        assert_eq!(kingdom.owner, owner);
        assert_eq!(kingdom.members.len(), 1);
        assert_eq!(kingdom.members[0].uuid, member);
        assert_eq!(kingdom.members[0].role, KingdomRole::Officer);
        assert!(kingdom.can_build(owner));
        assert!(kingdom.can_build(member));
        assert_eq!(kingdom.claim, LandClaim::new(Vec3::new(0, 0, 64), 24));
        assert_eq!(kingdom.farms, vec![Vec3::new(3, 4, 64)]);
        assert_eq!(kingdom.storehouse.get("common.items.food.carrot").copied(), Some(2));
        assert_eq!(
            manager
                .claim_at(Vec3::new(3, 4, 64))
                .map(|kingdom| kingdom.id),
            Some(kingdom.id)
        );
        assert_eq!(kingdom.treasury, 10);
        assert_eq!(kingdom.villagers, 1);
        // Same day stays processed after restart.
        let (advanced, reports) = manager.process_day(11);
        assert!(!advanced);
        assert!(reports.is_empty());
        let (advanced, reports) = manager.process_day(12);
        assert!(advanced);
        assert_eq!(reports.len(), 1);
        assert_eq!(manager.kingdom_of(owner).unwrap().treasury, 20);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn claim_resize_cannot_strand_kingdom_buildings_outside() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Owner".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        manager
            .add_town_hall(owner, Vec3::new(1, 1, 64), 10)
            .unwrap();
        manager.add_farm(owner, Vec3::new(2, 2, 64)).unwrap();
        manager.add_farm(owner, Vec3::new(3, 2, 64)).unwrap();
        for day in 11..=14 {
            manager.process_day(day);
        }
        assert_eq!(manager.view_for(owner).unwrap().level, 2);
        manager.add_barracks(owner, Vec3::new(20, 0, 64)).unwrap();
        manager
            .add_storehouse_upgrade(owner, Vec3::new(-20, 0, 64))
            .unwrap();
        assert_eq!(
            manager.resize_claim(owner, 8),
            Err(ClaimError::BuildingsOutsideClaim)
        );
        // Once the outer buildings are removed the same resize is allowed.
        manager.remove_building_at(Vec3::new(20, 0, 64));
        assert_eq!(
            manager.resize_claim(owner, 8),
            Err(ClaimError::BuildingsOutsideClaim)
        );
        manager.remove_building_at(Vec3::new(-20, 0, 64));
        assert_eq!(manager.resize_claim(owner, 8), Ok(8));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn spawn_and_death_reconcile_updates_counts_and_roster() {
        use common::uid::Uid;
        use std::num::NonZeroU64;
        let uid = |n: u64| Uid(NonZeroU64::new(n).unwrap());
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Owner".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        manager.add_town_hall(owner, Vec3::new(1, 1, 64), 10).unwrap();
        manager.add_farm(owner, Vec3::new(2, 2, 64)).unwrap();
        manager.add_farm(owner, Vec3::new(3, 2, 64)).unwrap();
        for day in 11..=14 {
            manager.process_day(day);
        }
        let kingdom_id = manager.kingdom_of(owner).unwrap().id;
        // Daily growth queued one spawn event per grown villager.
        assert_eq!(manager.pending_villager_spawn_count(), 4);
        let spawns = manager.take_pending_villager_spawns();
        assert_eq!(spawns.len(), 4);
        assert!(spawns.iter().all(|spawn| spawn.kingdom_id == kingdom_id));
        let villagers = [uid(101), uid(102), uid(103), uid(104)];
        for villager in villagers {
            manager.register_villager_entity(villager, kingdom_id);
        }
        // All alive: nothing changes. The tracked job targets cover farm,
        // well, and storehouse work.
        let alive: HashSet<Uid> = villagers.into_iter().collect();
        assert_eq!(manager.reconcile_entities(&alive), ReconcileReport::default());
        assert_eq!(manager.kingdom_of(owner).unwrap().villagers, 4);
        let jobs: Vec<VillagerJob> = villagers
            .iter()
            .map(|uid| manager.villager_job_target(*uid).unwrap().0)
            .collect();
        assert_eq!(jobs[0], VillagerJob::Farm);
        assert_eq!(jobs[1], VillagerJob::Farm);
        assert!(jobs.iter().any(|job| *job == VillagerJob::Water));

        manager.add_barracks(owner, Vec3::new(4, 2, 64)).unwrap();
        manager
            .kingdom_by_id_mut(kingdom_id)
            .unwrap()
            .treasury = 500;
        manager.recruit_unit(owner, UnitKind::Militia, 14).unwrap();
        manager.recruit_unit(owner, UnitKind::Knight, 14).unwrap();
        manager.register_unit_entity(uid(201), kingdom_id, UnitKind::Militia, owner);
        manager.register_unit_entity(uid(202), kingdom_id, UnitKind::Knight, owner);

        // One villager and the knight die.
        let survivors: HashSet<Uid> = [uid(101), uid(102), uid(103), uid(201)]
            .into_iter()
            .collect();
        let report = manager.reconcile_entities(&survivors);
        assert_eq!(report.villagers_removed, 1);
        assert_eq!(report.units_removed, 1);
        assert!(report.changed());
        let view = manager.view_for(owner).unwrap();
        assert_eq!(view.villagers, 3);
        assert_eq!(view.units, vec![UnitKind::Militia]);
        assert_eq!(manager.tracked_villagers().len(), 3);
        assert_eq!(manager.tracked_units().len(), 1);
        // Reconciling again is a no-op.
        assert_eq!(manager.reconcile_entities(&survivors), ReconcileReport::default());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unloaded_npcs_queue_respawn_without_losing_counters() {
        use common::uid::Uid;
        use std::num::NonZeroU64;
        let uid = |n: u64| Uid(NonZeroU64::new(n).unwrap());
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Owner".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        manager.add_town_hall(owner, Vec3::new(1, 1, 64), 10).unwrap();
        manager.add_farm(owner, Vec3::new(2, 2, 64)).unwrap();
        manager.add_farm(owner, Vec3::new(3, 2, 64)).unwrap();
        for day in 11..=14 {
            manager.process_day(day);
        }
        let _ = manager.take_pending_villager_spawns();
        let kingdom_id = manager.kingdom_of(owner).unwrap().id;
        manager.register_villager_entity(uid(501), kingdom_id);
        manager.add_barracks(owner, Vec3::new(4, 2, 64)).unwrap();
        manager.recruit_unit(owner, UnitKind::Militia, 14).unwrap();
        manager.register_unit_entity(uid(502), kingdom_id, UnitKind::Militia, owner);
        let unloaded_villagers = HashSet::from([uid(501)]);
        let unloaded_units = HashSet::from([uid(502)]);
        let report = manager.reconcile_deaths_and_unloads(
            &HashSet::new(),
            &unloaded_villagers,
            &unloaded_units,
        );
        assert_eq!(report, ReconcileReport::default());
        let view = manager.view_for(owner).unwrap();
        assert_eq!(view.villagers, 4);
        assert_eq!(view.units, vec![UnitKind::Militia]);
        assert_eq!(manager.tracked_villagers().len(), 0);
        assert_eq!(manager.tracked_units().len(), 0);
        assert_eq!(manager.pending_villager_spawn_count(), 1);
        assert_eq!(manager.pending_unit_spawn_count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn claim_and_villager_attacks_queue_nearest_defense() {
        use common::uid::Uid;
        use std::num::NonZeroU64;
        let uid = |n: u64| Uid(NonZeroU64::new(n).unwrap());
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        let raider = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Owner".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        manager.add_town_hall(owner, Vec3::new(1, 1, 64), 10).unwrap();
        manager.add_farm(owner, Vec3::new(2, 2, 64)).unwrap();
        let kingdom_id = manager.kingdom_of(owner).unwrap().id;
        {
            let kingdom = manager.kingdom_by_id_mut(kingdom_id).unwrap();
            kingdom.villagers = 4;
            kingdom.level = 2;
            kingdom.treasury = 500;
        }
        manager.add_barracks(owner, Vec3::new(4, 2, 64)).unwrap();
        manager.recruit_unit(owner, UnitKind::Militia, 14).unwrap();
        manager.register_unit_entity(uid(301), kingdom_id, UnitKind::Militia, owner);
        manager.register_villager_entity(uid(401), kingdom_id);

        let defense = manager
            .record_claim_attack_for(Vec3::new(3, 3, 64), "Raider", raider, 15)
            .unwrap();
        assert_eq!(defense.defenders, 1);
        assert_eq!(manager.pending_defense_count(), 1);
        let pending = manager.take_pending_defenses();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].kingdom_id, kingdom_id);
        assert_eq!(pending[0].attacker, raider);

        // A kingdom member editing a claim block does not call the units.
        assert!(manager
            .record_claim_attack_for(Vec3::new(3, 3, 64), "Owner", owner, 15)
            .is_some());
        assert_eq!(manager.pending_defense_count(), 0);

        // A villager hit by an outsider logs one attack and queues one defense
        // at the villager's real position.
        let villager_pos = Vec3::new(2.5, 2.5, 65.0);
        let hit = manager
            .note_villager_attack(uid(401), raider, "Raider", 15, 77, villager_pos)
            .unwrap();
        assert_eq!(hit.defenders, 1);
        assert_eq!(manager.pending_defense_count(), 1);
        let pending = manager.take_pending_defenses();
        assert_eq!(pending[0].pos, villager_pos);
        // Same damage instance does not alert twice.
        assert!(manager
            .note_villager_attack(uid(401), raider, "Raider", 15, 77, villager_pos)
            .is_none());
        assert_eq!(manager.pending_defense_count(), 0);
        // A kingdom member hitting own villager is not an outside attack.
        assert!(manager
            .note_villager_attack(uid(401), owner, "Owner", 15, 78, villager_pos)
            .is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_state_is_preserved_and_manager_starts_empty() {
        let dir = temp_data_dir();
        let root = dir.join("kingdoms");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("state.ron"), "this is not valid ron").unwrap();
        let manager = manager_at(&dir);
        assert!(manager.kingdoms().is_empty());
        let entries: Vec<_> = fs::read_dir(&root).unwrap().flatten().collect();
        assert!(entries.iter().any(|entry| entry.file_name().to_string_lossy().contains("corrupt")));
        let _ = fs::remove_dir_all(&dir);
    }
}
