//! Tests for the data-driven quest system, the built-in content packs and a
//! headless scripted playthrough of overworld chapter 1.

use veloren_common::quest::*;

const TEST_WORLD: &str = r#"(
    givers: [
        (id: "g1", name: "Giver One", settlement: "village", index: 0, offset: (0, 0), realm: "overworld", title: "Village Elder"),
        (id: "g2", name: "Giver Two", settlement: "town", index: 0, offset: (0, 0), realm: "overworld", title: "Town Elder"),
    ],
    places: [
        (id: "p1", name: "the square", anchor: "", settlement: "village", index: 0, offset: (0, 0), radius: 10),
    ],
)"#;

const TEST_Q1: &str = r#"(
    quests: [
        (
            id: "q1",
            name: "Every First Objective",
            chapter: "c1",
            chapter_name: "Chapter One",
            giver: "g1",
            story: "A story from Giver One.",
            dialogue: ["Line one.", "Line two."],
            objectives: [
                (kind: "talk", npc: "g1"),
                (kind: "reach", place: "p1"),
                (kind: "kill", target: "wolf", count: 2),
                (kind: "gather", item: "apple", count: 2),
                (kind: "craft", item: "ingot", count: 1),
                (kind: "deliver", item: "apple", count: 1, npc: "g2"),
            ],
            rewards: (
                items: [(item: "reward_item", count: 2)],
                coins: 10,
                experience: 5,
                recipes: ["recipe_x"],
                gear: [(item: "gear_x", count: 1)],
                kingdom_favour: [(id: "k1", amount: 2)],
                realm_reputation: [(id: "overworld", amount: 3)],
            ),
            next: ["q2"],
            realm: "overworld",
        ),
    ],
)"#;

const TEST_Q2: &str = r#"(
    quests: [
        (
            id: "q2",
            name: "Every Second Objective",
            chapter: "c2",
            chapter_name: "Chapter Two",
            giver: "g2",
            story: "A second story.",
            dialogue: ["Line three."],
            objectives: [
                (kind: "tame", animal: "cat", count: 1),
                (kind: "breed", animal: "cat", count: 1),
                (kind: "build", structure: "forge", count: 1),
                (kind: "dungeon_floor", floor: "1", count: 1),
                (kind: "boss", boss: "boss_one", count: 1),
            ],
            rewards: (
                coins: 20,
                experience: 10,
                realm_reputation: [(id: "overworld", amount: 4)],
            ),
            requires: ["q1"],
            realm: "overworld",
        ),
    ],
)"#;

fn test_db() -> QuestDatabase {
    QuestDatabase::from_ron_parts(TEST_WORLD, TEST_Q1, TEST_Q2, "(quests: [])")
        .expect("test database is valid")
}

fn complete_q1(book: &mut QuestBook, db: &QuestDatabase) {
    book.accept_from(db, "g1", "q1").unwrap();
    for event in [
        QuestEvent::Talk {
            npc: "g1".to_string(),
        },
        QuestEvent::Reach {
            place: "p1".to_string(),
        },
        QuestEvent::Kill {
            target: "wolf".to_string(),
            amount: 2,
        },
        QuestEvent::Gather {
            item: "apple".to_string(),
            amount: 2,
        },
        QuestEvent::Craft {
            item: "ingot".to_string(),
            amount: 1,
        },
        QuestEvent::Deliver {
            item: "apple".to_string(),
            amount: 1,
            npc: "g2".to_string(),
        },
    ] {
        book.record_event(db, &event);
    }
}

fn complete_q2(book: &mut QuestBook, db: &QuestDatabase) {
    book.accept_from(db, "g2", "q2").unwrap();
    for event in [
        QuestEvent::Tame {
            animal: "cat".to_string(),
            amount: 1,
        },
        QuestEvent::Breed {
            animal: "cat".to_string(),
            amount: 1,
        },
        QuestEvent::Build {
            structure: "forge".to_string(),
            amount: 1,
        },
        QuestEvent::DungeonFloor {
            floor: "1".to_string(),
            amount: 1,
        },
        QuestEvent::Boss {
            boss: "boss_one".to_string(),
            amount: 1,
        },
    ] {
        book.record_event(db, &event);
    }
}

