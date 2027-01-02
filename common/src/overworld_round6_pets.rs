//! Round 6 overworld pet runtime: spawn and taming rules, pet bodies for the
//! six Round 5 pets, tame/follow sound asset names, and the follow step used by
//! the server pet system. All logic here is pure and headless-testable.

use crate::{
    comp::{
        Body,
        body::{bird_medium, quadruped_small},
        pet::is_tameable,
    },
    overworld_round5::{self, PetDef},
};
use serde::{Deserialize, Serialize};
use vek::{Vec2, Vec3};

/// Stable ids of the six Round 5 overworld pets, in pets.ron order.
pub const PET_IDS: [&str; 6] = [
    "hearth_pup",
    "moss_cat",
    "ember_finch",
    "tide_otter",
    "cliff_kid",
    "dusk_owl",
];

/// Pets stay at least this far from their owner so they do not push the player.
pub const MIN_OWNER_DISTANCE: f32 = 1.35;
/// A pet never takes a horizontal step onto ground this much higher.
pub const MAX_STEP_UP: f32 = 1.25;
/// A pet never takes a horizontal step down a drop larger than this.
pub const MAX_STEP_DOWN: f32 = 3.0;
/// Lost pets further than this from their owner teleport back.
pub const LOST_PET_DISTANCE: f32 = 200.0;
/// Minimum seconds between follow sounds for one pet.
pub const FOLLOW_SOUND_INTERVAL: f64 = 8.0;
/// Maximum number of owned pets per player (same as the collar rule).
pub const MAX_OWNED_PETS: usize = 3;

/// Sound asset specifier for taming a pet.
pub fn tame_sound_asset(pet_id: &str) -> Option<String> {
    overworld_round5::pet(pet_id)?;
    Some(format!("voxygen.audio.sfx.overworld_round6.pet_{pet_id}_tame"))
}

/// Sound asset specifier for a pet following its owner.
pub fn follow_sound_asset(pet_id: &str) -> Option<String> {
    overworld_round5::pet(pet_id)?;
    Some(format!(
        "voxygen.audio.sfx.overworld_round6.pet_{pet_id}_follow"
    ))
}

/// Relative file path of the tame sound, for file existence tests.
pub fn tame_sound_file(pet_id: &str) -> Option<String> {
    Some(format!("assets/voxygen/audio/sfx/overworld_round6/pet_{pet_id}_tame.ogg"))
}

/// Relative file path of the follow sound, for file existence tests.
pub fn follow_sound_file(pet_id: &str) -> Option<String> {
    Some(format!(
        "assets/voxygen/audio/sfx/overworld_round6/pet_{pet_id}_follow.ogg"
    ))
}

/// Returns the Round 5 pet definition when `art` is one of the six pet ids.
pub fn round5_pet_def(art: Option<&str>) -> Option<&'static PetDef> {
    let id = art?;
    PET_IDS
        .iter()
        .find(|pet_id| **pet_id == id)
        .and_then(|pet_id| overworld_round5::pet(pet_id))
}

/// True when the overworld art id names one of the six Round 5 pets.
pub fn is_round5_pet_art(art: Option<&str>) -> bool { round5_pet_def(art).is_some() }

/// True when `item_id` is the exact taming item for the pet with `art`.
pub fn can_tame_with_item(art: Option<&str>, item_id: &str) -> bool {
    round5_pet_def(art).is_some_and(|def| def.taming_item == item_id)
}

/// True when `item_id` is the taming item of any Round 5 pet.
pub fn is_round5_taming_item(item_id: &str) -> bool {
    PET_IDS.iter().any(|pet_id| {
        overworld_round5::pet(pet_id).is_some_and(|def| def.taming_item == item_id)
    })
}

/// Taming item for a Round 5 pet.
pub fn taming_item(pet_id: &str) -> Option<&'static str> {
    overworld_round5::pet(pet_id).map(|def| def.taming_item.as_str())
}

/// Game body used to represent a Round 5 pet in the world. All of these are
/// tameable bodies accepted by the existing pet component and persistence.
pub fn pet_body(pet_id: &str) -> Option<Body> {
    use bird_medium::Body as Bird;
    use bird_medium::BodyType as BirdType;
    use bird_medium::Species as BirdSpecies;
    use quadruped_small::Body as Small;
    use quadruped_small::BodyType as SmallType;
    use quadruped_small::Species as SmallSpecies;

    let small = |species, body_type| {
        Some(Body::QuadrupedSmall(Small {
            species,
            body_type,
        }))
    };
    let bird = |species, body_type| {
        Some(Body::BirdMedium(Bird {
            species,
            body_type,
        }))
    };
    match pet_id {
        "hearth_pup" => small(SmallSpecies::Dog, SmallType::Male),
        "moss_cat" => small(SmallSpecies::Cat, SmallType::Female),
        "ember_finch" => bird(BirdSpecies::Cockatiel, BirdType::Male),
        "tide_otter" => small(SmallSpecies::Beaver, SmallType::Female),
        "cliff_kid" => small(SmallSpecies::Goat, SmallType::Female),
        "dusk_owl" => bird(BirdSpecies::HornedOwl, BirdType::Female),
        _ => None,
    }
}

