# Amalgam: The Shattered Realms - Game Modes Design

Status: implemented for the 0.1.1 `game-modes` branch (source of truth: this document plus `common/src/world_mode.rs`).
Audience: players, server admins and developers.

This document describes three per-world modes: **Survival**, **Creative** and **Hardcore**.
It starts from what the 0.1.1 repository actually contains, then gives the exact rules and numbers of each mode, and ends with the ten largest play-loop gaps that remain.

---

## 1. Survey of what exists today

The modes are built on top of the real 0.1.1 content. Nothing in this list was invented for the modes; each item is a real system in the repository.

### 1.1 Characters and progression

- **Races (6):** Human, Orc, Dwarf, Elf, Draugr, Danari (`assets/voxygen/i18n/en/common.ftl` species keys; `common/src/comp/body.rs`).
- **Classes:** 13 class definitions in the asset tree (`assets/common/classes`) plus the four class paths Warrior, Ranger, Mage and Rogue offered by the `/class` command and the class shrine (`common/src/cmd.rs`, `server/src/cmd.rs` `handle_class`). The character-creation book, class skill tree and outfit selection were added in the 0.1.1 merge wave and are not changed by this branch.
- **Skills and stats:** skill trees, stats, buffs, poise, energy, combo and class abilities exist in `common/src/comp` and `common/src/states`. The HUD diary shows character, skills, recipes and bestiary (`voxygen/src/hud/diary.rs`).
- **Tech eras:** the Seamforge research system (`comp::TechEra`) lets a character advance an era by spending materials.

### 1.2 Items, crafting and tools

- **Item catalogue:** `common.items.*` asset tree, loaded by `common::comp::inventory::item::try_all_item_defs()` / `all_items_expect()`. This is the real list used by the Creative item picker.
- **Tool tiers and durability:** tools have quality and material tiers; mining uses `common::mining::required_hits(rule, profile, tool, quality)` and `mining::profile_for_block`, so a block needs more hits with a weak tool and fewer with a strong one. Tool durability (`Item::durability_lost`, `increment_damage`) is already applied on mining, gathering and combat use.
- **Crafting stations:** the world already places real crafting sprites (crafting benches, forge, anvil, seamforge, campfire, cooking and survival stations) and the recipe list is data-driven in `assets/common/recipes`.
- **Wood -> iron -> steel progression:** bronze, iron and steel ingots already exist (`Material::Bronze/Iron/Steel`, `common.items.mineral.ingot.*`), with wood/stone starter tools and recipes in the asset tree. The modes do not rebalance these recipes; they reuse them.

### 1.3 Survival content already present

- **Food and farming:** `assets/common/recipes/survival/crops_food.ron`, the Survival garden plot and cooking actions (`common/src/survival.rs`, `server/src/events/survival.rs`, HUD survival cooking panel). Food uses the `ItemKind::Consumable` component with `ConsumableKind::Food`, `ComplexFood` and `Drink`.
- **Rest:** characters can sit (`CharacterActivity`/`Stance`, `CharacterState::Sit`). Up to 0.1.1 sitting only changed the pose and animation.
- **Death and respawn:** characters have `Health`, downed state and a `Respawn` control event; the server handles `RespawnEvent`; `/respawn` sends the player to their waypoint. There was no per-world death rule and no hunger or thirst.
- **Day and night:** `TimeOfDay`, `DAY_LENGTH_DEFAULT` (day length is a world setting) and the night check used by the rest of the server. Up to 0.1.1 night changed light and mob spawns but had no mode-specific damage.
- **Per-character Hardcore component:** `comp::Hardcore` already existed and deletes a hardcore character on logout. It is a character flag, not a world mode; world Hardcore in this document is separate and saved on the world.

### 1.4 World content and simulation

- **Real world generators and content:** overworld biomes, sites, civs, NPCs, wildlife spawn tables (`assets/world/wildlife`), dungeons, sky caves, ocean, navy, mythic beasts, Hearthwake delve bosses, kingdom claims, structures, farms, town buildings, wiring, rtsim economy and quests. The 0.1.1 merge wave added mythic beasts, sky caves, navy/pirates, ocean and Hearthwake, and the release notes list them (`docs/amalgam/RELEASE_BUILD_0.1.1.md`).
- **Mobs:** over 260 mob entries (`assets/common/overworld_art/mob_art.ron`, `common/tests/overworld_mobs.rs`), with NPC names and `get_npc_name`.
- **Saved world:** singleplayer worlds live in `singleplayer_worlds/<world>/` with `meta.ron` (V1 and V2 before this branch; V3 now adds `mode` and `dead`) and, once generated, `map.bin`. Server worlds keep settings in `server_config/settings.ron` and saves in `saves/`.
- **Existing admin/chat commands used by the modes:** `/give_item`, `/spawn`, `/time`, `/weather_zone`, `/respawn`, `/kill`, `/class`, `/sky`, `/set_waypoint`, `/rollback_edits` and the kingdom/building commands. The command enum is `common::cmd::ServerChatCommand`.
- **Editing rules:** the server has build areas, claim permissions (`terrain_editing::check_edit_permission`), a per-player edit rate limit (`max_edits_per_second`), a reach check (`MAX_INTERACT_RANGE`), `BlockChange` for per-tick block edits and `TerrainGrid` for reading live blocks. Terrain persistence can journal edits (`server/src/terrain_persistence.rs`).

### 1.5 What did not exist before this branch

- No world-level mode field and no mode UI in the singleplayer world selector.
- No hunger, thirst, starvation or dehydration.
- No Creative flight, instant break, item palette or structure clone/delete commands.
- No Hardcore world death lock, dead marker in the world list or respawn block.
- No achievement subsystem anywhere in the tree (the modes still carry the rule "achievements off in Creative" as a `WorldMode::keeps_achievements` flag so a future achievement system can respect it).

---

## 2. Shared mode model

All modes are defined in `common/src/world_mode.rs` so that client, server and tests agree on every number.

### 2.1 Storage

Each world stores its mode twice:

