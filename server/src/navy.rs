//! Server runtime for kingdom navies, pirates and night-sea encounters.
//!
//! The pure rules live in `common::navy`. This module owns the server state,
//! turns ship and NPC requests into real entities through the existing
//! creation events, and moves trade payouts into kingdom treasuries.

use common::{
    assets::{AssetExt, Ron},
    comp::{Alignment, Ori, Pos, ship::Body as ShipBody},
    event::{CreateShipEvent, NpcBuilder},
    generation::{EntityConfig, EntityInfo},
    navy::{
        Blockade, BoardingRetreat, CaptainTalk, FireResult, HarbourContract, NavalNpcKind, NavyRank,
        NavyState, NightEncounterKind, PirateCrewType, RankPromotion, SalvageResult, SeaConditions,
        SeaScout, Ship, ShipClass, ShipKind, ShipyardError, TradeVoyage, harbour_of,
    },
};
use common::uuid::Uuid;
use vek::{Vec2, Vec3};

use crate::kingdom::KingdomManager;
use crate::sys::terrain::SpawnEntityData;

/// How often automatic pirate raids are planned while the seas are not calm.
const PIRATE_RAID_INTERVAL: u64 = 90;

/// Server resource holding all navy, pirate, boarding and night-sea state.
pub struct NavyManager {
    pub state: NavyState,
    /// Fog flag used by the night-sea encounter rules.
    pub fog: bool,
    pub last_day: u64,
    tick_clock: f32,
    seed: u64,
    next_raid_day: u64,
    /// Kingdoms whose harbour town workers were already queued for spawn.
    spawned_harbours: Vec<Uuid>,
}

impl Default for NavyManager {
    fn default() -> Self { Self::new() }
}

impl NavyManager {
    pub fn new() -> Self {
        Self {
            state: NavyState::new(),
            fog: false,
            last_day: 0,
            tick_clock: 0.0,
            seed: 0x9e37_79b9_7f4a_7c15,
            next_raid_day: PIRATE_RAID_INTERVAL,
            spawned_harbours: Vec::new(),
        }
    }

    /// Build a ship for the player's kingdom at its harbour.
    pub fn craft_ship(
        &mut self,
        actor: Uuid,
        kind: ShipKind,
        day: u64,
        kingdoms: &mut KingdomManager,
    ) -> Result<Uuid, ShipyardError> {
        let kingdom_id = kingdoms
            .kingdom_of(actor)
            .map(|kingdom| kingdom.id)
            .ok_or(ShipyardError::NoHarbour)?;
        let rank = self
            .state
            .career(actor)
            .map(|career| career.rank)
            .unwrap_or(NavyRank::Deckhand);
        let need = NavyRank::required_for_ship(kind);
        if rank < need {
            return Err(ShipyardError::RankTooLow {
                need: need.title(),
            });
        }
        let fleet_size = self.state.kingdom_fleet_size(kingdom_id);
        let ship = kingdoms.craft_navy_ship(actor, kind, day, fleet_size)?;
        let id = self.state.add_ship(ship);
        self.state.award_service(actor, kingdom_id, 10);
        if let Some(career) = self
            .state
            .careers
            .iter_mut()
            .find(|career| career.player == actor)
        {
            career.ships_built = career.ships_built.saturating_add(1);
        }
        Ok(id)
    }

    /// Grapple and board the nearest enemy ship from one of the actor's
    /// kingdom ships.
    pub fn board_nearest(
        &mut self,
        actor: Uuid,
        query: Option<&str>,
        kingdoms: &KingdomManager,
    ) -> Result<common::navy::BoardingResult, String> {
        let kingdom_id = kingdoms
            .kingdom_of(actor)
            .map(|kingdom| kingdom.id)
            .ok_or_else(|| "You are not in a kingdom.".to_string())?;
        self.state
            .board_nearest(kingdom_id, query, &mut self.seed)
    }

    /// Ram and board the nearest enemy ship from one of the actor's ships.
    pub fn ram_nearest(
        &mut self,
        actor: Uuid,
        query: Option<&str>,
        kingdoms: &KingdomManager,
    ) -> Result<common::navy::BoardingResult, String> {
        let kingdom_id = kingdoms
            .kingdom_of(actor)
            .map(|kingdom| kingdom.id)
            .ok_or_else(|| "You are not in a kingdom.".to_string())?;
        self.state
            .ram_nearest(kingdom_id, query, &mut self.seed)
    }