/// All six pet bodies are valid tameable bodies.
pub fn all_pet_bodies_are_tameable() -> bool {
    PET_IDS
        .iter()
        .all(|pet_id| pet_body(pet_id).is_some_and(|body| is_tameable(&body)))
}

/// Result of one follow step for a pet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FollowStep {
    pub pos: Vec3<f32>,
    pub moved: bool,
    pub teleported: bool,
}

fn floor_clamp(mut pos: Vec3<f32>, floor: Option<f32>) -> Vec3<f32> {
    if let Some(floor) = floor
        && pos.z < floor
    {
        pos.z = floor;
    }
    pos
}

/// One follow step for a pet.
///
/// `ground_at(x, y)` returns the solid ground height (feet z) at a column, or
/// `None` when the column is not loaded or has no solid ground. `walkable_at`
/// returns false for water, air and blocked columns. The step:
/// - keeps the pet at least [`MIN_OWNER_DISTANCE`] from the owner so it cannot
///   push the player;
/// - follows the owner at `follow_speed`, stopping at `stay_distance`;
/// - never steps onto ground more than [`MAX_STEP_UP`] above or more than
///   [`MAX_STEP_DOWN`] below the pet, so it does not walk off cliffs or into
///   unloaded chunks;
/// - never returns a z below the solid ground height;
/// - stays still when `staying` is true;
/// - teleports next to the owner when further than [`LOST_PET_DISTANCE`].
pub fn follow_step(
    pet_def: &PetDef,
    owner_pos: Vec3<f32>,
    pet_pos: Vec3<f32>,
    staying: bool,
    dt: f32,
    ground_at: impl Fn(f32, f32) -> Option<f32>,
    walkable_at: impl Fn(f32, f32) -> bool,
) -> FollowStep {
    let current_floor = ground_at(pet_pos.x, pet_pos.y);
    let base_pos = floor_clamp(pet_pos, current_floor);

    if staying || !dt.is_finite() || dt <= 0.0 {
        return FollowStep {
            pos: base_pos,
            moved: false,
            teleported: false,
        };
    }

    let delta = owner_pos.xy() - pet_pos.xy();
    let dist = delta.magnitude();
    if !dist.is_finite() {
        return FollowStep {
            pos: base_pos,
            moved: false,
            teleported: false,
        };
    }

    // Lost pet: teleport next to the owner on real ground.
    if dist > LOST_PET_DISTANCE {
        let dir = if dist > 0.01 {
            delta / dist
        } else {
            Vec2::new(1.0, 0.0)
        };
        let stop = pet_def.stay_distance.clamp(2.0, 4.0);
        let target_xy = owner_pos.xy() + dir * (stop + 0.75);
        let target_floor = ground_at(target_xy.x, target_xy.y);
        let target_ok = target_floor.is_some() && walkable_at(target_xy.x, target_xy.y);
        let (xy, z) = if target_ok {
            (target_xy, target_floor.unwrap_or(owner_pos.z))
        } else {
            (owner_pos.xy(), owner_pos.z)
        };
        let pos = Vec3::new(xy.x, xy.y, z);
        return FollowStep {
            pos,
            moved: pos != pet_pos,
            teleported: true,
        };
    }

    // Never stand inside the owner. Step directly away to the minimum radius.
    if dist < MIN_OWNER_DISTANCE {
        let away = if dist > 0.001 {
            -delta / dist
        } else {
            Vec2::new(1.0, 0.0)
        };
        let target_xy = owner_pos.xy() + away * MIN_OWNER_DISTANCE;
        if walkable_at(target_xy.x, target_xy.y)
            && let Some(floor) = ground_at(target_xy.x, target_xy.y)
            && (floor - base_pos.z) <= MAX_STEP_UP
            && (base_pos.z - floor) <= MAX_STEP_DOWN
        {
            let pos = Vec3::new(target_xy.x, target_xy.y, floor);
            return FollowStep {
                pos,
                moved: (pos - pet_pos).magnitude() > 1e-4,
                teleported: false,
            };
        }
        return FollowStep {
            pos: base_pos,
            moved: false,
            teleported: false,
        };
    }

    let stop = pet_def.stay_distance.clamp(2.0, 4.0);
    if dist <= stop {
        return FollowStep {
            pos: base_pos,
            moved: base_pos != pet_pos,
            teleported: false,
        };
    }

    let max_step = pet_def.follow_speed.max(0.5) * dt.min(0.5);
    let step = max_step.min(dist - stop).max(0.0);
    let next_xy = pet_pos.xy() + (delta / dist) * step;

    // Terrain guard: only move where the target column has solid, walkable
    // ground within the step up/down limits.
    let Some(next_floor) = ground_at(next_xy.x, next_xy.y) else {
        return FollowStep {
            pos: base_pos,
            moved: false,
            teleported: false,
        };
    };
    if !walkable_at(next_xy.x, next_xy.y)
        || next_floor > base_pos.z + MAX_STEP_UP
        || next_floor < base_pos.z - MAX_STEP_DOWN
    {
        return FollowStep {
            pos: base_pos,
            moved: false,
            teleported: false,
        };
    }
    let pos = Vec3::new(next_xy.x, next_xy.y, next_floor);
    FollowStep {
        pos,
        moved: (pos - pet_pos).xy().magnitude() > 1e-4 || (pos.z - pet_pos.z).abs() > 1e-4,
        teleported: false,
    }
}