1. **`meta.ron` (V3, singleplayer):** `mode: WorldMode` and `dead: bool`, written next to `name`, `gen_opts`, `seed`, `day_length`. V1 and V2 worlds load with `mode = Survival`, `dead = false` and are rewritten as V3 when saved.
2. **`world_mode.json` (live state, all worlds):** `{ "mode": "...", "dead": false }`. The server writes this file when a Hardcore player dies or when an admin changes the mode; voxygen reads it when loading the world list (`load_or_init_mode_state`) and writes it when the mode is changed in the mode settings screen. A dead Hardcore world therefore stays locked after a restart or reload.

Server mode comes from `server::Settings::singleplayer(world_dir)`, which reads `world_mode.json`; multiplayer servers take `GameplaySettings.mode` from `server_config/settings.ron` (serde default: Survival). The server syncs the active mode to clients as the `ActiveWorldMode` component on the player entity; clients read it to show the pause-menu mode buttons, Creative palette and hunger/thirst HUD.

### 2.2 Mode table

| Rule | Survival | Creative | Hardcore |
| --- | --- | --- | --- |
| Purpose | The normal game | Free building and testing | Survival with one life |
| Player damage | Normal | None (negative health changes are dropped) | Normal, night x1.25 |
| Night incoming damage | x1.10 | x1.00 | x1.25 |
| Healing from food/consumables | x1.0 | N/A (full health) | x0.5 |
| Hunger/Thirst drain multiplier | x1.0 | 0 (needs removed) | x1.5 |
| Respawn after death | Allowed | Allowed | Blocked; world marked dead |
| Death ends the world | No | No | Yes, saved to `world_mode.json` |
| Mode switching | To/from Creative in the mode settings screen | To/from Survival in the mode settings screen | Locked forever |
| Drops from mining | On | Off | On |
| Achievements | On | Off (flag reserved; no subsystem yet) | On |
| Edit reach | 5.5 blocks | 64 blocks | 5.5 blocks |
| Edit rate limit | Server setting | `max(server setting, 256)` per second | Server setting |
| Block break | Normal hits via tool tier | 1 hit | Normal hits via tool tier |
| Item use on placement | Consumes 1 | Does not consume | Consumes 1 |
| Flight | No | Yes (`CanFly` component) | No |
| Health and energy | Normal | Full health and energy every tick | Normal |
| Sleep/rest | Sitting stops hunger/thirst drain | N/A | Sitting stops hunger/thirst drain |
| World list marker | `[Survival]` | `[Creative]` | `[Hardcore]`, `[DEAD]` after death |

Numbers live as functions on `WorldMode`: `takes_damage`, `instant_break`, `unlimited_items`, `keeps_drops`, `keeps_achievements`, `allows_respawn`, `allows_mode_switch`, `heal_multiplier`, `needs_decay_multiplier`, `night_damage_multiplier`, `edit_reach`, `max_edits_per_second`.

### 2.3 Base survival needs (implemented in this branch)

Hunger and thirst are real components now, replacing the "missing piece" noted in the survey:

- `common::world_mode::SurvivalNeeds { hunger: f32, thirst: f32 }`, default 100/100.
- **Hunger drain:** 100 points in 40 minutes = `100 / 2400 = 0.0417` per second at multiplier 1.
- **Thirst drain:** 100 points in 30 minutes = `100 / 1800 = 0.0556` per second at multiplier 1.
- Hardcore multiplies both drains by 1.5; Creative has no needs component (and the tick system removes it).
- **Resting (sitting) stops the drain entirely.** There is no bed/sleep cutscene in 0.1.1; sitting is the implemented rest action.
- **Food restores** 35 hunger and 10 thirst, multiplied by the mode heal multiplier. **Drink restores** 40 thirst and 10 hunger, multiplied by the mode heal multiplier. Hardcore therefore restores half.
- **Starvation/dehydration:** at 0 hunger or 0 thirst the player takes 1.0 damage per second through a `HealthChangeEvent` (so damage rules still apply; Creative has no needs).
- **Rest healing:** sitting heals 0.25 health per second times the mode heal multiplier.
- Needs are saved per player UUID to `survival_needs.json` via `server::world_mode::NeedsStore`, so they survive logout/restart without a database migration. The server tick system (`server/src/sys/world_mode.rs`) syncs `ActiveWorldMode`, updates `SurvivalNeeds`, adds/removes `CanFly`, keeps Creative players at full health/energy and writes needs periodically.

### 2.4 Saved data summary

| Data | Where | Written by |
| --- | --- | --- |
| World mode (list copy) | `meta.ron` V3 `mode` | voxygen world selector |
| Dead flag (list copy) | `meta.ron` V3 `dead` | voxygen world selector |
| Live mode and dead lock | `world_mode.json` | server on death/command; voxygen on mode change |
| Hunger and thirst | `survival_needs.json` | server tick system |
| Terrain edits | Existing world/terrain persistence | server (unchanged) |
| Characters, inventory, skills | Existing DB/character saves | server (unchanged) |

---

## 3. Survival mode

### 3.1 Who it is for

New players and players who want the intended Amalgam loop: explore, gather, craft, eat, drink, build and fight through day and night.

### 3.2 What differs from the other modes

- It is the normal game rules with hunger, thirst, rest, night danger and respawn active.
- No free flight, no instant break, no item palette; placement consumes items and mining drops items.
- The early game wires existing systems instead of replacing them: wood/stone tools -> bronze/iron/steel ingots and tools via existing recipes; garden plots and cooking recipes from `crops_food.ron`; campfires; class shrines and skills; waypoints for respawn.

### 3.3 Exact rules and numbers

- Damage/healing multipliers: x1.0.
- Hunger/thirst drain: base rates above, x1.0; sitting stops drain.
- Night (20:00-05:00 in server time): incoming damage x1.10.
- Starvation damage: 1.0/s at zero hunger or thirst.
- Rest healing: 0.25/s while sitting.
- Respawn: allowed after death through the normal respawn flow / `/respawn` to the player's waypoint; the world is not marked dead.
- Mining/placing: existing reach (`MAX_INTERACT_RANGE`, mode value 5.5), rate limit from server settings, permission and claim checks unchanged, drops on, items consumed on placement. Tool tier and durability rules unchanged.

### 3.4 UI

- **World select:** `[Survival]` next to the world name; the mode settings panel has Survival selected and shows the Survival early goals line.
- **Pause menu:** standard menu (no Creative buttons).
- **HUD:** hunger and thirst line (`Hunger N / Thirst N`) and the early goals hint key `hud-survival-goals`. `/survival_goals` prints the same early goals in chat: gather wood, craft tools, eat and drink, build a shelter, set a waypoint.

