//! Whole-registry content validation for Amalgam: The Shattered Realms.
//!
//! Walks the item, recipe, loot and mob asset registries and fails when:
//! - a recipe points at an item that has no item file,
//! - a loot table points at an item that has no item file,
//! - a mob references a loot table file that does not exist,
//! - a wild mob or boss has no drop table at all,
//! - a content texture is a placeholder (name contains "placeholder", or a
//!   PNG under `assets/common` is smaller than 16x16 pixels).
//!
//! The test prints the counts it checked. Known content gaps owned by other
//! chats are listed in `KNOWN_MISSING_ITEMS` and reported as `known` so the
//! test does not block merges; any new missing reference fails the test.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const KNOWN_MISSING_ITEMS: &[&str] = &[
    // Recipes in `recipe_book_manifest.ron` for block items that are not in
    // the item registry on this branch yet (block content is owned by another
    // chat). Remove these entries when the block items land.
    "common.items.blocks.locker",
    "common.items.blocks.small_crate",
    "common.items.blocks.vault",
];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn walk_ron(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_ron(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "ron") {
            out.push(path);
        }
    }
}

fn rel_asset_id(root: &Path, path: &Path, prefix: &str) -> Option<String> {
    let rel = path.strip_prefix(root.join("assets/common")).ok()?;
    let without_ext = rel.with_extension("");
    let mut id = String::from(prefix);
    for part in without_ext.components() {
        if let std::path::Component::Normal(part) = part {
            id.push('.');
            id.push_str(&part.to_string_lossy());
        }
    }
    Some(id)
}

/// Remove `//` line comments and `/* */` block comments so commented-out
/// asset references are not validated.
fn strip_comments(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut in_string = false;
    while i < bytes.len() {
        let c = bytes[i];
        if in_string {
            out.push(c as char);
            if c == b'\\' && i + 1 < bytes.len() {
                out.push(bytes[i + 1] as char);
                i += 2;
                continue;
            }
            if c == b'"' {
                in_string = false;
            }
            i += 1;
        } else if c == b'"' {
            in_string = true;
            out.push('"');
            i += 1;
        } else if c == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else {
            out.push(c as char);
            i += 1;
        }
    }
    out
}

/// Collect every quoted `common.items.*` literal in uncommented text.
fn item_refs(text: &str) -> BTreeSet<String> {
    let clean = strip_comments(text);
    let mut refs = BTreeSet::new();
    let mut rest = clean.as_str();
    while let Some(start) = rest.find("\"common.items.") {
        let after = &rest[start + 1..];
        if let Some(end) = after.find('"') {
            refs.insert(after[..end].to_string());
            rest = &after[end..];
        } else {
            break;
        }
    }
    refs
}