    /// Resist a mermaid lure before it takes a crew member.
    pub fn resist_mermaid(
        &mut self,
        actor: Uuid,
        kingdoms: &KingdomManager,
    ) -> Result<common::navy::MermaidResistResult, String> {
        let kingdom_id = kingdoms
            .kingdom_of(actor)
            .map(|kingdom| kingdom.id)
            .ok_or_else(|| "You are not in a kingdom.".to_string())?;
        self.state.resist_mermaid(kingdom_id, actor)
    }

    /// Open the guarded Pirate King hoard with the chart.
    pub fn open_hoard(
        &mut self,
        has_chart: bool,
    ) -> Result<(Vec<common::navy::CargoStack>, Vec2<f32>), String> {
        let mut seed = self.seed;
        let result = self.state.open_hoard_with_chart(has_chart, &mut seed);
        self.seed = seed;
        result
    }

    /// Send a player's ship on a looping patrol route between ports.
    pub fn set_patrol_for(
        &mut self,
        actor: Uuid,
        ship_id: Uuid,
        waypoints: Vec<Vec2<f32>>,
        kingdoms: &KingdomManager,
    ) -> Option<Uuid> {
        let kingdom_id = kingdoms.kingdom_of(actor)?.id;
        let ship = self.state.ship(ship_id)?;
        if ship.owner != Some(kingdom_id) {
            return None;
        }
        self.state
            .set_patrol_for_player(kingdom_id, Some(actor), ship_id, waypoints)
    }

    /// Blockade a rival kingdom's port with the actor's navy.
    pub fn blockade_port(
        &mut self,
        actor: Uuid,
        target_kingdom: Uuid,
        day: u64,
        kingdoms: &KingdomManager,
    ) -> Option<Blockade> {
        let kingdom = kingdoms.kingdom_of(actor)?;
        let target = kingdoms.kingdom_by_id(target_kingdom)?;
        let target_port = harbour_of(target)?;
        let ships: Vec<Uuid> = self
            .state
            .ships
            .iter()
            .filter(|ship| ship.owner == Some(kingdom.id) && ship.class == ShipClass::Navy)
            .map(|ship| ship.id)
            .collect();
        if ships.is_empty() {
            return None;
        }
        let blockade = self
            .state
            .start_blockade_for(kingdom.id, target_kingdom, target_port, ships, day, Some(actor))?;
        self.state.award_service(actor, kingdom.id, 25);
        Some(blockade)
    }

    /// Start a trade voyage between two kingdoms, optionally escorted.
    pub fn start_trade(
        &mut self,
        origin_kingdom: Uuid,
        destination_kingdom: Uuid,
        cargo_item: &str,
        amount: u32,
        payout: u64,
        escort: bool,
        kingdoms: &KingdomManager,
    ) -> Option<Uuid> {
        let origin = kingdoms.kingdom_by_id(origin_kingdom)?;
        let destination = kingdoms.kingdom_by_id(destination_kingdom)?;
        let origin_port = harbour_of(origin)?;
        let destination_port = harbour_of(destination)?;
        let escort_kingdom = escort.then_some(origin_kingdom);
        Some(self.state.start_trade_voyage(
            origin_kingdom,
            origin_port,
            destination_kingdom,
            destination_port,
            vec![common::navy::CargoStack {
                item: cargo_item.to_string(),
                amount,
            }],
            payout,
            escort_kingdom,
        ))
    }

    /// Pick a pirate crew type and plan a raid on the best target.
    pub fn plan_raid(&mut self, cove_id: Uuid, crew: PirateCrewType, kingdoms: &KingdomManager) -> Option<Uuid> {
        let towns: Vec<(Uuid, Vec2<f32>)> = kingdoms
            .kingdoms()
            .iter()
            .filter_map(|kingdom| harbour_of(kingdom).map(|port| (kingdom.id, port)))
            .collect();
        let raid = self.state.plan_pirate_raid(cove_id, crew, &towns)?;
        Some(raid.id)
    }

