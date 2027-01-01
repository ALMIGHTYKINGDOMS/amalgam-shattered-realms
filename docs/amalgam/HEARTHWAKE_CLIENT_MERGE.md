# Hearthwake Reach client merge lines

This file lists every Voxygen/client line needed for the Hearthwake Reach work
already in common, server and world. Data, assets and server logic are complete
on `hearthwake-wire`; the client merge chat only applies these lines.

## 1. Audio

### 1.1 Overworld mob voices

`voxygen/src/audio/sfx/mod.rs`:

- Add variants to `VoiceKind`:

```rust
MobHearthwake,
MobHearthwakeBoss,
AshenWarden,
```

- Extend `overworld_voice` match on `entry.sound_family`:

```rust
"hearthwake" => VoiceKind::MobHearthwake,
"hearthwake_boss" => VoiceKind::MobHearthwakeBoss,
"ashen_warden" => VoiceKind::AshenWarden,
```

`assets/voxygen/audio/sfx.ron`:

- Add `Utterance(Angry, MobHearthwake)`, `Utterance(Hurt, MobHearthwake)` and
  `Utterance(Death, MobHearthwake)` entries using
  `assets/voxygen/audio/sfx/overworld_mobs/hearthwake_attack_1.ogg`,
  `hearthwake_hurt_1.ogg`, `hearthwake_death_1.ogg`, plus `Idle` using
  `hearthwake_idle_1.ogg` and `hearthwake_idle_2.ogg`.
- Add the same five utterance entries for `MobHearthwakeBoss` using
  `hearthwake_boss_attack_1.ogg`, `hearthwake_boss_attack_2.ogg`,
  `hearthwake_boss_hurt_1.ogg`, `hearthwake_boss_death_1.ogg`,
  `hearthwake_boss_idle_1.ogg`, `hearthwake_boss_idle_2.ogg`.
- Add the same five utterance entries for `AshenWarden` using
  `ashen_warden_attack_1.ogg`, `ashen_warden_attack_2.ogg`,
  `ashen_warden_hurt_1.ogg`, `ashen_warden_death_1.ogg`,
  `ashen_warden_idle_1.ogg`, `ashen_warden_idle_2.ogg`.

All listed `.ogg` files exist under `assets/voxygen/audio/sfx/overworld_mobs/`.

### 1.2 Ashen Warden boss fight sounds

The boss fight profile in `common/src/boss_fight.rs` now uses these sound ids:

- Phase 1 roar: `ashen_warden_phase_1`
- Phase 2 roar: `ashen_warden_phase_2`
- Phase 3 roar: `ashen_warden_phase_3`
- Signature "Ashen Verdict": `ashen_warden_verdict`

Backing files are in `assets/voxygen/audio/sfx/overworld_mobs/` as
`ashen_warden_phase_1.ogg`, `ashen_warden_phase_2.ogg`,
`ashen_warden_phase_3.ogg`, `ashen_warden_verdict.ogg`.

Client audio playback (wherever `BossFightEvent::PhaseChanged.roar_sound` and
`BossFightEvent::Telegraph.sound` are mapped to actual sounds) must resolve
those four ids to the matching files.

## 2. Hearthwake boss art

`assets/common/overworld_art/mob_art.ron` `ashen_warden` now points at:

- Model: `assets/voxygen/voxel/realm_mobs/ashen_warden.vox`
- Texture: `assets/voxygen/texture/realm_mobs/hearthwake_reach/ashen_warden.png`
- Animation: `assets/common/realm_art/animations/hearthwake_boss.ron`
- Sound family: `ashen_warden`
- Loot table: `common.loot_tables.bosses.ashen_warden`

Both model and texture files are present. No Voxygen model loading code change is
needed if it already reads `overworld_art` entries.

## 3. Item and UI text

