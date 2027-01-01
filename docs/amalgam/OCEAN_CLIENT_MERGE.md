# Ocean client merge lines

Voxygen source was not edited in this round. The server rules, commands, item
assets, life assets, models, textures, animations and sound files are in place.
The client merge chat must add the lines below.

Base branch: `ocean-deep` (`ac3bf61` plus the ocean depth commits on top).
Line numbers below are from this branch before the merge.

## 1. Ocean life sound family: `voxygen/src/audio/sfx/mod.rs`

1. `VoiceKind` enum, after `MobWyvern,` at line 277, add:

```rust
    MobOceanLife,
```

2. `overworld_voice`, in the `entry.sound_family.as_str()` match after
   `"wyvern" => VoiceKind::MobWyvern,` at line 294, add:

```rust
        "ocean_life" => VoiceKind::MobOceanLife,
```

3. `SfxEvent` enum, after `OceanBossMegalodonDeath,` at line 133, add the
   generated species clip events. The exact keys are in
   `assets/voxygen/audio/sfx.ron` lines 2992-3875 inside the
   `// >>> OCEAN_LIFE` ... `// <<< OCEAN_LIFE` block. There are 31 species
   (including the four legendary fish `EmberKoi`, `FrostWhaleFry`,
   `AbyssKing`, `TideOracle`) with keys in this shape:

```rust
    OceanLifeSilverHerringSwim,
    OceanLifeSilverHerringTurn,
    OceanLifeSilverHerringDeath,
    OceanLifeSilverHerringAttack,
    // ... repeat for every species key listed in sfx.ron lines 2992-3875
    OceanLifeTideOracleAttack,
```

   Note: the old shared keys `OceanLifeFishSwim`, `OceanLifeFishFlee`,
   `OceanLifeFishScatter`, `OceanLifeJellyDrift`, `OceanLifeJellySting`,
   `OceanLifeWhaleCall`, `OceanLifeWhaleSurface`, `OceanLifeBirdCry`,
   `OceanLifeKelpSway`, `OceanLifeCoralBubble` are still in that block. They
   are legacy sounds; the per-species files contain the species id in their
   names.

4. `outcome_to_sfx` / sound dispatch near `Outcome::OceanBossSfx` line 602:
   the ocean species entries are data-only until a client event maps a
   creature clip to its `OceanLife<Species><Clip>` event. Add the mapping for
   every key in step 3 if species sounds are played from outcomes.

## 2. Sound map: `assets/voxygen/audio/sfx.ron`

5. The generator writes the `// >>> OCEAN_LIFE` ... `// <<< OCEAN_LIFE`
   block at lines 2992-3875 (closing `}` at line 3877). It contains one event block per species clip with
   the matching file under `voxygen.audio.sfx.ocean_life.<species>_<clip>`.
   This round adds 4 legendary fish species and their sound files, and
   rewrites the block so it sits inside the top-level map (before the closing
   `}`).

6. `Outcome::OceanBossSfx` sound files are unchanged (`ocean_bosses` section
   before line 2776).

## 3. New item icons and i18n

7. `assets/common/item_i18n_manifest.ron` lines 11759-11772 in the
   `// >>> OCEAN_DEEP_SIMPLE_ITEMS` map block hold the new item names for rods,
   baits, legendary fish and the treasure map. `assets/voxygen/i18n/en/command.ftl`
   has the new command descriptions appended at the end (lines after
   `command-use-desc`).

8. New icons are at
   `assets/voxygen/texture/items/icon_rod_*.png`, `icon_worm_bait.png`,
   `icon_glow_bait.png`, `icon_storm_bait.png`, `icon_treasure_map.png` and
   `icon_legendary_*.png`; `assets/voxygen/item_image_manifest.ron`
   `// >>> OCEAN_LIFE` block lines 12503-12525 points at them. No client Rust
   line is needed; the item renderer loads them by manifest.

## 4. New ocean species art

