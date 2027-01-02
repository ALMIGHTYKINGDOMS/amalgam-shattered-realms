# Overworld UI pages

Branch: `overworld-pages`, based on the current main line `amalgam-rebrand` (`e9bf134`).
Worktree: `overworld-pages` (engine-night worktree was not touched).
Scope: overworld UI pages only, PC sizes 1280x720 and up, game font, wrapped text, nothing cut off.
Not touched: character creation (`voxygen/src/menu/char_selection/`), the map screen (`voxygen/src/hud/map.rs`) and the main menu (`voxygen/src/menu/main/`), because another chat owns those this hour.

## 1. Opening story intro

- New module `voxygen/src/overworld_pages/intro.rs`: four short story cards in plain data, card timing and fade, wrapped text (`wrap_text`), progress and status lines.
- Rules: the intro plays while startup assets load; `Esc` skips at any time; the Skip action (Enter, Space or left click) works as soon as loading is done; a fast load (0.8 s or less) closes the intro at once so it never slows a fast load; a slow load holds on the last card until loading ends; when the story ends and loading is done it closes by itself. It always ends on the main menu.
- New PlayState `voxygen/src/overworld_pages/intro_state.rs`: full-screen dark ink page drawn with the iced UI and the game font (`cyri`), amber title, bone wrapped text, teal loading bar, wrapped status and skip lines. It starts a background thread that reads the real registry files under `assets/common/items` and `assets/common/loot_tables` and reports progress.
- `voxygen/src/run.rs`: the state stack starts with `MainMenuState` then `IntroState` on top. When the intro ends it pops and the main menu is shown.

## 2. Settings page

- New module `voxygen/src/overworld_pages/settings_page.rs`: five tabs `Game`, `Graphics`, `Audio`, `Controls`, `Platform` in order with exact labels.
- Rows are filled from the live `Settings` object (38 rows across the five tabs: gameplay, graphics, audio, controls and platform values).
- Search box model `SettingsSearch`: filters as you type (every word must match label, keywords or value, case-insensitive), selection moves with wrap, and `accept` jumps to the matching tab and row.
- Tests cover tab labels and order, live values, search filtering, jump to match, hit cycling and row width at 1280.

## 3. Keybinds page (PC)

- New module `voxygen/src/overworld_pages/keybinds_page.rs`: six categories (Movement, Combat, Inventory and crafting, Social, Interface, System); every `GameInput` is in exactly one category.
- Click a row then press a key: `assign_key` binds the action without swapping and returns a conflict when another action that cannot share the key uses it. `conflicts` and `conflict_lines` list every shared key that cannot be shared, including conflicts loaded from disk.
- Reset all (`reset_all`) and reset one category (`reset_category`) to default keys.
- Saved to disk (`save_to_disk`, `load_from_disk`) as RON in the settings folder path; missing or broken files give defaults.
- Existing in-game keybinds widget (`voxygen/src/hud/settings_window/keybinds.rs`) now lists actions in category order and shows conflict lines from the model in addition to the swap warning.

## 4. Inventory hub on E

- `voxygen/src/hud/inventory_tabs.rs`: the eight tabs are now `Items`, `Craft`, `Gear`, `Recipes`, `Skills`, `Map`, `Mods`, `Setup` in strip order. The bag window draws one row of eight tabs (49x34 each, 51 px pitch, inside the 424 wide panel edges 416..424) so the strip fits.
- `voxygen/src/hud/bag.rs`: `Craft` and `Recipes` both open the searchable recipe browser panel; hub buttons moved so Setup holds settings, keybinds and villages/kingdoms, Skills holds skills and diary.
- New module `voxygen/src/overworld_pages/inventory_hub.rs`: hub tab model with data sources for every tab (inventory items, crafting stations, equipped gear, recipe book manifest, skill tree and class skills, map places, mods, setup), recipe search through the recipe browser matcher (`filter_recipes`/`matches_search`), and `tab_strip` geometry that fits one centred row at 1280x720 and above without cutting labels.

## 5. Page background art

- New script `scripts/generate_page_backgrounds.py` (Pillow) writes five 1280x720 PNGs to `assets/voxygen/background/pages/`: `settings.png`, `keybinds.png`, `inventory.png`, `map.png`, `quests.png`.
- Style: dark midnight ink base, amber and teal line art (gear rings, key caps, inventory grid, map contours and compass, open book with ribbon), vignette and low brightness (mean luminance about 15-17 of 255) so bone text stays readable. `--preview` writes brighter copies for review.
- New module `voxygen/src/overworld_pages/art.rs`: `PageArt` enum for the five pages, asset keys (`voxygen.background.pages.<name>`), dim factor 0.72, `choose_background` returning art with dim or a plain dark fallback when the file is missing, `dim_color`, and `art_file_exists`.
- Tests check that each generated file is a 1280x720 PNG, dark enough for text, in the ink/amber/teal family, and that missing art gives the plain dark fallback.

## What needs a window

- All five pages are checked by `cargo check` and headless unit tests only. No window was opened (David is awake). Real visual layout, font wrapping on screen, mouse clicks on tabs, the intro animation and the real bag panel tab widths need a window check.
- The settings page model and keybinds model exist and are tested; the live settings window still shows its older conrod tab layout until a window pass confirms the new page wiring, and the bag tab strip width (49 px) needs a real font check in the bag panel.

## Test and check results

- `cargo check --release -p veloren-common` -> passed, 0 errors.
- `cargo check --release -p veloren-voxygen` -> passed, 0 errors.
- `cargo test --release -p veloren-voxygen --lib overworld_pages::` -> 38 passed, 0 failed.
- `cargo test --release -p veloren-voxygen --lib hud::inventory_tabs::` -> 4 passed, 0 failed.
- Stock keybindings already contain a real conflict: Interact and Inventory both default to E. The new conflict line reports it until one of them is rebound or reset.
- Not wired yet into the live settings window: the five-tab settings page and its search box exist as the tested model `overworld_pages::settings_page`; the live settings window still uses its old conrod tabs. The keybinds widget uses the new conflict lines and category order, but category reset buttons and the click-row-then-press rebind flow still use the older swap behaviour in that widget.
- Background art files exist and are checked by tests; pages do not draw them yet (the helper `art::choose_background` returns art with dim or the plain dark fallback).