- New item `common.items.boss_drops.ashen_warden_heart` has art/i18n manifest
  entry `common-items-boss_drops-ashen_warden_heart` and English strings in
  `assets/voxygen/i18n/en/item/items/internal.ftl`.
- New kingdom notice key `command-kingdom-wave-arrived` is in
  `assets/voxygen/i18n/en/command.ftl`. Other locales fall back to English.
- Hearthwake shop stock is realm-only: crops, cooked dishes, ores, bars, blocks,
  tools, weapons, Hearthwake long ale and hearth salt bread.

## 4. World / HUD / kingdom UI

No client code changes are required for:

- Hearthwake village, town and capital interiors, named NPCs, shops and the
  capital forge district (server/world data only).
- Realm invasion waves, battle state (`RealmBattleState`: None, Battle, Holding,
  Defeated), wave notices, conquest loss and retake (common/server only).
- Hearthwake mob entity configs and per-mob loot tables (common/assets only).
- Story chapter 12 now requires the Ashen Warden's Heart item in the player
  inventory when talking to the Steward; server checks the inventory.

If a client HUD displays war host data, `WarHostView` now also carries:
`wave`, `waves_total`, `battle_state` and `battle_state_key`.


## 5. Round 6 client lines

### 5.1 Block face textures (top / side / bottom)

The Hearthwake block data in `assets/common/realm_content/hearthwake_reach_blocks.ron`
now has a `textures.faces` entry for every one of its 1048 blocks:

- `top`: `voxygen.texture.realms.hearthwake_reach.blocks.<block_id>_top`
- `side`: `voxygen.texture.realms.hearthwake_reach.blocks.<block_id>_side`
- `bottom`: `voxygen.texture.realms.hearthwake_reach.blocks.<block_id>_bottom`

All 3144 Hearthwake face PNGs exist under
`assets/voxygen/texture/realms/hearthwake_reach/blocks/` as
`<block_id>_top.png`, `<block_id>_side.png` and `<block_id>_bottom.png`.
Cinderfall Marches has the same face set in its own folder. Every face image
has a unique path and unique pixels; no face image is a copy or recolour of an
overworld block or another realm block. The old `albedo`, `normal`, `roughness`
and `emission` slots remain in `RealmBlockTextures` for compatibility.

Client work: in Voxygen block mesh/texture binding, use `textures.faces.top`
for upward faces, `textures.faces.side` for side faces and
`textures.faces.bottom` for downward faces. The common type is
`common::realm_blocks::RealmBlockTextures { faces: RealmBlockFaces { top, side, bottom } }`.
The generator `scripts/generate_realm_blocks.py` now writes these files.

### 5.2 Hearthwake delve bosses and loot

`common::bosses::HEARTHWAKE_DELVE_BOSSES` adds ten named bosses, one for each
Hearthwake delve: Ashborn Warden, Emberroot Matron, Oldgrowth Keeper, Mill
Revenant, Deep Keep Gatekeeper, Hollow Warden, Granary Boglight, Bell Tower
Ravager, First Flame Sentinel and Tideglass Abyss Walker. Each has its own
`BossDef` row, entity config (from the Hearthwake realm mob set), level,
health, damage, arena name and unique loot table:

`assets/common/loot_tables/bosses/hearthwake_delve_<boss_id>.ron`

The loot tables drop realm dishes, realm bars, realm ores, a potion and a
starter sword; no new item asset paths are required. Each Hearthwake delve
also has a unique return reason from `common::delves::delve_return_reason`.
Delve interiors now add room-specific ceiling beams, corner pillars with glow
caps, wall lights and props (crates, chests, fire bowls, candles) using the
Realm's block palette.

Client work:

- If the client looks up a delve boss by id, call
  `common::delves::delve_boss_def(def)` (or search
  `common::bosses::HEARTHWAKE_DELVE_BOSSES`). Do not assume the boss is in the
  overworld `BOSSES` table.
- Boss display names continue to come from
  `common::delves::delve_boss_name_content(def)`.