    /// Advance the navy simulation by `dt` seconds. Trade payouts go to the
    /// kingdom treasuries, ships sail, sink, and night encounters roll.
    /// Fire one broadside from the actor's newest ship at a ship or monster.
    pub fn fire(
        &mut self,
        actor: Uuid,
        target_query: Option<&str>,
        kingdoms: &KingdomManager,
    ) -> Result<FireResult, String> {
        let kingdom_id = kingdoms
            .kingdom_of(actor)
            .map(|kingdom| kingdom.id)
            .ok_or_else(|| "You are not in a kingdom.".to_string())?;
        let mut seed = self.seed;
        let result = self
            .state
            .fire_ship(kingdom_id, Some(actor), None, target_query, &mut seed);
        self.seed = seed;
        result
    }

    /// Salvage the nearest wreck for the actor's ship.
    pub fn salvage(
        &mut self,
        actor: Uuid,
        query: Option<&str>,
        kingdoms: &KingdomManager,
    ) -> Result<SalvageResult, String> {
        let kingdom_id = kingdoms
            .kingdom_of(actor)
            .map(|kingdom| kingdom.id)
            .ok_or_else(|| "You are not in a kingdom.".to_string())?;
        self.state.salvage_wreck_for(kingdom_id, query)
    }

    /// Leave a boarding fight alive.
    pub fn retreat(
        &mut self,
        actor: Uuid,
        query: Option<&str>,
        kingdoms: &KingdomManager,
    ) -> Result<BoardingRetreat, String> {
        let kingdom_id = kingdoms
            .kingdom_of(actor)
            .map(|kingdom| kingdom.id)
            .ok_or_else(|| "You are not in a kingdom.".to_string())?;
        self.state.retreat_boarding(kingdom_id, query)
    }

    /// Talk to the pirate captain near the hideout tavern.
    pub fn talk_to_captain(&mut self, actor: Uuid, pos: Vec2<f32>) -> Result<CaptainTalk, String> {
        self.state.talk_to_pirate_captain(actor, pos)
    }

    /// Accept a harbour master contract near the actor's port.
    pub fn accept_harbour_work(
        &mut self,
        actor: Uuid,
        player_pos: Vec2<f32>,
        request: &str,
        day: u64,
        kingdoms: &KingdomManager,
    ) -> Result<HarbourContract, String> {
        let kingdom = kingdoms
            .kingdom_of(actor)
            .ok_or_else(|| "You are not in a kingdom.".to_string())?;
        let port = harbour_of(kingdom)
            .ok_or_else(|| "Your kingdom has no harbour master yet.".to_string())?;
        let mut seed = self.seed;
        let result = self.state.accept_harbour_work(
            kingdom.id,
            actor,
            port,
            player_pos,
            request,
            day,
            &mut seed,
        );
        self.seed = seed;
        result
    }

