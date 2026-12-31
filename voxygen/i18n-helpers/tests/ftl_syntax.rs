//! Parses the locale files that carry the Amalgam account notice and the
//! Seamcraft text, and every other Fluent file in the locale tree.
//!
//! The client loads these files with Fluent at runtime. This test parses them
//! with the Fluent syntax parser, so a syntax error fails CI instead of the
//! game.

use fluent_syntax::ast::{Attribute, Entry, Message, Pattern, PatternElement, Term};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

const PRIORITY_FILES: &[(&str, &str)] = &[
    (
        "de",
        include_str!("../../../assets/voxygen/i18n/de/main.ftl"),
    ),
    (
        "en",
        include_str!("../../../assets/voxygen/i18n/en/main.ftl"),
    ),
    (
        "es",
        include_str!("../../../assets/voxygen/i18n/es/main.ftl"),
    ),
    (
        "fr",
        include_str!("../../../assets/voxygen/i18n/fr/main.ftl"),
    ),
    (
        "pt-BR",
        include_str!("../../../assets/voxygen/i18n/pt-BR/main.ftl"),
    ),
    (
        "ru",
        include_str!("../../../assets/voxygen/i18n/ru/main.ftl"),
    ),
];

fn plain_text(pattern: Option<&Pattern<&str>>) -> String {
    pattern
        .map(|pattern| {
            pattern
                .elements
                .iter()
                .filter_map(|element| match element {
                    PatternElement::TextElement { value } => Some(*value),
                    _ => None,
                })
                .collect::<String>()
        })
        .unwrap_or_default()
}

fn attribute_text(attributes: &[Attribute<&str>], name: &str) -> Option<String> {
    attributes
        .iter()
        .find(|attribute| attribute.id.name == name)
        .map(|attribute| plain_text(Some(&attribute.value)))
}