9. The four legendary fish entries are in
   `assets/common/ocean/ocean_life.ron`:
   `ember_koi`, `frost_whale_fry`, `abyss_king`, `tide_oracle`. Each has its
   own VOX, PNG, animation RON and sound files. `assets/common/overworld_art/mob_art.ron`
   lists them in the generated `// >>> OCEAN_LIFE` / `// <<< OCEAN_LIFE`
   block. The existing overworld mob renderer can use the art entries once it
   includes that block; no extra client line is needed in this branch.

## 5. Visual-only sea dangers and underwater places

10. The server sends chat messages for fog banks, ghost lights, siren songs,
    whirlpools, raids, weather forecast, caves and treasure maps. Chat shows
    these automatically through `voxygen/src/hud/chat.rs` (`CommandInfo`
    around line 358 and colour around line 1059). If the client adds visual
    effects, hook them in the session update path and map:
    - whirlpools and reef hits: `common::ocean_depths::whirlpool_at`,
      `whirlpool_drag`, `reef_collision_damage`
    - fog banks and ghost lights: `fog_bank_at`, `ghost_lights`
    - siren lure and resistance: `siren_lure`, `apply_siren_lure`,
      `SirenResistState`
    - storm sky read: `storm_forecast`
    - underwater caves: `CaveKind`, `cave_site`
    - buried treasure: `TreasureSpot`, `treasure_loot`
    No Voxygen source file was changed for these.

## 6. Files that clash with `origin/mythic-beasts`

The merge base is `8b40019`. The files changed on both `ocean-deep` and
`origin/mythic-beasts` are:

- `assets/common/item_i18n_manifest.ron`
- `assets/common/overworld_art/mob_art.ron`
- `assets/voxygen/audio/sfx.ron`
- `common/src/comp/ability.rs`
- `common/src/comp/character_state.rs`
- `common/src/lib.rs`
- `common/src/outcome.rs`
- `common/src/states/mod.rs`
- `common/systems/src/stats.rs`
- `rtsim/src/generate/site.rs`
- `server/src/character_creator.rs`
- `server/src/cmd.rs`
- `server/src/events/entity_creation.rs`
- `server/src/events/inventory_manip.rs`
- `server/src/events/mounting.rs`
- `server/src/events/player.rs`
- `server/src/lib.rs`
- `server/src/migrations/V77__character_tech_era.sql`
- `server/src/persistence/character/mod.rs`
- `server/src/persistence/character_updater.rs`
- `server/src/persistence/mod.rs`
- `server/src/state_ext.rs`
- `server/src/sys/animals.rs`
- `server/src/sys/mod.rs`
- `server/src/sys/persistence.rs`
- `server/src/sys/teleporter.rs`
- `voxygen/src/audio/sfx/mod.rs`
- `world/src/civ/mod.rs`
- `world/src/site/mod.rs`
- `world/src/site/plot/mod.rs`

Expected merge conflicts are in `server/src/cmd.rs` (both add command match
arms), `common/src/lib.rs` (both add modules), `server/src/sys/mod.rs` (both
add systems), `assets/voxygen/audio/sfx.ron` (both add appended blocks) and
`voxygen/src/audio/sfx/mod.rs` (both extend `VoiceKind`, `SfxEvent` and the
voice match). Keep both sides' entries. `docs/amalgam/MYTHIC_CLIENT_MERGE.md`
exists only on `origin/mythic-beasts`; this file is new on `ocean-deep` and
does not clash.

## 7. Server commands the client can surface later

All new play is usable from chat now. Optional client UI lines can map these
commands: `/fish [worm|glow|storm|none]`, `/skill`, `/village [worker]`,
`/boat [buy]`, `/port [topic]`, `/quest`, `/defend`, `/resist`, `/map`, `/dig`, `/sky`,
`/cave`. No Voxygen command/input file was edited.

## 8. Round 5: carved caves, port cities, rogue waves and boss fights

