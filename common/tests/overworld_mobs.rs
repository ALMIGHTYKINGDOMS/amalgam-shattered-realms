//! Completeness check for overworld mob art, drops and spawns.
//!
//! Fails if a wild creature or boss is missing from the overworld art manifest,
//! has an invalid model, a non-512 texture, an animation set missing one of the
//! five clips, missing sound OGG files, a missing drop table, an unwired entity
//! loot field, or if a land biome / cave has no fitting mob set.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn repo_read(rel: &str) -> Option<String> { fs::read_to_string(repo_path(rel)).ok() }

fn entry_for<'a>(text: &'a str, id: &str) -> Option<&'a str> {
    let needle = format!("id: \"{id}\"");
    let start = text.find(&needle)?;
    let line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let before = &text[..line_start];
    let deep = before.rfind("\n        (").map(|i| i + 1);
    let shallow = before.rfind("\n    (").map(|i| i + 1);
    let entry_start = deep.max(shallow).unwrap_or(0);
    let rest = &text[entry_start..];
    let mut end = rest.len();
    let mut offset = 0usize;
    for chunk in rest.split_inclusive('\n') {
        offset += chunk.len();
        let line = chunk.trim_end_matches(['\r', '\n']);
        if line.trim() == ")," {
            end = offset;
            break;
        }
    }
    Some(&rest[..end])
}

