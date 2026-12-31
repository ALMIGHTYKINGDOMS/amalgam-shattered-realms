//! Localization fallback: a missing text in the chosen language falls back to
//! the base language, then to English, and never shows an empty label.

/// Fallback order for a locale tag such as `pt-BR`:
/// `pt-BR`, then `pt`, then `en`.
pub fn fallback_chain(locale: &str) -> Vec<String> {
    let mut chain = Vec::new();
    let trimmed = locale.trim().replace('_', "-");
    if !trimmed.is_empty() {
        chain.push(trimmed.clone());
        if let Some((base, _)) = trimmed.split_once('-') {
            if !base.is_empty() && base != trimmed {
                chain.push(base.to_string());
            }
        }
    }
    if !chain.iter().any(|l| l.eq_ignore_ascii_case("en")) {
        chain.push("en".to_string());
    }
    chain
}

/// Look up a key through the fallback chain. `lookup(locale, key)` returns
/// the text if that locale has it. If nothing is found, the key is returned
/// so a missing key is obvious and can be caught in tests.
pub fn resolve<'a, F>(locale: &str, key: &str, lookup: F) -> String
where
    F: Fn(&str, &str) -> Option<String>,
{
    for lang in fallback_chain(locale) {
        if let Some(text) = lookup(&lang, key) {
            if !text.trim().is_empty() {
                return text;
            }
        }
    }
    key.to_string()
}

/// Keys that are present in the reference language but missing from the
/// chosen locale. The game shows English for these; a test fails when a key
/// exists in code but not in English.
pub fn missing_keys<F>(locale: &str, reference: &[String], has: F) -> Vec<String>
where
    F: Fn(&str, &str) -> bool,
{
    reference
        .iter()
        .filter(|key| !has(locale, key))
        .cloned()
        .collect()
}

/// Keys that the game needs. A test checks that English contains all of them
/// and fails when one is missing.
pub const REQUIRED_UI_KEYS: &[&str] = &[
    "hud-mods-title",
    "hud-mods-empty",
    "hud-mods-reload",
    "hud-mods-close",
    "hud-mods-on",
    "hud-mods-off",
    "hud-mods-up",
    "hud-mods-down",
    "hud-mods-broken",
    "hud-mods-loaded",
];

/// Extract message keys from Fluent text. Top-level messages start a line
/// with an identifier followed by `=`. Terms (`-term`) and attributes
/// (`.attr`) are skipped. Multiline message bodies are skipped too.
pub fn ftl_keys(text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for line in text.lines() {
        if line.starts_with(' ') || line.starts_with('\t') || line.starts_with('#') {
            continue;
        }
        let Some((left, _)) = line.split_once('=') else {
            continue;
        };
        let key = left.trim();
        if key.is_empty()
            || key.starts_with('-')
            || key.starts_with('.')
            || key.contains(' ')
            || key.contains('[')
        {
            continue;
        }
        keys.push(key.to_string());
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use hashbrown::HashMap;

    #[test]
    fn locale_chain_falls_back_to_base_and_english() {
        assert_eq!(fallback_chain("pt-BR"), vec!["pt-BR", "pt", "en"]);
        assert_eq!(fallback_chain("en"), vec!["en"]);
        assert_eq!(fallback_chain("en-US"), vec!["en-US", "en"]);
        assert_eq!(fallback_chain("de_DE"), vec!["de-DE", "de", "en"]);
        assert_eq!(fallback_chain(""), vec!["en"]);
    }

    #[test]
    fn missing_text_uses_english_then_the_key() {
        let mut table: HashMap<(&str, &str), String> = HashMap::new();
        table.insert(("pt", "hello"), "Ola".to_string());
        table.insert(("en", "hello"), "Hello".to_string());
        table.insert(("en", "bye"), "Bye".to_string());
        {
            let lookup = |lang: &str, key: &str| table.get(&(lang, key)).cloned();
            // Regional locale falls back to its base language.
            assert_eq!(resolve("pt-BR", "hello", lookup), "Ola");
            // Missing in base falls back to English.
            assert_eq!(resolve("pt-BR", "bye", lookup), "Bye");
            // Missing everywhere shows the key, never an empty string.
            assert_eq!(resolve("pt-BR", "unknown-key", lookup), "unknown-key");
        }
        // Empty text counts as missing.
        table.insert(("de", "hello"), "   ".to_string());
        let lookup = |lang: &str, key: &str| table.get(&(lang, key)).cloned();
        assert_eq!(resolve("de", "hello", lookup), "Hello");
    }

    #[test]
    fn missing_keys_lists_what_a_locale_lacks() {
        let reference = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let present = ["a", "b"];
        let missing = missing_keys("de", &reference, |_, key| present.contains(&key));
        assert_eq!(missing, vec!["c".to_string()]);
    }

    #[test]
    fn ftl_key_parser_skips_attributes_and_terms() {
        let text = "# comment\n\
                    hello = Hello\n\
                    bye = Bye\n\
                    -brand = Amalgam\n\
                    row = Value\n\
                        .attr = Attribute\n\
                    cont =\n    more text\n";
        let keys = ftl_keys(text);
        assert_eq!(keys, vec!["hello", "bye", "row", "cont"]);
    }
}
