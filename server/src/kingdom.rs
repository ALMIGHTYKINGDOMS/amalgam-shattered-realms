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
    comp::{ChatType, Content, Energy, Health, HealthChange, Inventory, Player},
    nobility::{
        CourtDecision, CourtReport, CrimeKind, CrimeReport, District, DistrictFeud, DistrictMapView,
        FestivalDay, Guild, GuildTrade, JailTerm, MAX_DISTRICT_TAX_RATE, MAX_NOBLE_TITLE_LEN, Noble,
        NobleRank, Retinue, WorkPriority, FEUD_DURATION_DAYS, FEUD_PEACE_COST_COINS,
        FESTIVAL_COST_COINS, FESTIVAL_MARKET_BONUS_PERCENT, FESTIVAL_STALL_BONUS_PERCENT,
    },
    kingdom::{
        ArmyPhase, BuildCancelReport, BuildJob, BuildJobKind, BuildingKind, BuildingUpgradeReport,
        ClaimDefense, ClaimError, ContractKind, DiplomacyState, DiplomacyView, DramaReport,
        EnchantAbility, EnchantReport, FarmYieldReport, FestivalReport, Kingdom, KingdomConfig,
        KingdomContract, KingdomLogKind, KingdomOffice, KingdomRole, KingdomSuccession,
        KingdomTown, KingdomView, KingdomWar, LandClaim, LedgerEntry, RoleRaidReport,
        StructureKind, TownBuildingKind, TownNeedKind, TownNeedTargetView, TradeOffer,
        TradeOfferView, TradePact, TradePactView, TradeTargetView, UnitKind, UnitTypeConfig,
        VillagerRole, WarTargetView, WarView,
    },
};
use common_net::msg::{ServerGeneral, server::TerrainEditRejectReason};
use serde::{Deserialize, Serialize};
use specs::{Join, ReadStorage};
use tracing::{info, warn};
use common::{uid::Uid, uuid::Uuid};
use vek::Vec3;

use crate::client::Client;

/// Result of paying coins from the treasury to end a district feud.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeudPeaceReport {
    pub feud: DistrictFeud,
    pub cost_coins: u64,
}

/// Find the enchantment stored on the first enchanted item in an inventory.
pub fn kingdom_enchantment_in_inventory(inventory: &Inventory) -> Option<String> {
    inventory
        .slots()
        .filter_map(|slot| slot.as_ref())
        .chain(inventory.equipped_items())
        .find_map(|item| item.kingdom_enchantment().map(str::to_string))
}

/// Apply the stored enchantment while its owner is in combat or recovering.
/// Fire Ward restores health, Swift Step and Mana Surge restore energy.
pub fn apply_enchant_combat_tick(
    inventory: &Inventory,
    health: &mut Health,
    energy: &mut Energy,
    time: common::resources::Time,
) -> bool {
    let Some(ability) = kingdom_enchantment_in_inventory(inventory)
        .as_deref()
        .and_then(EnchantAbility::from_name)
    else {
        return false;
    };
    let healing = ability.healing_on_hit() * 0.1;
    let energy_gain = ability.energy_on_hit() * 0.1;
    let mut changed = false;
    if healing > 0.0 && health.current() < health.maximum() {
        health.change_by(HealthChange {
            amount: healing,
            by: None,
            cause: None,
            time,
            precise: false,
            instance: 0,
        });
        changed = true;
    }
    if energy_gain > 0.0 && energy.current() < energy.maximum() {
        energy.change_by(energy_gain);
        changed = true;
    }
    changed
}

const KINGDOM_STATE_FILE: &str = "state.ron";
const KINGDOM_SCHEMA_VERSION: u32 = 1;
const MAX_KINGDOM_NAME_LEN: usize = 40;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PersistedKingdoms {
    schema_version: u32,
    last_processed_day: u64,
    kingdoms: Vec<Kingdom>,
    #[serde(default)]
    wars: Vec<KingdomWar>,
    #[serde(default)]
    trade_offers: Vec<TradeOffer>,
    #[serde(default)]
    trade_pacts: Vec<TradePact>,
}

impl Default for PersistedKingdoms {
    fn default() -> Self {
        Self {
            schema_version: KINGDOM_SCHEMA_VERSION,
            last_processed_day: 0,
            kingdoms: Vec::new(),
            wars: Vec::new(),
            trade_offers: Vec::new(),
            trade_pacts: Vec::new(),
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

/// Runtime formation order for a kingdom army.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArmyOrder {
    pub kingdom_id: Uuid,
    pub target_kingdom_id: Uuid,
    pub rally_pos: Vec3<i32>,
    pub target_pos: Vec3<i32>,
    pub phase: ArmyPhase,
}

/// Result of a successful rally action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RallyReport {
    pub order: ArmyOrder,
    pub unit_count: u32,
    pub max_units: u32,
    pub enemy_name: String,
}

/// A localized war notice queued for online members of one or both kingdoms.
#[derive(Clone, Debug)]
pub struct WarNotice {
    pub recipients: Vec<Uuid>,
    pub content: Content,
}

/// Result of one siege block taken from a war claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiegeOutcome {
    pub kingdom_id: Uuid,
    pub defender_id: Uuid,
    pub siege_score: u32,
    pub capture_score: u32,
    pub defenders: u32,
    pub defense_power: u32,
    pub captured: bool,
    pub defender_removed: bool,
    pub new_capital: Option<Vec3<i32>>,
}

/// A caravan that still needs a spawn event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingCaravanSpawn {
    pub caravan_id: Uuid,
    pub from: Vec3<i32>,
    pub to: Vec3<i32>,
    pub goods_item: String,
    pub goods_amount: u32,
}

/// Runtime state of a walking trade caravan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeCaravan {
    pub id: Uuid,
    pub pact_id: Uuid,
    pub kingdom_a: Uuid,
    pub kingdom_b: Uuid,
    pub from: Vec3<i32>,
    pub to: Vec3<i32>,
    pub goods_item: String,
    pub goods_amount: u32,
    pub initial_goods: u32,
    pub payout_coins: u64,
    /// Toll paid by the arriving caravan to the source kingdom.
    pub toll_coins: u64,
    pub raided: bool,
    pub entity_uid: Option<Uid>,
    pub departed_day: u64,
}

/// Result of a caravan arriving at its destination.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaravanArrival {
    pub caravan_id: Uuid,
    pub pact_id: Uuid,
    pub kingdom_a: Uuid,
    pub kingdom_b: Uuid,
    pub coins_each: u64,
    pub goods_item: String,
    pub goods_delivered: u32,
    pub receiver_id: Uuid,
    pub entity_uid: Option<Uid>,
}

/// Result of a successful caravan raid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaravanRaid {
    pub caravan_id: Uuid,
    pub kingdom_a: Uuid,
    pub kingdom_b: Uuid,
    pub loot_item: String,
    pub loot_amount: u32,
    pub owner_notified: bool,
}

/// Result of a completed contract.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContractReward {
    pub kingdom_id: Uuid,
    pub contract_id: Uuid,
    pub kind: ContractKind,
    pub target: String,
    pub reward: u64,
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
    Mine,
    Sawmill,
    Quarry,
    Tavern,
    Build,
    Shop,
    Scholar,
    Healer,
    Mage,
    Officer,
    Water,
    Haul,
}

/// Result of a successful panel founding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundedFromPanel {
    pub kingdom_id: Uuid,
    pub name: String,
    pub capital: Vec3<i32>,
    pub cost_coins: u64,
    pub cost_goods: u64,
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
    /// Active wars. Persisted with the kingdoms.
    wars: Vec<KingdomWar>,
    /// Pending trade offers. Persisted with the kingdoms.
    trade_offers: Vec<TradeOffer>,
    /// Active trade pacts. Persisted with the kingdoms.
    trade_pacts: Vec<TradePact>,
    /// Runtime caravans walking on trade routes.
    caravans: Vec<TradeCaravan>,
    /// Caravans awaiting a spawn event.
    pending_caravan_spawns: Vec<PendingCaravanSpawn>,
    /// Runtime army rally/march orders keyed by kingdom id.
    army_orders: HashMap<Uuid, ArmyOrder>,
    /// War messages waiting to be sent to online members.
    pending_war_notices: Vec<WarNotice>,
    /// Last raid role actions per kingdom (mage casts, heals, guards).
    last_raid_roles: HashMap<Uuid, RoleRaidReport>,
    /// Runtime game-time deadline for post-damage enchantment effects per player.
    enchant_combat_until: HashMap<Uuid, f64>,
}

impl KingdomManager {
    /// Record damage taken by a player so kingdom enchantments act in combat or shortly after.
    pub fn note_enchant_combat(&mut self, player: Uuid, now: f64) {
        self.enchant_combat_until.insert(player, now + 8.0);
    }

    /// Whether a player took damage recently enough for enchantments to act.
    pub fn enchant_combat_active(&mut self, player: &Uuid, now: f64) -> bool {
        match self.enchant_combat_until.get(player).copied() {
            Some(until) if now <= until => true,
            Some(_) => {
                self.enchant_combat_until.remove(player);
                false
            },
            None => false,
        }
    }

