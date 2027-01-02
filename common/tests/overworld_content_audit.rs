//! Overworld content audits: drop tables and block faces.
//!
//! The drop audit fails and lists every overworld mob, boss, crop, food,
//! plant, fish or breakable block that has no own drop table, a missing table
//! file, a placeholder, a missing item, or a zero amount.
//!
//! The face audit fails and lists every overworld block that repeats a face
//! texture inside itself or shares a face texture or texture set with another
//! block, and prints every duplicate pair.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use veloren_common::overworld_blocks::all_blocks;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn item_exists(item_id: &str) -> bool {
    let Some(rel) = item_id.strip_prefix("common.items.") else {
        return false;
    };
    repo()
        .join("assets/common/items")
        .join(format!("{}.ron", rel.replace('.', "/")))
        .is_file()
}

/// Validate one loot table text. Returns the number of real drops found.
fn validate_loot_text(text: &str, errors: &mut Vec<String>, label: &str, rel: &str) -> usize {
    let lower = text.to_lowercase();
    if text.trim().is_empty()
        || lower.contains("placeholder")
        || lower.contains("todo")
        || lower.contains("tbd")
    {
        errors.push(format!(
            "{label}: placeholder or empty drop table ({rel})"
        ));
        return 0;
    }
    let mut drops = 0usize;
    let mut rest = text;
    while let Some(pos) = rest.find("Item(\"") {
        let after = &rest[pos + 6..];
        let Some(end) = after.find('"') else { break };
        let item_id = &after[..end];
        let before = &rest[..pos];
        let multi = before.trim_end().ends_with("MultiDrop(");
        let mut amount_ok = true;
        if multi {
            let tail = after[end + 1..].trim_start();
            let tail = tail.strip_prefix(')').unwrap_or("").trim_start();
            let tail = tail.strip_prefix(',').unwrap_or("").trim_start();
            let mut nums = tail
                .split(|c: char| !c.is_ascii_digit())
                .filter(|s| !s.is_empty());
            let lo = nums.next().and_then(|s| s.parse::<u32>().ok());
            let hi = nums.next().and_then(|s| s.parse::<u32>().ok());
            match (lo, hi) {
                (Some(lo), Some(hi)) if hi > 0 && hi >= lo && hi <= 999 => {}
                (Some(_), Some(_)) => {
                    amount_ok = false;
                    errors.push(format!(
                        "{label}: bad drop amount for {item_id} in {rel}"
                    ));
                }
                _ => {
                    amount_ok = false;
                    errors.push(format!(
                        "{label}: drop {item_id} has no amount in {rel}"
                    ));
                }
            }
        }
        if !item_exists(item_id) {
            errors.push(format!(
                "{label}: drop {item_id} does not exist ({rel})"
            ));
        }
        drops += 1;
        let _ = amount_ok;
        rest = &after[end + 1..];
    }
    if drops == 0 {
        errors.push(format!(
            "{label}: placeholder drop table with no real items ({rel})"
        ));
    }
    drops
}

struct Entry {
    label: String,
    table: String,
}