#[test]
fn each_objective_type_advances_its_quest() {
    let db = test_db();
    let mut book = QuestBook::new();
    book.accept_from(&db, "g1", "q1").unwrap();

    let cases: Vec<(QuestEvent, usize, u32)> = vec![
        (
            QuestEvent::Talk {
                npc: "g1".to_string(),
            },
            0,
            1,
        ),
        (
            QuestEvent::Reach {
                place: "p1".to_string(),
            },
            1,
            1,
        ),
        (
            QuestEvent::Kill {
                target: "wolf".to_string(),
                amount: 1,
            },
            2,
            1,
        ),
        (
            QuestEvent::Gather {
                item: "apple".to_string(),
                amount: 1,
            },
            3,
            1,
        ),
        (
            QuestEvent::Craft {
                item: "ingot".to_string(),
                amount: 1,
            },
            4,
            1,
        ),
    ];
    for (event, index, expected) in cases {
        let updates = book.record_event(&db, &event);
        assert!(
            updates
                .iter()
                .any(|u| u.quest_id == "q1" && u.objective_index == index && u.progress == expected),
            "event {event:?} did not advance objective {index}"
        );
    }

    // Kill and gather objectives also cap at their required count.
    book.record_event(
        &db,
        &QuestEvent::Kill {
            target: "wolf".to_string(),
            amount: 99,
        },
    );
    let active = &book.active["q1"];
    let q1 = db.quest("q1").unwrap();
    assert_eq!(active.progress[2], 2);
    assert!(active.objective_done(q1, 2));

    // Finish the second gather count, then deliver closes q1.
    book.record_event(
        &db,
        &QuestEvent::Gather {
            item: "apple".to_string(),
            amount: 1,
        },
    );
    let updates = book.record_event(
        &db,
        &QuestEvent::Deliver {
            item: "apple".to_string(),
            amount: 1,
            npc: "g2".to_string(),
        },
    );
    assert!(updates.iter().any(|u| u.quest_id == "q1" && u.completed_quest));
    assert!(book.ready_to_turn_in(&db, "q1"));
    book.turn_in(&db, "q1").unwrap();

    // Second quest covers the remaining five objective types.
    complete_q2(&mut book, &db);
    let updates = book.record_event(
        &db,
        &QuestEvent::Boss {
            boss: "boss_one".to_string(),
            amount: 1,
        },
    );
    // Event after completion is capped and yields no change.
    assert!(updates.is_empty());
    let q2 = db.quest("q2").unwrap();
    let active = &book.active["q2"];
    for index in 0..q2.objectives.len() {
        assert!(active.objective_done(q2, index), "objective {index} not done");
    }
    assert!(book.ready_to_turn_in(&db, "q2"));
}

#[test]
fn quest_cannot_complete_before_objectives_are_met() {
    let db = test_db();
    let mut book = QuestBook::new();
    book.accept_from(&db, "g1", "q1").unwrap();

    // No progress at all.
    assert_eq!(
        book.turn_in(&db, "q1"),
        Err(QuestError::ObjectivesNotMet("q1".to_string()))
    );
    assert!(book.active.contains_key("q1"));
    assert!(!book.completed.contains("q1"));

    // Partial progress is still not enough.
    book.record_event(
        &db,
        &QuestEvent::Talk {
            npc: "g1".to_string(),
        },
    );
    book.record_event(
        &db,
        &QuestEvent::Gather {
            item: "apple".to_string(),
            amount: 2,
        },
    );
    assert_eq!(
        book.turn_in(&db, "q1"),
        Err(QuestError::ObjectivesNotMet("q1".to_string()))
    );
    assert!(!book.completed.contains("q1"));

    // Events are ignored before a quest is accepted.
    let mut fresh = QuestBook::new();
    fresh.record_event(
        &db,
        &QuestEvent::Reach {
            place: "p1".to_string(),
        },
    );
    fresh.accept_from(&db, "g1", "q1").unwrap();
    assert_eq!(fresh.active["q1"].progress[1], 0);
}

