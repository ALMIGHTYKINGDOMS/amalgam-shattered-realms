use std::cell::Cell;

use vek::Vec3;

use veloren_common::{
    boss_fight::{
        BOSS_ENRAGE_DAMAGE_MULTIPLIER, BOSS_ENRAGE_SPEED_MULTIPLIER, BossFight, BossFightEvent,
        BossMarkerShape, BossMoveKind, OVERWORLD_BOSS_PROFILE_IDS, boss_fight_def,
        boss_phase_for_fraction, overworld_boss_death_plan,
    },
    bosses::{BOSSES, boss},
    comp::Item,
};

fn telegraph(events: &[BossFightEvent]) -> &BossFightEvent {
    events
        .iter()
        .find(|event| matches!(event, BossFightEvent::Telegraph { .. }))
        .expect("expected one telegraph")
}

fn landed(events: &[BossFightEvent]) -> &BossFightEvent {
    events
        .iter()
        .find(|event| matches!(event, BossFightEvent::AttackLanded { .. }))
        .expect("expected one landed attack")
}

#[test]
fn ashen_warden_fight_walks_from_first_sight_to_death() {
    let def = boss("ashen_warden").expect("ashen warden row");
    let profile = boss_fight_def(def);
    let mut fight = BossFight::new(def);
    assert_eq!(fight.phase(), 1);
    assert_eq!(fight.phase_count(), 3);
    let boss_pos = Vec3::zero();

    let los_clear = Cell::new(true);
    let mut los = |_from, _to| los_clear.get();

    // First sight at close range: a telegraphed heavy melee slam.
    let players = [Vec3::new(3.0, 0.0, 0.0)];
    let events = fight.tick(0.0, boss_pos, &players, &mut los);
    let BossFightEvent::Telegraph {
        kind,
        sound,
        marker_visual,
        windup_secs,
        damage_multiplier,
        ..
    } = telegraph(&events).clone()
    else {
        unreachable!()
    };
    assert_eq!(kind, BossMoveKind::MeleeSlam);
    assert!(windup_secs > 0.0);
    assert!(!sound.is_empty());
    assert!(!marker_visual.is_empty());
    assert!(damage_multiplier > 0.0);
    assert!(fight.pending());

    let events = fight.tick(0.85, boss_pos, &players, &mut los);
    assert!(matches!(
        landed(&events),
        BossFightEvent::AttackLanded {
            hit_players,
            dodged: false,
            ..
        } if hit_players == &vec![0]
    ));

    // At range the next move is a telegraphed lane charge.
    let players = [Vec3::new(12.0, 0.0, 0.0)];
    let events = fight.tick(0.9, boss_pos, &players, &mut los);
    assert!(matches!(
        telegraph(&events),
        BossFightEvent::Telegraph {
            kind: BossMoveKind::Charge,
            marker_shape: BossMarkerShape::Lane,
            ..
        }
    ));
    let events = fight.tick(1.95, boss_pos, &players, &mut los);
    assert!(matches!(
        landed(&events),
        BossFightEvent::AttackLanded {
            kind: BossMoveKind::Charge,
            hit_players,
            ..
        } if hit_players == &vec![0]
    ));

    // A volley comes next, with several marked shot points.
    let events = fight.tick(2.0, boss_pos, &players, &mut los);
    let BossFightEvent::Telegraph {
        kind,
        volley_points,
        marker_shape,
        ..
    } = telegraph(&events).clone()
    else {
        unreachable!()
    };
    assert_eq!(kind, BossMoveKind::RangedVolley);
    assert_eq!(marker_shape, BossMarkerShape::Volley);
    assert!(!volley_points.is_empty());
    let events = fight.tick(2.95, boss_pos, &players, &mut los);
    assert!(matches!(
        landed(&events),
        BossFightEvent::AttackLanded {
            kind: BossMoveKind::RangedVolley,
            hit_players,
            ..
        } if hit_players == &vec![0]
    ));

    // Health crosses 66%: phase 2 with its roar.
    let events = fight.observe_health(0.6, 3.0, boss_pos);
    assert!(events.iter().any(|event| matches!(
        event,
        BossFightEvent::PhaseChanged {
            phase: 2,
            roar_sound,
            ..
        } if !roar_sound.is_empty()
    )));
    assert_eq!(fight.phase(), 2);
    assert_eq!(boss_phase_for_fraction(def, 0.6), 2);

    // Phase 2 adds the ground pound with a shockwave ring.
    let players = [Vec3::new(6.0, 0.0, 0.0)];
    let events = fight.tick(3.1, boss_pos, &players, &mut los);
    let BossFightEvent::Telegraph {
        kind,
        marker_shape,
        shockwave,
        ..
    } = telegraph(&events).clone()
    else {
        unreachable!()
    };
    assert_eq!(kind, BossMoveKind::GroundPound);
    assert_eq!(marker_shape, BossMarkerShape::Ring);
    assert!(shockwave);
    let events = fight.tick(4.1, boss_pos, &players, &mut los);
    assert!(matches!(
        landed(&events),
        BossFightEvent::AttackLanded {
            kind: BossMoveKind::GroundPound,
            shockwave: true,
            hit_players,
            ..
        } if hit_players == &vec![0]
    ));

    // A charge can be blocked by a wall, and no attack starts through a wall.
    let players = [Vec3::new(12.0, 0.0, 0.0)];
    let events = fight.tick(6.8, boss_pos, &players, &mut los);
    assert!(matches!(
        telegraph(&events),
        BossFightEvent::Telegraph {
            kind: BossMoveKind::Charge,
            ..
        }
    ));
    los_clear.set(false);
    let events = fight.tick(7.65, boss_pos, &players, &mut los);
    assert!(matches!(
        landed(&events),
        BossFightEvent::AttackLanded {
            kind: BossMoveKind::Charge,
            hit_players,
            blocked_players,
            ..
        } if hit_players.is_empty() && blocked_players == &vec![0]
    ));
    let events = fight.tick(7.7, boss_pos, &players, &mut los);
    assert!(
        events.is_empty(),
        "boss must not start a wind-up through a wall: {events:?}"
    );
    los_clear.set(true);

    // Health crosses 33%: phase 3 with its own roar.
    let events = fight.observe_health(0.25, 7.8, boss_pos);
    assert!(events.iter().any(|event| matches!(
        event,
        BossFightEvent::PhaseChanged {
            phase: 3,
            roar_sound,
            ..
        } if !roar_sound.is_empty()
    )));
    assert_eq!(fight.phase(), 3);
    assert_eq!(boss_phase_for_fraction(def, 0.25), 3);

    // Phase 3 opens with a ranged volley, then the Ashen Verdict signature.
    let events = fight.tick(8.5, boss_pos, &players, &mut los);
    assert!(matches!(
        telegraph(&events),
        BossFightEvent::Telegraph {
            kind: BossMoveKind::RangedVolley,
            ..
        }
    ));
    let events = fight.tick(9.3, boss_pos, &players, &mut los);
    assert!(matches!(
        landed(&events),
        BossFightEvent::AttackLanded {
            kind: BossMoveKind::RangedVolley,
            ..
        }
    ));
    let events = fight.tick(9.4, boss_pos, &players, &mut los);
    let BossFightEvent::Telegraph {
        kind,
        name,
        sound,
        marker_shape,
        radius,
        windup_secs: signature_windup,
        damage_multiplier: signature_damage,
        shockwave: signature_shockwave,
        ..
    } = telegraph(&events).clone()
    else {
        unreachable!()
    };
    assert_eq!(kind, BossMoveKind::Signature);
    assert_eq!(name, "Ashen Verdict");
    assert_eq!(sound, "ashen_warden_verdict");
    assert_eq!(marker_shape, BossMarkerShape::Ring);
    assert_eq!(radius, 9.0);
    assert!(signature_shockwave);
    assert!((signature_windup - profile.signature.windup_secs / 1.16).abs() < 1e-4);
    assert!(signature_damage > 2.0);
    // Step out of the marked ring: the signature misses.
    let events = fight.tick(10.5, boss_pos, &players, &mut los);
    assert!(matches!(
        landed(&events),
        BossFightEvent::AttackLanded {
            kind: BossMoveKind::Signature,
            hit_players,
            dodged: true,
            ..
        } if hit_players.is_empty()
    ));

    // Near death: enrage, faster wind-up and harder hits.
    let events = fight.observe_health(0.15, 10.6, boss_pos);
    assert!(events.iter().any(|event| matches!(
        event,
        BossFightEvent::Enraged {
            speed_multiplier,
            damage_multiplier,
            roar_sound,
        } if *speed_multiplier == BOSS_ENRAGE_SPEED_MULTIPLIER
            && *damage_multiplier == BOSS_ENRAGE_DAMAGE_MULTIPLIER
            && !roar_sound.is_empty()
    )));
    assert!(fight.enraged());
    let enraged_speed = 1.16 * BOSS_ENRAGE_SPEED_MULTIPLIER;
    assert!((fight.current_speed_multiplier() - enraged_speed).abs() < 1e-5);

    let players = [Vec3::new(6.0, 0.0, 0.0)];
    let events = fight.tick(25.0, boss_pos, &players, &mut los);
    let BossFightEvent::Telegraph {
        kind,
        windup_secs: enraged_windup,
        damage_multiplier: enraged_damage,
        ..
    } = telegraph(&events).clone()
    else {
        unreachable!()
    };
    assert_eq!(kind, BossMoveKind::GroundPound);
    assert!(enraged_windup < 1.05);
    assert!(enraged_windup > 0.5);
    assert!(enraged_damage > 2.0);
    assert!(enraged_damage > signature_damage / 1.8);
    let events = fight.tick(25.8, boss_pos, &players, &mut los);
    assert!(matches!(
        landed(&events),
        BossFightEvent::AttackLanded {
            hit_players,
            ..
        } if hit_players == &vec![0]
    ));

    // Death: the body falls, the loot table drops, and the shard drops at the
    // boss according to the overworld death plan.
    let events = fight.observe_health(0.0, 26.0, boss_pos);
    let shard = def.shard_item.expect("ashen warden shard");
    assert!(matches!(
        events.as_slice(),
        [BossFightEvent::Death {
            body_falls: true,
            loot_table,
            drop_pos,
            shard_item: Some(item),
        }] if loot_table == def.loot_table
            && *drop_pos == boss_pos
            && item == shard
    ));
    assert!(fight.dead());
    assert!(fight.tick(27.0, boss_pos, &players, &mut los).is_empty());
    let plan = overworld_boss_death_plan(def, boss_pos);
    assert!(plan.body_falls);
    assert_eq!(plan.loot_table, def.loot_table);
    assert_eq!(plan.loot_drop_pos, boss_pos);
    assert_eq!(plan.special_item, Some(shard));
    assert_eq!(plan.special_drop_pos, Some(boss_pos));
    assert!(!plan.big_chest_opens);
    // The shard is a real item asset.
    let item = Item::new_from_asset_expect(shard);
    assert_eq!(item.item_definition_id().itemdef_id(), Some(shard));
}

