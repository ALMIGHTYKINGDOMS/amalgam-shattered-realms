//! Peaceful farm animals: herds, babies, breeding, produce, taming, riding
//! and simple behaviour choices. Uses existing item ids for produce.

use crate::comp::Item;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnimalKind { Cow, Sheep, Goat, Pig, Chicken, Horse }

impl AnimalKind {
    pub const ALL: [Self; 6] = [Self::Cow, Self::Sheep, Self::Goat, Self::Pig, Self::Chicken, Self::Horse];
    pub const fn name(self) -> &'static str {
        match self { Self::Cow => "Cow", Self::Sheep => "Sheep", Self::Goat => "Goat", Self::Pig => "Pig", Self::Chicken => "Chicken", Self::Horse => "Horse" }
    }
    pub const fn baby_name(self) -> Option<&'static str> {
        match self { Self::Cow => Some("Calf"), Self::Sheep => Some("Lamb"), Self::Pig => Some("Piglet"), _ => None }
    }
    pub const fn herd_size(self) -> (u8, u8) {
        match self { Self::Cow => (2, 4), Self::Sheep => (3, 6), Self::Goat => (2, 4), Self::Pig => (2, 5), Self::Chicken => (2, 4), Self::Horse => (1, 3) }
    }
    pub const fn is_mount(self) -> bool { matches!(self, Self::Horse) }
}

/// A member of a spawned herd. Young animals follow a parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HerdMember { pub kind: AnimalKind, pub baby: bool, pub follows: bool }

/// Spawn a small herd. `roll` is in [0, 1).
pub fn spawn_herd(kind: AnimalKind, roll: f32) -> Vec<HerdMember> {
    let (lo, hi) = kind.herd_size();
    let n = lo + ((roll.clamp(0.0, 0.999) * (hi - lo + 1) as f32) as u8).min(hi - lo);
    let mut out = Vec::new();
    for i in 0..n {
        let baby = kind.baby_name().is_some() && i == 0 && n > 2;
        out.push(HerdMember { kind, baby, follows: baby });
    }
    out
}

/// Adults breed only after both have been fed.
pub fn can_breed(kind_a: AnimalKind, kind_b: AnimalKind, fed_a: bool, fed_b: bool) -> bool {
    kind_a == kind_b && fed_a && fed_b && kind_a.baby_name().is_some()
}

pub fn breed(kind: AnimalKind, fed_a: bool, fed_b: bool) -> Option<AnimalKind> {
    can_breed(kind, kind, fed_a, fed_b).then_some(kind)
}

/// Tool used for produce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FarmTool { Hand, Bucket, Shears }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Produce { pub item_id: &'static str, pub amount: u32 }

/// Collect produce from an adult animal.
pub fn collect_produce(kind: AnimalKind, tool: FarmTool) -> Option<Produce> {
    match (kind, tool) {
        (AnimalKind::Cow | AnimalKind::Goat, FarmTool::Bucket) => Some(Produce { item_id: "common.items.food.milk", amount: 1 }),
        (AnimalKind::Sheep, FarmTool::Shears) => Some(Produce { item_id: "common.items.crafting_ing.cloth.wool", amount: 1 }),
        (AnimalKind::Chicken, FarmTool::Hand) => Some(Produce { item_id: "common.items.food.egg", amount: 1 }),
        _ => None,
    }
}

/// Taming and riding state for a mount or pet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TameState { pub owner: Option<String>, pub name: Option<String>, pub saddled: bool, pub food_fed: u32 }

impl TameState {
    pub fn new(name: impl Into<String>) -> Self { Self { owner: None, name: Some(name.into()), saddled: false, food_fed: 0 } }
    pub fn feed(&mut self) { self.food_fed += 1; }
    pub fn try_tame(&mut self, owner: impl Into<String>) -> bool {
        if self.owner.is_none() && self.food_fed >= 1 { self.owner = Some(owner.into()); true } else { false }
    }
    pub fn saddle(&mut self) -> bool { if self.owner.is_some() { self.saddled = true; true } else { false } }
    pub fn can_ride(&self) -> bool { self.owner.is_some() && self.saddled }
}

/// Walking and galloping speed for a mount.
pub fn mount_speed(kind: AnimalKind, walking: f32, gallop: bool) -> f32 {
    if !kind.is_mount() { return walking; }
    if gallop { walking * 1.8 } else { walking }
}

/// Simple behaviour states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimalState { Graze, Wander, Flee, FollowParent, Hunt, Fly, Land, Swim, CatchFish }

pub fn next_state(kind: AnimalKind, hit: bool, hungry_predator: bool, near_prey: bool, on_ground: bool, in_water: bool) -> AnimalState {
    if hit { return AnimalState::Flee; }
    if hungry_predator && near_prey { return AnimalState::Hunt; }
    if matches!(kind, AnimalKind::Chicken) { return if in_water { AnimalState::Swim } else if on_ground { AnimalState::Wander } else { AnimalState::Land }; }
    if matches!(kind, AnimalKind::Horse) { return if in_water { AnimalState::Swim } else { AnimalState::Graze }; }
    if in_water { AnimalState::Swim } else { AnimalState::Graze }
}

/// Produce item ids with icon and text.
pub const PRODUCE_ITEMS: [&str; 3] = ["common.items.food.milk", "common.items.food.egg", "common.items.crafting_ing.cloth.wool"];

pub fn produce_item_exists(id: &str) -> bool { Item::new_from_asset(id).is_ok() }

/// Returns (hand item required, output item) for a right-click harvest on this body.
/// Empty required id means any hand item may be used. Returns None for other animals.
pub fn produce_offer(body: &crate::comp::Body, held_item_id: &str) -> Option<(&'static str, &'static str)> {
    use crate::comp::body::{bird_medium, quadruped_medium, quadruped_small};
    match body {
        crate::comp::Body::QuadrupedMedium(q) if q.species == quadruped_medium::Species::Cattle => {
            (held_item_id == "common.items.utility.farm_bucket")
                .then_some(("common.items.utility.farm_bucket", "common.items.utility.milk_bucket"))
        },
        crate::comp::Body::QuadrupedSmall(q) if q.species == quadruped_small::Species::Goat => {
            (held_item_id == "common.items.utility.farm_bucket")
                .then_some(("common.items.utility.farm_bucket", "common.items.utility.milk_bucket"))
        },
        crate::comp::Body::QuadrupedSmall(q) if q.species == quadruped_small::Species::Sheep => {
            (held_item_id == "common.items.utility.farm_shears")
                .then_some(("common.items.utility.farm_shears", "common.items.crafting_ing.cloth.wool"))
        },
        crate::comp::Body::BirdMedium(b) if b.species == bird_medium::Species::Chicken => {
            Some(("", "common.items.food.egg"))
        },
        _ => None,
    }
}