#[test]
fn rewards_are_given_only_once() {
    let db = test_db();
    let mut book = QuestBook::new();
    complete_q1(&mut book, &db);
    let grant = book.turn_in(&db, "q1").unwrap();
    assert_eq!(grant.coins, 10);
    assert_eq!(grant.experience, 5);
    assert_eq!(grant.items[0].item, "reward_item");
    assert_eq!(grant.gear[0].item, "gear_x");
    assert_eq!(grant.recipes, vec!["recipe_x".to_string()]);
    assert_eq!(grant.kingdom_favour[0].id, "k1");
    assert_eq!(grant.realm_reputation[0].amount, 3);
    assert_eq!(grant.unlocked, vec!["q2".to_string()]);
    assert_eq!(book.realm_rep("overworld"), 3);
    assert_eq!(book.kingdom_rep("k1"), 2);
    assert!(book.unlocked_recipes.contains("recipe_x"));
    assert!(book.last_reward.is_some());

    // Second turn-in is rejected and changes nothing.
    assert_eq!(
        book.turn_in(&db, "q1"),
        Err(QuestError::AlreadyCompleted("q1".to_string()))
    );
    assert_eq!(book.realm_rep("overworld"), 3);
    assert_eq!(book.kingdom_rep("k1"), 2);
    // A completed quest can not be accepted again.
    assert_eq!(
        book.accept_from(&db, "g1", "q1"),
        Err(QuestError::AlreadyCompleted("q1".to_string()))
    );

    book.acknowledge_reward();
    assert!(book.last_reward.is_none());
}

#[test]
fn progress_survives_save_and_reload() {
    let db = test_db();
    let mut book = QuestBook::new();
    book.accept_from(&db, "g1", "q1").unwrap();
    book.record_event(
        &db,
        &QuestEvent::Talk {
            npc: "g1".to_string(),
        },
    );
    book.record_event(
        &db,
        &QuestEvent::Kill {
            target: "wolf".to_string(),
            amount: 1,
        },
    );
    book.track(&db, Some("q1"));

    let saved = book.save_to_string().unwrap();
    let mut loaded = QuestBook::load_from_str(&saved).unwrap();
    assert_eq!(loaded, book);
    assert_eq!(loaded.active["q1"].progress[2], 1);
    assert_eq!(loaded.tracked.as_deref(), Some("q1"));

    // The reloaded book continues from the saved progress.
    loaded.record_event(
        &db,
        &QuestEvent::Reach {
            place: "p1".to_string(),
        },
    );
    loaded.record_event(
        &db,
        &QuestEvent::Kill {
            target: "wolf".to_string(),
            amount: 1,
        },
    );
    loaded.record_event(
        &db,
        &QuestEvent::Gather {
            item: "apple".to_string(),
            amount: 2,
        },
    );
    loaded.record_event(
        &db,
        &QuestEvent::Craft {
            item: "ingot".to_string(),
            amount: 1,
        },
    );
    loaded.record_event(
        &db,
        &QuestEvent::Deliver {
            item: "apple".to_string(),
            amount: 1,
            npc: "g2".to_string(),
        },
    );
    loaded.turn_in(&db, "q1").unwrap();
    complete_q2(&mut loaded, &db);
    loaded.turn_in(&db, "q2").unwrap();

    // Save and reload again after completion.
    let saved = loaded.save_to_string().unwrap();
    let reloaded = QuestBook::load_from_str(&saved).unwrap();
    assert!(reloaded.completed.contains("q1"));
    assert!(reloaded.completed.contains("q2"));
    assert_eq!(reloaded.realm_rep("overworld"), 7);
    assert!(reloaded.last_reward.is_some());
}

#[test]
fn reputation_gates_quests_and_gives_discount() {
    let db = database();
    let gated = db
        .quest("side_investigate_blank")
        .expect("gated side quest exists");
    assert!(gated.requires_reputation.is_some());

    let mut book = QuestBook::new();
    assert!(!book.is_available(db, "side_investigate_blank"));
    assert_eq!(
        book.accept_from(db, "archivist_sen", "side_investigate_blank"),
        Err(QuestError::RequirementsNotMet(
            "side_investigate_blank".to_string()
        ))
    );
    let before = book.price_discount_percent(OVERWORLD_REALM, Some("hearthbinders"));
    assert_eq!(before, 0);

    book.realm_reputation.insert(OVERWORLD_REALM.to_string(), 8);
    assert!(book.is_available(db, "side_investigate_blank"));
    book.accept_from(db, "archivist_sen", "side_investigate_blank")
        .unwrap();
    let after = book.price_discount_percent(OVERWORLD_REALM, Some("hearthbinders"));
    assert!(after > before, "reputation should improve prices");
}

