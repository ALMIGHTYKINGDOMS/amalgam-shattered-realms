# Amalgam Android: phone test list

Short, repeatable steps for David. Do them in order on the phone. After each
group, write "OK" or what went wrong in a note. If something fails, send the
newest game log and `files/userdata/amalgam/startup.log` (last 200 lines).

## 0. Install and start
1. Download the s8 APK from the site (About 522 MiB, use Wi-Fi).
2. Install it over the old build. It has versionCode 8 and versionName 0.1.1.
3. Start the game. The early loading screen should show a big title, a moving
   spinner, the step name, a timer and a progress bar. All text must be easy
   to read at arm's length.
4. When the main menu appears, check the loading screen text and check list
   (four checks) were also readable.

## 1. World select and world creation by touch
1. On the main menu, tap **Singleplayer**. The world list appears.
2. Tap **New** to add a world. It is selected with the name "New World".
3. Tap the world name field. If the keyboard is closed, tap the **TXT** button
   in the HUD. Type a name, then tap the keyboard **DONE** key.
4. Tap the seed field, type a number (or tap the random seed button).
5. Check the **Mode** line shows Survival and the Survival button is green.
6. Scroll the right side up and down: every option and the Play / Generate and
   Play button must be reachable. Nothing may run off the screen edge.
7. Tap **Generate and Play** (or **Play** for a fixed world). The world loads
   and the character enters it.
8. Go back to the main menu (PAUSE, then leave to menu if asked) and start
   the same world again: it must still be in the list and load.

## 2. Portrait and rotation
The game is locked to **landscape** on purpose (Android manifest setting
`sensorLandscape`). Portrait play is turned off. Portrait menus still fit.
1. Turn the phone to portrait while the main menu is open. The menu keeps
   landscape but the window may briefly shrink: it must redraw and fit, and
   the menu must not vanish.
2. In a world, turn the phone 180 degrees (landscape left to landscape right).
   The picture flips, the world stays loaded, and the game keeps running.
3. Check `startup.log` has a line like `window resized ... (rotation or screen
   change), state kept` and no crash.

## 3. Login, servers and error lines
1. From the main menu open the login screen. It should fit in landscape with
   no part cut off at the right or bottom edge.
2. Tap the server field. The on-screen keyboard opens at the bottom. The
   field and the **Sign in** button must stay visible above the keyboard.
3. Type a bad server address and tap **Sign in**. An error line appears in a
   box. Long errors scroll inside the box and the Okay button is visible.
4. Tap **Servers**. The list scrolls, each row is easy to tap, and Delete /
   Back are reachable at the bottom.
5. Tap Back to return to login.
6. Turn the phone 180 degrees on each of these screens: layout must redraw
   and still fit.

## 4. Keyboard and text fields
1. In game, tap **TXT**. The on-screen keyboard opens.
2. Type a short chat line and tap Enter. The line is sent.
3. Tap the keyboard **DONE** key: the keyboard closes.
4. Open the keyboard again and press the phone's **Back** key: the keyboard
   closes and the pause menu does not open.
5. Repeat typing in the character name field on the character screen.

## 5. Touch inventory
1. Tap **BAG**. Slots are big (5 columns) and easy to hit.
2. Tap a stack: it highlights. Tap an empty slot: the stack moves there.
3. Tap stack A, then stack B: the two stacks swap.
4. Drag a stack onto another slot, hold still about 0.6 s, let go: the stack
   splits.
5. Press and hold on one slot without moving for about 0.6 s, then let go:
   the item is used / its action opens.
6. Select a stack and tap the quick **DROP** button: that selected stack is
   dropped (not the first bag item).

## 6. Phone settings, pause and battery
1. Tap **PAUSE**. The pause menu opens.
2. Tap **Settings**. It should open on the **Phone** tab directly.
3. Change each option once: quality Low/Medium/High, render scale, view
   distance, shadows, frame cap, battery saver, HUD scale, hide HUD, readout.
   Each change must apply at once without restart.