### 3.5 What is saved

Mode `Survival` and `dead = false` in `meta.ron` and `world_mode.json`; hunger and thirst per character in `survival_needs.json`; everything else through the existing character and world saves.

### 3.6 Multiplayer interaction

A multiplayer server has one `GameplaySettings.mode` for all players. A Survival server accepts players of any client; the server rules win (clients only read `ActiveWorldMode` for UI). Mode changes are admin-only (`/world_mode survival|creative`, Admin role) and are refused for Hardcore or dead worlds.

---

## 4. Creative mode

### 4.1 Who it is for

Builders, players who want to test designs or show the world to friends, and players who want a sandbox without hunger or danger.

### 4.2 What differs

- Free flight, no damage, instant block break, no item consumption, reach 64, fast edit rate, no hunger/thirst, full health and energy.
- Full item pick menu with search in the Creative palette, unlimited stacks in practice (placement never consumes and the palette gives items in stacks of 64; "unlimited" means blocks and items are not used up when placed).
- Time and weather control, mob/NPC spawn, clone and delete structure tools from the palette.
- Mining drops are off.
- Achievements are off while Creative is active; the world list shows `[Creative]` and the mode settings panel says drops and achievements are off while Creative is active.
- Creative can be switched back to Survival from the pause menu (and from the mode settings screen in world select); the switch is saved.

### 4.3 Exact rules and numbers

- **Flight:** `CanFly` is added to Creative players by the server tick system. In `common/systems/src/phys/mod.rs`, entities with `CanFly` ignore gravity, hold vertical speed at 0 when no vertical input, rise at up to 10 m/s when vertical move input is positive and descend at up to 10 m/s when it is negative; horizontal movement stays in the normal movement states. Swim-up/swim-down keys drive the vertical input (default controls bind these keys; on the ground Jump also works through normal movement).
- **No damage:** in `server/src/events/entity_manipulation.rs`, any negative `HealthChangeEvent` on a player in Creative is dropped before it applies.
- **Full health/energy:** the Creative tick sets player health and energy to full each tick.
- **Instant break:** `MineBlockEvent` uses `required_hits = 1` in Creative regardless of tool tier or block hardness and skips the tool/reach/rate checks that would slow building.
- **No drops:** mining drop item is `None` in Creative; bonus drop rolls are therefore also off.
- **No item use:** `PlaceBlockIntentEvent` skips inventory consumption in Creative.
- **No permission/reach block:** Creative skips the claim/build-area permission check and the `can_reach_block` check, and uses reach 64 (`WorldMode::edit_reach`), while ordering and invalid-target checks stay. Rate limit becomes `max(configured, 256)` edits per second.
- **No needs:** `SurvivalNeeds` is not attached/removed for Creative, and the tick removes it if present. No starvation or rest healing.
- **Big build area / no collapse:** existing terrain and build areas are used; Creative reach 64 and rate 256 make large builds practical, and there is no structural collapse system in 0.1.1 to disable. Kingdom claim checks are skipped for Creative edits so a Creative builder is not blocked by claims.
- **Time and weather:** palette buttons send `/time morning`, `/time night`, `/weather_zone clear|rain|storm 500 600` (existing commands).
- **Spawn mobs/NPCs:** palette spawn buttons send `/spawn enemy <entity> 1` (existing command uses the real entity config names, e.g. `common.entity.wild.peaceful.sheep`, `common.entity.wild.aggressive.wolf`).
- **Clone/delete structures:** new commands `/clone_structure <dx> <dy> <dz> [radius]` copies a cube of radius around the player (default 4, max 32) to the offset using `TerrainGrid` reads and `BlockChange` writes; `/delete_structure [radius]` clears the cube to air. Both are admin commands and are called by the palette with defaults offset `0 8 0` radius 4 and radius 4.

### 4.4 UI

- **World select:** `[Creative]` next to the world name; the mode settings panel shows Creative selected, its description ("Free flight, no damage, instant break, unlimited items and build tools. Drops and achievements are off while Creative is active.") and the Creative goals line. Creative can be chosen before first generation and switched Survival <-> Creative in the mode settings panel at any time on a non-Hardcore, non-dead world.
- **Pause menu:** in Creative the pause menu adds **Creative Palette** and **Switch to Survival**. Switch to Survival sends `/world_mode survival` and closes the menu.
- **Creative palette:** overlay with a search box (`TextEdit`) over all `common.items.*` asset ids, up to 16 matching item buttons (press gives 64 via `/give_item`), buttons for time day/night, weather clear/rain/storm, spawn sheep/wolf, clone structure, delete structure, and Close.
- **HUD:** hunger/thirst line is hidden; Creative players see the normal HUD.

### 4.5 What is saved

Mode `Creative` in `meta.ron` and `world_mode.json`; a switch back to Survival is saved immediately. Structures and terrain edits persist through the existing world/terrain persistence. Palette inventory gains are normal items (Creative only prevents consumption on placement; items themselves are saved with the character).

### 4.6 Multiplayer interaction

On a Creative server all connected players get Creative rules; admin status still gates `/give_item`, `/spawn`, `/time`, `/weather_zone`, `/clone_structure`, `/delete_structure` and `/world_mode`. On a mixed multiplayer server the mode is server-wide, not per player: a Survival server does not let a client fly or break instantly. Creative does not change other players' Survival worlds; switching is refused when the world is Hardcore or dead.

---

## 5. Hardcore mode

### 5.1 Who it is for

Experienced players who want one life and a permanent record of how far they got.

### 5.2 What differs

- Survival rules with harder food and healing, faster hunger/thirst, deadlier night and no respawn.
- Death ends the world: the server writes `dead = true` to `world_mode.json` on player death and blocks `RespawnEvent`; the singleplayer world list reads that file and shows `[Hardcore] [DEAD]`, hides the Play button and shows "This Hardcore world ended. It can be viewed but not entered." The world settings remain viewable (only mode buttons are disabled).
- The mode is locked: Hardcore cannot be switched to or from. A non-generated world can be created as Hardcore only through the confirmation screen.

### 5.3 Exact rules and numbers