#[test]
fn chapter_one_playthrough_with_scripted_player_passes_headless() {
    let db = database();
    let mut book = QuestBook::new();
    let player = "scripted_player";

    // The first giver offers chapter one quest one (alongside side quests).
    let available = book.available_from(db, "elder_maren");
    let first = available
        .iter()
        .find(|quest| quest.id == "ow_c1_1")
        .expect("Elder Maren offers the first main quest");
    assert_eq!(first.chapter, "ow_ch01");

    // Accept from Elder Maren and read the giver dialogue/story.
    book.accept_from(db, &first.giver, &first.id).unwrap();
    assert_eq!(book.tracked.as_deref(), Some("ow_c1_1"));
    let view = QuestView::from_book(db, &book);
    assert_eq!(view.active.len(), 1);
    assert!(!view.active[0].dialogue.is_empty());
    assert!(!view.active[0].story.is_empty());
    let tracker = view.tracked.as_ref().unwrap();
    assert!(tracker.objective_text.to_lowercase().contains("gather"));

    // Scripted actions: gather wood and stand at the well.
    let updates = book.record_event(
        db,
        &QuestEvent::Gather {
            item: "common.items.log.wood".to_string(),
            amount: 3,
        },
    );
    assert!(updates.iter().any(|u| u.quest_id == "ow_c1_1"));
    let view = QuestView::from_book(db, &book);
    assert!(!view.active[0].ready_to_turn_in);
    book.record_event(
        db,
        &QuestEvent::Reach {
            place: "village_well".to_string(),
        },
    );
    assert!(book.ready_to_turn_in(db, "ow_c1_1"));

    // Turn in at the giver and dismiss the reward pop-up.
    let grant = book.turn_in(db, "ow_c1_1").unwrap();
    assert_eq!(grant.unlocked, vec!["ow_c1_2".to_string()]);
    assert!(grant.coins > 0);
    assert!(book.last_reward.is_some());
    book.acknowledge_reward();
    assert!(book.last_reward.is_none());

    // Chapter one quest two is now offered by Elder Maren.
    let next = book.available_from(db, "elder_maren");
    assert!(next.iter().any(|q| q.id == "ow_c1_2"));
    book.accept_from(db, "elder_maren", "ow_c1_2").unwrap();
    book.record_event(
        db,
        &QuestEvent::Kill {
            target: "wolf".to_string(),
            amount: 3,
        },
    );
    book.record_event(
        db,
        &QuestEvent::Reach {
            place: "north_road".to_string(),
        },
    );
    assert!(book.ready_to_turn_in(db, "ow_c1_2"));
    book.turn_in(db, "ow_c1_2").unwrap();

    // Chapter one is fully complete and chapter two opens up.
    let chapters = book.chapters(db);
    let ch1 = chapters
        .iter()
        .find(|c| c.id == "ow_ch01")
        .expect("chapter one exists");
    assert_eq!(ch1.completed, 2);
    assert_eq!(ch1.quests.len(), 2);
    assert!(book.completed.contains("ow_c1_1"));
    assert!(book.completed.contains("ow_c1_2"));
    assert!(book.realm_rep(OVERWORLD_REALM) >= 4);
    assert!(book.is_available(db, "ow_c2_1"));
    assert!(book.is_available(db, "side_hunt_wolves"));

    // Persist and reload the scripted player's finished chapter one.
    let saved = book.save_to_string().unwrap();
    let reloaded = QuestBook::load_from_str(&saved).unwrap();
    assert!(reloaded.completed.contains("ow_c1_1"));
    assert!(reloaded.completed.contains("ow_c1_2"));
    assert_eq!(reloaded.realm_rep(OVERWORLD_REALM), book.realm_rep(OVERWORLD_REALM));
    assert_eq!(reloaded.last_reward.unwrap().quest_id, "ow_c1_2");
    let _ = player;
}