    pub fn tick(
        &mut self,
        dt: f32,
        time: f64,
        time_of_day: f32,
        kingdoms: &mut KingdomManager,
        player: Option<(Uuid, Vec2<f32>)>,
        sea: SeaScout,
    ) {
        let day = (time.max(0.0) / 86_400.0) as u64;
        self.last_day = day;
        self.state.day = day;
        self.tick_clock += dt;
        // Deterministic fog window: each in-game day has some foggy night.
        self.fog = (time as u64 / 300) % 4 == 3;

        // Trade voyages pay their kingdoms when they dock.
        for (voyage_id, coins) in self.state.tick_ships(dt) {
            if coins == 0 {
                continue;
            }
            let voyage: Option<TradeVoyage> = self
                .state
                .voyages
                .iter()
                .find(|voyage| voyage.id == voyage_id)
                .cloned();
            if let Some(voyage) = voyage {
                kingdoms.credit_treasury(voyage.origin, coins);
                kingdoms.credit_treasury(voyage.destination, coins);
            }
        }
        // Sinking ships leave floating cargo.
        let _ = self.state.tick_sinking(dt);

        // Hidden coves are discovered lazily near the first player.
        if self.state.coves.is_empty() {
            if let Some((_, pos)) = player {
                self.state.add_cove(
                    "Cormorant Cove".to_string(),
                    pos + Vec2::new(140.0, 40.0),
                );
            }
        }
        // Harbour towns spawn their named workers once per coastal kingdom.
        let coastal: Vec<Uuid> = kingdoms
            .kingdoms()
            .iter()
            .filter(|kingdom| harbour_of(kingdom).is_some())
            .map(|kingdom| kingdom.id)
            .collect();
        for kingdom_id in coastal {
            if self.spawned_harbours.contains(&kingdom_id) {
                continue;
            }
            let Some(kingdom) = kingdoms.kingdom_by_id(kingdom_id) else {
                continue;
            };
            if let Some(town) = self.state.spawn_harbour_town(kingdom) {
                self.spawned_harbours.push(kingdom_id);
                if !self
                    .state
                    .npc_patrols
                    .iter()
                    .any(|patrol| patrol.kingdom_id == kingdom_id)
                {
                    let port = town.dock_front;
                    self.state.spawn_npc_navy_patrol(
                        kingdom_id,
                        port,
                        vec![
                            port + Vec2::new(120.0, 20.0),
                            port + Vec2::new(20.0, 140.0),
                        ],
                    );
                }
            }
        }

        // Pirate raids run while the seas are not calm.
        if day >= self.next_raid_day && !self.state.seas_are_calm(day) {
            if let Some(cove) = self.state.coves.first().map(|cove| cove.id) {
                let crew = PirateCrewType::ALL[(day as usize) % PirateCrewType::ALL.len()];
                if let Some(raid_id) = self.plan_raid(cove, crew, kingdoms) {
                    let mut seed = self.seed;
                    let _ = self.state.resolve_raid(raid_id, true, day, &mut seed);
                    self.seed = seed;
                }
            }
            self.next_raid_day = day.saturating_add(PIRATE_RAID_INTERVAL);
        }

        // Sea encounters use water depth, rocks, night and fog rules.
        let conditions = SeaConditions {
            time_of_day,
            fog: self.fog,
            deep_water: sea.water && sea.depth != common::navy::SeaDepth::Shallows,
            depth: sea.depth,
            rocks: sea.rocks,
            crew_can_ghostbane: sea.crew_can_ghostbane,
            water: sea.water,
        };
        let mut seed = self.seed;
        let _ = self.state.tick_night_encounters(dt, conditions, player, &mut seed);
        self.seed = seed;

        // Enemy coast fleets patrol and blockade the player port.
        let player_kingdom = player.and_then(|(uuid, _)| {
            let kingdom = kingdoms.kingdom_of(uuid)?;
            let port = harbour_of(kingdom)?;
            Some((kingdom.id, port))
        });
        let coasts: Vec<(Uuid, Vec2<f32>)> = kingdoms
            .kingdoms()
            .iter()
            .filter_map(|kingdom| harbour_of(kingdom).map(|port| (kingdom.id, port)))
            .collect();
        if let Some((target_kingdom, target_port)) = player_kingdom {
            let _ = self
                .state
                .ensure_enemy_fleets(&coasts, Some((target_kingdom, target_port)), day);
            let damages = self.state.tick_fleets(dt, day);
            for damage in damages {
                let taken = kingdoms
                    .kingdom_by_id(damage.target_kingdom)
                    .map(|kingdom| damage.coins.min(kingdom.treasury))
                    .unwrap_or(0);
                if taken > 0 {
                    if let Some(target) = kingdoms.kingdom_by_id_mut(damage.target_kingdom) {
                        target.treasury = target.treasury.saturating_sub(taken);
                    }
                }
            }
        } else {
            let _ = self.state.tick_blockades(dt);
        }

        // Harbour contracts complete or fail and pay rewards.
        for outcome in self.state.tick_harbour_work(day) {
            if outcome.completed && outcome.reward_coins > 0 {
                kingdoms.credit_treasury(outcome.kingdom_id, outcome.reward_coins);
            }
        }

        // Rank rewards pay coins into the kingdom treasury.
        let rewards: Vec<RankPromotion> = std::mem::take(&mut self.state.pending_rank_rewards);
        for reward in rewards {
            kingdoms.credit_treasury(reward.kingdom_id, reward.coins);
        }
        // Rank pay rises with rank and is paid once per day.
        for (kingdom_id, pay) in self.state.daily_rank_stipends(day) {
            kingdoms.credit_treasury(kingdom_id, pay);
        }
    }
}

