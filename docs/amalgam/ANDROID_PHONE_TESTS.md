# Amalgam Android: phone test list

Short, repeatable steps for David. Do them in order on the phone. After each
group, write "OK" or what went wrong in a note. If something fails, send the
newest game log and `files/userdata/amalgam/startup.log` (last 200 lines).

## 0. Install and start
1. Download the s12 APK from the site (About 522 MiB, use Wi-Fi).
2. Install it over the old build. It has versionCode 12 and versionName 0.1.1.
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


## 9. Block, Map and Quests buttons (s10)
1. Start a world. In the bottom-right button grid find three new buttons:
   **BLOCK** (next to SNEAK), **MAP** (right column, bottom row) and **QUEST**
   (top row, left of TXT).
2. Open the keybinds page (Setup, then Keybinds). The diagram now has ten
   controls. Move Block, Map and Quests, Save, Back, and start the world
   again: all three live buttons must be at the saved places and sizes.
3. Hold **SNEAK** and move: you sneak. Hold **BLOCK**: you raise your block
   and sneak must not change. Hook a keyboard (or check the log) if unsure.
4. Tap **MAP**: the map opens. Tap it again: it closes.
5. Tap **QUEST**: the quest diary opens. Tap it again: it closes.

## 10. Controller on the phone (s10)
1. With no pad connected, in a world all touch controls are visible.
2. Connect an Xbox, PlayStation or generic Bluetooth/USB pad. Within about a
   second the on-screen stick and buttons hide and a small line at the top
   says **CONTROLLER CONNECTED**.
3. Move both sticks, pull LT and RT, press the dpad, face buttons (A/B/X/Y or
   the PlayStation symbols) and shoulder buttons (LB/RB): the character moves,
   looks, jumps, attacks, uses, opens the bag, map, quests, chat and pause.
4. Turn on rumble in the pad if it has it and check a hit or action rumbles
   the pad. If it does not, write the pad model.
5. Disconnect the pad: the touch controls come back and the line goes away.
6. Open Setup, Keybinds, tap the **CONTROLLER** label at the top right (tap
   again for **TOUCH TAB**). On the Controller tab tap rows 1 to 9 to cycle the
   pad button for Jump, Attack, Use, Block, Inventory, Map, Quests, Chat and
   Pause. Tap row 10 to raise the stick dead zone, row 11 for the look dead
   zone, row 12 to turn **INVERT LOOK** on or off. Tap **SAVE**, Back, and
   connect the pad again: the new mapping, dead zones and look direction must
   be used. **RESET** restores defaults.

## 11. Frame cap 60 / 90 / 120 (s10)
1. On a fresh install (or after clearing app data) start once, open Settings,
   Graphics. **Frame cap** shows the value picked for this phone: 60, 90 or
   120 fps.
2. It must not show a cap higher than the screen refresh rate. Example: a
   60 Hz screen shows 60 fps, never 120.
3. Tap the right button on Frame cap: the value moves up in steps of 30 (30,
   60, 90, 120) but stops at the screen rate. Tap the left button: it goes
   down. Check your phone's display setting if the cap stops earlier than
   expected.
4. Turn **Battery saver** on: the game drops to 30 fps. Turn it off: the
   chosen cap comes back.
5. Play for a minute at 90 or 120: check for stutter or heat. If the phone
   gets hot, choose a lower cap.

## 12. HUD scale 80 to 130 percent (s10)
1. In a world open Settings, Phone. The **HUD scale** row shows a percent,
   for example "100 %".
2. Tap the right button to raise it in steps of 5 up to 130 %, left to lower
   to 80 %. The whole touch HUD (stick, buttons, bars, hotbar) must change
   size at once and stay inside the screen.
3. Set 115 %, close Settings, start a second world: the second world still
   uses 100 %. Start the first world again: it uses 115 %.
4. Check 80 % on a small phone and 130 % on a large phone: every button must
   stay easy to tap and nothing may overlap.

## 13. Settings Controls tab fix (s10)
1. On Settings, Controls, the **Button and stick size** row now changes the
   button and stick size only. It must not move the HUD scale.

## 14. Rumble (s11)
1. Connect a pad with rumble motors (Xbox or PlayStation pad) by USB or
   Bluetooth.
2. In a world, land a hit on a creature: the pad gets a short, gentle rumble
   (about 0.07 s).