- No new Voxygen model or sound files are needed; `entity_config` values point
  at existing Hearthwake realm mob configs.

### 5.3 Realm jobs and realm economy

Every Hearthwake settlement roster now carries all twelve villager jobs plus a
Hearthkeeper (and the Ruler in the capital), and each settlement has a named
resident for every job in `common::villagers::HEARTHWAKE_NAMED_NPCS`.
`VillagerJob` now exposes `category()` (Gathering, Crafting, TownService,
Trade, Defence), `work_loop_radius()`, `realm_wage()` and
`buys_cooked_meals()`. The server pays one daily wage per working Hearthwake
villager into `RealmEconomy` (exposed through
`VillagerStore::economy()`); worker loops use the job's work radius.

Client work: no protocol or UI change is required for wages, job loops or the
expanded named rosters. If a HUD later shows realm economy values, use the
`RealmEconomy` fields (`coins`, `worker_payments`, `workers_paid`,
`meal_purchases`, `meal_spend`, `farmer_paid`, `tavern_keep`).

### 5.4 Tavern meal buying

Hearthwake Innkeepers, Bakers and Hearthkeepers buy cooked realm meals on
NPC interaction. When the player talks to one of them, all cooked realm dishes
in the player inventory are sold, coins are added to the player inventory and
a chat line reports the number of meals and coins. Prices come from
`common::realm_blocks::tavern_buy_offer(item_id)`; all 96 generated realm
dishes (48 Hearthwake, 48 Cinderfall) have a buy offer. The farming loop stays
`crop -> cooking pot -> dish -> tavern`, and crops still have four growth
stages and four dishes each.

Client work: no new network message. The client receives the normal chat line,
inventory update and coin item change. If the client shows tavern sell prices,
read them from `common::realm_blocks::tavern_buy_offer`.

### 5.5 Realm map layer and twelve chapter markers

`common::hearthwake_world::HearthwakeMapLayer` now has:

- `markers()`: all named Hearthwake places, biomes, sky islands, caves,
  settlements, delves, portal and boss lairs.
- `chapter_markers(stage)`: all twelve story chapter markers tied to
  `common::hearthwake_story::CHAPTERS`.
- `markers_for_stage(stage)`: base markers plus all twelve chapter markers.

Each chapter marker has a stable id (`hearthwake_chapter` + chapter id), the
chapter title in its label, the objective and next step in its description,
and the `MarkerFlags::IS_QUEST` flag only on the current chapter. The current
chapter label starts with `Go here next: Chapter <n> - <title>`. Talk chapters
point at the giver settlement; boss chapters point at the named boss arena.
After chapter 12 no chapter marker is quest-flagged.

Client work: on the map HUD, add/select the Hearthwake map layer and render
`hearthwake_map_layer().markers_for_stage(current_stage)` (or call
`hearthwake_chapter_markers(current_stage)` separately). Use the existing
`Marker` rendering path; `IS_QUEST` already highlights the current chapter.
No new image assets are required.

## 6. Round 7 client lines

### 6.1 Per-job Hearthwake villager models, textures and animations

`common::hearthwake_art::HEARTHWAKE_VILLAGER_ART` has one entry for every one
of the 14 Hearthwake jobs (`VillagerJob::Farmer` through `VillagerJob::Ruler`,
including `Hearthkeeper` and `Ruler`). Use
`common::hearthwake_art::villager_art(job)` for the job's own files:

- Model: `assets/voxygen/voxel/realm_villagers/hearthwake_villager_<job>.vox`
- Texture: `assets/voxygen/texture/realm_villagers/hearthwake_reach/hearthwake_villager_<job>.png`
- Animation set: `assets/common/realm_art/animations/hearthwake_villager_<job>.ron`
  with `idle`, `work`, `walk`, `attack` and `death` clips.