- Healing from food/consumables: x0.5; rest healing x0.5.
- Hunger/thirst drain: x1.5 (hunger 100 in ~26.7 minutes, thirst 100 in 20 minutes).
- Night incoming damage: x1.25.
- Starvation damage: 1.0/s (same event path, defence applies).
- Respawn: `RespawnEvent` is refused in Hardcore; on death `DestroyEvent` calls `world_mode::record_world_death` and the state file is marked dead before the world can be re-entered.
- Mode switch: `WorldMode::allows_mode_switch()` is false; `switch_world_mode` and `/world_mode` refuse; the world list disables the mode buttons.
- World list: dead worlds show the warning text and no Play button; `singleplayer::run` also refuses to start a dead world as a second guard.
- Existing per-character `comp::Hardcore` (deletes hardcore characters on logout) is untouched and independent.

### 5.4 UI

- **Creation:** choosing Hardcore in the mode settings panel opens a confirmation overlay: "Hardcore gives you one life. Death ends the world and it can never be entered again." Yes applies Hardcore, No cancels. Hardcore can only be chosen before the world has been generated.
- **World list:** `[Hardcore]` marker; after death `[Hardcore] [DEAD]`, red dead description, no Play button.
- **Pause menu/HUD:** standard Survival HUD with hunger/thirst line; no Creative buttons.
- **Mode settings panel:** shows the goals line and "Hardcore worlds cannot change mode."

### 5.5 What is saved

`mode = Hardcore` and `dead = true` in `world_mode.json` and copied into `meta.ron` V3 on save. On reload `load_map` reads `world_mode.json` over the meta copy, so the dead lock survives restarts. Needs are saved as in Survival.

### 5.6 Multiplayer interaction

A Hardcore multiplayer server has one shared mode. Any player death in it marks the world dead on disk and locks respawn for everyone; an admin cannot switch it out of Hardcore. Other servers and worlds are unaffected.

---

## 6. Ranked top 10 play-loop gaps (what still needs work)

Each gap is grounded in the real 0.1.1 code; sizes are rough effort (small: days, medium: weeks, large: months of one developer).

1. **No guided first-hour objective chain (medium).** The modes now show an early-goals line and `/survival_goals`, but the HUD tutorial (`voxygen/src/hud/tutorial.rs`) is still a small event tutorial and there is no quest that walks a new player from wood to tool to food to shelter. A new player sees a huge world, many crafting sprites and no ordered next step.
2. **No bed/sleep or spawn-point system (medium).** Sitting stops needs drain and respawn uses the waypoint, but there is no bed block, no sleep-to-skip-night and no per-bed spawn. New players die at night far from their waypoint and have to walk back.
3. **Crafting progression is not surfaced (medium).** Recipes, stations, bronze/iron/steel and tool tiers exist in assets and the diary, but there is no clear in-game "what can I make next / where is the station" progression. Players must guess which station and materials unlock the next tier.
4. **No achievement system (medium).** Creative carries `keeps_achievements = false`, but 0.1.1 has no achievements at all, so "achievements off in Creative" cannot yet be observed by players and long-term goals are missing.
5. **Survival cooking/garden loop is isolated (medium).** `survival.rs`, `crops_food.ron` and the cooking panel work, but hunger/thirst are new and food is mostly optional; there is no spoilage, no crop growth feedback loop tied to needs, and no clear reason to farm beyond healing.
6. **Item/economy balance across the merge wave is unmeasured (large).** 0.1.1 merged mythic beasts, sky caves, navy, ocean and Hearthwake; loot tables, drop rates, rtsim economy and tool-durability costs were not rebalanced for a single coherent loop. A new player can meet wildly different reward scales.
7. **Night danger is thin (small to medium).** Night now raises damage x1.10 (x1.25 Hardcore), but there is no dedicated night mob wave, no light/shelter safety check and no warning countdown. Night is darker and slightly more painful, not yet a real survival phase.
8. **World list and persistence are singleplayer-centric (medium).** Mode selection, dead-world UI and V3 `meta.ron` live in voxygen's singleplayer selector; a multiplayer server has one `GameplaySettings.mode` and no per-world mode screen. Admins must edit `/world_mode` in chat, and the server has no mode-config UI.
9. **Clone/delete structure tools are basic (small to medium).** `/clone_structure` copies only a cube around the player with axis offset and `/delete_structure` clears a cube; there is no preview, rotation, named storage or undo. Creative building is usable but clumsy for large works.
10. **Creative palette commands are admin-only in multiplayer (small).** On a singleplayer Creative world the player is admin so everything works; on a multiplayer Creative server non-admin players get the palette but `/give_item`, `/spawn`, `/time`, `/weather_zone`, `/clone_structure` and `/delete_structure` are rejected by role. Allowing these commands for Creative-mode players or adding a dedicated Creative permission is the next step.

---

## 7. Round 2 overworld features (same branch)

These six features are overworld-only and work with the same mode model. Shared rules live in `common/src/overworld_guide.rs`, `common/src/trader.rs` and `common/src/world_mode.rs`.

### 7.1 Survival starter guide (HUD)

- Three goals shown one at a time, in order: **Get wood** (pick up or chop a log; item id matches log/wood/twigs/branch/stick), **Make a tool** (hold a real `ItemKind::Tool`), **Find a town** (`client.current_site()` is a Settlement).
- The HUD checks every 0.25 s, ticks the current goal when done and advances to the next; after all three the guide is gone.
- It is never shown in Creative (`ActiveWorldMode` check) and does not advance while Creative.

### 7.2 Death line

- `common::overworld_guide::death_line` formats the killer name and damage type in plain words, for example `Killed by a wolf (melee)` or `Fell from a height`; unknown causes fall back to `Died`.
- `server/src/events/entity_manipulation.rs` (`DestroyEvent`) builds the line from the real `DamageSource` and attacker stats/alias, stores it in the synced `DeathNotice` component on the player and sends the same line to the player in chat.
- `voxygen/src/hud/skillbar.rs` shows the line on the death screen (fallback `Died`).
- Unit test: `common::overworld_guide::tests::death_line_names_killer_and_type`.

### 7.3 Difficulty setting (Peaceful, Normal, Hard)

