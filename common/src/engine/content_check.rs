//! Data-driven content validation shared by the test and the check tool.
//!
//! [`run`] walks the asset trees and checks the registries that are easy to
//! verify without loading the full game:
//! - every `common.items.*` reference in a recipe must have an item file,
//! - every `common.items.*` reference in a loot table must have an item file,
//! - every loot table named by an entity must have a file, and wild mobs and
//!   bosses must name one,
//! - item, recipe, loot and entity RON files must not be empty,
//! - content textures must not be placeholders (name, invalid PNG or tiny size).
//!
//! Known content gaps owned by other chats live in [`KNOWN_MISSING_ITEMS`] so
//! they are reported as `known` and do not fail the check. Any new missing
//! reference is an error.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Recipe and crafting files that may reference `common.items.*` ids.
pub const RECIPE_FILES: &[&str] = &[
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

/// Missing item references that are accepted until the owning chat lands the
/// items. Keep this list short and delete entries as content arrives.
pub const KNOWN_MISSING_ITEMS: &[&str] = &[
    // Recipes in `recipe_book_manifest.ron` for block items not in the item
    // registry on this branch yet (block content is owned by another chat).
    "common.items.blocks.locker",
    "common.items.blocks.small_crate",
    "common.items.blocks.vault",
];

/// Counts collected during one run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckCounts {
    pub items: usize,
    pub recipe_files: usize,
    pub recipe_refs: usize,
    pub missing_recipe_items: usize,
    pub loot_tables: usize,
    pub loot_item_refs: usize,
    pub missing_loot_items: usize,
    pub mobs: usize,
    pub wild_or_boss_without_loot: usize,
    pub missing_loot_tables: usize,
    pub common_pngs: usize,
    pub placeholder_textures: usize,
    pub empty_files: usize,
    pub known_missing_items: usize,
}

/// Result of a content validation run.
#[derive(Clone, Debug, Default)]
pub struct CheckReport {
    pub counts: CheckCounts,
    pub errors: Vec<String>,
    pub known_missing: Vec<String>,
    pub warnings: Vec<String>,
}

impl CheckReport {
    pub fn ok(&self) -> bool { self.errors.is_empty() }
}

impl fmt::Display for CheckReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let c = &self.counts;
        write!(
            f,
            "amalgam content validation: items={} recipe_files={} recipe_refs={} \
             missing_recipe_items={} loot_tables={} loot_item_refs={} \
             missing_loot_items={} mobs={} wild_or_boss_without_loot={} \
             missing_loot_tables={} common_pngs={} placeholder_textures={} \
             empty_files={} known_missing_items={}",
            c.items,
            c.recipe_files,
            c.recipe_refs,
            c.missing_recipe_items,
            c.loot_tables,
            c.loot_item_refs,
            c.missing_loot_items,
            c.mobs,
            c.wild_or_boss_without_loot,
            c.missing_loot_tables,
            c.common_pngs,
            c.placeholder_textures,
            c.empty_files,
            c.known_missing_items
        )
    }
}