fn collect_entries(errors: &mut Vec<String>) -> Vec<Entry> {
    let mut entries = Vec::new();
    let root = repo();

    // Overworld mobs and bosses use the loot field on their entity configs.
    for (dir, kind) in [
        ("assets/common/entity/wild/aggressive", "mob"),
        ("assets/common/entity/wild/peaceful", "mob"),
        ("assets/common/entity/bosses", "boss"),
        ("assets/common/entity/world/world_bosses", "boss"),
    ] {
        let Ok(read_dir) = fs::read_dir(root.join(dir)) else {
            continue;
        };
        let mut files: Vec<_> = read_dir.flatten().map(|e| e.path()).collect();
        files.sort();
        for path in files {
            if path.extension().and_then(|e| e.to_str()) != Some("ron") {
                continue;
            }
            let id = path.file_stem().unwrap().to_string_lossy().to_string();
            if kind == "boss" && (id.starts_with("hearthwake_delve_") || id == "pirate_king") {
                continue; // Realm and ocean bosses are out of scope.
            }
            let text = fs::read_to_string(&path).expect("entity config");
            let Some(start) = text.find("LootTable(\"") else {
                errors.push(format!("{kind} {id}: no drop table field"));
                continue;
            };
            let rest = &text[start + "LootTable(\"".len()..];
            let Some(end) = rest.find('"') else {
                errors.push(format!("{kind} {id}: malformed drop table field"));
                continue;
            };
            let table_id = &rest[..end];
            let rel = format!("assets/{}.ron", table_id.replace('.', "/"));
            entries.push(Entry {
                label: format!("{kind} {id}"),
                table: rel,
            });
        }
    }

    // Crops have one table per crop variety.
    if let Ok(read_dir) = fs::read_dir(root.join("assets/common/loot_tables/crops")) {
        let mut files: Vec<_> = read_dir.flatten().map(|e| e.path()).collect();
        files.sort();
        for path in files {
            if path.extension().and_then(|e| e.to_str()) == Some("ron") {
                let id = path.file_stem().unwrap().to_string_lossy().to_string();
                entries.push(Entry {
                    label: format!("crop {id}"),
                    table: format!("assets/common/loot_tables/crops/{id}.ron"),
                });
            }
        }
    }

    // Every food item has its own table named after the item file.
    let food_root = root.join("assets/common/items/food");
    let mut foods = Vec::new();
    fn walk_ron(dir: &Path, out: &mut Vec<PathBuf>) {
        if let Ok(read_dir) = fs::read_dir(dir) {
            for entry in read_dir.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk_ron(&path, out);
                } else if path.extension().and_then(|e| e.to_str()) == Some("ron") {
                    out.push(path);
                }
            }
        }
    }
    walk_ron(&food_root, &mut foods);
    foods.sort();
    for path in foods {
        let rel = path.strip_prefix(&food_root).unwrap().to_string_lossy().replace('\\', "/");
        let id = rel.trim_end_matches(".ron").replace('/', ".");
        let stem = path.file_stem().unwrap().to_string_lossy();
        entries.push(Entry {
            label: format!("food {id}"),
            table: format!("assets/common/loot_tables/food/{stem}.ron"),
        });
    }

    // Every fish species has its own table.
    if let Ok(read_dir) = fs::read_dir(root.join("assets/common/items/food/fish")) {
        let mut files: Vec<_> = read_dir.flatten().map(|e| e.path()).collect();
        files.sort();
        for path in files {
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            if !stem.ends_with("_cooked") {
                entries.push(Entry {
                    label: format!("fish {stem}"),
                    table: format!("assets/common/loot_tables/fish/{stem}.ron"),
                });
            }
        }
    }

    // Plant stages from the overworld block library.
    let blocks = all_blocks();
    for def in blocks.iter().filter(|b| b.section == "plants") {
        entries.push(Entry {
            label: format!("plant {}", def.id),
            table: format!("assets/common/loot_tables/plants/{}.ron", def.id),
        });
    }

    // Every breakable overworld block. Only unbreakable blocks may skip a table.
    const UNBREAKABLE: [&str; 0] = [];
    for def in blocks {
        if UNBREAKABLE.contains(&def.id.as_str()) {
            continue;
        }
        entries.push(Entry {
            label: format!("block {}", def.id),
            table: format!("assets/common/loot_tables/blocks/{}.ron", def.id),
        });
    }
    entries
}

