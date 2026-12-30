//! Parses the priority-locale files that carry the Amalgam account notice.
//!
//! The client loads these files with Fluent at runtime. This test parses them
//! with the Fluent syntax parser, so a syntax error fails CI instead of the
//! game.

use fluent_syntax::ast::{Attribute, Entry, Message, Pattern, PatternElement, Term};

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
