//! Completeness check for realm mob and realm item art.
//!
//! It fails if any realm mob has no model, texture or animation set, or if any
//! realm ore, bar, weapon, tool, armour piece, trinket or node item has no
//! item definition, icon, held model (weapons and tools), tooltip text or
//! locale stopgap. It also checks the damage type effects and node pickup
//! effect.

use std::fs;
use std::path::PathBuf;
use veloren_common::bosses::REALMS;
use veloren_common::comp::inventory::item::tool::ToolKind;
use veloren_common::realm_content::{REALM_ORES, REALM_WEAPONS};

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(rel)
}

fn repo_read(rel: &str) -> Option<String> {
    fs::read_to_string(repo_path(rel)).ok()
}

fn entry_for<'a>(text: &'a str, id: &str) -> Option<&'a str> {
    let needle = format!("id: \"{id}\"");
    let start = text.find(&needle)?;
    let entry_start = text[..start].rfind("    (").unwrap_or(start);
    let rest = &text[entry_start..];
    let end = rest.find("    ),").map(|i| i + 6).unwrap_or(rest.len());
    Some(&rest[..end])
}

fn field(entry: &str, name: &str) -> Option<String> {
    let needle = format!("{name}: \"");
    let start = entry.find(&needle)? + needle.len();
    let rest = &entry[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn vox_is_valid(rel: &str) -> bool {
    fs::read(repo_path(rel))
        .map(|bytes| bytes.starts_with(b"VOX "))
        .unwrap_or(false)
}

fn png_is_valid(rel: &str) -> bool {
    fs::read(repo_path(rel))
        .map(|bytes| bytes.starts_with(b"\x89PNG\r\n\x1a\n"))
        .unwrap_or(false)
}

struct Report {
    passed: usize,
    failed: usize,
    errors: Vec<String>,
}

impl Report {
    fn check(&mut self, ok: bool, label: &str, error: String) {
        if ok {
            self.passed += 1;
        } else {
            self.failed += 1;
            if self.errors.len() < 40 {
                self.errors.push(format!("{label}: {error}"));
            }
        }
    }

    fn finish(self) -> Report {
        eprintln!(
            "realm art completeness: {} passed / {} failed (total {})",
            self.passed,
            self.failed,
            self.passed + self.failed
        );
        for error in &self.errors {
            eprintln!("  MISSING {error}");
        }
        self
    }
}

fn realm_id_for_const(const_name: &str) -> Option<&'static str> {
    let key = format!("crate::realm_content::{const_name}");
    let bosses = repo_read("common/src/bosses.rs")?;
    let pos = bosses.find(&key)?;
    let before = &bosses[..pos];
    let realm_pos = before.rfind("    RealmDef {")?;
    let block = &bosses[realm_pos..pos];
    let id_start = block.find("id: \"")? + 5;
    let rest = &block[id_start..];
    let end = rest.find('"')?;
    let id = rest[..end].to_string();
    // Leak only a tiny fixed set of realm ids for the test process.
    Some(Box::leak(id.into_boxed_str()))
}

#[test]
fn realm_art_completeness() {
    let mob_manifest = repo_read("assets/common/realm_art/mob_art.ron").unwrap_or_default();
    let item_manifest = repo_read("assets/common/realm_art/item_art.ron").unwrap_or_default();
    let effects = repo_read("assets/common/realm_art/effects.ron").unwrap_or_default();
    let image_manifest = repo_read("assets/voxygen/item_image_manifest.ron").unwrap_or_default();
    let i18n_manifest = repo_read("assets/common/item_i18n_manifest.ron").unwrap_or_default();

    let mut report = Report {
        passed: 0,
        failed: 0,
        errors: Vec::new(),
    };

    // ---- 200 realm mobs: model, own texture, shared realm family, animations.
    let mut realm_families = std::collections::HashMap::new();
    let mut all_families = std::collections::HashSet::new();
    let mut mob_count = 0;
    for realm in REALMS {
        for mob in realm.mobs {
            mob_count += 1;
            let entry = entry_for(&mob_manifest, mob.id);
            let mut errors = Vec::new();
            if let Some(entry) = entry {
                let model = field(entry, "model").unwrap_or_default();
                let texture = field(entry, "texture").unwrap_or_default();
                let family = field(entry, "family").unwrap_or_default();
                let anim = field(entry, "animation").unwrap_or_default();
                if model.is_empty() || !vox_is_valid(&model) {
                    errors.push(format!("model missing/invalid ({model})"));
                }
                if texture.is_empty() || !png_is_valid(&texture) {
                    errors.push(format!("texture missing/invalid ({texture})"));
                }
                if family.is_empty() || anim.is_empty() || !repo_path(&anim).exists() {
                    errors.push(format!("animation set missing ({family}/{anim})"));
                } else if let Some(anim_text) = repo_read(&anim) {
                    for clip in ["idle", "walk", "attack", "death"] {
                        if !anim_text.contains(&format!("clip: \"{clip}\"")) {
                            errors.push(format!("animation {family} missing clip {clip}"));
                        }
                    }
                }
                if !family.is_empty() {
                    if let Some(prev) = realm_families.insert(realm.id, family.clone()) {
                        if prev != family {
                            errors.push(format!(
                                "realm {} mixes families {prev} and {family}",
                                realm.id
                            ));
                        }
                    }
                    all_families.insert(family);
                }
                if field(entry, "realm").as_deref() != Some(realm.id) {
                    errors.push(format!("realm mismatch (expected {})", realm.id));
                }
            } else {
                errors.push("missing mob_art.ron entry".to_string());
            }
            report.check(
                errors.is_empty(),
                &format!("mob {}", mob.id),
                errors.join("; "),
            );
        }
    }
    assert_eq!(mob_count, 200, "expected 200 realm mobs");
    assert_eq!(
        all_families.len(),
        REALMS.len(),
        "each realm needs its own look family"
    );

    // ---- Realm items: ores, bars, weapons, tools, armour, trinkets, nodes.
    let mut items: Vec<(String, String, String, String, String, String, bool, Option<String>)> =
        Vec::new();
    // (id, category, file, name, desc, i18n_key, needs_held, held_spec)
    let locales: Vec<String> = fs::read_dir(repo_path("assets/voxygen/i18n"))
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(locales.len(), 43, "expected 43 locales");

    for ore in REALM_ORES {
        items.push((
            format!("common.items.realm.ores.{}", ore.id),
            "ore".to_string(),
            format!("assets/common/items/realm/ores/{}.ron", ore.id),
            ore.name.to_string(),
            ore.description.to_string(),
            format!("common-items-realm-ore-{}", ore.id),
            false,
            None,
        ));
        let bar_id = format!("{}_bar", ore.id);
        items.push((
            format!("common.items.realm.bars.{bar_id}"),
            "bar".to_string(),
            format!("assets/common/items/realm/bars/{bar_id}.ron"),
            format!("{} Bar", ore.name),
            format!("A refined bar of {}.", ore.name),
            format!("common-items-realm-bar-{bar_id}"),
            false,
            None,
        ));
    }
    for weapon in REALM_WEAPONS {
        let is_tool = matches!(
            weapon.kind,
            ToolKind::Pick | ToolKind::Shovel | ToolKind::Farming
        );
        let (category, folder) = if is_tool {
            ("tool", "tools")
        } else {
            ("weapon", "weapons")
        };
        items.push((
            format!("common.items.realm.{folder}.{}", weapon.id),
            category.to_string(),
            format!("assets/common/items/realm/{folder}/{}.ron", weapon.id),
            weapon.name.to_string(),
            weapon.description.to_string(),
            format!("common-items-realm-{category}-{}", weapon.id),
            true,
            None,
        ));
    }
    for realm in REALMS {
        let realm_name = realm.id;
        for (piece, label, file_suffix) in [
            ("Head", "Helm", "head"),
            ("Chest", "Cuirass", "chest"),
            ("Shoulder", "Pauldrons", "shoulders"),
            ("Hand", "Gauntlets", "hands"),
            ("Pants", "Greaves", "pants"),
            ("Foot", "Sabatons", "feet"),
        ] {
            let _ = piece;
            let id = format!("{realm_name}_{file_suffix}");
            let name = format!(
                "{} {}",
                match realm_name {
                    "hearthwake_reach" => "Hearthwake Reach",
                    "cinderfall_marches" => "Cinderfall Marches",
                    "broken_throne" => "The Broken Throne",
                    "new_dawn" => "The New Dawn",
                    "drowned_meridian" => "Drowned Meridian",
                    "stormfall_crags" => "Stormfall Crags",
                    "frostmere_expanse" => "Frostmere Expanse",
                    "emberwaste_caldera" => "Emberwaste Caldera",
                    "starfall_steppe" => "Starfall Steppe",
                    _ => "The Unmade",
                },
                label
            );
            items.push((
                format!("common.items.realm.armor.{id}"),
                "armor".to_string(),
                format!("assets/common/items/realm/armor/{id}.ron"),
                name.clone(),
                format!("{name} forged for the defenders of {}.", match realm_name {
                    "hearthwake_reach" => "Hearthwake Reach",
                    "cinderfall_marches" => "Cinderfall Marches",
                    "broken_throne" => "The Broken Throne",
                    "new_dawn" => "The New Dawn",
                    "drowned_meridian" => "Drowned Meridian",
                    "stormfall_crags" => "Stormfall Crags",
                    "frostmere_expanse" => "Frostmere Expanse",
                    "emberwaste_caldera" => "Emberwaste Caldera",
                    "starfall_steppe" => "Starfall Steppe",
                    _ => "The Unmade",
                }),
                format!("common-items-realm-armor-{id}"),
                false,
                None,
            ));
        }
        for (suffix, label) in [
            ("ring", "Band"),
            ("neck", "Amulet"),
            ("back", "Cloak"),
        ] {
            let id = format!("{realm_name}_{suffix}");
            let name = format!(
                "{} {}",
                match realm_name {
                    "hearthwake_reach" => "Hearthwake Reach",
                    "cinderfall_marches" => "Cinderfall Marches",
                    "broken_throne" => "The Broken Throne",
                    "new_dawn" => "The New Dawn",
                    "drowned_meridian" => "Drowned Meridian",
                    "stormfall_crags" => "Stormfall Crags",
                    "frostmere_expanse" => "Frostmere Expanse",
                    "emberwaste_caldera" => "Emberwaste Caldera",
                    "starfall_steppe" => "Starfall Steppe",
                    _ => "The Unmade",
                },
                label
            );
            items.push((
                format!("common.items.realm.trinkets.{id}"),
                "trinket".to_string(),
                format!("assets/common/items/realm/trinkets/{id}.ron"),
                name.clone(),
                format!("{name} carrying the old power of {}.", match realm_name {
                    "hearthwake_reach" => "Hearthwake Reach",
                    "cinderfall_marches" => "Cinderfall Marches",
                    "broken_throne" => "The Broken Throne",
                    "new_dawn" => "The New Dawn",
                    "drowned_meridian" => "Drowned Meridian",
                    "stormfall_crags" => "Stormfall Crags",
                    "frostmere_expanse" => "Frostmere Expanse",
                    "emberwaste_caldera" => "Emberwaste Caldera",
                    "starfall_steppe" => "Starfall Steppe",
                    _ => "The Unmade",
                }),
                format!("common-items-realm-trinket-{id}"),
                false,
                None,
            ));
        }
        let node_id = format!("{realm_name}_node");
        let node_name = format!(
            "{} Crystal Node",
            match realm_name {
                "hearthwake_reach" => "Hearthwake Reach",
                "cinderfall_marches" => "Cinderfall Marches",
                "broken_throne" => "The Broken Throne",
                "new_dawn" => "The New Dawn",
                "drowned_meridian" => "Drowned Meridian",
                "stormfall_crags" => "Stormfall Crags",
                "frostmere_expanse" => "Frostmere Expanse",
                "emberwaste_caldera" => "Emberwaste Caldera",
                "starfall_steppe" => "Starfall Steppe",
                _ => "The Unmade",
            }
        );
        items.push((
            format!("common.items.realm.nodes.{node_id}"),
            "node".to_string(),
            format!("assets/common/items/realm/nodes/{node_id}.ron"),
            node_name.clone(),
            format!("A glowing crystal node of {}. Mine it with a pick.", match realm_name {
                "hearthwake_reach" => "Hearthwake Reach",
                "cinderfall_marches" => "Cinderfall Marches",
                "broken_throne" => "The Broken Throne",
                "new_dawn" => "The New Dawn",
                "drowned_meridian" => "Drowned Meridian",
                "stormfall_crags" => "Stormfall Crags",
                "frostmere_expanse" => "Frostmere Expanse",
                "emberwaste_caldera" => "Emberwaste Caldera",
                "starfall_steppe" => "Starfall Steppe",
                _ => "The Unmade",
            }),
            format!("common-items-realm-node-{node_id}"),
            false,
            None,
        ));
    }

    // Load each locale's new FTL file once.
    let mut locale_texts = Vec::new();
    for locale in &locales {
        let rel = format!("assets/voxygen/i18n/{locale}/item/items/realm_art.ftl");
        locale_texts.push((locale.clone(), repo_read(&rel).unwrap_or_default()));
    }

    for (id, category, file, name, desc, key, needs_held, _) in &items {
        let entry = entry_for(&item_manifest, id);
        let mut errors = Vec::new();
        if !repo_path(file).exists() {
            errors.push(format!("missing item file {file}"));
        } else if let Some(text) = repo_read(file) {
            if !text.contains("ItemDef(") || !text.contains(&format!("legacy_name: \"{name}\"")) {
                errors.push("item definition malformed or wrong name".to_string());
            }
        }
        if let Some(entry) = entry {
            if field(entry, "category").as_deref() != Some(category.as_str()) {
                errors.push(format!("category mismatch (expected {category})"));
            }
            let icon = field(entry, "icon").unwrap_or_default();
            if icon.is_empty() || !vox_is_valid(&icon) {
                errors.push(format!("icon missing/invalid ({icon})"));
            }
            if *needs_held {
                let held = entry
                    .split("held: Some(\"") 
                    .nth(1)
                    .and_then(|rest| rest.split('"').next())
                    .unwrap_or_default()
                    .to_string();
                if held.is_empty() || !vox_is_valid(&held) {
                    errors.push(format!("held model missing/invalid ({held})"));
                }
            }
            if field(entry, "name").as_deref() != Some(name.as_str()) {
                errors.push("manifest name mismatch".to_string());
            }
            if field(entry, "desc").as_deref() != Some(desc.as_str()) {
                errors.push("manifest desc mismatch".to_string());
            }
        } else {
            errors.push("missing item_art.ron entry".to_string());
        }
        // Item icon manifest entry points at a real VOX.
        let icon_needle = format!("Simple(\"{id}\"): VoxTrans(");
        if !image_manifest.contains(&icon_needle) {
            errors.push("missing item_image_manifest entry".to_string());
        }
        // Localization manifest entry and all 43 locale stopgap files.
        let i18n_needle = format!("Simple(\"{id}\")");
        if !i18n_manifest.contains(&i18n_needle) || !i18n_manifest.contains(&format!("\"{key}\"")) {
            errors.push("missing item_i18n_manifest entry".to_string());
        }
        for (locale, text) in &locale_texts {
            if !text.contains(&format!("{key} = {name}\n    .desc = {desc}\n")) {
                errors.push(format!("locale {locale} missing name/desc for {key}"));
                break;
            }
        }
        report.check(errors.is_empty(), &format!("item {id}"), errors.join("; "));
    }

    // Held weapon/tool manifest integration.
    let held_manifest = repo_read("assets/voxygen/voxel/biped_weapon_manifest.ron").unwrap_or_default();
    for (id, _, _, _, _, _, needs_held, _) in &items {
        if *needs_held {
            let has_held = held_manifest.contains(&format!("Tool(\"{id}\")"));
            report.check(
                has_held,
                &format!("held {id}"),
                "missing biped_weapon_manifest Tool entry".to_string(),
            );
        }
    }

    // Damage type hit/death effects and node pickup effect.
    for damage in ["physical", "fire", "frost", "poison", "arcane"] {
        for kind in ["hit", "death"] {
            let key = format!("{kind}.{damage}");
            let entry_needle = format!("\"{key}\": (");
            let mut errors = Vec::new();
            if let Some(start) = effects.find(&entry_needle) {
                let rest = &effects[start + entry_needle.len()..];
                let end = rest.find("    ),").map(|i| i + 6).unwrap_or(rest.len());
                let block = &rest[..end];
                if let Some(model) = field(block, "model") {
                    if !vox_is_valid(&model) {
                        errors.push(format!("effect model invalid {model}"));
                    }
                } else {
                    errors.push("effect model missing".to_string());
                }
                if !block.contains("frames:") || !block.contains("particles:") {
                    errors.push("effect timeline missing".to_string());
                }
            } else {
                errors.push("missing effects.ron entry".to_string());
            }
            report.check(errors.is_empty(), &format!("effect {key}"), errors.join("; "));
        }
    }
    {
        let key = "pickup.node";
        let entry_needle = format!("\"{key}\": (");
        let mut errors = Vec::new();
        if let Some(start) = effects.find(&entry_needle) {
            let rest = &effects[start + entry_needle.len()..];
            let end = rest.find("    ),").map(|i| i + 6).unwrap_or(rest.len());
            let block = &rest[..end];
            if let Some(model) = field(block, "model") {
                if !vox_is_valid(&model) {
                    errors.push(format!("pickup model invalid {model}"));
                }
            } else {
                errors.push("pickup model missing".to_string());
            }
            if !block.contains("frames:") || !block.contains("particles:") {
                errors.push("pickup timeline missing".to_string());
            }
        } else {
            errors.push("missing effects.ron entry".to_string());
        }
        report.check(errors.is_empty(), "effect pickup.node", errors.join("; "));
    }

    let report = report.finish();
    assert_eq!(
        report.failed, 0,
        "realm art is incomplete: {} passed / {} failed",
        report.passed, report.failed
    );
}
