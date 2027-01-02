//! Round 8 sailing ships. A player can build a small sailing boat, board it,
//! stand at the helm spot, raise the sail, carry cargo, and tie up at a dock.
//! The sail answers the wind: a tailwind gives full speed and a headwind gives
//! much less. A boat only moves on deep water and never sails onto land.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A boat needs at least this many blocks of water under the hull cell.
pub const DEEP_WATER_MIN_DEPTH: i32 = 2;
/// A boat can tie up at a dock when it is this close.
pub const DOCK_RADIUS: f32 = 8.0;
/// Total cargo units a boat can carry.
pub const BOAT_CARGO_CAPACITY: u32 = 400;
/// People on one boat, including the captain.
pub const BOAT_MAX_CREW: usize = 2;
/// Top sailing speed on deep water with a full sail and a tailwind, in m/s.
pub const SAIL_TOP_SPEED: f32 = 7.5;
/// Boat build cost in existing world items.
pub const BOAT_CRAFT_COST: [(&str, u32); 2] = [
    ("common.items.blocks.wood", 20),
    ("common.items.mineral.ingot.iron", 4),
];

/// The wind at a world tick and day. Direction is in radians, strength is 0..1.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wind {
    pub dir_radians: f32,
    pub strength: f32,
}

/// Wind turns with world time. The same tick and day always give the same wind.
pub fn wind_at(tick_secs: u64, day: u32) -> Wind {
    let t = tick_secs as f32 * 0.01 + day as f32 * 0.7;
    let dir_radians = (t * 0.6).sin() * std::f32::consts::PI;
    let strength = 0.45 + 0.35 * (t * 0.23).cos();
    Wind {
        dir_radians,
        strength: strength.clamp(0.2, 1.0),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dock {
    pub id: String,
    pub pos: [f32; 3],
    pub radius: f32,
}

impl Dock {
    pub fn new(id: &str, pos: [f32; 3]) -> Self {
        Self {
            id: id.to_owned(),
            pos,
            radius: DOCK_RADIUS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SailBoat {
    pub name: String,
    pub pos: [f32; 3],
    pub heading_radians: f32,
    /// Sail trim from 0 (furled) to 1 (full sail).
    pub sail: f32,
    /// Where a person stands on the deck, relative to the boat position.
    pub stand_spot: [f32; 3],
    pub crew: Vec<String>,
    pub cargo: BTreeMap<String, u32>,
    pub docked_at: Option<String>,
    pub built_by: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SailError {
    NotEnoughItems,
    BoatFull,
    NotOnBoat,
    BlockedByLand,
    NotDockedInReach,
    NotDocked,
    CargoFull,
    NotEnoughCargo,
}

fn consume_cost(stock: &mut BTreeMap<String, u32>) -> Result<(), SailError> {
    for (item, amount) in BOAT_CRAFT_COST {
        if stock.get(item).copied().unwrap_or(0) < amount {
            return Err(SailError::NotEnoughItems);
        }
    }
    for (item, amount) in BOAT_CRAFT_COST {
        let left = stock.get(item).copied().unwrap_or(0) - amount;
        if left == 0 {
            stock.remove(item);
        } else {
            stock.insert(item.to_owned(), left);
        }
    }
    Ok(())
}

/// Build a boat from real world items. The boat starts with a furled sail.
pub fn craft_boat(
    stock: &mut BTreeMap<String, u32>,
    owner: &str,
    name: &str,
    pos: [f32; 3],
) -> Result<SailBoat, SailError> {
    consume_cost(stock)?;
    Ok(SailBoat {
        name: name.to_owned(),
        pos,
        heading_radians: 0.0,
        sail: 0.0,
        stand_spot: [0.0, 0.0, 1.0],
        crew: Vec::new(),
        cargo: BTreeMap::new(),
        docked_at: None,
        built_by: Some(owner.to_owned()),
    })
}

impl SailBoat {
    /// World position of the place a person stands on the deck.
    pub fn stand_position(&self) -> [f32; 3] {
        [
            self.pos[0] + self.stand_spot[0],
            self.pos[1] + self.stand_spot[1],
            self.pos[2] + self.stand_spot[2],
        ]
    }

    pub fn cargo_units(&self) -> u32 {
        self.cargo.values().sum()
    }

    pub fn cargo_left(&self) -> u32 {
        BOAT_CARGO_CAPACITY.saturating_sub(self.cargo_units())
    }

    /// Board the boat. Returns the deck stand position.
    pub fn board(&mut self, player: &str) -> Result<[f32; 3], SailError> {
        if self.crew.iter().any(|member| member == player) {
            return Ok(self.stand_position());
        }
        if self.crew.len() >= BOAT_MAX_CREW {
            return Err(SailError::BoatFull);
        }
        self.crew.push(player.to_owned());
        Ok(self.stand_position())
    }

    pub fn leave(&mut self, player: &str) -> bool {
        let before = self.crew.len();
        self.crew.retain(|member| member != player);
        self.crew.len() != before
    }

    /// Load cargo. Takes cargo off a dock or a pack and puts it on the boat.
    pub fn load_cargo(&mut self, item: &str, amount: u32) -> Result<u32, SailError> {
        let room = self.cargo_left();
        if amount > room {
            return Err(SailError::CargoFull);
        }
        *self.cargo.entry(item.to_owned()).or_insert(0) += amount;
        Ok(amount)
    }

    /// Unload cargo from the boat. This only works while tied up at a dock.
    pub fn unload_cargo(&mut self, item: &str) -> Result<u32, SailError> {
        if self.docked_at.is_none() {
            return Err(SailError::NotDocked);
        }
        let amount = self
            .cargo
            .remove(item)
            .ok_or(SailError::NotEnoughCargo)?;
        Ok(amount)
    }

    /// Tie up at the nearest dock in reach.
    pub fn dock(&mut self, docks: &[Dock]) -> Result<String, SailError> {
        let nearest = docks
            .iter()
            .filter_map(|dock| {
                let dx = dock.pos[0] - self.pos[0];
                let dy = dock.pos[1] - self.pos[1];
                let dist = (dx * dx + dy * dy).sqrt();
                (dist <= dock.radius).then_some((dist, dock))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, dock)| dock)
            .ok_or(SailError::NotDockedInReach)?;
        self.docked_at = Some(nearest.id.clone());
        Ok(nearest.id.clone())
    }

    /// Cast off from the dock so the boat can sail again.
    pub fn undock(&mut self) -> Result<(), SailError> {
        if self.docked_at.take().is_some() {
            Ok(())
        } else {
            Err(SailError::NotDocked)
        }
    }

    /// Heading as a unit vector on the water plane.
    pub fn forward(&self) -> [f32; 2] {
        [
            self.heading_radians.cos(),
            self.heading_radians.sin(),
        ]
    }
}

/// How strongly the sail pushes the boat. A tailwind gives full push, a
/// headwind gives a small part of it, and a furled sail gives nothing.
pub fn sail_thrust(wind: &Wind, heading_radians: f32, sail: f32) -> f32 {
    let sail = sail.clamp(0.0, 1.0);
    if sail <= 0.0 {
        return 0.0;
    }
    let align = (wind.dir_radians - heading_radians).cos();
    // -1 is dead headwind, +1 is dead tailwind.
    let answer = 0.35 + 0.65 * ((align + 1.0) * 0.5);
    wind.strength.clamp(0.0, 1.0) * sail * answer * SAIL_TOP_SPEED
}

/// Move a boat for one time step. The boat moves only when its next hull cell
/// is deep water. On land or shallow water the boat stays where it is and
/// returns `BlockedByLand`. A docked boat stays tied up.
pub fn sail_step(
    boat: &mut SailBoat,
    wind: &Wind,
    dt_secs: f32,
    depth_at: impl Fn(i32, i32) -> i32,
) -> Result<f32, SailError> {
    if boat.docked_at.is_some() {
        return Ok(0.0);
    }
    let speed = sail_thrust(wind, boat.heading_radians, boat.sail);
    if speed <= 0.0 || dt_secs <= 0.0 {
        return Ok(0.0);
    }
    let forward = boat.forward();
    let next_x = boat.pos[0] + forward[0] * speed * dt_secs;
    let next_y = boat.pos[1] + forward[1] * speed * dt_secs;
    let cell = (next_x.floor() as i32, next_y.floor() as i32);
    if depth_at(cell.0, cell.1) < DEEP_WATER_MIN_DEPTH {
        return Err(SailError::BlockedByLand);
    }
    boat.pos[0] = next_x;
    boat.pos[1] = next_y;
    Ok(speed)
}
