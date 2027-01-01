//! Kingdom navies, pirates, boarding actions and night-sea encounters.
//!
//! This module contains the shared data and pure rules for sailing ships,
//! kingdom fleets, pirates, boarding combat and the night-sea NPCs. The server
//! owns a [`NavyState`] and turns its pending spawns into real NPCs and items.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vek::Vec2;

use crate::kingdom::{Kingdom, TownBuildingKind};

/// Block item used as the shipyard crafting station.
pub const SHIPYARD_BLOCK_ITEM: &str = "common.items.blocks.shipyard";
/// Unique relic dropped by the Pirate King.
pub const CREW_RELIC_ITEM: &str = "common.items.navy.crew_relic";
/// Ghost ship drop.
pub const GHOST_SAILS_ITEM: &str = "common.items.navy.ghost_sails";
/// Mermaid drop.
pub const MERMAID_PEARL_ITEM: &str = "common.items.navy.mermaid_pearl";
/// Sea serpent drop.
pub const SERPENT_FANG_ITEM: &str = "common.items.navy.serpent_fang";

/// Maximum distance at which a ship can throw a grapple line.
pub const GRAPPLE_RANGE: f32 = 22.0;
/// Maximum distance at which a boarding party can cross to the other deck.
pub const BOARDING_RANGE: f32 = 7.0;
/// Seconds a sinking ship stays afloat before it leaves floating cargo.
pub const SINK_SECONDS: f32 = 18.0;
/// Successful pirate raids needed to summon the Pirate King.
pub const PIRATE_KING_RAIDS: u32 = 3;
/// Days the seas stay calm after the Pirate King is defeated.
pub const CALM_DAYS: u64 = 7;
/// Radius in which coastal towns can be raided.
pub const COASTAL_RAID_RANGE: f32 = 96.0;
/// Seconds of calm water before a night encounter can roll again.
pub const NIGHT_ENCOUNTER_INTERVAL: f32 = 25.0;
/// Fixed distance a ghost ship keeps from a player it haunts.
pub const GHOST_SHIP_DISTANCE: f32 = 40.0;
/// Pull speed in blocks per second of a mermaid luring a player.
pub const MERMAID_PULL_SPEED: f32 = 1.6;
/// Distance at which a mermaid grabs a lured player.
pub const MERMAID_GRAB_RANGE: f32 = 3.0;
/// Distance a sea serpent follows behind a ship.
pub const SERPENT_FOLLOW_DISTANCE: f32 = 12.0;

/// Kind of sailing ship that can be crafted at a shipyard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShipKind {
    Sloop,
    TradeCog,
    Warship,
}

impl ShipKind {
    pub const ALL: [ShipKind; 3] = [ShipKind::Sloop, ShipKind::TradeCog, ShipKind::Warship];

    pub fn id(self) -> &'static str {
        match self {
            ShipKind::Sloop => "sloop",
            ShipKind::TradeCog => "trade_cog",
            ShipKind::Warship => "warship",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            ShipKind::Sloop => "navy-ship-sloop",
            ShipKind::TradeCog => "navy-ship-trade_cog",
            ShipKind::Warship => "navy-ship-warship",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id)
    }

    /// Hull points of a fresh ship.
    pub fn max_hull(self) -> f32 {
        match self {
            ShipKind::Sloop => 140.0,
            ShipKind::TradeCog => 260.0,
            ShipKind::Warship => 420.0,
        }
    }

    /// Cannons on each broadside.
    pub fn guns(self) -> u32 {
        match self {
            ShipKind::Sloop => 2,
            ShipKind::TradeCog => 2,
            ShipKind::Warship => 8,
        }
    }

    /// Crew slots: one crew member per slot mans a sail line or a gun.
    pub fn crew_slots(self) -> usize {
        match self {
            ShipKind::Sloop => 4,
            ShipKind::TradeCog => 6,
            ShipKind::Warship => 12,
        }
    }

    /// Sail lines that need a crew member: one deckhand per line.
    pub fn rigging_lines(self) -> u32 {
        match self {
            ShipKind::Sloop => 2,
            ShipKind::TradeCog => 3,
            ShipKind::Warship => 5,
        }
    }

    /// Total sail area in square blocks.
    pub fn sail_area(self) -> u32 {
        match self {
            ShipKind::Sloop => 18,
            ShipKind::TradeCog => 30,
            ShipKind::Warship => 48,
        }
    }

    /// Wake foam strength from 0 to 1, shown behind a moving hull.
    pub fn wake_foam(self) -> f32 {
        match self {
            ShipKind::Sloop => 0.5,
            ShipKind::TradeCog => 0.7,
            ShipKind::Warship => 1.0,
        }
    }

    /// Cargo carried by a trade ship.
    pub fn cargo_slots(self) -> usize {
        match self {
            ShipKind::Sloop => 2,
            ShipKind::TradeCog => 8,
            ShipKind::Warship => 3,
        }
    }

    pub fn base_speed(self) -> f32 {
        match self {
            ShipKind::Sloop => 7.5,
            ShipKind::TradeCog => 4.5,
            ShipKind::Warship => 5.5,
        }
    }

    /// Hull dimensions in blocks: (length, beam).
    pub fn dimensions(self) -> (u32, u32) {
        match self {
            ShipKind::Sloop => (9, 3),
            ShipKind::TradeCog => (14, 5),
            ShipKind::Warship => (20, 6),
        }
    }

    pub fn build_seconds(self) -> f32 {
        match self {
            ShipKind::Sloop => 20.0,
            ShipKind::TradeCog => 40.0,
            ShipKind::Warship => 70.0,
        }
    }

    /// Coins paid from the kingdom treasury.
    pub fn build_coins(self) -> u64 {
        match self {
            ShipKind::Sloop => 80,
            ShipKind::TradeCog => 150,
            ShipKind::Warship => 320,
        }
    }

    /// Goods taken from the kingdom storehouse.
    pub fn build_goods(self) -> &'static [(&'static str, u32)] {
        match self {
            ShipKind::Sloop => &[
                ("common.items.log.wood", 12),
                ("common.items.crafting_ing.cloth.linen", 6),
            ],
            ShipKind::TradeCog => &[
                ("common.items.log.wood", 24),
                ("common.items.crafting_ing.cloth.linen", 10),
                ("common.items.mineral.ingot.iron", 4),
            ],
            ShipKind::Warship => &[
                ("common.items.log.wood", 40),
                ("common.items.crafting_ing.cloth.linen", 16),
                ("common.items.mineral.ingot.iron", 16),
            ],
        }
    }
}

/// Sub-commands of the player `/ship` command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShipCommand {
    Build(ShipKind),
    Cancel,
    Patrol(Option<String>),
    Blockade(Option<String>),
    Escort(Option<String>),
    Board(Option<String>),
    Help,
}

pub const SHIP_COMMAND_USAGE: &str = "Use /ship build <sloop|trade_cog|warship>, /ship cancel, /ship patrol, /ship blockade <kingdom>, /ship escort or /ship board.";

/// Parse the arguments after `/ship`. Empty arguments show the usage help.
pub fn parse_ship_command(args: &[String]) -> Result<ShipCommand, String> {
    let Some(action) = args.first() else {
        return Ok(ShipCommand::Help);
    };
    let rest = args.get(1).map(String::as_str).filter(|s| !s.is_empty());
    match action.to_ascii_lowercase().as_str() {
        "help" => Ok(ShipCommand::Help),
        "build" => {
            let Some(kind_arg) = rest else {
                return Err("Which ship? Use /ship build sloop, trade_cog or warship.".to_string());
            };
            let id = kind_arg.to_ascii_lowercase().replace('-', "_").replace(' ', "_");
            let kind = match id.as_str() {
                "tradecog" | "cog" => Some(ShipKind::TradeCog),
                other => ShipKind::from_id(other),
            }
            .ok_or_else(|| {
                format!("Unknown ship '{kind_arg}'. Use sloop, trade_cog or warship.")
            })?;
            Ok(ShipCommand::Build(kind))
        },
        "cancel" => Ok(ShipCommand::Cancel),
        "patrol" => Ok(ShipCommand::Patrol(rest.map(str::to_owned))),
        "blockade" => Ok(ShipCommand::Blockade(rest.map(str::to_owned))),
        "escort" => Ok(ShipCommand::Escort(rest.map(str::to_owned))),
        "board" => Ok(ShipCommand::Board(rest.map(str::to_owned))),
        other => Err(format!(
            "Unknown ship action '{other}'. {SHIP_COMMAND_USAGE}"
        )),
    }
}

/// Who owns a ship.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShipClass {
    Navy,
    Pirate,
    Trade,
    Ghost,
}

/// A crew role. Crew members man the sails and guns, or form a boarding party.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CrewRole {
    Deckhand,
    Sailor,
    Gunner,
    Marine,
    Captain,
    Boarder,
    Mage,
}

impl CrewRole {
    pub fn id(self) -> &'static str {
        match self {
            CrewRole::Deckhand => "deckhand",
            CrewRole::Sailor => "sailor",
            CrewRole::Gunner => "gunner",
            CrewRole::Marine => "marine",
            CrewRole::Captain => "captain",
            CrewRole::Boarder => "boarder",
            CrewRole::Mage => "mage",
        }
    }

    /// Existing entity config used to spawn this crew member.
    pub fn entity_config(self) -> &'static str {
        match self {
            CrewRole::Deckhand => "common.entity.village.farmer",
            CrewRole::Sailor => "common.entity.village.villager",
            CrewRole::Gunner => "common.entity.village.bowman",
            CrewRole::Marine => "common.entity.village.guard",
            CrewRole::Captain => "common.entity.village.captain",
            CrewRole::Boarder => "common.entity.spot.pirate",
            CrewRole::Mage => "common.entity.spot.witch_dark",
        }
    }

    /// Combat power of one crew member.
    pub fn power(self) -> f32 {
        match self {
            CrewRole::Deckhand => 3.0,
            CrewRole::Sailor => 4.0,
            CrewRole::Gunner => 5.0,
            CrewRole::Marine => 8.0,
            CrewRole::Captain => 12.0,
            CrewRole::Boarder => 9.0,
            CrewRole::Mage => 10.0,
        }
    }

    /// Crew type a role belongs to for pirate raid selection.
    pub fn is_boarder(self) -> bool {
        matches!(self, CrewRole::Marine | CrewRole::Boarder)
    }

    pub fn npc_kind(self) -> NavalNpcKind {
        match self {
            CrewRole::Deckhand => NavalNpcKind::NavyDeckhand,
            CrewRole::Sailor => NavalNpcKind::NavyDeckhand,
            CrewRole::Gunner => NavalNpcKind::NavyGunner,
            CrewRole::Marine => NavalNpcKind::NavyMarine,
            CrewRole::Captain => NavalNpcKind::NavyCaptain,
            CrewRole::Boarder => NavalNpcKind::PirateBoarder,
            CrewRole::Mage => NavalNpcKind::PirateSpellcaster,
        }
    }
}

/// Default navy crew for a ship kind: deckhands man the sails, gunners man
/// the guns, marines defend the deck and the captain leads the ship.
pub fn default_crew(kind: ShipKind) -> Vec<CrewRole> {
    let mut crew = vec![CrewRole::Captain];
    match kind {
        ShipKind::Sloop => {
            crew.extend([CrewRole::Deckhand, CrewRole::Deckhand, CrewRole::Gunner]);
        }
        ShipKind::TradeCog => {
            crew.extend([
                CrewRole::Deckhand,
                CrewRole::Deckhand,
                CrewRole::Deckhand,
                CrewRole::Gunner,
                CrewRole::Marine,
            ]);
        }
        ShipKind::Warship => {
            crew.extend([
                CrewRole::Deckhand,
                CrewRole::Deckhand,
                CrewRole::Deckhand,
                CrewRole::Deckhand,
                CrewRole::Gunner,
                CrewRole::Gunner,
                CrewRole::Gunner,
                CrewRole::Gunner,
                CrewRole::Gunner,
                CrewRole::Marine,
                CrewRole::Marine,
            ]);
        }
    }
    crew.truncate(kind.crew_slots());
    crew
}

/// State of a ship on the sea.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ShipState {
    Sailing,
    Docked,
    Grappled,
    Sinking { remaining: f32 },
    Sunk,
}

/// One stack of goods.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CargoStack {
    pub item: String,
    pub amount: u32,
}

/// A ship on the sea. Position is the point on the world X/Y sea plane.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ship {
    pub id: Uuid,
    pub kind: ShipKind,
    pub class: ShipClass,
    pub name: String,
    /// Kingdom that owns a navy or trade ship.
    pub owner: Option<Uuid>,
    pub pos: Vec2<f32>,
    pub heading: f32,
    pub speed: f32,
    pub route: Vec<Vec2<f32>>,
    pub route_index: usize,
    pub hull: f32,
    pub max_hull: f32,
    pub cargo: Vec<CargoStack>,
    pub crew: Vec<CrewRole>,
    /// Boarding party that crossed onto this ship's deck.
    pub boarding_party: Vec<CrewRole>,
    pub state: ShipState,
    /// Set when a ship docks at the end of its route.
    pub docked_at: Option<Vec2<f32>>,
}

impl Ship {
    pub fn new(id: Uuid, kind: ShipKind, class: ShipClass, name: String, pos: Vec2<f32>) -> Self {
        Self {
            id,
            kind,
            class,
            name,
            owner: None,
            pos,
            heading: 0.0,
            speed: kind.base_speed(),
            route: Vec::new(),
            route_index: 0,
            hull: kind.max_hull(),
            max_hull: kind.max_hull(),
            cargo: Vec::new(),
            crew: default_crew(kind),
            boarding_party: Vec::new(),
            state: ShipState::Sailing,
            docked_at: None,
        }
    }

    /// Sail lines and guns currently manned by crew on deck.
    pub fn manned_sails(&self) -> u32 {
        let spare = self.crew.len().saturating_sub(1) as u32;
        spare.min(self.kind.rigging_lines())
    }

    pub fn manned_guns(&self) -> u32 {
        let spare = self.crew.len().saturating_sub(1) as u32;
        let remaining = spare.saturating_sub(self.manned_sails());
        self.crew
            .iter()
            .filter(|role| matches!(role, CrewRole::Gunner))
            .count()
            .min(remaining as usize)
            .min(self.kind.guns() as usize) as u32
    }

    /// Fraction of full speed from crew on the sail lines.
    pub fn sail_efficiency(&self) -> f32 {
        if self.kind.rigging_lines() == 0 {
            return 1.0;
        }
        self.manned_sails() as f32 / self.kind.rigging_lines() as f32
    }

