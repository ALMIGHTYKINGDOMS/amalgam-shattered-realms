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
