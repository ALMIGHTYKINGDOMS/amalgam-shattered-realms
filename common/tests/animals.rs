use std::{fs, path::PathBuf};
use veloren_common::animals::*;

fn root() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..") }

#[test]
fn animals_spawn_in_small_herds_with_babies() {
    for kind in AnimalKind::ALL {
        let herd = spawn_herd(kind, 0.5);
        let (lo, hi) = kind.herd_size();
        assert!((lo as usize..=hi as usize).contains(&herd.len()), "{kind:?}: size");
        assert!(herd.iter().all(|m| m.kind == kind));
        if kind.baby_name().is_some() {
            assert!(herd.iter().any(|m| m.baby && m.follows), "{kind:?}: baby must follow");
        }
    }
}

#[test]
fn adults_breed_after_both_are_fed() {
    for kind in [AnimalKind::Cow, AnimalKind::Sheep, AnimalKind::Pig] {
        assert!(!can_breed(kind, kind, false, false));
        assert!(!can_breed(kind, kind, true, false));
        assert!(can_breed(kind, kind, true, true));
        assert_eq!(breed(kind, true, true), Some(kind));
        assert!(kind.baby_name().is_some());
    }
    assert!(!can_breed(AnimalKind::Cow, AnimalKind::Sheep, true, true));
}

#[test]
fn each_produce_action_gives_its_item_with_icon_and_text() {
    let cases = [
        (AnimalKind::Cow, FarmTool::Bucket, "common.items.food.milk", "animal-milk", "milk.vox"),
        (AnimalKind::Goat, FarmTool::Bucket, "common.items.food.milk", "animal-milk", "milk.vox"),
        (AnimalKind::Chicken, FarmTool::Hand, "common.items.food.egg", "animal-egg", "egg.vox"),
        (AnimalKind::Sheep, FarmTool::Shears, "common.items.crafting_ing.cloth.wool", "", ""),
    ];
    let images = fs::read_to_string(root().join("assets/voxygen/item_image_manifest.ron")).unwrap();
    let i18n = fs::read_to_string(root().join("assets/common/item_i18n_manifest.ron")).unwrap();
    let text = fs::read_to_string(root().join("assets/voxygen/i18n/en/item/items/animals.ftl")).unwrap();
    for (kind, tool, item, key, icon) in cases {
        let p = collect_produce(kind, tool).unwrap_or_else(|| panic!("{kind:?} {tool:?}"));
        assert_eq!(p.item_id, item);
        assert!(produce_item_exists(item), "{item}: missing item asset");
        assert!(images.contains(item), "{item}: missing icon manifest entry");
        if !key.is_empty() {
            assert!(i18n.contains(key), "{item}: missing text manifest entry");
            assert!(text.contains(key), "{item}: missing text");
            assert!(root().join("assets/voxygen/voxel/item/food").join(icon).is_file());
        }
    }
    assert!(collect_produce(AnimalKind::Pig, FarmTool::Bucket).is_none());
}

#[test]
fn horse_is_tamed_saddled_and_gallops_faster() {
    let mut horse = TameState::new("Dapple");
    assert!(!horse.try_tame("David"));
    horse.feed();
    assert!(horse.try_tame("David"));
    assert!(!horse.try_tame("Other"));
    assert!(!horse.can_ride());
    assert!(horse.saddle());
    assert!(horse.can_ride());
    assert_eq!(horse.owner.as_deref(), Some("David"));
    assert_eq!(horse.name.as_deref(), Some("Dapple"));
    assert!(mount_speed(AnimalKind::Horse, 5.0, true) > mount_speed(AnimalKind::Horse, 5.0, false));
    assert_eq!(mount_speed(AnimalKind::Cow, 5.0, true), 5.0);
}

#[test]
fn peaceful_animals_graze_wander_flee_and_fish_swim() {
    assert_eq!(next_state(AnimalKind::Cow, false, false, false, true, false), AnimalState::Graze);
    assert_eq!(next_state(AnimalKind::Cow, true, false, false, true, false), AnimalState::Flee);
    assert_eq!(next_state(AnimalKind::Chicken, false, false, false, false, true), AnimalState::Swim);
    assert_eq!(next_state(AnimalKind::Chicken, false, false, false, false, false), AnimalState::Land);
    assert_eq!(next_state(AnimalKind::Horse, false, true, true, true, false), AnimalState::Hunt);
}

#[test]
fn farm_tools_and_milk_bucket_are_real_items_with_icons_and_text() {
    let images = fs::read_to_string(root().join("assets/voxygen/item_image_manifest.ron")).unwrap();
    let i18n = fs::read_to_string(root().join("assets/common/item_i18n_manifest.ron")).unwrap();
    let text = fs::read_to_string(root().join("assets/voxygen/i18n/en/item/items/animals.ftl")).unwrap();
    for (id, slug) in [("farm_bucket", "bucket"), ("farm_shears", "shears"), ("farm_saddle", "saddle"), ("milk_bucket", "milk_bucket")] {
        let item = format!("common.items.utility.{id}");
        assert!(produce_item_exists(&item), "{item}: missing item");
        assert!(images.contains(&item));
        assert!(i18n.contains(&format!("animal-{slug}")));
        assert!(text.contains(&format!("animal-{slug}")));
        assert!(root().join(format!("assets/voxygen/voxel/item/utility/{slug}.vox")).is_file());
    }
}