    /// Wake foam strength, scaled by the current speed.
    pub fn wake_strength(&self) -> f32 {
        let ratio = if self.speed > 0.0 {
            (self.speed / self.kind.base_speed()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.kind.wake_foam() * ratio
    }

    pub fn is_afloat(&self) -> bool {
        matches!(
            self.state,
            ShipState::Sailing | ShipState::Docked | ShipState::Grappled
        )
    }

    /// Move the ship along its route. Returns true when it reaches the last
    /// waypoint and docks.
    pub fn sail(&mut self, dt: f32) -> bool {
        if !matches!(self.state, ShipState::Sailing) || self.route.is_empty() {
            return false;
        }
        if self.is_blockaded() {
            // A blockaded ship cannot leave port or make headway.
            return false;
        }
        let mut remaining = (self.effective_speed() * dt).max(0.0);
        while remaining > 0.0 {
            let Some(target) = self.route.get(self.route_index).copied() else {
                break;
            };
            let delta = target - self.pos;
            let distance = delta.magnitude();
            if distance <= remaining {
                self.pos = target;
                remaining -= distance;
                self.route_index += 1;
                if self.route_index >= self.route.len() {
                    self.state = ShipState::Docked;
                    self.docked_at = Some(target);
                    self.speed = 0.0;
                    return true;
                }
            } else {
                let dir = delta / distance;
                self.pos += dir * remaining;
                self.heading = dir.y.atan2(dir.x);
                remaining = 0.0;
            }
        }
        false
    }

    fn effective_speed(&self) -> f32 {
        self.kind.base_speed() * (0.35 + 0.65 * self.sail_efficiency())
    }

    fn is_blockaded(&self) -> bool {
        false
    }

    /// Apply hull damage. A ship at zero hull starts sinking.
    pub fn damage_hull(&mut self, amount: f32) {
        if !self.is_afloat() {
            return;
        }
        self.hull = (self.hull - amount.max(0.0)).max(0.0);
        if self.hull <= 0.0 {
            self.state = ShipState::Sinking {
                remaining: SINK_SECONDS,
            };
        }
    }

    /// Advance a sinking ship. Returns the floating cargo when it goes under.
    pub fn tick_sinking(&mut self, dt: f32) -> Option<FloatingCargo> {
        let ShipState::Sinking { remaining } = self.state else {
            return None;
        };
        let next = remaining - dt;
        if next > 0.0 {
            self.state = ShipState::Sinking { remaining: next };
            return None;
        }
        self.state = ShipState::Sunk;
        Some(FloatingCargo {
            ship_id: self.id,
            pos: self.pos,
            items: if self.cargo.is_empty() {
                floating_cargo_for(self.kind, self.class)
            } else {
                self.cargo.clone()
            },
        })
    }
}

/// Cargo that floats where a ship sank. Players can collect it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FloatingCargo {
    pub ship_id: Uuid,
    pub pos: Vec2<f32>,
    pub items: Vec<CargoStack>,
}

pub fn floating_cargo_for(kind: ShipKind, class: ShipClass) -> Vec<CargoStack> {
    let wood = match kind {
        ShipKind::Sloop => 4,
        ShipKind::TradeCog => 8,
        ShipKind::Warship => 12,
    };
    let mut items = vec![CargoStack {
        item: "common.items.log.wood".to_string(),
        amount: wood,
    }];
    if class == ShipClass::Trade || class == ShipClass::Navy {
        items.push(CargoStack {
            item: "common.items.mineral.ingot.iron".to_string(),
            amount: 2 + wood / 4,
        });
    }
    if class == ShipClass::Pirate {
        items.push(CargoStack {
            item: "common.items.consumable.potion_med".to_string(),
            amount: 1,
        });
    }
    items
}

/// Why a ship cannot be crafted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShipyardError {
    NoHarbour,
    NotEnoughCoins { need: u64 },
    MissingGoods { item: &'static str, need: u32 },
    HarbourBlockaded,
    FleetFull,
}

impl ShipyardError {
    /// Short player-readable reason, used in chat replies and the UI.
    pub fn player_text(self) -> String {
        match self {
            ShipyardError::NoHarbour => {
                "You need a Shipyard or Fishing Dock in your kingdom first.".to_string()
            },
            ShipyardError::NotEnoughCoins { need } => {
                format!("The treasury needs {need} coins for this ship.")
            },
            ShipyardError::MissingGoods { item, need } => {
                let short = item.rsplit('.').next().unwrap_or(item).replace('_', " ");
                format!("The storehouse needs {need} x {short} for this ship.")
            },
            ShipyardError::HarbourBlockaded => {
                "Your harbour is blockaded. Break the blockade first.".to_string()
            },
            ShipyardError::FleetFull => {
                format!("Your fleet is full ({MAX_FLEET_SHIPS} ships).")
            },
        }
    }
}

/// True when the block is a placed Shipyard town building.
pub fn is_shipyard_block(block: crate::terrain::Block) -> bool {
    TownBuildingKind::from_block(block) == Some(TownBuildingKind::Shipyard)
}

/// One ship offered at a shipyard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShipyardOffer {
    pub kind: ShipKind,
    pub coins: u64,
    pub goods: Vec<CargoStack>,
    pub can_build: bool,
    /// Why this ship cannot be built right now, if it cannot.
    pub reason: Option<String>,
}

/// Everything the shipyard screen needs: treasury, harbour and all offers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShipyardView {
    pub has_kingdom: bool,
    pub treasury: u64,
    pub has_harbour: bool,
    pub fleet_size: usize,
    pub max_fleet: usize,
    pub offers: Vec<ShipyardOffer>,
}

/// Build the shipyard menu view for a kingdom (or None when the player has no
/// kingdom). `fleet_size` counts the ships owned by this kingdom.
pub fn shipyard_view(kingdom: Option<&Kingdom>, fleet_size: usize) -> ShipyardView {
    let Some(kingdom) = kingdom else {
        return shipyard_view_from_parts(None, 0, &BTreeMap::new(), 0, false);
    };
    shipyard_view_from_parts(
        Some(&kingdom.name),
        kingdom.treasury,
        &kingdom.storehouse,
        fleet_size,
        harbour_of(kingdom).is_some(),
    )
}

/// Build the shipyard menu view from cached kingdom fields. The client uses
/// this with a `KingdomView` so the menu can show costs and the treasury check.
pub fn shipyard_view_from_parts(
    kingdom_name: Option<&str>,
    treasury: u64,
    storehouse: &BTreeMap<String, u64>,
    fleet_size: usize,
    has_harbour: bool,
) -> ShipyardView {
    let offers = ShipKind::ALL
        .into_iter()
        .map(|kind| {
            let goods = kind
                .build_goods()
                .iter()
                .map(|(item, amount)| CargoStack {
                    item: (*item).to_string(),
                    amount: *amount,
                })
                .collect::<Vec<_>>();
            let (can_build, reason) = match kingdom_name {
                None => (false, Some("Join or found a kingdom first.".to_string())),
                Some(_) => {
                    let check = if has_harbour {
                        shipyard_check_parts(treasury, storehouse, kind, fleet_size)
                    } else {
                        Err(ShipyardError::NoHarbour)
                    };
                    (check.is_ok(), check.err().map(ShipyardError::player_text))
                }
            };
            ShipyardOffer {
                kind,
                coins: kind.build_coins(),
                goods,
                can_build,
                reason,
            }
        })
        .collect();
    ShipyardView {
        has_kingdom: kingdom_name.is_some(),
        treasury,
        has_harbour,
        fleet_size,
        max_fleet: MAX_FLEET_SHIPS,
        offers,
    }
}

/// Check fleet size, coins and goods for building a ship.
pub fn shipyard_check_parts(
    treasury: u64,
    storehouse: &BTreeMap<String, u64>,
    kind: ShipKind,
    fleet_size: usize,
) -> Result<(), ShipyardError> {
    if fleet_size >= MAX_FLEET_SHIPS {
        return Err(ShipyardError::FleetFull);
    }
    if treasury < kind.build_coins() {
        return Err(ShipyardError::NotEnoughCoins {
            need: kind.build_coins(),
        });
    }
    for (item, need) in kind.build_goods() {
        let have = storehouse.get(*item).copied().unwrap_or(0);
        if have < u64::from(*need) {
            return Err(ShipyardError::MissingGoods { item, need: *need });
        }
    }
    Ok(())
}

/// Check all conditions for building `kind` without changing anything.
pub fn shipyard_check(
    kingdom: &Kingdom,
    kind: ShipKind,
    fleet_size: usize,
) -> Result<(), ShipyardError> {
    if harbour_of(kingdom).is_none() {
        return Err(ShipyardError::NoHarbour);
    }
    shipyard_check_parts(kingdom.treasury, &kingdom.storehouse, kind, fleet_size)
}

/// A harbour is a completed fishing dock or shipyard in a kingdom claim.
pub fn harbour_of(kingdom: &Kingdom) -> Option<Vec2<f32>> {
    kingdom
        .completed_building(TownBuildingKind::Shipyard)
        .or_else(|| kingdom.completed_building(TownBuildingKind::FishingDock))
        .map(|building| Vec2::new(building.pos.x as f32, building.pos.y as f32))
}

/// Maximum ships a kingdom can keep at once.
pub const MAX_FLEET_SHIPS: usize = 8;

/// Craft a ship at a harbour. Takes coins from the treasury and goods from the
/// storehouse, then returns the new ship on the sea next to the harbour.
pub fn craft_ship(
    kingdom: &mut Kingdom,
    kind: ShipKind,
    fleet_size: usize,
    day: u64,
) -> Result<Ship, ShipyardError> {
    let harbour = harbour_of(kingdom).ok_or(ShipyardError::NoHarbour)?;
    shipyard_check(kingdom, kind, fleet_size)?;
    kingdom.treasury -= kind.build_coins();
    for (item, need) in kind.build_goods() {
        if let Some(have) = kingdom.storehouse.get_mut(*item) {
            *have -= u64::from(*need);
        }
    }
    kingdom.push_log(
        day,
        crate::kingdom::KingdomLogKind::BuildCompleted,
        format!("ship:{}", kind.id()),
    );
    let mut ship = Ship::new(
        Uuid::new_v4(),
        kind,
        ShipClass::Navy,
        format!("{} {}:{}", kingdom.name, kind.id(), day),
        harbour,
    );
    ship.owner = Some(kingdom.id);
    Ok(ship)
}

/// Navy rank from deckhand to admiral.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum NavyRank {
    Deckhand,
    AbleSeaman,
    Boatswain,
    Lieutenant,
    Commander,
    Captain,
    Commodore,
    Admiral,
}

impl NavyRank {
    pub const ALL: [NavyRank; 8] = [
        NavyRank::Deckhand,
        NavyRank::AbleSeaman,
        NavyRank::Boatswain,
        NavyRank::Lieutenant,
        NavyRank::Commander,
        NavyRank::Captain,
        NavyRank::Commodore,
        NavyRank::Admiral,
    ];

    pub fn id(self) -> &'static str {
        match self {
            NavyRank::Deckhand => "deckhand",
            NavyRank::AbleSeaman => "able_seaman",
            NavyRank::Boatswain => "boatswain",
            NavyRank::Lieutenant => "lieutenant",
            NavyRank::Commander => "commander",
            NavyRank::Captain => "captain",
            NavyRank::Commodore => "commodore",
            NavyRank::Admiral => "admiral",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            NavyRank::Deckhand => "navy-rank-deckhand",
            NavyRank::AbleSeaman => "navy-rank-able_seaman",
            NavyRank::Boatswain => "navy-rank-boatswain",
            NavyRank::Lieutenant => "navy-rank-lieutenant",
            NavyRank::Commander => "navy-rank-commander",
            NavyRank::Captain => "navy-rank-captain",
            NavyRank::Commodore => "navy-rank-commodore",
            NavyRank::Admiral => "navy-rank-admiral",
        }
    }

    /// Service points needed for this rank.
    pub fn min_service(self) -> u32 {
        match self {
            NavyRank::Deckhand => 0,
            NavyRank::AbleSeaman => 20,
            NavyRank::Boatswain => 60,
            NavyRank::Lieutenant => 140,
            NavyRank::Commander => 280,
            NavyRank::Captain => 480,
            NavyRank::Commodore => 760,
            NavyRank::Admiral => 1100,
        }
    }

    pub fn from_service(service: u32) -> Self {
        Self::ALL
            .into_iter()
            .rev()
            .find(|rank| service >= rank.min_service())
            .unwrap_or(NavyRank::Deckhand)
    }
}

/// One player's naval career in a kingdom.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavalCareer {
    pub player: Uuid,
    pub kingdom_id: Uuid,
    pub rank: NavyRank,
    pub service_points: u32,
    pub raids_won: u32,
    pub ships_built: u32,
}

impl NavalCareer {
    pub fn new(player: Uuid, kingdom_id: Uuid) -> Self {
        Self {
            player,
            kingdom_id,
            rank: NavyRank::Deckhand,
            service_points: 0,
            raids_won: 0,
            ships_built: 0,
        }
    }

    fn add_service(&mut self, points: u32) -> Option<NavyRank> {
        self.service_points = self.service_points.saturating_add(points);
        let new_rank = NavyRank::from_service(self.service_points);
        if new_rank > self.rank {
            self.rank = new_rank;
            Some(new_rank)
        } else {
            None
        }
    }
}

/// A patrol route between ports.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatrolRoute {
    pub id: Uuid,
    pub kingdom_id: Uuid,
    pub ship_id: Uuid,
    pub waypoints: Vec<Vec2<f32>>,
    pub loops: bool,
    pub lap: u32,
}

/// A blockade of a rival port.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Blockade {
    pub id: Uuid,
    pub blockading_kingdom: Uuid,
    pub target_kingdom: Uuid,
    pub port: Vec2<f32>,
    pub ships: Vec<Uuid>,
    pub started_day: u64,
    pub lifted: bool,
}

/// A trade ship carrying goods between two kingdoms, optionally escorted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TradeVoyage {
    pub id: Uuid,
    pub ship_id: Uuid,
    pub origin: Uuid,
    pub destination: Uuid,
    pub cargo: Vec<CargoStack>,
    pub payout: u64,
    pub escort: Option<Uuid>,
    pub settled: bool,
    pub paid: u64,
}

/// Pirate crew type chosen before a raid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PirateCrewType {
    Gunners,
    Boarders,
    Spellcasters,
}

impl PirateCrewType {
    pub const ALL: [PirateCrewType; 3] = [
        PirateCrewType::Gunners,
        PirateCrewType::Boarders,
        PirateCrewType::Spellcasters,
    ];

