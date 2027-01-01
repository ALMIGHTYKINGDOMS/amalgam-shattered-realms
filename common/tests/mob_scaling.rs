use veloren_common::{
    bosses::BOSSES,
    gear_tier::GearTier,
    mob_scaling::{
        boss_level, data, growth_for_kind, mob_level, mob_level_cap, mob_nameplate_name,
        mob_tier_for_level, roll_drop_tier, scaled_stats, stat_multipliers, tier_cap_for_level,
    },
};

#[test]
fn level_rises_with_distance_region_and_cave_depth() {
    assert_eq!(data().regions.len(), 11);
    let near = mob_level("overworld", 0.0, 0.0, 1, false);
    let far = mob_level("overworld", 800.0, 0.0, 1, false);
    assert_eq!(near, 1);
    assert_eq!(far, 61);
    assert!(far > near + 40, "the far north must be much stronger");

    let hearthwake = mob_level("hearthwake_reach", 100.0, 0.0, 1, false);
    let unmade = mob_level("the_unmade", 0.0, 0.0, 1, true);
    assert_eq!(hearthwake, 12);
    assert_eq!(unmade, 106);
    assert!(unmade > hearthwake, "each region uses its own base curve");

    let shallow = mob_level("hearthwake_reach", 100.0, 0.0, 1, false);
    let deep = mob_level("hearthwake_reach", 100.0, 40.0, 1, false);
    assert_eq!(deep, shallow + 20, "cave depth adds to the mob level");
}

#[test]
fn player_level_gives_a_small_push() {
    let low = mob_level("overworld", 200.0, 0.0, 1, false);
    let high = mob_level("overworld", 200.0, 0.0, 100, false);
    assert_eq!(high, low + 10);
    assert!(high - low <= 12, "the player push must stay small");

    let top = mob_level("overworld", 200.0, 0.0, 120, true);
    assert_eq!(top, low + 12);
}

#[test]
fn levels_cap_at_100_then_120() {
    let capped = mob_level("the_unmade", 100_000.0, 10_000.0, 100, false);
    assert_eq!(capped, 100);
    assert_eq!(mob_level_cap(false), 100);

    let top = mob_level("the_unmade", 100_000.0, 10_000.0, 120, true);
    assert_eq!(top, 120);
    assert_eq!(mob_level_cap(true), 120);
}

#[test]
fn bosses_keep_a_minimum_and_a_cap() {
    let ashen = BOSSES
        .iter()
        .find(|boss| boss.id == "ashen_warden")
        .expect("ashen warden row");
    assert_eq!(boss_level(ashen, "overworld", 0.0, 0.0, 1, false), 12);
    assert_eq!(
        boss_level(ashen, "overworld", 100_000.0, 1000.0, 120, true),
        30,
        "boss level stays capped 18 levels above its minimum"
    );
    assert_eq!(
        boss_level(ashen, "overworld", 100_000.0, 1000.0, 100, false),
        30
    );

    for boss in BOSSES {
        let minimum = boss.level.max(1).min(mob_level_cap(false));
        let low = boss_level(boss, "overworld", 0.0, 0.0, 1, false);
        let high = boss_level(boss, "overworld", 100_000.0, 1000.0, 120, true);
        assert!(
            low >= minimum,
            "{} must not start below its minimum",
            boss.id
        );
        assert!(low <= high, "{} must not drop below its minimum", boss.id);
        assert!(
            high <= minimum + 18 || high == mob_level_cap(true),
            "{} must stay capped",
            boss.id
        );
        assert!(high <= 120);
    }
}

#[test]
fn same_level_mobs_grow_by_kind_from_data() {
    let bear = growth_for_kind("bear");
    let rabbit = growth_for_kind("common.entity.wild.peaceful.rabbit");
    assert_eq!(bear.kind, "bear");
    assert_eq!(rabbit.kind, "rabbit");
    assert!(bear.health_growth > rabbit.health_growth);
    assert!(bear.damage_growth > rabbit.damage_growth);
    assert!(bear.armour_growth > rabbit.armour_growth);

    let bear_base = scaled_stats(100.0, 10.0, 5.0, "bear", 1);
    assert_eq!(bear_base.health, 100.0);
    assert_eq!(bear_base.damage, 10.0);
    assert_eq!(bear_base.armour, 5.0);
    let bear_high = scaled_stats(100.0, 10.0, 5.0, "bear", 50);
    let rabbit_high = scaled_stats(100.0, 10.0, 5.0, "rabbit", 50);
    assert!(bear_high.health > 100.0 && bear_high.health > rabbit_high.health);
    assert!(bear_high.damage > 10.0 && bear_high.damage > rabbit_high.damage);
    assert!(bear_high.armour > 5.0 && bear_high.armour > rabbit_high.armour);

    let mult = stat_multipliers("unknown kind", 20);
    assert!(mult.health > 1.0 && mult.damage > 1.0 && mult.armour > 1.0);
}

#[test]
fn high_level_deep_mob_can_roll_a_better_tier() {
    assert_eq!(tier_cap_for_level(5), GearTier::Common);
    assert_eq!(tier_cap_for_level(50), GearTier::Rare);
    assert_eq!(tier_cap_for_level(80), GearTier::Epic);
    assert_eq!(tier_cap_for_level(110), GearTier::Mythic);

    let base = GearTier::Common;
    // A high-level mob in a deep area can roll an Epic drop.
    let deep_epic = roll_drop_tier(base, 80, 500.0, 0.0, 0.01);
    assert_eq!(deep_epic, GearTier::Epic);
    // Deep cave depth adds the small Rare chance.
    let deep_rare = roll_drop_tier(base, 50, 0.0, 30.0, 0.05);
    assert_eq!(deep_rare, GearTier::Rare);
    // A high-level mob outside deep areas can still raise one tier.
    let high_upgrade = roll_drop_tier(base, 80, 0.0, 0.0, 0.01);
    assert_eq!(high_upgrade, GearTier::Uncommon);
    // A poor roll keeps the base drop table tier.
    assert_eq!(roll_drop_tier(base, 80, 500.0, 0.0, 0.99), base);
    // Low-level mobs cannot roll high tiers.
    assert_eq!(roll_drop_tier(base, 5, 500.0, 30.0, 0.01), GearTier::Common);
    // An existing higher base tier is never downgraded.
    assert_eq!(
        roll_drop_tier(GearTier::Epic, 5, 0.0, 0.0, 0.99),
        GearTier::Epic
    );
    assert!(deep_epic >= base && deep_rare >= base);
}

#[test]
fn nameplate_shows_level_and_tier_from_rare_up() {
    assert_eq!(mob_tier_for_level(15), GearTier::Common);
    let common = mob_nameplate_name("Ash Wolf", 15);
    assert!(common.contains("Lv 15"));
    assert!(!common.contains("[Common]"));

    let rare = mob_nameplate_name("Ash Wolf", 46);
    assert!(rare.contains("Lv 46"));
    assert!(rare.contains("[Rare]"));

    let epic = mob_nameplate_name("Cinder Hound", 70);
    assert!(epic.contains("Lv 70"));
    assert!(epic.contains("[Epic]"));
}