#[test]
fn priority_locale_main_files_parse_and_define_amalgam_texts() {
    for (locale, source) in PRIORITY_FILES {
        let resource = fluent_syntax::parser::parse(*source)
            .unwrap_or_else(|(_resource, errors)| panic!("{locale}/main.ftl: {errors:?}"));

        let mut notice = None;
        let mut login = None;
        let mut tip = None;
        let mut has_junk = false;
        for entry in &resource.body {
            match entry {
                Entry::Message(Message { id, value, .. }) if id.name == "main-notice" => {
                    notice = Some(plain_text(value.as_ref()));
                },
                Entry::Message(Message { id, value, .. }) if id.name == "main-login_process" => {
                    login = Some(plain_text(value.as_ref()));
                },
                Entry::Message(Message { id, attributes, .. }) if id.name == "loading-tips" => {
                    tip = attribute_text(attributes, "a14");
                },
                Entry::Term(Term { id, attributes, .. }) if id.name == "loading-tips" => {
                    tip = attribute_text(attributes, "a14");
                },
                Entry::Junk { .. } => has_junk = true,
                _ => {},
            }
        }

        assert!(!has_junk, "{locale}/main.ftl contains unparsed junk");
        let notice = notice.unwrap_or_else(|| panic!("{locale}: main-notice missing"));
        assert!(
            notice.contains("Amalgam"),
            "{locale}: main-notice does not name Amalgam"
        );
        let login = login.unwrap_or_else(|| panic!("{locale}: main-login_process missing"));
        assert!(
            login.contains("/account/"),
            "{locale}: main-login_process has no account URL"
        );
        let tip = tip.unwrap_or_else(|| panic!("{locale}: loading-tips.a14 missing"));
        assert!(
            tip.contains("Amalgam"),
            "{locale}: loading-tips.a14 does not name Amalgam"
        );
    }
}
const SEAMCRAFT_KEYS: &[&str] = &[
    "hud-crafting-tabs-seamcraft",
    "hud-crafting-seamcraft-title",
    "hud-crafting-seamcraft-desc",
    "hud-crafting-seamcraft-first",
    "hud-crafting-seamcraft-first-hint",
    "hud-crafting-seamcraft-second",
    "hud-crafting-seamcraft-second-hint",
    "hud-crafting-seamcraft-first-trait",
    "hud-crafting-seamcraft-second-trait",
    "hud-crafting-seamcraft-temper",
    "hud-crafting-seamcraft-stable",
    "hud-crafting-seamcraft-overcharged",
    "hud-crafting-seamcraft-place-items",
    "hud-crafting-seamcraft-choose-trait",
    "hud-crafting-seamcraft-different-items",
    "hud-crafting-seamcraft-inventory-only",
    "hud-crafting-seamcraft-needs-anvil",
    "hud-crafting-seamcraft-fuse",
    "hud-crafting-seamcraft-trait-keen",
    "hud-crafting-seamcraft-trait-relentless",
    "hud-crafting-seamcraft-trait-emberbound",
    "hud-crafting-seamcraft-trait-tidetouched",
    "hud-crafting-seamcraft-trait-stonewrought",
    "hud-crafting-seamcraft-trait-stormcalled",
    "hud-crafting-seamcraft-trait-keen-desc",
    "hud-crafting-seamcraft-trait-relentless-desc",
    "hud-crafting-seamcraft-trait-emberbound-desc",
    "hud-crafting-seamcraft-trait-tidetouched-desc",
    "hud-crafting-seamcraft-trait-stonewrought-desc",
    "hud-crafting-seamcraft-trait-stormcalled-desc",
    "hud-crafting-seamcraft-tradeoff-keen",
    "hud-crafting-seamcraft-tradeoff-relentless",
    "hud-crafting-seamcraft-tradeoff-emberbound",
    "hud-crafting-seamcraft-tradeoff-tidetouched",
    "hud-crafting-seamcraft-tradeoff-stonewrought",
    "hud-crafting-seamcraft-tradeoff-stormcalled",
    "hud-crafting-seamcraft-tradeoff-overcharge",
    "hud-crafting-seamcraft-tradeoff-line",
    "hud-crafting-seamcraft-error-trait-not-on-first",
    "hud-crafting-seamcraft-error-trait-not-on-second",
    "hud-crafting-seamcraft-error-duplicate",
    "hud-crafting-seamcraft-error-conflicting",
    "hud-crafting-seamcraft-tooltip-traits",
    "hud-crafting-seamcraft-tooltip-hint",
    "hud-crafting-seamforge",
    "hud-crafting-seamcraft-trait-brutal",
    "hud-crafting-seamcraft-trait-deft",
    "hud-crafting-seamcraft-trait-vigilant",
    "hud-crafting-seamcraft-trait-duelist",
    "hud-crafting-seamcraft-trait-frostbound",
    "hud-crafting-seamcraft-trait-venombound",
    "hud-crafting-seamcraft-trait-tempestbound",
    "hud-crafting-seamcraft-trait-verdant",
    "hud-crafting-seamcraft-trait-wildheart",
    "hud-crafting-seamcraft-trait-runebound",
    "hud-crafting-seamcraft-trait-hollowbound",
    "hud-crafting-seamcraft-trait-seamweaver",
    "hud-crafting-seamcraft-trait-brutal-desc",
    "hud-crafting-seamcraft-trait-deft-desc",
    "hud-crafting-seamcraft-trait-vigilant-desc",
    "hud-crafting-seamcraft-trait-duelist-desc",
    "hud-crafting-seamcraft-trait-frostbound-desc",
    "hud-crafting-seamcraft-trait-venombound-desc",
    "hud-crafting-seamcraft-trait-tempestbound-desc",
    "hud-crafting-seamcraft-trait-verdant-desc",
    "hud-crafting-seamcraft-trait-wildheart-desc",
    "hud-crafting-seamcraft-trait-runebound-desc",
    "hud-crafting-seamcraft-trait-hollowbound-desc",
    "hud-crafting-seamcraft-trait-seamweaver-desc",
    "hud-crafting-seamcraft-tradeoff-poise-damage",
    "hud-crafting-seamcraft-tradeoff-charge-move-speed",
    "hud-crafting-seamcraft-tradeoff-max-energy",
    "hud-crafting-seamcraft-tradeoff-energy-regen",
    "hud-crafting-seamcraft-tradeoff-attack-speed",
    "hud-crafting-seamcraft-tradeoff-max-health",
    "hud-crafting-seamcraft-tradeoff-durability-drain",
    "hud-crafting-seamcraft-tradeoff-move-speed",
    "hud-crafting-seamcraft-tradeoff-jump",
    "hud-crafting-seamcraft-tradeoff-energy-efficiency",
    "hud-crafting-seamcraft-tradeoff-recovery-speed",
    "hud-crafting-seamcraft-rejected-no-station",
    "hud-crafting-seamcraft-rejected-same-item",
    "hud-crafting-seamcraft-rejected-missing-item",
    "hud-crafting-seamcraft-rejected-already-seamed",
    "hud-crafting-seamcraft-rejected-stacked",
    "hud-crafting-seamcraft-rejected-trait-not-on-item",
    "hud-crafting-seamcraft-rejected-duplicate",
    "hud-crafting-seamcraft-rejected-conflict",
];

