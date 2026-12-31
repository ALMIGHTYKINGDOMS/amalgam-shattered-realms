//! Verifies that every overworld mob id resolves to a new model.

use std::{collections::HashSet, fs, path::PathBuf};

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

#[test]
fn every_mob_id_resolves_to_a_new_model() {
    let manifest = common::overworld_art::manifest();
    assert_eq!(manifest.mobs.len(), 178, "expected 165 wild + 13 bosses");

    let mut ids = HashSet::new();
    for entry in &manifest.mobs {
        assert!(ids.insert(entry.id.as_str()), "duplicate mob id {}", entry.id);
        assert!(
            common::overworld_art::resolve_mob_art(&entry.id).is_some(),
            "{} does not resolve",
            entry.id
        );
        let spec = common::overworld_art::asset_spec_for_model(&entry.model)
            .unwrap_or_else(|| panic!("{}: bad model path {}", entry.id, entry.model));
        assert!(spec.starts_with("voxygen.voxel.overworld_mobs."), "{}: {spec}", entry.id);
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
                    common::overworld_art::resolve_mob_art(&id).is_some(),
                    "{id}: entity has no overworld art entry"
                );
                files += 1;
            }
        }
    }
    assert_eq!(files, 178);
}