Client work: when Voxygen spawns a Hearthwake villager (`RealmStyle::Hearthwake`),
load the job model and texture from `VillagerArt` instead of the generic biped
body parts, and use `clip: "idle"` when standing and `clip: "work"` while on
the job work loop. The asset paths are also fields on `VillagerArt`:
`model`, `texture`, `idle_animation`, `work_animation`, `sound_family`.
No Voxygen block-face or map-layer code change is part of this line.

### 6.2 Ten Hearthwake delve bosses with own art and calls

Every entry in `common::bosses::HEARTHWAKE_DELVE_BOSSES` now points at its own
entity config `common.entity.bosses.hearthwake_delve_<id>`. Each has its own
model, texture, animation set and sound calls, listed in
`common::hearthwake_art::HEARTHWAKE_DELVE_BOSS_ART`:

- Model: `assets/voxygen/voxel/realm_delve_bosses/delve_<name>.vox`
- Texture: `assets/voxygen/texture/realm_delve_bosses/hearthwake_reach/delve_<name>.png`
- Animation: `assets/common/realm_art/animations/hearthwake_delve_<name>.ron`
  with `idle`, `walk`, `attack`, `death` clips.
- Sound family: `hearthwake_delve_<name>`, files
  `assets/voxygen/audio/sfx/overworld_mobs/hearthwake_delve_<name>_idle_1.ogg`,
  `_idle_2.ogg`, `_attack_1.ogg`, `_attack_2.ogg`, `_hurt_1.ogg`,
  `_death_1.ogg`.
- Loot: `common.loot_tables.bosses.hearthwake_delve_<name>`.
- Manifest: `assets/common/overworld_art/mob_art.ron` has ten new entries
  with ids `hearthwake_delve_<name>`.

Client audio work: add a `VoiceKind` for each of the ten
`hearthwake_delve_<name>` sound families (or map `sound_family` directly to the
file prefix) and add `Utterance(Idle/Angry/Hurt/Death, ...)` entries in
`assets/voxygen/audio/sfx.ron` using the six `.ogg` files above. Client model
work: no code change if Voxygen already reads `overworld_art` entries; the
ten manifest entries carry the unique model, texture, animation and sound
family. All ten animations are separate files, not copies of
`hearthwake_boss.ron` or realm mob art.

### 6.3 Hearthwake entry and return portals

`common::hearthwake_art::HEARTHWAKE_PORTAL_ART` has two `PortalArt` entries:

- `PortalDirection::ToHearthwake` (player-built Embergate): model
  `assets/voxygen/voxel/realm_portals/hearthwake_portal.vox`, texture
  `assets/voxygen/texture/realm_portals/hearthwake_portal.png`, glow colour
  `[255, 150, 60]`, glow strength `14`, sound
  `assets/voxygen/audio/sfx/ambient/hearthwake_portal_enter.ogg`.
- `PortalDirection::Return` (paired Homegate): model
  `assets/voxygen/voxel/realm_portals/hearthwake_return_portal.vox`, texture
  `assets/voxygen/texture/realm_portals/hearthwake_return_portal.png`, glow
  colour `[120, 220, 255]`, glow strength `10`, sound
  `assets/voxygen/audio/sfx/ambient/hearthwake_portal_return.ogg`.

The Hearthwake frame recipe is in `assets/common/realm_portal_recipes.ron`
(`realm_portal_frame_hearthwake_reach`): 4 Hearthwake Emberbark Iron Bars +
1 rune stone -> 4 `common.items.realm_portals.hearthwake_reach_frame` blocks.
The player builds the door frame from those blocks and uses the realm shard
on it; the paired return portal is recorded at the entry point.

Client work: render the open entry and return portals with the matching
`PortalArt.model`/`texture`, apply `glow_color` and `glow_strength` to the
portal glow pass, and play `ambient_sound`/`enter_sound` for the matching
direction. `portal_art(PortalDirection)` returns the static record.

### 6.4 Side quests and postgame content

