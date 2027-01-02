//! Round 8 waystones. Craftable waystones stand at towns and player bases.
//! A player's travel page lists only the waystones that player has found.
//! Travel costs coins and has a short cooldown. Portals are not touched.

use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::OnceLock,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WaystoneKind {
    Town,
    PlayerBase,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct WaystoneSeed {
    pub id: String,
    pub name: String,
    pub pos: [f32; 3],
    pub kind: WaystoneKind,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct WaystoneData {
    pub schema_version: u32,
    pub travel_cost_coins: u32,
    pub cooldown_seconds: u64,
    pub craft_cost: Vec<(String, u32)>,
    pub town_waystones: Vec<WaystoneSeed>,
}

const WAYSTONE_DATA: &str = include_str!("../../assets/common/living_world/waystones.ron");

pub fn data() -> &'static WaystoneData {
    static DATA: OnceLock<WaystoneData> = OnceLock::new();
    DATA.get_or_init(|| ron::from_str(WAYSTONE_DATA).expect("valid waystone data"))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waystone {
    pub id: String,
    pub name: String,
    pub pos: [f32; 3],
    pub kind: WaystoneKind,
    pub owner: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TravelReceipt {
    pub waystone_id: String,
    pub pos: [f32; 3],
    pub coins_paid: u32,
    pub cooldown_until: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TravelEntry {
    pub id: String,
    pub name: String,
    pub kind: WaystoneKind,
    pub cost_coins: u32,
    pub cooldown_left_secs: u64,
    pub can_travel: bool,
}

/// What the travel page shows: only waystones the player has found.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TravelPage {
    pub title: String,
    pub entries: Vec<TravelEntry>,
    pub found_count: usize,
    pub total_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WaystoneError {
    UnknownWaystone,
    NotFound,
    InsufficientItems,
    InsufficientCoins,
    OnCooldown(u64),
    BaseAlreadyHasWaystone,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WaystoneRegistry {
    waystones: Vec<Waystone>,
    found: HashMap<String, HashSet<String>>,
    last_travel: HashMap<String, u64>,
    next_base: u32,
}

impl WaystoneRegistry {
    pub fn new() -> Self {
        let waystones = data()
            .town_waystones
            .iter()
            .map(|seed| Waystone {
                id: seed.id.clone(),
                name: seed.name.clone(),
                pos: seed.pos,
                kind: seed.kind,
                owner: None,
            })
            .collect();
        Self {
            waystones,
            found: HashMap::new(),
            last_travel: HashMap::new(),
            next_base: 0,
        }
    }

    pub fn waystones(&self) -> &[Waystone] {
        &self.waystones
    }

    pub fn get(&self, id: &str) -> Option<&Waystone> {
        self.waystones.iter().find(|stone| stone.id == id)
    }

    pub fn add_town_waystone(&mut self, id: &str, name: &str, pos: [f32; 3]) -> Waystone {
        let stone = Waystone {
            id: id.to_owned(),
            name: name.to_owned(),
            pos,
            kind: WaystoneKind::Town,
            owner: None,
        };
        self.waystones.push(stone.clone());
        stone
    }

    fn consume(stock: &mut BTreeMap<String, u32>, cost: &[(String, u32)]) -> Result<(), WaystoneError> {
        for (item, amount) in cost {
            if stock.get(item).copied().unwrap_or(0) < *amount {
                return Err(WaystoneError::InsufficientItems);
            }
        }
        for (item, amount) in cost {
            let left = stock.get(item).copied().unwrap_or(0) - *amount;
            if left == 0 {
                stock.remove(item);
            } else {
                stock.insert(item.clone(), left);
            }
        }
        Ok(())
    }

    /// Craft a waystone at a player base. One base waystone per player.
    pub fn craft_at_base(
        &mut self,
        player: &str,
        name: &str,
        pos: [f32; 3],
        stock: &mut BTreeMap<String, u32>,
    ) -> Result<Waystone, WaystoneError> {
        if self
            .waystones
            .iter()
            .any(|stone| stone.kind == WaystoneKind::PlayerBase && stone.owner.as_deref() == Some(player))
        {
            return Err(WaystoneError::BaseAlreadyHasWaystone);
        }
        let cost = data().craft_cost.clone();
        Self::consume(stock, &cost)?;
        self.next_base += 1;
        let stone = Waystone {
            id: format!("base_{}_{}", player, self.next_base),
            name: name.to_owned(),
            pos,
            kind: WaystoneKind::PlayerBase,
            owner: Some(player.to_owned()),
        };
        self.waystones.push(stone.clone());
        self.found
            .entry(player.to_owned())
            .or_default()
            .insert(stone.id.clone());
        Ok(stone)
    }

    /// Record that a player has found a waystone. Found waystones appear on
    /// that player's travel page.
    pub fn discover(&mut self, player: &str, waystone_id: &str) -> Result<(), WaystoneError> {
        if self.get(waystone_id).is_none() {
            return Err(WaystoneError::UnknownWaystone);
        }
        self.found
            .entry(player.to_owned())
            .or_default()
            .insert(waystone_id.to_owned());
        Ok(())
    }

    pub fn has_found(&self, player: &str, waystone_id: &str) -> bool {
        self.found
            .get(player)
            .is_some_and(|ids| ids.contains(waystone_id))
    }

    /// Seconds of cooldown left before the player can travel again.
    pub fn cooldown_left(&self, player: &str, now_secs: u64) -> u64 {
        self.last_travel
            .get(player)
            .map(|last| {
                let ready = last.saturating_add(data().cooldown_seconds);
                ready.saturating_sub(now_secs)
            })
            .unwrap_or(0)
    }

    /// Build the travel page. Only found waystones are listed.
    pub fn travel_page(&self, player: &str, now_secs: u64) -> TravelPage {
        let cooldown = self.cooldown_left(player, now_secs);
        let entries = self
            .waystones
            .iter()
            .filter(|stone| self.has_found(player, &stone.id))
            .map(|stone| TravelEntry {
                id: stone.id.clone(),
                name: stone.name.clone(),
                kind: stone.kind,
                cost_coins: data().travel_cost_coins,
                cooldown_left_secs: cooldown,
                can_travel: cooldown == 0,
            })
            .collect::<Vec<_>>();
        TravelPage {
            title: "Waystone Travel".to_owned(),
            found_count: entries.len(),
            total_count: self.waystones.len(),
            entries,
        }
    }

    /// Travel to a found waystone. Costs coins and starts a short cooldown.
    pub fn travel(
        &mut self,
        player: &str,
        waystone_id: &str,
        now_secs: u64,
        coins: &mut u32,
    ) -> Result<TravelReceipt, WaystoneError> {
        let stone = self
            .get(waystone_id)
            .cloned()
            .ok_or(WaystoneError::UnknownWaystone)?;
        if !self.has_found(player, waystone_id) {
            return Err(WaystoneError::NotFound);
        }
        let cooldown = self.cooldown_left(player, now_secs);
        if cooldown > 0 {
            return Err(WaystoneError::OnCooldown(cooldown));
        }
        let cost = data().travel_cost_coins;
        if *coins < cost {
            return Err(WaystoneError::InsufficientCoins);
        }
        *coins -= cost;
        let cooldown_until = now_secs + data().cooldown_seconds;
        self.last_travel.insert(player.to_owned(), now_secs);
        Ok(TravelReceipt {
            waystone_id: stone.id,
            pos: stone.pos,
            coins_paid: cost,
            cooldown_until,
        })
    }
}