    pub fn id(self) -> &'static str {
        match self {
            PirateCrewType::Gunners => "gunners",
            PirateCrewType::Boarders => "boarders",
            PirateCrewType::Spellcasters => "spellcasters",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|crew| crew.id() == id)
    }

    /// Crew roles for this pirate crew type.
    pub fn roster(self, size: usize) -> Vec<CrewRole> {
        let mut roles = Vec::with_capacity(size);
        for index in 0..size {
            roles.push(match self {
                PirateCrewType::Gunners => {
                    if index == 0 {
                        CrewRole::Captain
                    } else {
                        CrewRole::Gunner
                    }
                }
                PirateCrewType::Boarders => {
                    if index == 0 {
                        CrewRole::Captain
                    } else {
                        CrewRole::Boarder
                    }
                }
                PirateCrewType::Spellcasters => {
                    if index == 0 {
                        CrewRole::Captain
                    } else {
                        CrewRole::Mage
                    }
                }
            });
        }
        roles
    }

    /// Extra hull damage from gunners, extra boarding power from boarders,
    /// and extra damage against coastal towns from spellcasters.
    pub fn hull_bonus(self) -> f32 {
        match self {
            PirateCrewType::Gunners => 1.5,
            PirateCrewType::Boarders => 0.8,
            PirateCrewType::Spellcasters => 1.0,
        }
    }

    pub fn boarding_bonus(self) -> f32 {
        match self {
            PirateCrewType::Gunners => 0.7,
            PirateCrewType::Boarders => 1.6,
            PirateCrewType::Spellcasters => 1.1,
        }
    }

    pub fn town_bonus(self) -> f32 {
        match self {
            PirateCrewType::Gunners => 1.0,
            PirateCrewType::Boarders => 0.9,
            PirateCrewType::Spellcasters => 1.7,
        }
    }
}

/// Pirate strength from one raid.
pub fn raid_strength_gain(crew: PirateCrewType, success: bool, ship_kind: ShipKind) -> u32 {
    if !success {
        return 0;
    }
    let base = match ship_kind {
        ShipKind::Sloop => 1,
        ShipKind::TradeCog => 2,
        ShipKind::Warship => 3,
    };
    match crew {
        PirateCrewType::Gunners => base,
        PirateCrewType::Boarders => base + 1,
        PirateCrewType::Spellcasters => base,
    }
}

/// A hidden pirate cove.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PirateCove {
    pub id: Uuid,
    pub name: String,
    pub pos: Vec2<f32>,
    pub hidden: bool,
    pub strength: u32,
    pub raids_launched: u32,
    pub raids_won: u32,
    pub tribute_demanded: u64,
    pub tribute_paid: u64,
    pub king_defeated_day: Option<u64>,
}

impl PirateCove {
    pub fn new(name: String, pos: Vec2<f32>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            pos,
            hidden: true,
            strength: 0,
            raids_launched: 0,
            raids_won: 0,
            tribute_demanded: 0,
            tribute_paid: 0,
            king_defeated_day: None,
        }
    }
}

/// What a pirate raid targets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RaidTarget {
    TradeShip { ship_id: Uuid, kingdom_id: Uuid },
    CoastalTown { kingdom_id: Uuid, pos: Vec2<f32> },
}

/// A planned pirate raid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PirateRaid {
    pub id: Uuid,
    pub cove_id: Uuid,
    pub ship_id: Uuid,
    pub crew_type: PirateCrewType,
    pub target: RaidTarget,
    pub tribute: u64,
    pub resolved: bool,
    pub success: bool,
}

/// The Pirate King boss and his flagship.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PirateKing {
    pub cove_id: Uuid,
    pub flagship_id: Uuid,
    pub name: String,
    pub strength: u32,
    pub spawned_day: u64,
    pub defeated: bool,
}

/// One floating cargo drop of a sunk pirate ship.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrewRelicDrop {
    pub item: String,
    pub amount: u32,
    pub pos: Vec2<f32>,
}

/// Result of one boarding round.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardingResult {
    pub action_id: Uuid,
    pub attacker_power: f32,
    pub defender_power: f32,
    pub hull_damage: f32,
    pub attackers_lost: usize,
    pub defenders_lost: usize,
    pub captured: bool,
}

/// A boarding action between two ships.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardingAction {
    pub id: Uuid,
    pub attacker_ship: Uuid,
    pub defender_ship: Uuid,
    pub grappling: bool,
    pub boarded: bool,
    /// Boarding party that crossed from the attacker onto the defender deck.
    pub party: Vec<CrewRole>,
    pub rounds: u32,
    pub finished: bool,
}

/// Night-sea encounter kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NightEncounterKind {
    GhostShip,
    Mermaid,
    SeaSerpent,
}

impl NightEncounterKind {
    pub const ALL: [NightEncounterKind; 3] = [
        NightEncounterKind::GhostShip,
        NightEncounterKind::Mermaid,
        NightEncounterKind::SeaSerpent,
    ];

    pub fn id(self) -> &'static str {
        match self {
            NightEncounterKind::GhostShip => "ghost_ship",
            NightEncounterKind::Mermaid => "mermaid",
            NightEncounterKind::SeaSerpent => "sea_serpent",
        }
    }
}

/// An active night-sea encounter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NightEncounter {
    pub id: Uuid,
    pub kind: NightEncounterKind,
    pub pos: Vec2<f32>,
    pub target_player: Option<Uuid>,
    pub target_ship: Option<Uuid>,
    /// Mermaids drag the lured player toward the water.
    pub luring: bool,
    pub grabbed: bool,
    pub active: bool,
}

/// Conditions on the sea for the night encounters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaConditions {
    /// 0.0 is midnight, 0.5 is noon.
    pub time_of_day: f32,
    pub fog: bool,
    pub deep_water: bool,
}

impl SeaConditions {
    pub fn is_night(self) -> bool {
        self.time_of_day < 0.22 || self.time_of_day > 0.78
    }
}

/// New NPC kinds added by the navy and pirate systems.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NavalNpcKind {
    NavyDeckhand,
    NavyGunner,
    NavyMarine,
    NavyCaptain,
    PirateGunner,
    PirateBoarder,
    PirateSpellcaster,
    GhostShip,
    Mermaid,
    SeaSerpent,
    PirateKing,
}

impl NavalNpcKind {
    pub const ALL: [NavalNpcKind; 11] = [
        NavalNpcKind::NavyDeckhand,
        NavalNpcKind::NavyGunner,
        NavalNpcKind::NavyMarine,
        NavalNpcKind::NavyCaptain,
        NavalNpcKind::PirateGunner,
        NavalNpcKind::PirateBoarder,
        NavalNpcKind::PirateSpellcaster,
        NavalNpcKind::GhostShip,
        NavalNpcKind::Mermaid,
        NavalNpcKind::SeaSerpent,
        NavalNpcKind::PirateKing,
    ];

    pub fn id(self) -> &'static str {
        match self {
            NavalNpcKind::NavyDeckhand => "navy_deckhand",
            NavalNpcKind::NavyGunner => "navy_gunner",
            NavalNpcKind::NavyMarine => "navy_marine",
            NavalNpcKind::NavyCaptain => "navy_captain",
            NavalNpcKind::PirateGunner => "pirate_gunner",
            NavalNpcKind::PirateBoarder => "pirate_boarder",
            NavalNpcKind::PirateSpellcaster => "pirate_spellcaster",
            NavalNpcKind::GhostShip => "ghost_ship",
            NavalNpcKind::Mermaid => "mermaid",
            NavalNpcKind::SeaSerpent => "sea_serpent",
            NavalNpcKind::PirateKing => "pirate_king",
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            NavalNpcKind::NavyDeckhand => "navy-npc-navy_deckhand",
            NavalNpcKind::NavyGunner => "navy-npc-navy_gunner",
            NavalNpcKind::NavyMarine => "navy-npc-navy_marine",
            NavalNpcKind::NavyCaptain => "navy-npc-navy_captain",
            NavalNpcKind::PirateGunner => "navy-npc-pirate_gunner",
            NavalNpcKind::PirateBoarder => "navy-npc-pirate_boarder",
            NavalNpcKind::PirateSpellcaster => "navy-npc-pirate_spellcaster",
            NavalNpcKind::GhostShip => "navy-npc-ghost_ship",
            NavalNpcKind::Mermaid => "navy-npc-mermaid",
            NavalNpcKind::SeaSerpent => "navy-npc-sea_serpent",
            NavalNpcKind::PirateKing => "navy-npc-pirate_king",
        }
    }

    /// Entity config that spawns this NPC or boss.
    pub fn entity_config(self) -> &'static str {
        match self {
            NavalNpcKind::NavyDeckhand => "common.entity.village.farmer",
            NavalNpcKind::NavyGunner => "common.entity.village.bowman",
            NavalNpcKind::NavyMarine => "common.entity.village.guard",
            NavalNpcKind::NavyCaptain => "common.entity.village.captain",
            NavalNpcKind::PirateGunner => "common.entity.spot.pirate",
            NavalNpcKind::PirateBoarder => "common.entity.spot.buccaneer",
            NavalNpcKind::PirateSpellcaster => "common.entity.spot.witch_dark",
            NavalNpcKind::GhostShip => "common.entity.navy.ghost_ship",
            NavalNpcKind::Mermaid => "common.entity.navy.mermaid",
            NavalNpcKind::SeaSerpent => "common.entity.navy.sea_serpent",
            NavalNpcKind::PirateKing => "common.entity.bosses.pirate_king",
        }
    }

    /// Alignment key the server uses when it spawns this NPC.
    pub fn is_hostile(self) -> bool {
        !matches!(self, NavalNpcKind::NavyDeckhand)
    }

    /// Drop table of this NPC. Every navy NPC has at least one drop.
    pub fn drops(self) -> Vec<DropEntry> {
        match self {
            NavalNpcKind::NavyDeckhand => vec![
                DropEntry::new("common.items.food.cheese", 0.6, 1, 2),
                DropEntry::new("common.items.crafting_ing.cloth.linen", 0.3, 1, 1),
            ],
            NavalNpcKind::NavyGunner => vec![
                DropEntry::new("common.items.consumable.potion_med", 0.4, 1, 1),
                DropEntry::new("common.items.food.cheese", 0.5, 1, 2),
            ],
            NavalNpcKind::NavyMarine => vec![
                DropEntry::new("common.items.mineral.ingot.iron", 0.4, 1, 2),
                DropEntry::new("common.items.consumable.potion_med", 0.5, 1, 1),
            ],
            NavalNpcKind::NavyCaptain => vec![
                DropEntry::new("common.items.mineral.ingot.iron", 0.7, 2, 3),
                DropEntry::new("common.items.consumable.potion_med", 0.8, 1, 2),
            ],
            NavalNpcKind::PirateGunner => vec![
                DropEntry::new("common.items.food.cheese", 0.6, 1, 2),
                DropEntry::new("common.items.crafting_ing.cloth.linen", 0.4, 1, 2),
            ],
            NavalNpcKind::PirateBoarder => vec![
                DropEntry::new("common.items.consumable.potion_med", 0.5, 1, 1),
                DropEntry::new("common.items.log.wood", 0.4, 1, 3),
            ],
            NavalNpcKind::PirateSpellcaster => vec![
                DropEntry::new("common.items.consumable.potion_med", 0.6, 1, 1),
                DropEntry::new("common.items.mineral.ingot.iron", 0.3, 1, 2),
            ],
            NavalNpcKind::GhostShip => vec![
                DropEntry::new(GHOST_SAILS_ITEM, 0.35, 1, 1),
                DropEntry::new("common.items.crafting_ing.cloth.linen", 0.8, 2, 4),
                DropEntry::new("common.items.log.wood", 0.9, 4, 8),
            ],
            NavalNpcKind::Mermaid => vec![
                DropEntry::new(MERMAID_PEARL_ITEM, 0.5, 1, 1),
                DropEntry::new("common.items.food.cheese", 0.4, 1, 2),
            ],
            NavalNpcKind::SeaSerpent => vec![
                DropEntry::new(SERPENT_FANG_ITEM, 0.6, 1, 1),
                DropEntry::new("common.items.mineral.ingot.iron", 0.5, 1, 3),
            ],
            NavalNpcKind::PirateKing => vec![
                DropEntry::new(CREW_RELIC_ITEM, 1.0, 1, 1),
                DropEntry::new("common.items.mineral.ingot.iron", 1.0, 4, 6),
                DropEntry::new("common.items.consumable.potion_med", 1.0, 2, 3),
            ],
        }
    }
}

/// One entry in a drop table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DropEntry {
    pub item: String,
    pub chance: f32,
    pub min: u32,
    pub max: u32,
}

impl DropEntry {
    pub fn new(item: &str, chance: f32, min: u32, max: u32) -> Self {
        Self {
            item: item.to_string(),
            chance,
            min,
            max,
        }
    }
}

fn next_rand(state: &mut u64) -> f32 {
    // Deterministic xorshift so tests and servers replay the same rolls.
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    (x % 10_000) as f32 / 10_000.0
}

/// Roll a drop table into item stacks.
pub fn roll_drops(table: &[DropEntry], seed: &mut u64) -> Vec<CargoStack> {
    let mut out = Vec::new();
    for entry in table {
        if next_rand(seed) <= entry.chance {
            let span = entry.max.saturating_sub(entry.min);
            let amount = entry.min + if span == 0 { 0 } else { (next_rand(seed) * (span + 1) as f32) as u32 };
            out.push(CargoStack {
                item: entry.item.clone(),
                amount,
            });
        }
    }
    out
}

/// One pending ship spawn for the server to turn into a real ship entity.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingShipSpawn {
    pub ship_id: Uuid,
    pub kind: ShipKind,
    pub class: ShipClass,
    pub name: String,
    pub pos: Vec2<f32>,
}

/// One pending NPC spawn for the server to turn into a real NPC entity.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingNpcSpawn {
    pub npc: NavalNpcKind,
    pub pos: Vec2<f32>,
}

/// One pending item drop at a sea position.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingItemDrop {
    pub pos: Vec2<f32>,
    pub items: Vec<CargoStack>,
}

/// All navy, pirate, boarding and night-sea state.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct NavyState {
    pub ships: Vec<Ship>,
    pub careers: Vec<NavalCareer>,
    pub patrols: Vec<PatrolRoute>,
    pub blockades: Vec<Blockade>,
    pub voyages: Vec<TradeVoyage>,
    pub coves: Vec<PirateCove>,
    pub raids: Vec<PirateRaid>,
    pub pirate_king: Option<PirateKing>,
    pub seas_calm_until: u64,
    pub boarding_actions: Vec<BoardingAction>,
    pub floating_cargo: Vec<FloatingCargo>,
    pub encounters: Vec<NightEncounter>,
    pub day: u64,
    encounter_clock: f32,
    #[serde(skip)]
    pub pending_ship_spawns: Vec<PendingShipSpawn>,
    #[serde(skip)]
    pub pending_npc_spawns: Vec<PendingNpcSpawn>,
    #[serde(skip)]
    pub pending_item_drops: Vec<PendingItemDrop>,
}

impl NavyState {
    pub fn new() -> Self { Self::default() }

    pub fn ship(&self, id: Uuid) -> Option<&Ship> {
        self.ships.iter().find(|ship| ship.id == id)
    }

    pub fn ship_mut(&mut self, id: Uuid) -> Option<&mut Ship> {
        self.ships.iter_mut().find(|ship| ship.id == id)
    }

    pub fn add_ship(&mut self, ship: Ship) -> Uuid {
        let id = ship.id;
        self.pending_ship_spawns.push(PendingShipSpawn {
            ship_id: ship.id,
            kind: ship.kind,
            class: ship.class,
            name: ship.name.clone(),
            pos: ship.pos,
        });
        // Crew NPCs spawn on deck and man the sails and guns.
        for role in &ship.crew {
            self.pending_npc_spawns.push(PendingNpcSpawn {
                npc: role.npc_kind(),
                pos: ship.pos,
            });
        }
        self.ships.push(ship);
        id
    }

