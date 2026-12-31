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