    /// Clear the combat window for a dead or removed player.
    pub fn clear_enchant_combat(&mut self, player: &Uuid) {
        self.enchant_combat_until.remove(player);
    }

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
            wars: Vec::new(),
            trade_offers: Vec::new(),
            trade_pacts: Vec::new(),
            caravans: Vec::new(),
            pending_caravan_spawns: Vec::new(),
            army_orders: HashMap::new(),
            pending_war_notices: Vec::new(),
            last_raid_roles: HashMap::new(),
            enchant_combat_until: HashMap::new(),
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
                        manager.wars = state.wars;
                        manager.trade_offers = state.trade_offers;
                        manager.trade_pacts = state.trade_pacts;
                        manager.last_processed_day = state.last_processed_day;
                        manager.recompute_levels();
                        let config = manager.config.clone();
                        let mut contracts_changed = false;
                        for kingdom in &mut manager.kingdoms {
                            let before = kingdom.contracts.len();
                            let had_districts = !kingdom.districts.is_empty();
                            kingdom.ensure_contract_board(&config);
                            kingdom.ensure_districts();
                            contracts_changed |= kingdom.contracts.len() != before
                                || had_districts != !kingdom.districts.is_empty();
                        }
                        if contracts_changed {
                            manager.save_best_effort();
                        }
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
            wars: self.wars.clone(),
            trade_offers: self.trade_offers.clone(),
            trade_pacts: self.trade_pacts.clone(),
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
            .find(|kingdom| kingdom.contains_claim(pos))
    }

    pub fn wars(&self) -> &[KingdomWar] { &self.wars }

    pub fn active_war_for(&self, kingdom_id: Uuid) -> Option<&KingdomWar> {
        self.wars
            .iter()
            .find(|war| war.attacker_id == kingdom_id || war.defender_id == kingdom_id)
    }

    fn war_between(&self, a: Uuid, b: Uuid) -> Option<(usize, &KingdomWar)> {
        self.wars.iter().enumerate().find(|(_, war)| {
            (war.attacker_id == a && war.defender_id == b)
                || (war.attacker_id == b && war.defender_id == a)
        })
    }

    fn war_view_for(&self, war: &KingdomWar, kingdom_id: Uuid) -> WarView {
        let is_attacker = war.attacker_id == kingdom_id;
        let (enemy_id, enemy_name, target_claim) = if is_attacker {
            (war.defender_id, war.defender_name.clone(), war.target_claim)
        } else {
            (
                war.attacker_id,
                war.attacker_name.clone(),
                self.kingdom_by_id(war.attacker_id)
                    .map(|kingdom| kingdom.claim)
                    .unwrap_or(war.target_claim),
            )
        };
        WarView {
            enemy_id,
            enemy_name,
            is_attacker,
            started_day: war.started_day,
            deadline_day: war.deadline_day,
            siege_score: war.siege_score,
            capture_score: war.capture_score,
            target_claim,
        }
    }

    fn war_targets_for(&self, kingdom: &Kingdom) -> Vec<WarTargetView> {
        let own_claims = kingdom.all_claims();
        let enemy_id = self
            .active_war_for(kingdom.id)
            .map(|war| if war.attacker_id == kingdom.id { war.defender_id } else { war.attacker_id });
        self.kingdoms
            .iter()
            .filter(|other| other.id != kingdom.id)
            .filter_map(|other| {
                let other_claims = other.all_claims();
                let gap = own_claims
                    .iter()
                    .flat_map(|own| other_claims.iter().map(move |claim| own.gap_between(claim)))
                    .min()
                    .unwrap_or(i32::MAX);
                let at_war = enemy_id == Some(other.id);
                ((gap <= self.config.war_declare_range) || at_war).then_some(WarTargetView {
                    kingdom_id: other.id,
                    name: other.name.clone(),
                    claim: other.claim,
                    gap,
                    at_war,
                })
            })
            .collect()
    }

    fn trade_targets_for(&self, kingdom: &Kingdom) -> Vec<TradeTargetView> {
        let own_claims = kingdom.all_claims();
        let enemy_id = self
            .active_war_for(kingdom.id)
            .map(|war| if war.attacker_id == kingdom.id { war.defender_id } else { war.attacker_id });
        self.kingdoms
            .iter()
            .filter(|other| other.id != kingdom.id)
            .filter_map(|other| {
                let other_claims = other.all_claims();
                let gap = own_claims
                    .iter()
                    .flat_map(|own| other_claims.iter().map(move |claim| own.gap_between(claim)))
                    .min()
                    .unwrap_or(i32::MAX);
                if gap > self.config.trade_range {
                    return None;
                }
                let has_pact = self.trade_pacts.iter().any(|pact| {
                    (pact.kingdom_a == kingdom.id && pact.kingdom_b == other.id)
                        || (pact.kingdom_a == other.id && pact.kingdom_b == kingdom.id)
                });
                let offer_pending = self.trade_offers.iter().any(|offer| {
                    (offer.from_id == kingdom.id && offer.to_id == other.id)
                        || (offer.from_id == other.id && offer.to_id == kingdom.id)
                });
                Some(TradeTargetView {
                    kingdom_id: other.id,
                    name: other.name.clone(),
                    claim: other.claim,
                    gap,
                    at_war: enemy_id == Some(other.id)
                        || self.war_between(kingdom.id, other.id).is_some(),
                    has_pact,
                    offer_pending,
                })
            })
            .collect()
    }

    pub fn diplomacy_views_for(&self, kingdom_id: Uuid) -> Vec<DiplomacyView> {
        self.kingdoms
            .iter()
            .filter(|other| other.id != kingdom_id)
            .map(|other| {
                let war = self.war_between(kingdom_id, other.id).is_some();
                let trade = self.trade_pacts.iter().any(|pact| {
                    (pact.kingdom_a == kingdom_id && pact.kingdom_b == other.id)
                        || (pact.kingdom_b == kingdom_id && pact.kingdom_a == other.id)
                });
                let state = DiplomacyState::from_flags(trade, war);
                DiplomacyView {
                    kingdom_id: other.id,
                    name: other.name.clone(),
                    state,
                    state_key: state.key().to_string(),
                }
            })
            .collect()
    }

    pub fn view_for(&self, player: Uuid) -> Option<KingdomView> {
        let kingdom = self.kingdom_of(player)?;
        let mut view = KingdomView::from_kingdom(kingdom, &self.config, player);
        view.diplomacy = self.diplomacy_views_for(kingdom.id);
        view.war = self
            .active_war_for(kingdom.id)
            .map(|war| self.war_view_for(war, kingdom.id));
        view.war_targets = self.war_targets_for(kingdom);
        view.trade_targets = self.trade_targets_for(kingdom);
        view.incoming_trade_offers = self
            .trade_offers
            .iter()
            .filter(|offer| offer.to_id == kingdom.id)
            .map(|offer| TradeOfferView {
                offer_id: offer.id,
                kingdom_id: offer.from_id,
                name: offer.from_name.clone(),
                day: offer.day,
            })
            .collect();
        view.outgoing_trade_offers = self
            .trade_offers
            .iter()
            .filter(|offer| offer.from_id == kingdom.id)
            .map(|offer| TradeOfferView {
                offer_id: offer.id,
                kingdom_id: offer.to_id,
                name: offer.to_name.clone(),
                day: offer.day,
            })
            .collect();
        view.trade_pacts = self
            .trade_pacts
            .iter()
            .filter(|pact| pact.kingdom_a == kingdom.id || pact.kingdom_b == kingdom.id)
            .map(|pact| {
                let is_a = pact.kingdom_a == kingdom.id;
                TradePactView {
                    pact_id: pact.id,
                    partner_id: if is_a {
                        pact.kingdom_b
                    } else {
                        pact.kingdom_a
                    },
                    partner_name: if is_a {
                        pact.kingdom_b_name.clone()
                    } else {
                        pact.kingdom_a_name.clone()
                    },
                    next_caravan_day: pact.next_caravan_day,
                    toll_coins: pact.toll_coins,
                    goods_item: self.config.trade_goods_item.clone(),
                    goods_amount: self.config.trade_goods_amount,
                    payout_coins: self.config.caravan_payout_coins,
                }
            })
            .collect();
        if let Some(order) = self.army_orders.get(&kingdom.id) {
            view.army_phase = Some(order.phase);
            view.army_target = Some(if order.phase == ArmyPhase::Rally {
                order.rally_pos
            } else {
                order.target_pos
            });
        }
        Some(view)
    }

    /// View of the kingdom claiming `pos`, marked as foreign when the viewer
    /// belongs to another kingdom. Used by the panel opened on a kingdom block.
    pub fn view_at_for(&self, player: Uuid, pos: Vec3<i32>) -> Option<KingdomView> {
        let target = self.claim_at(pos)?;
        if let Some(own) = self.kingdom_of(player)
            && own.id == target.id
        {
            return self.view_for(player);
        }
        let mut view = KingdomView::from_kingdom(target, &self.config, player);
        view.diplomacy = self.diplomacy_views_for(target.id);
        view.is_foreign = true;
        view.can_offer_trade = self.kingdom_of(player).is_some_and(|own| {
            own.id != target.id
                && self.war_between(own.id, target.id).is_none()
                && Self::min_claim_gap(own, target) <= self.config.trade_range
                && !self.trade_pacts.iter().any(|pact| {
                    (pact.kingdom_a == own.id && pact.kingdom_b == target.id)
                        || (pact.kingdom_a == target.id && pact.kingdom_b == own.id)
                })
                && !self.trade_offers.iter().any(|offer| {
                    (offer.from_id == own.id && offer.to_id == target.id)
                        || (offer.from_id == target.id && offer.to_id == own.id)
                })
        });
        Some(view)
    }

    fn cleanup_trade_for_kingdom(&mut self, kingdom_id: Uuid) {
        self.trade_offers
            .retain(|offer| offer.from_id != kingdom_id && offer.to_id != kingdom_id);
        self.trade_pacts
            .retain(|pact| pact.kingdom_a != kingdom_id && pact.kingdom_b != kingdom_id);
        self.caravans
            .retain(|caravan| caravan.kingdom_a != kingdom_id && caravan.kingdom_b != kingdom_id);
        let active_ids: HashSet<Uuid> = self.caravans.iter().map(|caravan| caravan.id).collect();
        self.pending_caravan_spawns
            .retain(|spawn| active_ids.contains(&spawn.caravan_id));
    }

    pub fn trade_offers(&self) -> &[TradeOffer] { &self.trade_offers }

    pub fn trade_pacts(&self) -> &[TradePact] { &self.trade_pacts }

    /// Offer a trade pact to another nearby kingdom.
    pub fn offer_trade_pact(
        &mut self,
        actor: Uuid,
        target_id: Uuid,
        day: u64,
    ) -> Result<TradeOffer, ClaimError> {
        let (from_id, from_name, to_name) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !matches!(
                kingdom.role_of(actor),
                Some(KingdomRole::Owner | KingdomRole::Officer)
            ) {
                return Err(ClaimError::NotOwner);
            }
            let target = self
                .kingdom_by_id(target_id)
                .ok_or(ClaimError::TradeUnavailable)?;
            if target.id == kingdom.id || self.war_between(kingdom.id, target.id).is_some() {
                return Err(ClaimError::TradeUnavailable);
            }
            if Self::min_claim_gap(kingdom, target) > self.config.trade_range {
                return Err(ClaimError::TradeUnavailable);
            }
            let already_pact = self.trade_pacts.iter().any(|pact| {
                (pact.kingdom_a == kingdom.id && pact.kingdom_b == target.id)
                    || (pact.kingdom_a == target.id && pact.kingdom_b == kingdom.id)
            });
            if already_pact {
                return Err(ClaimError::TradeAlreadyExists);
            }
            let already_offer = self.trade_offers.iter().any(|offer| {
                (offer.from_id == kingdom.id && offer.to_id == target.id)
                    || (offer.from_id == target.id && offer.to_id == kingdom.id)
            });
            if already_offer {
                return Err(ClaimError::TradeOfferExists);
            }
            (kingdom.id, kingdom.name.clone(), target.name.clone())
        };
        let offer = TradeOffer {
            id: Uuid::new_v4(),
            from_id,
            from_name: from_name.clone(),
            to_id: target_id,
            to_name,
            day,
        };
        self.trade_offers.push(offer.clone());
        let notice_len = self.pending_war_notices.len();
        let recipients = self.member_uuids(target_id);
        self.push_notice(
            recipients,
            Content::localized_with_args(
                "command-kingdom-trade-offered",
                [
                    ("from", from_name.clone()),
                    ("to", offer.to_name.clone()),
                ],
            ),
        );
        if let Err(error) = self.save() {
            warn!("Could not save trade offer: {error}");
            self.trade_offers.pop();
            self.pending_war_notices.truncate(notice_len);
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(offer)
    }

    /// Accept a pending trade offer addressed to the actor's kingdom.
    pub fn accept_trade_pact(
        &mut self,
        actor: Uuid,
        offer_id: Uuid,
        day: u64,
    ) -> Result<TradePact, ClaimError> {
        let kingdom_id = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !matches!(
                kingdom.role_of(actor),
                Some(KingdomRole::Owner | KingdomRole::Officer)
            ) {
                return Err(ClaimError::NotOwner);
            }
            kingdom.id
        };
        let offer_index = self
            .trade_offers
            .iter()
            .position(|offer| offer.id == offer_id && offer.to_id == kingdom_id)
            .ok_or(ClaimError::TradeOfferUnavailable)?;
        let offer = self.trade_offers[offer_index].clone();
        if self.kingdom_by_id(offer.from_id).is_none()
            || self.war_between(offer.from_id, offer.to_id).is_some()
        {
            return Err(ClaimError::TradeOfferUnavailable);
        }
        self.trade_offers.remove(offer_index);
        let pact = TradePact {
            id: Uuid::new_v4(),
            kingdom_a: offer.from_id,
            kingdom_a_name: offer.from_name.clone(),
            kingdom_b: offer.to_id,
            kingdom_b_name: offer.to_name.clone(),
            signed_day: day,
            next_caravan_day: day.saturating_add(self.config.caravan_interval_days.max(1)),
            toll_coins: 5,
        };
        self.trade_pacts.push(pact.clone());
        if let Some(kingdom) = self.kingdom_by_id_mut(offer.from_id) {
            kingdom.push_log(day, KingdomLogKind::TradePactSigned, offer.to_name.clone());
        }
        if let Some(kingdom) = self.kingdom_by_id_mut(offer.to_id) {
            kingdom.push_log(day, KingdomLogKind::TradePactSigned, offer.from_name.clone());
        }
        let mut recipients = self.member_uuids(offer.from_id);
        recipients.extend(self.member_uuids(offer.to_id));
        recipients.sort_unstable();
        recipients.dedup();
        self.push_notice(
            recipients,
            Content::localized_with_args(
                "command-kingdom-trade-pact-signed",
                [
                    ("a", offer.from_name.clone()),
                    ("b", offer.to_name.clone()),
                ],
            ),
        );
        if let Err(error) = self.save() {
            warn!("Could not save trade pact: {error}");
            self.trade_pacts.pop();
            self.trade_offers.insert(offer_index, offer);
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(pact)
    }

    /// Cancel an active trade pact.
    pub fn cancel_trade_pact(
        &mut self,
        actor: Uuid,
        pact_id: Uuid,
    ) -> Result<TradePact, ClaimError> {
        let kingdom_id = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !matches!(
                kingdom.role_of(actor),
                Some(KingdomRole::Owner | KingdomRole::Officer)
            ) {
                return Err(ClaimError::NotOwner);
            }
            kingdom.id
        };
        let index = self
            .trade_pacts
            .iter()
            .position(|pact| {
                pact.id == pact_id && (pact.kingdom_a == kingdom_id || pact.kingdom_b == kingdom_id)
            })
            .ok_or(ClaimError::TradeUnavailable)?;
        let pact = self.trade_pacts.remove(index);
        let removed_caravans: Vec<Uuid> = self
            .caravans
            .iter()
            .filter(|caravan| caravan.pact_id == pact.id)
            .map(|caravan| caravan.id)
            .collect();
        self.caravans.retain(|caravan| caravan.pact_id != pact.id);
        self.pending_caravan_spawns
            .retain(|spawn| !removed_caravans.contains(&spawn.caravan_id));
        let mut recipients = self.member_uuids(pact.kingdom_a);
        recipients.extend(self.member_uuids(pact.kingdom_b));
        recipients.sort_unstable();
        recipients.dedup();
        self.push_notice(
            recipients,
            Content::localized_with_args(
                "command-kingdom-trade-pact-ended",
                [
                    ("a", pact.kingdom_a_name.clone()),
                    ("b", pact.kingdom_b_name.clone()),
                ],
            ),
        );
        self.save_best_effort();
        Ok(pact)
    }

    pub fn set_tax_rate(&mut self, actor: Uuid, rate: u32) -> Result<u32, ClaimError> {
        let config = self.config.clone();
        if rate > config.max_tax_rate {
            return Err(ClaimError::InvalidTaxRate);
        }
        let (kingdom_id, old_rate) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !matches!(
                kingdom.role_of(actor),
                Some(KingdomRole::Owner | KingdomRole::Officer)
            ) {
                return Err(ClaimError::NotOwner);
            }
            (kingdom.id, kingdom.tax_rate)
        };
        if rate == old_rate {
            return Ok(rate);
        }
        {
            let kingdom = self
                .kingdom_by_id_mut(kingdom_id)
                .ok_or(ClaimError::NoKingdom)?;
            kingdom.tax_rate = rate;
            kingdom.push_log(
                kingdom.last_yield_day,
                KingdomLogKind::TaxChanged,
                format!("{rate}%"),
            );
        }
        if let Err(error) = self.save() {
            warn!("Could not save tax rate: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                kingdom.tax_rate = old_rate;
                kingdom.log.pop();
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(rate)
    }

    pub fn set_heir(&mut self, actor: Uuid, heir: Uuid, day: u64) -> Result<String, ClaimError> {
        let kingdom_id = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if kingdom.owner != actor {
                return Err(ClaimError::OwnerOnly);
            }
            kingdom.id
        };
        let old_log_len = self
            .kingdom_by_id(kingdom_id)
            .map(|kingdom| kingdom.log.len())
            .unwrap_or(0);
        let alias = self
            .kingdom_by_id_mut(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .assign_heir(heir)
            .ok_or(ClaimError::HeirUnavailable)?;
        if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
            kingdom.push_log(day, KingdomLogKind::HeirSet, alias.clone());
        }
        if let Err(error) = self.save() {
            warn!("Could not save heir: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                kingdom.log.truncate(old_log_len);
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(alias)
    }

    /// Hand the crown to the chosen heir immediately.
    pub fn abdicate(&mut self, actor: Uuid, day: u64) -> Result<KingdomSuccession, ClaimError> {
        let (kingdom_id, snapshot, old_notice_len) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if kingdom.owner != actor {
                return Err(ClaimError::OwnerOnly);
            }
            if kingdom.heir.is_none() {
                return Err(ClaimError::NoHeir);
            }
            (
                kingdom.id,
                kingdom.clone(),
                self.pending_war_notices.len(),
            )
        };
        let succession = self
            .kingdom_by_id_mut(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .succeed_heir(day)
            .ok_or(ClaimError::HeirUnavailable)?;
        if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
            kingdom.push_log(
                day,
                KingdomLogKind::Abdicated,
                succession.new_ruler_alias.clone(),
            );
        }
        let recipients = self.member_uuids(kingdom_id);
        self.push_notice(
            recipients,
            Content::localized_with_args(
                "command-kingdom-abdicated",
                [
                    ("old", succession.old_ruler_alias.clone()),
                    ("new", succession.new_ruler_alias.clone()),
                ],
            ),
        );
        if let Err(error) = self.save() {
            warn!("Could not save abdication: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = snapshot;
            }
            self.pending_war_notices.truncate(old_notice_len);
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(succession)
    }

    /// Mark rulers of online kingdoms as seen today.
    pub fn note_rulers_seen(&mut self, online: &HashSet<Uuid>, day: u64) -> bool {
        let mut changed = false;
        for kingdom in &mut self.kingdoms {
            if online.contains(&kingdom.owner) && kingdom.ruler_seen_day < day {
                kingdom.ruler_seen_day = day;
                changed = true;
            }
        }
        if changed {
            self.save_best_effort();
        }
        changed
    }

    pub fn contract_for(&self, actor: Uuid, contract_id: Uuid) -> Option<KingdomContract> {
        let kingdom = self.kingdom_of(actor)?;
        kingdom
            .contracts
            .iter()
            .find(|contract| contract.id == contract_id)
            .cloned()
    }

    /// Add progress to a contract. Finishing pays the reward and adds a new job.
    pub fn contract_progress(
        &mut self,
        actor: Uuid,
        contract_id: Uuid,
        amount: u32,
        day: u64,
    ) -> Result<Option<ContractReward>, ClaimError> {
        let kingdom_id = self.kingdom_of(actor).map(|k| k.id).ok_or(ClaimError::NoKingdom)?;
        let complete = {
            let kingdom = self
                .kingdom_by_id_mut(kingdom_id)
                .ok_or(ClaimError::NoKingdom)?;
            let contract = kingdom
                .contracts
                .iter_mut()
                .find(|contract| contract.id == contract_id)
                .ok_or(ClaimError::InvalidContract)?;
            contract.progress = contract.progress.saturating_add(amount);
            contract.progress >= contract.required
        };
        if complete {
            self.finish_contract(kingdom_id, contract_id, day).map(Some)
        } else {
            self.save_best_effort();
            Ok(None)
        }
    }

    /// Deliver stored goods for a DeliverGoods contract and complete it.
    pub fn deliver_contract(
        &mut self,
        actor: Uuid,
        contract_id: Uuid,
        day: u64,
    ) -> Result<ContractReward, ClaimError> {
        let old_kingdom = self.kingdom_of(actor).cloned().ok_or(ClaimError::NoKingdom)?;
        let kingdom_id = old_kingdom.id;
        let contract = old_kingdom
            .contracts
            .iter()
            .find(|contract| contract.id == contract_id)
            .cloned()
            .ok_or(ClaimError::InvalidContract)?;
        if contract.kind != ContractKind::DeliverGoods {
            return Err(ClaimError::InvalidContract);
        }
        let have = old_kingdom
            .storehouse
            .get(&contract.target)
            .copied()
            .unwrap_or(0);
        if have < u64::from(contract.required) {
            return Err(ClaimError::MissingGoods);
        }
        if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
            let entry = kingdom.storehouse.entry(contract.target.clone()).or_default();
            *entry = entry.saturating_sub(u64::from(contract.required));
            if *entry == 0 {
                kingdom.storehouse.remove(&contract.target);
            }
        }
        match self.contract_progress(actor, contract_id, contract.required, day) {
            Ok(Some(reward)) => Ok(reward),
            Ok(None) => {
                if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                    *kingdom = old_kingdom;
                }
                Err(ClaimError::InvalidContract)
            }
            Err(error) => {
                if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                    *kingdom = old_kingdom;
                }
                Err(error)
            }
        }
    }

    /// Record one kill or mined node toward the first matching contract.
    pub fn record_contract_action(
        &mut self,
        actor: Uuid,
        kind: ContractKind,
        day: u64,
    ) -> Option<ContractReward> {
        let contract_id = self
            .kingdom_of(actor)?
            .contracts
            .iter()
            .find(|contract| contract.kind == kind && contract.progress < contract.required)
            .map(|contract| contract.id)?;
        self.contract_progress(actor, contract_id, 1, day)
            .ok()
            .flatten()
    }

    fn finish_contract(
        &mut self,
        kingdom_id: Uuid,
        contract_id: Uuid,
        day: u64,
    ) -> Result<ContractReward, ClaimError> {
        let config = self.config.clone();
        let old_kingdom = self
            .kingdom_by_id(kingdom_id)
            .cloned()
            .ok_or(ClaimError::NoKingdom)?;
        let old_notice_len = self.pending_war_notices.len();
        let (completed, reward) = self
            .kingdom_by_id_mut(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .complete_contract(contract_id, &config)
            .ok_or(ClaimError::InvalidContract)?;
        if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
            kingdom.push_log(
                day,
                KingdomLogKind::ContractCompleted,
                format!("{} x{}", completed.target, completed.required),
            );
            let _ = kingdom.recompute_level(&config);
        }
        let recipients = self.member_uuids(kingdom_id);
        self.push_notice(
            recipients,
            Content::localized_with_args(
                "command-kingdom-contract-completed",
                [
                    ("target", completed.target.clone()),
                    ("amount", completed.required.to_string()),
                    ("reward", reward.to_string()),
                ],
            ),
        );
        if let Err(error) = self.save() {
            warn!("Could not save contract completion: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old_kingdom;
            }
            self.pending_war_notices.truncate(old_notice_len);
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(ContractReward {
            kingdom_id,
            contract_id,
            kind: completed.kind,
            target: completed.target,
            reward,
        })
    }

    pub fn active_caravans(&self) -> &[TradeCaravan] { &self.caravans }

    pub fn take_pending_caravan_spawns(&mut self) -> Vec<PendingCaravanSpawn> {
        std::mem::take(&mut self.pending_caravan_spawns)
    }

    pub fn push_pending_caravan_spawn(&mut self, spawn: PendingCaravanSpawn) {
        self.pending_caravan_spawns.push(spawn);
    }

    pub fn pending_caravan_spawn_count(&self) -> usize {
        self.pending_caravan_spawns.len()
    }

    pub fn is_kingdom_entity(&self, uid: Uid) -> bool {
        self.villager_entities.contains_key(&uid)
            || self.unit_entities.contains_key(&uid)
            || self
                .caravans
                .iter()
                .any(|caravan| caravan.entity_uid == Some(uid))
    }

    pub fn tracked_caravans(&self) -> Vec<(Uid, Uuid)> {
        self.caravans
            .iter()
            .filter_map(|caravan| caravan.entity_uid.map(|uid| (uid, caravan.id)))
            .collect()
    }

    pub fn register_caravan_entity(&mut self, uid: Uid, caravan_id: Uuid) {
        if let Some(caravan) = self.caravans.iter_mut().find(|c| c.id == caravan_id) {
            caravan.entity_uid = Some(uid);
        }
    }

    pub fn abandon_caravan(&mut self, caravan_id: Uuid) {
        self.caravans.retain(|caravan| caravan.id != caravan_id);
        self.pending_caravan_spawns
            .retain(|spawn| spawn.caravan_id != caravan_id);
    }

    fn spawn_due_caravans(&mut self, day: u64) {
        let config = self.config.clone();
        let mut spawns = Vec::new();
        for pact in &mut self.trade_pacts {
            if day < pact.next_caravan_day {
                continue;
            }
            if self.caravans.iter().any(|caravan| caravan.pact_id == pact.id) {
                continue;
            }
            let Some(a) = self.kingdoms.iter().find(|k| k.id == pact.kingdom_a) else {
                continue;
            };
            let Some(b) = self.kingdoms.iter().find(|k| k.id == pact.kingdom_b) else {
                continue;
            };
            let from = a
                .capital
                .or_else(|| a.towns.iter().find_map(|town| town.capital))
                .unwrap_or(a.claim.center);
            let to = b
                .capital
                .or_else(|| b.towns.iter().find_map(|town| town.capital))
                .unwrap_or(b.claim.center);
            let caravan_id = Uuid::new_v4();
            self.caravans.push(TradeCaravan {
                id: caravan_id,
                pact_id: pact.id,
                kingdom_a: pact.kingdom_a,
                kingdom_b: pact.kingdom_b,
                from,
                to,
                goods_item: config.trade_goods_item.clone(),
                goods_amount: config.trade_goods_amount,
                initial_goods: config.trade_goods_amount,
                payout_coins: config.caravan_payout_coins,
                toll_coins: pact.toll_coins,
                raided: false,
                entity_uid: None,
                departed_day: day,
            });
            spawns.push(PendingCaravanSpawn {
                caravan_id,
                from,
                to,
                goods_item: config.trade_goods_item.clone(),
                goods_amount: config.trade_goods_amount,
            });
            pact.next_caravan_day = day.saturating_add(config.caravan_interval_days.max(1));
        }
        self.pending_caravan_spawns.extend(spawns);
    }

    /// Arrive a caravan at its destination: pay both treasuries and deliver goods.
    pub fn complete_caravan_arrival(
        &mut self,
        caravan_id: Uuid,
        day: u64,
    ) -> Option<CaravanArrival> {
        let index = self
            .caravans
            .iter()
            .position(|caravan| caravan.id == caravan_id)?;
        let caravan = self.caravans.remove(index);
        let config = self.config.clone();
        let name_a = self
            .kingdom_by_id(caravan.kingdom_a)
            .map(|kingdom| kingdom.name.clone())
            .unwrap_or_default();
        let name_b = self
            .kingdom_by_id(caravan.kingdom_b)
            .map(|kingdom| kingdom.name.clone())
            .unwrap_or_default();
        let toll = caravan.toll_coins.min(caravan.payout_coins);
        for (id, partner, delta) in [
            (caravan.kingdom_a, name_b.clone(), caravan.payout_coins.saturating_add(toll)),
            (caravan.kingdom_b, name_a.clone(), caravan.payout_coins.saturating_sub(toll)),
        ] {
            if let Some(kingdom) = self.kingdom_by_id_mut(id) {
                kingdom.treasury = kingdom.treasury.saturating_add(delta);
                kingdom.push_log(day, KingdomLogKind::CaravanArrived, partner);
                let _ = kingdom.recompute_level(&config);
            }
        }
        let goods_delivered = if let Some(receiver) = self.kingdom_by_id_mut(caravan.kingdom_b) {
            let space = receiver.storehouse_space_left(&config);
            let added = u64::from(caravan.goods_amount)
                .min(space)
                .min(u64::from(u32::MAX)) as u32;
            if added > 0 && !caravan.goods_item.is_empty() {
                let entry = receiver
                    .storehouse
                    .entry(caravan.goods_item.clone())
                    .or_default();
                *entry = entry.saturating_add(u64::from(added));
            }
            added
        } else {
            0
        };
        let goods_text = format!("{} x{}", caravan.goods_item, goods_delivered);
        for (id, partner) in [
            (caravan.kingdom_a, name_b),
            (caravan.kingdom_b, name_a),
        ] {
            let recipients = self.member_uuids(id);
            self.push_notice(
                recipients,
                Content::localized_with_args(
                    "command-kingdom-caravan-arrived",
                    [
                        ("partner", partner),
                        ("coins", caravan.payout_coins.to_string()),
                        ("goods", goods_text.clone()),
                    ],
                ),
            );
        }
        self.save_best_effort();
        Some(CaravanArrival {
            caravan_id: caravan.id,
            pact_id: caravan.pact_id,
            kingdom_a: caravan.kingdom_a,
            kingdom_b: caravan.kingdom_b,
            coins_each: caravan.payout_coins,
            goods_item: caravan.goods_item,
            goods_delivered,
            receiver_id: caravan.kingdom_b,
            entity_uid: caravan.entity_uid,
        })
    }

    /// Raid a caravan if the attacker's kingdom is at war with either owner.
    pub fn raid_caravan(
        &mut self,
        caravan_id: Uuid,
        attacker: Uuid,
        attacker_alias: &str,
        day: u64,
    ) -> Result<CaravanRaid, ClaimError> {
        let attacker_kingdom_id = self
            .kingdom_of(attacker)
            .map(|kingdom| kingdom.id)
            .ok_or(ClaimError::NoKingdom)?;
        let index = self
            .caravans
            .iter()
            .position(|caravan| caravan.id == caravan_id)
            .ok_or(ClaimError::CaravanUnavailable)?;
        let (kingdom_a, kingdom_b, raided, goods_item, goods_amount) = {
            let caravan = &self.caravans[index];
            (
                caravan.kingdom_a,
                caravan.kingdom_b,
                caravan.raided,
                caravan.goods_item.clone(),
                caravan.goods_amount,
            )
        };
        if raided {
            return Err(ClaimError::CaravanUnavailable);
        }
        let at_war = self.war_between(attacker_kingdom_id, kingdom_a).is_some()
            || self.war_between(attacker_kingdom_id, kingdom_b).is_some();
        if !at_war {
            return Err(ClaimError::NotAtWar);
        }
        let percent = self.config.caravan_raid_percent.clamp(1, 100);
        let loot_amount = if goods_amount == 0 {
            0
        } else {
            ((u64::from(goods_amount) * u64::from(percent)) / 100)
                .max(1)
                .min(u64::from(goods_amount)) as u32
        };
        {
            let caravan = &mut self.caravans[index];
            caravan.goods_amount = caravan.goods_amount.saturating_sub(loot_amount);
            caravan.raided = true;
        }
        let config = self.config.clone();
        if let Some(kingdom) = self.kingdom_by_id_mut(attacker_kingdom_id) {
            let space = kingdom.storehouse_space_left(&config);
            let added = u64::from(loot_amount).min(space).min(u64::from(u32::MAX)) as u32;
            if added > 0 && !goods_item.is_empty() {
                let entry = kingdom.storehouse.entry(goods_item.clone()).or_default();
                *entry = entry.saturating_add(u64::from(added));
            }
        }
        let name_a = self
            .kingdom_by_id(kingdom_a)
            .map(|kingdom| kingdom.name.clone())
            .unwrap_or_default();
        let name_b = self
            .kingdom_by_id(kingdom_b)
            .map(|kingdom| kingdom.name.clone())
            .unwrap_or_default();
        let goods_text = format!("{goods_item} x{loot_amount}");
        let mut owner_notified = false;
        for (id, partner) in [(kingdom_a, name_b), (kingdom_b, name_a)] {
            if let Some(kingdom) = self.kingdom_by_id_mut(id) {
                kingdom.push_log(day, KingdomLogKind::CaravanRaided, attacker_alias.to_string());
            }
            let recipients = self.member_uuids(id);
            if !recipients.is_empty() {
                owner_notified = true;
            }
            self.push_notice(
                recipients,
                Content::localized_with_args(
                    "command-kingdom-caravan-raided",
                    [
                        ("attacker", attacker_alias.to_string()),
                        ("partner", partner),
                        ("goods", goods_text.clone()),
                    ],
                ),
            );
        }
        let raider_recipients = self.member_uuids(attacker_kingdom_id);
        self.push_notice(
            raider_recipients,
            Content::localized_with_args(
                "command-kingdom-caravan-raid-loot",
                [("goods", goods_text)],
            ),
        );
        self.save_best_effort();
        Ok(CaravanRaid {
            caravan_id,
            kingdom_a,
            kingdom_b,
            loot_item: goods_item,
            loot_amount,
            owner_notified,
        })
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
            if other
                .all_claims()
                .iter()
                .any(|claim| candidate.gap_between(claim) < self.config.min_claim_distance)
            {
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
        let mut kingdom = Kingdom::new(
            Uuid::new_v4(),
            name,
            owner,
            owner_alias,
            LandClaim::new(center, half_extent),
            day,
        );
        kingdom.ensure_districts();
        self.kingdoms.push(kingdom.clone());
        if let Err(error) = self.save() {
            self.kingdoms.pop();
            warn!("Could not save new kingdom: {error}");
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(kingdom)
    }

    /// Found a named kingdom from the panel. The player pays coins and goods;
    /// the new claim gets a Town Hall at its center.
    pub fn found_kingdom_from_panel(
        &mut self,
        owner: Uuid,
        owner_alias: String,
        name: &str,
        center: Vec3<i32>,
        day: u64,
        available_coins: u64,
        available_goods: u64,
    ) -> Result<FoundedFromPanel, ClaimError> {
        let config = self.config.clone();
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_KINGDOM_NAME_LEN {
            return Err(ClaimError::InvalidName);
        }
        if available_coins < config.founding_cost_coins
            || available_goods < config.founding_cost_goods
        {
            return Err(ClaimError::InsufficientResources);
        }
        let half_extent = self.validate_new_claim(owner, center, config.claim_half_extent)?;
        let mut kingdom = Kingdom::new(
            Uuid::new_v4(),
            name.to_string(),
            owner,
            owner_alias,
            LandClaim::new(center, half_extent),
            day,
        );
        kingdom.capital = Some(center);
        kingdom.ensure_contract_board(&config);
        kingdom.ensure_districts();
        let _ = kingdom.recompute_level(&config);
        let kingdom_id = kingdom.id;
        self.kingdoms.push(kingdom);
        if let Err(error) = self.save() {
            self.kingdoms.pop();
            warn!("Could not save panel-founded kingdom: {error}");
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(FoundedFromPanel {
            kingdom_id,
            name: name.to_string(),
            capital: center,
            cost_coins: config.founding_cost_coins,
            cost_goods: config.founding_cost_goods,
        })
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
        self.army_orders.remove(&kingdom.id);
        self.cleanup_trade_for_kingdom(kingdom.id);
        let old_wars = self.wars.clone();
        self.wars.retain(|war| war.attacker_id != kingdom.id && war.defender_id != kingdom.id);
        for war in &old_wars {
            if war.attacker_id == kingdom.id || war.defender_id == kingdom.id {
                let other = if war.attacker_id == kingdom.id {
                    war.defender_id
                } else {
                    war.attacker_id
                };
                self.army_orders.remove(&other);
            }
        }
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
                && other
                    .all_claims()
                    .iter()
                    .any(|claim| candidate.gap_between(claim) < self.config.min_claim_distance)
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
            kingdom.mine,
            kingdom.sawmill,
            kingdom.quarry,
            kingdom.tavern,
        ]
        .into_iter()
        .flatten()
        .any(|building| !candidate.contains(building))
            || kingdom
                .walls
                .iter()
                .chain(kingdom.gates.iter())
                .any(|pos| !candidate.contains(*pos))
            || kingdom
                .town_buildings
                .iter()
                .map(|building| building.pos)
                .chain(kingdom.build_jobs.iter().map(|job| job.pos))
                .any(|pos| !candidate.contains(pos))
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
            if kingdom.members.len() >= self.config.max_invited_members as usize {
                return Err(ClaimError::KingdomFull);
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
        let max_members = self.config.max_invited_members as usize;
        let kingdom = self
            .kingdom_by_id_mut(invite.kingdom_id)
            .ok_or(ClaimError::NoKingdom)?;
        if kingdom.members.len() >= max_members {
            return Err(ClaimError::KingdomFull);
        }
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
        let kingdom = self.kingdoms.iter_mut().find(|kingdom| {
            kingdom.contains_farm(pos)
                || kingdom
                    .towns
                    .iter()
                    .any(|town| town.farms.contains(&pos))
        })?;
        if kingdom.contains_farm(pos) {
            kingdom.farms.retain(|farm| *farm != pos);
        } else if let Some(town) = kingdom
            .towns
            .iter_mut()
            .find(|town| town.farms.contains(&pos))
        {
            town.farms.retain(|farm| *farm != pos);
        }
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
            kingdom.ensure_contract_board(&config);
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

    /// Upgrade a placed core building by one level. Each level costs coins
    /// and goods from the kingdom and gives its configured gain.
    pub fn upgrade_building(
        &mut self,
        actor: Uuid,
        kind: BuildingKind,
    ) -> Result<BuildingUpgradeReport, ClaimError> {
        let config = self.config.clone();
        let (kingdom_id, cost_coins, cost_goods) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if !kingdom.has_building(kind) {
                return Err(ClaimError::BuildingRequired);
            }
            let level = kingdom.building_level(kind);
            if level >= config.max_building_level {
                return Err(ClaimError::BuildingMaxLevel);
            }
            let (cost_coins, cost_goods) = kingdom
                .next_upgrade_cost(kind, &config)
                .ok_or(ClaimError::BuildingMaxLevel)?;
            if kingdom.treasury < cost_coins {
                return Err(ClaimError::InsufficientTreasury);
            }
            if kingdom.storehouse_used() < cost_goods {
                return Err(ClaimError::MissingGoods);
            }
            (kingdom.id, cost_coins, cost_goods)
        };
        let old = self
            .kingdom_by_id(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .clone();
        let new_level = {
            let kingdom = self
                .kingdom_by_id_mut(kingdom_id)
                .ok_or(ClaimError::NoKingdom)?;
            kingdom.treasury = kingdom.treasury.saturating_sub(cost_coins);
            if !kingdom.spend_goods(cost_goods) {
                *kingdom = old.clone();
                return Err(ClaimError::MissingGoods);
            }
            let new_level = kingdom.building_level(kind).saturating_add(1);
            kingdom.set_building_level(kind, new_level);
            new_level
        };
        if let Err(error) = self.save() {
            warn!("Could not save building upgrade: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(BuildingUpgradeReport {
            kind,
            new_level,
            cost_coins,
            cost_goods,
        })
    }

    /// Place a new claim building inside the actor's claim.
    pub fn add_claim_structure(
        &mut self,
        actor: Uuid,
        pos: Vec3<i32>,
        item_definition: &str,
    ) -> Result<StructureKind, ClaimError> {
        let kind = self
            .config
            .structure_kind_for_item(item_definition)
            .ok_or(ClaimError::InvalidBuilding)?;
        let config = self.config.clone();
        let (kingdom_id, town_index) = {
            let kingdom = self.claim_at(pos).ok_or(ClaimError::NoClaim)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if kingdom.contains_structure_at(pos) {
                return Err(ClaimError::BuildingLimitReached);
            }
            let town_index = if kingdom.claim.contains(pos) {
                None
            } else {
                Some(
                    kingdom
                        .towns
                        .iter()
                        .position(|town| town.claim.contains(pos))
                        .ok_or(ClaimError::NoClaim)?,
                )
            };
            let (mine_built, sawmill_built, quarry_built, tavern_built, wall_count, gate_count) =
                if let Some(index) = town_index {
                    let town = &kingdom.towns[index];
                    (
                        town.mine.is_some(),
                        town.sawmill.is_some(),
                        town.quarry.is_some(),
                        town.tavern.is_some(),
                        town.walls.len(),
                        town.gates.len(),
                    )
                } else {
                    (
                        kingdom.mine.is_some(),
                        kingdom.sawmill.is_some(),
                        kingdom.quarry.is_some(),
                        kingdom.tavern.is_some(),
                        kingdom.walls.len(),
                        kingdom.gates.len(),
                    )
                };
            match kind {
                StructureKind::Mine if mine_built => {
                    return Err(ClaimError::BuildingLimitReached);
                }
                StructureKind::Sawmill if sawmill_built => {
                    return Err(ClaimError::BuildingLimitReached);
                }
                StructureKind::Quarry if quarry_built => {
                    return Err(ClaimError::BuildingLimitReached);
                }
                StructureKind::Tavern if tavern_built => {
                    return Err(ClaimError::BuildingLimitReached);
                }
                StructureKind::WallSegment
                    if wall_count >= config.max_walls_per_claim as usize =>
                {
                    return Err(ClaimError::BuildingLimitReached);
                }
                StructureKind::Gate if gate_count >= config.max_gates_per_claim as usize => {
                    return Err(ClaimError::BuildingLimitReached);
                }
                _ => {}
            }
            (kingdom.id, town_index)
        };
        let old = self
            .kingdom_by_id(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .clone();
        if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
            if let Some(index) = town_index {
                let town = &mut kingdom.towns[index];
                match kind {
                    StructureKind::Mine => town.mine = Some(pos),
                    StructureKind::Sawmill => town.sawmill = Some(pos),
                    StructureKind::Quarry => town.quarry = Some(pos),
                    StructureKind::Tavern => town.tavern = Some(pos),
                    StructureKind::WallSegment => town.walls.push(pos),
                    StructureKind::Gate => town.gates.push(pos),
                }
            } else {
                match kind {
                    StructureKind::Mine => kingdom.mine = Some(pos),
                    StructureKind::Sawmill => kingdom.sawmill = Some(pos),
                    StructureKind::Quarry => kingdom.quarry = Some(pos),
                    StructureKind::Tavern => kingdom.tavern = Some(pos),
                    StructureKind::WallSegment => kingdom.walls.push(pos),
                    StructureKind::Gate => kingdom.gates.push(pos),
                }
            }
        }
        if let Err(error) = self.save() {
            warn!("Could not save claim structure: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(kind)
    }

    /// Whether any kingdom wall or gate blocks movement at `pos`.
    pub fn blocks_movement_at(&self, pos: Vec3<i32>) -> bool {
        self.kingdoms
            .iter()
            .any(|kingdom| kingdom.blocks_movement_at(pos))
    }

    /// Place a building plan in the home claim. The cost is paid from the
    /// treasury and stored goods; villagers build it over game days.
    pub fn place_build_plan(
        &mut self,
        actor: Uuid,
        pos: Vec3<i32>,
        kind: TownBuildingKind,
        day: u64,
    ) -> Result<BuildJob, ClaimError> {
        let config = self.config.clone();
        let (kingdom_id, job_id, cost_coins, cost_goods) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.claim.contains(pos) {
                return Err(ClaimError::NoClaim);
            }
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if kingdom.town_buildings.iter().any(|building| building.pos == pos)
                || kingdom.build_jobs.iter().any(|job| job.pos == pos)
            {
                return Err(ClaimError::BuildingLimitReached);
            }
            let (cost_coins, cost_goods) = kingdom.town_build_cost(kind, &config);
            if kingdom.treasury < cost_coins {
                return Err(ClaimError::InsufficientTreasury);
            }
            if kingdom.storehouse_used() < cost_goods {
                return Err(ClaimError::MissingGoods);
            }
            (kingdom.id, Uuid::new_v4(), cost_coins, cost_goods)
        };
        let old = self
            .kingdom_by_id(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .clone();
        let job = {
            let kingdom = self
                .kingdom_by_id_mut(kingdom_id)
                .ok_or(ClaimError::NoKingdom)?;
            kingdom.treasury = kingdom.treasury.saturating_sub(cost_coins);
            if !kingdom.spend_goods(cost_goods) {
                *kingdom = old.clone();
                return Err(ClaimError::MissingGoods);
            }
            kingdom.build_serial = kingdom.build_serial.saturating_add(1);
            let job = BuildJob {
                id: job_id,
                kind: BuildJobKind::NewBuilding(kind),
                pos,
                target_level: 1,
                target_half_extent: 0,
                required_work: config.build_work.max(1),
                work_done: 0,
                paid_coins: cost_coins,
                paid_goods: cost_goods,
                started_day: day,
                scaffold: true,
            };
            kingdom.build_jobs.push(job.clone());
            kingdom.push_log(day, KingdomLogKind::BuildPlanPlaced, kind.id().to_string());
            job
        };
        if let Err(error) = self.save() {
            warn!("Could not save build plan: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(job)
    }

    /// Queue a second build job to upgrade a completed town building on its
    /// spot.
    pub fn start_town_upgrade(
        &mut self,
        actor: Uuid,
        pos: Vec3<i32>,
        day: u64,
    ) -> Result<BuildJob, ClaimError> {
        let config = self.config.clone();
        let (kingdom_id, job_id, kind, target_level, cost_coins, cost_goods) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.claim.contains(pos) {
                return Err(ClaimError::NoClaim);
            }
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if kingdom.build_jobs.iter().any(|job| job.pos == pos) {
                return Err(ClaimError::BuildingLimitReached);
            }
            let building = kingdom
                .town_building_at(pos)
                .ok_or(ClaimError::BuildingRequired)?;
            let (cost_coins, cost_goods) = kingdom
                .town_upgrade_cost(building, &config)
                .ok_or(ClaimError::BuildingMaxLevel)?;
            if kingdom.treasury < cost_coins {
                return Err(ClaimError::InsufficientTreasury);
            }
            if kingdom.storehouse_used() < cost_goods {
                return Err(ClaimError::MissingGoods);
            }
            (
                kingdom.id,
                Uuid::new_v4(),
                building.kind,
                building.level.saturating_add(1),
                cost_coins,
                cost_goods,
            )
        };
        let old = self
            .kingdom_by_id(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .clone();
        let job = {
            let kingdom = self
                .kingdom_by_id_mut(kingdom_id)
                .ok_or(ClaimError::NoKingdom)?;
            kingdom.treasury = kingdom.treasury.saturating_sub(cost_coins);
            if !kingdom.spend_goods(cost_goods) {
                *kingdom = old.clone();
                return Err(ClaimError::MissingGoods);
            }
            let job = BuildJob {
                id: job_id,
                kind: BuildJobKind::UpgradeBuilding(kind),
                pos,
                target_level,
                target_half_extent: 0,
                required_work: config
                    .town_upgrade_work
                    .saturating_mul(u64::from(target_level))
                    .max(1),
                work_done: 0,
                paid_coins: cost_coins,
                paid_goods: cost_goods,
                started_day: day,
                scaffold: true,
            };
            kingdom.build_jobs.push(job.clone());
            kingdom.push_log(day, KingdomLogKind::BuildPlanPlaced, kind.id().to_string());
            job
        };
        if let Err(error) = self.save() {
            warn!("Could not save building upgrade job: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(job)
    }

    /// Start an expansion job. Villagers clear the land and the border moves
    /// out when the job completes. Cost rises with the new claim size.
    pub fn start_expansion(&mut self, actor: Uuid, day: u64) -> Result<BuildJob, ClaimError> {
        let config = self.config.clone();
        let (kingdom_id, job_id, target, cost_coins, cost_goods, center) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if kingdom
                .build_jobs
                .iter()
                .any(|job| matches!(job.kind, BuildJobKind::ExpandClaim))
            {
                return Err(ClaimError::BuildingLimitReached);
            }
            let target = kingdom
                .next_expansion_target(&config)
                .ok_or(ClaimError::BuildingLimitReached)?;
            self.validate_resize(actor, target)?;
            let (cost_coins, cost_goods) = kingdom.expansion_cost(target, &config);
            if kingdom.treasury < cost_coins {
                return Err(ClaimError::InsufficientTreasury);
            }
            if kingdom.storehouse_used() < cost_goods {
                return Err(ClaimError::MissingGoods);
            }
            (
                kingdom.id,
                Uuid::new_v4(),
                target,
                cost_coins,
                cost_goods,
                kingdom.claim.center,
            )
        };
        let old = self
            .kingdom_by_id(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .clone();
        let job = {
            let kingdom = self
                .kingdom_by_id_mut(kingdom_id)
                .ok_or(ClaimError::NoKingdom)?;
            kingdom.treasury = kingdom.treasury.saturating_sub(cost_coins);
            if !kingdom.spend_goods(cost_goods) {
                *kingdom = old.clone();
                return Err(ClaimError::MissingGoods);
            }
            let job = BuildJob {
                id: job_id,
                kind: BuildJobKind::ExpandClaim,
                pos: center,
                target_level: 0,
                target_half_extent: target,
                required_work: kingdom.expansion_work(target, &config).max(1),
                work_done: 0,
                paid_coins: cost_coins,
                paid_goods: cost_goods,
                started_day: day,
                scaffold: true,
            };
            kingdom.build_jobs.push(job.clone());
            kingdom.push_log(day, KingdomLogKind::BuildPlanPlaced, "expand".to_string());
            job
        };
        if let Err(error) = self.save() {
            warn!("Could not save expansion job: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(job)
    }

    /// Cancel an active build job and refund part of the coins and goods.
    pub fn cancel_build_job(&mut self, actor: Uuid, job_id: Uuid) -> Result<BuildCancelReport, ClaimError> {
        let config = self.config.clone();
        let (kingdom_id, refund_coins, refund_goods, job_kind, job_pos) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            let job = kingdom
                .build_jobs
                .iter()
                .find(|job| job.id == job_id)
                .ok_or(ClaimError::BuildJobRequired)?;
            let percent = u64::from(config.cancel_refund_percent.min(100));
            (
                kingdom.id,
                job.paid_coins.saturating_mul(percent) / 100,
                job.paid_goods.saturating_mul(percent) / 100,
                job.kind,
                job.pos,
            )
        };
        let restore_block = match job_kind {
            BuildJobKind::NewBuilding(_) => Some(common::terrain::Block::empty()),
            BuildJobKind::UpgradeBuilding(kind) => Some(
                self.kingdom_by_id(kingdom_id)
                    .and_then(|kingdom| kingdom.town_building_at(job_pos))
                    .map_or_else(
                        || kind.block_for_level(1),
                        |building| kind.block_for_level(building.level),
                    ),
            ),
            BuildJobKind::ExpandClaim => None,
        };
        let old = self
            .kingdom_by_id(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .clone();
        if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
            kingdom.build_jobs.retain(|job| job.id != job_id);
            kingdom.treasury = kingdom.treasury.saturating_add(refund_coins);
            if refund_goods > 0 {
                let entry = kingdom
                    .storehouse
                    .entry(config.build_goods_refund_item.clone())
                    .or_default();
                *entry = entry.saturating_add(refund_goods);
            }
            if let Some(block) = restore_block {
                kingdom.pending_world_blocks.push((job_pos, block));
            }
        }
        if let Err(error) = self.save() {
            warn!("Could not save cancelled build job: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(BuildCancelReport {
            refund_coins,
            refund_goods,
        })
    }

    /// Put on a short play at the drama stage about a real recent town event.
    pub fn put_on_play(&mut self, actor: Uuid, day: u64) -> Result<DramaReport, ClaimError> {
        let config = self.config.clone();
        let (kingdom_id, event, boost, until_day) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if kingdom
                .completed_building(TownBuildingKind::DramaStage)
                .is_none()
            {
                return Err(ClaimError::BuildingRequired);
            }
            let event = if kingdom
                .last_war_win_day
                .is_some_and(|won| day <= won.saturating_add(config.drama_war_days))
            {
                "war victory".to_string()
            } else if kingdom.last_big_harvest_day.is_some() {
                "big harvest".to_string()
            } else {
                "town life".to_string()
            };
            let boost = config.drama_boost;
            let until_day = day.saturating_add(config.drama_days);
            (kingdom.id, event, boost, until_day)
        };
        let old = self
            .kingdom_by_id(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .clone();
        if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
            kingdom.drama_event = event.clone();
            kingdom.drama_boost_until = until_day;
            kingdom.push_log(day, KingdomLogKind::DramaPlayed, event.clone());
        }
        if let Err(error) = self.save() {
            warn!("Could not save drama play: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(DramaReport {
            event,
            boost,
            until_day,
        })
    }

    /// Pay coins from the kingdom treasury to a district noble. Coins stay conserved.
    pub fn pay_noble(&mut self, actor: Uuid, district_id: u32, coins: u64) -> Result<Noble, ClaimError> {
        let kingdom_id = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if kingdom.treasury < coins {
                return Err(ClaimError::InsufficientTreasury);
            }
            kingdom.id
        };
        let old = self.kingdom_by_id(kingdom_id).ok_or(ClaimError::NoKingdom)?.clone();
        let result = {
            let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
            let noble = kingdom
                .nobles
                .iter_mut()
                .find(|noble| noble.district_id == district_id)
                .ok_or(ClaimError::NobleUnavailable)?;
            kingdom.treasury = kingdom.treasury.saturating_sub(coins);
            noble.coins = noble.coins.saturating_add(coins);
            noble.clone()
        };
        if let Err(error) = self.save() {
            warn!("Could not save noble payment: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(result)
    }

    /// Invite a guild master for a trade and update the guild master name.
    pub fn invite_guild(
        &mut self,
        actor: Uuid,
        trade: GuildTrade,
        master_name: &str,
    ) -> Result<Guild, ClaimError> {
        let name = master_name.trim();
        if name.is_empty() {
            return Err(ClaimError::InvalidName);
        }
        let kingdom_id = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            kingdom.id
        };
        let old = self.kingdom_by_id(kingdom_id).ok_or(ClaimError::NoKingdom)?.clone();
        let guild = {
            let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
            kingdom.ensure_guilds();
            let guild = kingdom
                .guilds
                .iter_mut()
                .find(|guild| guild.trade == trade)
                .ok_or(ClaimError::TargetUnavailable)?;
            guild.master_name = name.to_string();
            guild.clone()
        };
        if let Err(error) = self.save() {
            warn!("Could not save guild invite: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(guild)
    }

    /// Sign a trade pact directly with a nearby kingdom.
    pub fn sign_trade_pact(&mut self, actor: Uuid, target_id: Uuid, day: u64) -> Result<TradePact, ClaimError> {
        let (from_id, from_name, target_name) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !matches!(
                kingdom.role_of(actor),
                Some(KingdomRole::Owner | KingdomRole::Officer)
            ) {
                return Err(ClaimError::NotOwner);
            }
            let target = self
                .kingdom_by_id(target_id)
                .ok_or(ClaimError::TradeUnavailable)?;
            if target.id == kingdom.id || self.war_between(kingdom.id, target.id).is_some() {
                return Err(ClaimError::TradeUnavailable);
            }
            if Self::min_claim_gap(kingdom, target) > self.config.trade_range {
                return Err(ClaimError::TradeUnavailable);
            }
            if self.trade_pacts.iter().any(|pact| {
                (pact.kingdom_a == kingdom.id && pact.kingdom_b == target.id)
                    || (pact.kingdom_a == target.id && pact.kingdom_b == kingdom.id)
            }) {
                return Err(ClaimError::TradeAlreadyExists);
            }
            (kingdom.id, kingdom.name.clone(), target.name.clone())
        };
        let pact = TradePact {
            id: Uuid::new_v4(),
            kingdom_a: from_id,
            kingdom_a_name: from_name.clone(),
            kingdom_b: target_id,
            kingdom_b_name: target_name.clone(),
            signed_day: day,
            next_caravan_day: day.saturating_add(self.config.caravan_interval_days.max(1)),
            toll_coins: 5,
        };
        self.trade_pacts.push(pact.clone());
        if let Some(kingdom) = self.kingdom_by_id_mut(from_id) {
            kingdom.push_log(day, KingdomLogKind::TradePactSigned, target_name.clone());
        }
        if let Some(kingdom) = self.kingdom_by_id_mut(target_id) {
            kingdom.push_log(day, KingdomLogKind::TradePactSigned, from_name.clone());
        }
        self.trade_offers.retain(|offer| {
            !((offer.from_id == from_id && offer.to_id == target_id)
                || (offer.from_id == target_id && offer.to_id == from_id))
        });
        if let Err(error) = self.save() {
            warn!("Could not save signed trade pact: {error}");
            self.trade_pacts.retain(|existing| existing.id != pact.id);
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(pact)
    }

    /// Ensure district castles, jails and active festival blocks are queued.
    pub fn queue_world_structures(&mut self, day: u64) {
        for kingdom in &mut self.kingdoms {
            kingdom.ensure_districts();
            kingdom.queue_festival_blocks(day);
        }
    }

    /// A noble pays for a festival day: decorations, a market bonus and
    /// villagers gathering in the district.
    pub fn hold_noble_festival(
        &mut self,
        actor: Uuid,
        district_id: u32,
        day: u64,
    ) -> Result<FestivalReport, ClaimError> {
        let config = self.config.clone();
        let (kingdom_id, noble_id, center) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            let noble = kingdom
                .nobles
                .iter()
                .find(|noble| noble.district_id == district_id)
                .ok_or(ClaimError::NobleUnavailable)?;
            if noble.coins < FESTIVAL_COST_COINS {
                return Err(ClaimError::InsufficientTreasury);
            }
            let center = kingdom
                .districts
                .iter()
                .find(|district| district.id == district_id)
                .ok_or(ClaimError::UnknownDistrict)?
                .center;
            (kingdom.id, noble.id, center)
        };
        let old = self.kingdom_by_id(kingdom_id).ok_or(ClaimError::NoKingdom)?.clone();
        {
            let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
            let noble = kingdom
                .nobles
                .iter_mut()
                .find(|noble| noble.id == noble_id)
                .ok_or(ClaimError::NobleUnavailable)?;
            noble.coins = noble.coins.saturating_sub(FESTIVAL_COST_COINS);
            kingdom.festivals.push(FestivalDay {
                day,
                district_id,
                noble_id,
                cost_coins: FESTIVAL_COST_COINS,
                decorations: true,
                market_bonus_percent: FESTIVAL_MARKET_BONUS_PERCENT,
                stall_bonus_percent: FESTIVAL_STALL_BONUS_PERCENT,
                music_pos: Some(center),
            });
            kingdom.festival_boost_until = day;
            kingdom.festival_market_bonus_percent = FESTIVAL_MARKET_BONUS_PERCENT;
            kingdom.festival_stall_bonus_percent = FESTIVAL_STALL_BONUS_PERCENT;
            kingdom.end_feuds_involving(district_id, day);
            if let Some(district) = kingdom.districts.iter_mut().find(|d| d.id == district_id) {
                district.happiness = (district.happiness + 15).clamp(0, 100);
            }
            kingdom.push_log(day, KingdomLogKind::FestivalHeld, kingdom.name.clone());
        }
        if let Err(error) = self.save() {
            warn!("Could not save noble festival: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        let recipients = self.member_uuids(kingdom_id);
        self.push_notice(
            recipients,
            Content::Plain(format!(
                "Town crier: A festival starts in district {district_id}! Stalls give +{FESTIVAL_STALL_BONUS_PERCENT}% trade today and music plays at the square."
            )),
        );
        Ok(FestivalReport {
            boost: config.festival_boost.max(FESTIVAL_MARKET_BONUS_PERCENT),
            until_day: day,
            settlers: 0,
            cost_coins: FESTIVAL_COST_COINS,
        })
    }

    /// Report an overworld crime at a world position. The kingdom that owns
    /// the claim and the nearest district respond. No ruler permission is needed.
    pub fn report_overworld_crime(
        &mut self,
        pos: Vec3<f32>,
        kind: CrimeKind,
        offender_name: &str,
        offender_uuid: Option<Uuid>,
        day: u64,
    ) -> Option<CrimeReport> {
        let ipos = pos.map(|e| e.floor() as i32);
        let (owner, district_id) = self.kingdoms.iter().find_map(|kingdom| {
            if !kingdom.contains_claim(ipos) {
                return None;
            }
            let district = kingdom.districts.iter().min_by_key(|district| {
                let dx = i64::from(district.center.x - ipos.x);
                let dy = i64::from(district.center.y - ipos.y);
                dx * dx + dy * dy
            })?;
            Some((kingdom.owner, district.id))
        })?;
        let report = self
            .report_crime(owner, district_id, kind, offender_name, day)
            .ok()?;
        let mut updated = false;
        if let Some(jail_id) = report.jail_id
            && let Some(kingdom_id) = self.kingdom_of(owner).map(|kingdom| kingdom.id)
            && let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id)
            && let Some(jail) = kingdom.jails.iter_mut().find(|jail| jail.id == jail_id)
        {
            jail.offender_pos = Some(ipos);
            jail.offender_uuid = offender_uuid;
            updated = true;
        }
        if updated {
            self.save_best_effort();
        }
        Some(report)
    }

    /// Corrupt the noble of the district at a world position. Crime rises at
    /// once and the noble's corrupt trait lowers next-day district output.
    pub fn corrupt_district(&mut self, pos: Vec3<f32>, day: u64) -> Option<u32> {
        let ipos = pos.map(|e| e.floor() as i32);
        let (kingdom_id, district_id) = self.kingdoms.iter().find_map(|kingdom| {
            if !kingdom.contains_claim(ipos) {
                return None;
            }
            let district = kingdom.districts.iter().min_by_key(|district| {
                let dx = i64::from(district.center.x - ipos.x);
                let dy = i64::from(district.center.y - ipos.y);
                dx * dx + dy * dy
            })?;
            Some((kingdom.id, district.id))
        })?;
        let old = self.kingdom_by_id(kingdom_id)?.clone();
        let crime = {
            let kingdom = self.kingdom_by_id_mut(kingdom_id)?;
            let crime = {
                let district = kingdom
                    .districts
                    .iter_mut()
                    .find(|district| district.id == district_id)?;
                district.crime = (district.crime + 12).clamp(0, 100);
                district.record_crime_event(CrimeKind::Theft);
                district.crime
            };
            if let Some(noble) = kingdom
                .nobles
                .iter_mut()
                .find(|noble| noble.district_id == district_id)
            {
                noble.traits.corrupt = true;
                noble.note_crime(day);
            }
            kingdom.push_log(day, KingdomLogKind::ClaimAttacked, format!("corrupt noble district {district_id}"));
            crime
        };
        if let Err(error) = self.save() {
            warn!("Could not save corrupted district: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return None;
        }
        Some(crime as u32)
    }

    /// A crime is reported in a district. The guard responds, crime rises,
    /// and the offender is held in jail for a number of days.
    pub fn report_crime(
        &mut self,
        actor: Uuid,
        district_id: u32,
        kind: CrimeKind,
        offender_name: &str,
        day: u64,
    ) -> Result<CrimeReport, ClaimError> {
        let kingdom_id = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            kingdom.id
        };
        let old = self.kingdom_by_id(kingdom_id).ok_or(ClaimError::NoKingdom)?.clone();
        let members = self.member_uuids(kingdom_id);
        let (report, crier) = {
            let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
            let noble = kingdom
                .nobles
                .iter()
                .find(|noble| noble.district_id == district_id)
                .cloned();
            let guards = noble.as_ref().map_or(0, |noble| noble.retinue.guards);
            let crime_after = {
                let district = kingdom
                    .districts
                    .iter_mut()
                    .find(|district| district.id == district_id)
                    .ok_or(ClaimError::UnknownDistrict)?;
                district.record_crime_event(kind)
            };
            let guard_responded = guards > 0;
            let jail_days = kind.base_jail_days();
            let jail_id = if guard_responded {
                let id = Uuid::new_v4();
                kingdom.jails.push(JailTerm {
                    id,
                    offender_name: if offender_name.trim().is_empty() {
                        "Unknown offender".to_string()
                    } else {
                        offender_name.trim().to_string()
                    },
                    district_id,
                    crime: kind,
                    days_remaining: jail_days,
                    fine_coins: kind.base_fine(),
                    offender_purse: 40,
                    paid_fine: 0,
                    offender_pos: None,
                    jail_pos: kingdom
                        .districts
                        .iter()
                        .find(|district| district.id == district_id)
                        .map(|district| {
                            common::nobility::jail_position(district.center, district.radius.max(1))
                        }),
                    offender_uuid: None,
                });
                Some(id)
            } else {
                None
            };
            if let Some(noble) = kingdom
                .nobles
                .iter_mut()
                .find(|noble| noble.district_id == district_id)
            {
                noble.note_crime(day);
            }
            let report = CrimeReport {
                district_id,
                kind,
                crime_after,
                guard_responded,
                guards_sent: if guard_responded { guards.min(4) } else { 0 },
                jail_id,
                jail_days: if guard_responded { jail_days } else { 0 },
            };
            let crier = report.jail_id.map(|_| {
                let name = if offender_name.trim().is_empty() {
                    "An unknown offender"
                } else {
                    offender_name.trim()
                };
                format!(
                    "Town crier: {name} was jailed in district {} for {} days.",
                    report.district_id, report.jail_days
                )
            });
            (report, crier)
        };
        if let Err(error) = self.save() {
            warn!("Could not save crime report: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        if let Some(crier) = crier {
            self.push_notice(members, Content::Plain(crier));
        }
        Ok(report)
    }

    /// Start a feud between two districts of the actor's kingdom. Feuds last
    /// 14 days unless ended by paid peace or a festival.
    pub fn declare_district_feud(
        &mut self,
        actor: Uuid,
        district_a: u32,
        district_b: u32,
        day: u64,
    ) -> Result<DistrictFeud, ClaimError> {
        let (kingdom_id, name_a, name_b) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if district_a == district_b {
                return Err(ClaimError::TargetUnavailable);
            }
            let name_a = kingdom
                .districts
                .iter()
                .find(|district| district.id == district_a)
                .ok_or(ClaimError::UnknownDistrict)?
                .name
                .clone();
            let name_b = kingdom
                .districts
                .iter()
                .find(|district| district.id == district_b)
                .ok_or(ClaimError::UnknownDistrict)?
                .name
                .clone();
            if kingdom.feud_between(district_a, district_b, day).is_some() {
                return Err(ClaimError::TargetUnavailable);
            }
            (kingdom.id, name_a, name_b)
        };
        let old = self.kingdom_by_id(kingdom_id).ok_or(ClaimError::NoKingdom)?.clone();
        let feud = {
            let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
            kingdom.expire_feuds(day);
            let feud = DistrictFeud::new(Uuid::new_v4(), district_a, district_b, day);
            kingdom.feuds.push(feud.clone());
            kingdom.push_log(
                day,
                KingdomLogKind::WarDeclared,
                format!("feud between districts {district_a} and {district_b}"),
            );
            feud
        };
        if let Err(error) = self.save() {
            warn!("Could not save district feud: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        let recipients = self.member_uuids(kingdom_id);
        self.push_notice(
            recipients,
            Content::Plain(format!(
                "Town crier: {name_a} and {name_b} are in a feud! Trade stops between them for {FEUD_DURATION_DAYS} days."
            )),
        );
        Ok(feud)
    }

    /// Pay coins from the treasury to end a feud with peace. The coins go to
    /// the two feuding district nobles so coins stay conserved.
    pub fn pay_feud_peace(
        &mut self,
        actor: Uuid,
        feud_id: Uuid,
        day: u64,
    ) -> Result<FeudPeaceReport, ClaimError> {
        let kingdom_id = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if !kingdom
                .feuds
                .iter()
                .any(|feud| feud.id == feud_id && feud.active(day))
            {
                return Err(ClaimError::TargetUnavailable);
            }
            kingdom.id
        };
        let old = self.kingdom_by_id(kingdom_id).ok_or(ClaimError::NoKingdom)?.clone();
        let report = {
            let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
            if kingdom.treasury < FEUD_PEACE_COST_COINS {
                return Err(ClaimError::InsufficientTreasury);
            }
            let index = kingdom
                .feuds
                .iter()
                .position(|feud| feud.id == feud_id && feud.active(day))
                .ok_or(ClaimError::TargetUnavailable)?;
            let feud = kingdom.feuds.remove(index);
            kingdom.treasury = kingdom.treasury.saturating_sub(FEUD_PEACE_COST_COINS);
            let share = FEUD_PEACE_COST_COINS / 2;
            let rest = FEUD_PEACE_COST_COINS - share;
            for (district_id, coins) in [(feud.district_a, share), (feud.district_b, rest)] {
                if let Some(noble) = kingdom
                    .nobles
                    .iter_mut()
                    .find(|noble| noble.district_id == district_id)
                {
                    noble.coins = noble.coins.saturating_add(coins);
                }
            }
            kingdom.push_log(
                day,
                KingdomLogKind::PeaceMade,
                format!("feud {} ended for {} coins", feud.id, FEUD_PEACE_COST_COINS),
            );
            FeudPeaceReport {
                feud,
                cost_coins: FEUD_PEACE_COST_COINS,
            }
        };
        if let Err(error) = self.save() {
            warn!("Could not save feud peace: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        let recipients = self.member_uuids(kingdom_id);
        self.push_notice(
            recipients,
            Content::Plain(format!(
                "Town crier: Peace made between districts {} and {} for {} coins.",
                report.feud.district_a, report.feud.district_b, report.cost_coins
            )),
        );
        Ok(report)
    }

    /// Jail a district noble: adds a jail term and a town crier chat line.
    pub fn jail_noble(
        &mut self,
        actor: Uuid,
        district_id: u32,
        days: u32,
        day: u64,
    ) -> Result<JailTerm, ClaimError> {
        let kingdom_id = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            kingdom.id
        };
        let old = self.kingdom_by_id(kingdom_id).ok_or(ClaimError::NoKingdom)?.clone();
        let term = {
            let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
            let district = kingdom
                .districts
                .iter()
                .find(|district| district.id == district_id)
                .ok_or(ClaimError::UnknownDistrict)?
                .clone();
            let noble = kingdom
                .nobles
                .iter_mut()
                .find(|noble| noble.district_id == district_id)
                .ok_or(ClaimError::NobleUnavailable)?;
            noble.note_crime(day);
            let term = JailTerm {
                id: Uuid::new_v4(),
                offender_name: noble.name.clone(),
                district_id,
                crime: CrimeKind::Assault,
                days_remaining: days.clamp(1, 30),
                fine_coins: CrimeKind::Assault.base_fine(),
                offender_purse: 0,
                paid_fine: 0,
                offender_pos: None,
                jail_pos: Some(common::nobility::jail_position(
                    district.center,
                    district.radius.max(1),
                )),
                offender_uuid: None,
            };
            kingdom.jails.push(term.clone());
            kingdom.push_log(
                day,
                KingdomLogKind::ClaimAttacked,
                format!(
                    "noble {} jailed in district {district_id}",
                    term.offender_name
                ),
            );
            term
        };
        if let Err(error) = self.save() {
            warn!("Could not save jailed noble: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        let recipients = self.member_uuids(kingdom_id);
        self.push_notice(
            recipients,
            Content::Plain(format!(
                "Town crier: Noble {} is jailed for {} days!",
                term.offender_name, term.days_remaining
            )),
        );
        Ok(term)
    }

    /// The noble's court fines or releases a jailed offender.
    pub fn hold_court(
        &mut self,
        actor: Uuid,
        jail_id: Uuid,
        decision: CourtDecision,
        day: u64,
    ) -> Result<CourtReport, ClaimError> {
        let kingdom_id = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            kingdom.id
        };
        let old = self.kingdom_by_id(kingdom_id).ok_or(ClaimError::NoKingdom)?.clone();
        let report = {
            let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
            let index = kingdom
                .jails
                .iter()
                .position(|jail| jail.id == jail_id)
                .ok_or(ClaimError::TargetUnavailable)?;
            let term = kingdom.jails.remove(index);
            let days_remaining = term.days_remaining;
            let fine_paid = match decision {
                CourtDecision::Fine => {
                    let paid = term.fine_coins.min(term.offender_purse);
                    kingdom.treasury = kingdom.treasury.saturating_add(paid);
                    paid
                }
                CourtDecision::Release => 0,
            };
            CourtReport {
                jail_id,
                decision,
                released: true,
                days_remaining,
                fine_paid,
            }
        };
        let _ = day;
        if let Err(error) = self.save() {
            warn!("Could not save court decision: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(report)
    }

    /// Change guild dues. Price effect follows the dues rate.
    pub fn set_guild_dues(
        &mut self,
        actor: Uuid,
        trade: GuildTrade,
        dues_percent: u32,
    ) -> Result<Guild, ClaimError> {
        let kingdom_id = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            kingdom.id
        };
        let old = self.kingdom_by_id(kingdom_id).ok_or(ClaimError::NoKingdom)?.clone();
        let guild = {
            let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
            kingdom.ensure_districts();
            let guild = kingdom
                .guilds
                .iter_mut()
                .find(|guild| guild.trade == trade)
                .ok_or(ClaimError::TargetUnavailable)?;
            guild.dues_percent = dues_percent.min(20);
            guild.price_effect_percent = -(guild.dues_percent as i32);
            guild.clone()
        };
        if let Err(error) = self.save() {
            warn!("Could not save guild dues: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(guild)
    }

    /// Hold a paid festival day for a bigger happiness boost and a chance of
    /// new settlers.
    pub fn hold_festival(&mut self, actor: Uuid, day: u64) -> Result<FestivalReport, ClaimError> {
        let config = self.config.clone();
        let (kingdom_id, cost_coins, boost, until_day) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if kingdom
                .completed_building(TownBuildingKind::FestivalGrounds)
                .is_none()
            {
                return Err(ClaimError::FestivalUnavailable);
            }
            if kingdom.treasury < config.festival_cost_coins {
                return Err(ClaimError::InsufficientTreasury);
            }
            (
                kingdom.id,
                config.festival_cost_coins,
                config.festival_boost,
                day.saturating_add(config.festival_days),
            )
        };
        let old = self
            .kingdom_by_id(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .clone();
        let settlers = {
            let kingdom = self
                .kingdom_by_id_mut(kingdom_id)
                .ok_or(ClaimError::NoKingdom)?;
            kingdom.treasury = kingdom.treasury.saturating_sub(cost_coins);
            kingdom.festival_boost_until = until_day;
            let roll = day
                .wrapping_mul(37)
                .wrapping_add((kingdom.id.as_u128() & 0xffff) as u64)
                % 100;
            let mut settlers = 0u32;
            if roll < u64::from(config.festival_settler_percent.min(100))
                && kingdom.villagers < kingdom.villager_capacity(&config)
            {
                kingdom.villagers = kingdom.villagers.saturating_add(1);
                settlers = 1;
            }
            kingdom.push_log(day, KingdomLogKind::FestivalHeld, settlers.to_string());
            settlers
        };
        if let Err(error) = self.save() {
            warn!("Could not save festival: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        if settlers > 0
            && let Some(kingdom) = self.kingdom_by_id(kingdom_id)
        {
            let base = kingdom.capital.unwrap_or(kingdom.claim.center);
            let spawn = PendingVillagerSpawn {
                kingdom_id,
                pos: villager_spawn_pos(base, kingdom.villagers.saturating_sub(1)),
            };
            self.pending_villager_spawns.push(spawn);
        }
        Ok(FestivalReport {
            boost,
            until_day,
            settlers,
            cost_coins,
        })
    }

    /// Add an ability to Rare or better gear at the enchanter for coins and a
    /// rare material.
    pub fn enchant_gear(
        &mut self,
        actor: Uuid,
        item: &str,
        material_ok: bool,
        day: u64,
    ) -> Result<EnchantReport, ClaimError> {
        let config = self.config.clone();
        let (kingdom_id, ability, cost_coins) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            if kingdom
                .completed_building(TownBuildingKind::Enchanter)
                .is_none()
            {
                return Err(ClaimError::EnchantUnavailable);
            }
            if item.trim().is_empty() {
                return Err(ClaimError::NotRareGear);
            }
            if !material_ok {
                return Err(ClaimError::MissingMaterial);
            }
            if kingdom.treasury < config.enchant_cost_coins {
                return Err(ClaimError::InsufficientTreasury);
            }
            let abilities = EnchantAbility::ALL;
            let ability = abilities[kingdom.enchanted_abilities.len() % abilities.len()]
                .name()
                .to_string();
            (kingdom.id, ability, config.enchant_cost_coins)
        };
        let old = self
            .kingdom_by_id(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .clone();
        if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
            kingdom.treasury = kingdom.treasury.saturating_sub(cost_coins);
            kingdom.enchanted_abilities.push(ability.clone());
            kingdom.record_ledger(
                LedgerEntry {
                    day,
                    coins_in: 0,
                    coins_out: cost_coins,
                    label: format!("enchant:{}", item),
                },
                &config,
            );
            kingdom.push_log(
                day,
                KingdomLogKind::Enchanted,
                format!("{item} + {ability}"),
            );
        }
        if let Err(error) = self.save() {
            warn!("Could not save enchant: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(EnchantReport {
            item: item.to_string(),
            ability,
            cost_coins,
        })
    }

    /// Remove the building or active plan at `pos` during terrain rollback.
    pub fn remove_build_job_or_building_at(&mut self, pos: Vec3<i32>) -> Option<Uuid> {
        let index = self.kingdoms.iter().position(|kingdom| {
            kingdom.town_buildings.iter().any(|building| building.pos == pos)
                || kingdom.build_jobs.iter().any(|job| job.pos == pos)
        })?;
        let config = self.config.clone();
        let kingdom = &mut self.kingdoms[index];
        let kingdom_id = kingdom.id;
        if let Some(job) = kingdom.build_jobs.iter().find(|job| job.pos == pos).cloned() {
            kingdom.build_jobs.retain(|job| job.pos != pos);
            kingdom.treasury = kingdom.treasury.saturating_add(job.paid_coins);
            if job.paid_goods > 0 {
                let entry = kingdom
                    .storehouse
                    .entry(config.build_goods_refund_item.clone())
                    .or_default();
                *entry = entry.saturating_add(job.paid_goods);
            }
        }
        kingdom.town_buildings.retain(|building| building.pos != pos);
        self.save_best_effort();
        Some(kingdom_id)
    }

    /// Remove the building at `pos` (Town Hall, barracks, storehouse
    /// upgrade, mine, new buildings, wall, or gate). Breaking the Town Hall
    /// clears the capital and recomputes the level. Used both for mining and
    /// for terrain-commit rollback.
    pub fn remove_building_at(&mut self, pos: Vec3<i32>) -> Option<Uuid> {
        let config = self.config.clone();
        let index = self.kingdoms.iter().position(|kingdom| {
            kingdom.contains_structure_at(pos)
                || kingdom.town_buildings.iter().any(|building| building.pos == pos)
                || kingdom.build_jobs.iter().any(|job| job.pos == pos)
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
        if kingdom.mine == Some(pos) {
            kingdom.mine = None;
        }
        if kingdom.sawmill == Some(pos) {
            kingdom.sawmill = None;
        }
        if kingdom.quarry == Some(pos) {
            kingdom.quarry = None;
        }
        if kingdom.tavern == Some(pos) {
            kingdom.tavern = None;
        }
        kingdom.walls.retain(|wall| *wall != pos);
        kingdom.gates.retain(|gate| *gate != pos);
        for town in &mut kingdom.towns {
            if town.capital == Some(pos) {
                town.capital = None;
            }
            if town.barracks == Some(pos) {
                town.barracks = None;
            }
            if town.storehouse_upgrade == Some(pos) {
                town.storehouse_upgrade = None;
            }
            if town.mine == Some(pos) {
                town.mine = None;
            }
            if town.sawmill == Some(pos) {
                town.sawmill = None;
            }
            if town.quarry == Some(pos) {
                town.quarry = None;
            }
            if town.tavern == Some(pos) {
                town.tavern = None;
            }
            town.walls.retain(|wall| *wall != pos);
            town.gates.retain(|gate| *gate != pos);
        }
        kingdom.town_buildings.retain(|building| building.pos != pos);
        kingdom.build_jobs.retain(|job| job.pos != pos);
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
        let (kingdom_id, spawn_pos, max_units) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !kingdom.can_build(actor) {
                return Err(ClaimError::NotOwner);
            }
            let Some(barracks) = kingdom.barracks else {
                return Err(ClaimError::BarracksRequired);
            };
            let max_units = kingdom.max_units(&config);
            if kingdom.units.len() as u32 >= max_units {
                return Err(ClaimError::UnitLimitReached);
            }
            (kingdom.id, barracks, max_units)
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
            max_units,
            cost: unit.cost,
            unit,
        })
    }

    fn member_uuids(&self, kingdom_id: Uuid) -> Vec<Uuid> {
        self.kingdom_by_id(kingdom_id)
            .map(|kingdom| {
                std::iter::once(kingdom.owner)
                    .chain(kingdom.members.iter().map(|member| member.uuid))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn push_notice(&mut self, recipients: Vec<Uuid>, content: Content) {
        if !recipients.is_empty() {
            self.pending_war_notices.push(WarNotice {
                recipients,
                content,
            });
        }
    }

    pub fn take_war_notices(&mut self) -> Vec<WarNotice> {
        std::mem::take(&mut self.pending_war_notices)
    }

    fn min_claim_gap(a: &Kingdom, b: &Kingdom) -> i32 {
        let a_claims = a.all_claims();
        let b_claims = b.all_claims();
        a_claims
            .iter()
            .flat_map(|own| b_claims.iter().map(move |other| own.gap_between(other)))
            .min()
            .unwrap_or(i32::MAX)
    }

    /// Declare war on another visible claim. Costs coins from the treasury,
    /// logs the declaration in both kingdoms, and messages both kingdoms.
    pub fn declare_war(
        &mut self,
        actor: Uuid,
        target_kingdom_id: Uuid,
        day: u64,
    ) -> Result<KingdomWar, ClaimError> {
        let config = self.config.clone();
        let (attacker_id, attacker_name, target) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !matches!(
                kingdom.role_of(actor),
                Some(KingdomRole::Owner | KingdomRole::Officer)
            ) {
                return Err(ClaimError::NotOwner);
            }
            let target = self
                .kingdom_by_id(target_kingdom_id)
                .ok_or(ClaimError::WarTargetUnavailable)?;
            if target.id == kingdom.id {
                return Err(ClaimError::WarTargetUnavailable);
            }
            if self.active_war_for(kingdom.id).is_some()
                || self.active_war_for(target.id).is_some()
            {
                return Err(ClaimError::AlreadyAtWar);
            }
            if Self::min_claim_gap(kingdom, target) > config.war_declare_range {
                return Err(ClaimError::WarTargetUnavailable);
            }
            if kingdom.treasury < config.war_declare_cost {
                return Err(ClaimError::InsufficientTreasury);
            }
            (
                kingdom.id,
                kingdom.name.clone(),
                (target.id, target.name.clone(), target.claim),
            )
        };
        let (defender_id, defender_name, target_claim) = target;
        let war = KingdomWar {
            id: Uuid::new_v4(),
            attacker_id,
            defender_id,
            attacker_name: attacker_name.clone(),
            defender_name: defender_name.clone(),
            started_day: day,
            deadline_day: day.saturating_add(config.war_duration_days),
            siege_score: 0,
            capture_score: config.siege_capture_score,
            target_claim,
        };
        let attacker_members = self.member_uuids(attacker_id);
        let defender_members = self.member_uuids(defender_id);
        let old_treasury = self
            .kingdom_by_id(attacker_id)
            .map(|kingdom| kingdom.treasury)
            .unwrap_or(0);
        let attacker_log_len = self
            .kingdom_by_id(attacker_id)
            .map(|kingdom| kingdom.log.len())
            .unwrap_or(0);
        let defender_log_len = self
            .kingdom_by_id(defender_id)
            .map(|kingdom| kingdom.log.len())
            .unwrap_or(0);
        if let Some(kingdom) = self.kingdom_by_id_mut(attacker_id) {
            kingdom.treasury = kingdom.treasury.saturating_sub(config.war_declare_cost);
            kingdom.push_log(day, KingdomLogKind::WarDeclared, defender_name.clone());
        }
        if let Some(kingdom) = self.kingdom_by_id_mut(defender_id) {
            kingdom.push_log(day, KingdomLogKind::WarDeclared, attacker_name.clone());
        }
        self.wars.push(war.clone());
        let mut recipients = attacker_members;
        recipients.extend(defender_members);
        recipients.sort_unstable();
        recipients.dedup();
        self.push_notice(
            recipients,
            Content::localized_with_args(
                "command-kingdom-war-declared",
                [
                    ("attacker", attacker_name),
                    ("defender", defender_name),
                ],
            ),
        );
        if let Err(error) = self.save() {
            warn!("Could not save war declaration: {error}");
            self.wars.pop();
            self.pending_war_notices.clear();
            if let Some(kingdom) = self.kingdom_by_id_mut(attacker_id) {
                kingdom.treasury = old_treasury;
                kingdom.log.truncate(attacker_log_len);
            }
            if let Some(kingdom) = self.kingdom_by_id_mut(defender_id) {
                kingdom.log.truncate(defender_log_len);
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(war)
    }

    /// Make peace in the kingdom's active war. Both sides keep their land.
    pub fn make_peace(&mut self, actor: Uuid, day: u64) -> Result<KingdomWar, ClaimError> {
        let war = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !matches!(
                kingdom.role_of(actor),
                Some(KingdomRole::Owner | KingdomRole::Officer)
            ) {
                return Err(ClaimError::NotOwner);
            }
            self.active_war_for(kingdom.id)
                .cloned()
                .ok_or(ClaimError::NotAtWar)?
        };
        let Some(index) = self.wars.iter().position(|entry| entry.id == war.id) else {
            return Err(ClaimError::NotAtWar);
        };
        self.wars.remove(index);
        self.army_orders.remove(&war.attacker_id);
        self.army_orders.remove(&war.defender_id);
        if let Some(kingdom) = self.kingdom_by_id_mut(war.attacker_id) {
            kingdom.push_log(day, KingdomLogKind::PeaceMade, war.defender_name.clone());
        }
        if let Some(kingdom) = self.kingdom_by_id_mut(war.defender_id) {
            kingdom.push_log(day, KingdomLogKind::PeaceMade, war.attacker_name.clone());
        }
        let mut recipients = self.member_uuids(war.attacker_id);
        recipients.extend(self.member_uuids(war.defender_id));
        recipients.sort_unstable();
        recipients.dedup();
        self.push_notice(
            recipients,
            Content::localized_with_args(
                "command-kingdom-peace-made",
                [
                    ("attacker", war.attacker_name.clone()),
                    ("defender", war.defender_name.clone()),
                ],
            ),
        );
        self.save_best_effort();
        Ok(war)
    }

    /// Sorted tracked unit Uids that answer a rally order, capped by config.
    pub fn army_unit_uids(&self, kingdom_id: Uuid) -> Vec<Uid> {
        let mut uids: Vec<Uid> = self
            .unit_entities
            .iter()
            .filter(|(_, tracked)| tracked.kingdom_id == kingdom_id)
            .map(|(uid, _)| *uid)
            .collect();
        uids.sort_by_key(|uid| uid.0);
        uids.truncate(self.config.army_max_units as usize);
        uids
    }

    pub fn army_order(&self, kingdom_id: Uuid) -> Option<ArmyOrder> {
        self.army_orders.get(&kingdom_id).copied()
    }

    /// Gather up to the configured limit of units at the town hall, ready to
    /// march in a group to the enemy war claim.
    pub fn rally_army(
        &mut self,
        actor: Uuid,
        target_kingdom_id: Uuid,
        _day: u64,
    ) -> Result<RallyReport, ClaimError> {
        let config = self.config.clone();
        let (kingdom_id, rally_pos, target_pos, enemy_name, roster_count) = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if !matches!(
                kingdom.role_of(actor),
                Some(KingdomRole::Owner | KingdomRole::Officer)
            ) {
                return Err(ClaimError::NotOwner);
            }
            let (_, war) = self
                .war_between(kingdom.id, target_kingdom_id)
                .ok_or(ClaimError::NotAtWar)?;
            let target = self
                .kingdom_by_id(target_kingdom_id)
                .ok_or(ClaimError::WarTargetUnavailable)?;
            let tracked = self.army_unit_uids(kingdom.id).len() as u32;
            if kingdom.units.is_empty() && tracked == 0 {
                return Err(ClaimError::NoUnits);
            }
            let target_claim = if war.attacker_id == kingdom.id {
                war.target_claim
            } else {
                target.claim
            };
            let rally_base = kingdom
                .capital
                .or_else(|| kingdom.towns.iter().find_map(|town| town.capital))
                .unwrap_or(kingdom.claim.center);
            (
                kingdom.id,
                rally_base,
                target_claim.center,
                target.name.clone(),
                kingdom.units.len() as u32,
            )
        };
        let order = ArmyOrder {
            kingdom_id,
            target_kingdom_id,
            rally_pos,
            target_pos,
            phase: ArmyPhase::Rally,
        };
        self.army_orders.insert(kingdom_id, order);
        let tracked = self.army_unit_uids(kingdom_id).len() as u32;
        let unit_count = if tracked > 0 { tracked } else { roster_count }
            .min(config.army_max_units);
        let recipients = self.member_uuids(kingdom_id);
        self.push_notice(
            recipients,
            Content::localized_with_args(
                "command-kingdom-army-rallied",
                [
                    ("count", unit_count.to_string()),
                    ("max", config.army_max_units.to_string()),
                    ("target", enemy_name.clone()),
                ],
            ),
        );
        Ok(RallyReport {
            order,
            unit_count,
            max_units: config.army_max_units,
            enemy_name,
        })
    }

    /// Advance Rally orders to March once every assigned unit reached the
    /// town hall rally point. Called by the kingdom system with live positions.
    pub fn advance_army_orders(&mut self, unit_positions: &HashMap<Uid, Vec3<f32>>) {
        let radius_sq = 4.0f32 * 4.0;
        let mut to_march = Vec::new();
        for (kingdom_id, order) in &self.army_orders {
            if order.phase != ArmyPhase::Rally {
                continue;
            }
            let uids = self.army_unit_uids(*kingdom_id);
            if uids.is_empty() {
                continue;
            }
            let rally = order.rally_pos.map(|e| e as f32) + Vec3::new(0.5, 0.5, 0.5);
            let all_ready = uids.iter().all(|uid| {
                unit_positions
                    .get(uid)
                    .is_some_and(|pos| pos.distance_squared(rally) <= radius_sq)
            });
            if all_ready {
                to_march.push(*kingdom_id);
            }
        }
        for kingdom_id in to_march {
            if let Some(order) = self.army_orders.get_mut(&kingdom_id) {
                order.phase = ArmyPhase::March;
            }
        }
    }

    /// End wars that reached their deadline. The defender keeps the land.
    fn expire_wars(&mut self, day: u64) {
        let expired: Vec<KingdomWar> = self
            .wars
            .iter()
            .filter(|war| day >= war.deadline_day)
            .cloned()
            .collect();
        if expired.is_empty() {
            return;
        }
        self.wars
            .retain(|war| day < war.deadline_day);
        for war in expired {
            self.army_orders.remove(&war.attacker_id);
            self.army_orders.remove(&war.defender_id);
            if let Some(kingdom) = self.kingdom_by_id_mut(war.attacker_id) {
                kingdom.push_log(day, KingdomLogKind::WarEnded, war.defender_name.clone());
            }
            if let Some(kingdom) = self.kingdom_by_id_mut(war.defender_id) {
                kingdom.push_log(day, KingdomLogKind::WarEnded, war.attacker_name.clone());
            }
            let mut recipients = self.member_uuids(war.attacker_id);
            recipients.extend(self.member_uuids(war.defender_id));
            recipients.sort_unstable();
            recipients.dedup();
            self.push_notice(
                recipients,
                Content::localized_with_args(
                    "command-kingdom-war-ended",
                    [
                        ("attacker", war.attacker_name.clone()),
                        ("defender", war.defender_name.clone()),
                    ],
                ),
            );
        }
        self.save_best_effort();
    }

    /// Whether `actor` may break blocks in the claim at `pos` as a war
    /// attacker. True only for a member of the attacking kingdom in an active
    /// war against the claim owner.
    pub fn is_sieging_claim(&self, actor: Uuid, pos: Vec3<i32>) -> bool {
        let Some(attacker) = self.kingdom_of(actor) else {
            return false;
        };
        let Some(defender) = self.claim_at(pos) else {
            return false;
        };
        attacker.id != defender.id
            && self
                .wars
                .iter()
                .any(|war| war.attacker_id == attacker.id && war.defender_id == defender.id)
    }

    pub fn siege_mining_extra_hits(&self, actor: Uuid, pos: Vec3<i32>) -> u8 {
        if self.is_sieging_claim(actor, pos) {
            self.config.siege_mining_hit_penalty
        } else {
            0
        }
    }

    /// Score one breakable block taken by a war attacker, alert the defending
    /// units, and capture the claim when the siege score reaches the limit.
    pub fn record_siege_block(
        &mut self,
        actor_uuid: Uuid,
        alias: &str,
        pos: Vec3<i32>,
        day: u64,
    ) -> Option<SiegeOutcome> {
        let attacker_id = self.kingdom_of(actor_uuid)?.id;
        let defender = self.claim_at(pos)?;
        let defender_id = defender.id;
        let target_claim = if defender.claim.contains(pos) {
            defender.claim
        } else {
            defender
                .towns
                .iter()
                .find(|town| town.claim.contains(pos))?
                .claim
        };
        if attacker_id == defender_id {
            return None;
        }
        let war_index = self
            .wars
            .iter()
            .position(|war| war.attacker_id == attacker_id && war.defender_id == defender_id)?;
        let defense = self.record_claim_attack(pos, alias, day)?;
        self.pending_defenses.push(PendingDefense {
            kingdom_id: defender_id,
            attacker: actor_uuid,
            pos: pos.map(|e| e as f32) + Vec3::new(0.5, 0.5, 0.5),
            day,
        });
        let (score, capture_score) = {
            let war = &mut self.wars[war_index];
            war.siege_score = war
                .siege_score
                .saturating_add(self.config.siege_score_per_block);
            (war.siege_score, war.capture_score)
        };
        if score >= capture_score {
            let (defender_removed, new_capital) =
                self.complete_capture(war_index, day, target_claim);
            Some(SiegeOutcome {
                kingdom_id: attacker_id,
                defender_id,
                siege_score: score,
                capture_score,
                defenders: defense.defenders,
                defense_power: defense.defense_power,
                captured: true,
                defender_removed,
                new_capital,
            })
        } else {
            self.save_best_effort();
            Some(SiegeOutcome {
                kingdom_id: attacker_id,
                defender_id,
                siege_score: score,
                capture_score,
                defenders: defense.defenders,
                defense_power: defense.defense_power,
                captured: false,
                defender_removed: false,
                new_capital: None,
            })
        }
    }

    /// Flip a captured claim to the attacker. Buildings remain in the captured
    /// town. If the defender lost its capital, the next town becomes the home
    /// town and capital; with no towns left the kingdom falls.
    fn complete_capture(
        &mut self,
        war_index: usize,
        day: u64,
        target_claim: LandClaim,
    ) -> (bool, Option<Vec3<i32>>) {
        let war = self.wars.remove(war_index);
        self.army_orders.remove(&war.attacker_id);
        self.army_orders.remove(&war.defender_id);
        let attacker_members = self.member_uuids(war.attacker_id);
        let defender_members = self.member_uuids(war.defender_id);
        let Some(defender_idx) = self.kingdoms.iter().position(|k| k.id == war.defender_id) else {
            return (false, None);
        };
        let captured = {
            let defender = &mut self.kingdoms[defender_idx];
            if defender.claim == target_claim {
                let town = KingdomTown {
                    claim: defender.claim,
                    farms: std::mem::take(&mut defender.farms),
                    villagers: defender.villagers,
                    capital: defender.capital.take(),
                    barracks: defender.barracks.take(),
                    storehouse_upgrade: defender.storehouse_upgrade.take(),
                    mine: defender.mine.take(),
                    sawmill: defender.sawmill.take(),
                    quarry: defender.quarry.take(),
                    tavern: defender.tavern.take(),
                    walls: std::mem::take(&mut defender.walls),
                    gates: std::mem::take(&mut defender.gates),
                };
                let next = defender
                    .towns
                    .iter()
                    .position(|town| town.capital.is_some())
                    .or_else(|| (!defender.towns.is_empty()).then_some(0));
                let had_next = next.is_some();
                if let Some(next_idx) = next {
                    let next_town = defender.towns.remove(next_idx);
                    defender.claim = next_town.claim;
                    defender.farms = next_town.farms;
                    defender.villagers = next_town.villagers;
                    defender.capital = next_town.capital;
                    defender.barracks = next_town.barracks;
                    defender.storehouse_upgrade = next_town.storehouse_upgrade;
                    defender.mine = next_town.mine;
                    defender.sawmill = next_town.sawmill;
                    defender.quarry = next_town.quarry;
                    defender.tavern = next_town.tavern;
                    defender.walls = next_town.walls;
                    defender.gates = next_town.gates;
                } else {
                    defender.villagers = 0;
                }
                (Some(town), true, had_next)
            } else if let Some(town_idx) = defender
                .towns
                .iter()
                .position(|town| town.claim == target_claim)
            {
                (Some(defender.towns.remove(town_idx)), false, true)
            } else {
                (None, false, true)
            }
        };
        let (captured_town, primary_captured, has_remaining_town) = captured;
        let new_capital = self
            .kingdom_by_id(war.defender_id)
            .and_then(|kingdom| kingdom.capital);
        let capital_moved = primary_captured && has_remaining_town && new_capital.is_some();
        let defender_removed = primary_captured && !has_remaining_town;
        if let Some(town) = captured_town {
            if let Some(attacker) = self.kingdom_by_id_mut(war.attacker_id) {
                attacker.towns.push(town);
                attacker.last_war_win_day = Some(day);
                attacker.push_log(
                    day,
                    KingdomLogKind::ClaimCaptured,
                    format!("from {}", war.defender_name),
                );
            }
        }
        if !defender_removed {
            if let Some(defender) = self.kingdom_by_id_mut(war.defender_id) {
                defender.push_log(
                    day,
                    KingdomLogKind::ClaimCaptured,
                    format!("by {}", war.attacker_name),
                );
                if capital_moved
                    && let Some(capital) = new_capital
                {
                    defender.push_log(
                        day,
                        KingdomLogKind::CapitalMoved,
                        format!("{}, {}, {}", capital.x, capital.y, capital.z),
                    );
                }
            }
        }
        if defender_removed {
            self.kingdoms.retain(|kingdom| kingdom.id != war.defender_id);
            self.cleanup_trade_for_kingdom(war.defender_id);
        }
        let mut recipients = attacker_members;
        recipients.extend(defender_members.iter().copied());
        recipients.sort_unstable();
        recipients.dedup();
        self.push_notice(
            recipients,
            Content::localized_with_args(
                "command-kingdom-claim-captured",
                [
                    ("attacker", war.attacker_name.clone()),
                    ("defender", war.defender_name.clone()),
                ],
            ),
        );
        if capital_moved
            && let Some(capital) = new_capital
        {
            self.push_notice(
                defender_members.clone(),
                Content::localized_with_args(
                    "command-kingdom-capital-moved",
                    [
                        ("x", capital.x.to_string()),
                        ("y", capital.y.to_string()),
                        ("z", capital.z.to_string()),
                    ],
                ),
            );
        }
        if defender_removed {
            self.push_notice(
                defender_members,
                Content::localized_with_args(
                    "command-kingdom-claim-lost",
                    [("attacker", war.attacker_name.clone())],
                ),
            );
        }
        self.save_best_effort();
        (defender_removed, new_capital)
    }

    /// Register a spawned villager NPC so its death can lower the count.
    pub fn register_villager_entity(&mut self, uid: Uid, kingdom_id: Uuid) {
        if self.kingdom_by_id(kingdom_id).is_some() {
            self.villager_entities.insert(uid, TrackedVillager { kingdom_id });
        }
    }

    /// Role look for the next villager spawned for this kingdom.
    pub fn next_villager_role_for_spawn(&self, kingdom_id: Uuid) -> Option<VillagerRole> {
        let kingdom = self.kingdom_by_id(kingdom_id)?;
        let spawned = self
            .villager_entities
            .values()
            .filter(|tracked| tracked.kingdom_id == kingdom_id)
            .count();
        kingdom.role_for_new_villager(spawned, &self.config)
    }

    /// Appoint a member (or the owner) to a kingdom office.
    pub fn assign_office(
        &mut self,
        actor: Uuid,
        office: KingdomOffice,
        holder: Option<Uuid>,
    ) -> Result<String, ClaimError> {
        let kingdom_id = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if kingdom.role_of(actor) != Some(KingdomRole::Owner) {
                return Err(ClaimError::NotOwner);
            }
            kingdom.id
        };
        let old = self.kingdom_by_id(kingdom_id).cloned().ok_or(ClaimError::NoKingdom)?;
        let alias = self
            .kingdom_by_id_mut(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .assign_office(office, holder.unwrap_or(actor))
            .ok_or(ClaimError::TargetUnavailable)?;
        if let Err(error) = self.save() {
            warn!("Could not save office: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(alias)
    }

    pub fn unassign_office(&mut self, actor: Uuid, office: KingdomOffice) -> Result<(), ClaimError> {
        let kingdom_id = {
            let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
            if kingdom.role_of(actor) != Some(KingdomRole::Owner) {
                return Err(ClaimError::NotOwner);
            }
            kingdom.id
        };
        let old = self.kingdom_by_id(kingdom_id).cloned().ok_or(ClaimError::NoKingdom)?;
        if !self
            .kingdom_by_id_mut(kingdom_id)
            .ok_or(ClaimError::NoKingdom)?
            .remove_office(office)
        {
            return Err(ClaimError::TargetUnavailable);
        }
        if let Err(error) = self.save() {
            warn!("Could not save office: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(())
    }

    fn ruler_kingdom_id(&self, actor: Uuid) -> Result<Uuid, ClaimError> {
        let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
        if kingdom.owner != actor {
            return Err(ClaimError::NotOwner);
        }
        Ok(kingdom.id)
    }

    /// All kingdoms' district map data for the realm map screen.
    pub fn district_map_views(&self) -> Vec<DistrictMapView> {
        self.kingdoms
            .iter()
            .flat_map(|kingdom| kingdom.district_map_views())
            .collect()
    }

    /// Appoint a noble to a district. Only the ruler can appoint. Any old
    /// noble in that district returns their coins to the treasury.
    pub fn appoint_noble(
        &mut self,
        actor: Uuid,
        district_id: u32,
        noble_id: Uuid,
        alias: &str,
        rank: NobleRank,
    ) -> Result<Noble, ClaimError> {
        let kingdom_id = self.ruler_kingdom_id(actor)?;
        let old = self.kingdom_by_id(kingdom_id).cloned().ok_or(ClaimError::NoKingdom)?;
        let alias = alias.trim();
        let name = if alias.is_empty() {
            format!("Lord of District {district_id}")
        } else {
            alias.to_string()
        };
        if name.chars().count() > MAX_NOBLE_TITLE_LEN {
            return Err(ClaimError::InvalidName);
        }
        let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
        kingdom.ensure_districts();
        if !kingdom.districts.iter().any(|district| district.id == district_id) {
            return Err(ClaimError::UnknownDistrict);
        }
        if kingdom
            .nobles
            .iter()
            .any(|noble| noble.id == noble_id && noble.district_id != district_id)
        {
            return Err(ClaimError::TargetUnavailable);
        }
        let previous_owner = kingdom
            .districts
            .iter()
            .find(|district| district.id == district_id)
            .and_then(|district| district.owner);
        if let Some(previous) = previous_owner
            && previous != noble_id
        {
            if let Some(index) = kingdom.nobles.iter().position(|noble| noble.id == previous) {
                let removed = kingdom.nobles.remove(index);
                kingdom.treasury = kingdom.treasury.saturating_add(removed.coins);
            }
        }
        kingdom
            .nobles
            .retain(|noble| !(noble.id == noble_id && noble.district_id != district_id));
        let noble = if let Some(existing) = kingdom.nobles.iter_mut().find(|noble| noble.id == noble_id) {
            existing.name = name;
            existing.rank = rank;
            existing.district_id = district_id;
            existing.clone()
        } else {
            let noble = Noble::new(noble_id, name, rank, district_id);
            kingdom.nobles.push(noble.clone());
            noble
        };
        if let Some(district) = kingdom.districts.iter_mut().find(|district| district.id == district_id) {
            district.owner = Some(noble.id);
            district.rebelling = false;
        }
        if let Err(error) = self.save() {
            warn!("Could not save noble appointment: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(noble)
    }

    /// Promote a noble one rank. Only the ruler can promote.
    pub fn promote_noble(&mut self, actor: Uuid, noble_id: Uuid) -> Result<NobleRank, ClaimError> {
        let kingdom_id = self.ruler_kingdom_id(actor)?;
        let old = self.kingdom_by_id(kingdom_id).cloned().ok_or(ClaimError::NoKingdom)?;
        let new_rank = {
            let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
            let noble = kingdom
                .nobles
                .iter_mut()
                .find(|noble| noble.id == noble_id)
                .ok_or(ClaimError::NobleUnavailable)?;
            let new_rank = noble.rank.promote().ok_or(ClaimError::InvalidNobleRank)?;
            noble.rank = new_rank;
            new_rank
        };
        if let Err(error) = self.save() {
            warn!("Could not save noble promotion: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(new_rank)
    }

    /// Demote a noble one rank. Only the ruler can demote.
    pub fn demote_noble(&mut self, actor: Uuid, noble_id: Uuid) -> Result<NobleRank, ClaimError> {
        let kingdom_id = self.ruler_kingdom_id(actor)?;
        let old = self.kingdom_by_id(kingdom_id).cloned().ok_or(ClaimError::NoKingdom)?;
        let new_rank = {
            let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
            let noble = kingdom
                .nobles
                .iter_mut()
                .find(|noble| noble.id == noble_id)
                .ok_or(ClaimError::NobleUnavailable)?;
            let new_rank = noble.rank.demote().ok_or(ClaimError::InvalidNobleRank)?;
            noble.rank = new_rank;
            new_rank
        };
        if let Err(error) = self.save() {
            warn!("Could not save noble demotion: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(new_rank)
    }

    /// Strip a noble of district and title. Their coins return to the treasury.
    pub fn strip_noble(&mut self, actor: Uuid, noble_id: Uuid) -> Result<Noble, ClaimError> {
        let kingdom_id = self.ruler_kingdom_id(actor)?;
        let old = self.kingdom_by_id(kingdom_id).cloned().ok_or(ClaimError::NoKingdom)?;
        let removed = {
            let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
            let index = kingdom
                .nobles
                .iter()
                .position(|noble| noble.id == noble_id)
                .ok_or(ClaimError::NobleUnavailable)?;
            let removed = kingdom.nobles.remove(index);
            for district in &mut kingdom.districts {
                if district.owner == Some(noble_id) {
                    district.owner = None;
                }
            }
            kingdom.treasury = kingdom.treasury.saturating_add(removed.coins);
            removed
        };
        if let Err(error) = self.save() {
            warn!("Could not save noble removal: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(removed)
    }

    /// Grant a custom title to a noble. Only the ruler can grant titles.
    pub fn grant_noble_title(
        &mut self,
        actor: Uuid,
        noble_id: Uuid,
        title: &str,
    ) -> Result<String, ClaimError> {
        let kingdom_id = self.ruler_kingdom_id(actor)?;
        let title = title.trim();
        if title.is_empty() || title.chars().count() > MAX_NOBLE_TITLE_LEN {
            return Err(ClaimError::InvalidTitle);
        }
        let old = self.kingdom_by_id(kingdom_id).cloned().ok_or(ClaimError::NoKingdom)?;
        {
            let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
            let noble = kingdom
                .nobles
                .iter_mut()
                .find(|noble| noble.id == noble_id)
                .ok_or(ClaimError::NobleUnavailable)?;
            noble.title = title.to_string();
        }
        if let Err(error) = self.save() {
            warn!("Could not save noble title: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(title.to_string())
    }

    /// Set a district tax rate percent. The ruler or the district's own noble
    /// can set it.
    pub fn set_district_tax(&mut self, actor: Uuid, district_id: u32, rate: u32) -> Result<u32, ClaimError> {
        if rate > MAX_DISTRICT_TAX_RATE {
            return Err(ClaimError::InvalidTaxRate);
        }
        let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
        let kingdom_id = kingdom.id;
        let is_ruler = kingdom.owner == actor;
        let is_noble = kingdom
            .districts
            .iter()
            .any(|district| district.id == district_id && district.owner == Some(actor));
        if !is_ruler && !is_noble {
            return Err(ClaimError::NotOwner);
        }
        let old = kingdom.clone();
        let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
        let district = kingdom
            .districts
            .iter_mut()
            .find(|district| district.id == district_id)
            .ok_or(ClaimError::UnknownDistrict)?;
        district.tax_rate = rate;
        if let Err(error) = self.save() {
            warn!("Could not save district tax: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(rate)
    }

    /// Set a district work priority. The ruler or the district's own noble can
    /// set it.
    pub fn set_district_priority(
        &mut self,
        actor: Uuid,
        district_id: u32,
        priority: WorkPriority,
    ) -> Result<WorkPriority, ClaimError> {
        let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
        let kingdom_id = kingdom.id;
        let is_ruler = kingdom.owner == actor;
        let is_noble = kingdom
            .districts
            .iter()
            .any(|district| district.id == district_id && district.owner == Some(actor));
        if !is_ruler && !is_noble {
            return Err(ClaimError::NotOwner);
        }
        let old = kingdom.clone();
        let kingdom = self.kingdom_by_id_mut(kingdom_id).ok_or(ClaimError::NoKingdom)?;
        let district = kingdom
            .districts
            .iter_mut()
            .find(|district| district.id == district_id)
            .ok_or(ClaimError::UnknownDistrict)?;
        district.work_priority = priority;
        if let Err(error) = self.save() {
            warn!("Could not save district priority: {error}");
            if let Some(kingdom) = self.kingdom_by_id_mut(kingdom_id) {
                *kingdom = old;
            }
            return Err(ClaimError::StorageUnavailable);
        }
        Ok(priority)
    }

    /// Low-loyalty districts defect to the nearest other kingdom. With no
    /// other kingdom they rebel in place. Noble coins move with the noble, so
    /// total coins stay conserved.
    fn settle_district_rebellions(&mut self) -> bool {
        let mut moves: Vec<(usize, u32, Option<usize>)> = Vec::new();
        for (from_idx, kingdom) in self.kingdoms.iter().enumerate() {
            let rebelling: Vec<(u32, Vec3<i32>)> = kingdom
                .districts
                .iter()
                .filter(|district| district.should_rebel())
                .map(|district| (district.id, district.center))
                .collect();
            for (district_id, center) in rebelling {
                let target = self
                    .kingdoms
                    .iter()
                    .enumerate()
                    .filter(|(idx, _)| *idx != from_idx)
                    .min_by_key(|(_, other)| {
                        let dx = i64::from(other.claim.center.x) - i64::from(center.x);
                        let dy = i64::from(other.claim.center.y) - i64::from(center.y);
                        dx * dx + dy * dy
                    })
                    .map(|(idx, _)| idx);
                moves.push((from_idx, district_id, target));
            }
        }
        let changed = !moves.is_empty();
        for (from_idx, district_id, target) in moves {
            let Some(district_index) = self.kingdoms[from_idx]
                .districts
                .iter()
                .position(|district| district.id == district_id)
            else {
                continue;
            };
            let mut district = self.kingdoms[from_idx].districts.remove(district_index);
            let noble = district.owner.and_then(|owner| {
                let index = self.kingdoms[from_idx]
                    .nobles
                    .iter()
                    .position(|noble| noble.id == owner)?;
                Some(self.kingdoms[from_idx].nobles.remove(index))
            });
            if let Some(target_idx) = target
                && target_idx != from_idx
                && target_idx < self.kingdoms.len()
            {
                let new_id = self.kingdoms[target_idx]
                    .districts
                    .iter()
                    .map(|district| district.id)
                    .max()
                    .unwrap_or(1)
                    .saturating_add(1);
                district.id = new_id;
                district.rebelling = false;
                district.loyalty = district.loyalty.max(35);
                district.owner = noble.as_ref().map(|noble| noble.id);
                if let Some(mut noble) = noble {
                    noble.district_id = new_id;
                    self.kingdoms[target_idx].nobles.push(noble);
                }
                self.kingdoms[target_idx].districts.push(district);
            } else {
                district.rebelling = true;
                district.owner = None;
                district.tax_rate = 0;
                if let Some(noble) = noble {
                    self.kingdoms[from_idx].treasury = self.kingdoms[from_idx]
                        .treasury
                        .saturating_add(noble.coins);
                }
                if !self.kingdoms[from_idx]
                    .districts
                    .iter()
                    .any(|existing| existing.id == district.id)
                {
                    self.kingdoms[from_idx].districts.push(district);
                }
            }
        }
        changed
    }

    /// Select a town need and return its exact build target.
    pub fn focus_need(
        &self,
        actor: Uuid,
        need: TownNeedKind,
    ) -> Result<TownNeedTargetView, ClaimError> {
        let kingdom = self.kingdom_of(actor).ok_or(ClaimError::NoKingdom)?;
        kingdom
            .town_need_targets(&self.config)
            .into_iter()
            .find(|target| target.need == need)
            .ok_or(ClaimError::TargetUnavailable)
    }

    pub fn take_world_block_changes(&mut self) -> Vec<(Vec3<i32>, common::terrain::Block)> {
        self.kingdoms
            .iter_mut()
            .flat_map(|kingdom| kingdom.take_world_block_changes())
            .collect()
    }

    pub fn last_role_raid_report(&self, kingdom_id: Uuid) -> Option<RoleRaidReport> {
        self.last_raid_roles.get(&kingdom_id).copied()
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
        let jobs = kingdom.job_assignment(&self.config);
        let center = kingdom.claim.center;
        let after_farm = jobs.farm;
        let after_mine = after_farm.saturating_add(jobs.mine);
        let after_sawmill = after_mine.saturating_add(jobs.sawmill);
        let after_quarry = after_sawmill.saturating_add(jobs.quarry);
        let after_tavern = after_quarry.saturating_add(jobs.tavern);
        let after_build = after_tavern.saturating_add(jobs.build);
        let after_shop = after_build.saturating_add(jobs.shop);
        let after_scholar = after_shop.saturating_add(jobs.scholar);
        let after_healer = after_scholar.saturating_add(jobs.healer);
        let after_mage = after_healer.saturating_add(jobs.mage);
        let after_officer = after_mage.saturating_add(jobs.officer);
        let after_water = after_officer.saturating_add(jobs.water);
        let school_pos = kingdom
            .completed_building(TownBuildingKind::School)
            .map(|building| building.pos)
            .or_else(|| kingdom
                .completed_building(TownBuildingKind::Library)
                .map(|building| building.pos))
            .unwrap_or(kingdom.capital.unwrap_or(center));
        let (job, target) = if index < after_farm {
            let farm = kingdom
                .farms
                .get(index as usize)
                .copied()
                .unwrap_or(center);
            (VillagerJob::Farm, farm)
        } else if index < after_mine {
            (VillagerJob::Mine, kingdom.mine.unwrap_or(center))
        } else if index < after_sawmill {
            (VillagerJob::Sawmill, kingdom.sawmill.unwrap_or(center))
        } else if index < after_quarry {
            (VillagerJob::Quarry, kingdom.quarry.unwrap_or(center))
        } else if index < after_tavern {
            (VillagerJob::Tavern, kingdom.tavern.unwrap_or(center))
        } else if index < after_build {
            let jobs_len = kingdom.build_jobs.len().max(1);
            let per_job = u32::from(self.config.build_max_workers_per_job.max(1));
            let job_index = (((index - after_tavern) / per_job) as usize) % jobs_len;
            let pos = kingdom
                .build_jobs
                .get(job_index)
                .map(|job| job.pos)
                .unwrap_or(center);
            (VillagerJob::Build, pos)
        } else if index < after_shop {
            let shop_pos = kingdom
                .town_buildings
                .iter()
                .filter(|building| building.kind.is_shop())
                .nth(((index - after_build) as usize).min(usize::MAX - 1))
                .map(|building| building.pos)
                .unwrap_or(center);
            (VillagerJob::Shop, shop_pos)
        } else if index < after_scholar {
            (VillagerJob::Scholar, school_pos)
        } else if index < after_healer {
            let clinic = kingdom
                .completed_building(TownBuildingKind::HealersClinic)
                .map(|building| building.pos)
                .unwrap_or(school_pos);
            (VillagerJob::Healer, clinic)
        } else if index < after_mage {
            (VillagerJob::Mage, school_pos)
        } else if index < after_officer {
            let guard_post = kingdom
                .barracks
                .or_else(|| kingdom.completed_building(TownBuildingKind::School).map(|b| b.pos))
                .unwrap_or(kingdom.capital.unwrap_or(center));
            (VillagerJob::Officer, guard_post)
        } else if index < after_water {
            // The claim's well stands at the Town Hall (or claim center).
            let well = kingdom.capital.unwrap_or(center);
            (VillagerJob::Water, well)
        } else {
            let storehouse = kingdom
                .storehouse_upgrade
                .or(kingdom.capital)
                .unwrap_or(center);
            (VillagerJob::Haul, storehouse)
        };
        let target = Vec3::new(target.x, target.y, target.z);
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
        let index = self.kingdoms.iter().position(|kingdom| kingdom.contains_claim(pos))?;
        let kingdom = &mut self.kingdoms[index];
        let defenders = kingdom.units.len().min(u32::MAX as usize) as u32;
        let role_raid = kingdom.role_raid_actions(&config);
        let role_kingdom_id = kingdom.id;
        let defense_power = kingdom
            .units
            .iter()
            .filter_map(|kind| config.unit_config(*kind))
            .fold(0u32, |total, unit| total.saturating_add(unit.defense))
            .saturating_add(role_raid.guards_raised)
            .saturating_add(role_raid.mage_damage);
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
        self.last_raid_roles.insert(role_kingdom_id, role_raid);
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
        let mut successions = Vec::new();
        let trade_ids: HashSet<Uuid> = self
            .trade_pacts
            .iter()
            .flat_map(|pact| [pact.kingdom_a, pact.kingdom_b])
            .collect();
        for kingdom in &mut self.kingdoms {
            kingdom.trade_active = trade_ids.contains(&kingdom.id);
            kingdom.ensure_contract_board(&config);
            kingdom.ensure_districts();
            if let Some(report) = kingdom.apply_daily_yield(day, &config) {
                reports.push((kingdom.id, report));
            }
            // Jail terms count down each day. An expired term releases the offender.
            for jail in &mut kingdom.jails {
                jail.days_remaining = jail.days_remaining.saturating_sub(1);
            }
            kingdom.jails.retain(|jail| jail.days_remaining > 0);
            if kingdom.heir.is_some()
                && day.saturating_sub(kingdom.ruler_seen_day) >= config.heir_absent_days
                && let Some(succession) = kingdom.succeed_heir(day)
            {
                kingdom.push_log(
                    day,
                    KingdomLogKind::Succession,
                    succession.old_ruler_alias.clone(),
                );
                successions.push((kingdom.id, succession));
            }
        }
        for (kingdom_id, succession) in successions {
            let recipients = self.member_uuids(kingdom_id);
            self.push_notice(
                recipients,
                Content::localized_with_args(
                    "command-kingdom-heir-succeeded",
                    [
                        ("old", succession.old_ruler_alias),
                        ("new", succession.new_ruler_alias),
                    ],
                ),
            );
        }
        self.settle_district_rebellions();
        self.spawn_due_caravans(day);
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
        self.expire_wars(day);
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
        ClaimError::AlreadyAtWar => "command-kingdom-error-already_at_war",
        ClaimError::NotAtWar => "command-kingdom-error-not_at_war",
        ClaimError::WarTargetUnavailable => "command-kingdom-error-war_target",
        ClaimError::NoUnits => "command-kingdom-error-no_units",
        ClaimError::TradeUnavailable => "command-kingdom-error-trade_unavailable",
        ClaimError::TradeOfferUnavailable => "command-kingdom-error-trade_offer_unavailable",
        ClaimError::TradeAlreadyExists => "command-kingdom-error-trade_exists",
        ClaimError::TradeOfferExists => "command-kingdom-error-trade_offer_exists",
        ClaimError::InvalidTaxRate => "command-kingdom-error-tax_rate",
        ClaimError::HeirUnavailable => "command-kingdom-error-heir_unavailable",
        ClaimError::NoHeir => "command-kingdom-error-no_heir",
        ClaimError::InvalidContract => "command-kingdom-error-contract_unavailable",
        ClaimError::MissingGoods => "command-kingdom-error-missing_goods",
        ClaimError::CaravanUnavailable => "command-kingdom-error-caravan_unavailable",
        ClaimError::InsufficientResources => "command-kingdom-error-insufficient_resources",
        ClaimError::InvalidBuilding => "command-kingdom-error-invalid_building",
        ClaimError::BuildingRequired => "command-kingdom-error-building_required",
        ClaimError::BuildingMaxLevel => "command-kingdom-error-building_max_level",
        ClaimError::KingdomFull => "command-kingdom-error-kingdom_full",
        ClaimError::BuildJobRequired => "command-kingdom-error-build_job_required",
        ClaimError::NotRareGear => "command-kingdom-error-not_rare_gear",
        ClaimError::MissingMaterial => "command-kingdom-error-missing_material",
        ClaimError::FestivalUnavailable => "command-kingdom-error-festival_unavailable",
        ClaimError::EnchantUnavailable => "command-kingdom-error-enchant_unavailable",
        ClaimError::InvalidUpgrade => "command-kingdom-error-invalid_upgrade",
        ClaimError::UnknownDistrict => "command-kingdom-error-target_unavailable",
        ClaimError::NobleUnavailable => "command-kingdom-error-target_unavailable",
        ClaimError::InvalidNobleRank => "command-kingdom-error-not_officer",
        ClaimError::InvalidTitle => "command-kingdom-error-invalid_name",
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

/// Send queued war notices to online players in the listed recipient sets.
pub fn send_war_notices(
    kingdoms: &mut KingdomManager,
    players: &ReadStorage<'_, Player>,
    clients: &ReadStorage<'_, Client>,
) {
    let notices = kingdoms.take_war_notices();
    for notice in notices {
        for (player, client) in (players, clients).join() {
            if notice.recipients.contains(&player.uuid()) {
                client.send_fallible(ServerGeneral::server_msg(
                    ChatType::CommandInfo,
                    notice.content.clone(),
                ));
            }
        }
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
        // Keep this test on farm yield only; district rent has its own test.
        manager
            .kingdom_by_id_mut(manager.kingdom_of(owner).unwrap().id)
            .unwrap()
            .districts[0]
            .tax_rate = 0;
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
        assert_eq!(view.max_units, 8);
        // Five more militia fill the squad to the new cap of eight.
        for _ in 0..5 {
            manager.recruit_unit(owner, UnitKind::Militia, 14).unwrap();
        }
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
        // Low treasury with no farm income: one militia is paid and the other
        // seven units desert when upkeep cannot be covered.
        {
            let kingdom = manager.kingdom_by_id_mut(view.id).unwrap();
            kingdom.treasury = 3;
            kingdom.farms.clear();
        }
        let (_, reports) = manager.process_day(15);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].1.upkeep_paid, 2);
        assert_eq!(reports[0].1.units_deserted, 7);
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
    fn war_declare_peace_cost_logs_messages_and_one_war_limit() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let c = Uuid::new_v4();
        let member = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let kb = manager
            .found_kingdom(b, "Bob".to_string(), Vec3::new(65, 0, 64), 24, 10)
            .unwrap();
        let kc = manager
            .found_kingdom(c, "Carol".to_string(), Vec3::new(200, 0, 64), 24, 10)
            .unwrap();
        let ka_id = manager.kingdom_of(a).unwrap().id;
        // Alice sees Bob's nearby claim; Carol is too far away.
        let view = manager.view_for(a).unwrap();
        assert!(view.war.is_none());
        assert_eq!(view.war_targets.len(), 1);
        assert_eq!(view.war_targets[0].kingdom_id, kb.id);
        assert_eq!(view.war_targets[0].gap, 17);
        assert_eq!(view.war_declare_cost, 50);
        // No coins (and out-of-range target checks).
        assert_eq!(
            manager.declare_war(a, kb.id, 10),
            Err(ClaimError::InsufficientTreasury)
        );
        manager.kingdom_by_id_mut(ka_id).unwrap().treasury = 200;
        assert_eq!(
            manager.declare_war(a, kc.id, 10),
            Err(ClaimError::WarTargetUnavailable)
        );
        let war = manager.declare_war(a, kb.id, 10).unwrap();
        assert_eq!(war.attacker_id, ka_id);
        assert_eq!(war.defender_id, kb.id);
        assert_eq!(war.capture_score, 10);
        assert_eq!(war.started_day, 10);
        assert_eq!(war.deadline_day, 13);
        assert_eq!(manager.kingdom_of(a).unwrap().treasury, 150);
        assert!(manager
            .kingdom_of(a)
            .unwrap()
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::WarDeclared
                && entry.detail == "Bob's Kingdom"));
        assert!(manager
            .kingdom_of(b)
            .unwrap()
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::WarDeclared
                && entry.detail == "Alice's Kingdom"));
        let notices = manager.take_war_notices();
        assert!(notices.iter().any(|notice| notice.recipients.contains(&a)
            && notice.recipients.contains(&b)));
        let view = manager.view_for(a).unwrap();
        let war_view = view.war.unwrap();
        assert!(war_view.is_attacker);
        assert_eq!(war_view.enemy_id, kb.id);
        assert_eq!(war_view.siege_score, 0);
        assert_eq!(war_view.capture_score, 10);
        let bview = manager.view_for(b).unwrap();
        let bwar = bview.war.unwrap();
        assert!(!bwar.is_attacker);
        assert_eq!(bwar.enemy_id, ka_id);
        assert_eq!(bwar.target_claim, manager.kingdom_of(a).unwrap().claim);
        // A kingdom cannot be at war with more than one kingdom at a time.
        assert_eq!(manager.declare_war(a, kc.id, 10), Err(ClaimError::AlreadyAtWar));
        assert_eq!(manager.declare_war(b, kc.id, 10), Err(ClaimError::AlreadyAtWar));
        assert_eq!(manager.declare_war(c, kb.id, 10), Err(ClaimError::AlreadyAtWar));
        // Peace can be made from the other side's panel.
        let peace = manager.make_peace(b, 11).unwrap();
        assert_eq!(peace.id, war.id);
        assert!(manager.wars().is_empty());
        assert!(manager.view_for(a).unwrap().war.is_none());
        assert!(manager
            .kingdom_of(a)
            .unwrap()
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::PeaceMade
                && entry.detail == "Bob's Kingdom"));
        assert!(manager
            .kingdom_of(b)
            .unwrap()
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::PeaceMade
                && entry.detail == "Alice's Kingdom"));
        let notices = manager.take_war_notices();
        assert!(notices.iter().any(|notice| notice.recipients.contains(&a)
            && notice.recipients.contains(&b)));
        assert_eq!(manager.make_peace(b, 11), Err(ClaimError::NotAtWar));
        // Members cannot declare war; only the owner or an officer.
        manager
            .kingdom_by_id_mut(ka_id)
            .unwrap()
            .add_member(member, "Member".to_string());
        assert_eq!(
            manager.declare_war(member, kb.id, 12),
            Err(ClaimError::NotOwner)
        );
        // After peace Alice can declare war again (same panel action).
        let second = manager.declare_war(a, kb.id, 12).unwrap();
        assert_eq!(second.attacker_id, ka_id);
        assert_eq!(manager.kingdom_of(a).unwrap().treasury, 100);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn war_rally_gathers_up_to_eight_units_and_marches() {
        use common::uid::Uid;
        use std::num::NonZeroU64;
        let uid = |n: u64| Uid(NonZeroU64::new(n).unwrap());
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let kb = manager
            .found_kingdom(b, "Bob".to_string(), Vec3::new(65, 0, 64), 24, 10)
            .unwrap();
        let ka_id = manager.kingdom_of(a).unwrap().id;
        manager.kingdom_by_id_mut(ka_id).unwrap().treasury = 100;
        manager.declare_war(a, kb.id, 10).unwrap();
        // No units means no rally.
        assert_eq!(
            manager.rally_army(a, kb.id, 10),
            Err(ClaimError::NoUnits)
        );
        // Ten roster units and nine tracked units: only eight answer.
        manager.kingdom_by_id_mut(ka_id).unwrap().units = vec![UnitKind::Militia; 10];
        for n in 1..=9 {
            manager.register_unit_entity(uid(n), ka_id, UnitKind::Militia, a);
        }
        let report = manager.rally_army(a, kb.id, 10).unwrap();
        assert_eq!(report.unit_count, 8);
        assert_eq!(report.max_units, 8);
        assert_eq!(report.order.phase, ArmyPhase::Rally);
        assert_eq!(report.order.kingdom_id, ka_id);
        assert_eq!(report.order.target_kingdom_id, kb.id);
        assert_eq!(report.order.rally_pos, Vec3::new(0, 0, 64));
        assert_eq!(report.order.target_pos, kb.claim.center);
        assert_eq!(manager.army_unit_uids(ka_id).len(), 8);
        let view = manager.view_for(a).unwrap();
        assert_eq!(view.army_phase, Some(ArmyPhase::Rally));
        assert_eq!(view.army_target, Some(report.order.rally_pos));
        assert!(manager
            .take_war_notices()
            .iter()
            .any(|notice| notice.recipients.contains(&a)));
        // Units far from the town hall keep the army in the rally phase.
        let mut positions = HashMap::new();
        let rally = report.order.rally_pos.map(|e| e as f32) + Vec3::new(0.5, 0.5, 0.5);
        for n in 1..=9 {
            positions.insert(uid(n), rally + Vec3::new(50.0, 0.0, 0.0));
        }
        manager.advance_army_orders(&positions);
        assert_eq!(manager.army_order(ka_id).unwrap().phase, ArmyPhase::Rally);
        // Once the eight assigned units reach the rally point, they march.
        for n in 1..=8 {
            positions.insert(uid(n), rally);
        }
        manager.advance_army_orders(&positions);
        let order = manager.army_order(ka_id).unwrap();
        assert_eq!(order.phase, ArmyPhase::March);
        assert_eq!(order.target_pos, kb.claim.center);
        let view = manager.view_for(a).unwrap();
        assert_eq!(view.army_phase, Some(ArmyPhase::March));
        assert_eq!(view.army_target, Some(kb.claim.center));
        // Peace cancels the march order.
        manager.make_peace(a, 11).unwrap();
        assert!(manager.army_order(ka_id).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn war_siege_block_scores_slower_mining_and_defenders_fight() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let kb = manager
            .found_kingdom(b, "Bob".to_string(), Vec3::new(65, 0, 64), 24, 10)
            .unwrap();
        let ka_id = manager.kingdom_of(a).unwrap().id;
        manager.kingdom_by_id_mut(ka_id).unwrap().treasury = 100;
        manager.kingdom_by_id_mut(kb.id).unwrap().units =
            vec![UnitKind::Militia, UnitKind::Archer];
        manager.declare_war(a, kb.id, 10).unwrap();
        let pos = Vec3::new(70, 0, 64);
        // Only the war attacker may siege the enemy claim; defenders cannot.
        assert!(manager.is_sieging_claim(a, pos));
        assert_eq!(manager.siege_mining_extra_hits(a, pos), 2);
        assert!(!manager.is_sieging_claim(b, pos));
        assert_eq!(manager.siege_mining_extra_hits(b, pos), 0);
        // The normal edit check still denies the claim; the interaction
        // handler allows this rejection only for a war attacker.
        let areas = AreasContainer::default();
        assert_eq!(
            check_edit_permission(
                PlayerEditPolicy::Disabled,
                None,
                &areas,
                &manager,
                Some(a),
                pos,
            ),
            Err(TerrainEditRejectReason::ClaimDenied)
        );
        let config = manager.config.clone();
        let expected_power = config.unit_config(UnitKind::Militia).unwrap().defense
            + config.unit_config(UnitKind::Archer).unwrap().defense;
        let first = manager.record_siege_block(a, "Alice", pos, 10).unwrap();
        assert_eq!(first.kingdom_id, ka_id);
        assert_eq!(first.defender_id, kb.id);
        assert_eq!(first.siege_score, 1);
        assert_eq!(first.capture_score, 10);
        assert!(!first.captured);
        assert_eq!(first.defenders, 2);
        assert_eq!(first.defense_power, expected_power);
        // Breaking a war block alerts the defence units to fight the attacker.
        assert_eq!(manager.pending_defense_count(), 1);
        let pending = manager.take_pending_defenses();
        assert_eq!(pending[0].kingdom_id, kb.id);
        assert_eq!(pending[0].attacker, a);
        assert!(manager
            .kingdom_of(b)
            .unwrap()
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::ClaimAttacked
                && entry.detail == "Alice"));
        // Every breakable block taken adds to the siege score.
        for score in 2..10 {
            let outcome = manager.record_siege_block(a, "Alice", pos, 10).unwrap();
            assert_eq!(outcome.siege_score, score);
            assert!(!outcome.captured);
        }
        assert_eq!(manager.wars()[0].siege_score, 9);
        assert_eq!(manager.wars().len(), 1);
        // Non-war edits do not score.
        assert!(manager.record_siege_block(b, "Bob", pos, 10).is_none());
        let last = manager.record_siege_block(a, "Alice", pos, 10).unwrap();
        assert_eq!(last.siege_score, 10);
        assert!(last.captured);
        assert!(manager.wars().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn war_capture_flips_claim_keeps_buildings_and_moves_capital() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let kb = manager
            .found_kingdom(b, "Bob".to_string(), Vec3::new(65, 0, 64), 24, 10)
            .unwrap();
        let ka_id = manager.kingdom_of(a).unwrap().id;
        manager.kingdom_by_id_mut(ka_id).unwrap().treasury = 100;
        {
            let defender = manager.kingdom_by_id_mut(kb.id).unwrap();
            defender.capital = Some(Vec3::new(66, 0, 64));
            defender.barracks = Some(Vec3::new(67, 0, 64));
            defender.storehouse_upgrade = Some(Vec3::new(68, 0, 64));
            defender.farms = vec![Vec3::new(69, 0, 64)];
            defender.villagers = 4;
            defender.level = 2;
            defender.towns = vec![KingdomTown {
                claim: LandClaim::new(Vec3::new(200, 0, 64), 24),
                farms: vec![Vec3::new(201, 0, 64)],
                villagers: 2,
                capital: Some(Vec3::new(202, 0, 64)),
                barracks: None,
                storehouse_upgrade: None,
                mine: None,
                sawmill: None,
                quarry: None,
                tavern: None,
                walls: Vec::new(),
                gates: Vec::new(),
            }];
        }
        let war = manager.declare_war(a, kb.id, 10).unwrap();
        assert_eq!(war.target_claim, LandClaim::new(Vec3::new(65, 0, 64), 24));
        let pos = Vec3::new(70, 0, 64);
        for _ in 0..9 {
            assert!(!manager.record_siege_block(a, "Alice", pos, 10).unwrap().captured);
        }
        let outcome = manager.record_siege_block(a, "Alice", pos, 10).unwrap();
        assert!(outcome.captured);
        assert!(!outcome.defender_removed);
        assert_eq!(outcome.new_capital, Some(Vec3::new(202, 0, 64)));
        // Claim and its buildings, farms, and villagers now belong to Alice.
        let attacker = manager.kingdom_of(a).unwrap();
        assert_eq!(attacker.towns.len(), 1);
        let town = &attacker.towns[0];
        assert_eq!(town.claim, LandClaim::new(Vec3::new(65, 0, 64), 24));
        assert_eq!(town.capital, Some(Vec3::new(66, 0, 64)));
        assert_eq!(town.barracks, Some(Vec3::new(67, 0, 64)));
        assert_eq!(town.storehouse_upgrade, Some(Vec3::new(68, 0, 64)));
        assert_eq!(town.farms, vec![Vec3::new(69, 0, 64)]);
        assert_eq!(town.villagers, 4);
        assert!(attacker
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::ClaimCaptured
                && entry.detail == "from Bob's Kingdom"));
        assert_eq!(
            manager.claim_at(pos).map(|kingdom| kingdom.id),
            Some(ka_id)
        );
        // The lost capital moves to Bob's next town, with its town hall.
        let defender = manager.kingdom_of(b).unwrap();
        assert_eq!(defender.claim, LandClaim::new(Vec3::new(200, 0, 64), 24));
        assert_eq!(defender.capital, Some(Vec3::new(202, 0, 64)));
        assert_eq!(defender.farms, vec![Vec3::new(201, 0, 64)]);
        assert_eq!(defender.villagers, 2);
        assert!(defender.towns.is_empty());
        assert!(defender
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::ClaimCaptured
                && entry.detail == "by Alice's Kingdom"));
        assert!(defender
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::CapitalMoved
                && entry.detail == "202, 0, 64"));
        assert!(manager.wars().is_empty());
        // Notices go to both kingdoms, including the old owner, and include
        // the capital-move notice for the defender.
        let notices = manager.take_war_notices();
        assert!(notices.iter().any(|notice| notice.recipients.contains(&a)
            && notice.recipients.contains(&b)));
        assert!(notices.iter().any(|notice| notice.recipients.contains(&b)
            && !notice.recipients.contains(&a)));
        // Breaking a building in the captured town finds it through the town.
        assert_eq!(manager.remove_building_at(Vec3::new(66, 0, 64)), Some(ka_id));
        assert_eq!(manager.kingdom_of(a).unwrap().towns[0].capital, None);

        // Defender with no next town falls and the old owner is told.
        let dir2 = temp_data_dir();
        let mut manager = manager_at(&dir2);
        let d = Uuid::new_v4();
        let e = Uuid::new_v4();
        manager
            .found_kingdom(d, "Dana".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let ke = manager
            .found_kingdom(e, "Eli".to_string(), Vec3::new(65, 0, 64), 24, 10)
            .unwrap();
        let kd_id = manager.kingdom_of(d).unwrap().id;
        manager.kingdom_by_id_mut(kd_id).unwrap().treasury = 100;
        manager.declare_war(d, ke.id, 10).unwrap();
        for _ in 0..9 {
            manager.record_siege_block(d, "Dana", Vec3::new(70, 0, 64), 10);
        }
        let outcome = manager.record_siege_block(d, "Dana", Vec3::new(70, 0, 64), 10).unwrap();
        assert!(outcome.captured);
        assert!(outcome.defender_removed);
        assert_eq!(outcome.new_capital, None);
        assert!(manager.kingdom_of(e).is_none());
        assert_eq!(
            manager.claim_at(Vec3::new(70, 0, 64)).map(|kingdom| kingdom.id),
            Some(kd_id)
        );
        assert!(manager
            .take_war_notices()
            .iter()
            .any(|notice| notice.recipients.contains(&e)));
        let _ = fs::remove_dir_all(&dir2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn war_capture_flips_actual_attacked_claim_not_stale_target() {
        // A resized primary claim still flips the land the attacker sieged.
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let kb = manager
            .found_kingdom(b, "Bob".to_string(), Vec3::new(65, 0, 64), 24, 10)
            .unwrap();
        let ka_id = manager.kingdom_of(a).unwrap().id;
        manager.kingdom_by_id_mut(ka_id).unwrap().treasury = 100;
        manager.declare_war(a, kb.id, 10).unwrap();
        assert_eq!(manager.resize_claim(b, 25), Ok(25));
        for _ in 0..9 {
            manager
                .record_siege_block(a, "Alice", Vec3::new(70, 0, 64), 10)
                .unwrap();
        }
        let outcome = manager
            .record_siege_block(a, "Alice", Vec3::new(70, 0, 64), 10)
            .unwrap();
        assert!(outcome.captured);
        assert!(outcome.defender_removed);
        let attacker = manager.kingdom_of(a).unwrap();
        assert_eq!(attacker.towns.len(), 1);
        assert_eq!(
            attacker.towns[0].claim,
            LandClaim::new(Vec3::new(65, 0, 64), 25)
        );

        // Sieging a captured town flips that town, not the defender's home.
        let dir2 = temp_data_dir();
        let mut manager = manager_at(&dir2);
        let d = Uuid::new_v4();
        let e = Uuid::new_v4();
        manager
            .found_kingdom(d, "Dana".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let ke = manager
            .found_kingdom(e, "Eli".to_string(), Vec3::new(65, 0, 64), 24, 10)
            .unwrap();
        let kd_id = manager.kingdom_of(d).unwrap().id;
        manager.kingdom_by_id_mut(kd_id).unwrap().treasury = 100;
        {
            let defender = manager.kingdom_by_id_mut(ke.id).unwrap();
            defender.capital = Some(Vec3::new(66, 0, 64));
            defender.towns = vec![KingdomTown {
                claim: LandClaim::new(Vec3::new(200, 0, 64), 24),
                farms: vec![Vec3::new(201, 0, 64)],
                villagers: 2,
                capital: Some(Vec3::new(202, 0, 64)),
                barracks: None,
                storehouse_upgrade: None,
                mine: None,
                sawmill: None,
                quarry: None,
                tavern: None,
                walls: Vec::new(),
                gates: Vec::new(),
            }];
        }
        manager.declare_war(d, ke.id, 10).unwrap();
        for _ in 0..9 {
            manager
                .record_siege_block(d, "Dana", Vec3::new(200, 0, 64), 10)
                .unwrap();
        }
        let outcome = manager
            .record_siege_block(d, "Dana", Vec3::new(200, 0, 64), 10)
            .unwrap();
        assert!(outcome.captured);
        assert!(!outcome.defender_removed);
        let attacker = manager.kingdom_of(d).unwrap();
        assert_eq!(attacker.towns.len(), 1);
        assert_eq!(attacker.towns[0].claim.center, Vec3::new(200, 0, 64));
        assert_eq!(attacker.towns[0].capital, Some(Vec3::new(202, 0, 64)));
        let defender = manager.kingdom_of(e).unwrap();
        assert_eq!(defender.claim.center, Vec3::new(65, 0, 64));
        assert_eq!(defender.capital, Some(Vec3::new(66, 0, 64)));
        assert!(defender.towns.is_empty());
        let _ = fs::remove_dir_all(&dir2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn war_time_limit_ends_with_defender_keeping_land() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let kb = manager
            .found_kingdom(b, "Bob".to_string(), Vec3::new(65, 0, 64), 24, 10)
            .unwrap();
        let ka_id = manager.kingdom_of(a).unwrap().id;
        {
            let attacker = manager.kingdom_by_id_mut(ka_id).unwrap();
            attacker.treasury = 100;
            attacker.units = vec![UnitKind::Militia];
        }
        let war = manager.declare_war(a, kb.id, 10).unwrap();
        assert_eq!(war.deadline_day, 13);
        manager.rally_army(a, kb.id, 10).unwrap();
        assert!(manager.army_order(ka_id).is_some());
        // Partial siege score does not capture before the deadline.
        manager
            .record_siege_block(a, "Alice", Vec3::new(70, 0, 64), 11)
            .unwrap();
        manager.process_day(12);
        assert_eq!(manager.wars().len(), 1);
        assert_eq!(manager.wars()[0].siege_score, 1);
        // At the war deadline the war ends and the defender keeps the land.
        manager.process_day(13);
        assert!(manager.wars().is_empty());
        assert!(manager.army_order(ka_id).is_none());
        assert_eq!(
            manager.claim_at(Vec3::new(70, 0, 64)).map(|kingdom| kingdom.id),
            Some(kb.id)
        );
        assert_eq!(
            manager.claim_at(kb.claim.center).map(|kingdom| kingdom.id),
            Some(kb.id)
        );
        assert!(manager.kingdom_of(a).unwrap().towns.is_empty());
        assert!(manager
            .kingdom_of(a)
            .unwrap()
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::WarEnded
                && entry.detail == "Bob's Kingdom"));
        assert!(manager
            .kingdom_of(b)
            .unwrap()
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::WarEnded
                && entry.detail == "Alice's Kingdom"));
        let notices = manager.take_war_notices();
        assert!(notices.iter().any(|notice| notice.recipients.contains(&a)
            && notice.recipients.contains(&b)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn trade_pact_opens_caravan_and_pays_both_treasuries() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let kb = manager
            .found_kingdom(b, "Bob".to_string(), Vec3::new(100, 0, 64), 24, 10)
            .unwrap();
        let ka = manager.kingdom_of(a).unwrap().clone();
        manager.add_town_hall(a, Vec3::new(2, 0, 64), 10).unwrap();
        manager.add_town_hall(b, Vec3::new(102, 0, 64), 10).unwrap();
        let foreign = manager.view_at_for(b, Vec3::new(0, 0, 64)).unwrap();
        assert!(foreign.is_foreign);
        assert!(foreign.can_offer_trade);
        assert_eq!(foreign.id, ka.id);
        let own = manager.view_at_for(a, Vec3::new(0, 0, 64)).unwrap();
        assert!(!own.is_foreign);
        let offer = manager.offer_trade_pact(a, kb.id, 10).unwrap();
        assert_eq!(manager.trade_offers().len(), 1);
        assert!(!manager.view_at_for(b, Vec3::new(0, 0, 64)).unwrap().can_offer_trade);
        // Only the receiving kingdom can accept the offer.
        assert!(manager.accept_trade_pact(a, offer.id, 10).is_err());
        let pact = manager.accept_trade_pact(b, offer.id, 10).unwrap();
        assert_eq!(pact.next_caravan_day, 12);
        assert_eq!(manager.trade_pacts().len(), 1);
        let view = manager.view_for(a).unwrap();
        assert_eq!(view.trade_pacts.len(), 1);
        assert_eq!(view.trade_pacts[0].partner_name, "Bob's Kingdom");
        assert!(manager.process_day(11).0);
        assert!(manager.active_caravans().is_empty());
        manager.process_day(12);
        assert_eq!(manager.active_caravans().len(), 1);
        let caravan = manager.active_caravans()[0].clone();
        assert_eq!(caravan.from, Vec3::new(2, 0, 64));
        assert_eq!(caravan.to, Vec3::new(102, 0, 64));
        assert_eq!(caravan.goods_item, "common.items.food.carrot");
        assert_eq!(caravan.goods_amount, 4);
        assert_eq!(manager.take_pending_caravan_spawns().len(), 1);
        let treasury_a = manager.kingdom_by_id(ka.id).unwrap().treasury;
        let treasury_b = manager.kingdom_by_id(kb.id).unwrap().treasury;
        let goods_before = manager
            .kingdom_by_id(kb.id)
            .unwrap()
            .storehouse
            .get("common.items.food.carrot")
            .copied()
            .unwrap_or(0);
        let arrival = manager.complete_caravan_arrival(caravan.id, 12).unwrap();
        assert_eq!(arrival.coins_each, 30);
        assert_eq!(arrival.goods_delivered, 4);
        assert_eq!(manager.kingdom_by_id(ka.id).unwrap().treasury, treasury_a + 35);
        assert_eq!(manager.kingdom_by_id(kb.id).unwrap().treasury, treasury_b + 25);
        assert_eq!(
            manager
                .kingdom_by_id(kb.id)
                .unwrap()
                .storehouse
                .get("common.items.food.carrot")
                .copied()
                .unwrap_or(0),
            goods_before + 4
        );
        assert!(manager.active_caravans().is_empty());
        assert!(manager
            .kingdom_by_id(kb.id)
            .unwrap()
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::CaravanArrived));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn war_player_can_raid_caravan_and_owner_is_told() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let c = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let kb = manager
            .found_kingdom(b, "Bob".to_string(), Vec3::new(100, 0, 64), 24, 10)
            .unwrap();
        let kc = manager
            .found_kingdom(c, "Carol".to_string(), Vec3::new(200, 0, 64), 24, 10)
            .unwrap();
        let offer = manager.offer_trade_pact(a, kb.id, 10).unwrap();
        manager.accept_trade_pact(b, offer.id, 10).unwrap();
        manager.process_day(11);
        manager.process_day(12);
        let caravan = manager.active_caravans()[0].clone();
        // A player not at war with either owner cannot raid the caravan.
        assert_eq!(
            manager.raid_caravan(caravan.id, a, "Alice", 12),
            Err(ClaimError::NotAtWar)
        );
        manager.kingdom_by_id_mut(kc.id).unwrap().treasury = 100;
        manager.declare_war(c, kb.id, 12).unwrap();
        let raid = manager.raid_caravan(caravan.id, c, "Carol", 12).unwrap();
        assert_eq!(raid.loot_item, "common.items.food.carrot");
        assert_eq!(raid.loot_amount, 2);
        assert!(raid.owner_notified);
        assert_eq!(manager.active_caravans()[0].goods_amount, 2);
        assert_eq!(
            manager
                .kingdom_by_id(kc.id)
                .unwrap()
                .storehouse
                .get("common.items.food.carrot")
                .copied(),
            Some(2)
        );
        assert!(manager
            .kingdom_by_id(kb.id)
            .unwrap()
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::CaravanRaided
                && entry.detail == "Carol"));
        let notices = manager.take_war_notices();
        assert!(notices.iter().any(|notice| notice.recipients.contains(&b)));
        // A caravan can be raided only once.
        assert_eq!(
            manager.raid_caravan(caravan.id, c, "Carol", 12),
            Err(ClaimError::CaravanUnavailable)
        );
        let goods_before = manager
            .kingdom_by_id(kb.id)
            .unwrap()
            .storehouse
            .get("common.items.food.carrot")
            .copied()
            .unwrap_or(0);
        let arrival = manager.complete_caravan_arrival(caravan.id, 12).unwrap();
        assert_eq!(arrival.goods_delivered, 2);
        assert_eq!(
            manager
                .kingdom_by_id(kb.id)
                .unwrap()
                .storehouse
                .get("common.items.food.carrot")
                .copied()
                .unwrap_or(0),
            goods_before + 2
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dynasty_set_heir_abdicate_and_absent_ruler_succession() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        let heir_a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let heir_b = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let ka = manager.kingdom_of(a).unwrap().id;
        let kb = manager
            .found_kingdom(b, "Bob".to_string(), Vec3::new(100, 0, 64), 24, 10)
            .unwrap();
        manager
            .kingdom_by_id_mut(ka)
            .unwrap()
            .add_member(heir_a, "Heir A".to_string());
        manager
            .kingdom_by_id_mut(kb.id)
            .unwrap()
            .add_member(heir_b, "Heir B".to_string());
        assert_eq!(manager.set_heir(a, heir_a, 10), Ok("Heir A".to_string()));
        let view = manager.view_for(a).unwrap();
        assert_eq!(view.dynasty_name, "House Alice");
        assert_eq!(view.ruler_alias, "Alice");
        assert_eq!(view.heir.as_ref().unwrap().alias, "Heir A");
        let succession = manager.abdicate(a, 10).unwrap();
        assert_eq!(succession.new_ruler, heir_a);
        let ka_record = manager.kingdom_by_id(ka).unwrap();
        assert_eq!(ka_record.owner, heir_a);
        assert_eq!(ka_record.owner_alias, "Heir A");
        assert!(ka_record.heir.is_none());
        assert_eq!(ka_record.role_of(a), Some(KingdomRole::Member));
        assert_eq!(manager.view_for(heir_a).unwrap().ruler_alias, "Heir A");
        assert!(ka_record
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::Abdicated));
        // Automatic succession after the ruler is absent past the limit.
        assert_eq!(manager.set_heir(b, heir_b, 10), Ok("Heir B".to_string()));
        manager.process_day(16);
        assert_eq!(manager.kingdom_by_id(kb.id).unwrap().owner, b);
        manager.process_day(17);
        let kb_record = manager.kingdom_by_id(kb.id).unwrap();
        assert_eq!(kb_record.owner, heir_b);
        assert_eq!(kb_record.owner_alias, "Heir B");
        assert_eq!(kb_record.role_of(b), Some(KingdomRole::Member));
        let mut leaving = kb_record.clone();
        let leaver = Uuid::new_v4();
        assert!(leaving.add_member(leaver, "Leaver".to_string()));
        assert!(leaving.assign_heir(leaver).is_some());
        assert!(leaving.remove_member(leaver));
        assert!(leaving.heir.is_none());
        assert!(kb_record
            .log
            .iter()
            .any(|entry| entry.kind == KingdomLogKind::Succession));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn contract_board_completes_jobs_pays_rewards_and_adds_new_jobs() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let ka = manager.kingdom_of(a).unwrap().id;
        manager.add_town_hall(a, Vec3::new(2, 0, 64), 10).unwrap();
        let contracts = manager.kingdom_by_id(ka).unwrap().contracts.clone();
        assert_eq!(contracts.len(), 3);
        let deliver = contracts
            .iter()
            .find(|contract| contract.kind == ContractKind::DeliverGoods)
            .unwrap()
            .clone();
        let mine = contracts
            .iter()
            .find(|contract| contract.kind == ContractKind::MineNode)
            .unwrap()
            .clone();
        assert!(contracts.iter().all(|contract| contract.reward == 50));
        assert_eq!(
            manager.deliver_contract(a, deliver.id, 11),
            Err(ClaimError::MissingGoods)
        );
        manager
            .kingdom_by_id_mut(ka)
            .unwrap()
            .storehouse
            .insert("common.items.food.carrot".to_string(), 3);
        let reward = manager.deliver_contract(a, deliver.id, 11).unwrap();
        assert_eq!(reward.reward, 50);
        assert_eq!(manager.kingdom_by_id(ka).unwrap().treasury, 50);
        let after = manager.kingdom_by_id(ka).unwrap().contracts.clone();
        assert_eq!(after.len(), 3);
        assert!(after
            .iter()
            .any(|contract| contract.kind == ContractKind::DeliverGoods && contract.id != deliver.id));
        assert!(after
            .iter()
            .any(|contract| contract.kind == ContractKind::KillMob));
        assert!(after
            .iter()
            .any(|contract| contract.kind == ContractKind::MineNode));
        // Kill contract progresses one kill at a time and pays on completion.
        assert!(manager.record_contract_action(a, ContractKind::KillMob, 11).is_none());
        let kill_reward = manager
            .record_contract_action(a, ContractKind::KillMob, 11)
            .expect("second kill completes the contract");
        assert_eq!(kill_reward.reward, 50);
        assert_eq!(manager.kingdom_by_id(ka).unwrap().treasury, 100);
        // Mine contract completes after its required nodes.
        let mut mine_reward = None;
        for _ in 0..mine.required {
            mine_reward = manager.record_contract_action(a, ContractKind::MineNode, 11);
        }
        assert_eq!(mine_reward.unwrap().reward, 50);
        assert_eq!(manager.kingdom_by_id(ka).unwrap().treasury, 150);
        let final_contracts = manager.kingdom_by_id(ka).unwrap().contracts.clone();
        assert_eq!(final_contracts.len(), 3);
        for kind in [
            ContractKind::DeliverGoods,
            ContractKind::KillMob,
            ContractKind::MineNode,
        ] {
            assert!(final_contracts.iter().any(|contract| contract.kind == kind));
        }
        assert!(manager.kingdom_by_id(ka).unwrap().log.iter().any(|entry| {
            entry.kind == KingdomLogKind::ContractCompleted
        }));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tax_rate_raises_coins_lowers_happiness_and_blocks_growth() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let ka = manager.kingdom_of(a).unwrap().id;
        manager.add_farm(a, Vec3::new(2, 2, 64)).unwrap();
        manager.add_town_hall(a, Vec3::new(0, 0, 64), 10).unwrap();
        let (_, reports) = manager.process_day(11);
        assert_eq!(reports[0].1.villagers_grown, 1);
        assert_eq!(reports[0].1.treasury_gained, 10);
        assert_eq!(manager.kingdom_by_id(ka).unwrap().villagers, 1);
        assert_eq!(manager.set_tax_rate(a, 50), Ok(50));
        let tax_logs = manager
            .kingdom_by_id(ka)
            .unwrap()
            .log
            .iter()
            .filter(|entry| entry.kind == KingdomLogKind::TaxChanged)
            .count();
        assert_eq!(manager.set_tax_rate(a, 50), Ok(50));
        assert_eq!(
            manager
                .kingdom_by_id(ka)
                .unwrap()
                .log
                .iter()
                .filter(|entry| entry.kind == KingdomLogKind::TaxChanged)
                .count(),
            tax_logs
        );
        let view = manager.view_for(a).unwrap();
        assert_eq!(view.tax_rate, 50);
        assert_eq!(view.happiness, 0);
        assert!(!view.growth_allowed);
        assert_eq!(manager.set_tax_rate(a, 51), Err(ClaimError::InvalidTaxRate));
        let treasury_before = manager.kingdom_by_id(ka).unwrap().treasury;
        let (_, reports) = manager.process_day(12);
        assert_eq!(reports[0].1.villagers_grown, 0);
        assert_eq!(reports[0].1.treasury_gained, 15);
        assert_eq!(manager.kingdom_by_id(ka).unwrap().villagers, 1);
        assert_eq!(
            manager.kingdom_by_id(ka).unwrap().treasury,
            treasury_before + 15
        );
        assert!(manager.kingdom_by_id(ka).unwrap().log.iter().any(|entry| {
            entry.kind == KingdomLogKind::TaxChanged && entry.detail == "50%"
        }));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn building_upgrades_cost_coins_and_goods_and_give_real_gains() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let ka = manager.kingdom_of(a).unwrap().id;
        manager.add_farm(a, Vec3::new(4, 0, 64)).unwrap();
        manager.add_town_hall(a, Vec3::new(0, 0, 64), 10).unwrap();
        let config = manager.config().clone();
        manager
            .add_claim_structure(a, Vec3::new(3, 0, 64), &config.mine_item)
            .unwrap();
        {
            let kingdom = manager.kingdom_by_id_mut(ka).unwrap();
            kingdom.barracks = Some(Vec3::new(8, 0, 64));
            kingdom.storehouse_upgrade = Some(Vec3::new(9, 0, 64));
            kingdom.storehouse.clear();
            kingdom.storehouse.insert("common.items.log.wood".to_string(), 100);
            kingdom.treasury = 1000;
        }
        let cap_l1 = manager
            .kingdom_by_id(ka)
            .unwrap()
            .storehouse_capacity(&config);
        let max_units_l1 = manager.kingdom_by_id(ka).unwrap().max_units(&config);
        let job_time_l1 = manager
            .kingdom_by_id(ka)
            .unwrap()
            .job_time_percent(&config);
        assert_eq!(
            cap_l1,
            config.base_store_capacity + config.storehouse_upgrade_capacity
        );
        assert_eq!(max_units_l1, config.max_units);
        assert_eq!(job_time_l1, 100);
        for kind in [
            BuildingKind::Farm,
            BuildingKind::Mine,
            BuildingKind::Storehouse,
            BuildingKind::Barracks,
            BuildingKind::TownHall,
        ] {
            let report = manager.upgrade_building(a, kind).unwrap();
            assert_eq!(report.kind, kind);
            assert_eq!(report.new_level, 2);
            assert_eq!((report.cost_coins, report.cost_goods), (60, 8));
            assert_eq!(manager.kingdom_by_id(ka).unwrap().treasury, 940);
            assert_eq!(manager.kingdom_by_id(ka).unwrap().storehouse_used(), 92);
            let report = manager.upgrade_building(a, kind).unwrap();
            assert_eq!(report.new_level, 3);
            assert_eq!((report.cost_coins, report.cost_goods), (100, 12));
            assert_eq!(manager.kingdom_by_id(ka).unwrap().treasury, 840);
            assert_eq!(manager.kingdom_by_id(ka).unwrap().storehouse_used(), 80);
            assert_eq!(
                manager.upgrade_building(a, kind),
                Err(ClaimError::BuildingMaxLevel)
            );
            manager.kingdom_by_id_mut(ka).unwrap().treasury = 1000;
            manager
                .kingdom_by_id_mut(ka)
                .unwrap()
                .storehouse
                .insert("common.items.log.wood".to_string(), 100);
        }
        let kingdom = manager.kingdom_by_id(ka).unwrap();
        assert!(kingdom.storehouse_capacity(&config) > cap_l1);
        assert_eq!(kingdom.max_units(&config), 12);
        assert_eq!(kingdom.job_time_percent(&config), 40);
        assert_eq!(
            kingdom
                .contracts
                .iter()
                .find(|contract| contract.kind == ContractKind::KillMob)
                .map(|contract| contract.required),
            Some(2)
        );
        // Farm and mine work at level 3: one worker each. High tax blocks
        // growth so the assignment stays at two workers.
        manager.set_tax_rate(a, 50).unwrap();
        {
            let kingdom = manager.kingdom_by_id_mut(ka).unwrap();
            kingdom.villagers = 2;
            kingdom.last_yield_day = 10;
            kingdom.treasury = 0;
            kingdom.storehouse.clear();
        }
        let (_, reports) = manager.process_day(11);
        let report = &reports[0].1;
        assert_eq!(report.villagers_grown, 0);
        assert_eq!(report.worked_farms, 1);
        assert_eq!(report.treasury_gained, 45);
        assert_eq!(report.storehouse_gained, 6);
        assert_eq!(report.mine_workers, 1);
        assert_eq!(report.mine_gained, 6);
        // Barracks level 3 raises the unit cap and recruit uses it.
        {
            let kingdom = manager.kingdom_by_id_mut(ka).unwrap();
            kingdom.treasury = 10000;
            kingdom.storehouse.clear();
        }
        let recruited = manager
            .recruit_unit(a, UnitKind::Militia, 12)
            .unwrap();
        assert_eq!(recruited.max_units, 12);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn walls_and_gates_block_movement_and_break_in_a_siege() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let kb = manager
            .found_kingdom(b, "Bob".to_string(), Vec3::new(65, 0, 64), 24, 10)
            .unwrap();
        let ka = manager.kingdom_of(a).unwrap().id;
        let config = manager.config().clone();
        let wall = Vec3::new(2, 0, 64);
        let gate = Vec3::new(3, 0, 64);
        assert!(!manager.blocks_movement_at(wall));
        assert_eq!(
            manager.add_claim_structure(a, wall, &config.wall_segment_item),
            Ok(StructureKind::WallSegment)
        );
        assert_eq!(
            manager.add_claim_structure(a, gate, &config.gate_item),
            Ok(StructureKind::Gate)
        );
        assert!(manager.blocks_movement_at(wall));
        assert!(manager.blocks_movement_at(gate));
        assert!(!manager.blocks_movement_at(Vec3::new(4, 0, 64)));
        assert_eq!(
            manager.add_claim_structure(a, wall, &config.wall_segment_item),
            Err(ClaimError::BuildingLimitReached)
        );
        let view = manager.view_for(a).unwrap();
        assert_eq!((view.wall_count, view.gate_count), (1, 1));
        assert_eq!(view.max_walls, config.max_walls_per_claim);
        assert_eq!(view.max_gates, config.max_gates_per_claim);
        // Bob declares war and breaks the wall and gate during the siege.
        manager.kingdom_by_id_mut(kb.id).unwrap().treasury = 300;
        let war = manager.declare_war(b, ka, 10).unwrap();
        assert_eq!(war.capture_score, config.siege_capture_score);
        let first = manager.record_siege_block(b, "Bob", wall, 10).unwrap();
        assert!(manager.kingdom_by_id(ka).unwrap().walls.contains(&wall));
        assert_eq!(first.siege_score, config.siege_score_per_block);
        assert_eq!(manager.remove_building_at(wall), Some(ka));
        assert!(!manager.blocks_movement_at(wall));
        assert!(manager.blocks_movement_at(gate));
        let second = manager.record_siege_block(b, "Bob", gate, 10).unwrap();
        assert_eq!(
            second.siege_score,
            config.siege_score_per_block.saturating_mul(2)
        );
        assert_eq!(manager.remove_building_at(gate), Some(ka));
        assert!(!manager.blocks_movement_at(gate));
        assert_eq!(manager.view_for(a).unwrap().wall_count, 0);
        assert_eq!(manager.view_for(a).unwrap().gate_count, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn villager_jobs_at_farm_mine_and_sawmill_produce_goods() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let ka = manager.kingdom_of(a).unwrap().id;
        manager.add_town_hall(a, Vec3::new(0, 0, 64), 10).unwrap();
        manager.add_farm(a, Vec3::new(4, 0, 64)).unwrap();
        let config = manager.config().clone();
        manager
            .add_claim_structure(a, Vec3::new(3, 0, 64), &config.mine_item)
            .unwrap();
        manager
            .add_claim_structure(a, Vec3::new(5, 0, 64), &config.sawmill_item)
            .unwrap();
        manager
            .add_claim_structure(a, Vec3::new(6, 0, 64), &config.quarry_item)
            .unwrap();
        manager
            .add_claim_structure(a, Vec3::new(7, 0, 64), &config.tavern_item)
            .unwrap();
        manager.set_tax_rate(a, 50).unwrap();
        manager.kingdom_by_id_mut(ka).unwrap().villagers = 5;
        manager.kingdom_by_id_mut(ka).unwrap().last_yield_day = 10;
        let (_, reports) = manager.process_day(11);
        let report = &reports[0].1;
        assert_eq!(report.villagers_grown, 0);
        assert_eq!(report.worked_farms, 1);
        assert_eq!(report.mine_workers, 1);
        assert_eq!(report.sawmill_workers, 1);
        assert_eq!(report.quarry_workers, 1);
        assert_eq!(report.tavern_workers, 1);
        assert_eq!(report.water_carriers, 0);
        assert_eq!(report.haulers, 0);
        assert_eq!(report.storehouse_gained, 2);
        assert_eq!(report.mine_gained, 2);
        assert_eq!(report.sawmill_gained, 2);
        assert_eq!(report.quarry_gained, 2);
        let view = manager.view_for(a).unwrap();
        assert_eq!(view.farm_workers, 1);
        assert_eq!(view.mine_workers, 1);
        assert_eq!(view.sawmill_workers, 1);
        assert_eq!(view.quarry_workers, 1);
        assert_eq!(view.tavern_workers, 1);
        let kingdom = manager.kingdom_by_id(ka).unwrap();
        assert_eq!(kingdom.storehouse.get(&config.mine_yield_item), Some(&2));
        assert_eq!(
            kingdom.storehouse.get(&config.sawmill_yield_item),
            Some(&2)
        );
        assert_eq!(
            kingdom.storehouse.get(&config.quarry_yield_item),
            Some(&2)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn happiness_sources_show_tavern_up_and_full_storehouse_down() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let ka = manager.kingdom_of(a).unwrap().id;
        manager.add_town_hall(a, Vec3::new(0, 0, 64), 10).unwrap();
        let config = manager.config().clone();
        let base = manager.view_for(a).unwrap();
        assert_eq!(base.base_happiness, config.base_happiness);
        assert_eq!(base.tavern_happiness, 0);
        assert_eq!(base.full_storehouse_happiness, 0);
        assert_eq!(base.happiness, config.base_happiness);
        manager
            .add_claim_structure(a, Vec3::new(5, 0, 64), &config.tavern_item)
            .unwrap();
        let with_tavern = manager.view_for(a).unwrap();
        assert_eq!(with_tavern.tavern_happiness, config.tavern_happiness as i32);
        assert_eq!(
            with_tavern.happiness,
            config.base_happiness + config.tavern_happiness
        );
        assert_eq!(with_tavern.tavern_happiness, 15);
        // Tax reduces happiness and is shown as a source.
        manager.set_tax_rate(a, 20).unwrap();
        let taxed = manager.view_for(a).unwrap();
        assert_eq!(taxed.tax_happiness, -40);
        assert_eq!(
            taxed.happiness,
            (config.base_happiness as i32 + config.tavern_happiness as i32 - 40).max(0) as u32
        );
        // Fill the storehouse to capacity: this lowers happiness.
        let capacity = manager
            .kingdom_by_id(ka)
            .unwrap()
            .storehouse_capacity(&config);
        manager
            .kingdom_by_id_mut(ka)
            .unwrap()
            .storehouse
            .insert("common.items.log.wood".to_string(), capacity);
        let full = manager.view_for(a).unwrap();
        assert_eq!(full.full_storehouse_happiness, -10);
        assert_eq!(
            full.happiness,
            (config.base_happiness as i32 + config.tavern_happiness as i32 - 40 - 10).max(0) as u32
        );
        assert_eq!(full.full_storehouse_happiness, -(config.full_storehouse_happiness_penalty as i32));
        let breakdown = manager.kingdom_by_id(ka).unwrap().happiness_breakdown(&config);
        assert_eq!(breakdown.base, config.base_happiness as i32);
        assert_eq!(breakdown.tax, -40);
        assert_eq!(breakdown.tavern, config.tavern_happiness as i32);
        assert_eq!(breakdown.full_storehouse, -10);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn panel_founding_costs_resources_names_kingdom_adds_town_hall_and_limits_invites() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        let center = Vec3::new(0, 0, 64);
        assert_eq!(
            manager.found_kingdom_from_panel(a, "Alice".to_string(), "Realm", center, 10, 99, 5),
            Err(ClaimError::InsufficientResources)
        );
        assert_eq!(
            manager.found_kingdom_from_panel(a, "Alice".to_string(), "Realm", center, 10, 100, 4),
            Err(ClaimError::InsufficientResources)
        );
        assert_eq!(
            manager.found_kingdom_from_panel(a, "Alice".to_string(), "   ", center, 10, 100, 5),
            Err(ClaimError::InvalidName)
        );
        let founded = manager
            .found_kingdom_from_panel(
                a,
                "Alice".to_string(),
                "  New Realm  ",
                center,
                10,
                100,
                5,
            )
            .unwrap();
        assert_eq!(founded.name, "New Realm");
        assert_eq!((founded.cost_coins, founded.cost_goods), (100, 5));
        assert_eq!(founded.capital, center);
        let kingdom = manager.kingdom_by_id(founded.kingdom_id).unwrap();
        assert_eq!(kingdom.name, "New Realm");
        assert_eq!(kingdom.owner, a);
        assert_eq!(kingdom.capital, Some(center));
        assert!(kingdom.claim.contains(center));
        assert_eq!(kingdom.town_hall_level, 1);
        assert_eq!(kingdom.contracts.len(), 3);
        let view = manager.view_for(a).unwrap();
        assert_eq!(view.name, "New Realm");
        let town_hall = view
            .building_levels
            .iter()
            .find(|building| building.kind == BuildingKind::TownHall)
            .unwrap();
        assert!(town_hall.built);
        assert_eq!(town_hall.level, 1);
        // Invite five players: the sixth invite and accept fail.
        let max = manager.config().max_invited_members as usize;
        assert_eq!(max, 5);
        let mut players = Vec::new();
        for i in 0..(max + 2) {
            players.push(Uuid::new_v4());
            let _ = i;
        }
        for target in players.iter().take(max - 1) {
            manager
                .invite_player(a, *target, "Guest".to_string())
                .unwrap();
            manager.accept_invite(*target, &format!("Guest{target}")).unwrap();
        }
        assert_eq!(manager.kingdom_by_id(founded.kingdom_id).unwrap().members.len(), 4);
        let fifth = players[4];
        let sixth = players[5];
        let seventh = players[6];
        manager
            .invite_player(a, fifth, "Guest".to_string())
            .unwrap();
        manager
            .invite_player(a, sixth, "Guest".to_string())
            .unwrap();
        manager.accept_invite(fifth, "GuestFive").unwrap();
        assert_eq!(manager.kingdom_by_id(founded.kingdom_id).unwrap().members.len(), 5);
        assert_eq!(
            manager.accept_invite(sixth, "GuestSix"),
            Err(ClaimError::KingdomFull)
        );
        assert_eq!(
            manager.invite_player(a, seventh, "Guest".to_string()),
            Err(ClaimError::KingdomFull)
        );
        assert_eq!(manager.kingdom_by_id(founded.kingdom_id).unwrap().members.len(), 5);
        let _ = fs::remove_dir_all(&dir);
    }

    fn fund(
        manager: &mut KingdomManager,
        owner: Uuid,
        coins: u64,
        goods: &[(&str, u64)],
    ) -> Uuid {
        let id = manager.kingdom_of(owner).unwrap().id;
        let kingdom = manager.kingdom_by_id_mut(id).unwrap();
        kingdom.treasury = coins;
        kingdom.storehouse.clear();
        for (item, amount) in goods {
            kingdom.storehouse.insert((*item).to_string(), *amount);
        }
        id
    }

    fn finish_jobs(manager: &mut KingdomManager, owner: Uuid, start_day: u64) -> u64 {
        let mut day = start_day;
        for _ in 0..200 {
            let done = manager
                .kingdom_of(owner)
                .map(|kingdom| kingdom.build_jobs.is_empty())
                .unwrap_or(true);
            if done {
                break;
            }
            day += 1;
            manager.process_day(day);
        }
        day
    }

    #[test]
    fn town_build_job_costs_goods_takes_time_and_refunds_on_cancel() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Builder".into(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        fund(&mut manager, owner, 500, &[("log.wood", 100)]);
        let pos = Vec3::new(2, 0, 64);
        let config = manager.config().clone();
        let kingdom = manager.kingdom_of(owner).unwrap();
        let (cost_coins, cost_goods) =
            kingdom.town_build_cost(TownBuildingKind::Bakery, &config);
        assert!(cost_coins > 0 && cost_goods > 0);
        let job = manager
            .place_build_plan(owner, pos, TownBuildingKind::Bakery, 0)
            .unwrap();
        assert_eq!(job.kind, BuildJobKind::NewBuilding(TownBuildingKind::Bakery));
        assert!(job.scaffold);
        assert_eq!(job.required_work, config.build_work);
        let kingdom = manager.kingdom_of(owner).unwrap();
        assert_eq!(kingdom.treasury, 500 - cost_coins);
        assert_eq!(kingdom.storehouse.get("log.wood").copied().unwrap_or(0), 100 - cost_goods);
        // Cancel refunds part of both coins and goods and removes the plan.
        let refund = manager.cancel_build_job(owner, job.id).unwrap();
        assert_eq!(refund.refund_coins, cost_coins * 50 / 100);
        assert_eq!(refund.refund_goods, cost_goods * 50 / 100);
        let kingdom = manager.kingdom_of(owner).unwrap();
        assert!(kingdom.build_jobs.is_empty());
        assert_eq!(kingdom.treasury, 500 - cost_coins + refund.refund_coins);
        // With many free villagers the job finishes in one game day.
        let kingdom = manager.kingdom_by_id_mut(manager.kingdom_of(owner).unwrap().id).unwrap();
        kingdom.villagers = 8;
        manager
            .place_build_plan(owner, pos, TownBuildingKind::Bakery, 0)
            .unwrap();
        let (_, reports) = manager.process_day(1);
        let report = reports.iter().find(|(id, _)| Some(*id) == manager.kingdom_of(owner).map(|k| k.id)).unwrap();
        assert_eq!(report.1.jobs_completed, 1);
        assert!(report.1.build_work_done > 0);
        let kingdom = manager.kingdom_of(owner).unwrap();
        assert!(kingdom.build_jobs.is_empty());
        assert!(kingdom.town_building_at(pos).is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn worker_speed_rises_with_more_free_villagers() {
        let mut works = Vec::new();
        for villagers in [1u32, 8u32] {
            let dir = temp_data_dir();
            let mut manager = manager_at(&dir);
            let owner = Uuid::new_v4();
            manager
                .found_kingdom(owner, "Speed".into(), Vec3::new(0, 0, 64), 24, 0)
                .unwrap();
            fund(&mut manager, owner, 500, &[("log.wood", 100)]);
            let id = manager.kingdom_of(owner).unwrap().id;
            manager.kingdom_by_id_mut(id).unwrap().villagers = villagers;
            manager
                .place_build_plan(owner, Vec3::new(2, 0, 64), TownBuildingKind::Well, 0)
                .unwrap();
            let (_, reports) = manager.process_day(1);
            let report = reports.iter().find(|(kid, _)| *kid == id).unwrap();
            works.push(report.1.build_work_done);
            if villagers == 1 {
                assert!(!manager.kingdom_by_id(id).unwrap().build_jobs.is_empty());
            } else {
                assert!(manager.kingdom_by_id(id).unwrap().build_jobs.is_empty());
            }
            let _ = fs::remove_dir_all(&dir);
        }
        assert!(works[1] > works[0], "more villagers must build faster: {works:?}");
    }

    #[test]
    fn claim_expansion_is_a_job_and_cost_rises_with_size() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Expand".into(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        fund(&mut manager, owner, 5000, &[("log.wood", 500)]);
        let id = manager.kingdom_of(owner).unwrap().id;
        manager.kingdom_by_id_mut(id).unwrap().villagers = 8;
        let first = manager.start_expansion(owner, 0).unwrap();
        assert_eq!(first.kind, BuildJobKind::ExpandClaim);
        assert_eq!(first.target_half_extent, 28);
        assert!(first.required_work > 0 && first.paid_coins > 0 && first.paid_goods > 0);
        let day = finish_jobs(&mut manager, owner, 0);
        assert_eq!(manager.kingdom_of(owner).unwrap().claim.half_extent, 28);
        let second = manager.start_expansion(owner, day).unwrap();
        assert_eq!(second.target_half_extent, 32);
        assert!(second.paid_coins > first.paid_coins);
        assert!(second.paid_goods > first.paid_goods);
        assert!(second.required_work > first.required_work);
        finish_jobs(&mut manager, owner, day);
        assert_eq!(manager.kingdom_of(owner).unwrap().claim.half_extent, 32);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn shops_sell_stock_and_pay_tax_with_school_sales_bonus() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Shop".into(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        let config = manager.config().clone();
        let id = manager.kingdom_of(owner).unwrap().id;
        {
            // Make the test deterministic: a neutral noble and no district tax
            // so the only treasury change is the shop tax.
            let kingdom = manager.kingdom_by_id_mut(id).unwrap();
            kingdom.ensure_districts();
            kingdom.nobles[0].traits = common::nobility::NobleTraits::default();
            kingdom.districts[0].work_priority = WorkPriority::Balanced;
            kingdom.districts[0].tax_rate = 0;
        }
        let before = manager.kingdom_of(owner).unwrap().treasury;
        let mut shop = Kingdom::make_town_building(
            TownBuildingKind::Bakery,
            Vec3::new(3, 0, 64),
            0,
            &config,
        );
        shop.price = 6;
        shop.stock.clear();
        shop.stock.insert("bread".into(), 10);
        let kingdom = manager.kingdom_by_id_mut(id).unwrap();
        kingdom.villagers = 8;
        kingdom.town_buildings.push(shop);
        let (_, reports) = manager.process_day(1);
        let report = reports.iter().find(|(kid, _)| *kid == id).unwrap();
        let expected_sales = u64::from(config.shop_daily_sales) * 6;
        assert_eq!(report.1.shop_sales, expected_sales);
        let expected_tax = expected_sales * u64::from(config.shop_tax_percent) / 100;
        assert_eq!(report.1.shop_tax, expected_tax);
        let kingdom = manager.kingdom_by_id(id).unwrap();
        assert_eq!(kingdom.treasury, before + expected_tax);
        let building = kingdom.town_building_at(Vec3::new(3, 0, 64)).unwrap();
        assert!(building.staffed);
        assert!(building.stock.get("bread").copied().unwrap_or(0) < 10);
        // Magic shop stock changes each week.
        let week0 = Kingdom::magic_shop_stock_for_week(&config, 0);
        let week1 = Kingdom::magic_shop_stock_for_week(&config, 1);
        assert!(!week0.is_empty());
        assert_ne!(week0, week1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn school_is_free_adds_students_happiness_and_job_unlocks() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        manager
            .found_kingdom(owner, "School".into(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        let pos = Vec3::new(4, 0, 64);
        let job = manager
            .place_build_plan(owner, pos, TownBuildingKind::School, 0)
            .unwrap();
        assert_eq!(job.paid_coins, 0);
        assert_eq!(job.paid_goods, 0);
        assert_eq!(manager.kingdom_of(owner).unwrap().treasury, 0);
        let id = manager.kingdom_of(owner).unwrap().id;
        manager.kingdom_by_id_mut(id).unwrap().villagers = 8;
        let mut day = finish_jobs(&mut manager, owner, 0);
        let config = manager.config().clone();
        {
            let kingdom = manager.kingdom_of(owner).unwrap();
            assert_eq!(kingdom.school_level(), 1);
            assert_eq!(kingdom.school_students_total(&config), config.school_students_per_level);
            assert_eq!(kingdom.school_job_unlocks(&config), vec!["student"]);
            assert_eq!(kingdom.happiness_breakdown(&config).school, config.school_happiness as i32);
        }
        fund(&mut manager, owner, 1000, &[("log.wood", 200)]);
        manager.start_town_upgrade(owner, pos, day).unwrap();
        day = finish_jobs(&mut manager, owner, day);
        {
            let kingdom = manager.kingdom_of(owner).unwrap();
            assert_eq!(kingdom.school_level(), 2);
            assert!(kingdom.school_students_total(&config) > config.school_students_per_level * 2);
            assert!(kingdom.school_job_unlocks(&config).contains(&"scholar"));
        }
        manager.start_town_upgrade(owner, pos, day).unwrap();
        finish_jobs(&mut manager, owner, day);
        let kingdom = manager.kingdom_of(owner).unwrap();
        assert_eq!(kingdom.school_level(), 3);
        let unlocks = kingdom.school_job_unlocks(&config);
        for job in ["healer", "mage", "officer"] {
            assert!(unlocks.contains(&job));
        }
        assert!(kingdom.learned_spells.contains(&config.magic_class_spell));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn drama_plays_real_events_and_gives_happiness_boost() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Drama".into(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        let config = manager.config().clone();
        let id = manager.kingdom_of(owner).unwrap().id;
        let stage = Kingdom::make_town_building(
            TownBuildingKind::DramaStage,
            Vec3::new(5, 0, 64),
            0,
            &config,
        );
        {
            let kingdom = manager.kingdom_by_id_mut(id).unwrap();
            kingdom.town_buildings.push(stage);
            kingdom.last_war_win_day = Some(5);
        }
        let war_play = manager.put_on_play(owner, 6).unwrap();
        assert!(war_play.event.contains("war"));
        assert_eq!(
            manager.kingdom_of(owner).unwrap().happiness_breakdown(&config).drama,
            config.drama_boost as i32
        );
        {
            let kingdom = manager.kingdom_by_id_mut(id).unwrap();
            kingdom.last_war_win_day = None;
            kingdom.last_big_harvest_day = Some(4);
        }
        let harvest_play = manager.put_on_play(owner, 7).unwrap();
        assert!(harvest_play.event.contains("harvest"));
        let festival = Kingdom::make_town_building(
            TownBuildingKind::FestivalGrounds,
            Vec3::new(6, 0, 64),
            0,
            &config,
        );
        fund(&mut manager, owner, 100, &[]);
        manager.kingdom_by_id_mut(id).unwrap().town_buildings.push(festival);
        let held = manager.hold_festival(owner, 7).unwrap();
        assert_eq!(held.boost, config.festival_boost);
        assert_eq!(
            manager.kingdom_of(owner).unwrap().happiness_breakdown(&config).festival,
            config.festival_boost as i32
        );
        // The boost expires after its days pass.
        manager.process_day(11);
        let kingdom = manager.kingdom_of(owner).unwrap();
        assert_eq!(kingdom.happiness_breakdown(&config).drama, 0);
        assert_eq!(kingdom.happiness_breakdown(&config).festival, 0);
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

    #[test]
    fn enchanter_stores_ability_on_real_item_and_combat_effect_runs() {
        use common::comp::{
            Body, Energy, Health, HealthChange, Inventory,
            object::Body as ObjectBody,
        };
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Enchant".into(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        let config = manager.config().clone();
        let id = manager.kingdom_of(owner).unwrap().id;
        fund(&mut manager, owner, 500, &[]);
        {
            let kingdom = manager.kingdom_by_id_mut(id).unwrap();
            kingdom.town_buildings.push(Kingdom::make_town_building(
                TownBuildingKind::Enchanter,
                Vec3::new(3, 0, 64),
                0,
                &config,
            ));
        }
        let report = manager.enchant_gear(owner, "rare sword", true, 5).unwrap();
        assert_eq!(report.ability, "Fire Ward");
        assert_eq!(report.cost_coins, config.enchant_cost_coins);
        let mut item = common::comp::Item::new_from_asset_expect("common.items.weapons.sword_1h.starter");
        assert!(item.kingdom_enchantment().is_none());
        item.set_kingdom_enchantment(Some(report.ability.clone()));
        assert_eq!(item.kingdom_enchantment(), Some("Fire Ward"));
        let mut inventory = Inventory::with_empty();
        inventory.try_equip(item).expect("starter sword equips");
        assert_eq!(
            kingdom_enchantment_in_inventory(&inventory).as_deref(),
            Some("Fire Ward")
        );
        let body = Body::Object(ObjectBody::TrainingDummy);
        let mut health = Health::new(body);
        let mut energy = Energy::new(body);
        health.change_by(HealthChange {
            amount: -10.0,
            by: None,
            cause: None,
            time: common::resources::Time(0.0),
            precise: false,
            instance: 1,
        });
        let before = health.current();
        assert!(apply_enchant_combat_tick(
            &inventory,
            &mut health,
            &mut energy,
            common::resources::Time(1.0),
        ));
        assert!(health.current() > before);
        // Mana Surge restores energy for an equipped enchanted item.
        let mut inventory = Inventory::with_empty();
        inventory
            .try_equip({
                let mut item = common::comp::Item::new_from_asset_expect(
                    "common.items.weapons.sword_1h.starter",
                );
                item.set_kingdom_enchantment(Some("Mana Surge".to_string()));
                item
            })
            .expect("starter sword equips");
        energy.change_by(-40.0);
        let before_energy = energy.current();
        assert!(apply_enchant_combat_tick(
            &inventory,
            &mut health,
            &mut energy,
            common::resources::Time(2.0),
        ));
        assert!(energy.current() > before_energy);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn school_roles_raise_guard_and_cast_spell_at_raid() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Roles".into(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        let config = manager.config().clone();
        let id = manager.kingdom_of(owner).unwrap().id;
        {
            let kingdom = manager.kingdom_by_id_mut(id).unwrap();
            kingdom.villagers = 8;
            kingdom.learned_spells = vec![config.magic_class_spell.clone()];
            let mut school = Kingdom::make_town_building(
                TownBuildingKind::School,
                Vec3::new(2, 0, 64),
                0,
                &config,
            );
            school.level = 3;
            kingdom.town_buildings.push(school);
            assert_eq!(manager_next_role(kingdom, &config), Some(VillagerRole::Scholar));
        }
        let defense = manager
            .record_claim_attack(Vec3::new(1, 1, 64), "Raider", 12)
            .unwrap();
        let roles = manager.last_role_raid_report(id).unwrap();
        assert_eq!(roles.spell_casts, 1);
        assert_eq!(roles.mage_damage, config.mage_raid_damage);
        assert_eq!(roles.guards_raised, config.officer_guard_bonus);
        assert_eq!(roles.healed, config.healer_heal_per_day * 2);
        assert!(defense.defense_power >= roles.guards_raised + roles.mage_damage);
        let _ = fs::remove_dir_all(&dir);
    }

    fn manager_next_role(kingdom: &Kingdom, config: &KingdomConfig) -> Option<VillagerRole> {
        kingdom.role_for_new_villager(0, config)
    }

    #[test]
    fn scaffold_and_completed_upgrade_queue_world_blocks() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner = Uuid::new_v4();
        manager
            .found_kingdom(owner, "Blocks".into(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        fund(&mut manager, owner, 1000, &[("log.wood", 200)]);
        let pos = Vec3::new(4, 0, 64);
        let job = manager
            .place_build_plan(owner, pos, TownBuildingKind::GrainFarm, 0)
            .unwrap();
        assert!(job.scaffold);
        let id = manager.kingdom_of(owner).unwrap().id;
        manager.kingdom_by_id_mut(id).unwrap().villagers = 3;
        let day = finish_jobs(&mut manager, owner, 0);
        let changes = manager.take_world_block_changes();
        assert!(changes.contains(&(pos, TownBuildingKind::GrainFarm.block_for_level(1))));
        manager.start_town_upgrade(owner, pos, day).unwrap();
        finish_jobs(&mut manager, owner, day);
        let changes = manager.take_world_block_changes();
        assert!(changes.contains(&(pos, TownBuildingKind::GrainFarm.block_for_level(2))));
        assert_eq!(manager.kingdom_of(owner).unwrap().town_building_at(pos).unwrap().level, 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn need_focus_roles_ledger_and_diplomacy_change_with_actions() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let owner_a = Uuid::new_v4();
        let owner_b = Uuid::new_v4();
        let ka = manager
            .found_kingdom(owner_a, "Alpha".into(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        let kb = manager
            .found_kingdom(owner_b, "Beta".into(), Vec3::new(65, 0, 64), 24, 0)
            .unwrap();
        fund(&mut manager, owner_a, 1000, &[]);
        let alias = manager
            .assign_office(owner_a, KingdomOffice::Steward, None)
            .unwrap();
        assert_eq!(alias, "Alpha");
        let view = manager.view_for(owner_a).unwrap();
        assert!(
            view.offices
                .iter()
                .any(|office| office.office == KingdomOffice::Steward
                    && office.holder_alias == "Alpha")
        );
        assert!(!view.town_need_targets.is_empty());
        let target = manager.focus_need(owner_a, TownNeedKind::FoodLow).unwrap();
        assert!(manager.kingdom_by_id(ka.id).unwrap().claim.contains(target.pos));
        assert!(
            view.diplomacy
                .iter()
                .any(|entry| entry.kingdom_id == kb.id
                    && entry.state == DiplomacyState::Peace)
        );
        let offer = manager.offer_trade_pact(owner_a, kb.id, 10).unwrap();
        manager.accept_trade_pact(owner_b, offer.id, 11).unwrap();
        assert_eq!(
            manager
                .view_for(owner_a)
                .unwrap()
                .diplomacy
                .iter()
                .find(|entry| entry.kingdom_id == kb.id)
                .unwrap()
                .state,
            DiplomacyState::Trade
        );
        manager.declare_war(owner_a, kb.id, 12).unwrap();
        assert_eq!(
            manager
                .view_for(owner_a)
                .unwrap()
                .diplomacy
                .iter()
                .find(|entry| entry.kingdom_id == kb.id)
                .unwrap()
                .state,
            DiplomacyState::War
        );
        manager.make_peace(owner_a, 13).unwrap();
        assert!(
            matches!(
                manager
                    .view_for(owner_a)
                    .unwrap()
                    .diplomacy
                    .iter()
                    .find(|entry| entry.kingdom_id == kb.id)
                    .unwrap()
                    .state,
                DiplomacyState::Peace | DiplomacyState::Trade
            )
        );
        {
            let kingdom = manager.kingdom_by_id_mut(ka.id).unwrap();
            kingdom.farms.push(Vec3::new(1, 1, 64));
            kingdom.villagers = 1;
        }
        manager.process_day(14);
        assert!(manager.kingdom_of(owner_a).unwrap().ledger.iter().any(|entry| entry.day == 14));
        let view = manager.view_for(owner_a).unwrap();
        assert!(view.ledger.iter().any(|entry| entry.day == 14 && entry.coins_in > 0));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ruler_can_appoint_a_noble_to_a_district() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let kingdom = manager
            .found_kingdom(ruler, "Ruler".to_string(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        let district_id = kingdom.districts[0].id;
        let target = Uuid::new_v4();
        let before = manager.kingdom_by_id(kingdom.id).unwrap().total_kingdom_coins();
        let noble = manager
            .appoint_noble(ruler, district_id, target, "Lady Mara", NobleRank::Baron)
            .unwrap();
        assert_eq!(noble.id, target);
        assert_eq!(noble.name, "Lady Mara");
        assert_eq!(noble.rank, NobleRank::Baron);
        let updated = manager.kingdom_by_id(kingdom.id).unwrap();
        assert_eq!(updated.districts[0].owner, Some(target));
        assert!(updated.nobles.iter().any(|noble| noble.id == target));
        assert_eq!(updated.nobles.len(), 1);
        assert_eq!(updated.total_kingdom_coins(), before);
        let stranger = Uuid::new_v4();
        assert_eq!(
            manager.appoint_noble(stranger, district_id, Uuid::new_v4(), "X", NobleRank::Baron),
            Err(ClaimError::NoKingdom)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ruler_can_promote_a_noble() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let kingdom = manager
            .found_kingdom(ruler, "Ruler".to_string(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        let district_id = kingdom.districts[0].id;
        let target = Uuid::new_v4();
        manager
            .appoint_noble(ruler, district_id, target, "Lord A", NobleRank::CourtAdvisor)
            .unwrap();
        assert_eq!(
            manager.promote_noble(ruler, target),
            Ok(NobleRank::GuildMaster)
        );
        assert_eq!(
            manager
                .kingdom_by_id(kingdom.id)
                .unwrap()
                .nobles
                .iter()
                .find(|noble| noble.id == target)
                .unwrap()
                .rank,
            NobleRank::GuildMaster
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ruler_can_demote_a_noble() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let kingdom = manager
            .found_kingdom(ruler, "Ruler".to_string(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        let district_id = kingdom.districts[0].id;
        let target = Uuid::new_v4();
        manager
            .appoint_noble(ruler, district_id, target, "Lord B", NobleRank::Baron)
            .unwrap();
        assert_eq!(manager.demote_noble(ruler, target), Ok(NobleRank::Steward));
        assert_eq!(
            manager
                .kingdom_by_id(kingdom.id)
                .unwrap()
                .nobles
                .iter()
                .find(|noble| noble.id == target)
                .unwrap()
                .rank,
            NobleRank::Steward
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ruler_can_strip_a_noble_and_coins_return_to_treasury() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let kingdom = manager
            .found_kingdom(ruler, "Ruler".to_string(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        let district_id = kingdom.districts[0].id;
        let target = Uuid::new_v4();
        manager
            .appoint_noble(ruler, district_id, target, "Lord C", NobleRank::Baron)
            .unwrap();
        {
            let kingdom = manager.kingdom_by_id_mut(kingdom.id).unwrap();
            kingdom.treasury = 100;
            kingdom.nobles[0].coins = 50;
        }
        let before = manager.kingdom_by_id(kingdom.id).unwrap().total_kingdom_coins();
        let removed = manager.strip_noble(ruler, target).unwrap();
        assert_eq!(removed.id, target);
        let kingdom_after = manager.kingdom_by_id(kingdom.id).unwrap();
        assert!(kingdom_after.nobles.is_empty());
        assert_eq!(kingdom_after.districts[0].owner, None);
        assert_eq!(kingdom_after.treasury, 150);
        assert_eq!(kingdom_after.total_kingdom_coins(), before);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ruler_can_grant_a_noble_title() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let kingdom = manager
            .found_kingdom(ruler, "Ruler".to_string(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        let district_id = kingdom.districts[0].id;
        let target = Uuid::new_v4();
        manager
            .appoint_noble(ruler, district_id, target, "Lord D", NobleRank::Baron)
            .unwrap();
        assert_eq!(
            manager.grant_noble_title(ruler, target, "Warden of the North"),
            Ok("Warden of the North".to_string())
        );
        assert_eq!(
            manager
                .kingdom_by_id(kingdom.id)
                .unwrap()
                .nobles
                .iter()
                .find(|noble| noble.id == target)
                .unwrap()
                .title,
            "Warden of the North"
        );
        assert_eq!(
            manager.grant_noble_title(ruler, target, "  "),
            Err(ClaimError::InvalidTitle)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn low_loyalty_district_changes_hands_and_conserves_coins() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler_a = Uuid::new_v4();
        let ruler_b = Uuid::new_v4();
        let kingdom_a = manager
            .found_kingdom(ruler_a, "A".to_string(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        let kingdom_b = manager
            .found_kingdom(ruler_b, "B".to_string(), Vec3::new(120, 0, 64), 24, 0)
            .unwrap();
        let noble = Noble {
            id: Uuid::new_v4(),
            name: "Lord Rebel".to_string(),
            rank: NobleRank::Baron,
            district_id: 2,
            traits: common::nobility::NobleTraits::default(),
            title: String::new(),
            coins: 77,
            retinue: Default::default(),
            last_crime_day: None,
            corrupt_calm_days: 0,
        };
        {
            let kingdom = manager.kingdom_by_id_mut(kingdom_a.id).unwrap();
            let mut district = District::new(2, "North March".to_string(), Vec3::new(30, 0, 64), 16);
            district.owner = Some(noble.id);
            district.population = 30;
            district.tax_rate = 15;
            district.loyalty = 1;
            kingdom.districts.push(district);
            kingdom.nobles.push(noble.clone());
            kingdom.treasury = 100;
        }
        manager.kingdom_by_id_mut(kingdom_b.id).unwrap().treasury = 200;
        let total_coins = |manager: &KingdomManager| -> u64 {
            manager
                .kingdoms()
                .iter()
                .map(Kingdom::total_kingdom_coins)
                .sum()
        };
        let before = total_coins(&manager);
        manager.process_day(1);
        let a_after = manager.kingdom_by_id(kingdom_a.id).unwrap();
        let b_after = manager.kingdom_by_id(kingdom_b.id).unwrap();
        assert!(!a_after.districts.iter().any(|d| d.name == "North March"));
        let moved = b_after
            .districts
            .iter()
            .find(|d| d.name == "North March")
            .expect("low-loyalty district must defect to the other kingdom");
        assert_eq!(moved.owner, Some(noble.id));
        assert!(!moved.rebelling);
        assert!(moved.loyalty >= 35);
        assert!(
            b_after
                .nobles
                .iter()
                .any(|n| n.id == noble.id && n.coins + n.retinue.upkeep_coins() >= 77),
            "moved noble must keep their coins after retinue upkeep: {:?}",
            b_after.nobles
        );
        assert_eq!(total_coins(&manager), before, "coins must stay conserved across kingdoms");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ninety_day_district_run_keeps_numbers_and_save_reload() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler_a = Uuid::new_v4();
        let ruler_b = Uuid::new_v4();
        let kingdom_a = manager
            .found_kingdom(ruler_a, "A".to_string(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        let kingdom_b = manager
            .found_kingdom(ruler_b, "B".to_string(), Vec3::new(120, 0, 64), 24, 0)
            .unwrap();
        for (kingdom_id, base_x) in [(kingdom_a.id, 0), (kingdom_b.id, 120)] {
            let kingdom = manager.kingdom_by_id_mut(kingdom_id).unwrap();
            kingdom.capital = Some(Vec3::new(base_x, 0, 64));
            kingdom.villagers = 20;
            for i in 0..6 {
                kingdom.farms.push(Vec3::new(base_x + i - 2, 3, 64));
            }
            let mut district = District::new(2, "Outer March".to_string(), Vec3::new(base_x + 12, 0, 64), 16);
            let mut noble = Noble::new(
                Uuid::from_u128((base_x as u128 + 999).max(1)),
                "March Lord".to_string(),
                NobleRank::Earl,
                2,
            );
            noble.traits = common::nobility::NobleTraits {
                greedy: true,
                just: false,
                competent: true,
                corrupt: false,
            };
            district.owner = Some(noble.id);
            district.population = 30;
            district.tax_rate = 15;
            district.buildings = vec!["farm".to_string(), "town_hall".to_string()];
            kingdom.districts.push(district);
            kingdom.nobles.push(noble);
        }
        for day in 1..=90 {
            manager.process_day(day);
        }
        let a = manager.kingdom_by_id(kingdom_a.id).unwrap();
        let b = manager.kingdom_by_id(kingdom_b.id).unwrap();
        let all_districts: Vec<_> = a.districts.iter().chain(b.districts.iter()).collect();
        let total_pop: u32 = all_districts.iter().map(|d| d.population).sum();
        let total_prod: u64 = all_districts.iter().map(|d| d.production).sum();
        let total_tax: u64 = all_districts.iter().map(|d| d.tax_income).sum();
        let avg_happy: i64 = all_districts.iter().map(|d| d.happiness as i64).sum::<i64>() / all_districts.len().max(1) as i64;
        let avg_loyalty: i64 = all_districts.iter().map(|d| d.loyalty as i64).sum::<i64>() / all_districts.len().max(1) as i64;
        let total_crime: i32 = all_districts.iter().map(|d| d.crime).sum();
        let noble_coins: u64 = a.nobles.iter().chain(b.nobles.iter()).map(|n| n.coins).sum();
        let retinue_paid = a.retinue_paid + b.retinue_paid;
        let treasury = a.treasury + b.treasury;
        println!(
            "NINETY_DAY_DISTRICTS districts={} pop={} production={} tax_income={} avg_happiness={} avg_loyalty={} crime={} treasury={} noble_coins={} retinue_paid={} total_coins={}",
            all_districts.len(), total_pop, total_prod, total_tax, avg_happy, avg_loyalty, total_crime, treasury, noble_coins, retinue_paid, treasury + noble_coins + retinue_paid
        );
        assert_eq!(all_districts.len(), 4);
        assert_eq!(treasury + noble_coins + retinue_paid, a.total_kingdom_coins() + b.total_kingdom_coins());
        assert!(total_prod > 0 && total_tax > 0);
        let map = manager.district_map_views();
        assert_eq!(map.len(), 4);
        assert!(map.iter().all(|d| d.owner.is_some() && !d.owner_name.is_empty() && !d.buildings.is_empty()));
        let reloaded = manager_at(&dir);
        let a2 = reloaded.kingdom_by_id(kingdom_a.id).unwrap();
        assert_eq!(a2.districts.len(), a.districts.len());
        assert_eq!(a2.nobles.len(), a.nobles.len());
        assert_eq!(a2.nobles[0].coins, a.nobles[0].coins);
        assert_eq!(a2.districts[0].loyalty, a.districts[0].loyalty);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn noble_retinue_upkeep_and_castle_show_in_map_and_unpaid_loyalty_falls() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let kingdom = manager
            .found_kingdom(ruler, "Ruler".to_string(), Vec3::new(0, 0, 64), 24, 0)
            .unwrap();
        manager.add_farm(ruler, Vec3::new(2, 0, 64)).unwrap();
        let map = manager.district_map_views();
        let home = map.iter().find(|d| d.district_id == 1).unwrap();
        assert_eq!(home.retinue_size, 4);
        assert!(home.castle_pos.is_some());
        assert!(!home.guild_master.is_empty());
        {
            let kingdom = manager.kingdom_by_id_mut(kingdom.id).unwrap();
            kingdom.nobles[0].coins = 0;
            kingdom.villagers = 20;
            kingdom.districts[0].tax_rate = 0;
            kingdom.districts[0].loyalty = 60;
            kingdom.districts[0].population = 20;
        }
        manager.process_day(1);
        let kingdom = manager.kingdom_by_id(kingdom.id).unwrap();
        assert_eq!(kingdom.nobles[0].retinue.upkeep_coins(), 1);
        assert!(kingdom.nobles[0].retinue.unpaid_days >= 1);
        assert!(kingdom.nobles[0].retinue.resentment >= 10);
        assert!(kingdom.districts[0].loyalty < 60);
        let reloaded = manager_at(&dir);
        assert_eq!(
            reloaded.kingdom_by_id(kingdom.id).unwrap().nobles[0].retinue.size(),
            4
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn crime_event_raises_crime_guard_responds_and_jail_term_is_fined() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let kingdom = manager
            .found_kingdom(ruler, "Ruler".to_string(), Vec3::new(0, 0, 64), 24, 1)
            .unwrap();
        let before_crime = manager.kingdom_by_id(kingdom.id).unwrap().districts[0].crime;
        let report = manager
            .report_crime(ruler, 1, CrimeKind::Theft, "Bram", 1)
            .unwrap();
        assert!(report.crime_after > before_crime);
        assert!(report.guard_responded);
        assert!(report.guards_sent > 0);
        assert_eq!(report.jail_days, CrimeKind::Theft.base_jail_days());
        let jail_id = report.jail_id.expect("guard jails the offender");
        {
            let kingdom = manager.kingdom_by_id(kingdom.id).unwrap();
            assert_eq!(kingdom.jails.len(), 1);
            assert_eq!(kingdom.jails[0].days_remaining, 2);
            assert_eq!(kingdom.jails[0].offender_name, "Bram");
        }
        let treasury_before = manager.kingdom_by_id(kingdom.id).unwrap().treasury;
        let court = manager
            .hold_court(ruler, jail_id, CourtDecision::Fine, 1)
            .unwrap();
        assert!(court.released);
        assert!(court.fine_paid > 0);
        {
            let kingdom = manager.kingdom_by_id(kingdom.id).unwrap();
            assert!(kingdom.jails.is_empty());
            assert_eq!(kingdom.treasury, treasury_before + court.fine_paid);
        }
        // Court release also frees an offender.
        let second = manager
            .report_crime(ruler, 1, CrimeKind::Assault, "Tess", 2)
            .unwrap();
        let second_id = second.jail_id.unwrap();
        assert_eq!(second.jail_days, CrimeKind::Assault.base_jail_days());
        let release = manager
            .hold_court(ruler, second_id, CourtDecision::Release, 2)
            .unwrap();
        assert!(release.released);
        assert_eq!(release.fine_paid, 0);
        assert!(manager.kingdom_by_id(kingdom.id).unwrap().jails.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn guilds_have_master_dues_and_price_effect() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let kingdom = manager
            .found_kingdom(ruler, "Ruler".to_string(), Vec3::new(0, 0, 64), 24, 1)
            .unwrap();
        manager.add_farm(ruler, Vec3::new(2, 0, 64)).unwrap();
        {
            let kingdom = manager.kingdom_by_id_mut(kingdom.id).unwrap();
            kingdom.villagers = 40;
            kingdom.districts[0].population = 40;
            kingdom.districts[0].buildings = vec!["town_hall".into(), "farm".into()];
        }
        let guild = manager.set_guild_dues(ruler, GuildTrade::Smiths, 8).unwrap();
        assert_eq!(guild.dues_percent, 8);
        assert_eq!(guild.price_effect_percent, -8);
        assert_eq!(guild.price_percent(), 92);
        manager.process_day(2);
        let kingdom = manager.kingdom_by_id(kingdom.id).unwrap();
        let smiths = kingdom.guilds.iter().find(|g| g.trade == GuildTrade::Smiths).unwrap();
        assert!(!smiths.master_name.is_empty());
        assert_eq!(smiths.price_effect_percent, -8);
        assert!(smiths.dues_collected > 0);
        let view = manager.view_for(ruler).unwrap();
        assert_eq!(view.guilds.len(), 3);
        assert!(view.guilds.iter().all(|g| !g.master_name.is_empty()));
        let reloaded = manager_at(&dir);
        let smiths2 = reloaded
            .kingdom_by_id(kingdom.id)
            .unwrap()
            .guilds
            .iter()
            .find(|g| g.trade == GuildTrade::Smiths)
            .unwrap();
        assert_eq!(smiths2.master_name, smiths.master_name);
        assert_eq!(smiths2.price_effect_percent, -8);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn trade_pact_opens_route_with_toll_and_broken_pact_stops_it() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        manager
            .found_kingdom(a, "Alice".to_string(), Vec3::new(0, 0, 64), 24, 10)
            .unwrap();
        let kb = manager
            .found_kingdom(b, "Bob".to_string(), Vec3::new(100, 0, 64), 24, 10)
            .unwrap();
        let ka = manager.kingdom_of(a).unwrap().clone();
        manager.add_town_hall(a, Vec3::new(2, 0, 64), 10).unwrap();
        manager.add_town_hall(b, Vec3::new(102, 0, 64), 10).unwrap();
        let offer = manager.offer_trade_pact(a, kb.id, 10).unwrap();
        let pact = manager.accept_trade_pact(b, offer.id, 10).unwrap();
        assert_eq!(pact.toll_coins, 5);
        assert_eq!(manager.view_for(a).unwrap().trade_pacts[0].toll_coins, 5);
        manager.process_day(11);
        assert!(manager.active_caravans().is_empty());
        manager.process_day(12);
        assert_eq!(manager.active_caravans().len(), 1);
        assert_eq!(manager.take_pending_caravan_spawns().len(), 1);
        // Breaking the pact stops the active route and pending spawn.
        manager.cancel_trade_pact(b, pact.id).unwrap();
        assert!(manager.trade_pacts().is_empty());
        assert!(manager.active_caravans().is_empty());
        assert!(manager.take_pending_caravan_spawns().is_empty());
        manager.process_day(14);
        assert!(manager.active_caravans().is_empty(), "broken pact must not reopen the route");
        let _ = (ka, fs::remove_dir_all(&dir));
    }

    #[test]
    fn round6_world_structures_festival_blocks_and_crime_are_real() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let kingdom = manager
            .found_kingdom(ruler, "Ruler".to_string(), Vec3::new(0, 0, 64), 12, 1)
            .unwrap();
        manager.process_day(1);
        let structure_changes = manager.take_world_block_changes();
        assert!(
            structure_changes.len() > 120,
            "castle and jail must place many real blocks, got {}",
            structure_changes.len()
        );
        let district = manager.kingdom_by_id(kingdom.id).unwrap().districts[0].clone();
        let castle = district.castle_pos.unwrap();
        let jail = common::nobility::jail_position(district.center, district.radius.max(1));
        assert!(structure_changes.iter().any(|(pos, _)| *pos == castle + Vec3::new(0, -4, 2)) == false,
            "south doorway must stay open for walking inside");
        assert!(structure_changes.iter().any(|(pos, _)| *pos == castle + Vec3::new(0, 0, 1)) == false,
            "castle interior must stay hollow and walkable");
        assert!(structure_changes.iter().any(|(pos, _)| pos.x >= jail.x - 2 && pos.x <= jail.x + 2 && pos.y >= jail.y - 2 && pos.y <= jail.y + 2 && pos.z == jail.z),
            "jail cell must be a real block structure");
        assert!(structure_changes.iter().any(|(pos, _)| *pos == jail + Vec3::new(0, -2, 1)) == false,
            "jail doorway must stay open");
        // A noble-paid festival adds real town-square decoration blocks.
        manager.kingdom_by_id_mut(kingdom.id).unwrap().nobles[0].coins = 100;
        manager.hold_noble_festival(ruler, 1, 2).unwrap();
        manager.queue_world_structures(2);
        let festival_changes = manager.take_world_block_changes();
        assert!(!festival_changes.is_empty(), "festival must place real decoration blocks");
        assert!(
            festival_changes.iter().all(|(pos, _)| (*pos != district.center + Vec3::new(0, 0, 1))),
            "festival square center stays open for villagers to gather"
        );
        // Overworld crime rises at once and corrupt noble changes district output.
        let crime_report = manager
            .report_overworld_crime(
                district.center.map(|e| e as f32) + Vec3::new(0.5, 0.5, 1.0),
                CrimeKind::Theft,
                "Tester",
                Some(ruler),
                2,
            )
            .expect("overworld crime must be reported");
        assert!(crime_report.crime_after >= CrimeKind::Theft.crime_raise());
        assert!(crime_report.jail_id.is_some(), "guard must jail the offender");
        let jail_id = crime_report.jail_id.unwrap();
        let jail_term = manager.kingdom_by_id(kingdom.id).unwrap().jails[0].clone();
        assert_eq!(jail_term.id, jail_id);
        assert!(jail_term.offender_pos.is_some() && jail_term.jail_pos.is_some());
        assert!(manager.view_for(ruler).unwrap().jails.iter().any(|jail| jail.id == jail_id));
        manager.hold_court(ruler, jail_id, CourtDecision::Fine, 2).unwrap();
        assert!(manager.kingdom_by_id(kingdom.id).unwrap().jails.is_empty());
        // Corrupt noble test: compare two identical kingdoms across one day.
        let dir2 = temp_data_dir();
        let mut base = manager_at(&dir2);
        let ruler2 = Uuid::new_v4();
        let kingdom2 = base
                .found_kingdom(ruler2, "Ruler".to_string(), Vec3::new(0, 0, 64), 12, 1)
                .unwrap();
        {
            let kingdom = base.kingdom_by_id_mut(kingdom2.id).unwrap();
            kingdom.villagers = 20;
            for i in 0..4 {
                kingdom.farms.push(Vec3::new(i - 2, 3, 64));
            }
        }
        base.process_day(1);
        {
            let kingdom = base.kingdom_by_id_mut(kingdom2.id).unwrap();
            kingdom.nobles[0].traits = common::nobility::NobleTraits::default();
            kingdom.districts[0].work_priority = WorkPriority::Balanced;
        }
        let dir3 = temp_data_dir();
        let mut corrupt = manager_at(&dir3);
        let ruler3 = Uuid::new_v4();
        let kingdom3 = corrupt
                .found_kingdom(ruler3, "Ruler".to_string(), Vec3::new(0, 0, 64), 12, 1)
                .unwrap();
        {
            let kingdom = corrupt.kingdom_by_id_mut(kingdom3.id).unwrap();
            kingdom.villagers = 20;
            for i in 0..4 {
                kingdom.farms.push(Vec3::new(i - 2, 3, 64));
            }
        }
        corrupt.process_day(1);
        {
            let kingdom = corrupt.kingdom_by_id_mut(kingdom3.id).unwrap();
            kingdom.nobles[0].traits = common::nobility::NobleTraits::default();
            kingdom.districts[0].work_priority = WorkPriority::Balanced;
        }
        let crime_before = corrupt.kingdom_by_id(kingdom3.id).unwrap().districts[0].crime;
        let crime_after = corrupt
            .corrupt_district(Vec3::new(0.5, 0.5, 65.0), 2)
            .expect("corrupt district");
        assert!(crime_after > crime_before as u32);
        base.process_day(2);
        corrupt.process_day(2);
        let baseline = base.view_for(ruler2).unwrap();
        let changed = corrupt.view_for(ruler3).unwrap();
        let b = baseline.districts.iter().find(|d| d.district_id == 1).unwrap();
        let c = changed.districts.iter().find(|d| d.district_id == 1).unwrap();
        println!(
            "ROUND6_CORRUPT production {} -> {} tax {} -> {} crime {} -> {} retinue {}",
            b.production, c.production, b.tax_income, c.tax_income, b.crime, c.crime, c.retinue_size
        );
        assert!(c.production < b.production, "corrupt noble must lower district production");
        assert!(c.tax_income <= b.tax_income, "corrupt noble must not raise tax income");
        assert!(c.crime > b.crime, "corrupt noble must raise crime");
        let _ = (kingdom2, kingdom3, kingdom);
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&dir2);
        let _ = fs::remove_dir_all(&dir3);
    }

    #[test]
    fn round6_bind_methods_pay_guild_pact_conserve_and_update() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let other = Uuid::new_v4();
        let k = manager
            .found_kingdom(ruler, "Alpha".to_string(), Vec3::new(0, 0, 64), 12, 1)
            .unwrap();
        let k2 = manager
            .found_kingdom(other, "Beta".to_string(), Vec3::new(120, 0, 64), 12, 1)
            .unwrap();
        manager.kingdom_by_id_mut(k.id).unwrap().treasury = 50;
        let total_coins = |manager: &KingdomManager| -> u64 {
            manager
                .kingdoms()
                .iter()
                .map(|kingdom| kingdom.total_kingdom_coins())
                .sum()
        };
        let before = total_coins(&manager);
        let noble = manager.pay_noble(ruler, 1, 20).unwrap();
        assert!(noble.coins >= 20);
        assert_eq!(total_coins(&manager), before, "paying a noble keeps coins conserved");
        let guild = manager.invite_guild(ruler, GuildTrade::Smiths, "Master Smith").unwrap();
        assert_eq!(guild.master_name, "Master Smith");
        assert!(manager.view_for(ruler).unwrap().guilds.iter().any(|g| g.master_name == "Master Smith"));
        let pact = manager.sign_trade_pact(ruler, k2.id, 2).unwrap();
        assert!(manager.view_for(ruler).unwrap().trade_pacts.iter().any(|p| p.pact_id == pact.id));
        let broken = manager.cancel_trade_pact(ruler, pact.id).unwrap();
        assert_eq!(broken.id, pact.id);
        assert!(manager.view_for(ruler).unwrap().trade_pacts.iter().all(|p| p.pact_id != pact.id));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn noble_paid_festival_adds_decorations_market_bonus_and_map_data() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let kingdom = manager
            .found_kingdom(ruler, "Ruler".to_string(), Vec3::new(0, 0, 64), 24, 1)
            .unwrap();
        manager.process_day(4);
        {
            let kingdom = manager.kingdom_by_id_mut(kingdom.id).unwrap();
            kingdom.nobles[0].coins = 100;
            kingdom.districts[0].loyalty = 55;
            kingdom.districts[0].happiness = 50;
        }
        let report = manager.hold_noble_festival(ruler, 1, 5).unwrap();
        assert_eq!(report.cost_coins, FESTIVAL_COST_COINS);
        {
            let kingdom = manager.kingdom_by_id(kingdom.id).unwrap();
            assert_eq!(kingdom.nobles[0].coins, 70);
            let festival = kingdom.active_festival(5).unwrap();
            assert!(festival.decorations);
            assert_eq!(festival.market_bonus_percent, FESTIVAL_MARKET_BONUS_PERCENT);
            assert_eq!(festival.stall_bonus_percent, FESTIVAL_STALL_BONUS_PERCENT);
            assert_eq!(festival.music_pos, Some(kingdom.districts[0].center));
            assert!(kingdom.districts[0].happiness > 50);
        }
        manager.process_day(5);
        let kingdom = manager.kingdom_by_id(kingdom.id).unwrap();
        // Market +25% and festival stalls +10% give a 135% shop multiplier.
        assert_eq!(kingdom.shop_sales_multiplier_percent(&manager.config), 135);
        assert_eq!(kingdom.festival_stall_bonus_percent, FESTIVAL_STALL_BONUS_PERCENT);
        let map = manager.district_map_views();
        let home = map.iter().find(|d| d.district_id == 1).unwrap();
        assert_eq!(home.active_festival.as_ref().map(|f| f.day), Some(5));
        let reloaded = manager_at(&dir);
        assert!(reloaded
            .kingdom_by_id(kingdom.id)
            .unwrap()
            .festivals
            .iter()
            .any(|festival| festival.day == 5 && festival.decorations));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn round7_festival_trade_bonus_numbers_and_banners_come_and_go() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let kingdom = manager
            .found_kingdom(ruler, "Ruler".to_string(), Vec3::new(0, 0, 64), 12, 1)
            .unwrap();
        manager.process_day(1);
        let _ = manager.take_world_block_changes();
        let center = manager.kingdom_by_id(kingdom.id).unwrap().districts[0].center;
        let normal_multiplier = manager
            .kingdom_by_id(kingdom.id)
            .unwrap()
            .shop_sales_multiplier_percent(&manager.config);
        assert_eq!(normal_multiplier, 100, "no bonus outside a festival");
        assert_eq!(FESTIVAL_MARKET_BONUS_PERCENT, 25);
        assert_eq!(FESTIVAL_STALL_BONUS_PERCENT, 10);
        {
            let kingdom = manager.kingdom_by_id_mut(kingdom.id).unwrap();
            kingdom.nobles[0].coins = 100;
        }
        manager.hold_noble_festival(ruler, 1, 2).unwrap();
        let notices = manager.take_war_notices();
        assert!(
            notices.iter().any(|notice| {
                matches!(&notice.content, Content::Plain(text) if text.contains("Town crier") && text.contains("festival"))
            }),
            "town crier announces the festival"
        );
        manager.process_day(2);
        {
            let kingdom = manager.kingdom_by_id(kingdom.id).unwrap();
            let festival = kingdom.active_festival(2).unwrap();
            assert_eq!(festival.stall_bonus_percent, 10);
            assert_eq!(festival.music_pos, Some(center));
            assert_eq!(kingdom.festival_stall_bonus_percent, 10);
            assert_eq!(
                kingdom.shop_sales_multiplier_percent(&manager.config),
                100 + FESTIVAL_MARKET_BONUS_PERCENT + FESTIVAL_STALL_BONUS_PERCENT,
                "festival day gives 25% market and 10% stall bonus for 135%"
            );
        }
        let placed = manager.take_world_block_changes();
        let festival_blocks = common::nobility::festival_blocks(center);
        assert!(!festival_blocks.is_empty());
        assert!(
            festival_blocks
                .iter()
                .all(|(pos, block)| placed.iter().any(|(p, b)| p == pos && b == block)),
            "banners, stalls, posts and bunting appear on the festival day"
        );
        // The day after, the festival ends: multiplier returns to 100 and the
        // festival blocks return to air so banners come and go.
        manager.process_day(3);
        {
            let kingdom = manager.kingdom_by_id(kingdom.id).unwrap();
            assert_eq!(kingdom.shop_sales_multiplier_percent(&manager.config), 100);
            assert_eq!(kingdom.festival_stall_bonus_percent, 0);
            assert!(kingdom.active_festival(3).is_none());
        }
        let removed = manager.take_world_block_changes();
        assert!(
            festival_blocks
                .iter()
                .all(|(pos, _)| removed
                    .iter()
                    .any(|(p, b)| p == pos && *b == common::terrain::Block::empty())),
            "festival blocks are removed after the festival"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn round7_district_feud_drops_production_ends_and_survives_reload() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let kingdom = manager
            .found_kingdom(ruler, "Ruler".to_string(), Vec3::new(0, 0, 64), 24, 1)
            .unwrap();
        manager.process_day(1);
        {
            let kingdom = manager.kingdom_by_id_mut(kingdom.id).unwrap();
            kingdom.villagers = 100;
            kingdom.districts[0].population = 100;
            kingdom.districts[0].tax_rate = 10;
            let mut second = District::new(2, "Riverside".to_string(), Vec3::new(80, 40, 64), 16);
            second.population = 100;
            second.tax_rate = 10;
            let noble = Noble::new(
                Uuid::new_v4(),
                "Lord Riverside".to_string(),
                NobleRank::Baron,
                2,
            );
            second.owner = Some(noble.id);
            kingdom.districts.push(second);
            kingdom.nobles.push(noble);
        }
        manager.process_day(2);
        let (base_a, base_b) = {
            let kingdom = manager.kingdom_by_id(kingdom.id).unwrap();
            (
                kingdom.districts[0].production,
                kingdom.districts[1].production,
            )
        };
        assert!(base_a > 0 && base_b > 0);
        let total_coins = |manager: &KingdomManager| -> u64 {
            manager
                .kingdoms()
                .iter()
                .map(|kingdom| kingdom.total_kingdom_coins())
                .sum()
        };
        let feud = manager.declare_district_feud(ruler, 1, 2, 3).unwrap();
        assert_eq!(feud.ends_day, 3 + FEUD_DURATION_DAYS);
        assert!(manager.declare_district_feud(ruler, 1, 2, 3).is_err());
        assert!(manager.declare_district_feud(ruler, 1, 1, 3).is_err());
        let notices = manager.take_war_notices();
        assert!(
            notices.iter().any(|notice| {
                matches!(&notice.content, Content::Plain(text) if text.contains("Town crier") && text.contains("feud"))
            }),
            "town crier announces the feud"
        );
        manager.process_day(3);
        {
            let kingdom = manager.kingdom_by_id(kingdom.id).unwrap();
            assert_eq!(
                kingdom.districts[0].production,
                base_a * u64::from(common::nobility::FEUD_PRODUCTION_PERCENT) / 100,
                "district A production drops to 80%"
            );
            assert_eq!(
                kingdom.districts[1].production,
                base_b * u64::from(common::nobility::FEUD_PRODUCTION_PERCENT) / 100,
                "district B production drops to 80%"
            );
        }
        let views = manager.district_map_views();
        assert!(views.iter().filter(|d| d.in_feud).count() == 2, "both districts show in feud");
        // Save and reload keep the feud active.
        let reloaded = manager_at(&dir);
        {
            let kingdom = reloaded.kingdom_by_id(kingdom.id).unwrap();
            assert!(kingdom.feuds.iter().any(|f| f.id == feud.id && f.active(3)));
        }
        // Paid peace costs 40 coins from the treasury, goes to the two nobles
        // and keeps coins conserved. Production returns to normal.
        manager.kingdom_by_id_mut(kingdom.id).unwrap().treasury = 100;
        let before = total_coins(&manager);
        let treasury_before = manager.kingdom_by_id(kingdom.id).unwrap().treasury;
        let noble_coins_before: u64 = manager
            .kingdom_by_id(kingdom.id)
            .unwrap()
            .nobles
            .iter()
            .map(|noble| noble.coins)
            .sum();
        let peace = manager.pay_feud_peace(ruler, feud.id, 4).unwrap();
        assert_eq!(peace.cost_coins, FEUD_PEACE_COST_COINS);
        assert_eq!(FEUD_PEACE_COST_COINS, 40);
        {
            let kingdom = manager.kingdom_by_id(kingdom.id).unwrap();
            assert!(kingdom.feuds.is_empty());
            assert_eq!(kingdom.treasury, treasury_before - FEUD_PEACE_COST_COINS);
            let noble_coins_after: u64 = kingdom.nobles.iter().map(|noble| noble.coins).sum();
            assert_eq!(noble_coins_after, noble_coins_before + FEUD_PEACE_COST_COINS);
        }
        assert_eq!(total_coins(&manager), before, "paid peace conserves coins");
        manager.process_day(4);
        {
            let kingdom = manager.kingdom_by_id(kingdom.id).unwrap();
            assert_eq!(kingdom.districts[0].production, base_a, "production recovers after peace");
            assert_eq!(kingdom.districts[1].production, base_b, "production recovers after peace");
        }
        // A festival in either district ends a feud.
        let feud = manager.declare_district_feud(ruler, 1, 2, 5).unwrap();
        manager.kingdom_by_id_mut(kingdom.id).unwrap().nobles[0].coins = 100;
        manager.hold_noble_festival(ruler, 1, 5).unwrap();
        {
            let kingdom = manager.kingdom_by_id(kingdom.id).unwrap();
            assert!(!kingdom.feuds.iter().any(|f| f.id == feud.id), "festival ends the feud");
        }
        // A feud lasts 14 days and then ends by itself.
        let feud = manager.declare_district_feud(ruler, 1, 2, 6).unwrap();
        assert_eq!(feud.ends_day, 20);
        manager.process_day(6);
        assert!(
            manager
                .kingdom_by_id(kingdom.id)
                .unwrap()
                .feuds
                .iter()
                .any(|f| f.id == feud.id)
        );
        manager.process_day(20);
        assert!(
            manager
                .kingdom_by_id(kingdom.id)
                .unwrap()
                .feuds
                .is_empty(),
            "feud ends after 14 days"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn round7_crime_crier_corrupt_sign_and_seven_day_recovery() {
        let dir = temp_data_dir();
        let mut manager = manager_at(&dir);
        let ruler = Uuid::new_v4();
        let kingdom = manager
            .found_kingdom(ruler, "Ruler".to_string(), Vec3::new(0, 0, 64), 12, 1)
            .unwrap();
        manager.process_day(1);
        manager.kingdom_by_id_mut(kingdom.id).unwrap().nobles[0].retinue.guards = 4;
        let _ = manager.take_war_notices();
        let report = manager
            .report_crime(ruler, 1, CrimeKind::Theft, "Bram", 2)
            .unwrap();
        assert!(report.jail_id.is_some());
        let notices = manager.take_war_notices();
        assert!(
            notices.iter().any(|notice| {
                matches!(&notice.content, Content::Plain(text) if text.contains("Town crier") && text.contains("Bram") && text.contains("jailed"))
            }),
            "town crier announces a jailed offender"
        );
        let crime = manager
            .corrupt_district(Vec3::new(0.5, 0.5, 65.0), 3)
            .expect("corrupt district");
        assert!(crime > 0);
        assert!(
            manager
                .district_map_views()
                .iter()
                .any(|d| d.district_id == 1 && d.noble_corrupt),
            "corrupt noble shows a sign on the Kingdom page"
        );
        // Six calm days: still corrupt.
        for day in 4..=9 {
            manager.process_day(day);
            assert!(
                manager
                    .kingdom_by_id(kingdom.id)
                    .unwrap()
                    .nobles[0]
                    .is_corrupt(),
                "noble stays corrupt on day {day}"
            );
        }
        // Seventh calm day: the corrupt trait clears.
        manager.process_day(10);
        assert!(
            !manager
                .kingdom_by_id(kingdom.id)
                .unwrap()
                .nobles[0]
                .is_corrupt(),
            "noble recovers after 7 calm days"
        );
        assert!(
            manager
                .district_map_views()
                .iter()
                .all(|d| !d.noble_corrupt),
            "corrupt sign is gone after recovery"
        );
        // Jailing a noble adds a jail term and a town crier line.
        let _ = manager.take_war_notices();
        let term = manager.jail_noble(ruler, 1, 3, 11).unwrap();
        assert_eq!(term.days_remaining, 3);
        assert!(
            manager
                .kingdom_by_id(kingdom.id)
                .unwrap()
                .jails
                .iter()
                .any(|jail| jail.id == term.id)
        );
        let notices = manager.take_war_notices();
        assert!(
            notices.iter().any(|notice| {
                matches!(&notice.content, Content::Plain(text) if text.contains("Town crier") && text.contains("Noble") && text.contains("jailed for 3 days"))
            }),
            "town crier announces a jailed noble"
        );
        let reloaded = manager_at(&dir);
        assert!(
            reloaded
                .kingdom_by_id(kingdom.id)
                .unwrap()
                .jails
                .iter()
                .any(|jail| jail.id == term.id),
            "jail term survives reload"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