    pub fn remove_sunk_ships(&mut self) {
        self.ships.retain(|ship| ship.state != ShipState::Sunk);
    }

    /// Build a ship for a kingdom at its harbour and add it to the sea.
    pub fn build_ship(
        &mut self,
        kingdom: &mut Kingdom,
        kind: ShipKind,
        day: u64,
    ) -> Result<Uuid, ShipyardError> {
        if self.is_kingdom_blockaded(kingdom.id) {
            return Err(ShipyardError::HarbourBlockaded);
        }
        let fleet_size = self
            .ships
            .iter()
            .filter(|ship| ship.owner == Some(kingdom.id) && ship.kind != ShipKind::TradeCog)
            .count();
        let ship = craft_ship(kingdom, kind, fleet_size, day)?;
        self.day = self.day.max(day);
        Ok(self.add_ship(ship))
    }

    /// Give a player naval service points. Returns a rank-up when promoted.
    pub fn award_service(&mut self, player: Uuid, kingdom_id: Uuid, points: u32) -> Option<NavyRank> {
        let career = if let Some(index) = self
            .careers
            .iter()
            .position(|career| career.player == player)
        {
            &mut self.careers[index]
        } else {
            self.careers.push(NavalCareer::new(player, kingdom_id));
            self.careers.last_mut().unwrap()
        };
        if career.kingdom_id != kingdom_id {
            career.kingdom_id = kingdom_id;
            career.rank = NavyRank::from_service(career.service_points);
        }
        career.add_service(points)
    }

    pub fn career(&self, player: Uuid) -> Option<&NavalCareer> {
        self.careers.iter().find(|career| career.player == player)
    }

    /// Number of ships owned by one kingdom (excluding trade cogs and ghost
    /// ships for the fleet cap, like the shipyard check).
    pub fn kingdom_fleet_size(&self, kingdom_id: Uuid) -> usize {
        self.ships
            .iter()
            .filter(|ship| {
                ship.owner == Some(kingdom_id)
                    && ship.kind != ShipKind::TradeCog
                    && ship.class != ShipClass::Ghost
            })
            .count()
    }

    /// Find a kingdom ship by id, name, kind or default to the newest one.
    pub fn owned_ship_id(&self, kingdom_id: Uuid, query: Option<&str>) -> Option<Uuid> {
        if let Some(query) = query {
            if let Ok(id) = Uuid::parse_str(query) {
                return self
                    .ships
                    .iter()
                    .find(|ship| ship.id == id && ship.owner == Some(kingdom_id))
                    .map(|ship| ship.id);
            }
        }
        self.ships
            .iter()
            .rev()
            .filter(|ship| {
                ship.owner == Some(kingdom_id)
                    && ship.is_afloat()
                    && ship.class != ShipClass::Trade
            })
            .find(|ship| {
                query.is_none_or(|query| {
                    let query = query.to_ascii_lowercase();
                    ship.id.to_string().starts_with(&query)
                        || ship.name.to_ascii_lowercase().contains(&query)
                        || ship.kind.id() == query
                })
            })
            .map(|ship| ship.id)
    }

    /// Order a kingdom ship to sail a square patrol loop around its position.
    pub fn order_patrol(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
    ) -> Result<(Uuid, Uuid), String> {
        let ship_id = self
            .owned_ship_id(kingdom_id, query)
            .ok_or_else(|| "You have no navy ship to patrol with.".to_string())?;
        let pos = self.ship(ship_id).ok_or_else(|| "Ship not found.".to_string())?.pos;
        let waypoints = vec![
            pos,
            pos + Vec2::new(48.0, 0.0),
            pos + Vec2::new(48.0, 48.0),
            pos + Vec2::new(0.0, 48.0),
        ];
        let route_id = self
            .set_patrol(kingdom_id, ship_id, waypoints)
            .ok_or_else(|| "Could not set the patrol route.".to_string())?;
        Ok((ship_id, route_id))
    }

    /// Cancel the kingdom's latest naval order (blockade, patrol or trade
    /// voyage). Returns a short description of what was cancelled.
    pub fn cancel_latest_order(&mut self, kingdom_id: Uuid) -> Option<String> {
        if let Some(blockade) = self
            .blockades
            .iter_mut()
            .rev()
            .find(|blockade| blockade.blockading_kingdom == kingdom_id && !blockade.lifted)
        {
            blockade.lifted = true;
            return Some(format!(
                "Blockade of the port at {}, {} lifted.",
                blockade.port.x as i32, blockade.port.y as i32
            ));
        }
        if let Some(index) = self
            .patrols
            .iter()
            .rposition(|patrol| patrol.kingdom_id == kingdom_id)
        {
            let patrol = self.patrols.remove(index);
            if let Some(ship) = self.ship_mut(patrol.ship_id) {
                ship.route.clear();
                ship.route_index = 0;
                ship.state = ShipState::Docked;
                ship.docked_at = Some(ship.pos);
            }
            return Some("Patrol cancelled. Ship is docked.".to_string());
        }
        if let Some(voyage) = self
            .voyages
            .iter_mut()
            .rev()
            .find(|voyage| voyage.origin == kingdom_id && !voyage.settled && voyage.paid == 0)
        {
            voyage.settled = true;
            voyage.escort = None;
            return Some("Trade voyage cancelled.".to_string());
        }
        None
    }

    /// Assign a kingdom ship as escort to its newest active trade voyage.
    pub fn assign_escort(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
    ) -> Result<(Uuid, Uuid), String> {
        let ship_id = self
            .owned_ship_id(kingdom_id, query)
            .ok_or_else(|| "You have no navy ship to escort with.".to_string())?;
        let voyage = self
            .voyages
            .iter_mut()
            .rev()
            .find(|voyage| {
                (voyage.origin == kingdom_id || voyage.destination == kingdom_id)
                    && !voyage.settled
                    && voyage.paid == 0
            })
            .ok_or_else(|| "No active trade voyage to escort.".to_string())?;
        voyage.escort = Some(ship_id);
        Ok((voyage.id, ship_id))
    }

    /// Grapple and board the nearest pirate or ghost ship within boarding
    /// range of a kingdom ship, then fight rounds until the action ends.
    pub fn board_nearest(
        &mut self,
        kingdom_id: Uuid,
        query: Option<&str>,
        seed: &mut u64,
    ) -> Result<BoardingResult, String> {
        let ship_id = self
            .owned_ship_id(kingdom_id, query)
            .ok_or_else(|| "You have no navy ship to board from.".to_string())?;
        let own_pos = self.ship(ship_id).ok_or_else(|| "Ship not found.".to_string())?.pos;
        let target_id = self
            .ships
            .iter()
            .filter(|ship| {
                ship.id != ship_id
                    && matches!(ship.class, ShipClass::Pirate | ShipClass::Ghost)
                    && ship.is_afloat()
            })
            .filter(|ship| (ship.pos - own_pos).magnitude() <= BOARDING_RANGE)
            .min_by(|a, b| {
                (a.pos - own_pos)
                    .magnitude()
                    .partial_cmp(&(b.pos - own_pos).magnitude())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|ship| ship.id)
            .ok_or_else(|| {
                format!(
                    "No pirate or ghost ship within boarding range ({BOARDING_RANGE} blocks)."
                )
            })?;
        let action_id = self
            .grapple(ship_id, target_id)
            .ok_or_else(|| "Could not grapple the enemy ship.".to_string())?;
        let party_size = self
            .ship(ship_id)
            .map(|ship| ship.crew.len().saturating_sub(1).max(1))
            .unwrap_or(1);
        self.board(action_id, party_size)
            .ok_or_else(|| "No boarding party could cross the deck.".to_string())?;
        let mut result = None;
        for _ in 0..16 {
            let Some(round) = self.boarding_round(action_id, seed) else {
                break;
            };
            result = Some(round);
            let finished = self
                .boarding_actions
                .iter()
                .find(|action| action.id == action_id)
                .is_some_and(|action| action.finished);
            if finished {
                break;
            }
        }
        result.ok_or_else(|| "Boarding did not start.".to_string())
    }

    /// Order a ship to patrol the given route. A route needs at least two
    /// waypoints. Returns the patrol route.
    pub fn set_patrol(&mut self, kingdom_id: Uuid, ship_id: Uuid, waypoints: Vec<Vec2<f32>>) -> Option<Uuid> {
        if waypoints.len() < 2 {
            return None;
        }
        let ship = self.ship_mut(ship_id)?;
        ship.owner = Some(kingdom_id);
        ship.route = waypoints.clone();
        ship.route_index = 0;
        ship.state = ShipState::Sailing;
        ship.docked_at = None;
        let route = PatrolRoute {
            id: Uuid::new_v4(),
            kingdom_id,
            ship_id,
            waypoints,
            loops: true,
            lap: 0,
        };
        let id = route.id;
        self.patrols.push(route);
        Some(id)
    }

    /// Start a blockade of a rival kingdom's port.
    pub fn start_blockade(
        &mut self,
        blockading_kingdom: Uuid,
        target_kingdom: Uuid,
        target_port: Vec2<f32>,
        ships: Vec<Uuid>,
        day: u64,
    ) -> Option<Blockade> {
        if blockading_kingdom == target_kingdom {
            return None;
        }
        // Lift an older blockade on the same target from the same fleet.
        for old in &mut self.blockades {
            if old.target_kingdom == target_kingdom && old.blockading_kingdom == blockading_kingdom {
                old.lifted = true;
            }
        }
        let blockade = Blockade {
            id: Uuid::new_v4(),
            blockading_kingdom,
            target_kingdom,
            port: target_port,
            ships,
            started_day: day,
            lifted: false,
        };
        self.blockades.push(blockade.clone());
        Some(blockade)
    }

    pub fn lift_blockade(&mut self, blockade_id: Uuid) -> bool {
        if let Some(blockade) = self.blockades.iter_mut().find(|b| b.id == blockade_id && !b.lifted) {
            blockade.lifted = true;
            true
        } else {
            false
        }
    }

    /// True when any active blockade cuts this kingdom's port.
    pub fn is_kingdom_blockaded(&self, kingdom_id: Uuid) -> bool {
        self.blockades
            .iter()
            .any(|blockade| !blockade.lifted && blockade.target_kingdom == kingdom_id)
    }

    /// Trade income multiplier for a kingdom: zero while blockaded.
    pub fn trade_multiplier(&self, kingdom_id: Uuid) -> f32 {
        if self.is_kingdom_blockaded(kingdom_id) {
            0.0
        } else {
            1.0
        }
    }

    /// Create a trade ship carrying goods between two ports. If the origin
    /// port is blockaded, the voyage is queued but cannot sail.
    pub fn start_trade_voyage(
        &mut self,
        origin_kingdom: Uuid,
        origin_port: Vec2<f32>,
        destination_kingdom: Uuid,
        destination_port: Vec2<f32>,
        cargo: Vec<CargoStack>,
        payout: u64,
        escort_kingdom: Option<Uuid>,
    ) -> Uuid {
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Trade,
            "Trade Cog".to_string(),
            origin_port,
        );
        ship.owner = Some(origin_kingdom);
        ship.cargo = cargo.clone();
        ship.route = vec![destination_port];
        let ship_id = self.add_ship(ship);
        let escort = escort_kingdom.map(|kingdom_id| {
            let mut escort_ship = Ship::new(
                Uuid::new_v4(),
                ShipKind::Sloop,
                ShipClass::Navy,
                "Escort Sloop".to_string(),
                origin_port,
            );
            escort_ship.owner = Some(kingdom_id);
            escort_ship.route = vec![destination_port];
            self.add_ship(escort_ship)
        });
        let voyage = TradeVoyage {
            id: Uuid::new_v4(),
            ship_id,
            origin: origin_kingdom,
            destination: destination_kingdom,
            cargo,
            payout,
            escort,
            settled: false,
            paid: 0,
        };
        let id = voyage.id;
        self.voyages.push(voyage);
        id
    }

    /// True when a trade port is cut off by a blockade.
    pub fn port_trade_open(&self, kingdom_id: Uuid) -> bool {
        !self.is_kingdom_blockaded(kingdom_id)
    }

    /// Advance every ship and settle trade voyages that have docked. Returns
    /// the (voyage_id, paid_coins) pairs for this tick.
    pub fn tick_ships(&mut self, dt: f32) -> Vec<(Uuid, u64)> {
        let blockaded: Vec<Uuid> = self
            .blockades
            .iter()
            .filter(|blockade| !blockade.lifted)
            .map(|blockade| blockade.target_kingdom)
            .collect();
        let mut docks = Vec::new();
        for ship in &mut self.ships {
            if ship.state == ShipState::Sailing {
                // A blockaded kingdom's ships stay in port.
                if ship.owner.is_some_and(|owner| blockaded.contains(&owner)) {
                    continue;
                }
                if ship.sail(dt) {
                    docks.push(ship.id);
                }
            }
        }
        let mut loop_restarts = Vec::new();
        for route in &mut self.patrols {
            if route.loops && docks.contains(&route.ship_id) {
                route.lap += 1;
                loop_restarts.push(route.ship_id);
            }
        }
        for ship_id in loop_restarts {
            if let Some(ship) = self.ship_mut(ship_id) {
                ship.route_index = 0;
                ship.state = ShipState::Sailing;
                ship.docked_at = None;
            }
        }
        let mut payouts = Vec::new();
        for index in 0..self.voyages.len() {
            if self.voyages[index].settled {
                continue;
            }
            let Some(ship) = self.ship(self.voyages[index].ship_id) else {
                continue;
            };
            if ship.state != ShipState::Docked {
                continue;
            }
            let blocked = self.is_kingdom_blockaded(self.voyages[index].origin)
                || self.is_kingdom_blockaded(self.voyages[index].destination);
            let raided = self.voyages[index].raided();
            let payout = self.voyages[index].payout;
            let paid = if blocked || raided { 0 } else { payout };
            self.voyages[index].settled = true;
            self.voyages[index].paid = paid;
            payouts.push((self.voyages[index].id, paid));
        }
        payouts
    }

    /// Advance sinking ships and collect floating cargo from wrecks.
    pub fn tick_sinking(&mut self, dt: f32) -> Vec<FloatingCargo> {
        let mut spawned = Vec::new();
        for ship in &mut self.ships {
            if let Some(cargo) = ship.tick_sinking(dt) {
                spawned.push(cargo);
            }
        }
        for cargo in &spawned {
            self.floating_cargo.push(cargo.clone());
            self.pending_item_drops.push(PendingItemDrop {
                pos: cargo.pos,
                items: cargo.items.clone(),
            });
        }
        self.remove_sunk_ships();
        spawned
    }

    // ---- Pirates ----

    pub fn add_cove(&mut self, name: String, pos: Vec2<f32>) -> Uuid {
        let cove = PirateCove::new(name, pos);
        let id = cove.id;
        self.coves.push(cove);
        id
    }