1. Carved caves: `common/src/ocean_round5.rs` builds a walkable `CavePlan`
   (inland entrance ramp, chamber, dry shelf, water pool, underwater mouth,
   glowing blocks, ore, chest, cave life). `/cave` in
   `server/src/cmd_ocean.rs` (helper `cave_block` line 1426, `find_inland_entrance`
   line 1438, handler line 1478) writes those blocks with `BlockChange`,
   teleports the player to the inland entrance, spawns cave life, and stores the
   cave on `OceanState.carved_caves` / `cave_mouth_open`
   (`server/src/sys/ocean.rs`). `/use` opens the carved chest with loot from
   `cave_chest_loot`. The tide gate runs in `server/src/sys/ocean_runtime.rs`
   around line 545 and swaps the mouth blocks between water and rock using
   `common::ocean_round5::cave_mouth_open`.
2. Port cities: `common/src/ocean_round5.rs` defines the three ports
   (`Anchorfall`, `Coralgate`, `Frostharbor`) with Harbour Master, Market,
   Fishing Guild and Shipwright, per-port/day prices, three guild jobs and a
   shipyard boat price. New `/port [prices|jobs|job <n>|boat [buy]|<role|name>]`
   command: variant `ServerChatCommand::Port` in `common/src/cmd.rs` line 440,
   arm in `server/src/cmd.rs` line 259, handler `handle_port` in
   `server/src/cmd_ocean.rs` line 1593, desc `command-port-desc` in
   `assets/voxygen/i18n/en/command.ftl`. Ports are reached through the nearest
   fishing-village coast; the four staff are named per port.
3. Weather: storms already damage hulls through
   `ocean_weather::apply_weather_to_boat` and `BoatSys`
   (`server/src/sys/ocean_bosses.rs`). Round 5 adds `rogue_wave_at`,
   `rogue_wave_hit` and `RogueWave` in `common/src/ocean_round5.rs` (line 492);
   `BoatSys` applies rogue hull damage/push and extra swamp damage to a `Skiff`
   rowboat (around line 195), and `server/src/sys/ocean_runtime.rs` (around line
   464) pushes and damages swimming players with a chat warning. Dense fog and
   ghost lights stay in `ocean_depths::fog_bank_at` / `ghost_lights` and are
   sent as chat messages; `/sky` now also reports cave-mouth tide state.
4. Bosses: existing Kraken, Leviathan and Megalodon defs/art/sfx/drops stay in
   `assets/common/ocean/ocean_bosses.ron` and `common/src/ocean_bosses.rs`;
   round 5 adds explicit phase names (`boss_phase_name`: Kraken Tentacle Wrap /
   Ink Cloud / Beak Flurry; Megalodon Circling / Blood Frenzy / Feeding;
   Leviathan Diving / Surfacing / Surface Attack / Submerging), unique-drop
   validation, and `BossSys` now marks `flooded_cave` spawn context near a
   carved cave mouth for Leviathan (`server/src/sys/ocean_bosses.rs` line 508).
   No client Rust line is needed; bosses use the existing overworld-art mob
   renderer and `OCEAN_DEEP_BOSSES` sfx block.
5. Fixtures and merge: `1343cef` and `00df3a8` were cherry-picked from
   `origin/hearthwake-wire`; `origin/mythic-beasts` was merged at `3a320e1`.
   `assets/voxygen/audio/sfx.ron` ocean blocks are now at lines 2921-2985
   (`OCEAN_DEEP_BOSSES`) and 2992-3875 (`OCEAN_LIFE`);
   `assets/voxygen/item_image_manifest.ron` ocean blocks are at lines
   12467-12526, with `OCEAN_LIFE` 12503-12525; `assets/common/item_i18n_manifest.ron`
   has `OCEAN_DEEP_SIMPLE_ITEMS` at 12038-12095.