#[test]
fn overworld_drop_table_audit() {
    let mut errors = Vec::new();
    let entries = collect_entries(&mut errors);
    let mut table_owners: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for entry in &entries {
        table_owners
            .entry(entry.table.clone())
            .or_default()
            .push(entry.label.clone());
    }
    for (table, owners) in &table_owners {
        if owners.len() > 1 {
            errors.push(format!(
                "duplicate drop table {table} is shared by: {}",
                owners.join(", ")
            ));
        }
    }
    for entry in &entries {
        let path = repo().join(&entry.table);
        let Ok(text) = fs::read_to_string(&path) else {
            errors.push(format!(
                "{}: missing drop table {}",
                entry.label, entry.table
            ));
            continue;
        };
        validate_loot_text(&text, &mut errors, &entry.label, &entry.table);
    }
    println!("DROP AUDIT: checked {} entries", entries.len());
    for error in &errors {
        println!("DROP AUDIT: {error}");
    }
    assert!(
        errors.is_empty(),
        "{} drop table problem(s):\n{}",
        errors.len(),
        errors.join("\n")
    );
}

#[test]
fn overworld_block_face_audit() {
    let mut errors = Vec::new();
    let blocks = all_blocks();
    let mut path_users: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut set_users: BTreeMap<(String, String, String), Vec<String>> = BTreeMap::new();

    for def in blocks {
        let faces = [
            ("top", def.textures.top.as_str()),
            ("bottom", def.textures.bottom.as_str()),
            ("side", def.textures.side.as_str()),
        ];
        let unique: BTreeSet<&str> = faces.iter().map(|(_, p)| *p).collect();
        if unique.len() != 3 {
            errors.push(format!(
                "{}: repeats one texture across face directions: top={} bottom={} side={}",
                def.id, def.textures.top, def.textures.bottom, def.textures.side
            ));
        }
        for (face, spec) in faces {
            path_users
                .entry(spec.to_string())
                .or_default()
                .push((def.id.clone(), face.to_string()));
            let rel = format!(
                "assets/voxygen/{}",
                spec.strip_prefix("voxygen.").unwrap_or(spec).replace('.', "/")
            );
            let base = repo().join(&rel);
            if !base.with_extension("png").is_file() && !base.with_extension("jpg").is_file() {
                errors.push(format!("{}: missing {face} texture file {rel}.png/.jpg", def.id));
            }
        }
        set_users
            .entry((
                def.textures.top.clone(),
                def.textures.bottom.clone(),
                def.textures.side.clone(),
            ))
            .or_default()
            .push(def.id.clone());
    }

    // Same texture set on two block types: print every duplicate pair.
    for (set, ids) in &set_users {
        if ids.len() > 1 {
            for i in 0..ids.len() {
                for j in (i + 1)..ids.len() {
                    println!("FACE DUPLICATE PAIR: {} <-> {} uses {:?}", ids[i], ids[j], set);
                    errors.push(format!(
                        "{} and {} point to the same texture set {:?}",
                        ids[i], ids[j], set
                    ));
                }
            }
        }
    }

    // Same face texture shared by two blocks or two faces: print every pair.
    for (spec, users) in &path_users {
        if users.len() > 1 {
            for i in 0..users.len() {
                for j in (i + 1)..users.len() {
                    let (a, fa) = &users[i];
                    let (b, fb) = &users[j];
                    println!(
                        "FACE DUPLICATE PAIR: {a} {fa} <-> {b} {fb} uses {spec}"
                    );
                    if a == b {
                        errors.push(format!(
                            "{a}: {fa} and {fb} share texture {spec}"
                        ));
                    } else {
                        errors.push(format!(
                            "{a} {fa} and {b} {fb} share texture {spec}"
                        ));
                    }
                }
            }
        }
    }

    println!(
        "FACE AUDIT: checked {} blocks, {} duplicate sets printed",
        blocks.len(),
        set_users.values().filter(|v| v.len() > 1).count()
    );
    for error in &errors {
        println!("FACE AUDIT: {error}");
    }
    assert!(
        errors.is_empty(),
        "{} block face problem(s):\n{}",
        errors.len(),
        errors.join("\n")
    );
}