    /// Pick a raid target: the weakest unescorted trade ship in range, or
    /// otherwise the nearest coastal town. The crew type is chosen by the
    /// caller; it decides the crew roster and raid bonuses.
    pub fn plan_pirate_raid(
        &mut self,
        cove_id: Uuid,
        crew_type: PirateCrewType,
        towns: &[(Uuid, Vec2<f32>)],
    ) -> Option<PirateRaid> {
        let cove = self.coves.iter().find(|cove| cove.id == cove_id)?.clone();
        if self.seas_are_calm(self.day) && self.pirate_king.as_ref().is_none_or(|king| king.defeated) {
            return None;
        }
        // Prefer the weakest trade ship near the cove.
        let mut best_ship: Option<(f32, Uuid, Uuid)> = None;
        for ship in &self.ships {
            if ship.class != ShipClass::Trade || !ship.is_afloat() {
                continue;
            }
            let Some(kingdom_id) = ship.owner else {
                continue;
            };
            let distance = (ship.pos - cove.pos).magnitude();
            let score = distance + ship.hull * 0.05;
            if best_ship.is_none_or(|(best, _, _)| score < best) {
                best_ship = Some((score, ship.id, kingdom_id));
            }
        }
        let target = if let Some((_, ship_id, kingdom_id)) = best_ship {
            RaidTarget::TradeShip {
                ship_id,
                kingdom_id,
            }
        } else {
            let mut best_town: Option<(f32, Uuid, Vec2<f32>)> = None;
            for (kingdom_id, pos) in towns {
                let distance = (*pos - cove.pos).magnitude();
                if distance <= COASTAL_RAID_RANGE.max(COASTAL_RAID_RANGE)
                    && best_town.is_none_or(|(best, _, _)| distance < best)
                {
                    best_town = Some((distance, *kingdom_id, *pos));
                }
            }
            let (_, kingdom_id, pos) = best_town?;
            RaidTarget::CoastalTown { kingdom_id, pos }
        };
        let raid_ship = self.spawn_pirate_ship(cove.id, &cove.name, crew_type, cove.pos);
        let tribute = match target {
            RaidTarget::TradeShip { .. } => 40 + cove.strength as u64 * 10,
            RaidTarget::CoastalTown { .. } => 70 + cove.strength as u64 * 15,
        };
        let raid = PirateRaid {
            id: Uuid::new_v4(),
            cove_id,
            ship_id: raid_ship,
            crew_type,
            target,
            tribute,
            resolved: false,
            success: false,
        };
        let id = raid.id;
        if let Some(cove) = self.coves.iter_mut().find(|cove| cove.id == cove_id) {
            cove.raids_launched += 1;
            cove.tribute_demanded += tribute;
        }
        self.raids.push(raid);
        self.raids.iter().find(|raid| raid.id == id).cloned()
    }

    fn spawn_pirate_ship(
        &mut self,
        cove_id: Uuid,
        cove_name: &str,
        crew_type: PirateCrewType,
        pos: Vec2<f32>,
    ) -> Uuid {
        let kind = if self.coves.iter().any(|cove| cove.id == cove_id && cove.strength >= 6) {
            ShipKind::Warship
        } else {
            ShipKind::Sloop
        };
        let mut ship = Ship::new(
            Uuid::new_v4(),
            kind,
            ShipClass::Pirate,
            format!("{cove_name} Raider"),
            pos,
        );
        ship.crew = crew_type.roster(kind.crew_slots());
        self.add_ship(ship)
    }

    /// Resolve a raid. A successful raid grows the cove's strength, pays
    /// tribute, and may summon the Pirate King with his flagship.
    pub fn resolve_raid(
        &mut self,
        raid_id: Uuid,
        success: bool,
        day: u64,
        seed: &mut u64,
    ) -> Option<PirateKing> {
        let (cove_id, crew_type, ship_id, tribute, target) = {
            let raid = self.raids.iter_mut().find(|raid| raid.id == raid_id)?;
            raid.resolved = true;
            raid.success = success;
            (
                raid.cove_id,
                raid.crew_type,
                raid.ship_id,
                raid.tribute,
                raid.target.clone(),
            )
        };
        let ship_kind = self.ship(ship_id).map(|ship| ship.kind).unwrap_or(ShipKind::Sloop);
        if !success {
            if let Some(ship) = self.ship_mut(ship_id) {
                ship.damage_hull(ship.max_hull * 0.6);
            }
            return None;
        }
        let gain = raid_strength_gain(crew_type, success, ship_kind);
        let king_already_defeated = self.pirate_king.as_ref().is_none_or(|king| king.defeated);
        let mut cove_name = String::new();
        let mut should_summon_king = false;
        if let Some(cove) = self.coves.iter_mut().find(|cove| cove.id == cove_id) {
            cove.strength = cove.strength.saturating_add(gain);
            cove.raids_won += 1;
            cove.tribute_paid += tribute;
            cove_name = cove.name.clone();
            should_summon_king = cove.strength >= PIRATE_KING_RAIDS && king_already_defeated;
        }
        if let RaidTarget::TradeShip { ship_id, .. } = target {
            if let Some(ship) = self.ship_mut(ship_id) {
                ship.damage_hull(ship.max_hull);
                // Raided cargo falls out of the trade ledger.
                ship.cargo.clear();
            }
        }
        if let Some(cove) = self.coves.iter().find(|cove| cove.id == cove_id).cloned() {
            let _ = (next_rand(seed), crew_type);
            if should_summon_king {
                let flagship_id = self.spawn_king_flagship(&cove_name, cove.pos);
                let king = PirateKing {
                    cove_id,
                    flagship_id,
                    name: format!("{cove_name} Pirate King"),
                    strength: cove.strength,
                    spawned_day: day,
                    defeated: false,
                };
                self.pirate_king = Some(king.clone());
                return Some(king);
            }
        }
        None
    }

    fn spawn_king_flagship(&mut self, cove_name: &str, pos: Vec2<f32>) -> Uuid {
        let mut flagship = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Pirate,
            format!("{cove_name} Flagship"),
            pos,
        );
        flagship.crew = vec![
            CrewRole::Captain,
            CrewRole::Captain,
            CrewRole::Mage,
            CrewRole::Mage,
            CrewRole::Boarder,
            CrewRole::Boarder,
            CrewRole::Boarder,
            CrewRole::Gunner,
            CrewRole::Gunner,
            CrewRole::Gunner,
            CrewRole::Gunner,
            CrewRole::Gunner,
        ];
        flagship.hull = flagship.max_hull * 1.5;
        flagship.max_hull = flagship.hull;
        self.add_ship(flagship)
    }

    /// Defeat the Pirate King: the seas stay calm for [`CALM_DAYS`], his
    /// flagship is sunk and the unique crew relic drops at his position.
    pub fn defeat_pirate_king(&mut self, day: u64) -> Option<CrewRelicDrop> {
        let king = self.pirate_king.as_mut()?;
        if king.defeated {
            return None;
        }
        king.defeated = true;
        self.day = self.day.max(day);
        let flagship_id = king.flagship_id;
        let cove_id = king.cove_id;
        let pos = self
            .ship(flagship_id)
            .map(|ship| ship.pos)
            .unwrap_or(Vec2::zero());
        if let Some(ship) = self.ship_mut(flagship_id) {
            ship.hull = 0.0;
            ship.state = ShipState::Sinking {
                remaining: SINK_SECONDS * 0.5,
            };
            ship.cargo = vec![CargoStack {
                item: CREW_RELIC_ITEM.to_string(),
                amount: 1,
            }];
        }
        if let Some(cove) = self.coves.iter_mut().find(|cove| cove.id == cove_id) {
            cove.strength = 0;
            cove.king_defeated_day = Some(day);
        }
        self.seas_calm_until = day + CALM_DAYS;
        let drop = CrewRelicDrop {
            item: CREW_RELIC_ITEM.to_string(),
            amount: 1,
            pos,
        };
        self.pending_item_drops.push(PendingItemDrop {
            pos,
            items: vec![CargoStack {
                item: drop.item.clone(),
                amount: drop.amount,
            }],
        });
        Some(drop)
    }

    pub fn seas_are_calm(&self, day: u64) -> bool {
        day < self.seas_calm_until
    }

    // ---- Boarding ----

    /// Throw a grapple line. Returns the boarding action when the ships are in
    /// grapple range; both ships become grappled.
    pub fn grapple(&mut self, attacker_ship: Uuid, defender_ship: Uuid) -> Option<Uuid> {
        if attacker_ship == defender_ship {
            return None;
        }
        let attacker_pos = self.ship(attacker_ship)?.pos;
        let defender = self.ship(defender_ship)?;
        if !defender.is_afloat() {
            return None;
        }
        if (attacker_pos - defender.pos).magnitude() > GRAPPLE_RANGE {
            return None;
        }
        if let Some(ship) = self.ship_mut(attacker_ship) {
            if ship.is_afloat() {
                ship.state = ShipState::Grappled;
            }
        }
        if let Some(ship) = self.ship_mut(defender_ship) {
            ship.state = ShipState::Grappled;
        }
        let action = BoardingAction {
            id: Uuid::new_v4(),
            attacker_ship,
            defender_ship,
            grappling: true,
            boarded: false,
            party: Vec::new(),
            rounds: 0,
            finished: false,
        };
        let id = action.id;
        self.boarding_actions.push(action);
        Some(id)
    }

    /// Board a grappled ship: the boarding party crosses from the attacker to
    /// the defender's deck. Returns the transferred party.
    pub fn board(&mut self, action_id: Uuid, party_size: usize) -> Option<Vec<CrewRole>> {
        let action = self.boarding_actions.iter().find(|a| a.id == action_id)?.clone();
        if !action.grappling || action.boarded || action.finished || party_size == 0 {
            return None;
        }
        let attacker_pos = self.ship(action.attacker_ship)?.pos;
        let defender_pos = self.ship(action.defender_ship)?.pos;
        if (attacker_pos - defender_pos).magnitude() > BOARDING_RANGE {
            return None;
        }
        let attacker = self.ship_mut(action.attacker_ship)?;
        // Keep the captain on deck if possible; send marines and boarders first.
        let mut party = Vec::new();
        for _ in 0..party_size {
            let index = attacker
                .crew
                .iter()
                .position(|role| role.is_boarder())
                .or_else(|| {
                    attacker
                        .crew
                        .iter()
                        .position(|role| *role != CrewRole::Captain)
                });
            let Some(index) = index else {
                break;
            };
            party.push(attacker.crew.remove(index));
        }
        if party.is_empty() {
            return None;
        }
        let defender = self.ship_mut(action.defender_ship)?;
        defender.boarding_party.extend(party.iter().copied());
        let action = self.boarding_actions.iter_mut().find(|a| a.id == action_id)?;
        action.party = party.clone();
        action.boarded = true;
        Some(party)
    }

    /// Fight one round of deck combat. Hull damage follows a successful
    /// capture; the boarding party stays on deck until the fight ends.
    pub fn boarding_round(&mut self, action_id: Uuid, seed: &mut u64) -> Option<BoardingResult> {
        let action = self.boarding_actions.iter().find(|a| a.id == action_id)?.clone();
        if !action.boarded || action.finished {
            return None;
        }
        let party_power: f32 = action.party.iter().map(|role| role.power()).sum();
        let defender = self.ship(action.defender_ship)?.clone();
        let defender_power: f32 = defender
            .crew
            .iter()
            .chain(defender.boarding_party.iter())
            .map(|role| role.power())
            .sum();
        let roll = 0.85 + next_rand(seed) * 0.3;
        let attacker_power = party_power * roll;
        let attackers_lost = if attacker_power < defender_power {
            1.min(action.party.len())
        } else {
            0
        };
        let defenders_lost = if attacker_power >= defender_power {
            (defender.crew.len() + defender.boarding_party.len()).min(1)
        } else {
            0
        };
        let captured = attacker_power > defender_power && defender.crew.is_empty() && defender.boarding_party.is_empty();
        let hull_damage = if attacker_power >= defender_power {
            (attacker_power * 0.5).max(4.0)
        } else {
            0.0
        };
        {
            let defender = self.ship_mut(action.defender_ship)?;
            for _ in 0..defenders_lost {
                if defender.crew.pop().is_none() {
                    defender.boarding_party.pop();
                }
            }
            if hull_damage > 0.0 {
                defender.damage_hull(hull_damage);
            }
        }
        if attackers_lost > 0 {
            let defender = self.ship_mut(action.defender_ship)?;
            defender.boarding_party.pop();
        }
        let (winner_party, attacker_id, defender_id) = {
            let action_mut = self.boarding_actions.iter_mut().find(|a| a.id == action_id)?;
            action_mut.rounds += 1;
            if attackers_lost > 0 {
                action_mut.party.pop();
            }
            (
                action_mut.party.clone(),
                action_mut.attacker_ship,
                action_mut.defender_ship,
            )
        };
        let defender_now = self.ship(defender_id)?;
        let deck_clear = defender_now.crew.is_empty() && defender_now.boarding_party.is_empty();
        let finished = deck_clear || winner_party.is_empty();
        if let Some(action_mut) = self.boarding_actions.iter_mut().find(|a| a.id == action_id) {
            action_mut.finished = finished;
        }
        if finished {
            if deck_clear && !winner_party.is_empty() {
                // The captured ship's remaining crew joins the attacker.
                if let Some(attacker) = self.ship_mut(attacker_id) {
                    attacker.crew.extend(winner_party.clone());
                    attacker.state = ShipState::Sailing;
                }
                if let Some(defender) = self.ship_mut(defender_id) {
                    defender.boarding_party.clear();
                    defender.state = ShipState::Grappled;
                }
            } else {
                // Repelled: survivors return to their own ship.
                if let Some(attacker) = self.ship_mut(attacker_id) {
                    attacker.crew.extend(winner_party);
                    attacker.state = ShipState::Sailing;
                }
                if let Some(defender) = self.ship_mut(defender_id) {
                    for role in defender.boarding_party.drain(..) {
                        defender.crew.push(role);
                    }
                    defender.state = ShipState::Sailing;
                }
            }
        }
        Some(BoardingResult {
            action_id,
            attacker_power,
            defender_power,
            hull_damage,
            attackers_lost,
            defenders_lost,
            captured,
        })
    }

    // ---- Night encounters ----

    /// Advance night-sea encounters. Ghost ships appear at night in fog,
    /// mermaids appear at night near players, and sea serpents follow ships in
    /// deep water at any hour. Returns the encounters active after this tick.
    pub fn tick_night_encounters(
        &mut self,
        dt: f32,
        conditions: SeaConditions,
        player: Option<(Uuid, Vec2<f32>)>,
        seed: &mut u64,
    ) -> Vec<NightEncounter> {
        self.encounter_clock += dt;
        let night = conditions.is_night();
        // Move existing encounters toward their target.
        if let Some((player_id, player_pos)) = player {
            for encounter in &mut self.encounters {
                match encounter.kind {
                    NightEncounterKind::Mermaid => {
                        if encounter.target_player == Some(player_id) && encounter.active {
                            let lure = Vec2::new(
                                (player_pos.x - encounter.pos.x).signum() * -1.0,
                                (player_pos.y - encounter.pos.y).signum() * -1.0,
                            );
                            encounter.pos += lure * (MERMAID_PULL_SPEED * dt * 0.25);
                            encounter.luring = true;
                            if (encounter.pos - player_pos).magnitude() <= MERMAID_GRAB_RANGE {
                                encounter.grabbed = true;
                            }
                        }
                    }
                    NightEncounterKind::GhostShip => {
                        if encounter.target_player == Some(player_id) && encounter.active {
                            let delta = encounter.pos - player_pos;
                            let distance = delta.magnitude();
                            if distance > 0.001 {
                                encounter.pos =
                                    player_pos + delta / distance * GHOST_SHIP_DISTANCE;
                            }
                        }
                    }
                    NightEncounterKind::SeaSerpent => {}
                }
            }
        }
        // Serpents follow their target ship.
        let ship_positions: BTreeMap<Uuid, Vec2<f32>> = self
            .ships
            .iter()
            .filter(|ship| ship.is_afloat())
            .map(|ship| (ship.id, ship.pos))
            .collect();
        for encounter in &mut self.encounters {
            if encounter.kind == NightEncounterKind::SeaSerpent && encounter.active {
                if let Some(ship_pos) = encounter.target_ship.and_then(|id| ship_positions.get(&id).copied()) {
                    let delta = encounter.pos - ship_pos;
                    let distance = delta.magnitude();
                    if distance > 0.001 {
                        encounter.pos = ship_pos + delta / distance * SERPENT_FOLLOW_DISTANCE;
                    }
                }
            }
        }
        if self.encounter_clock < NIGHT_ENCOUNTER_INTERVAL {
            return self.active_encounters();
        }
        self.encounter_clock = 0.0;
        // Ghost ship: only at night in fog.
        if night
            && conditions.fog
            && !self
                .encounters
                .iter()
                .any(|e| e.kind == NightEncounterKind::GhostShip && e.active)
        {
            let base = player.map(|(_, pos)| pos).unwrap_or_else(Vec2::zero);
            let offset = Vec2::new(
                (next_rand(seed) * 2.0 - 1.0) * GHOST_SHIP_DISTANCE,
                (next_rand(seed) * 2.0 - 1.0) * GHOST_SHIP_DISTANCE,
            );
            self.encounters.push(NightEncounter {
                id: Uuid::new_v4(),
                kind: NightEncounterKind::GhostShip,
                pos: base + offset,
                target_player: player.map(|(id, _)| id),
                target_ship: None,
                luring: false,
                grabbed: false,
                active: true,
            });
            self.pending_npc_spawns.push(PendingNpcSpawn {
                npc: NavalNpcKind::GhostShip,
                pos: base + offset,
            });
        }
        // Mermaid: only at night near a player on or in the water.
        if night
            && player.is_some()
            && !self
                .encounters
                .iter()
                .any(|e| e.kind == NightEncounterKind::Mermaid && e.active)
        {
            let (player_id, player_pos) = player.unwrap();
            let offset = Vec2::new(
                (next_rand(seed) * 2.0 - 1.0) * 10.0,
                (next_rand(seed) * 2.0 - 1.0) * 10.0,
            );
            self.encounters.push(NightEncounter {
                id: Uuid::new_v4(),
                kind: NightEncounterKind::Mermaid,
                pos: player_pos + offset,
                target_player: Some(player_id),
                target_ship: None,
                luring: true,
                grabbed: false,
                active: true,
            });
            self.pending_npc_spawns.push(PendingNpcSpawn {
                npc: NavalNpcKind::Mermaid,
                pos: player_pos + offset,
            });
        }
        // Sea serpent: only in deep water, follows a sailing ship.
        if conditions.deep_water
            && !self
                .encounters
                .iter()
                .any(|e| e.kind == NightEncounterKind::SeaSerpent && e.active)
        {
            if let Some(ship) = self
                .ships
                .iter()
                .find(|ship| matches!(ship.state, ShipState::Sailing))
                .cloned()
            {
                let behind = Vec2::new(-ship.heading.cos(), -ship.heading.sin()) * SERPENT_FOLLOW_DISTANCE;
                let pos = ship.pos + behind;
                self.encounters.push(NightEncounter {
                    id: Uuid::new_v4(),
                    kind: NightEncounterKind::SeaSerpent,
                    pos,
                    target_player: None,
                    target_ship: Some(ship.id),
                    luring: false,
                    grabbed: false,
                    active: true,
                });
                self.pending_npc_spawns.push(PendingNpcSpawn {
                    npc: NavalNpcKind::SeaSerpent,
                    pos,
                });
            }
        }
        self.active_encounters()
    }

    fn active_encounters(&self) -> Vec<NightEncounter> {
        self.encounters
            .iter()
            .filter(|encounter| encounter.active)
            .cloned()
            .collect()
    }

    /// Direction a mermaid pulls a player this tick.
    pub fn mermaid_pull(&self, encounter: &NightEncounter, player_pos: Vec2<f32>, dt: f32) -> Vec2<f32> {
        if encounter.kind != NightEncounterKind::Mermaid || !encounter.luring || !encounter.active {
            return Vec2::zero();
        }
        let delta = encounter.pos - player_pos;
        let distance = delta.magnitude();
        if distance <= 0.001 || encounter.grabbed {
            return Vec2::zero();
        }
        delta / distance * (MERMAID_PULL_SPEED * dt)
    }

    /// Defeat an encounter and roll its drop table.
    pub fn defeat_encounter(&mut self, encounter_id: Uuid, seed: &mut u64) -> Option<Vec<CargoStack>> {
        let encounter = self
            .encounters
            .iter_mut()
            .find(|encounter| encounter.id == encounter_id && encounter.active)?;
        encounter.active = false;
        let npc = match encounter.kind {
            NightEncounterKind::GhostShip => NavalNpcKind::GhostShip,
            NightEncounterKind::Mermaid => NavalNpcKind::Mermaid,
            NightEncounterKind::SeaSerpent => NavalNpcKind::SeaSerpent,
        };
        let drops = roll_drops(&npc.drops(), seed);
        let pos = encounter.pos;
        self.pending_item_drops.push(PendingItemDrop {
            pos,
            items: drops.clone(),
        });
        Some(drops)
    }

    /// Record raid loot from a sunken pirate ship onto the sea.
    pub fn spawn_floating_cargo(&mut self, ship_id: Uuid) -> Option<FloatingCargo> {
        let ship = self.ship_mut(ship_id)?;
        ship.damage_hull(ship.hull.max(1.0));
        let ShipState::Sinking { remaining } = ship.state else {
            return None;
        };
        let cargo = ship.tick_sinking(remaining + 0.001)?;
        self.floating_cargo.push(cargo.clone());
        self.pending_item_drops.push(PendingItemDrop {
            pos: cargo.pos,
            items: cargo.items.clone(),
        });
        self.remove_sunk_ships();
        Some(cargo)
    }

    /// Drop of a naval NPC kind, rolled with a seed.
    pub fn npc_drops(npc: NavalNpcKind, seed: &mut u64) -> Vec<CargoStack> {
        roll_drops(&npc.drops(), seed)
    }
}