fn field(entry: &str, name: &str) -> Option<String> {
    let needle = format!("{name}: \"");
    let start = entry.find(&needle)? + needle.len();
    let rest = &entry[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn file_starts_with(rel: &str, magic: &[u8]) -> bool {
    fs::read(repo_path(rel)).map(|b| b.starts_with(magic)).unwrap_or(false)
}

fn png_size(rel: &str) -> Option<(u32, u32)> {
    let b = fs::read(repo_path(rel)).ok()?;
    if b.len() < 24 || &b[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let w = u32::from_be_bytes([b[16], b[17], b[18], b[19]]);
    let h = u32::from_be_bytes([b[20], b[21], b[22], b[23]]);
    Some((w, h))
}

fn loot_file(spec: &str) -> String {
    if let Some(rel) = spec.strip_prefix("common.loot_tables.") {
        format!("assets/common/loot_tables/{}.ron", rel.replace('.', "/"))
    } else {
        spec.to_string()
    }
}

#[test]
fn overworld_mobs_complete() {
    let manifest = repo_read("assets/common/overworld_art/mob_art.ron").unwrap_or_default();
    // Entity files for all wild mobs and bosses.
    let mut mob_ids: Vec<String> = Vec::new();
    for dir in ["assets/common/entity/wild/aggressive", "assets/common/entity/wild/peaceful", "assets/common/entity/bosses"] {
        let mut entries: Vec<_> = fs::read_dir(repo_path(dir))
            .unwrap_or_else(|e| panic!("read {dir}: {e}"))
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().map(|x| x == "ron").unwrap_or(false))
            .map(|e| e.file_name().to_string_lossy().trim_end_matches(".ron").to_string())
            .collect();
        entries.sort();
        mob_ids.extend(entries);
    }
    assert_eq!(mob_ids.len(), 191, "expected 173 wild + 18 bosses");

    let mut errors: Vec<String> = Vec::new();
    let mut textures = HashSet::new();
    for id in &mob_ids {
        let entry = entry_for(&manifest, id);
        let Some(entry) = entry else {
            errors.push(format!("{id}: missing manifest entry"));
            continue;
        };
        let model = field(entry, "model").unwrap_or_default();
        let texture = field(entry, "texture").unwrap_or_default();
        let anim = field(entry, "animation").unwrap_or_default();
        let sound_family = field(entry, "sound_family").unwrap_or_default();
        let loot = field(entry, "loot_table").unwrap_or_default();

        if model.is_empty() || !file_starts_with(&model, b"VOX ") {
            errors.push(format!("{id}: model missing or not VOX ({model})"));
        }
        match png_size(&texture) {
            Some((512, 512)) => {
                if !textures.insert(texture.clone()) {
                    errors.push(format!("{id}: texture shared with another mob ({texture})"));
                }
            }
            Some(size) => errors.push(format!("{id}: texture is {size:?}, expected 512x512")),
            None => errors.push(format!("{id}: texture missing or invalid ({texture})")),
        }
        match repo_read(&anim) {
            Some(anim_text) => {
                for clip in ["idle", "walk", "run", "attack", "death"] {
                    if !anim_text.contains(&format!("clip: \"{clip}\"")) {
                        errors.push(format!("{id}: animation set missing clip {clip}"));
                    }
                }
            }
            None => errors.push(format!("{id}: animation set missing ({anim})")),
        }
        if sound_family.is_empty() {
            errors.push(format!("{id}: missing sound family"));
        } else {
            for clip in ["idle", "attack", "hurt", "death"] {
                let needle = format!("{sound_family}_{clip}_1");
                let spec = format!("voxygen.audio.sfx.overworld_mobs.{needle}");
                let rel = format!("assets/voxygen/audio/sfx/overworld_mobs/{needle}.ogg");
                if !manifest.contains(&spec) || !file_starts_with(&rel, b"OggS") {
                    errors.push(format!("{id}: sound {needle}.ogg missing or invalid"));
                }
            }
        }
        if loot.is_empty() {
            errors.push(format!("{id}: empty loot table"));
        } else if !repo_path(&loot_file(&loot)).is_file() {
            errors.push(format!("{id}: loot table file missing ({loot})"));
        }

        // Entity loot field check.
        let wild = ["aggressive", "peaceful"]
            .iter()
            .map(|d| format!("assets/common/entity/wild/{d}/{id}.ron"))
            .find(|p| repo_path(p).is_file());
        if let Some(path) = wild {
            let text = repo_read(&path).unwrap_or_default();
            let expected = format!("common.loot_tables.creature.overworld.{id}");
            if !text.contains(&expected) {
                errors.push(format!("{id}: wild entity loot is not wired to {expected}"));
            }
        }
    }
    assert!(
        errors.is_empty(),
        "overworld mob art errors ({}):\n{}",
        errors.len(),
        errors.join("\n")
    );

    // Drop table sanity: every referenced item exists.
    let mut loot_errors = Vec::new();
    for id in &mob_ids {
        let Some(entry) = entry_for(&manifest, id) else { continue };
        let loot = field(entry, "loot_table").unwrap_or_default();
        let Some(text) = repo_read(&loot_file(&loot)) else { continue };
        for item in text.split("Item(\"common.items.").skip(1) {
            let Some(id_end) = item.find('"') else { continue };
            let item_id = &item[..id_end];
            let rel = format!("assets/common/items/{}.ron", item_id.replace('.', "/"));
            if !repo_path(&rel).is_file() {
                loot_errors.push(format!("{id}: {loot} references missing item common.items.{item_id}"));
            }
        }
    }
    assert!(loot_errors.is_empty(), "bad loot items:\n{}", loot_errors.join("\n"));

    // Spawn coverage: every land biome has a non-empty fitting set.
    let spawn_root = repo_path("assets/world/wildlife/spawn");
    let mut per_biome: HashMap<String, HashSet<String>> = HashMap::new();
    fn walk(dir: &PathBuf, biome: &str, out: &mut HashMap<String, HashSet<String>>) {
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, biome, out);
                } else if p.extension().map(|x| x == "ron").unwrap_or(false) {
                    if let Ok(text) = fs::read_to_string(&p) {
                        let set = out.entry(biome.to_string()).or_default();
                        let mut rest = text.as_str();
                        while let Some(pos) = rest.find("common.entity.") {
                            rest = &rest[pos + "common.entity.".len()..];
                            let end = rest.find(|c: char| !(c.is_ascii_lowercase() || c == '_' || c == '.')).unwrap_or(rest.len());
                            set.insert(rest[..end].to_string());
                        }
                    }
                }
            }
        }
    }
    if let Ok(rd) = fs::read_dir(&spawn_root) {
        for e in rd.flatten() {
            if e.path().is_dir() {
                let biome = e.file_name().to_string_lossy().to_string();
                if biome != "calendar" {
                    walk(&e.path(), &biome, &mut per_biome);
                }
            }
        }
    }
    for biome in ["arctic", "tundra", "taiga", "temperate", "tropical", "jungle", "desert"] {
        let count = per_biome.get(biome).map(|s| s.len()).unwrap_or(0);
        assert!(count >= 4, "land biome {biome} has only {count} mob(s) in its spawn set");
    }
    let cave = repo_read("world/src/layer/cave.rs").unwrap_or_default();
    for mob in ["cave_spider", "cave_troll", "cave_salamander", "bat", "rat"] {
        assert!(
            cave.contains(&format!("common.entity.wild.{}", if mob == "bat" || mob == "rat" { format!("peaceful.{mob}") } else { format!("aggressive.{mob}") })),
            "cave spawn set missing {mob}"
        );
    }
}
