# Amalgam Android - asset pack phone test list

Use this list on the Moto 5G (Android 13, arm64) for one pass over the optional
asset pack feature. The build for this test is local: it ships the base pack
(about 120 MB zip inside the APK) and the four optional packs are downloaded
from the release tag with `test` in its name. Nothing on the public site changes
for this test.

## Before you start

- Install the test APK: `adb install -r voxygen/android/app/build/outputs/apk/release/app-release.apk`.
- Note the phone free space before first start: Settings > Storage. The base
  pack extracts on first run (about 167 MB raw plus spare).
- Have Wi-Fi on for the download tests.
- Keep `adb logcat -s amalgam` or `adb logcat | grep amalgam` open if possible.
  The boot log is also in the app files folder `files/amalgam-boot.log`.
- These tests need the release that has `asset-packs.json` and the four zips.
  If the pack list shows "could not load", check the phone can open
  `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/latest/download/asset-packs.json`
  in a browser.

Expected optional pack sizes (about):

| Pack | Download | Unpacked | Peak while installing (plus 16 MB spare) |
|---|---|---|---|
| Music | 243.7 MB | 248.1 MB | 491.8 MB (507.8 MB needed) |
| High resolution textures | 60.1 MB | 60.3 MB | 120.4 MB |
| World maps | 25.1 MB | 48.0 MB | 73.1 MB |
| Extra languages | 4.0 MB | 31.4 MB | 35.4 MB |

All four together are about 332.8 MB download.

## 1. First start and base pack

1. Start with no old app data (uninstall the old app or clear storage first).
   Start the game once.
2. Check the boot log says `packAssets` / base extract finished and the login
   screen opens with the base assets.
3. Check the login screen shows the **Content packs** button/panel.
4. Check the base game works with no optional packs: menu, new singleplayer
   world, terrain, blocks, English text, and no crash.
5. Expected: no music is heard (music pack is not installed yet), textures are
   the base set, world map is generated rather than prebuilt, non-English
   languages fall back to English.

## 2. Pack list and sizes

6. Open **Content packs** from the login screen (and again from the pause menu
   in game, if present).
7. Check all four packs are listed with name, short description, size and
   status. Music should say it is needed for sound; extra languages for other
   languages; high resolution textures for 512 px textures; world maps for
   prebuilt maps.
8. Check the total used storage line matches the base folder plus installed
   packs.

## 3. Download, progress, pause and resume

9. On Wi-Fi, tap Download on **Extra languages** (smallest pack, about 4 MB).
10. Check the confirm prompt shows the pack name and size.
11. Confirm. Check progress moves and then the pack shows Installed.
12. Check the pack is usable: change the language in Settings to a non-English
    language and confirm menu/HUD text is translated. Change back to English.
13. Tap Download on **Music** (about 244 MB). While it is downloading, tap
    Pause. Check the status shows Paused and the progress stops.
14. Close the app fully (recent apps > swipe away), reopen it, open Content
    packs. Check Music shows Paused with the same progress, and tap Resume.
15. While Music is downloading, tap Pause then Cancel (or Delete partial).
    Check the partial file is gone and the pack returns to Not installed.
16. Download **World maps** and **High resolution textures** the same way.
    Check each installs and reports its size/total used.

## 4. Pack effects and fallbacks

17. With all four installed, restart the app. Check the login screen and a new
    world load with no errors.
18. Music: title/menu or in-world music plays (sound on, media volume up).
    Remove the music pack later and check the game still runs with no music.
19. High resolution textures: blocks/mobs look sharper than base. Remove it
    and check base textures are used with no crash.
20. World maps: open the map and check the prebuilt map appears. Remove it,
    create a new world, check the map is generated with no crash.
21. Extra languages: switch to another language and back. Remove it while on a
    non-English language and check the game falls back to English after
    restart with no crash.
22. Check the asset priority when packs overlap (if visible): high resolution
    textures, extra languages, world maps, music.

## 5. Delete and in-use confirmation

23. While in a world that uses a pack (for example Music enabled, or
    non-English language, or high resolution textures, or world maps), try to
    delete that pack in Content packs. Check a confirmation appears first and
    Cancel keeps the pack.
24. Confirm delete. Check the pack is removed, total used drops by its size,
    and the game keeps running with the fallback (silence, English, base
    textures, generated map).
25. Delete a pack that is not in use and check no extra confirmation is needed
    (or only the normal one).
26. After deleting, check no leftover `*.part` or `*.tmp` files remain in the
    app files `packs` folder.

## 6. Mobile data and Wi-Fi-only

27. Turn off Wi-Fi, use mobile data, and open Content packs. With Wi-Fi-only
    enabled (default), tap Download. Check the download is blocked with a
    clear message and does not start.
28. Turn off "Wi-Fi only" in the pack settings (or Settings > Content packs),
    still on mobile data, and tap Download on a small pack. Check a mobile data
    warning/confirm appears before it starts. Cancel, then allow it and check
    it downloads.
29. Turn Wi-Fi back on for the remaining tests.

## 7. Low space and peak-space check

30. Pick a pack and check the low-space message with less free space than the
    peak. Easiest: use Music (needs about 507.8 MB free at the peak). Fill the
    phone storage (or use a small test folder/system setting) so free space is
    below 507.8 MB but above 243.7 MB, for example about 300 MB free. Tap
    Download on Music and confirm.
31. Expected: the download does **not** start, and a clear message says there
    is not enough free space for the Music pack, showing the peak (491.8 MB
    peak: 243.7 MB download + 248.1 MB unpacked + 16 MB spare) and how much is
    free.
32. Free enough space (at least 508 MB free) and start Music. Check it
    downloads, installs and does not fail while extracting.
33. Also check the first-run base extraction low-space message: with very low
    free space on a fresh install (base unpack about 167 MB plus 32 MB spare),
    the app shows a clear message instead of dying silently.

## 8. Failure, checksum and network loss

34. Turn off network while a pack is downloading. Check the download fails
    with a clear message, keeps the partial file, and Resume works after the
    network returns.
35. Optional checksum test: if the manifest/zips can be changed on a test
    release, corrupt one zip byte and check the game says the file is damaged
    and removes the partial file instead of installing it.
36. Check the pack list still loads when `asset-packs.json` is unreachable
    (airplane mode): it shows a clear error and the rest of the game still
    works.

## 9. Logs and result

37. Capture `files/amalgam-boot.log`, `files/userdata/amalgam/startup.log`
    and `adb logcat -d | grep -i amalgam` after the pass.
38. Report for each step: pass/fail, phone free space before/after, pack sizes
    shown on screen, any error text, and whether the **Content packs** button
    appeared on the login screen.