impl TradeVoyage {
    /// A trade voyage is raided when its ship was sunk or its cargo taken.
    pub fn raided(&self) -> bool {
        self.cargo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kingdom::{Kingdom, LandClaim};

    fn kingdom(name: &str, harbour: bool) -> Kingdom {
        let id = Uuid::new_v4();
        let mut kingdom = Kingdom::new(
            id,
            name.to_string(),
            Uuid::new_v4(),
            "Ruler".to_string(),
            LandClaim::new(vek::Vec3::new(0, 0, 64), 24),
            0,
        );
        if harbour {
            kingdom.town_buildings.push(crate::kingdom::TownBuilding {
                kind: TownBuildingKind::Shipyard,
                pos: vek::Vec3::new(4, 4, 64),
                level: 1,
                price: 0,
                stock: BTreeMap::new(),
                staffed: false,
                last_magic_week: 0,
                completed_day: 0,
            });
        }
        kingdom
    }

    fn fill_storehouse(kingdom: &mut Kingdom) {
        kingdom.treasury = 10_000;
        kingdom.storehouse.insert("common.items.log.wood".into(), 500);
        kingdom.storehouse.insert("common.items.crafting_ing.cloth.linen".into(), 500);
        kingdom.storehouse.insert("common.items.mineral.ingot.iron".into(), 500);
    }

    #[test]
    fn shipyard_needs_a_harbour_and_crafts_ships() {
        let mut inland = kingdom("Inland", false);
        fill_storehouse(&mut inland);
        let mut state = NavyState::new();
        assert_eq!(
            state.build_ship(&mut inland, ShipKind::Sloop, 0),
            Err(ShipyardError::NoHarbour)
        );
        let mut coastal = kingdom("Coastal", true);
        fill_storehouse(&mut coastal);
        for kind in ShipKind::ALL {
            let ship_id = state.build_ship(&mut coastal, kind, 0).unwrap();
            let ship = state.ship(ship_id).unwrap();
            assert_eq!(ship.kind, kind);
            assert_eq!(ship.owner, Some(coastal.id));
            assert!(ship.manned_sails() > 0, "{kind:?} sails are manned");
            assert!(ship.manned_guns() > 0, "{kind:?} guns are manned");
            assert!(ship.wake_strength() >= 0.0);
        }
        assert_eq!(state.ships.len(), 3);
        coastal.treasury = 0;
        assert_eq!(
            state.build_ship(&mut coastal, ShipKind::Warship, 0),
            Err(ShipyardError::NotEnoughCoins { need: 320 })
        );
    }

    #[test]
    fn ships_sail_a_route_and_dock() {
        let mut state = NavyState::new();
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Swift".into(),
            Vec2::new(0.0, 0.0),
        );
        ship.route = vec![Vec2::new(30.0, 0.0), Vec2::new(60.0, 0.0)];
        let id = state.add_ship(ship);
        let mut docked = false;
        for _ in 0..400 {
            let _ = state.tick_ships(0.5);
            if state.ship(id).unwrap().state == ShipState::Docked {
                docked = true;
                break;
            }
        }
        assert!(docked, "ship must reach its final waypoint and dock");
        let ship = state.ship(id).unwrap();
        assert_eq!(ship.pos, Vec2::new(60.0, 0.0));
        assert_eq!(ship.docked_at, Some(Vec2::new(60.0, 0.0)));
    }

    #[test]
    fn blockaded_port_can_sail_again_after_lift() {
        let mut state = NavyState::new();
        let attacker = Uuid::new_v4();
        let target = Uuid::new_v4();
        let mut port = Vec2::new(0.0, 0.0);
        let ship_id = state.start_trade_voyage(
            target,
            port,
            Uuid::new_v4(),
            Vec2::new(40.0, 0.0),
            vec![CargoStack { item: "common.items.log.wood".into(), amount: 4 }],
            50,
            None,
        );
        let blockade = state
            .start_blockade(attacker, target, port, vec![Uuid::new_v4()], 1)
            .unwrap();
        assert!(state.is_kingdom_blockaded(target));
        for _ in 0..100 {
            state.tick_ships(0.5);
        }
        assert!(
            state.ship(state.voyages[0].ship_id).unwrap().pos == port,
            "blockaded ship stays in port"
        );
        assert_eq!(state.trades_paid_for(&state.voyages[0]), 0);
        // Lift the blockade: the trade ship can sail and pay out.
        assert!(state.lift_blockade(blockade.id));
        assert!(!state.is_kingdom_blockaded(target));
        let mut paid = 0;
        for _ in 0..200 {
            for (voyage_id, coins) in state.tick_ships(0.5) {
                if voyage_id == state.voyages[0].id {
                    paid = coins;
                }
            }
            if paid > 0 {
                break;
            }
        }
        assert_eq!(paid, 50, "trade pays out after the blockade is lifted");
        let _ = (ship_id, &mut port);
    }

    #[test]
    fn blockade_cuts_a_ports_trade() {
        let mut state = NavyState::new();
        let attacker = Uuid::new_v4();
        let port_kingdom = Uuid::new_v4();
        let origin_port = Vec2::new(0.0, 0.0);
        let destination_port = Vec2::new(20.0, 0.0);
        let voyage_id = state.start_trade_voyage(
            port_kingdom,
            origin_port,
            Uuid::new_v4(),
            destination_port,
            vec![CargoStack { item: "common.items.log.wood".into(), amount: 6 }],
            80,
            None,
        );
        // Without a blockade the trade pays out on arrival.
        let mut paid = 0;
        for _ in 0..200 {
            for (id, coins) in state.tick_ships(0.5) {
                if id == voyage_id {
                    paid = coins;
                }
            }
        }
        assert_eq!(paid, 80);
        assert_eq!(state.trade_multiplier(port_kingdom), 1.0);

        let other_port = Vec2::new(0.0, 10.0);
        let voyage_two = state.start_trade_voyage(
            port_kingdom,
            other_port,
            Uuid::new_v4(),
            Vec2::new(20.0, 10.0),
            vec![CargoStack { item: "common.items.log.wood".into(), amount: 6 }],
            80,
            None,
        );
        state.start_blockade(attacker, port_kingdom, other_port, vec![Uuid::new_v4()], 1);
        assert_eq!(state.trade_multiplier(port_kingdom), 0.0);
        let mut paid_two = u64::MAX;
        for _ in 0..200 {
            for (id, coins) in state.tick_ships(0.5) {
                if id == voyage_two {
                    paid_two = coins;
                }
            }
        }
        assert!(
            paid_two == 0 || paid_two == u64::MAX,
            "blockaded port earns no trade coins"
        );
        assert_eq!(state.voyages[1].paid, 0);
    }

    #[test]
    fn escorts_join_trade_voyages() {
        let mut state = NavyState::new();
        let navy = Uuid::new_v4();
        let merchant = Uuid::new_v4();
        let voyage_id = state.start_trade_voyage(
            merchant,
            Vec2::new(0.0, 0.0),
            Uuid::new_v4(),
            Vec2::new(15.0, 0.0),
            vec![CargoStack { item: "common.items.log.wood".into(), amount: 4 }],
            60,
            Some(navy),
        );
        let voyage = state.voyages.iter().find(|v| v.id == voyage_id).unwrap();
        let escort_id = voyage.escort.unwrap();
        let escort = state.ship(escort_id).unwrap();
        assert_eq!(escort.class, ShipClass::Navy);
        assert_eq!(escort.owner, Some(navy));
    }

    #[test]
    fn navy_ranks_rise_from_deckhand_to_admiral() {
        let mut state = NavyState::new();
        let player = Uuid::new_v4();
        let kingdom_id = Uuid::new_v4();
        let rank = state.award_service(player, kingdom_id, 0);
        assert_eq!(rank, None);
        assert_eq!(state.career(player).unwrap().rank, NavyRank::Deckhand);
        state.award_service(player, kingdom_id, 25);
        assert_eq!(state.career(player).unwrap().rank, NavyRank::AbleSeaman);
        state.award_service(player, kingdom_id, 2000);
        assert_eq!(state.career(player).unwrap().rank, NavyRank::Admiral);
        for pair in NavyRank::ALL.windows(2) {
            assert!(pair[0].min_service() < pair[1].min_service());
        }
    }