4. Turn **Battery saver** on: the frame rate is capped at 30 fps and the
   picture is softer (render scale 0.6). Turn it off again.
5. Tap **Reset phone options**: sizes, HUD scale, readout and hide HUD return
   to defaults and quality goes to Low with battery saver off.
6. Tap **PAUSE** again or **Resume**: the game returns to play.
7. Heat test: play at High for 10 to 20 minutes in a warm room. If frames
   stay slow (under about 18 fps on average for 20 s) the game lowers quality
   one step by itself. Check `startup.log` for a line starting
   `thermal throttle:` and tell which quality it changed to.
8. Tap **PHONE** return to play and check touch buttons still work.

## 7. Menus fit
Check every screen at landscape 1600x720 (turn if needed) and look for text or
buttons cut off at any edge:
1. Character creation (all panels scroll left and right).
2. Settings (all tabs scroll; Phone tab bottom shows Reset and the note).
3. World list and world options (both sides scroll).
4. Map screen and its realm list.
5. Credits and disclaimer text scroll.

## What to send back
- Which steps failed, with the step number.
- `files/userdata/amalgam/startup.log` after the session (copy it out with the
  share log screen or a file manager).
- A photo of any screen that does not fit or is hard to read.

## 7. Touch settings page (s8)
1. Open PAUSE, then Settings. The settings page opens on the Phone tab and has
   five tabs at the left: **Game**, **Graphics**, **Audio**, **Controls**,
   **Phone**.
2. On **Graphics**, change render distance, frame cap (30 / 60), render scale,
   battery saver and field of view once each with a tap or a slider drag.
3. On **Audio**, change volume, music, voice, language and subtitles.
   Language cycles through the installed languages with one tap.
4. On **Controls**, change look sensitivity.
5. On **Phone**, check the heat guard line and the start-up self-test line:
   each check must show Pass or FAIL (Settings, Graphics, Assets, Save folder).
6. Every row must be at least 48 dp tall and show its current value in words.
   No row may need the on-screen keyboard.

## 8. Touch keybinds page (s8)
1. Open the inventory (BAG) and go to the **Setup** tab, then tap **Keybinds**,
   or open Settings and Controls.
2. The touch controls list must show: move stick, jump, attack, use, block,
   inventory, map, quests, chat, pause.
3. Move a button in the preview and resize it with a drag. The spot must stay
   inside the preview.
4. Save the layout. Close and start the same world again: the layout must be
   kept for that world only.
5. Start a different world: it must use the default layout. Tap Reset in the
   first world to restore defaults.

## 9. Inventory hub tabs and recipe search (s8)
1. Open BAG. The tabs across the top start with **Items**, **Craft**, **Gear**,
   **Recipes** and still include Skills, Realm, Map, Mods, Setup.
2. Tap **Recipes**. Tap the recipe search box: the in-game keyboard must open.
3. Type a recipe name, close the keyboard and check the recipe list filters.
4. Tap a stack to pick it, long press to split, and check the **Drop** button
   is visible on screen.

## 10. Page backgrounds (s8)
1. Check each page: main menu, Singleplayer, character creation, Settings,
   Keybinds, inventory and map.
2. Each page shows a full screen background picture, fills the screen without
   stretching, and is dimmed so text stays readable at 720p.
3. If a picture file is missing, the page must show the plain dark background
   with no error or popup.

## 11. Portrait safety (s8)
1. Keep the phone in landscape: play stays locked to landscape.
2. On each page (main menu, Singleplayer, character creation, Settings with
   all five tabs, Keybinds, inventory hub, map), turn the phone to portrait
   720x1600 and check no button is cut off.
3. Pages that still scroll or do not fit in portrait (known):
   - **Inventory hub tab strip**: nine tabs are drawn in one row; the new
     Recipes tab widens the strip and may reach the right edge in portrait.
     Check this first.
   - **Settings Audio/Game tabs**: long lists scroll inside the page; if a
     row sits below the bottom edge it must scroll into view.
   Record any other page that does not fit.
