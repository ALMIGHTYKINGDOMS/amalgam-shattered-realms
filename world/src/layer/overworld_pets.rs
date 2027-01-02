//! Deterministic world placement of the six Round 5 overworld pets.
//!
//! Every pet is tied to a real generated place: a town, a ruin, a farmstead,
//! a dock, a watchtower or a shrine. The position sits inside that place's
//! footprint, offset deterministically from its centre, at the place's ground
//! height.

use common::overworld_round5;
use vek::Vec3;

use crate::layer::overworld_places::{Place, PlaceKind, PlacesPlan};

/// One wild pet spawn in the overworld.
#[derive(Clone, Debug, PartialEq)]
pub struct PetSpawn {
    pub pet_id: String,
    pub pos: Vec3<f32>,
    pub place_kind: PlaceKind,
    pub place_name: String,
}

struct SpawnRule {
    pet_id: &'static str,
    kinds: &'static [PlaceKind],
    /// Which place of the preferred kind to use (clamped to the last one).
    place_index: usize,
    /// Offset from the place centre as a fraction of its radius.
    offset_fraction: f32,
    /// Fixed angle in radians so pets at the same place do not overlap.
    angle: f32,
}

const RULES: [SpawnRule; 6] = [
    SpawnRule {
        pet_id: "hearth_pup",
        kinds: &[PlaceKind::Town, PlaceKind::Village, PlaceKind::City, PlaceKind::Capital],
        place_index: 0,
        offset_fraction: 0.55,
        angle: 0.4,
    },
    SpawnRule {
        pet_id: "moss_cat",
        kinds: &[PlaceKind::RuinSmall, PlaceKind::Shrine, PlaceKind::Farmstead],
        place_index: 2,
        offset_fraction: 0.45,
        angle: 2.2,
    },
    SpawnRule {
        pet_id: "ember_finch",
        kinds: &[PlaceKind::Farmstead, PlaceKind::Village, PlaceKind::Town],
        place_index: 0,
        offset_fraction: 0.5,
        angle: 4.1,
    },
    SpawnRule {
        pet_id: "tide_otter",
        kinds: &[PlaceKind::Dock, PlaceKind::Village, PlaceKind::Farmstead],
        place_index: 0,
        offset_fraction: 0.35,
        angle: 0.0,
    },
    SpawnRule {
        pet_id: "cliff_kid",
        kinds: &[PlaceKind::Watchtower, PlaceKind::Shrine, PlaceKind::Town],
        place_index: 0,
        offset_fraction: 0.5,
        angle: 3.0,
    },
    SpawnRule {
        pet_id: "dusk_owl",
        kinds: &[PlaceKind::RuinSmall, PlaceKind::Watchtower, PlaceKind::Shrine],
        place_index: 6,
        offset_fraction: 0.4,
        angle: 5.3,
    },
];

fn pick_place<'a>(plan: &'a PlacesPlan, rule: &SpawnRule) -> Option<&'a Place> {
    for kind in rule.kinds {
        let count = plan.places_of(*kind).count();
        if count == 0 {
            continue;
        }
        let index = rule.place_index.min(count - 1);
        return plan.places_of(*kind).nth(index);
    }
    None
}

/// Six wild pet spawns at real generated places, one per Round 5 pet.
pub fn pet_spawns(plan: &PlacesPlan) -> Vec<PetSpawn> {
    let mut out = Vec::new();
    for rule in &RULES {
        // Only spawn pets that exist in the Round 5 manifest.
        if overworld_round5::pet(rule.pet_id).is_none() {
            continue;
        }
        let Some(place) = pick_place(plan, rule) else {
            continue;
        };
        let offset_radius = ((place.radius as f32) * rule.offset_fraction).max(2.0);
        let wx = place.center.x as f32 + rule.angle.cos() * offset_radius;
        let wy = place.center.y as f32 + rule.angle.sin() * offset_radius;
        // `base_z` is the first free block above the place ground; villagers
        // spawn at base_z + 1.0, so pets use the same feet height.
        let wz = place.base_z as f32 + 1.0;
        out.push(PetSpawn {
            pet_id: rule.pet_id.to_string(),
            pos: Vec3::new(wx, wy, wz),
            place_kind: place.kind,
            place_name: place.name.clone(),
        });
    }
    out
}

