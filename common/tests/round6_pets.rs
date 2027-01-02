//! Round 6 overworld pet checks: spawn rules, taming items, follow step,
//! sound assets, and save/reload data.

use std::fs;
use veloren_common::{
    comp::pet::{is_tameable, is_tameable_art},
    overworld_round5,
    overworld_round6_pets::{self, FollowStep, MIN_OWNER_DISTANCE, TamedPetSave},
};
use vek::Vec3;

#[test]
fn all_six_pets_have_bodies_items_and_sounds() {
    let pets = overworld_round5::pets();
    assert_eq!(pets.len(), 6);
    assert_eq!(overworld_round6_pets::PET_IDS.len(), 6);
    assert!(overworld_round6_pets::all_pet_bodies_are_tameable());
    for pet in pets {
        let body = overworld_round6_pets::pet_body(&pet.id).expect("pet body");
        assert!(is_tameable(&body));
        // Round 5 pets must not be tamed by the generic collar check.
        assert!(
            !is_tameable_art(&body, Some(&pet.id)),
            "{} should use its own food item",
            pet.id
        );
        assert_eq!(overworld_round6_pets::taming_item(&pet.id), Some(pet.taming_item.as_str()));
        assert!(overworld_round6_pets::can_tame_with_item(
            Some(&pet.id),
            &pet.taming_item
        ));
        for wrong in [
            "common.items.food.apple",
            "common.items.utility.collar",
            "common.items.food.meat.bird_raw",
        ] {
            if wrong != pet.taming_item {
                assert!(!overworld_round6_pets::can_tame_with_item(Some(&pet.id), wrong));
            }
        }
        for (asset, path) in [
            (
                overworld_round6_pets::tame_sound_asset(&pet.id).unwrap(),
                overworld_round6_pets::tame_sound_file(&pet.id).unwrap(),
            ),
            (
                overworld_round6_pets::follow_sound_asset(&pet.id).unwrap(),
                overworld_round6_pets::follow_sound_file(&pet.id).unwrap(),
            ),
        ] {
            assert!(asset.starts_with("voxygen.audio.sfx.overworld_round6.pet_"));
            let full = overworld_round5::project_file(&path);
            let bytes = fs::read(&full).expect("pet sound file");
            assert!(bytes.len() > 400, "{path} too small");
            assert!(bytes.starts_with(b"OggS"), "{path} is not an OGG file");
        }
        assert_ne!(
            overworld_round6_pets::tame_sound_asset(&pet.id),
            overworld_round6_pets::follow_sound_asset(&pet.id)
        );
    }
    // Each pet sound is distinct (different files and different bytes).
    let mut sound_bytes = std::collections::HashSet::new();
    for pet in pets {
        for path in [
            overworld_round6_pets::tame_sound_file(&pet.id).unwrap(),
            overworld_round6_pets::follow_sound_file(&pet.id).unwrap(),
        ] {
            let bytes = fs::read(overworld_round5::project_file(&path)).unwrap();
            assert!(sound_bytes.insert(bytes), "duplicate pet sound {path}");
        }
    }
}

#[test]
fn follow_step_keeps_close_without_pushing_or_falling() {
    let def = overworld_round5::pet("ember_finch").unwrap();
    let owner = Vec3::new(0.0, 0.0, 20.0);
    let ground = |_: f32, _: f32| Some(20.0_f32);
    let walk = |_: f32, _: f32| true;

    // Moves toward a distant owner at follow speed.
    let step = overworld_round6_pets::follow_step(
        def,
        owner,
        Vec3::new(10.0, 0.0, 20.0),
        false,
        0.1,
        ground,
        walk,
    );
    assert!(step.moved && !step.teleported);
    assert!((10.0 - step.pos.x - def.follow_speed * 0.1).abs() < 0.05);
    assert_eq!(step.pos.z, 20.0);

    // Reaches the stay distance and stops within a few blocks.
    let mut pet = Vec3::new(10.0, 0.0, 20.0);
    for _ in 0..200 {
        let s: FollowStep = overworld_round6_pets::follow_step(def, owner, pet, false, 0.1, ground, walk);
        pet = s.pos;
    }
    let dist = pet.xy().magnitude();
    assert!(dist <= def.stay_distance + 0.05);
    assert!(dist >= MIN_OWNER_DISTANCE);

    // Too close to the player: steps away to minimum distance.
    let away = overworld_round6_pets::follow_step(
        def,
        owner,
        Vec3::new(0.2, 0.0, 20.0),
        false,
        0.1,
        ground,
        walk,
    );
    assert!(away.pos.xy().magnitude() >= MIN_OWNER_DISTANCE - 1e-3);

    // Below ground gets clamped up.
    let clamped = overworld_round6_pets::follow_step(
        def,
        owner,
        Vec3::new(10.0, 0.0, 5.0),
        false,
        0.1,
        ground,
        walk,
    );
    assert!(clamped.pos.z >= 20.0);

    // No stepping off a cliff or into water. The ground stays at z=20 under
    // the pet and drops to z=10 right ahead, inside the next follow step.
    let blocked_cliff = overworld_round6_pets::follow_step(
        def,
        owner,
        Vec3::new(10.0, 0.0, 20.0),
        false,
        0.1,
        |x, _| if x >= 9.9 { Some(20.0) } else { Some(10.0) },
        walk,
    );
    assert!(!blocked_cliff.moved);
    let blocked_water = overworld_round6_pets::follow_step(
        def,
        owner,
        Vec3::new(10.0, 0.0, 20.0),
        false,
        0.1,
        ground,
        |_, _| false,
    );
    assert!(!blocked_water.moved);

    // Staying pets do not move even if the owner leaves.
    let stay = overworld_round6_pets::follow_step(
        def,
        owner,
        Vec3::new(100.0, 0.0, 20.0),
        true,
        0.1,
        ground,
        walk,
    );
    assert!(!stay.moved && !stay.teleported);
    assert_eq!(stay.pos, Vec3::new(100.0, 0.0, 20.0));

    // Lost pets teleport near the owner.
    let lost = overworld_round6_pets::follow_step(
        def,
        owner,
        Vec3::new(500.0, 0.0, 20.0),
        false,
        0.1,
        ground,
        walk,
    );
    assert!(lost.teleported && lost.moved);
    assert!(lost.pos.xy().magnitude() > 2.0 && lost.pos.xy().magnitude() < 6.0);
}

#[test]
fn tamed_pet_save_data_roundtrips() {
    let body = overworld_round6_pets::pet_body("cliff_kid").unwrap();
    let save = TamedPetSave {
        pet_id: "cliff_kid".to_string(),
        owner_uid: 9,
        name: "Cliff Kid".to_string(),
        body,
        pos: [1.0, 2.0, 3.0],
    };
    let json = serde_json::to_string(&save).unwrap();
    let back: TamedPetSave = serde_json::from_str(&json).unwrap();
    assert_eq!(back, save);
    let stats = back.to_stats();
    assert_eq!(stats.overworld_art.as_deref(), Some("cliff_kid"));
    assert!(overworld_round5::pet("cliff_kid").is_some());
    // Follow sound throttle helper.
    assert!(overworld_round6_pets::should_emit_follow_sound(None, 0.0, true, false));
    assert!(!overworld_round6_pets::should_emit_follow_sound(
        Some(0.0),
        1.0,
        true,
        false
    ));
}