const BLOCK_ITEM_KEYS: &[&str] = &[
    "common-items-blocks-earth",
    "common-items-blocks-grass",
    "common-items-blocks-sand",
    "common-items-blocks-seamforge",
    "common-items-blocks-stone",
    "common-items-blocks-wood",
];

fn i18n_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/voxygen/i18n")
}

fn collect_ftl_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("{}: {error}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .collect::<Vec<_>>();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_ftl_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "ftl") {
            out.push(path);
        }
    }
}

/// Parse one Fluent file and return its message IDs. Panics on bad syntax or
/// unparsed junk.
fn parse_file_ids(path: &Path) -> Vec<String> {
    let source =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let resource = fluent_syntax::parser::parse(source.as_str())
        .unwrap_or_else(|(_, errors)| panic!("{}: {errors:?}", path.display()));
    if resource
        .body
        .iter()
        .any(|entry| matches!(entry, Entry::Junk { .. }))
    {
        panic!("{} contains unparsed junk", path.display());
    }
    resource
        .body
        .iter()
        .filter_map(|entry| match entry {
            Entry::Message(message) => Some(message.id.name.to_owned()),
            _ => None,
        })
        .collect()
}

#[test]
fn all_locale_ftl_files_parse() {
    let root = i18n_root();
    let mut files = Vec::new();
    collect_ftl_files(&root, &mut files);
    assert!(
        files.len() > 100,
        "expected the full locale tree under {}, found {} files",
        root.display(),
        files.len()
    );
    for path in files {
        parse_file_ids(&path);
    }
}

#[test]
fn every_locale_defines_seamcraft_text() {
    let root = i18n_root();
    let mut locales = fs::read_dir(&root)
        .unwrap_or_else(|error| panic!("{}: {error}", root.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect::<Vec<_>>();
    locales.sort();
    assert!(
        locales.len() >= 30,
        "expected at least 30 locales, found {}",
        locales.len()
    );
    let mut checked = 0;
    for locale in locales {
        let path = locale.join("hud").join("crafting.ftl");
        // Some locale folders only carry a subset of the UI files.
        if !path.is_file() {
            continue;
        }
        checked += 1;
        let ids = parse_file_ids(&path).into_iter().collect::<HashSet<_>>();
        for key in SEAMCRAFT_KEYS {
            assert!(
                ids.contains(*key),
                "{}: missing Seamcraft key {key}",
                path.display()
            );
        }
    }
    assert!(
        checked >= 30,
        "expected at least 30 locale crafting files, checked {checked}"
    );
}

#[test]
fn english_resolves_all_seamcraft_and_block_item_keys() {
    let root = i18n_root();
    let crafting_path = root.join("en").join("hud").join("crafting.ftl");
    let crafting_ids = parse_file_ids(&crafting_path)
        .into_iter()
        .collect::<HashSet<_>>();
    for key in SEAMCRAFT_KEYS {
        assert!(
            crafting_ids.contains(*key),
            "en/hud/crafting.ftl is missing Seamcraft key {key}"
        );
    }

    let items_path = root
        .join("en")
        .join("item")
        .join("items")
        .join("internal.ftl");
    let item_ids = parse_file_ids(&items_path)
        .into_iter()
        .collect::<HashSet<_>>();
    for key in BLOCK_ITEM_KEYS {
        assert!(
            item_ids.contains(*key),
            "en/item/items/internal.ftl is missing block item key {key}"
        );
    }
}
