//! Guard test: the real sprite manifest must have an entry for every sprite
//! kind in `SpriteKind::all()`.
//!
//! The client loads `voxygen.voxel.sprite_manifest` when terrain starts and
//! crashes with "Missing entries in the sprite manifest" if a kind is missing
//! (for example `Seamforge`).

use std::{
    collections::BTreeSet,
    fs,
    path::PathBuf,
};

use common::terrain::SpriteKind;

#[test]
fn every_sprite_kind_has_a_manifest_entry() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir.parent().expect("workspace root");
    let path = root.join("assets/voxygen/voxel/sprite_manifest.ron");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));

    let keys = text
        .lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once(':')?;
            if rest.trim_start().starts_with('[') && !name.trim_start().starts_with("//") {
                Some(name.trim().to_string())
            } else {
                None
            }
        })
        .collect::<BTreeSet<_>>();
    assert!(
        keys.len() > 300,
        "expected to read the full sprite manifest, found only {} entries",
        keys.len()
    );

    let missing = SpriteKind::all()
        .iter()
        .map(|kind| format!("{kind:?}"))
        .filter(|name| !keys.contains(name))
        .collect::<Vec<_>>();
    assert!(
        missing.is_empty(),
        "Missing entries in the sprite manifest for these sprites: {missing:?}"
    );
}
