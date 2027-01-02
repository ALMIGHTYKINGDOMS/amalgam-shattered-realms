//! Peaceful farm animals: herds, babies, breeding, produce, taming, riding
//! and simple behaviour choices. Uses existing item ids for produce.

use crate::comp::Item;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnimalKind { Cow, Sheep, Goat, Pig, Chicken, Horse }

impl AnimalKind {
    pub const ALL: [Self; 6] = [Self::Cow, Self::Sheep, Self::Goat, Self::Pig, Self::Chicken, Self::Horse];
    pub const fn name(self) -> &'static str {
        match self { Self::Cow => "Cow", Self::Sheep => "Sheep", Self::Goat => "Goat", Self::Pig => "Pig", Self::Chicken => "Chicken", Self::Horse => "Horse" }
    }
    pub const fn baby_name(self) -> Option<&'static str> {
        match self { Self::Cow => Some("Calf"), Self::Sheep => Some("Lamb"), Self::Goat => Some("Kid"), Self::Pig => Some("Piglet"), Self::Chicken => Some("Chick"), Self::Horse => None }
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

/// How long a baby takes to become a full-size adult, in seconds.
pub const GROWTH_TIME: f32 = 90.0;
/// A baby stays within this distance of its parent, in blocks.
pub const FOLLOW_DISTANCE: f32 = 3.0;
/// Baby walk speed toward its parent, in blocks per second.
pub const FOLLOW_SPEED: f32 = 4.0;

/// Stored animal age. Persisted on the entity so save and reload keep it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimalAge {
    pub kind: AnimalKind,
    pub age: f32,
}

impl AnimalAge {
    pub fn new_baby(kind: AnimalKind) -> Self { Self { kind, age: 0.0 } }
    pub fn tick(&mut self, dt: f32) -> bool {
        let was_adult = self.is_adult();
        self.age = (self.age + dt.max(0.0)).min(GROWTH_TIME);
        !was_adult && self.is_adult()
    }
    pub fn is_adult(&self) -> bool { self.age >= GROWTH_TIME }
    pub fn is_baby(&self) -> bool { !self.is_adult() }
    /// Body scale from 0.6 as a baby up to 1.0 as an adult.
    pub fn scale(&self) -> f32 { 0.6 + 0.4 * (self.age / GROWTH_TIME).clamp(0.0, 1.0) }
}

/// Move a baby toward its parent, but stop at FOLLOW_DISTANCE.
/// A baby inside that range does not move, so it stays near its parent.
pub fn follow_parent_step(baby: [f32; 3], parent: [f32; 3], dt: f32) -> [f32; 3] {
    let d = [parent[0] - baby[0], parent[1] - baby[1], parent[2] - baby[2]];
    let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if dist <= FOLLOW_DISTANCE || dist <= f32::EPSILON { return baby; }
    let step = (dist - FOLLOW_DISTANCE).min(FOLLOW_SPEED * dt.max(0.0));
    let k = step / dist;
    [baby[0] + d[0] * k, baby[1] + d[1] * k, baby[2] + d[2] * k]
}

/// Item ids that can feed an adult animal: wheat, seeds or animal food.
pub const FEED_ITEMS: [&str; 5] = [
    "common.items.overworld_library.crop_wheat_ripe",
    "common.items.crafting_ing.sentient_seed",
    "common.items.food.milk",
    "common.items.food.egg",
    "common.items.utility.milk_bucket",
];

pub fn is_feed_item(item_id: &str) -> bool { FEED_ITEMS.contains(&item_id) }

/// Try to feed an adult. Returns true if the item is valid feed.
pub fn feed_adult(item_id: &str) -> bool { is_feed_item(item_id) }

/// A fed pair of adults makes one baby of the same kind.
pub fn breed_baby(kind_a: AnimalKind, kind_b: AnimalKind, fed_a: bool, fed_b: bool) -> Option<AnimalAge> {
    can_breed(kind_a, kind_b, fed_a, fed_b).then(|| AnimalAge::new_baby(kind_a))
}

/// Animal kind for an entity body, for the five farm herd animals.
pub fn kind_for_body(body: &crate::comp::Body) -> Option<AnimalKind> {
    use crate::comp::body::{bird_medium, quadruped_medium, quadruped_small};
    match body {
        crate::comp::Body::QuadrupedMedium(q) if q.species == quadruped_medium::Species::Cattle => Some(AnimalKind::Cow),
        crate::comp::Body::QuadrupedSmall(q) if q.species == quadruped_small::Species::Sheep => Some(AnimalKind::Sheep),
        crate::comp::Body::QuadrupedSmall(q) if q.species == quadruped_small::Species::Goat => Some(AnimalKind::Goat),
        crate::comp::Body::QuadrupedSmall(q) if q.species == quadruped_small::Species::Pig => Some(AnimalKind::Pig),
        crate::comp::Body::BirdMedium(b) if b.species == bird_medium::Species::Chicken => Some(AnimalKind::Chicken),
        _ => None,
    }
}

/// Horse gallop tuning.
pub const MAX_STAMINA: f32 = 100.0;
pub const GALLOP_DRAIN_PER_SEC: f32 = 20.0;
pub const STAMINA_RECOVER_PER_SEC: f32 = 10.0;
/// After exhaustion, stamina must recover to this value before gallop works again.
pub const GALLOP_RECOVER_THRESHOLD: f32 = 15.0;
/// Gallop speed multiplier: about half again the walk speed.
pub const GALLOP_SPEED_MULTIPLIER: f32 = 1.5;

/// Tick horse stamina. Galloping drains it; resting recovers it.
/// Returns true if the horse is galloping this tick.
pub fn tick_gallop_stamina(stamina: &mut f32, exhausted: &mut bool, sprinting: bool, dt: f32) -> bool {
    tick_gallop_stamina_with_multiplier(stamina, exhausted, sprinting, dt, 1.0)
}

pub fn tick_gallop_stamina_with_multiplier(
    stamina: &mut f32,
    exhausted: &mut bool,
    sprinting: bool,
    dt: f32,
    recovery_multiplier: f32,
) -> bool {
    let dt = dt.max(0.0);
    if sprinting {
        if !*exhausted && *stamina > 0.0 {
            *stamina = (*stamina - GALLOP_DRAIN_PER_SEC * dt).max(0.0);
            if *stamina <= 0.0 {
                *exhausted = true;
            }
            true
        } else {
            // Still trying to sprint while exhausted: no gallop and no recovery.
            false
        }
    } else {
        *stamina = (*stamina + STAMINA_RECOVER_PER_SEC * recovery_multiplier * dt).min(MAX_STAMINA);
        if *exhausted && *stamina >= GALLOP_RECOVER_THRESHOLD {
            *exhausted = false;
        }
        false
    }
}

/// Speed for a mount. A gallop gives the boost only when stamina is left and
/// the horse is not exhausted.
pub fn gallop_speed(walk_speed: f32, stamina: f32, exhausted: bool, sprinting: bool) -> f32 {
    if sprinting && !exhausted && stamina > 0.0 {
        walk_speed * GALLOP_SPEED_MULTIPLIER
    } else {
        walk_speed
    }
}