3. Raise block and let an enemy hit the shield: a longer, firmer rumble
   (about 0.09 s).
4. Take damage from an enemy: the longest and strongest rumble (about 0.13 s).
5. Hit fast several times in a row: the pad must not buzz non-stop (a short
   gap of 80 ms between rumbles).
6. If the HUD still shows the touch controls and Setup, Keybinds, CONTROLLER
   says **NO PAD CONNECTED**, this build has no pad input backend on Android
   yet (the gilrs library has no Android gamepad backend; this was s11 and is
   fixed in s12, see section 19). Rumble then stays off with no error and no
   crash. Write the pad model in your note.

## 15. Pad visual on the Controller tab (s11)
1. Open Setup, Keybinds and tap the **CONTROLLER** label at the top right.
   The left side now shows a pad picture with all 16 buttons (A, B, X, Y, LB,
   RB, LT, RT, LS, RS, the dpad arrows, START and BACK). The right side has
   two columns of seven rows: 9 button remaps, stick dead zone, look dead
   zone, move sensitivity, look sensitivity and invert look.
2. With a pad connected, hold A, B, X, Y, the shoulders, the triggers, the
   dpad and click the sticks: each pressed button lights up gold on the
   picture at once and goes dark when released.
3. Let go of every button: no button stays lit.
4. With no pad connected the picture is dark and the line above it says
   **NO PAD CONNECTED: PAIR ONE IN BLUETOOTH**.
5. If the line says **PAD CONNECTED** but pressing buttons lights nothing,
   write which button and which pad model in your note.

## 16. Move and look sensitivity (s11)
1. On the Controller tab tap **MOVE SENSITIVITY** until it reads 1.5 and
   **LOOK SENSITIVITY** until it reads 0.7. Tap **SAVE**, then **BACK**.
2. Walk with the left stick: a full push moves faster than at 1.0, small
   pushes stay gentle (the stick has a curve), and a tiny push inside the
   stick dead zone does nothing.
3. Look with the right stick: 0.7 turns slower, 2.0 turns faster. Small
   pushes inside the look dead zone do nothing.
4. Leave the world and start it again: the Controller tab still shows 1.5
   and 0.7 (the values are saved in controller_pad.txt).
5. Tap **RESET** on the Controller tab: both sensitivities go back to 1.0.

## 17. Low memory toggle (s11)
1. On a fresh install on a phone with 4 GB of RAM or less open Settings,
   Graphics. **Low memory** shows **On**. On a phone with more than 4 GB it
   shows **Off**.
2. Tap the right or left button on Low memory to change it. On a Medium
   phone the render distance goes from 9 chunks to 4 (half) when it turns on,
   and back to 9 when it turns off. High goes 12 to 6, Low goes 6 to 3.
3. The texture cache and the sound cache are halved too: the log shows the
   sound cache limit at 12 MiB with Low memory on instead of 24 MiB.
4. Close the game and start it again: the Low memory choice is kept.
5. While playing with Low memory on, check the game does not stutter or
   reload textures often.

## 18. Default touch layout (s11)
1. On a fresh install (or after clearing app data) start a world. **BLOCK**,
   **MAP** and **QUEST** now sit in the right-hand button columns, clear of
   the thumb stick area on a 6 inch screen. The stick stays bottom-left and
   ATTACK, JUMP, USE, SLOT, BAG, DROP, SNEAK, TXT and PAUSE stay in reach.
2. Check the thumb stick area (bottom-left quarter of the screen): no button
   sits inside it, also with the stick size slider at 1.8 or HUD scale 130 %.
3. Close the world. In `files/userdata/amalgam/` a new file
   `touch_keybinds_<world name>.txt` now exists with the default layout.
4. Open Setup, Keybinds, move **Block**, tap **SAVE**, and start the world
   again: Block stays at the saved place and the file is not reset.
5. Tap **RESET** on the keybinds page: the new s11 defaults come back.
6. Settings, Phone now shows three timing rows: **Start-up time**, **World
   load time** and **Chunk streaming**. They show real times in seconds
   after the first frame, after the world loads, and when the chunks finish
   streaming.

## 19. Pad connect and touch hiding (s12)
1. Start the s12 build with no pad connected. The touch controls are shown and
   work as in s11. No permission dialog appears.
