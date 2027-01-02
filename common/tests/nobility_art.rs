//! Headless checks for Round 7 noble art:
//! - every castle, jail and festival block type has its own face layers and
//!   no two block types share a texture layer;
//! - each of the three noble-life NPCs has its own model id, VOX model, 512
//!   texture and animation set with idle, walk and jail_escort_walk clips.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use veloren_common as common;

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

struct Layer {
    id: String,
    albedo: String,
    normal: String,
    roughness: String,
}

struct BlockType {
    id: String,
    top: i64,
    bottom: i64,
    side: i64,
    rotated: i64,
}

fn quoted(line: &str, field: &str) -> Option<String> {
    let needle = format!("{field}: \"");
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn number(line: &str, field: &str) -> Option<i64> {
    let needle = format!("{field}: ");
    let start = line.find(&needle)? + needle.len();
    let rest = &line[start..];
    let end = rest
        .find(|c: char| c == ',' || c == ')' || c == ' ')
        .unwrap_or(rest.len());
    rest[..end].trim().parse().ok()
}

fn base_layer_id(id: &str) -> &str {
    id.strip_suffix("_v0")
        .or_else(|| id.strip_suffix("_v1"))
        .unwrap_or(id)
}

fn parse_manifest() -> (u32, u32, Vec<Layer>, Vec<BlockType>) {
    let text = fs::read_to_string(repo_path("assets/voxygen/texture/overworld/manifest.ron"))
        .expect("overworld manifest");
    let mut columns = 0;
    let mut rows = 0;
    let mut layers = Vec::new();
    let mut blocks = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("columns:") {
            columns = number(line, "columns").unwrap() as u32;
        } else if line.starts_with("rows:") {
            rows = number(line, "rows").unwrap() as u32;
        } else if line.starts_with("OverworldLayer(") {
            layers.push(Layer {
                id: quoted(line, "id").unwrap(),
                albedo: quoted(line, "albedo").unwrap(),
                normal: quoted(line, "normal").unwrap(),
                roughness: quoted(line, "roughness").unwrap(),
            });
        } else if line.starts_with("OverworldBlockType(") {
            blocks.push(BlockType {
                id: quoted(line, "id").unwrap(),
                top: number(line, "top").unwrap(),
                bottom: number(line, "bottom").unwrap(),
                side: number(line, "side").unwrap(),
                rotated: number(line, "rotated").unwrap(),
            });
        }
    }
    (columns, rows, layers, blocks)
}

#[test]
fn noble_and_festival_blocks_have_unique_face_textures() {
    use common::nobility_art::ALL_BLOCKS;

    let (columns, rows, layers, blocks) = parse_manifest();
    assert_eq!(columns, 16);
    assert_eq!(rows, 19);
    assert_eq!(layers.len(), 298, "107 base layers + 42 new layers, 2 variants");
    assert!(blocks.len() >= 89, "75 base block types + 14 noble/festival");

    // Manifest layers list both texture variants (v0, v1) per face layer, so
    // a block face slot points straight at the v0 entry. Group by base layer
    // id without the variant suffix.
    let layer_index: HashMap<&str, usize> = layers
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 2 == 0)
        .map(|(i, layer)| (base_layer_id(&layer.id), i / 2))
        .collect();

    // Every block type in the manifest, and which base layer it points at.
    let mut owners: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut block_index: HashMap<&str, usize> = HashMap::new();
    for (index, block) in blocks.iter().enumerate() {
        block_index.insert(block.id.as_str(), index);
        for slot in [block.top, block.bottom, block.side] {
            assert!(slot >= 0, "{} has a negative slot", block.id);
            let layer = layers
                .get(slot as usize)
                .unwrap_or_else(|| panic!("{} slot {slot} out of range", block.id));
            owners
                .entry(base_layer_id(&layer.id))
                .or_default()
                .push(block.id.as_str());
        }
        if block.rotated >= 0 {
            let layer = &layers[block.rotated as usize];
            owners
                .entry(base_layer_id(&layer.id))
                .or_default()
                .push(block.id.as_str());
        }
    }

    let generated = fs::read_to_string(repo_path("voxygen/src/mesh/overworld_materials.rs"))
        .expect("generated overworld materials");

    let mut colors = HashSet::new();
    let mut all_layer_ids = HashSet::new();
    for art in ALL_BLOCKS {
        assert!(colors.insert(art.color), "duplicate block colour for {}", art.id);
        let block = blocks
            .iter()
            .find(|block| block.id == art.id)
            .unwrap_or_else(|| panic!("{} missing from manifest block_types", art.id));
        let index = block_index[art.id];
        assert_eq!(block.top % 2, 0);
        assert_eq!(block.bottom % 2, 0);
        assert_eq!(block.side % 2, 0);
        for (slot, layer_id, face) in [
            (block.top, art.layer_top, "top"),
            (block.bottom, art.layer_bottom, "bottom"),
            (block.side, art.layer_side, "side"),
        ] {
            assert_eq!(
                layers[slot as usize].id,
                format!("{layer_id}_v0"),
                "{} {face}",
                art.id
            );
            assert_eq!(
                layers[slot as usize + 1].id,
                format!("{layer_id}_v1"),
                "{} {face} v1",
                art.id
            );
        }
        for layer_id in art.layer_ids() {
            assert!(
                all_layer_ids.insert(layer_id),
                "layer {layer_id} used by two noble/festival blocks"
            );
            let users = owners.get(layer_id).map(Vec::as_slice).unwrap_or(&[]);
            assert!(!users.is_empty(), "{} layer {layer_id} is not pointed at", art.id);
            assert!(
                users.iter().all(|user| *user == art.id),
                "block type {} shares layer {layer_id} with {:?}",
                art.id,
                users
            );
            assert!(
                layer_index.contains_key(layer_id),
                "{} layer {layer_id} missing from manifest layers",
                art.id
            );
        }
        let (r, g, b) = art.color;
        let needle = format!(
            "(0x{:02X}, {r}, {g}, {b}) => return {index},",
            art.kind
        );
        assert!(
            generated.contains(&needle),
            "overworld_materials.rs missing exact block match for {}: {needle}",
            art.id
        );
    }
    assert_eq!(all_layer_ids.len(), 42, "14 block types x 3 unique face layers");

    // No shared or recolored sheet: the albedo files of all 42 layers are
    // non-empty and byte-unique across both variants.
    let mut seen_files = HashSet::new();
    let mut checked = 0;
    for art in ALL_BLOCKS {
        for layer_id in art.layer_ids() {
            let index = *layer_index.get(layer_id).unwrap();
            for v in 0..2 {
                let layer = &layers[index * 2 + v];
                assert!(layer.id.starts_with(layer_id), "{}", layer.id);
                // Albedo path in the manifest is `voxygen.texture.overworld.<file>_albedo`.
                let stem = layer
                    .albedo
                    .strip_prefix("voxygen.texture.overworld.")
                    .expect("albedo asset id prefix");
                let ext = if repo_path(&format!(
                    "assets/voxygen/texture/overworld/{stem}.jpg"
                ))
                .is_file()
                {
                    "jpg"
                } else {
                    "png"
                };
                let rel = format!("assets/voxygen/texture/overworld/{stem}.{ext}");
                let bytes = fs::read(repo_path(&rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
                assert!(!bytes.is_empty(), "{rel} is empty");
                assert!(seen_files.insert(bytes), "{rel} is a shared or recolored sheet");
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 84, "42 layers x 2 variants albedo files");

    // Builder functions place exactly these art colours.
    let center = vek::Vec3::new(64, 64, 64);
    let placed: HashSet<(u8, u8, u8)> = common::nobility::castle_blocks(center)
        .into_iter()
        .chain(common::nobility::jail_blocks(common::nobility::jail_position(center, 12)))
        .chain(common::nobility::festival_blocks(center))
        .filter_map(|(_, block)| block.get_color().map(|c| (c.r, c.g, c.b)))
        .collect();
    for art in ALL_BLOCKS {
        assert!(placed.contains(&art.color), "{} art block is not placed", art.id);
    }
}

fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    Some((
        u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]),
        u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]),
    ))
}

