//! Localization fallback test. It reads the English text files and the other
//! locale folders from the repo assets and fails when a needed text key is
//! missing.

use veloren_common::engine::i18n::{REQUIRED_UI_KEYS, fallback_chain, ftl_keys, resolve};
use hashbrown::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

fn i18n_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/voxygen/i18n")
}

fn collect_ftl(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_ftl(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("ftl") {
            out.push(path);
        }
    }
}

fn keys_for_lang(dir: &Path) -> HashSet<String> {
    let mut files = Vec::new();
    collect_ftl(dir, &mut files);
    let mut keys = HashSet::new();
    for file in files {
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        for key in ftl_keys(&text) {
            keys.insert(key);
        }
    }
    keys
}

#[test]
fn english_has_all_required_keys() {
    let en = keys_for_lang(&i18n_dir().join("en"));
    assert!(!en.is_empty(), "English text files were not found");
    let missing: Vec<&str> = REQUIRED_UI_KEYS
        .iter()
        .copied()
        .filter(|k| !en.contains(*k))
        .collect();
    assert!(
        missing.is_empty(),
        "missing English text keys: {missing:?}"
    );
}

#[test]
fn keys_used_by_mods_panel_exist_in_english() {
    // Every text key written in the mods panel code must have English text.
    // If a new label is added to the code without English text, this fails.
    let en = keys_for_lang(&i18n_dir().join("en"));
    let panel = Path::new(env!("CARGO_MANIFEST_DIR")).join("../voxygen/src/hud/mods_panel.rs");
    let source = fs::read_to_string(&panel).expect("read mods_panel.rs");
    let mut used = HashSet::new();
    let mut rest = source.as_str();
    while let Some(start) = rest.find("\"hud-mods-") {
        rest = &rest[start + 1..];
        if let Some(end) = rest.find('"') {
            used.insert(rest[..end].to_string());
            rest = &rest[end..];
        }
    }
    assert!(!used.is_empty(), "no hud-mods keys found in mods_panel.rs");
    let mut missing: Vec<String> = used.into_iter().filter(|k| !en.contains(k)).collect();
    missing.sort();
    assert!(missing.is_empty(), "missing English text keys: {missing:?}");
}

#[test]
fn missing_key_detector_reports_a_dropped_key() {
    let en = keys_for_lang(&i18n_dir().join("en"));
    let reference: Vec<String> = REQUIRED_UI_KEYS.iter().map(|s| s.to_string()).collect();
    // No key missing from English right now.
    let missing = veloren_common::engine::i18n::missing_keys("en", &reference, |_, k| en.contains(k));
    assert!(missing.is_empty(), "missing: {missing:?}");
    // Drop one key and the detector must report exactly that key.
    let dropped = "hud-mods-close";
    let missing = veloren_common::engine::i18n::missing_keys("en", &reference, |_, k| {
        k != dropped && en.contains(k)
    });
    assert_eq!(missing, vec![dropped.to_string()]);
}

#[test]
fn locale_text_that_english_lacks_falls_back_to_the_key() {
    // Some old locales have keys that English does not have. Those keys must
    // never resolve to an empty label: they resolve to the key itself.
    let root = i18n_dir();
    let en = keys_for_lang(&root.join("en"));
    let mut checked = 0;
    let entries = fs::read_dir(&root).expect("read i18n folder");
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let lang = entry.file_name().to_string_lossy().to_string();
        if lang == "en" {
            continue;
        }
        for key in keys_for_lang(&path) {
            if !en.contains(&key) {
                let text = resolve(&lang, &key, |l, k| {
                    if l == "en" && en.contains(k) {
                        Some("english".to_string())
                    } else {
                        None
                    }
                });
                assert!(!text.trim().is_empty(), "empty text for {lang}:{key}");
                assert_eq!(text, key, "fallback for {lang}:{key} should be the key");
                checked += 1;
            }
        }
    }
    println!("checked {checked} locale keys that English lacks (fallback to key works)");
}

#[test]
fn missing_locale_text_falls_back_to_english() {
    let root = i18n_dir();
    let mut table: HashMap<(String, String), String> = HashMap::new();
    for file in {
        let mut v = Vec::new();
        collect_ftl(&root.join("en"), &mut v);
        v
    } {
        let text = fs::read_to_string(&file).unwrap_or_default();
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim();
                if !k.is_empty() && !k.starts_with('#') && !k.contains(' ') {
                    table.insert(("en".to_string(), k.to_string()), v.trim().to_string());
                }
            }
        }
    }
    let lookup = |lang: &str, key: &str| table.get(&(lang.to_string(), key.to_string())).cloned();
    // A key that exists in English is found through the fallback chain for a
    // locale that has no text files at all.
    let text = resolve("xx-YY", "hud-mods-title", lookup);
    assert_eq!(text, "Mods");
    // A key that exists nowhere returns the key so a test or a player can see
    // it is missing.
    assert_eq!(resolve("xx-YY", "hud-not-a-real-key", lookup), "hud-not-a-real-key");
    assert_eq!(fallback_chain("xx-YY"), vec!["xx-YY", "xx", "en"]);
}
