# Translation document instructions

In order to keep localization documents readible please follow the following
rules:
- Separate the string map sections using a commentary describing the purpose
  of the next section
- Prepend multi-line strings with a commentary
- Append one blank line after multi-line strings and two blank lines after sections


# Adding a new language in Amalgam

To add a new language in Amalgam: The Shattered Realms, please follow these steps:
- Create a new folder into the `assets/voxygen/i18n` directory
- Copy the content of the `en` directory in your new folder
- Configure the language metadata in the `_manifest.ron` file
- From this point, you can start translating the files!

## Translation status (2026-12-30)

English is the source locale.

**Translated drafts (need native review):** German (`de`), Spanish (`es`),
French (`fr`), Brazilian Portuguese (`pt-BR`), and Russian (`ru`) now have their
own text for the first-run notice (`main-notice`), the multiplayer account note
(`main-login_process`), and the pre-alpha loading tip (`.a14`). These five are
machine-assisted drafts; a native speaker should review them before release.

**English stopgap:** in the other non-English `main.ftl` files, the first-run
notice, the multiplayer account note, and the pre-alpha loading tip use the
English text. Their old translated text described upstream Veloren and carried
stale project claims, so it was replaced with the accurate Amalgam notice as a
stopgap. Bulgarian (`bg`) `main-notice` uses the same stopgap; `ar-SA`, `eo`,
and `hr` do not define these keys. Translators should replace these English
fallback strings first; the rest of each locale file is unchanged.

The text now names Amalgam's own account service (`http://localhost:8081` is
the in-repo default). When a public deployment gets its own address, update the
English strings and ask translators to use the new address.
