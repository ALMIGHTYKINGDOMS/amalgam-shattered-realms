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

## Round 3: finishing the pages

- **Main menu destinations** (`overworld_pages::main_menu`):
  - Continue and Load open the world selector and load the chosen world.
  - New World opens the paged character creation screen. Start stores the
    finished character and opens the world create flow (`AddNew`).
  - Join Server opens a server join page with an address field and Join
    button. It starts a login attempt, not the old login form.
  - Settings opens the five-tab settings page from the main menu. Every row
    uses the same 38 rows and saves `settings.ron`.
  - Mods opens the installed mods page (`overworld_pages::mods_page`):
    folder, name, version, enabled state, Enable/Disable toggle, Refresh,
    Open mods folder button and a clear empty state.
  - Quit opens a confirmation page before quitting.
  - Esc, Backspace and controller Back return to the menu from every subpage.
    Controller/keyboard move and confirm on the home page; subpage rows and
    buttons are mouse clickable.
- **Character creation** (`overworld_pages::char_creation`): five pages in
  order: Race (all six real species with description and portrait preview),
  Class (six starter classes with real starter weapon item ids), Body and
  Look (body type plus eight sliders), Name (validation with the game's
  alias rule and 20-character limit, hardcore toggle), Summary and Start.
  The finished draft is `PendingCharacter` with a real
  `comp::Body::Humanoid`. The main menu stores it in
  `GlobalState::pending_character`; `CharSelectionState` sends it through
  `Client::create_character` and plays the character when the server creates
  it.
- **Map page** (`overworld_pages::map_page` and `hud/map.rs`): layout for the
  full map, zoom controls (clamped 0.5..16), player marker, mouse-set
  waypoint markers with hit test and removal, marker list and legend
  (Player, Waypoint, Town, Dungeon, Landmark) drawn on the map panel.
  Layout is checked at 1280x720 and 720x1600.
- **Controller bindings** (`overworld_pages::keybinds_page`,
  `hud/settings_window/keybinds.rs`): the Controls tab now lists actions
  with controller button bindings below the keyboard list. Click a button
  then press a controller button (`RemappingMode::RemapGamepadButtons`),
  right click clears, `Reset controller` resets all controller bindings,
  and `Reset all` resets both keyboard and controller bindings. Conflicts
  in controller bindings show a warning line.
- **Shared page frame** (`overworld_pages::page_frame`): every page kind has
  one title, one dimmed background art choice with dark fill fallback, a back
  button and a content area. Frame, title size, back button hit test and
  layout checks run at 1280x720 and 720x1600.

### Round 3 checks

- `cargo check --release -p veloren-common`: passed, 0 errors.
- `cargo check --release -p veloren-voxygen`: passed, 0 errors.
- `cargo test --release -p veloren-voxygen --lib overworld_pages::`: 65 passed, 0 failed.
- `cargo test --release -p veloren-voxygen --lib settings::control::`: 6 passed.
- `cargo test --release -p veloren-voxygen --lib hud::inventory_tabs::`: 4 passed.
- `cargo test --release -p veloren-voxygen --lib hud::ui_icons::`: 3 passed.

## Round 2 checks

- `cargo check --release -p veloren-common`: passed, 0 errors.
- `cargo check --release -p veloren-voxygen`: passed, 0 errors.
- `cargo test --release -p veloren-voxygen --lib overworld_pages::`: 48 passed, 0 failed.
- `cargo test --release -p veloren-voxygen --lib settings::control::`: 6 passed, 0 failed.
- `cargo test --release -p veloren-voxygen --lib hud::inventory_tabs::`: 4 passed, 0 failed.
- `cargo test --release -p veloren-voxygen --lib hud::ui_icons::`: 3 passed, 0 failed.
- Merge into `amalgam-rebrand`: done in a clean worktree; no conflicts (fast-forward ancestry from `e9bf134`).