#[test]
fn three_npc_model_ids_each_have_own_model_texture_and_animation() {
    use common::nobility_art::{GUARD_MODEL_ID, NOBLE_MODEL_ID, PRISONER_MODEL_ID};

    let ids = [NOBLE_MODEL_ID, GUARD_MODEL_ID, PRISONER_MODEL_ID];
    let manifest = common::overworld_art::nobility_manifest();
    assert_eq!(manifest.len(), 3, "nobility art manifest must list 3 NPCs");
    assert_eq!(
        ids.into_iter().collect::<HashSet<_>>().len(),
        3,
        "model ids must be distinct"
    );

    // None of the three models may be shared with a wild mob or boss.
    let mob_models: HashSet<&str> = common::overworld_art::manifest()
        .mobs
        .iter()
        .map(|entry| entry.model.as_str())
        .collect();

    let mut models = HashSet::new();
    let mut textures = HashSet::new();
    let mut animations = HashSet::new();
    let mut voxel_files = HashSet::new();
    let mut texture_files = HashSet::new();
    let mut animation_files = HashSet::new();
    for id in ids {
        let entry = common::overworld_art::resolve_mob_art(id)
            .unwrap_or_else(|| panic!("{id}: model id does not resolve"));
        assert_eq!(entry.id, id, "{id}: resolved to {}", entry.id);
        assert!(
            manifest.iter().any(|e| e.id == id),
            "{id}: missing from nobility art manifest"
        );
        assert!(
            !mob_models.contains(entry.model.as_str()),
            "{id}: model {} is a reused overworld mob model",
            entry.model
        );
        assert!(models.insert(entry.model.clone()), "{id}: shared model {}", entry.model);
        assert!(
            textures.insert(entry.texture.clone()),
            "{id}: shared texture {}",
            entry.texture
        );
        assert!(
            animations.insert(entry.animation.clone()),
            "{id}: shared animation set {}",
            entry.animation
        );

        let model_bytes = fs::read(repo_path(&entry.model))
            .unwrap_or_else(|e| panic!("{id}: missing model {}: {e}", entry.model));
        assert!(model_bytes.starts_with(b"VOX "), "{id}: model is not a VOX file");
        assert!(voxel_files.insert(model_bytes), "{id}: duplicate VOX model bytes");

        let texture_bytes = fs::read(repo_path(&entry.texture))
            .unwrap_or_else(|e| panic!("{id}: missing texture {}: {e}", entry.texture));
        assert_eq!(
            png_size(&texture_bytes),
            Some((512, 512)),
            "{id}: texture must be 512x512 PNG"
        );
        assert!(
            texture_files.insert(texture_bytes),
            "{id}: duplicate texture bytes"
        );

        let animation_text = fs::read_to_string(repo_path(&entry.animation))
            .unwrap_or_else(|e| panic!("{id}: missing animation {}: {e}", entry.animation));
        for clip in ["idle", "walk", "jail_escort_walk"] {
            assert!(
                animation_text.contains(&format!("clip: \"{clip}\"")),
                "{id}: animation set missing {clip} clip"
            );
        }
        assert!(
            animation_files.insert(animation_text.clone()),
            "{id}: duplicate animation set bytes"
        );
    }
    assert_eq!(voxel_files.len(), 3);
    assert_eq!(texture_files.len(), 3);
    assert_eq!(animation_files.len(), 3);
}