#[test]
fn builtin_content_has_required_story_shape() {
    let db = database();

    // Overworld main arc: at least 12 chapters, each with 2 to 4 quests.
    let main = db.main_quests();
    let mut chapters: Vec<(&str, Vec<&QuestDef>)> = Vec::new();
    for quest in &main {
        if let Some((_, list)) = chapters.iter_mut().find(|(id, _)| *id == quest.chapter) {
            list.push(quest);
        } else {
            chapters.push((quest.chapter.as_str(), vec![quest]));
        }
    }
    assert!(chapters.len() >= 12, "overworld main chapters: {}", chapters.len());
    for (chapter, quests) in &chapters {
        assert!(
            (2..=4).contains(&quests.len()),
            "chapter {chapter} has {} quests",
            quests.len()
        );
        for quest in quests {
            assert!(!quest.dialogue.is_empty(), "{} has no dialogue", quest.id);
            assert!(!quest.story.is_empty(), "{} has no story", quest.id);
            assert!(!quest.objectives.is_empty(), "{} has no objectives", quest.id);
            assert!(quest.rewards.is_non_empty(), "{} has no rewards", quest.id);
        }
    }
    assert_eq!(chapters[0].1[0].id, "ow_c1_1");
    assert_eq!(chapters[0].1[0].giver, "elder_maren");

    // Final overworld quest drops the first realm shard and teaches portals.
    let final_quest = &chapters.last().unwrap().1.last().unwrap();
    assert_eq!(final_quest.id, "ow_c12_2");
    assert!(final_quest
        .rewards
        .items
        .iter()
        .any(|i| i.item == "common.items.boss_drops.realm_shard_ember"));
    assert!(final_quest.objectives.iter().any(|o| matches!(o, ObjectiveDef::Boss { boss, .. } if boss.contains("ashen_warden"))));
    let note = final_quest.reward_note.to_lowercase();
    assert!(note.contains("portal") && note.contains("shard"), "portal lesson missing: {note}");

    // Side quests: 30 or more across villages, towns and cities.
    let side = db.side_quests();
    assert!(side.len() >= 30, "side quests: {}", side.len());
    let mut giver_places: Vec<&str> = side
        .iter()
        .filter_map(|q| db.giver(&q.giver).map(|g| g.settlement.as_str()))
        .collect();
    giver_places.sort_unstable();
    giver_places.dedup();
    for needed in ["village", "town", "city"] {
        assert!(
            giver_places.contains(&needed),
            "side quests need a giver in {needed}"
        );
    }
    assert!(side.iter().any(|q| q.requires_reputation.is_some()));

    // Hearthwake Reach arc: at least 8 chapters with 2 to 4 quests each.
    let hw = db.hearthwake_quests();
    let mut hw_chapters: Vec<(&str, Vec<&QuestDef>)> = Vec::new();
    for quest in &hw {
        if let Some((_, list)) = hw_chapters.iter_mut().find(|(id, _)| *id == quest.chapter) {
            list.push(quest);
        } else {
            hw_chapters.push((quest.chapter.as_str(), vec![quest]));
        }
    }
    assert!(hw_chapters.len() >= 8, "hearthwake chapters: {}", hw_chapters.len());
    for (chapter, quests) in &hw_chapters {
        assert!(
            (2..=4).contains(&quests.len()),
            "hearthwake chapter {chapter} has {} quests",
            quests.len()
        );
    }
    // Every realm has quests and bosses.
    assert!(db
        .givers()
        .iter()
        .any(|g| g.realm == HEARTHWAKE_REALM));
    assert!(hw
        .iter()
        .any(|q| q.objectives.iter().any(|o| matches!(o, ObjectiveDef::Boss { .. }))));
}

#[test]
fn tracker_points_at_current_objective_target() {
    let db = test_db();
    let mut book = QuestBook::new();
    book.accept_from(&db, "g1", "q1").unwrap();
    book.track(&db, Some("q1"));
    let tracker = book.tracker(&db).unwrap();
    assert_eq!(tracker.quest_id, "q1");
    assert_eq!(tracker.objective_index, 0);
    assert_eq!(tracker.target, "g1");
    assert!(!tracker.ready_to_turn_in);

    // Complete the first objective; tracker moves to the reach place.
    book.record_event(
        &db,
        &QuestEvent::Talk {
            npc: "g1".to_string(),
        },
    );
    let tracker = book.tracker(&db).unwrap();
    assert_eq!(tracker.objective_index, 1);
    assert_eq!(tracker.target, "p1");
    assert_eq!(tracker.progress, 0);
    assert_eq!(tracker.required, 1);

    // Unknown tracking id is rejected.
    assert!(!book.track(&db, Some("does_not_exist")));
}
