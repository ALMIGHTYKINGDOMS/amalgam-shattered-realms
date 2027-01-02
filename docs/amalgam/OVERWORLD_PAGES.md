# Overworld UI pages (round 2)

Branch: `overworld-pages`, merged into `amalgam-rebrand` through a clean worktree.
Scope: overworld pages only, PC sizes 1280x720 and up. No window was opened and no game was launched.

## 1. Settings page (real conrod page)

- `voxygen/src/hud/settings_window/mod.rs` now draws the five-tab page: `Game`, `Graphics`, `Audio`, `Controls`, `Platform`.
- 38 rows come from `overworld_pages::settings_page::all_rows(&global_state.settings)`. Every row is a real field:
  - Game (8): walking speed, smooth pan, auto camera, bow zoom, zoom lock, show all recipes, stop auto walk, camera clamp angle.
  - Graphics (12): terrain view distance, entity view distance, LOD distance, sprite render distance, LOD detail, FOV, gamma, exposure, ambiance, particles, particle chance, tree models.
  - Audio (9): master, music, SFX, instrument and ambience volume, subtitles, combat music, rain ambience, indoor ambience.
  - Controls (4): pan sensitivity, zoom sensitivity, invert mouse Y, invert scroll zoom. The Controls tab also embeds the keybinds widget.
  - Platform (5): loading tips, secure credential service, chat window, compact item slots, reduce motion.
- Bool rows toggle on click. Number rows step with `-` / `+`. Each change goes through `SettingsChange::PageRow(id, step)`, mutates `Settings`, updates runtime mirrors (mouse/zoom, audio volumes, terrain/entity view distance, LOD distance/detail, camera FOV) and saves `settings.ron` immediately. Closing the page saves again.
- Search box filters live. Up to four result buttons are shown; clicking one switches to that tab and puts the matching row first with an amber highlight.
- Tests: 38 unique rows, every row changes a live setting, every toggle flips back, all 38 changes save and reload through `settings.ron`, search jump lands on Platform, geometry and wrapping at 1280x720 and 720x1600.
- Fixed settings validation for `graphics.entity_view_distance`: the max was 32 while the default is `client::MAX_SELECTABLE_VIEW_DISTANCE` (65), so any saved change reset to 65 on reload. The max is now 65, so the row and the default survive a save and reload.

## 2. Keybinds widget and stock key table

- `voxygen/src/hud/settings_window/keybinds.rs` groups all actions by category with a header and a `Reset group` button per category, plus `Reset all`.
- Click a key button, then press the next key. The widget shows `Press the new key for ...` and the window captures the next key through `RemappingMode::RemapKeyboard`. `window.rs` now calls `keybinds_page::assign_key` (no swap; conflicts reported). Right click clears a binding.
- Resets and clears emit `SaveKeybindings`, which writes `settings.ron` at once. A rebind is saved when the page closes (existing close path) and on every reset/clear. Conflict lines list every unsafe shared key.
- Stock defaults fixed in `voxygen/src/settings/control.rs`: Inventory = `I`, Interact = `E`, Tab = SwapLoadout/menu, no duplicate stock binding. The old extra `I` injection for Inventory was removed. Every action has a unique default key.
- Default key table: see the round report / the `default_binding` match in `voxygen/src/settings/control.rs`. Tests `inventory_defaults_to_i_and_interact_keeps_e`, `every_stock_default_binding_is_unique`, and `stock_default_key_table_has_no_conflicts` lock it.

## 3. Art on real pages

- New conrod image ids in `voxygen/src/hud/img_ids.rs` for all five page keys.
- Settings page draws `settings.png` on Game/Graphics/Audio/Platform and `keybinds.png` on Controls, tinted by the 0.72 dim factor; when the file is missing it draws the plain dark fallback rectangle.
- Inventory bag draws `inventory.png` as its background (dimmed), or keeps the dark panel fill when missing.
- Map page draws `map.png` behind the map frame with dim/fallback.
- Quest log draws `quests.png` behind the panel with dim/fallback.
- Main menu home page uses `quests.png` as its background.
- Test `every_asset_key_resolves_to_a_real_file` checks that each `voxygen.background.pages.<name>` key resolves to `assets/voxygen/background/pages/<name>.png`.

## 4. Main menu

- New `voxygen/src/overworld_pages/main_menu.rs`: seven entries `Continue`, `New World`, `Load`, `Join Server`, `Settings`, `Mods`, `Quit`; selection wraps; keyboard (`Up/Down/W/S`, `Enter/Space`), mouse (hover/click), and controller (`MenuInput` Up/Down/Apply) rules with tests.
- `voxygen/src/menu/main/ui/mod.rs`: default screen is now `Home` with the `AMALGAM` title in the game font (`cyri`), subtitle, seven buttons, and the `quests.png` page background. The story intro pops onto this state, so the intro closes onto the new page.
- Wiring today: `Continue`, `New World`, `Load` open the existing world selector (`InitSingleplayer`). `Join Server` opens the existing login/server form. `Quit` quits. `Settings` opens the language picker, and `Mods` opens the credits page as placeholders; they are not yet the full in-game pages from the main menu.
- Keyboard and controller navigation update the home model from `MainMenuUi::handle_event`; mouse clicks use iced buttons. `Back` returns to the home page.

## 5. Not started

- Character creation and the map screen redesign were not started this round (left for the next round, not half-done). The map page only gained its background art.

## What still needs a window run

- All checks are headless. Real layout, font sizes, art dimming/tint, fallback drawing, search button clicks, key capture feel, main menu buttons and controller input need one window pass.
- Main menu `Settings` and `Mods` need their real pages wired; they are placeholders today.
- `Reset all` in the keybinds widget resets keyboard bindings through `ResetKeyBindingsKeyboard`; controller bindings stay untouched.
- Key capture for rebind is provided by the window remapping mode (the widget sets it and shows the waiting line); if another system opens the same mode, the widget warning reads it. Window close save after a single rebind is the existing close handler; the explicit save event runs on resets and clears.

## Round 2 checks

- `cargo check --release -p veloren-common`: passed, 0 errors.
- `cargo check --release -p veloren-voxygen`: passed, 0 errors.
- `cargo test --release -p veloren-voxygen --lib overworld_pages::`: 48 passed, 0 failed.
- `cargo test --release -p veloren-voxygen --lib settings::control::`: 6 passed, 0 failed.
- `cargo test --release -p veloren-voxygen --lib hud::inventory_tabs::`: 4 passed, 0 failed.
- `cargo test --release -p veloren-voxygen --lib hud::ui_icons::`: 3 passed, 0 failed.
- Merge into `amalgam-rebrand`: done in a clean worktree; no conflicts (fast-forward ancestry from `e9bf134`).