#[test]
fn all_overworld_bosses_and_boss_rows_have_fight_data() {
    for id in OVERWORLD_BOSS_PROFILE_IDS {
        let def = boss(id).unwrap_or_else(|| panic!("missing overworld boss {id}"));
        let profile = boss_fight_def(def);
        assert!((2..=3).contains(&profile.phases.len()), "{id} phases");
        assert!(!profile.signature.name.is_empty(), "{id} signature name");
        assert!(!profile.signature.sound.is_empty(), "{id} signature sound");
        assert!(!profile.signature.marker_visual.is_empty(), "{id} marker");
        assert!(profile.signature.windup_secs > 0.0, "{id} windup");
        let last = profile.phases.last().unwrap();
        assert!(
            last.moves.contains(&BossMoveKind::Signature),
            "{id} last phase must use its signature"
        );
        assert_eq!(boss_phase_for_fraction(def, 1.0), 1);
    }
    // Across Ashen Warden's phases, all five move kinds appear.
    let ashen = boss_fight_def(boss("ashen_warden").unwrap());
    for kind in [
        BossMoveKind::MeleeSlam,
        BossMoveKind::Charge,
        BossMoveKind::GroundPound,
        BossMoveKind::RangedVolley,
        BossMoveKind::Signature,
    ] {
        assert!(
            ashen.phases.iter().any(|phase| phase.moves.contains(&kind)),
            "ashen warden missing {kind:?}"
        );
    }
    for def in BOSSES {
        let profile = boss_fight_def(def);
        assert!(
            (2..=3).contains(&profile.phases.len()),
            "{} needs 2 or 3 phases",
            def.id
        );
        assert!(!profile.signature.name.is_empty());
        assert!(!profile.phases[0].roar_sound.is_empty());
        for phase in profile.phases {
            assert!(!phase.moves.is_empty());
            assert!(phase.health_fraction <= 1.0);
        }
    }
}