2. Connect a clip-on pad by Bluetooth (or USB). Wait two seconds. The line
   above the pad picture on Setup, Keybinds, CONTROLLER changes to **PAD
   CONNECTED: HOLD A BUTTON TO LIGHT IT**. The newest game log and
   `startup.log` show a line like `pad connected: <pad name> (Xbox)`.
3. Go back to the world: the touch controls hide (thumb stick, buttons and
   bars). Tap where the thumb stick was: nothing happens and the camera does
   not jump.
4. Turn the pad off or disconnect it. The touch controls come back at once.
   No button stays held and the character stops moving even if the stick was
   held when the pad went away. The log shows `pad disconnected: touch
   controls back`.
5. With no pad, the phone behaves exactly like s11: same touch controls, same
   menu, no rumble and no new permission prompt.

## 20. Sticks and buttons on the pad (s12)
1. Connect the pad and start a world. Push the **left stick** forward, back,
   left and right: the character walks in the stick direction, a full push is
   full speed and a tiny push inside the dead zone does nothing. If up and
   down are swapped, write the pad model in your note.
2. Push the **right stick**: the camera turns that way (up looks up, down
   looks down). A tiny push inside the look dead zone does nothing.
3. Press the **dpad**: up opens the Map, down opens Quests and left opens the
   Chat (the s11 pad defaults). In menus the dpad moves the highlight.
4. Check the face and shoulder buttons with the default pad mapping:
   **A** jumps, **X** attacks, **Y** uses, **LB** blocks, **Back** opens the
   inventory, **Start** opens the pause menu, **B** goes back in menus. Click
   the sticks (**LS**, **RS**) and press **RB**, **LT** and **RT**: each works
   and lights on the picture (see section 21).
5. Hold **LT** or **RT** past halfway: it counts as pressed and lights on the
   picture; let go and it goes dark.
6. Press a button twice fast, then hold it down: one action each time, no
   double jumps and no stuck button after release. If any button does the
   wrong thing, write the pad model and which button in your note.

## 21. Pad picture, remaps and settings on the phone (s12)
1. Open Setup, Keybinds and tap **CONTROLLER**. With the pad connected hold
   each of the 16 buttons in turn: A, B, X, Y, LB, RB, LT, RT, LS, RS, the four
   dpad directions, START and BACK. Each one lights gold on the pad picture
   while held and goes dark when released.
2. Tap the **JUMP** row until it shows **B**. Tap **SAVE** and go back to the
   world. Press **B**: the character jumps. Press **A**: nothing happens.
3. Close the game fully and start it again (pad still connected or reconnect
   it). Open the Controller tab: JUMP still shows B and the picture still
   lights the pressed buttons. The file `files/userdata/amalgam/controller_pad.txt`
   holds the remap.
4. On the Controller tab change **STICK DEAD ZONE**, **LOOK DEAD ZONE**, **MOVE
   SENSITIVITY**, **LOOK SENSITIVITY** and turn **INVERT LOOK** on. Tap
   **SAVE**, then **BACK**. Walk and look: the changes apply at once (with
   invert look on, stick up looks down).
5. Close the game fully and start again: the Controller tab still shows the
   same dead zones, sensitivities and invert look.
6. Tap **RESET** on the Controller tab, then **SAVE**: the default pad mapping,
   dead zones 15 % / 10 %, sensitivity 1.0 and invert look off come back.

## 22. Rumble on the phone (s12)
1. Connect a pad with rumble motors (Xbox or PlayStation pad) and start a
   world.
2. Land a hit on a creature: the pad gives a short, gentle rumble (about
   0.07 s).
3. Raise block and let an enemy hit the shield: a longer, firmer rumble (about
   0.09 s).
4. Take damage from an enemy: the longest and strongest rumble (about 0.13 s).
5. Hit fast several times in a row: the pad must not buzz non-stop (80 ms gap
   between rumbles).
6. With a pad that has **no** vibrator motor, the phone itself gives one short
   vibration pulse for the same hits. With a pad that has a vibrator, the pad
   vibrates and the phone body should not.
7. Disconnect the pad: hit, block and damage give no vibration (same as s11).
   No permission dialog appears at any point (VIBRATE is granted at install).
8. If a rumble is missing, write the pad model and whether the pad or the
   phone vibrated in your note.