6. New shared tests: `cargo test -p veloren-common --lib ocean_round5` covers
   ports/roles/prices/jobs, carved cave contents, tide gate open/close, rogue
   waves and boss phases/unique drops.

## 9. Round 6: port towns, drowned city, diving, trade and living sea

1. Port towns: `common/src/ocean_villages.rs` (lines 150-158) adds port parts
   `Warehouse`, `GuildHall`, `ShipwrightYard`, `MarketStall`, `TownHouse` and
   `Path` to the three coastal port sites. `world/src/site/plot/fishing_village.rs`
   renders them at lines 216-337 (warehouse, guild hall, shipwright yard with
   boat frame and crane, market stalls, houses, lit stone paths). It also spawns
   the four port staff from `ocean_round5::PORTS` and eight townsfolk from
   `common::ocean_round6::port_walkers` (lines 365-407). The ocean runtime moves
   those `port_walker_*` NPCs along `walker_offset` paths around the plaza
   (`server/src/sys/ocean_runtime.rs` around line 610). `/port` still lists
   staff, prices, jobs and the shipyard.
2. Drowned city: `world/src/site/plot/sunken_city.rs` adds lit air pockets in
   the gatehouse, market, library and inner sanctum rooms (line 99), three extra
   street-corner loot chests (line 152), and the cave passage gate marker (line
   170). Existing streets, rooms, chests, guardian spawns and Leviathan arena
   remain. `/cave` now carves a lit underwater passage from its mouth toward the
   nearest drowned city (`server/src/cmd_ocean.rs` `handle_cave` line 1508).
   New `/city` command: info, `/city enter` (requires a carved cave) and
   `/city leave` (`handle_city` line 1798).
3. Diving limits: `common/src/ocean_round6.rs` defines `DivingGear` (mask, fins,
   lantern, air bladder, pressure suit, heat suit, diving bell), `depth_tier`
   (Shallow/Reef/Deep/Abyss), `breath_capacity`, `swim_speed`, `depth_damage`,
   `lantern_radius` and `deep_loot`. New gear items:
   `assets/common/items/ocean/tools/diving_mask.ron`, `diving_fins.ron`,
   `diving_lantern.ron`, `air_bladder.ron`; new `Utility` variants in
   `common/src/comp/inventory/item/mod.rs`; manifest/FTL entries in
   `assets/common/item_i18n_manifest.ron`,
   `assets/voxygen/item_image_manifest.ron` (entries point at the existing
   diving-bell icon until client art exists) and
   `assets/voxygen/i18n/en/item/items/ocean.ftl`. The swim system
   (`server/src/sys/ocean.rs` lines 299-360) uses gear for breath, fin speed and
   tier damage. `/dive` shows the breath meter, gear, depth tier and deep loot.
4. Sea trade and pirates: `common/src/ocean_round6.rs` defines three freight
   jobs between the three ports, `freight_payout` and `pirate_event` (hit player
   cargo, hit another trader, or empty sea). New `/trade` command:
   `list`, `accept <id>`, `status`, `deliver` (`handle_trade`, line 1894). While
   cargo is held, `server/src/sys/ocean_runtime.rs` (around line 570) rolls
   pirate events every 45 seconds; a player hit loses the cargo, an other-trader
   hit is a chat warning.
5. Living sea: `common/src/ocean_round6.rs` adds four 900-second seasons,
   `migrating_species` and `seasonal_life`; open-water spawning in
   `server/src/sys/ocean_runtime.rs` (around line 697) adds seasonal species.
   New `/contest` command (`handle_contest`, line 2034) starts a 10-minute
   fishing contest and shows a top-8 record board; catches during the contest
   are recorded in `record_catch`. The golden catch is the Golden Tide King
   (`golden_catch`), a very rare trophy hooked only by `golden_catch_roll`:
   0.15% with a basic rod up to 1.2% with a legendary rod.
