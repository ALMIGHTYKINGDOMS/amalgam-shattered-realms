//! Verifies that every overworld mob id resolves to a new model.

use std::{collections::HashSet, fs, path::PathBuf};

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

#[test]
fn every_mob_id_resolves_to_a_new_model() {
    let manifest = veloren_common::overworld_art::manifest();
    assert_eq!(
        manifest.mobs.len(),
        264,
        "expected overworld wild, boss, ocean life, village, navy, mythic, sky life and delve boss mobs"
    );

    let mut ids = HashSet::new();
    for entry in &manifest.mobs {
        assert!(ids.insert(entry.id.as_str()), "duplicate mob id {}", entry.id);
        assert!(
            veloren_common::overworld_art::resolve_mob_art(&entry.id).is_some(),
            "{} does not resolve",
            entry.id
        );
        let spec = veloren_common::overworld_art::asset_spec_for_model(&entry.model)
            .unwrap_or_else(|| panic!("{}: bad model path {}", entry.id, entry.model));
        let expected_prefix = if entry.model.starts_with("assets/voxygen/voxel/overworld_mobs/") {
            "voxygen.voxel.overworld_mobs."
        } else if entry.model.starts_with("assets/voxygen/voxel/ocean_bosses/") {
            "voxygen.voxel.ocean_bosses."
        } else if entry.model.starts_with("assets/voxygen/voxel/ocean_life/") {
            "voxygen.voxel.ocean_life."
        } else if entry.model.starts_with("assets/voxygen/voxel/npc/navy/") {
            "voxygen.voxel.npc.navy."
        } else if entry.model.starts_with("assets/voxygen/voxel/realm_delve_bosses/") {
            "voxygen.voxel.realm_delve_bosses."
        } else {
            panic!("{}: unexpected model folder {}", entry.id, entry.model)
        };
        assert!(
            spec.starts_with(expected_prefix),
            "{}: {spec} (expected {expected_prefix}*)",
            entry.id
        );
        assert!(repo_path(&entry.model).is_file(), "{}: missing {}", entry.id, entry.model);
        assert!(repo_path(&entry.texture).is_file(), "{}: missing {}", entry.id, entry.texture);
        assert!(!entry.body.is_empty(), "{}: missing body key", entry.id);
        assert!(!entry.sound_family.is_empty(), "{}: missing sound family", entry.id);
    }

    // Every entity config file must be in the manifest and resolve.
    let dirs = [
        "assets/common/entity/wild/aggressive",
        "assets/common/entity/wild/peaceful",
        "assets/common/entity/bosses",
    ];
    let mut files = 0;
    for dir in dirs {
        for item in fs::read_dir(repo_path(dir)).unwrap_or_else(|e| panic!("read {dir}: {e}")) {
            let item = item.unwrap();
            if item.path().extension().is_some_and(|ext| ext == "ron") {
                let id = item.path().file_stem().unwrap().to_string_lossy().to_string();
                assert!(
                    veloren_common::overworld_art::resolve_mob_art(&id).is_some(),
                    "{id}: entity has no overworld art entry"
                );
                files += 1;
            }
        }
    }
    assert_eq!(files, 203);
}

#[test]
fn every_entity_id_resolves_to_its_own_model() {
    let manifest = veloren_common::overworld_art::manifest();
    let mut models = HashSet::new();
    for entry in &manifest.mobs {
        let resolved_id = veloren_common::overworld_art::resolve_mob_art_for(Some(&entry.id), None)
            .unwrap_or_else(|| panic!("{}: id does not resolve", entry.id));
        assert_eq!(resolved_id.id, entry.id, "{}: resolved to {}", entry.id, resolved_id.id);
        assert!(
            models.insert(resolved_id.model.as_str()),
            "{}: model {} is shared with another mob",
            entry.id,
            resolved_id.model
        );
    }
    // Shared-body groups still get one distinct model per entity id.
    let groups: [&[&str]; 2] = [
        &["cinder_colossus", "emberheart_titan", "stormcrown_tyrant", "the_unmade", "unmade_avatar"],
        &["frost_matriarch", "meridian_leviathan", "shattered_king", "starfall_archon"],
    ];
    for group in groups {
        let ids: HashSet<_> = group
            .iter()
            .map(|id| {
                veloren_common::overworld_art::resolve_mob_art_for(Some(id), None)
                    .unwrap()
                    .model
                    .clone()
            })
            .collect();
        assert_eq!(ids.len(), group.len(), "shared-body bosses share a model");
    }
    for pair in [["arctic_fox", "forest_fox"], ["arctic_hare", "sand_hare"], ["cave_salamander", "salamander"], ["roshwalr", "roshwalr_boss"]] {
        let a = veloren_common::overworld_art::resolve_mob_art_for(Some(pair[0]), None).unwrap();
        let b = veloren_common::overworld_art::resolve_mob_art_for(Some(pair[1]), None).unwrap();
        assert_ne!(a.id, b.id);
        assert_ne!(a.model, b.model);
    }
}

#[test]
fn all_sound_families_play_idle_attack_hurt_and_death() {
    let manifest = veloren_common::overworld_art::manifest();
    let sfx = fs::read_to_string(repo_path("assets/voxygen/audio/sfx.ron")).unwrap();
    let mut families: Vec<_> = manifest
        .mobs
        .iter()
        .map(|entry| entry.sound_family.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    families.sort();
    assert_eq!(families.len(), 47, "expected 47 sound families");
    let ambient_only = ["ocean_life", "worker"];
    let voiced: Vec<_> = families
        .iter()
        .filter(|family| !ambient_only.contains(&family.as_str()))
        .collect();
    assert_eq!(voiced.len(), 45, "expected 45 voiced sound families");
    for kind in ["Calm", "Angry", "Hurt", "Death"] {
        assert_eq!(
            sfx.matches(&format!("Utterance({kind}, Mob")).count(),
            45,
            "missing {kind} utterance for a family"
        );
    }
    let mut checked = 0;
    for family in &voiced {
        for clip in ["idle", "attack", "hurt", "death"] {
            let first = format!("voxygen.audio.sfx.overworld_mobs.{family}_{clip}_1");
            if sfx.contains(&first) {
                checked += 1;
            }
            assert!(
                repo_path(&format!(
                    "assets/voxygen/audio/sfx/overworld_mobs/{family}_{clip}_1.ogg"
                ))
                .is_file(),
                "missing ogg for {family}_{clip}_1"
            );
        }
    }
    assert_eq!(checked, 180);
    let ocean_clips = [
        "bird_cry", "coral_bubble", "dock_creak", "fish_flee", "fish_scatter", "fish_swim",
        "jelly_drift", "jelly_sting", "kelp_sway", "market_coin", "whale_call",
        "whale_surface", "worker_work",
    ];
    for clip in ocean_clips {
        let event = format!("voxygen.audio.sfx.ocean_life.{clip}");
        assert!(sfx.contains(&event), "sfx.ron missing {event}");
        assert!(
            repo_path(&format!("assets/voxygen/audio/sfx/ocean_life/{clip}.ogg")).is_file(),
            "missing ogg for ocean_life/{clip}"
        );
    }
}
