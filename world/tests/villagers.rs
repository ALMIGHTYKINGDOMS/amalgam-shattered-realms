//! Spawns a village and a town from the real overworld plan and checks the
//! people who live there.

use common::villagers::{
    Activity, PlaceKind, VillagerJob, nearest_hostile, plan_residents, resident_count,
};
use vek::Vec3;
use veloren_world::{
    IndexOwned, World,
    layer::overworld_places::PlaceKind as WorldPlaceKind,
    sim::{DEFAULT_WORLD_MAP, DEFAULT_WORLD_SEED, FileOpts, WorldOpts},
};

fn generate_world(seed: u32) -> (World, IndexOwned) {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    World::generate(
        seed,
        WorldOpts {
            seed_elements: true,
            world_file: FileOpts::LoadAsset(DEFAULT_WORLD_MAP.into()),
            calendar: None,
        },
        &pool,
        &|_| {},
    )
}

#[test]
fn village_and_town_people_are_spawned_with_jobs_homes_goods_and_guards() {
    let (world, _index) = generate_world(DEFAULT_WORLD_SEED);
    let plan = world.overworld_places();
    let infos = plan
        .places
        .iter()
        .enumerate()
        .map(|(i, place)| place.villager_info(plan.seed, i))
        .collect::<Vec<_>>();

    let village = infos
        .iter()
        .find(|info| info.kind == PlaceKind::Village)
        .expect("world must have a village");
    let town = infos
        .iter()
        .find(|info| info.kind == PlaceKind::Town)
        .expect("world must have a town");
    assert_eq!(
        plan.places
            .iter()
            .filter(|p| p.kind == WorldPlaceKind::Village)
            .count(),
        6
    );
    assert_eq!(
        plan.places
            .iter()
            .filter(|p| p.kind == WorldPlaceKind::Town)
            .count(),
        4
    );

    for info in [village, town] {
        let people = plan_residents(info);
        let count = people.len();
        assert_eq!(count, resident_count(info));
        match info.kind {
            PlaceKind::Village => assert!((6..=14).contains(&count), "village count {count}"),
            PlaceKind::Town => assert!((20..=40).contains(&count), "town count {count}"),
            _ => {},
        }
        let mut names = std::collections::HashSet::new();
        for person in &people {
            assert!(!person.name.is_empty(), "a person has no name");
            assert!(names.insert(person.name.clone()), "duplicate name");
            assert!(!person.job.label().is_empty(), "a person has no job");
            assert!(
                person.home.x.is_finite()
                    && person.home.y.is_finite()
                    && person.home.z.is_finite()
                    && person.home != Vec3::zero(),
                "{} has no home",
                person.name
            );
            assert!(
                person.work.x.is_finite()
                    && person.work.y.is_finite()
                    && person.work.z.is_finite()
                    && person.work != Vec3::zero(),
                "{} has no work place",
                person.name
            );
            assert_eq!(person.activity(12.0), Activity::Work, "{} at noon", person.name);
            assert_eq!(person.activity(23.0), Activity::Home, "{} at night", person.name);
            assert_eq!(person.target_pos(12.0), person.work);
            assert_eq!(person.target_pos(23.0), person.home);
            assert!(!person.voice.is_empty(), "{} has no voice line", person.name);
            assert_eq!(person.place_id, info.id);
        }
        let smith = people
            .iter()
            .find(|person| person.job == VillagerJob::Blacksmith)
            .expect("a settlement must have a blacksmith");
        let goods = smith.goods();
        assert!(
            goods
                .iter()
                .any(|offer| offer.item == "common.items.weapons.sword.iron_sword"),
            "smith does not sell an iron sword"
        );
        assert!(
            goods
                .iter()
                .any(|offer| offer.item == "common.items.mineral.ingot.iron"),
            "smith does not sell iron ingots"
        );
        assert!(
            goods
                .iter()
                .any(|offer| offer.item == "common.items.mineral.ore.iron"),
            "smith does not sell iron ore"
        );
        let merchant = people
            .iter()
            .find(|person| person.job == VillagerJob::Merchant)
            .expect("a settlement must have a merchant");
        assert!(merchant.trades());
        let guard = people
            .iter()
            .find(|person| person.job == VillagerJob::Guard)
            .expect("a settlement must have a guard");
        assert_eq!(guard.job, VillagerJob::Guard);
    }

    // Guard target choice: nearest hostile in range, none when out of range.
    let guard_pos = Vec3::new(100.0, 100.0, 60.0);
    let hostiles = [
        (1u64, Vec3::new(130.0, 100.0, 60.0)),
        (2u64, Vec3::new(110.0, 100.0, 60.0)),
        (3u64, Vec3::new(400.0, 100.0, 60.0)),
    ];
    assert_eq!(nearest_hostile(guard_pos, hostiles, 24.0), Some(2));
    assert_eq!(nearest_hostile(guard_pos, hostiles, 4.0), None);
}
