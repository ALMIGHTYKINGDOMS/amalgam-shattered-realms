# Amalgam Android: phone test list

Short, repeatable steps for David. Do them in order on the phone. After each
group, write "OK" or what went wrong in a note. If something fails, send the
newest game log and `files/userdata/amalgam/startup.log` (last 200 lines).

## 0. Install and start
1. Download the s9 APK from the site (About 522 MiB, use Wi-Fi).
2. Install it over the old build. It has versionCode 9 and versionName 0.1.1.
3. Start the game. The early loading screen shows a big title, a moving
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
   Play button must be reachable.
7. Tap **Generate and Play** (or **Play** for a fixed world). The world loads
   and the character enters it.
8. Go back to the main menu and start the same world again: it stays in the
   list and loads.

## 2. Portrait, rotation and inventory strip width
The game is locked to **landscape** on purpose (Android manifest setting
`sensorLandscape`). Portrait play is off. Portrait menus still fit.
1. Turn the phone to portrait while the main menu is open: the window redraws
   and fits, and the menu does not vanish.
2. In a world, turn the phone 180 degrees: the picture flips and the world
   keeps running.
3. Check `startup.log` has a line like `window resized ... (rotation or screen
   change), state kept` and no crash.
4. **Inventory tab strip at 720 width (s9):** open BAG and count the tabs.
   On Android the nine tabs are now in two rows (5 on the first row, 4 on the
   second) so every tab must be fully visible and easy to tap at 720 width.
   Check in portrait too. If any tab is cut off or overlaps the quick action
   bar, write down which tab. **Known portrait risk:** the strip is wider than
   the bag frame if it drops back to one row; check this first.

## 3. Login, servers and error lines
1. From the main menu open the login screen: it fits in landscape with no
   part cut off.
2. Tap the server field: the on-screen keyboard opens, the field and
   **Sign in** stay visible above the keyboard.
3. Type a bad server address and tap **Sign in**: an error shows in a box that
   scrolls and has a visible Okay button.
4. Tap **Servers**, scroll the list, tap Delete / Back.
5. Tap Back to return to login.
6. Turn the phone 180 degrees on each screen: layout redraws and fits.

## 4. Keyboard and text fields
1. In game, tap **TXT**: the on-screen keyboard opens.
2. Type a chat line and tap Enter: the line is sent.
3. Tap **DONE**: the keyboard closes.
4. Open the keyboard again and press the phone's **Back** key: the keyboard
   closes and the pause menu does not open.
5. Repeat typing in the character name field on the character screen.

## 5. Touch inventory
1. Tap **BAG**. Slots are big (5 columns) and easy to hit.
2. Tap a stack: it highlights. Tap an empty slot: the stack moves there.
3. Tap stack A, then stack B: the two stacks swap.
4. Drag a stack onto another slot, hold still about 0.6 s, let go: it splits.
5. Press and hold on one slot without moving for about 0.6 s, then let go:
   the item is used or its action opens.
6. Select a stack and tap **DROP**: that selected stack is dropped.
7. Tap the **Recipes** tab and tap the recipe search box: the on-screen
   keyboard opens. Type a recipe name, close the keyboard and check the list
   filters.

## 6. Touch settings page: big rows (s9)
1. Tap **PAUSE**, then **Settings**. The new phone settings page must open,
   not the old PC box. It has five big tabs at the top: **Game**,
   **Graphics**, **Audio**, **Controls**, **Phone**.
2. On **Graphics**, change render distance, frame cap (30 / 60), render scale,
   battery saver and field of view with one tap on the left or right button.
   Each row is tall (at least 48 dp) and shows the value in words, such as
   "9 chunks", "60 fps", "75 %", "On" / "Off".
3. On **Audio**, change volume, music, voice, language and subtitles with one
   tap. Language cycles through the installed languages.
4. On **Controls**, change look sensitivity, then tap **Open** on **Touch
   keybinds**.
5. On **Phone**, change HUD scale, hide HUD, readout and left handed. Check
   the heat guard row and the self-test rows each say Pass or FAIL.
6. Drag one finger up and down on the settings list: it must scroll. No row
   may need the keyboard or a long press.
7. Tap **Close**: the page closes and the game continues.

## 7. Touch keybinds page (s9)
1. Open the inventory (BAG), go to **Setup**, tap **Keybinds**. The new touch
   keybinds page must open, not the keyboard list.
2. The page shows a phone-shaped diagram with ten controls: move stick, jump,
   attack, use, block, inventory, map, quests, chat, pause. A list of the ten
   controls is on the right; tapping a row selects that control.
3. Drag a control inside the diagram: it moves and stays inside the diagram.
   Drag its small white corner square: it changes size and stays inside.
4. Tap **Save**, then **Back**. Start the same world again from the menu: the
   saved layout must be used by the live touch buttons and stick.
5. Start a different world: it uses the default layout. In the first world
   tap **Reset** to restore defaults.

## 8. Page backgrounds on the phone (s9)
1. Check these pages: main menu (bg_1), Singleplayer world list (bg_2),
   character creation (bg_3), Settings (bg_4), Keybinds (bg_5), inventory
   (bg_6) and map (bg_7).
2. Each page must show a full screen background picture from the PC art
   folder (`assets/voxygen/background/bg_1.jpg` to `bg_7.jpg`), fill the
   screen without stretching, and be dimmed so text stays readable at 720p.
3. If a file is missing, the page must show the plain dark background with no
   error or popup.

**Files used:** all seven page art files already exist in the PC folder
(`bg_1.jpg`, `bg_2.jpg`, `bg_3.jpg`, `bg_4.jpg`, `bg_5.jpg`, `bg_6.jpg`,
`bg_7.jpg`), so no new art was generated for s9.