fn loot_ref(text: &str) -> Option<String> {
    let clean = strip_comments(text);
    let needle = "LootTable(\"";
    let start = clean.find(needle)? + needle.len();
    let rest = &clean[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn loot_path(spec: &str) -> Option<PathBuf> {
    let rel = spec.strip_prefix("common.loot_tables.")?;
    Some(
        repo_root()
            .join("assets/common/loot_tables")
            .join(rel.replace('.', "/"))
            .with_extension("ron"),
    )
}

fn png_size(path: &Path) -> Option<(u32, u32)> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    Some((w, h))
}

#[test]
fn amalgam_content_registries_are_complete() {
    let repo = repo_root();
    let common_assets = repo.join("assets/common");

    // 1) Item registry: every RON file under assets/common/items is an item.
    let mut item_files = Vec::new();
    walk_ron(&common_assets.join("items"), &mut item_files);
    let items: BTreeSet<String> = item_files
        .iter()
        .filter_map(|path| rel_asset_id(&repo, path, "common"))
        .collect();
    assert!(!items.is_empty(), "item registry is empty");

    let mut errors: Vec<String> = Vec::new();
    let mut known_missing: Vec<String> = Vec::new();

    // 2) Recipes: every recipe RON file must only reference existing items.
    const RECIPE_FILES: &[&str] = &[
        "assets/common/component_recipe_book.ron",
        "assets/common/overworld_crafting_recipes.ron",
        "assets/common/overworld_library_recipes.ron",
        "assets/common/realm_block_recipes.ron",
        "assets/common/realm_portal_recipes.ron",
        "assets/common/recipe_book_manifest.ron",
        "assets/common/animals_recipes.ron",
        "assets/common/fishing_recipes.ron",
        "assets/common/crafting/fishing_fish.ron",
        "assets/common/crafting/metal_weapon_materials.ron",
        "assets/common/crafting/wood_weapon_materials.ron",
    ];
    let mut recipe_refs = 0usize;
    let mut missing_recipe_items = 0usize;
    for rel in RECIPE_FILES {
        let path = repo.join(rel);
        let Ok(text) = fs::read_to_string(&path) else {
            errors.push(format!("recipe file missing: {rel}"));
            continue;
        };
        for item in item_refs(&text) {
            recipe_refs += 1;
            if items.contains(&item) {
                continue;
            }
            if KNOWN_MISSING_ITEMS.contains(&item.as_str()) {
                known_missing.push(format!("{rel}: {item}"));
            } else {
                missing_recipe_items += 1;
                errors.push(format!("recipe {rel} references missing item {item}"));
            }
        }
    }

    // 3) Loot tables: every item reference must exist, and every file counts.
    let mut loot_files = Vec::new();
    walk_ron(&common_assets.join("loot_tables"), &mut loot_files);
    let mut loot_item_refs = 0usize;
    let mut missing_loot_items = 0usize;
    for path in &loot_files {
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        let rel = path.strip_prefix(&repo).unwrap_or(path).display();
        for item in item_refs(&text) {
            loot_item_refs += 1;
            if !items.contains(&item) {
                missing_loot_items += 1;
                errors.push(format!("loot table {rel} references missing item {item}"));
            }
        }
    }

    // 4) Mob entities: wild mobs and bosses need a drop table, and every
    // referenced loot table file must exist.
    let mut entity_files = Vec::new();
    walk_ron(&common_assets.join("entity"), &mut entity_files);
    let mut mob_count = 0usize;
    let mut mobs_without_loot = 0usize;
    let mut missing_loot_tables = 0usize;
    for path in &entity_files {
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        let rel_path = path
            .strip_prefix(&repo)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        mob_count += 1;
        match loot_ref(&text) {
            Some(spec) => match loot_path(&spec) {
                Some(loot_file) if loot_file.is_file() => {}
                Some(loot_file) => {
                    missing_loot_tables += 1;
                    errors.push(format!(
                        "mob {rel_path} references missing loot table {spec} ({})",
                        loot_file.display()
                    ));
                }
                None => {
                    missing_loot_tables += 1;
                    errors.push(format!(
                        "mob {rel_path} references loot table outside common.loot_tables: {spec}"
                    ));
                }
            },
            None => {
                let needs_loot = rel_path.contains("/wild/") || rel_path.contains("/bosses/");
                if needs_loot {
                    mobs_without_loot += 1;
                    errors.push(format!("wild mob or boss {rel_path} has no drop table"));
                }
            }
        }
    }

    // 5) Placeholder textures: names containing "placeholder" anywhere in
    // assets, or content and game texture PNGs smaller than 16x16 pixels.
    let mut png_count = 0usize;
    let mut placeholder_textures = 0usize;
    let mut png_files = Vec::new();
    fn walk_png(root: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(root) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk_png(&path, out);
            } else if path.extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("png")
            }) {
                out.push(path);
            }
        }
    }
    walk_png(&repo.join("assets"), &mut png_files);
    let content_texture_root = common_assets;
    let game_texture_root = repo.join("assets/voxygen/texture");
    for path in &png_files {
        png_count += 1;
        let name = path.to_string_lossy().to_lowercase();
        if name.contains("placeholder") {
            placeholder_textures += 1;
            errors.push(format!("placeholder texture name: {}", path.display()));
            continue;
        }
        let is_content_texture = path.starts_with(&content_texture_root)
            || path.starts_with(&game_texture_root);
        if is_content_texture
            && let Some((w, h)) = png_size(path)
            && (w < 16 || h < 16)
        {
            placeholder_textures += 1;
            errors.push(format!(
                "placeholder-size texture {} ({}x{})",
                path.display(),
                w,
                h
            ));
        }
    }

    eprintln!(
        "amalgam content validation: items={} recipe_refs={} missing_recipe_items={} \
         loot_tables={} loot_item_refs={} missing_loot_items={} mobs={} \
         wild_or_boss_without_loot={} missing_loot_tables={} common_pngs={} \
         placeholder_textures={} known_missing_items={}",
        items.len(),
        recipe_refs,
        missing_recipe_items,
        loot_files.len(),
        loot_item_refs,
        missing_loot_items,
        mob_count,
        mobs_without_loot,
        missing_loot_tables,
        png_count,
        placeholder_textures,
        known_missing.len()
    );
    for known in &known_missing {
        eprintln!("  KNOWN missing item reference (allowlisted): {known}");
    }
    for error in errors.iter().take(40) {
        eprintln!("  FAIL {error}");
    }
    assert!(
        errors.is_empty(),
        "content validation failed with {} errors (see output above)",
        errors.len()
    );
}