- `Difficulty` lives in `common/src/world_mode.rs`; `WorldModeState.difficulty` is saved in `world_mode.json` and `meta.ron` V3. World list shows `[Mode | Difficulty]`.
- **Peaceful:** hostile spawns (Enemy and Wild) are removed in `handle_create_npc`; damage from Enemy/Wild attackers is dropped for players in `HealthChangeEvent`.
- **Normal:** unchanged.
- **Hard:** hostile damage to players x1.5; extra wolf spawns near players at about 0.06 per second per player (`server/src/sys/overworld.rs`).
- **Hardcore ignores the setting:** `effective_difficulty` always returns Hard for Hardcore.
- Changed in the world-select mode settings panel (three buttons, saved through `set_world_difficulty`) or with `/difficulty <peaceful|normal|hard>` (Admin role; singleplayer player is admin).

### 7.4 Early coins and the starter trader

- Constants and prices: `common/src/trader.rs`. The starter trader is spawned once at the first-town `SpawnPoint` in `server/src/sys/overworld.rs` using the real `common.entity.village.merchant` config. `TraderNear` is synced within 40 blocks.
- Trade commands/buttons use real `common.items.utility.coins`:
  - **Sell junk:** twigs 1, stones 1, rock 1, animal hide 3, leather strips 4 coins each.
  - **Buy tool:** steel pickaxe for 18 coins.
  - **Buy food:** cooked fish for 4 coins.
  - **Repair:** full repair of one worn item with durability for 6 coins (`Inventory::repair_item_at_slot`).
- The HUD trade page (`voxygen/src/hud/trader.rs`) opens when the player is near the trader and shows the prices and buttons; each button sends `/trader ...`. If the player cannot pay, no coins are taken and chat shows a clear line from `cannot_afford_line`, e.g. `You need 18 coins for that, but you have 3.`
- Works with `/trader <prices|sell|buy tool|buy food|repair>` and checks the player is within range of the first town.

### 7.5 Spawn point (bed or waystone)

- One saved spawn per world in `world_spawn.json` (`WorldSpawn { pos: Option<[f32;3]> }`), synced as `WorldSpawnPoint`.
- `/set_spawn` succeeds when the player stands within 5 blocks of a bed sprite (bedrolls, woodland beds, cliff beds, coastal beds) or carries the waystone item `common.items.utility.waystone`. Otherwise it returns: `You must stand near a bed or carry a waystone to set your spawn.`
- On death `RespawnEvent` prefers the saved world spawn, then the player's waypoint, then the first-town spawn. `/respawn` still uses the waypoint.
- The map shows `Spawn: N m direction`.

### 7.6 First dungeon marker (map and compass)

- `nearest_delve_or_nest` and `guide_marker_line` in `common/src/overworld_guide.rs` pick the nearest delve/nest marker (Delve, Cave, Gnarling, Adlet, Haniwa, ChapelSite, Terracotta, DwarvenMine, Cultist, Sahagin, VampireCastle, Myrmidon) to the saved spawn (or the player position if no spawn is set).
- The map shows `Nearest delve/nest: <name>, N m <direction>`; the HUD compass line (`hud-compass-guide`, top-left of the HUD) shows the same name, distance and direction in all three modes.

### 7.7 Round 2 commands and tests

- New commands: `/difficulty [peaceful|normal|hard]`, `/set_spawn`, `/trader [prices|sell|buy tool|buy food|repair]`.
- Tests: `death_line_names_killer_and_type`, `starter_goals_are_three_and_ordered`, `nearest_delve_is_found_and_direction_named` in `veloren-common`; `difficulty_keys_and_hardcore_override`, `world_spawn_is_saved_and_loaded` in `world_mode` tests; `junk_prices_are_sane`, `cannot_afford_line_is_clear` in `common::trader`; command list sorted test still covers the new keywords.

### 7.8 Round 2 not verified without a window

- HUD layout of the starter guide, compass line, death line and trader page was compiled only; positions may need tuning after a visual check.
- The starter trader spawn, auto-opening trade page, real wolf spawns on Hard and Peaceful spawn removal were not played in a live game.
- Bed proximity detection and waystone item carry were not tested in a played world.
- Map text layout for spawn distance and delve guide was not viewed.

---

## 8. Test coverage added by this branch

- `common::world_mode::tests`: mode key round trip; Hardcore death saved and still locked after reload (and second death is a no-op, dead world cannot switch mode); Survival is not marked dead after a death and can switch to Creative; needs decay/rest/heal numbers including Hardcore and Creative multipliers. (4 tests in `veloren-common`.)
- `server::world_mode::tests`: Hardcore world record+reload lock; Survival not dead; needs store round trip. (3 tests in `veloren-server`.)
- Existing `common::cmd` sorted-command tests cover the new command keywords and argument specs.

## 9. Not verified without a live client

- In-game look and layout of the new world-select mode panel, Hardcore confirmation overlay, Creative palette, pause-menu buttons and hunger/thirst text were checked only by compilation, not visually.
- Creative flight input mapping on a real keyboard (whether the default SwimUp/SwimDown keys are comfortable alongside Jump) was not played.
- Multiplayer Creative non-admin command permissions, join flow and mode sync were not run with a live client.
- Hardcore death by real gameplay (rather than unit tests on the state file and handler code) was not played.

---

## 10. Round 3 overworld story and quests (same branch)

This round owns the overworld story only. All quest content is data; no quest is hardcoded in Rust. The single source of truth is `assets/common/quests/overworld.ron`, interpreted by `common/src/quests.rs`.

### 10.1 Data format

`OverworldStory` has three lists and a boss entry:

- **Chapters (12):** `number`, `name`, `summary`, `first_quest`. The twelve overworld chapters are:
  1. Embers of the First Town (playable)
  2. The Old Road West
  3. Whispers in the Wood
  4. The Quarry Below
  5. Tides of the Coast
  6. The Broken Watchtower
  7. Kingdom of Ash and Iron
  8. The Hollow Peaks
  9. The Sunken Vault
  10. Storm over the Reach
  11. The Gathering Dark
  12. Dawn of the Overworld
  Chapters 2-12 are outline entries (`outline: true` quests) with name, summary and a `first_quest` id; they are not accepted yet.