/// True when a pet that moved should emit its follow sound now.
pub fn should_emit_follow_sound(last_play: Option<f64>, now: f64, moved: bool, staying: bool) -> bool {
    moved && !staying && last_play.is_none_or(|last| now - last >= FOLLOW_SOUND_INTERVAL)
}

/// Saved state of a tamed overworld pet, used by the server persistence
/// roundtrip test. The live pet components (Pet, Body, Stats, Alignment) stay
/// in the normal ECS persistence path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TamedPetSave {
    pub pet_id: String,
    pub owner_uid: u64,
    pub name: String,
    pub body: Body,
    pub pos: [f32; 3],
}

impl TamedPetSave {
    pub fn to_stats(&self) -> crate::comp::Stats {
        let mut stats = crate::comp::Stats::new(crate::comp::Content::Plain(self.name.clone()), self.body.clone());
        stats.overworld_art = Some(self.pet_id.clone());
        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overworld_round5;

    fn test_def(pet_id: &str) -> &'static PetDef {
        overworld_round5::pet(pet_id).expect("round 5 pet")
    }

    #[test]
    fn six_pets_have_bodies_tame_items_and_sounds() {
        assert_eq!(overworld_round5::pets().len(), 6);
        for pet in overworld_round5::pets() {
            assert!(PET_IDS.contains(&pet.id.as_str()), "unexpected pet {}", pet.id);
            let body = pet_body(&pet.id).expect("pet body");
            assert!(is_tameable(&body), "{} body is not tameable", pet.id);
            assert!(can_tame_with_item(Some(&pet.id), &pet.taming_item));
            assert!(!can_tame_with_item(Some(&pet.id), "common.items.food.apple"));
            assert_eq!(taming_item(&pet.id), Some(pet.taming_item.as_str()));
            assert!(tame_sound_asset(&pet.id).unwrap().ends_with("_tame"));
            assert!(follow_sound_asset(&pet.id).unwrap().ends_with("_follow"));
            assert!(
                tame_sound_asset(&pet.id).unwrap() != follow_sound_asset(&pet.id).unwrap()
            );
            let project = overworld_round5::project_file(&tame_sound_file(&pet.id).unwrap());
            assert!(project.is_file(), "missing {}", project.display());
            let project = overworld_round5::project_file(&follow_sound_file(&pet.id).unwrap());
            assert!(project.is_file(), "missing {}", project.display());
        }
        assert!(all_pet_bodies_are_tameable());
        assert!(is_round5_pet_art(Some("hearth_pup")));
        assert!(!is_round5_pet_art(Some("griffin")));
        assert!(!is_round5_pet_art(None));
        assert!(!can_tame_with_item(Some("griffin"), "common.items.food.carrot"));
        for pet in overworld_round5::pets() {
            assert!(tame_sound_asset(&pet.id).is_some());
            assert!(is_round5_taming_item(&pet.taming_item));
        }
    }

    #[test]
    fn follow_moves_to_owner_and_stops_within_a_few_blocks() {
        let def = test_def("hearth_pup");
        let ground = |_: f32, _: f32| Some(10.0_f32);
        let walk = |_: f32, _: f32| true;
        let owner = Vec3::new(0.0, 0.0, 10.0);
        let mut pet = Vec3::new(30.0, 0.0, 10.0);
        for _ in 0..200 {
            let step = follow_step(def, owner, pet, false, 0.1, ground, walk);
            pet = step.pos;
            assert!(pet.z >= 10.0, "pet sank below ground: {pet}");
        }
        let dist = (pet.xy() - owner.xy()).magnitude();
        assert!(dist <= def.stay_distance + 0.05, "pet stopped too far: {dist}");
        assert!(dist >= MIN_OWNER_DISTANCE, "pet too close: {dist}");
    }