/// Map a logical ship kind to the ship body that draws its own navy model.
pub fn ship_body(kind: ShipKind, class: ShipClass) -> ShipBody {
    if class == ShipClass::Ghost {
        return ShipBody::GhostShip;
    }
    match kind {
        ShipKind::Sloop => ShipBody::NavySloop,
        ShipKind::TradeCog => ShipBody::NavyTradeCog,
        ShipKind::Warship => ShipBody::NavyWarship,
    }
}

/// Body for the Pirate King's own flagship.
pub fn king_ship_body() -> ShipBody { ShipBody::PirateKingShip }

/// Build a real NPC builder from an existing entity config asset.
pub fn npc_builder_from_config(config_path: &str) -> Option<NpcBuilder> {
    let entity_config = match Ron::<EntityConfig>::load(config_path) {
        Ok(asset) => asset.read(),
        Err(_) => return None,
    };
    let mut rng = rand::rng();
    let entity_info = EntityInfo::at(Vec3::zero()).with_entity_config(
        entity_config.clone().into_inner(),
        Some(config_path),
        &mut rng,
        None,
    );
    match SpawnEntityData::from_entity_info(entity_info) {
        SpawnEntityData::Npc(data) => Some(data.to_npc_builder().0),
        SpawnEntityData::Special(_, _) => None,
    }
}

/// Build the crew NPC builder for a ship driver.
pub fn crew_npc_builder(npc: NavalNpcKind) -> Option<NpcBuilder> {
    let mut builder = npc_builder_from_config(npc.entity_config())?;
    builder.alignment = if npc.is_hostile() {
        Alignment::Enemy
    } else {
        Alignment::Npc
    };
    Some(builder)
}

/// Convert one ship into a `CreateShipEvent`.
pub fn ship_spawn_event(
    kind: ShipKind,
    class: ShipClass,
    _name: String,
    pos: Vec2<f32>,
    z: f32,
) -> CreateShipEvent {
    let driver_npc = match class {
        ShipClass::Navy | ShipClass::Trade => NavalNpcKind::NavyCaptain,
        ShipClass::Pirate => NavalNpcKind::PirateBoarder,
        ShipClass::Ghost => NavalNpcKind::GhostShip,
    };
    let ship = if name.to_ascii_lowercase().contains("pirate king") {
        king_ship_body()
    } else {
        ship_body(kind, class)
    };
    CreateShipEvent {
        pos: Pos(Vec3::new(pos.x, pos.y, z)),
        ori: Ori::default(),
        ship,
        rtsim_actor: None,
        driver: if class == ShipClass::Ghost {
            None
        } else {
            crew_npc_builder(driver_npc)
        },
    }
}

/// Position of a ship on the sea plane.
pub fn sea_pos(ship: &Ship) -> Vec2<f32> { ship.pos }

/// Count of active night encounters of one kind (used by commands and tests).
pub fn active_encounters(manager: &NavyManager, kind: NightEncounterKind) -> usize {
    manager
        .state
        .encounters
        .iter()
        .filter(|encounter| encounter.active && encounter.kind == kind)
        .count()
}

/// True when a ship's crew has an NPC of the given kind.
pub fn ship_has_npc(ship: &Ship, npc: NavalNpcKind) -> bool {
    ship.crew.iter().any(|role| role.npc_kind() == npc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ship_bodies_drivers_and_cove_are_wired() {
        assert_eq!(ship_body(ShipKind::Sloop, ShipClass::Navy), ShipBody::NavySloop);
        assert_eq!(ship_body(ShipKind::TradeCog, ShipClass::Trade), ShipBody::NavyTradeCog);
        assert_eq!(
            ship_body(ShipKind::Warship, ShipClass::Pirate),
            ShipBody::NavyWarship
        );
        assert_eq!(
            ship_body(ShipKind::Sloop, ShipClass::Ghost),
            ShipBody::GhostShip
        );
        assert_eq!(king_ship_body(), ShipBody::PirateKingShip);
        let dir = std::env::temp_dir().join(format!("amalgam-navy-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut kingdoms =
            KingdomManager::new(&dir, common::kingdom::KingdomConfig::default());
        let mut manager = NavyManager::new();
        manager.tick(
            1.0,
            0.0,
            0.0,
            &mut kingdoms,
            Some((Uuid::new_v4(), Vec2::new(0.0, 0.0))),
            SeaScout::default(),
        );
        assert!(!manager.state.coves.is_empty(), "a hidden pirate cove is seeded");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