fn walk_ext(root: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_ext(&path, ext, out);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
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
pub fn strip_comments(text: &str) -> String {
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
pub fn item_refs(text: &str) -> BTreeSet<String> {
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

/// First `LootTable("...")` spec in uncommented text.
pub fn loot_ref(text: &str) -> Option<String> {
    let clean = strip_comments(text);
    let needle = "LootTable(\"";
    let start = clean.find(needle)? + needle.len();
    let rest = &clean[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// File path for a `common.loot_tables.*` spec under `root`.
pub fn loot_path(root: &Path, spec: &str) -> Option<PathBuf> {
    let rel = spec.strip_prefix("common.loot_tables.")?;
    if rel.is_empty()
        || rel.starts_with('.')
        || rel.ends_with('.')
        || rel.contains("..")
        || rel.contains('/')
        || rel.contains('\\')
    {
        return None;
    }
    Some(
        root.join("assets/common/loot_tables")
            .join(rel.replace('.', "/"))
            .with_extension("ron"),
    )
}

/// Width and height from a PNG header, or `None` when the bytes are not a PNG.
pub fn png_size(path: &Path) -> Option<(u32, u32)> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() < 24 || &bytes[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    Some((w, h))
}

fn is_empty_file(path: &Path) -> bool {
    fs::metadata(path).map(|m| m.len() == 0).unwrap_or(false)
}

fn rel_display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Validate the content under `root` (the repository root).
pub fn run(root: &Path) -> CheckReport {
    let mut report = CheckReport::default();
    let common_assets = root.join("assets/common");

    // 1) Item registry: every RON file under assets/common/items is an item.
    let mut item_files = Vec::new();
    walk_ext(&common_assets.join("items"), "ron", &mut item_files);
    let items: BTreeSet<String> = item_files
        .iter()
        .filter_map(|path| rel_asset_id(root, path, "common"))
        .collect();
    report.counts.items = items.len();
    if items.is_empty() {
        report
            .errors
            .push("item registry is empty (assets/common/items has no RON files)".to_string());
    }
    for path in &item_files {
        if is_empty_file(path) {
            report.counts.empty_files += 1;
            report
                .errors
                .push(format!("empty item file {}", rel_display(root, path)));
        }
    }

    // 2) Recipes: every recipe file must exist and only reference real items.
    for rel in RECIPE_FILES {
        let path = root.join(rel);
        let Ok(text) = fs::read_to_string(&path) else {
            report.errors.push(format!("recipe file missing: {rel}"));
            continue;
        };
        report.counts.recipe_files += 1;
        if is_empty_file(&path) {
            report.counts.empty_files += 1;
            report.errors.push(format!("empty recipe file {rel}"));
        }
        for item in item_refs(&text) {
            report.counts.recipe_refs += 1;
            if items.contains(&item) {
                continue;
            }
            if KNOWN_MISSING_ITEMS.contains(&item.as_str()) {
                report.known_missing.push(format!("{rel}: {item}"));
            } else {
                report.counts.missing_recipe_items += 1;
                report
                    .errors
                    .push(format!("recipe {rel} references missing item {item}"));
            }
        }
    }
    report.counts.known_missing_items = report.known_missing.len();

    // 3) Loot tables: every item reference must exist and files must not be empty.
    let mut loot_files = Vec::new();
    walk_ext(&common_assets.join("loot_tables"), "ron", &mut loot_files);
    report.counts.loot_tables = loot_files.len();
    for path in &loot_files {
        let Ok(text) = fs::read_to_string(path) else {
            report
                .errors
                .push(format!("could not read {}", rel_display(root, path)));
            continue;
        };
        if text.trim().is_empty() {
            report.counts.empty_files += 1;
            report
                .errors
                .push(format!("empty loot table {}", rel_display(root, path)));
        }
        let rel = rel_display(root, path);
        for item in item_refs(&text) {
            report.counts.loot_item_refs += 1;
            if !items.contains(&item) {
                report.counts.missing_loot_items += 1;
                report
                    .errors
                    .push(format!("loot table {rel} references missing item {item}"));
            }
        }
    }

    // 4) Mob entities: loot table file must exist; wild mobs/bosses need one.
    let mut entity_files = Vec::new();
    walk_ext(&common_assets.join("entity"), "ron", &mut entity_files);
    for path in &entity_files {
        let Ok(text) = fs::read_to_string(path) else {
            report
                .errors
                .push(format!("could not read {}", rel_display(root, path)));
            continue;
        };
        let rel_path = rel_display(root, path);
        report.counts.mobs += 1;
        if text.trim().is_empty() {
            report.counts.empty_files += 1;
            report.errors.push(format!("empty entity file {rel_path}"));
        }
        match loot_ref(&text) {
            Some(spec) => match loot_path(root, &spec) {
                Some(loot_file) if loot_file.is_file() => {}
                Some(loot_file) => {
                    report.counts.missing_loot_tables += 1;
                    report.errors.push(format!(
                        "mob {rel_path} references missing loot table {spec} ({})",
                        loot_file.display()
                    ));
                }
                None => {
                    report.counts.missing_loot_tables += 1;
                    report.errors.push(format!(
                        "mob {rel_path} references loot table outside common.loot_tables: {spec}"
                    ));
                }
            },
            None => {
                let needs_loot = rel_path.contains("/wild/") || rel_path.contains("/bosses/");
                if needs_loot {
                    report.counts.wild_or_boss_without_loot += 1;
                    report
                        .errors
                        .push(format!("wild mob or boss {rel_path} has no drop table"));
                }
            }
        }
    }

    // 5) Placeholder textures: names containing "placeholder" anywhere in
    // assets, invalid PNGs, or content/game PNGs smaller than 16x16 pixels.
    let mut png_files = Vec::new();
    walk_ext(&root.join("assets"), "png", &mut png_files);
    let content_texture_root = common_assets.clone();
    let game_texture_root = root.join("assets/voxygen/texture");
    for path in &png_files {
        let name = path.to_string_lossy().to_lowercase();
        if name.contains("placeholder") {
            report.counts.placeholder_textures += 1;
            report
                .errors
                .push(format!("placeholder texture name: {}", rel_display(root, path)));
            continue;
        }
        let is_content_texture =
            path.starts_with(&content_texture_root) || path.starts_with(&game_texture_root);
        if !is_content_texture {
            continue;
        }
        report.counts.common_pngs += 1;
        match png_size(path) {
            None => {
                report.counts.placeholder_textures += 1;
                report.errors.push(format!(
                    "invalid PNG texture {} (bad header or unreadable)",
                    rel_display(root, path)
                ));
            }
            Some((w, h)) if w < 16 || h < 16 => {
                report.counts.placeholder_textures += 1;
                report.errors.push(format!(
                    "placeholder-size texture {} ({}x{})",
                    rel_display(root, path),
                    w,
                    h
                ));
            }
            Some(_) => {}
        }
    }

    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_are_stripped_but_strings_kept() {
        let text = r#"
            // "common.items.fake"
            /* "common.items.also_fake" */
            name: "common.items.real",
        "#;
        let refs = item_refs(text);
        assert_eq!(
            refs.into_iter().collect::<Vec<_>>(),
            vec!["common.items.real".to_string()]
        );
    }

    #[test]
    fn escaped_quote_in_string_does_not_open_comment() {
        let text = r#""a \" // not a comment" "common.items.x""#;
        assert!(item_refs(text).contains("common.items.x"));
    }

    #[test]
    fn loot_ref_and_path_work() {
        assert_eq!(
            loot_ref("LootTable(\"common.loot_tables.wild.fox\")").as_deref(),
            Some("common.loot_tables.wild.fox")
        );
        let root = Path::new("/repo");
        assert_eq!(
            loot_path(root, "common.loot_tables.wild.fox").unwrap(),
            root.join("assets/common/loot_tables/wild/fox.ron")
        );
        assert!(loot_path(root, "common.other.x").is_none());
        assert!(loot_path(root, "common.loot_tables..").is_none());
    }

    #[test]
    fn strip_comments_handles_unclosed_block() {
        let text = "a /* unclosed \"common.items.x\"";
        assert_eq!(strip_comments(text), "a ");
    }
}