6. New commands are in `common/src/cmd.rs` (`City`, `Contest`, `Trade` lines
   1318-1332 and keyword lines 1447-1449), `server/src/cmd.rs` lines 168-170,
   and `assets/voxygen/i18n/en/command.ftl`. No Voxygen Rust file was changed.
7. Updated manifest offsets after round 6 gear entries:
   `assets/voxygen/item_image_manifest.ron` ocean gear entries are near lines
   12490-12505 and `OCEAN_LIFE` is at 12507-12529;
   `assets/common/item_i18n_manifest.ron` has `OCEAN_DEEP_SIMPLE_ITEMS` at
   12040-12101 and `OCEAN_LIFE` at 12102-12103;
   `assets/voxygen/audio/sfx.ron` is unchanged (bosses 2921-2985, life
   2992-3875).
8. New tests: `cargo test -p veloren-common --lib ocean_round6` covers port
   walkers/buildings, air pockets and cave passage, dive gear/breath/depth,
   freight/pirates, seasons, contest board and golden catch rarity.

## Round 7: icons, sea bosses, sanctum vault, fishing depth, storms

1. Own dive icons: four 64x64 PNG icons in
   `assets/voxygen/texture/ocean/icons/` (`diving_mask.png`, `diving_fins.png`,
   `diving_lantern.png`, `air_bladder.png`), generated by
   `scripts/generate_ocean_round7.py`. `assets/voxygen/item_image_manifest.ron`
   binds each dive item to its own icon. New test
   `round7_dive_items_have_own_icons` in `common/src/ocean_round7.rs` reads the
   client manifest and checks each item has a distinct PNG that exists.
2. Sea bosses: `common/src/ocean_bosses.rs` keeps Kraken, Leviathan and
   Megalodon with their own models, textures, animations, sounds and loot.
   Megalodon now breaches on its bite (`BossEvent::Breach` with splash and hull
   damage). Kraken wraps the boat and deck crew cuts tentacles free
   (`kraken_crew_strike`). New boss `sanctum_guardian` is in
   `assets/common/ocean/ocean_bosses.ron` with its own VOX model, texture,
   animation, three OGG calls, entity, loot table and unique drop
   `sanctum_guardian_sigil`. Server runtime in `server/src/sys/ocean_bosses.rs`
   ticks it and spawns it when a sanctum vault is open.
3. Drowned-city vault: `/city vault` (in `server/src/cmd_ocean.rs`) checks all
   four dive gear pieces (`ocean_round7::missing_vault_gate_gear`), opens the
   treasury door, marks the vault open and wakes the Sanctum Guardian.
   `/lever` also rejects missing dive gear. Treasury chest use still needs the
   open vault.
4. Fishing depth: `ocean_fishing::catch_table` adds depth-gated species
   (`reef_grouper` at 6+, `blue_marlin` at 12+, `abyssal_eel` at 22+).
   `best_rod` now respects rod unlock levels (Basic 1, Reinforced 3, Master 5,
   Legendary 8) from the player fishing skill.
5. Storms: `common/src/ocean_round7.rs` adds `StormEffects` with wave scale,
   closed ports, fish scatter, cargo sink risk and brace time. `/port` and
   `/trade deliver` reject during a closing storm. `/trade brace` protects the
   cargo ship for 60 seconds; `server/src/sys/ocean_runtime.rs` rolls storm
   cargo loss during a storm unless braced.
6. Commands were extended in place (`/city vault`, `/trade brace`), so
   `common/src/cmd.rs` keyword lists were not changed. Command text in
   `assets/voxygen/i18n/en/command.ftl` and new item/boss text in
   `assets/voxygen/i18n/en/item/items/ocean.ftl` and
   `assets/voxygen/i18n/en/hud/boss.ftl`.
7. New tests: `cargo test -p veloren-common --lib ocean_round7` covers dive
   icon binding, boss art/loot/breach, vault gear gate, fishing depth/rod
   unlocks and storms. Voxygen Rust files were not changed; the client item
   path reads the updated icon manifest.