- **Givers:** `id`, `name`, real `entity_config` (merchant, blacksmith, chef, guard, herbalist) and an `offset` from the first-town spawn point.
- **Quests:** `id`, `name`, `summary`, `chapter` (0 for side quests), `giver`, `outline`, `requires`, `steps`, `rewards`, `show`, `repeatable`, `cooldown_secs`.
  - Steps have plain `text` and an action: `Talk { giver }`, `Fetch { item, count }`, `Kill { target, count }`, `Reach { place, radius }`, `Build { place, radius, count }`, `Deliver { giver, item, count }`.
  - Rewards: `coins`, `items` (`item`, display `name`, `count`), `xp`.
  - `show`: `journal`, `map_marker`, `hud_tracker`.
- **Boss:** `id`, `name`, real `entity_config`, `loot_table`, `reset_secs` (300 seconds).
- Named places: `first_town` (server `SpawnPoint`) and `boss_lair` (the nearest real overworld dungeon site, resolved on the server with `world.civs().sites().filter(|s| s.is_dungeon())`).

### 10.2 Chapter 1 playable chain (8 quests)

All eight quests start in the first town, each requires the previous one, and use real NPCs spawned from the listed village entity configs near the first-town spawn point:

1. **Embers of the First Town** (Mara the Trader): talk to Mara, collect 3 hardwood logs. Reward: 15 coins, 1 cooked fish, 20 XP.
2. **Hands of the Smith** (Bram the Smith): talk to Bram, bring 3 stones. Reward: 20 coins, 1 stone pickaxe, 25 XP.
3. **The Town Kitchen** (Tilda the Cook): talk to Tilda, collect 2 apples. Reward: 15 coins, 2 cooked fish, 20 XP.
4. **Raise the Roof** (Tilda the Cook): talk to Tilda, place 1 block near the first town. Reward: 25 coins, 2 leather strips, 25 XP.
5. **Wolves at the Gate** (Odo the Guard): talk to Odo, defeat 3 wild creatures. Reward: 30 coins, 1 cooked meat, 40 XP.
6. **The Road to the Lair** (Odo the Guard): talk to Odo, reach the dungeon lair (80 m radius). Reward: 25 coins, 2 apples, 30 XP.
7. **Shadows Below** (Wren the Herbalist): talk to Wren, defeat the Hollow Warden at the dungeon lair. Reward: 60 coins, 2 cooked fish, 60 XP.
8. **Dawn Over the First Town** (Mara the Trader): talk to Mara, bring 2 cooked fish. Reward: 80 coins, 3 cooked fish, 80 XP.

### 10.3 Boss

- `assets/common/entity/bosses/overworld_hollow_warden.ron` is the boss's own entity config. It references the `gigas_fire` body model and the loot table `common.loot_tables.creature.overworld.overworld_hollow_warden`.
- The boss spawns on the server at the resolved `boss_lair` position (the nearest real dungeon site to the first town).
- The boss's own drop table has coins, a crown of ash, a minor potion, cooked fish and leather strips.
- When any player kills "The Hollow Warden", the quest system sets a `boss_dead_until` timer for `reset_secs` (300 s) and then spawns a fresh boss at the same lair, so the fight is repeatable.

### 10.4 Five side quests

From town NPCs; three are repeatable with a 300 s cooldown, two are one-time:

- **Twigs for the Fire** (Mara, repeatable): bring 5 twigs. Reward 8 coins, 10 XP.
- **Fish Supper** (Tilda, repeatable): bring 2 cooked fish. Reward 12 coins, 1 cooked fish, 15 XP.
- **Stone for the Walls** (Bram, repeatable): bring 4 stones. Reward 12 coins, 1 apple, 12 XP.
- **Herbs for Wounds** (Wren, one-time): collect 3 cotton bolls. Reward 10 coins, 2 apples, 15 XP.
- **Watch the Road** (Odo, one-time): defeat 2 wild creatures. Reward 15 coins, 1 cooked meat, 20 XP.

### 10.5 Server systems and commands

- `server/src/sys/quest.rs` runs in `Phase::Create`. It spawns the data-defined town givers once with their data names, resolves the boss lair, spawns the boss, accepts any available quest whose giver the player stands within 5 m of, checks the current step of each active quest, advances steps, grants rewards (coins/items through `Inventory`, XP through `SkillSet::add_experience(SkillGroupKind::General, xp)`), saves progress to `overworld_quests.json`, and syncs an `OverworldQuestLog` component.
- Kill checks come from a hook in `DestroyEvent` (`server/src/events/entity_manipulation.rs`) that records victim name, wild/enemy alignment and boss flag for the killing player. Build checks come from the placed-block path in `PlaceBlockIntentEvent` (`server/src/events/interaction.rs`).
- Chat lines (`ChatType::CommandInfo`) on every change: `Quest accepted: <name>. <summary> Next: <step>`, `Quest advanced: <name>. Next: <step>`, `Quest finished: <name>. Reward: <coins/items/XP>`; abandoning gives `Quest failed: <name>.`
- `/story status` lists active quests and steps; `/story track <quest_id>` sets the tracked quest; `/story abandon <quest_id>` moves an active quest to the failed list. Existing `/quest` (ocean fishing quests) is unchanged.

### 10.6 Journal, map and compass

- **Journal:** press **Y** (`GameInput::Journal`, rebindable in Controls) to open `voxygen/src/hud/journal.rs`. It lists active quests with chapter, current step in plain words, progress count, distance in metres and compass direction to the next step target, plus a Track button per active quest. It lists Done and Failed quests below in a wrapped summary. Panel size is responsive to the window (`min(90% width, 720) x min(86% height, 680)`), uses the game font (`fonts.cyri`), wraps by word and places the Close button at the bottom; the layout targets both 1280x720 and 720x1600.
- **Map marker:** the tracked quest adds one extra marker (`MarkerKind::BossStory`, quest flag, always shown) at the tracked step target, labelled with the quest name and step description. It appears on the world map and minimap through the same `extra_markers` list used by delves.
- **Compass/HUD tracker:** when a tracked quest has a target position, the top-left compass line shows `Quest: <name> - <step> (<N> m <direction>)` and the nearest delve/nest line is the fallback when no quest is tracked.
- All display targets come from `OverworldQuestLog`, which is built from the quest's `show` flags (journal/map_marker/hud_tracker) and the server-resolved target position.

### 10.7 Round 3 tests and checks

