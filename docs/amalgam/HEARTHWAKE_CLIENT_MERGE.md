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