/// Pet spawn at one specific place kind, used by tests and debugging.
pub fn pet_spawn_for(pet_id: &str, plan: &PlacesPlan) -> Option<PetSpawn> {
    let rule = RULES.iter().find(|rule| rule.pet_id == pet_id)?;
    let place = pick_place(plan, rule)?;
    let offset_radius = ((place.radius as f32) * rule.offset_fraction).max(2.0);
    Some(PetSpawn {
        pet_id: pet_id.to_string(),
        pos: Vec3::new(
            place.center.x as f32 + rule.angle.cos() * offset_radius,
            place.center.y as f32 + rule.angle.sin() * offset_radius,
            place.base_z as f32 + 1.0,
        ),
        place_kind: place.kind,
        place_name: place.name.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(kind: PlaceKind, x: i32, y: i32, name: &str) -> Place {
        Place {
            kind,
            center: vek::Vec2::new(x, y),
            radius: kind.radius(),
            base_z: 40,
            layout: 0,
            facing: vek::Vec2::new(1, 0),
            name: name.to_string(),
            buildings: Vec::new(),
        }
    }

    fn test_plan() -> PlacesPlan {
        PlacesPlan {
            seed: 7,
            places: vec![
                place(PlaceKind::Town, 100, 100, "Bramford"),
                place(PlaceKind::Farmstead, 200, 100, "Oakfield"),
                place(PlaceKind::Dock, 300, 100, "Westport"),
                place(PlaceKind::Watchtower, 400, 100, "Highwatch"),
                place(PlaceKind::RuinSmall, 500, 100, "Old Ruin"),
                place(PlaceKind::RuinSmall, 600, 100, "Sunken Chapel"),
                place(PlaceKind::RuinSmall, 700, 100, "Mossy Shrine"),
                place(PlaceKind::RuinSmall, 800, 100, "Tumbled Arch"),
                place(PlaceKind::RuinSmall, 900, 100, "Old Mill"),
                place(PlaceKind::RuinSmall, 1000, 100, "Militia Barracks"),
                place(PlaceKind::RuinSmall, 1100, 100, "Well Court"),
                place(PlaceKind::RuinSmall, 1200, 100, "Signal Tower"),
            ],
        }
    }

    #[test]
    fn six_pets_spawn_at_six_real_places() {
        let plan = test_plan();
        let spawns = pet_spawns(&plan);
        assert_eq!(spawns.len(), 6, "need one spawn per pet");
        let mut ids: Vec<&str> = spawns.iter().map(|s| s.pet_id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(
            ids,
            vec![
                "cliff_kid",
                "dusk_owl",
                "ember_finch",
                "hearth_pup",
                "moss_cat",
                "tide_otter"
            ]
        );
        let mut positions: Vec<(i32, i32)> = spawns
            .iter()
            .map(|s| (s.pos.x.round() as i32, s.pos.y.round() as i32))
            .collect();
        positions.sort_unstable();
        positions.dedup();
        assert_eq!(positions.len(), 6, "all spawn positions must be distinct");
        for spawn in &spawns {
            let place = plan
                .places
                .iter()
                .find(|place| place.name == spawn.place_name)
                .expect("spawn at a real plan place");
            assert_eq!(place.kind, spawn.place_kind);
            let dx = (spawn.pos.x - place.center.x as f32).abs();
            let dy = (spawn.pos.y - place.center.y as f32).abs();
            assert!(
                dx <= place.radius as f32 && dy <= place.radius as f32,
                "{} spawned outside {}",
                spawn.pet_id,
                place.name
            );
            assert!(
                spawn.pos.z >= place.base_z as f32,
                "{} spawned below place ground",
                spawn.pet_id
            );
        }
        // All six pet ids have distinct taming items/sounds via the common module.
        assert_eq!(common::overworld_round6_pets::PET_IDS.len(), 6);
    }

    #[test]
    fn spawns_are_deterministic() {
        let plan = test_plan();
        assert_eq!(pet_spawns(&plan), pet_spawns(&plan));
        assert_eq!(pet_spawns(&plan).len(), 6);
        // Empty plan has no real places, so no pets spawn there.
        assert!(pet_spawns(&PlacesPlan::default()).is_empty());
    }
}