- `common/src/quests.rs` tests: `data_format_has_twelve_chapters_and_real_content` (data format: 12 chapters, chapter 1 chain of 8, 5 side quests with repeatable/one-time mix, all six step kinds, givers exist, boss data non-empty); `step_checking_covers_every_kind` (step checking for all six kinds); `kill_targets_and_places_resolve` (kill target, place and distance/direction helpers); `reward_giving_adds_coins_and_items` (coins and real cooked-fish items granted into an empty inventory, XP sum); `quest_progress_tracks_accept_advance_finish_and_fail` (accept, fail, finish, one-time and repeatable cooldown rules).
- Command: `cargo test --release -j 1 -p veloren-common --lib quests`. Fixed RON array syntax: fixed-size arrays (`GiverDef.offset`) are stored as tuples `(x, y)` in the data file.
- Checks: `cargo check --release -j 1 -p veloren-common`, `-p veloren-server` and `-p veloren-voxygen` pass.

### 10.8 Round 3 not verified without a window

- The journal layout at 1280x720 and 720x1600, text wrapping, Track button clicks and Close button were compiled and unit-tested only; no window was opened.
- Real NPC giver spawn positions/names, auto-accept range, boss model/loot drops in a live world and the boss reset timer were not played in a live game.
- Step checking was verified with unit tests on observations and with the event hooks compiled, not by playing every step end to end (walking to givers, mining logs, placing blocks, killing wild creatures and the boss).
- The map marker rendering on the full map and minimap and the compass quest line were not viewed in a live client.

## 11. Round 4 overworld story depth and survival loop (same branch)

### 11.1 Chapters 2 to 6 (real quests and bosses)

- `assets/common/quests/overworld.ron` now holds 6 real chapters, 5 side quests, 12 daily quests and 6 outlines (chapters 7 to 12).
- Quest counts: ch1 8, ch2 7, ch3 7, ch4 6, ch5 7, ch6 6. Chapters 7 to 12 stay outline only and show the locked reason "Outline only: this chapter is not playable yet."
- New step kind `WieldKill { weapon, target, count }`: the killing blow must come from the active mainhand item named in the step. Used by `ch2_road_bandits` (2 wild with the starter sword) and `ch6_warden_arms` (3 wild with the starter sword). The starter sword is the reward of `ch2_bram_blade`.

| Ch | Boss | Where fought (place id) | Model | Entity file | Loot table | Reset |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | The Hollow Warden `hollow_warden` | Hollow Lair `hollow_lair` | `gigas_fire` | `assets/common/entity/bosses/overworld_hollow_warden.ron` | `assets/common/loot_tables/creature/overworld/overworld_hollow_warden.ron` | 300 s |
| 2 | The Road Reaver `road_reaver` | Old Road Camp `old_road_camp` | `haniwa_general` | `assets/common/entity/bosses/overworld_road_reaver.ron` | `assets/common/loot_tables/creature/overworld/overworld_road_reaver.ron` | 360 s |
| 3 | The Thornbound Stag `thornbound_stag` | Whispering Grove `whispering_grove` | `grolgar` | `assets/common/entity/bosses/overworld_thornbound_stag.ron` | `assets/common/loot_tables/creature/overworld/overworld_thornbound_stag.ron` | 420 s |
| 4 | The Quarry Colossus `quarry_colossus` | Old Quarry `old_quarry` | `gigas_frost` | `assets/common/entity/bosses/overworld_quarry_colossus.ron` | `assets/common/loot_tables/creature/overworld/overworld_quarry_colossus.ron` | 480 s |
| 5 | The Tide Ravager `tide_ravager` | Coast Cave `coast_cave` | `tursus` | `assets/common/entity/bosses/overworld_tide_ravager.ron` | `assets/common/loot_tables/creature/overworld/overworld_tide_ravager.ron` | 540 s |
| 6 | The Tower Warden `tower_warden` | Broken Watchtower `broken_watchtower` | `cultist_warlock` | `assets/common/entity/bosses/overworld_tower_warden.ron` | `assets/common/loot_tables/creature/overworld/overworld_tower_warden.ron` | 600 s |

- Places resolve on the server to real overworld dungeon sites: site rank N is the Nth nearest dungeon site to the first town (1 = nearest). A fallback point away from town is used when the world has no dungeon sites. Each boss has its own `BossState` timer (`dead_until`) in `QuestRuntime`.

### 11.2 Chapter gate

- Chapter N (2..6) opens only when every real quest of chapter N-1 is done. Locked chapters show a plain-words reason in the journal, e.g. "Finish Chapter 1: Ash on the Road first." Chapters 7 to 12 show "Outline only: this chapter is not playable yet." `available_quests` never offers quests of a locked chapter.

### 11.3 XP and levels

- Ladder (total quest XP): L1 0, L2 100, L3 250, L4 450, L5 700, L6 1000, L7 1350, L8 1750, L9 2200, L10 2700 (max level 10).
- XP per chapter: ch1 300, ch2 410, ch3 485, ch4 475, ch5 580, ch6 570. Total 2820 XP reaches level 10 at the end of chapter 6. After chapter 1 the player has 300 XP = level 3.
- Level gates on quests: ch2_old_road 3, ch2_iron_for_bram 4, ch2_reaver_fall 4, ch3_forest_track 5, ch3_stag_beacon 5, ch3_stag_fall 6, ch4_quarry_road 6, ch4_quarry_iron 7, ch4_colossus_fall 7, ch5_coast_road 8, ch5_ravager_prep 8, ch5_ravager_fall 8, ch6_watchtower_road 8, ch6_warden_arms 9, ch6_warden_fall 9.
- One level-gated shop item: cooked meat (`common.items.food.meat.beast_small_cooked`, key `meat`, 8 coins, needs level 3).
- The journal header shows `Level N | XP x / next | Day D`. Chat shows `Level up! You are now level N.` on level up. `/story status` shows level and XP.

### 11.4 Survival loop tie in