`common::hearthwake_sidequests::SIDE_QUESTS` has 24 side quests: two for every
one of the 12 story chapters. Every side quest names a real named Hearthwake
villager (`HEARTHWAKE_NAMED_NPCS`) with a matching job and place, and has one
of three tasks: `Talk`, `SlayBoss(boss_id)` (then report back), or
`Deliver { item, amount }`. Rewards are coins plus an item. Side quests unlock
when the player reaches their chapter; the server stores progress in the
existing Hearthwake story save (`side_progress` in `StorySave`), rewards are
granted on the normal NPC talk interaction, and a boss kill sends the chat
notice `Side quest ready: return to <name> in <place> for <title>.`

After chapter 12 (`StoryStage::Completed`), the Steward's talk line appends
`common::hearthwake_sidequests::postgame_briefing()`. The postgame content is
`POSTGAME_TRIALS`: four repeatable Hearthwake Vigil trials from capital
villagers against `delve_ashborn_warden`, `delve_granary_boglight`,
`delve_deep_keep_gatekeeper` and `delve_tideglass_abyss_walker`, each paying
coins or rune stones.

Client work: no new network message. Show the normal chat line and inventory
updates. If a quest log is added, read `SIDE_QUESTS`, `side_quests_for_chapter`,
`available_side_quest` and `POSTGAME_TRIALS`; show the postgame list only when
`postgame_unlocked(stage)` is true.

### 6.5 Hearthwake weather, seasons and realm hazards

New common module `common::hearthwake_weather`:

- Seasons: `HearthSeason::Emberwake`, `Highsun`, `Harvestfall`, `Longnight`,
  each 8 days (`hearth_season_for_day(day)`), unlike the overworld calendar.
- Weather kinds: `HearthWeatherKind::EmberHaze`, `AshenSquall`, `Sunshower`,
  `HearthMist`; `hearthwake_weather_for_day(day, pattern)` returns
  `HearthWeather { kind, season, cloud, rain, wind, ashfall, ember_drift,
  temperature_c }`. `base_weather()` converts cloud/rain/wind to the base
  `Weather` for the existing client weather pass.
- Realm-only hazards: `HearthHazard::EmberDrift` (burning ash, 2.0 damage/s,
  move x0.95) and `HearthHazard::HearthFrost` (Longnight mist, 1.0 damage/s,
  move x0.85). `hazards_apply_in(realm_id, weather)` returns hazards only for
  `hearthwake_reach`; all other realms return none.

Client work: inside Hearthwake Reach use `hearthwake_weather_for_day` (or the
weather values sent by the server) for sky tint, ash/ember/frost particles,
wind and ambience; render the two hazard notices from `HearthHazard::notice`
and the movement multipliers. No overworld weather kind is replaced globally.

### 6.6 Hearthwake retake by its people

`common::kingdom::RealmWars::hearthwake_uprising(day, power)` lets Hearthwake's
people push back against an occupying kingdom's garrison host. Each call
spends `power` against the garrison (`REALM_WAR_ATTACK_PER_TROOP`); when the
garrison reaches zero (or no garrison host remains) the realm control is
removed and `RealmWarEvent::RealmLiberated { realm, previous_owner_id,
previous_owner_name }` is returned. Kingdoms can still invade and take
Hearthwake through the existing `raise_host`/`advance` paths.

Client work: no new client code is required unless the war HUD handles the new
`RealmWarEvent::RealmLiberated` variant; the server logs it and sends the
occupier a plain notice `The people of Hearthwake Reach rose up and retook
their realm.` Existing `RealmWarEvent` handling for conquest and retake stays
unchanged.

### 6.7 Client-only boundary

The Voxygen block-face binding (`RealmBlockTextures.faces.top/side/bottom` from
section 5.1) and the Hearthwake map layer / chapter markers (section 5.5) stay
documented here only. No Voxygen block-face or map-layer source file was
edited in Round 7; the client merge chat applies those lines.