    #[test]
    fn patrol_routes_loop_between_ports() {
        let mut state = NavyState::new();
        let kingdom_id = Uuid::new_v4();
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Patrol".into(),
            Vec2::new(0.0, 0.0),
        );
        ship.owner = Some(kingdom_id);
        let ship_id = state.add_ship(ship);
        assert!(
            state
                .set_patrol(
                    kingdom_id,
                    ship_id,
                    vec![Vec2::new(12.0, 0.0), Vec2::new(12.0, 12.0)]
                )
                .is_some()
        );
        let mut visited_second = false;
        let mut restarted = false;
        for _ in 0..200 {
            state.tick_ships(0.5);
            let ship = state.ship(ship_id).unwrap();
            if ship.pos == Vec2::new(12.0, 12.0) {
                visited_second = true;
            }
            let patrol = &state.patrols[0];
            if patrol.lap >= 1 {
                restarted = true;
            }
            if visited_second && restarted {
                break;
            }
            assert_eq!(ship.owner, Some(kingdom_id));
        }
        let final_ship = state.ship(ship_id).unwrap();
        assert!(
            visited_second,
            "patrol reaches the second port (pos {:?}, state {:?}, lap {})",
            final_ship.pos, final_ship.state, state.patrols[0].lap
        );
        assert!(restarted, "patrol loops back to the first port");
    }

    #[test]
    fn pirate_raid_picks_a_target_and_crew_type() {
        let mut state = NavyState::new();
        let cove_id = state.add_cove("Cormorant Cove".into(), Vec2::new(0.0, 0.0));
        let merchant = Uuid::new_v4();
        let voyage_id = state.start_trade_voyage(
            merchant,
            Vec2::new(5.0, 0.0),
            Uuid::new_v4(),
            Vec2::new(50.0, 0.0),
            vec![CargoStack { item: "common.items.log.wood".into(), amount: 8 }],
            70,
            None,
        );
        let ship_id = state
            .voyages
            .iter()
            .find(|voyage| voyage.id == voyage_id)
            .unwrap()
            .ship_id;
        let towns = [(Uuid::new_v4(), Vec2::new(20.0, 0.0))];
        let raid = state
            .plan_pirate_raid(cove_id, PirateCrewType::Boarders, &towns)
            .unwrap();
        assert_eq!(raid.crew_type, PirateCrewType::Boarders);
        assert!(matches!(
            raid.target,
            RaidTarget::TradeShip { ship_id: id, .. } if id == ship_id
        ));
        let pirate_ship = state.ship(raid.ship_id).unwrap();
        assert_eq!(pirate_ship.class, ShipClass::Pirate);
        assert!(pirate_ship.crew.contains(&CrewRole::Boarder));
        assert!(state.coves[0].hidden);
        assert_eq!(state.coves[0].tribute_demanded, raid.tribute);
    }

    #[test]
    fn pirate_raid_without_trade_ships_targets_coastal_town() {
        let mut state = NavyState::new();
        let cove_id = state.add_cove("Wreckers Rest".into(), Vec2::new(0.0, 0.0));
        let town_kingdom = Uuid::new_v4();
        let towns = [(town_kingdom, Vec2::new(30.0, 0.0))];
        let raid = state
            .plan_pirate_raid(cove_id, PirateCrewType::Spellcasters, &towns)
            .unwrap();
        assert!(matches!(
            raid.target,
            RaidTarget::CoastalTown { kingdom_id, .. } if kingdom_id == town_kingdom
        ));
        let pirate_ship = state.ship(raid.ship_id).unwrap();
        assert!(pirate_ship.crew.contains(&CrewRole::Mage));
        assert!(PirateCrewType::Spellcasters.town_bonus() > PirateCrewType::Gunners.town_bonus());
        // Out-of-range towns cannot be raided.
        let far_towns = [(Uuid::new_v4(), Vec2::new(500.0, 500.0))];
        let mut empty_state = NavyState::new();
        let empty_cove = empty_state.add_cove("Remote".into(), Vec2::new(0.0, 0.0));
        assert!(empty_state.plan_pirate_raid(empty_cove, PirateCrewType::Gunners, &far_towns).is_none());
    }

    #[test]
    fn pirate_king_spawns_after_enough_raids_and_drops_crew_relic() {
        let mut state = NavyState::new();
        let cove_id = state.add_cove("Black Reef".into(), Vec2::new(0.0, 0.0));
        let towns = [(Uuid::new_v4(), Vec2::new(10.0, 0.0))];
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut king = None;
        for day in 1..=PIRATE_KING_RAIDS as u64 {
            let raid = state
                .plan_pirate_raid(cove_id, PirateCrewType::Boarders, &towns)
                .unwrap();
            let spawned = state.resolve_raid(raid.id, true, day, &mut seed);
            assert!(spawned.is_some() || day < PIRATE_KING_RAIDS as u64 || king.is_some());
            if spawned.is_some() {
                king = spawned;
            }
        }
        let king = king.expect("Pirate King spawns after enough raids");
        assert_eq!(king.cove_id, cove_id);
        assert!(!king.defeated);
        let flagship = state.ship(king.flagship_id).unwrap();
        assert_eq!(flagship.kind, ShipKind::Warship);
        assert_eq!(flagship.class, ShipClass::Pirate);
        assert!(flagship.max_hull > ShipKind::Warship.max_hull());
        // Defeating the king calms the seas and drops the unique crew relic.
        let drop = state.defeat_pirate_king(10).unwrap();
        assert_eq!(drop.item, CREW_RELIC_ITEM);
        assert_eq!(drop.amount, 1);
        assert!(state.seas_are_calm(12));
        assert!(!state.seas_are_calm(10 + CALM_DAYS));
        let drops = NavalNpcKind::PirateKing.drops();
        assert!(drops.iter().any(|entry| entry.item == CREW_RELIC_ITEM && entry.chance >= 1.0));
        // No new raid starts while the seas are calm.
        assert!(
            state
                .plan_pirate_raid(cove_id, PirateCrewType::Gunners, &towns)
                .is_none()
        );
    }

    #[test]
    fn boarding_transfers_a_party_and_sinks_into_floating_cargo() {
        let mut state = NavyState::new();
        let mut attacker = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Pirate,
            "Raider".into(),
            Vec2::new(0.0, 0.0),
        );
        attacker.crew = vec![
            CrewRole::Captain,
            CrewRole::Boarder,
            CrewRole::Boarder,
            CrewRole::Marine,
            CrewRole::Marine,
            CrewRole::Gunner,
            CrewRole::Gunner,
            CrewRole::Gunner,
            CrewRole::Gunner,
            CrewRole::Deckhand,
            CrewRole::Deckhand,
            CrewRole::Deckhand,
        ];
        let attacker_id = state.add_ship(attacker);
        let mut defender = Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Trade,
            "Merchant".into(),
            Vec2::new(5.0, 0.0),
        );
        defender.crew = vec![CrewRole::Deckhand];
        defender.cargo = vec![CargoStack {
            item: "common.items.food.cheese".into(),
            amount: 5,
        }];
        let defender_id = state.add_ship(defender);

        let action_id = state.grapple(attacker_id, defender_id).unwrap();
        assert_eq!(state.ship(attacker_id).unwrap().state, ShipState::Grappled);
        let before = state.ship(attacker_id).unwrap().crew.len();
        let party = state.board(action_id, 3).unwrap();
        assert!(!party.is_empty());
        assert_eq!(party.len(), 3);
        assert_eq!(state.ship(attacker_id).unwrap().crew.len(), before - 3);
        assert_eq!(state.ship(defender_id).unwrap().boarding_party.len(), 3);

        let mut seed = 7u64;
        let mut result = None;
        for _ in 0..10 {
            if let Some(next) = state.boarding_round(action_id, &mut seed) {
                result = Some(next);
                if state.boarding_actions[0].finished {
                    break;
                }
            }
        }
        let result = result.expect("boarding round resolves");
        assert!(result.attacker_power > 0.0);
        assert!(result.hull_damage > 0.0 || result.attackers_lost > 0);

        // Sink the defender: floating cargo appears after the sink timer.
        let defender = state.ship_mut(defender_id).unwrap();
        defender.damage_hull(10_000.0);
        assert!(matches!(defender.state, ShipState::Sinking { .. }));
        let mut cargo = None;
        for _ in 0..100 {
            if let Some(done) = state.tick_sinking(1.0).into_iter().next() {
                cargo = Some(done);
                break;
            }
        }
        let cargo = cargo.expect("a sunken ship leaves floating cargo");
        assert_eq!(cargo.pos, Vec2::new(5.0, 0.0));
        assert!(!cargo.items.is_empty());
        assert!(state.floating_cargo.iter().any(|c| c.ship_id == defender_id));
        assert!(state.ship(defender_id).is_none(), "sunk ship is removed");
    }

    #[test]
    fn night_ghost_ship_and_mermaid_spawn_only_at_night() {
        let mut state = NavyState::new();
        let player = Uuid::new_v4();
        let player_pos = Vec2::new(0.0, 0.0);
        let mut seed = 99u64;
        // Daytime, fog, deep water: no ghost ship and no mermaid.
        let day = SeaConditions {
            time_of_day: 0.5,
            fog: true,
            deep_water: true,
        };
        state.tick_night_encounters(30.0, day, Some((player, player_pos)), &mut seed);
        assert!(!state
            .encounters
            .iter()
            .any(|e| e.kind == NightEncounterKind::GhostShip || e.kind == NightEncounterKind::Mermaid));

        // Night without fog: a mermaid appears and lures the player.
        let night_clear = SeaConditions {
            time_of_day: 0.0,
            fog: false,
            deep_water: false,
        };
        state.tick_night_encounters(30.0, night_clear, Some((player, player_pos)), &mut seed);
        assert!(state
            .encounters
            .iter()
            .any(|e| e.kind == NightEncounterKind::Mermaid && e.active));
        assert!(!state
            .encounters
            .iter()
            .any(|e| e.kind == NightEncounterKind::GhostShip));
        let mermaid = state
            .encounters
            .iter()
            .find(|e| e.kind == NightEncounterKind::Mermaid)
            .unwrap()
            .clone();
        let pull = state.mermaid_pull(&mermaid, player_pos, 1.0);
        assert!(pull.magnitude() > 0.0, "mermaid pulls the player toward her");

        // Night in fog: a ghost ship appears.
        let night_fog = SeaConditions {
            time_of_day: 0.1,
            fog: true,
            deep_water: false,
        };
        state.tick_night_encounters(30.0, night_fog, Some((player, player_pos)), &mut seed);
        assert!(state
            .encounters
            .iter()
            .any(|e| e.kind == NightEncounterKind::GhostShip && e.active));

        // Defeating the mermaid rolls her own drop table.
        let mut drops = Vec::new();
        for attempt in 1..=100u64 {
            let mut roll_seed = attempt * 7919;
            let rolled = roll_drops(&NavalNpcKind::Mermaid.drops(), &mut roll_seed);
            if rolled.iter().any(|stack| stack.item == MERMAID_PEARL_ITEM) {
                drops = rolled;
                break;
            }
        }
        assert!(drops.iter().any(|stack| stack.item == MERMAID_PEARL_ITEM));
        let defeated = state.defeat_encounter(mermaid.id, &mut seed).unwrap();
        assert!(defeated
            .iter()
            .all(|stack| NavalNpcKind::Mermaid.drops().iter().any(|entry| entry.item == stack.item)));
    }

    #[test]
    fn sea_serpent_follows_a_ship_in_deep_water() {
        let mut state = NavyState::new();
        let ship_id = state.add_ship(Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Trade,
            "Merchant".into(),
            Vec2::new(50.0, 50.0),
        ));
        let mut seed = 11u64;
        let deep = SeaConditions {
            time_of_day: 0.5,
            fog: false,
            deep_water: true,
        };
        state.tick_night_encounters(30.0, deep, None, &mut seed);
        let serpent = state
            .encounters
            .iter()
            .find(|e| e.kind == NightEncounterKind::SeaSerpent)
            .expect("serpent spawns in deep water")
            .clone();
        assert_eq!(serpent.target_ship, Some(ship_id));
        // Move the ship and tick: the serpent stays behind the ship.
        state.ship_mut(ship_id).unwrap().pos = Vec2::new(70.0, 50.0);
        state.tick_night_encounters(1.0, deep, None, &mut seed);
        let serpent_now = state
            .encounters
            .iter()
            .find(|e| e.kind == NightEncounterKind::SeaSerpent)
            .unwrap();
        assert!(
            ((serpent_now.pos - Vec2::new(70.0, 50.0)).magnitude() - SERPENT_FOLLOW_DISTANCE).abs()
                < 0.01
        );
        let defeated = state.defeat_encounter(serpent.id, &mut seed).unwrap();
        assert!(defeated.iter().all(|stack| NavalNpcKind::SeaSerpent
            .drops()
            .iter()
            .any(|entry| entry.item == stack.item)));
        let mut fang_found = false;
        for attempt in 1..=100u64 {
            let mut roll_seed = attempt * 104_729;
            if roll_drops(&NavalNpcKind::SeaSerpent.drops(), &mut roll_seed)
                .iter()
                .any(|stack| stack.item == SERPENT_FANG_ITEM)
            {
                fang_found = true;
                break;
            }
        }
        assert!(fang_found, "serpent table can drop a serpent fang");
        // Shallow water spawns no serpent.
        let mut shallow_state = NavyState::new();
        shallow_state.add_ship(Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Coaster".into(),
            Vec2::new(0.0, 0.0),
        ));
        let shallow = SeaConditions {
            time_of_day: 0.5,
            fog: false,
            deep_water: false,
        };
        shallow_state.tick_night_encounters(30.0, shallow, None, &mut seed);
        assert!(shallow_state
            .encounters
            .iter()
            .all(|e| e.kind != NightEncounterKind::SeaSerpent));
    }

    #[test]
    fn spawn_queues_cover_ships_crew_cargo_and_night_creatures() {
        let mut state = NavyState::new();
        let mut ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::TradeCog,
            ShipClass::Trade,
            "Merchant".into(),
            Vec2::new(20.0, 20.0),
        );
        ship.crew = default_crew(ShipKind::TradeCog);
        ship.cargo = vec![CargoStack {
            item: "common.items.log.wood".into(),
            amount: 6,
        }];
        let ship_id = state.add_ship(ship);
        assert!(state
            .pending_ship_spawns
            .iter()
            .any(|spawn| spawn.ship_id == ship_id && spawn.kind == ShipKind::TradeCog));
        assert!(state
            .pending_npc_spawns
            .iter()
            .any(|spawn| spawn.npc == NavalNpcKind::NavyCaptain));

        // A sinking ship queues its cargo as real item drops.
        state.ship_mut(ship_id).unwrap().damage_hull(10_000.0);
        let dropped = state.tick_sinking(SINK_SECONDS + 1.0);
        assert_eq!(dropped.len(), 1);
        assert!(state.pending_item_drops.iter().any(|drop| drop
            .items
            .iter()
            .any(|stack| stack.item == "common.items.log.wood")));

        // Night in fog near deep water queues ghost ship, mermaid and serpent
        // NPC spawns through the same runtime queue.
        let mut night = NavyState::new();
        let player = Uuid::new_v4();
        let mut seed = 123u64;
        night.add_ship(Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Watcher".into(),
            Vec2::new(0.0, 0.0),
        ));
        night.pending_npc_spawns.clear();
        night.tick_night_encounters(
            NIGHT_ENCOUNTER_INTERVAL + 1.0,
            SeaConditions {
                time_of_day: 0.0,
                fog: true,
                deep_water: true,
            },
            Some((player, Vec2::new(0.0, 0.0))),
            &mut seed,
        );
        for npc in [
            NavalNpcKind::GhostShip,
            NavalNpcKind::Mermaid,
            NavalNpcKind::SeaSerpent,
        ] {
            assert!(
                night.pending_npc_spawns.iter().any(|spawn| spawn.npc == npc),
                "missing pending spawn for {}",
                npc.id()
            );
        }
    }

    #[test]
    fn every_naval_npc_has_drops() {
        for npc in NavalNpcKind::ALL {
            let drops = npc.drops();
            assert!(!drops.is_empty(), "{} must have a drop table", npc.id());
            assert!(drops.iter().all(|entry| entry.chance > 0.0 && entry.min >= 1));
            assert!(!npc.entity_config().is_empty());
            assert!(!npc.name_key().is_empty());
            let mut seed = 42u64;
            let rolled = roll_drops(&drops, &mut seed);
            assert!(
                rolled
                    .iter()
                    .all(|stack| drops.iter().any(|entry| entry.item == stack.item)),
                "{} only drops items from its own table",
                npc.id()
            );
        }
        let mut seed = 5u64;
        let king_drop = roll_drops(&NavalNpcKind::PirateKing.drops(), &mut seed);
        assert!(king_drop.iter().any(|stack| stack.item == CREW_RELIC_ITEM));
        for kind in NightEncounterKind::ALL {
            let npc = match kind {
                NightEncounterKind::GhostShip => NavalNpcKind::GhostShip,
                NightEncounterKind::Mermaid => NavalNpcKind::Mermaid,
                NightEncounterKind::SeaSerpent => NavalNpcKind::SeaSerpent,
            };
            assert!(!npc.drops().is_empty());
        }
    }

    #[test]
    fn ship_and_rank_commands_parse_with_clear_help() {
        assert_eq!(parse_ship_command(&[]), Ok(ShipCommand::Help));
        assert_eq!(
            parse_ship_command(&["build".into(), "sloop".into()]),
            Ok(ShipCommand::Build(ShipKind::Sloop))
        );
        assert_eq!(
            parse_ship_command(&["build".into(), "trade-cog".into()]),
            Ok(ShipCommand::Build(ShipKind::TradeCog))
        );
        assert_eq!(
            parse_ship_command(&["build".into(), "WARSHIP".into()]),
            Ok(ShipCommand::Build(ShipKind::Warship))
        );
        assert!(parse_ship_command(&["build".into()]).is_err());
        assert!(parse_ship_command(&["build".into(), "submarine".into()]).is_err());
        assert_eq!(parse_ship_command(&["cancel".into()]), Ok(ShipCommand::Cancel));
        assert_eq!(
            parse_ship_command(&["patrol".into()]),
            Ok(ShipCommand::Patrol(None))
        );
        assert_eq!(
            parse_ship_command(&["blockade".into(), "Red".into()]),
            Ok(ShipCommand::Blockade(Some("Red".into())))
        );
        assert_eq!(
            parse_ship_command(&["escort".into()]),
            Ok(ShipCommand::Escort(None))
        );
        assert_eq!(
            parse_ship_command(&["board".into()]),
            Ok(ShipCommand::Board(None))
        );
        assert!(parse_ship_command(&["fire".into()]).is_err());
        assert!(parse_ship_command(&["help".into()]) == Ok(ShipCommand::Help));
        assert!(SHIP_COMMAND_USAGE.contains("/ship build"));
    }

    #[test]
    fn shipyard_view_shows_costs_and_treasury_check() {
        let mut coastal = kingdom("Coastal", true);
        fill_storehouse(&mut coastal);
        let view = shipyard_view(Some(&coastal), 0);
        assert!(view.has_kingdom && view.has_harbour);
        assert_eq!(view.treasury, 10_000);
        assert_eq!(view.offers.len(), 3);
        for offer in &view.offers {
            assert!(offer.can_build, "{:?} should be buildable", offer.kind);
            assert!(offer.coins > 0 && !offer.goods.is_empty());
            assert_eq!(offer.coins, offer.kind.build_coins());
            assert!(offer.reason.is_none());
        }
        assert_eq!(
            view.offers
                .iter()
                .find(|offer| offer.kind == ShipKind::Warship)
                .unwrap()
                .goods
                .iter()
                .map(|stack| stack.item.as_str())
                .collect::<Vec<_>>(),
            vec!["common.items.log.wood", "common.items.crafting_ing.cloth.linen", "common.items.mineral.ingot.iron"]
        );

        coastal.treasury = 100;
        let poor = shipyard_view(Some(&coastal), 0);
        let warship = poor
            .offers
            .iter()
            .find(|offer| offer.kind == ShipKind::Warship)
            .unwrap();
        assert!(!warship.can_build);
        assert_eq!(
            warship.reason.as_deref(),
            Some("The treasury needs 320 coins for this ship.")
        );
        let sloop = poor
            .offers
            .iter()
            .find(|offer| offer.kind == ShipKind::Sloop)
            .unwrap();
        assert!(sloop.can_build, "sloop is still affordable with 100 coins");

        coastal.treasury = 10_000;
        coastal.storehouse.insert("common.items.log.wood".into(), 2);
        let no_goods = shipyard_view(Some(&coastal), 0);
        let sloop = no_goods
            .offers
            .iter()
            .find(|offer| offer.kind == ShipKind::Sloop)
            .unwrap();
        assert!(!sloop.can_build);
        assert_eq!(
            sloop.reason.as_deref(),
            Some("The storehouse needs 12 x wood for this ship.")
        );

        let full = shipyard_view(Some(&coastal), MAX_FLEET_SHIPS);
        assert!(full.offers.iter().all(|offer| !offer.can_build));
        assert!(full.offers[0]
            .reason
            .as_deref()
            .unwrap()
            .contains("fleet is full"));

        let inland = kingdom("Inland", false);
        let dry = shipyard_view(Some(&inland), 0);
        assert!(!dry.has_harbour);
        assert!(dry.offers.iter().all(|offer| !offer.can_build));
        let no_kingdom = shipyard_view(None, 0);
        assert!(!no_kingdom.has_kingdom);
        assert!(no_kingdom.offers.iter().all(|offer| !offer.can_build));
    }

    #[test]
    fn shipyard_block_matches_the_placed_shipyard_building() {
        let shipyard_block = TownBuildingKind::Shipyard.block();
        assert!(is_shipyard_block(shipyard_block));
        assert!(!is_shipyard_block(TownBuildingKind::FishingDock.block()));
        assert!(!is_shipyard_block(TownBuildingKind::Inn.block()));
    }

    #[test]
    fn ship_commands_order_cancel_escort_and_board() {
        let kingdom_id = Uuid::new_v4();
        let other_id = Uuid::new_v4();
        let mut state = NavyState::new();
        let mut patrol_ship = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Patrol".into(),
            Vec2::new(10.0, 10.0),
        );
        patrol_ship.owner = Some(kingdom_id);
        let patrol_ship_id = state.add_ship(patrol_ship);

        // /ship patrol gives the newest owned ship a looping route.
        let (ship_id, route_id) = state.order_patrol(kingdom_id, None).unwrap();
        assert_eq!(ship_id, patrol_ship_id);
        assert!(state.patrols.iter().any(|p| p.id == route_id));
        assert_eq!(state.ship(ship_id).unwrap().route.len(), 4);
        assert_eq!(
            state.order_patrol(other_id, None),
            Err("You have no navy ship to patrol with.".to_string())
        );

        // /ship escort attaches the ship to the kingdom's newest voyage.
        let voyage_id = state.start_trade_voyage(
            kingdom_id,
            Vec2::new(0.0, 0.0),
            Uuid::new_v4(),
            Vec2::new(20.0, 0.0),
            vec![CargoStack {
                item: "common.items.log.wood".into(),
                amount: 4,
            }],
            40,
            None,
        );
        let (escorted_voyage, escort_ship) = state.assign_escort(kingdom_id, None).unwrap();
        assert_eq!(escorted_voyage, voyage_id);
        assert_eq!(escort_ship, patrol_ship_id);
        assert_eq!(
            state.voyages.iter().find(|v| v.id == voyage_id).unwrap().escort,
            Some(patrol_ship_id)
        );

        // /ship cancel lifts the newest blockade first, then cancels patrols.
        let blockade = state
            .start_blockade(
                kingdom_id,
                other_id,
                Vec2::new(5.0, 5.0),
                vec![patrol_ship_id],
                1,
            )
            .unwrap();
        let cancelled = state.cancel_latest_order(kingdom_id).unwrap();
        assert!(cancelled.contains("Blockade"));
        assert!(state.blockades.iter().find(|b| b.id == blockade.id).unwrap().lifted);
        let cancelled = state.cancel_latest_order(kingdom_id).unwrap();
        assert!(cancelled.contains("Patrol"));
        assert_eq!(state.ship(patrol_ship_id).unwrap().state, ShipState::Docked);
        assert!(state.cancel_latest_order(other_id).is_none());

        // /ship board grapples the nearest pirate ship in boarding range.
        let mut board_state = NavyState::new();
        let mut own = Ship::new(
            Uuid::new_v4(),
            ShipKind::Warship,
            ShipClass::Navy,
            "Flagship".into(),
            Vec2::new(0.0, 0.0),
        );
        own.owner = Some(kingdom_id);
        let own_id = board_state.add_ship(own);
        let mut pirate = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Pirate,
            "Black Gull".into(),
            Vec2::new(5.0, 0.0),
        );
        pirate.crew = vec![CrewRole::Captain];
        let pirate_id = board_state.add_ship(pirate);
        let mut seed = 7u64;
        let result = board_state.board_nearest(kingdom_id, None, &mut seed).unwrap();
        assert!(result.attackers_lost <= 1);
        assert!(
            board_state
                .boarding_actions
                .iter()
                .any(|a| a.attacker_ship == own_id && a.defender_ship == pirate_id)
        );
        // With no enemy in range the command explains why.
        let mut empty = NavyState::new();
        let mut lonely = Ship::new(
            Uuid::new_v4(),
            ShipKind::Sloop,
            ShipClass::Navy,
            "Lonely".into(),
            Vec2::new(0.0, 0.0),
        );
        lonely.owner = Some(kingdom_id);
        empty.add_ship(lonely);
        let mut seed = 1u64;
        assert!(empty
            .board_nearest(kingdom_id, None, &mut seed)
            .unwrap_err()
            .contains("No pirate or ghost ship within boarding range"));
    }

    #[test]
    fn navy_asset_configs_and_loot_tables_load_through_asset_pipeline() {
        use crate::assets::{AssetExt, Ron};
        use crate::comp::Item;
        use crate::generation::EntityConfig;
        use crate::lottery::{LootSpec, Lottery};

        let navy_entities = [
            (
                "common.entity.navy.ghost_ship",
                "common.loot_tables.navy.ghost_ship",
            ),
            ("common.entity.navy.mermaid", "common.loot_tables.navy.mermaid"),
            (
                "common.entity.navy.sea_serpent",
                "common.loot_tables.navy.sea_serpent",
            ),
            (
                "common.entity.bosses.pirate_king",
                "common.loot_tables.navy.pirate_king",
            ),
        ];
        for (entity, loot_table) in navy_entities {
            let config_asset = Ron::<EntityConfig>::load(entity)
                .unwrap_or_else(|e| panic!("could not load {entity}: {e:?}"));
            let config = config_asset.read();
            match &config.0.loot {
                LootSpec::LootTable(table) => assert_eq!(table, loot_table),
                _ => panic!("{entity} must use loot table {loot_table}"),
            }
            let lottery = Lottery::<LootSpec<String>>::load(loot_table)
                .unwrap_or_else(|e| panic!("could not load {loot_table}: {e:?}"))
                .read();
            assert!(
                lottery.iter().count() >= 2,
                "{loot_table} must have drop entries"
            );
            assert!(lottery.total() > 0.0);
            for (_weight, spec) in lottery.iter() {
                match spec {
                    LootSpec::Item(item) => {
                        Item::new_from_asset_expect(item);
                    }
                    LootSpec::MultiDrop(inner, min, max) => {
                        assert!(min <= max);
                        if let LootSpec::Item(item) = inner.as_ref() {
                            Item::new_from_asset_expect(item);
                        }
                    }
                    _ => {}
                }
            }
        }
        // Every navy NPC references an entity config that exists and loads.
        for npc in NavalNpcKind::ALL {
            Ron::<EntityConfig>::load(npc.entity_config()).unwrap_or_else(|e| {
                panic!("could not load {} for {}: {e:?}", npc.entity_config(), npc.id())
            });
        }
        // The shipyard block item and all navy drops exist as item assets.
        for item in [
            SHIPYARD_BLOCK_ITEM,
            CREW_RELIC_ITEM,
            GHOST_SAILS_ITEM,
            MERMAID_PEARL_ITEM,
            SERPENT_FANG_ITEM,
        ] {
            Item::new_from_asset_expect(item);
        }
    }

    #[test]
    fn crew_roles_and_ship_data_are_complete() {
        for kind in ShipKind::ALL {
            let crew = default_crew(kind);
            assert_eq!(crew.len(), kind.crew_slots());
            assert!(crew.contains(&CrewRole::Captain));
            assert!(kind.sail_area() > 0 && kind.rigging_lines() > 0 && kind.wake_foam() > 0.0);
            assert!(!kind.build_goods().is_empty());
            assert_eq!(kind.dimensions().0 > 0, true);
            assert!(kind.build_coins() > 0);
            assert_eq!(ShipKind::from_id(kind.id()), Some(kind));
        }
        for crew in PirateCrewType::ALL {
            let roster = crew.roster(5);
            assert_eq!(roster.len(), 5);
            assert_eq!(roster[0], CrewRole::Captain);
            assert_eq!(PirateCrewType::from_id(crew.id()), Some(crew));
        }
        for npc in NavalNpcKind::ALL {
            assert!(npc.drops().iter().all(|entry| entry.item.starts_with("common.items.")));
        }
    }
}

impl NavyState {
    /// Coins a voyage has already been paid, or would pay if trade is open.
    pub fn trades_paid_for(&self, voyage: &TradeVoyage) -> u64 {
        if !self.port_trade_open(voyage.origin) || !self.port_trade_open(voyage.destination) {
            return 0;
        }
        voyage.paid
    }
}
