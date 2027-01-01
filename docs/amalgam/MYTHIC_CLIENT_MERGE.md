# Mythic client merge lines

Voxygen source was not edited in this round. The art, animation and audio files
are in place. The client merge chat must add the lines below.

## Sound families: `voxygen/src/audio/sfx/mod.rs`

1. `VoiceKind` enum, after `MobTitan,` at line 276, add:

```rust
    MobLeviathan,
    MobAshenColossus,
    MobStarfallHerald,
```

2. `voice_for_family`, after `"titan" => VoiceKind::MobTitan,` at line 299, add:

```rust
        "leviathan" => VoiceKind::MobLeviathan,
        "ashen_colossus" => VoiceKind::MobAshenColossus,
        "starfall_herald" => VoiceKind::MobStarfallHerald,
```

3. `SfxEvent` enum, after `MobTitan,` or at line 116 block near the other
   event variants, add two theme events:

```rust
    ThemeAshenColossus,
    ThemeStarfallHerald,
```

## Sound events: `assets/voxygen/audio/sfx.ron`

4. After the last `Utterance(Death, MobTitan)` block ending near line 2867, add
   these four blocks for each new `VoiceKind` (`MobLeviathan`, `MobAshenColossus`,
   `MobStarfallHerald`), using the matching files:

```ron
    Utterance(Calm, MobLeviathan): (
        files: [
            "voxygen.audio.sfx.overworld_mobs.leviathan_idle_1",
            "voxygen.audio.sfx.overworld_mobs.leviathan_idle_2",
        ],
        threshold: 2.0,
    ),
    Utterance(Angry, MobLeviathan): (
        files: [
            "voxygen.audio.sfx.overworld_mobs.leviathan_roar_1",
            "voxygen.audio.sfx.overworld_mobs.leviathan_attack_1",
            "voxygen.audio.sfx.overworld_mobs.leviathan_attack_2",
            "voxygen.audio.sfx.overworld_mobs.leviathan_phase_change_1",
        ],
        threshold: 1.0,
    ),
    Utterance(Hurt, MobLeviathan): (
        files: [
            "voxygen.audio.sfx.overworld_mobs.leviathan_hurt_1",
        ],
        threshold: 0.5,
    ),
    Utterance(Death, MobLeviathan): (
        files: [
            "voxygen.audio.sfx.overworld_mobs.leviathan_death_1",
        ],
        threshold: 0.5,
    ),
```

5. Repeat the same shape for `MobAshenColossus` (family `ashen_colossus`) and
   `MobStarfallHerald` (family `starfall_herald`).

6. Existing 8 mythic families already play idle, attack, hurt and death in
   `sfx.ron`. To play the new roar, wingbeat/footfall and phase-change clips,
   add these files into the matching `Angry` and `Calm` `files` arrays:
   - `voxygen.audio.sfx.overworld_mobs.<family>_roar_1`
   - `voxygen.audio.sfx.overworld_mobs.<family>_wingbeat_1` (griffin, phoenix,
     wyrm, elder_dragon) or `..._footfall_1` (hydra, titan, dragon, troll)
   - `voxygen.audio.sfx.overworld_mobs.<family>_phase_change_1`

7. Add the two theme events at the end of the same map:

```ron
    ThemeAshenColossus: (
        files: ["voxygen.audio.sfx.overworld_mobs.theme_ashen_colossus"],
        threshold: 1.0,
    ),
    ThemeStarfallHerald: (
        files: ["voxygen.audio.sfx.overworld_mobs.theme_starfall_herald"],
        threshold: 1.0,
    ),
```

## Lair ambience

8. `voxygen/src/audio/channel.rs`, `AmbienceChannelTag` enum after `StormWind,`
   at line 245, add `MythicLair,`.

9. `voxygen/src/audio/ambience.rs`, volume match near line 443, add:

```rust
            AmbienceChannelTag::MythicLair => {
                let site = client.current_site();
                if matches!(site, SiteKindMeta::DragonLair) { 1.0 } else { 0.0 }
            }
```

   and in the static volume table near line 554 add
   `AmbienceChannelTag::MythicLair => 0.95,`.

10. `assets/voxygen/audio/ambience.ron`, before the closing `]` at line 157,
    add:

```ron
        (
            path: "voxygen.audio.ambience.mythic_lair_ambience",
            tag: MythicLair,
            looping: true,
            start: 0,
            end: 308700,
        ),
```

## Prop sprites

11. `assets/common/overworld_art/mythic_props.ron` lists the seven prop models
    and textures. The world dressing already uses vanilla blocks and sprites
    (`Bones`, `Gold`, `FireBowlGround`, `StreetLamp`) so it works before the
    merge. The client renderer can point these prop VOX/PNG files at the matching
    sprite or figure slots when it wants the dedicated prop models in the world.