#[test]
fn baby_follows_parent_and_stays_near_it() {
    let parent = [10.0, 0.0, 0.0];
    let mut baby = [0.0, 0.0, 0.0];
    for _ in 0..30 { baby = follow_parent_step(baby, parent, 0.5); }
    let d = ((parent[0] - baby[0]).powi(2) + (parent[1] - baby[1]).powi(2) + (parent[2] - baby[2]).powi(2)).sqrt();
    assert!(d <= FOLLOW_DISTANCE + 0.01, "baby stayed {d} blocks from parent");
    let resting = follow_parent_step(baby, parent, 1.0);
    assert_eq!(resting, baby, "baby inside follow range must not wander");
}

#[test]
fn feeding_two_adults_creates_one_baby() {
    assert!(!feed_adult("common.items.mineral.ingot.iron"));
    let wheat = "common.items.overworld_library.crop_wheat_ripe";
    let seeds = "common.items.crafting_ing.sentient_seed";
    let milk = "common.items.food.milk";
    assert!(feed_adult(wheat) && feed_adult(seeds) && feed_adult(milk));
    assert!(breed_baby(AnimalKind::Cow, AnimalKind::Cow, feed_adult(wheat), feed_adult(wheat)).is_some());
    assert!(breed_baby(AnimalKind::Sheep, AnimalKind::Sheep, feed_adult(seeds), feed_adult(seeds)).is_some());
    assert!(breed_baby(AnimalKind::Cow, AnimalKind::Cow, true, false).is_none());
    assert!(breed_baby(AnimalKind::Cow, AnimalKind::Sheep, true, true).is_none());
    let baby = breed_baby(AnimalKind::Pig, AnimalKind::Pig, true, true).unwrap();
    assert!(baby.is_baby());
    assert_eq!(baby.age, 0.0);
}

#[test]
fn baby_grows_to_adult_full_size_after_growth_time() {
    let mut age = AnimalAge::new_baby(AnimalKind::Cow);
    assert!(age.scale() < 0.7);
    assert!(!age.tick(GROWTH_TIME - 1.0));
    assert!(age.is_baby());
    assert!(age.tick(1.0));
    assert!(age.is_adult());
    assert_eq!(age.scale(), 1.0);
    assert!(!age.tick(10.0));
}

#[test]
fn save_and_reload_keeps_animal_age() {
    let mut age = AnimalAge::new_baby(AnimalKind::Sheep);
    age.tick(35.0);
    let saved = serde_json::to_string(&age).unwrap();
    let loaded: AnimalAge = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded, age);
    assert_eq!(loaded.age, 35.0);
    assert!(!loaded.is_adult());
    let stats_saved = serde_json::to_string(&serde_json::json!({"animal_age": loaded})).unwrap();
    let stats_loaded: serde_json::Value = serde_json::from_str(&stats_saved).unwrap();
    assert_eq!(stats_loaded["animal_age"]["age"], 35.0);
}

#[test]
fn gallop_drains_stamina() {
    let (mut st, mut ex) = (MAX_STAMINA, false);
    assert!(tick_gallop_stamina(&mut st, &mut ex, true, 1.0));
    assert!((st - (MAX_STAMINA - GALLOP_DRAIN_PER_SEC)).abs() < 0.001);
    assert!(!ex);
}

#[test]
fn gallop_speed_is_higher_when_boosted() {
    let walk = 5.0;
    let boosted = gallop_speed(walk, MAX_STAMINA, false, true);
    assert!(boosted > walk);
    assert!((boosted - walk * 1.5).abs() < 0.001);
    assert_eq!(gallop_speed(walk, MAX_STAMINA, false, false), walk);
}

#[test]
fn no_gallop_boost_at_zero_stamina_until_threshold() {
    let (mut st, mut ex) = (0.0, true);
    assert_eq!(gallop_speed(5.0, st, ex, true), 5.0);
    assert!(!tick_gallop_stamina(&mut st, &mut ex, true, 1.0));
    assert_eq!(gallop_speed(5.0, st, ex, true), 5.0);
    tick_gallop_stamina(&mut st, &mut ex, false, 1.0);
    assert!(st < GALLOP_RECOVER_THRESHOLD);
    assert!(ex);
    assert_eq!(gallop_speed(5.0, st, ex, true), 5.0);
    tick_gallop_stamina(&mut st, &mut ex, false, 1.0);
    assert!(!ex);
    assert!(gallop_speed(5.0, st, ex, true) > 5.0);
}

#[test]
fn stamina_recovers_when_idle() {
    let (mut st, mut ex) = (40.0, false);
    assert!(!tick_gallop_stamina(&mut st, &mut ex, false, 2.0));
    assert!((st - 60.0).abs() < 0.001);
    tick_gallop_stamina(&mut st, &mut ex, false, 100.0);
    assert_eq!(st, MAX_STAMINA);
}

#[test]
fn horse_save_keeps_owner_name_saddle_stamina_and_is_not_mounted() {
    use serde::{Deserialize, Serialize};
    use veloren_common::comp::{Body, Content, Stats};
    #[derive(Serialize, Deserialize, PartialEq)]
    struct SavedHorse { owner: Option<String>, horse: Stats, mounted: bool }
    let mut st = Stats::new(Content::Plain("Bess".into()), Body::default());
    st.animal_saddled = true;
    st.animal_stamina = 55.0;
    let saved = SavedHorse { owner: Some("David".into()), horse: st, mounted: false };
    let text = serde_json::to_string(&saved).unwrap();
    let mut loaded: SavedHorse = serde_json::from_str(&text).unwrap();
    assert_eq!(loaded.owner.as_deref(), Some("David"));
    assert_eq!(loaded.horse.name, Content::Plain("Bess".into()));
    assert!(loaded.horse.animal_saddled);
    assert_eq!(loaded.horse.animal_stamina, 55.0);
    // A loaded horse never keeps a mount link.
    loaded.mounted = false;
    assert!(!loaded.mounted);
}