- Trader shop (`common::trader::SHOP`, 12 items): steel pickaxe 18, cooked fish 4, apple 3, hardwood log 3, twigs 2, stones 2, cotton boll 3, leather strips 6, iron ore 5, iron ingot 10, minor potion 12, cooked meat 8 (level 3).
- Trader buys (`common::trader::JUNK`, 14 items): twigs 1, stones 1, rock 1, animal hide 3, leather strips 4, hardwood log 2, apple 1, cotton boll 2, cooked fish 3, cooked meat 4, iron ore 3, iron ingot 6, minor potion 5, crown of ash 15.
- `/trader buy <key>` buys any shop item and checks the level gate; `/trader sell` sells all junk; `/trader prices` lists the shop and the buy list.
- Starting kit per class is unchanged: class weapon from character creation, minor potion, cheese and recipe groups.
- What a player has after chapter 1 (simulated with quest drops, trader only, starting float of 12 coins from selling gathered twigs and stones): 261 coins, 6 cooked fish, 1 stone pickaxe, 2 leather strips, 1 cooked meat, 4 apples, level 3 (300 XP). Quest coin rewards total 270; the player spends 21 coins at the trader (3 hardwood logs 9, 2 apples 6, 3 stones 6).

### 11.5 Daily set and side quests

- Daily pool (12 ids): daily_twigs_bundle, daily_apple_basket, daily_fish_order, daily_stone_cart, daily_log_pile, daily_cotton_sacks, daily_road_patrol, daily_gate_watch, daily_town_repairs, daily_herb_pick, daily_ore_sample, daily_fish_errand.
- Reset rule: 3 of 12 active per in-game day. `day = floor(TimeOfDay / 86400)`. Set index = `(day % 4) * 3 .. +3`, so days 0 to 3 cover all 12 quests and day 4 repeats day 0. On a new day `begin_day` clears daily quests from active, completed, failed and cooldowns, and chat announces the new day's set.
- Three repeatable side quests stay: side_twigs_for_fire, side_fish_supper, side_stone_for_walls (300 s cooldown each). Two one-time side quests stay: side_herbs_for_wounds, side_watch_the_road.

### 11.6 Journal polish

- The journal has two tabs: Quests and Chapters. Chapters shows 12 collapsed rows (title + status/reason, Open button). Open shows the chapter summary and its quest lines with a Back button. Quests shows active rows paged with Prev/Next and a short done/failed summary.
- Layout math lives in `common::journal_layout` and is shared with the widget. Layout test `twelve_chapter_list_fits_at_1280x720_and_720x1600` checks the 12 chapter list fits with no cut text at both sizes; `opened_eight_quest_chapter_fits_at_both_sizes` and `active_rows_and_pages_are_bounded` cover the detail view and paging.

### 11.7 Round 4 tests and checks

- `common/src/quests.rs`: data format, chapters 2 to 6 real and chained, bosses entity/model/loot/timer files, chapter gate, XP ladder and chapter XP, level gate reachability, step checking (including WieldKill), kill/place resolve, reward giving, progress accept/finish/fail, daily pool and reset, trader buys and sells every quest item, chapter 1 simulation.
- `common/src/journal_layout.rs`: 12 chapter layout at 1280x720 and 720x1600, opened chapter detail layout, active rows and page bounds.
- `common/src/trader.rs`: junk prices, cannot-afford line, shop keys/items unique and priced.
- Commands: `cargo check --release -j 1 -p veloren-common`, `-p veloren-server`, `-p veloren-voxygen`; `cargo test --release -j 1 -p veloren-common --lib quests`, `--lib journal_layout`, `--lib trader`, `--lib verify_cmd_list_sorted`, `--test engine_i18n_keys`.

### 11.8 Round 4 not verified without a window

- Journal tabs, chapter open/back clicks, paging buttons, trader grid buttons and the level line were compiled and layout-tested only; no window was opened.
- Real boss spawn positions, boss models and drops in a live world, boss reset timers and the daily reset across an in-game day change were not played in a live game.
- The WieldKill hook reads the killer's active mainhand item in the destroy event; it was unit-tested with weapon ids, not in a live fight.

### 11.9 Merge with main

- Round 4 commit `c043b1f` was pushed to `origin/game-modes`, then `origin/main` (`ea3979f`, Kingdoms Parts 3 to 7) was merged into `game-modes` in the clean `.modes-wt` worktree. No other branch was touched.
- 60 conflicts in two groups:
  - 33 content conflicts and 1 add/add conflict in Kingdom code, data, docs, changelog and locale FTL files: `CHANGELOG.md`, `assets/common/item_i18n_manifest.ron`, `assets/common/items/recipes/default.ron`, `common/src/event.rs`, `common/src/kingdom.rs`, `docs/amalgam/IMPROVEMENTS.md`, `docs/amalgam/KINGDOMS_AND_STRUCTURES.md`, `server/src/events/event_types.rs`, `server/src/events/interaction.rs`, `server/src/events/kingdom.rs`, `server/src/events/mod.rs`, `server/src/kingdom.rs`, `server/src/sys/kingdom.rs`, `voxygen/src/hud/kingdom_panel.rs`, `voxygen/src/hud/mod.rs`, `assets/voxygen/i18n/en/command.ftl`, `assets/voxygen/i18n/en/hud/misc.ftl`, `assets/voxygen/i18n/en/item/items/town_buildings.ftl` (add/add) and 15 locale `item/items/internal.ftl` files (be, brh, es, es-419, fa, fr, hr, it, lo, sl, sv, tok, uk, zh-Hans, zh-Hant, zh-Hant-TW).
  - 26 delete/modify conflicts in old per-locale `item/items/internal.ftl` files (ar-SA, ar, bg, ca, cs, de, el, eo, eu, hu, id, ja, ko, nb-NO, nb, nl, pl, pt-BR, pt, ro, ru, sr, th, tr, uz, vi): deleted on `game-modes` by its locale cleanup, modified on main.
- Fix: the branch already carries the larger Kingdoms Part 1 to 8 implementation (`8b40019`) with all main features (schools, festivals, caravans, contracts, tax, sieges, war) plus later rounds, so every code, data, doc and FTL conflict is resolved with the `game-modes` side. The 26 delete/modify locale files stay deleted (same locale cleanup).
- Auto-merged without conflict: `server/src/events/entity_manipulation.rs` (keeps both main changes and the round 4 kill hook), `server/src/events/event_types.rs` header, `server/src/session/mod.rs`, `assets/common/recipe_book_manifest.ron` (keeps main's new recipe entries; the recipes exist in the branch recipe data).