    #[test]
    fn follow_step_moves_at_pet_speed() {
        let def = test_def("moss_cat");
        let ground = |_: f32, _: f32| Some(4.0_f32);
        let walk = |_: f32, _: f32| true;
        let step = follow_step(
            def,
            Vec3::new(0.0, 0.0, 4.0),
            Vec3::new(20.0, 0.0, 4.0),
            false,
            0.1,
            ground,
            walk,
        );
        assert!(step.moved && !step.teleported);
        let moved = 20.0 - step.pos.x;
        assert!((moved - def.follow_speed * 0.1).abs() < 0.05, "moved {moved}");
        assert_eq!(step.pos.z, 4.0);
    }

    #[test]
    fn follow_does_not_push_or_overlap_the_player() {
        let def = test_def("tide_otter");
        let ground = |_: f32, _: f32| Some(0.0_f32);
        let walk = |_: f32, _: f32| true;
        let owner = Vec3::new(0.0, 0.0, 0.0);
        for pet_start in [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.4, 0.0, 0.0),
            Vec3::new(-0.8, 0.2, 0.0),
        ] {
            let step = follow_step(def, owner, pet_start, false, 0.1, ground, walk);
            let dist = (step.pos.xy() - owner.xy()).magnitude();
            assert!(
                dist >= MIN_OWNER_DISTANCE - 1e-3,
                "pet stays too close: {dist} from {pet_start:?}"
            );
            assert!(step.pos.z >= 0.0);
        }
    }

    #[test]
    fn follow_does_not_fall_through_terrain_or_walk_off_cliffs() {
        let def = test_def("dusk_owl");
        // Below ground on the current column is lifted to the floor.
        let under = follow_step(
            def,
            Vec3::new(0.0, 0.0, 12.0),
            Vec3::new(20.0, 0.0, 5.0),
            false,
            0.1,
            |_, _| Some(12.0),
            |_, _| true,
        );
        assert!(under.pos.z >= 12.0, "pet under ground: {:?}", under.pos);

        // A drop bigger than MAX_STEP_DOWN blocks the horizontal step.
        let cliff = follow_step(
            def,
            Vec3::new(0.0, 0.0, 2.0),
            Vec3::new(20.0, 0.0, 10.0),
            false,
            0.1,
            |x, _| if x < 19.5 { Some(10.0) } else { Some(2.0) },
            |_, _| true,
        );
        assert!(!cliff.moved, "pet walked off a cliff");
        assert_eq!(cliff.pos.z, 10.0);

        // Water or unloaded ground blocks the horizontal step.
        let water = follow_step(
            def,
            Vec3::new(0.0, 0.0, 10.0),
            Vec3::new(20.0, 0.0, 10.0),
            false,
            0.1,
            |_, _| Some(10.0),
            |_, _| false,
        );
        assert!(!water.moved);

        let unloaded = follow_step(
            def,
            Vec3::new(0.0, 0.0, 10.0),
            Vec3::new(20.0, 0.0, 10.0),
            false,
            0.1,
            |_, _| None,
            |_, _| true,
        );
        assert!(!unloaded.moved);
    }

    #[test]
    fn staying_pet_holds_position_and_lost_pet_teleports() {
        let def = test_def("ember_finch");
        let ground = |_: f32, _: f32| Some(3.0_f32);
        let walk = |_: f32, _: f32| true;
        let stay = follow_step(
            def,
            Vec3::new(100.0, 0.0, 3.0),
            Vec3::new(0.0, 0.0, 3.0),
            true,
            0.1,
            ground,
            walk,
        );
        assert!(!stay.moved && !stay.teleported);
        assert_eq!(stay.pos, Vec3::new(0.0, 0.0, 3.0));

        let lost = follow_step(
            def,
            Vec3::new(0.0, 0.0, 3.0),
            Vec3::new(500.0, 0.0, 3.0),
            false,
            0.1,
            ground,
            walk,
        );
        assert!(lost.teleported && lost.moved);
        let dist = (lost.pos.xy()).magnitude();
        assert!(dist > 2.0 && dist < 6.0, "lost teleport dist {dist}");
        assert_eq!(lost.pos.z, 3.0);
    }

    #[test]
    fn follow_sound_throttle() {
        assert!(should_emit_follow_sound(None, 0.0, true, false));
        assert!(!should_emit_follow_sound(Some(0.0), 1.0, true, false));
        assert!(!should_emit_follow_sound(None, 0.0, true, true));
        assert!(!should_emit_follow_sound(None, 0.0, false, false));
        assert!(should_emit_follow_sound(
            Some(0.0),
            FOLLOW_SOUND_INTERVAL + 0.1,
            true,
            false
        ));
    }
}
