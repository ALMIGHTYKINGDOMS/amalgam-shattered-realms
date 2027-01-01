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
   `assets/voxygen/audio/sfx.ron` lines 2776-3658 inside the
   `// >>> OCEAN_LIFE` ... `// <<< OCEAN_LIFE` block. There are 31 species
   (including the four legendary fish `EmberKoi`, `FrostWhaleFry`,
   `AbyssKing`, `TideOracle`) with keys in this shape:

```rust
    OceanLifeSilverHerringSwim,
    OceanLifeSilverHerringTurn,
    OceanLifeSilverHerringDeath,
    OceanLifeSilverHerringAttack,
    // ... repeat for every species key listed in sfx.ron lines 2776-3658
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
   block at lines 2776-3658 (closing `}` at line 3660). It contains one event block per species clip with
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
`/boat [buy]`, `/quest`, `/defend`, `/resist`, `/map`, `/dig`, `/sky`,
`/cave`. No Voxygen command/input file was edited.
