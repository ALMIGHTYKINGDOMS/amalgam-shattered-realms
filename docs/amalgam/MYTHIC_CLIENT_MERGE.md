# Mythic client merge lines

Round 7 applied the voice bindings below in `voxygen/src/audio/sfx/mod.rs` and
`assets/voxygen/audio/sfx.ron`. The steps at the top of this document are kept as
the merge record for the earlier round; the Round 7 section at the end records
what is now bound and what remains optional.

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

## Round 6: territories, gear sets and titans

12. Territory searching is server-side: `/hunt territory [beast]` reports the
    owned region, lair position, biome, weather, prey and local signs. No new
    client command variant is needed. If the client shows weather or ambience
    regions, map these territory names to the existing biome tags:
    - `Emberfall Mire` -> lowlands
    - `Frostspine Heights` -> mountains
    - `Crown of Cinders` -> rare lair
    - `Old Stonewater Bridge` -> river bridge
    - `Stormpeak Eyrie` -> high peaks
    - `Ssethra's Mire` -> swamp
    - `Cinder Dunes` -> desert / volcanic
    - `Titan's Sleeping Vale` -> mountains / wasteland
    - `Meridian Deep` -> deep ocean

13. The three-step hunt now uses `/hunt bait` with the contract's own bait item
    and `/hunt trap` with the contract's own trap item. `/hunt gear [beast]`
    lists the beast's weapon, armour and trinket with stats and set bonus. The
    server sends the short beast story in the `/hunt skin` result. No new client
    command variant is needed; existing `ServerChatCommand::Hunt` parser data
    covers all subcommands.

14. New mythic gear item assets are in `assets/common/items/mythic/` and use
    existing item kinds only (`Tool(Sword/Spear/Hammer)`, `Armor(Chest/Shoulder/
    Legs/Back)`, `Consumable(Charm)`). They need no new client enum or renderer
    code. The client merge should confirm item icons/translation keys load for
    these 20 new files and for the existing 7 mythic set pieces:
    - Drakes: `drake_ember_maul`, `drake_scale_harness`, `drake_heart_charm`
    - Wyrms: `wyrm_frost_glaive`, `wyrm_scale_hauberk`, `wyrm_fang_pendant`
    - Elder Dragon: `elder_dragon_greatblade`, `elder_dragon_wing_mail`,
      `elder_dragon_eye`
    - Bridge Troll: `troll_bridge_club`, `troll_hide_belt`, `troll_tooth_charm`
    - Griffin: existing `griffin_greatsword`, `griffin_chestguard` +
      `griffin_talon_trinket`
    - Swamp Hydra: existing `hydra_spear`, `hydra_leggings` +
      `hydra_venom_flask`
    - Ember Phoenix: existing `phoenix_blade` + `phoenix_feather_mantle`,
      `phoenix_ember_ring`
    - Ancient Titan: existing `titan_breaker`, `titan_plate_chest` +
      `titan_core_sigil`
    - Meridian Leviathan: `leviathan_tide_trident`, `leviathan_scale_coat`,
      `leviathan_pearl_amulet`
    Each set gives a 2-piece damage bonus and a 3-piece damage + armour + effect
    bonus (see `common/src/mythic_content.rs`). The client only needs to display
    the item names and stats already provided by item assets.

15. Titans: `ancient_titan` and `emberheart_titan` are group fights (4+ players)
    with three phases and a readable lair hazard (`rubble_rings` and `lava_vents`
    with 2.0-2.5s telegraphs). `/hunt territory ancient_titan` and `/hunt
    territory emberheart_titan` show the phase names and hazard text. If the
    client adds hazard ground markers later, use existing warning ring/VFX
    systems; no new network message is required for the server rules.

16. Drop tables: every mythic mob, ripe crop and breakable block now owns a
    unique table under `assets/common/loot_tables/creature/overworld/`,
    `.../bosses/`, `.../crops/` or `.../blocks/`. All new crop/block tables yield
    their own item and are covered by `common/tests/mythic_round6.rs`; no client
    asset code changes are needed for these data-only tables.


## Round 7: client art binding, lairs, trophies and guild

17. Bound in Voxygen source:
    - `voxygen/src/audio/sfx/mod.rs` `VoiceKind` now has `MobLeviathan`,
      `MobAshenColossus`, `MobStarfallHerald`, `MobEmberheartTitan`,
      `MobRegrowthHydra` and `MobAshbornPhoenix`.
    - `voice_for_family` maps all 14 mythic families (`dragon`, `wyrm`,
      `elder_dragon`, `troll`, `griffin`, `hydra`, `phoenix`, `titan`,
      `leviathan`, `ashen_colossus`, `starfall_herald`, `emberheart_titan`,
      `regrowth_hydra`, `ashborn_phoenix`).
    - `SfxEvent` now has `ThemeAshenColossus` and `ThemeStarfallHerald`.
    - `assets/voxygen/audio/sfx.ron` has full Utterance blocks (Calm, Angry,
      Hurt, Death) for all 14 VoiceKinds, including roar, attack, phase_change
      and footfall/wingbeat clips, plus the two theme entries.
    - `voxygen/src/scene/figure/overworld.rs` resolves every mythic creature
      through `common::overworld_art::resolve_mob_art_for`, so each of the 14
      draws its own VOX model, 512 PNG texture and animation RON.
    - `assets/common/overworld_art/mob_art.ron` and
      `assets/common/overworld_art/mythic_audio.ron` contain all 14 entries.
      `common/tests/mythic_round7.rs` checks that every mythic manifest entry is
      used and that every family mapping, clip file and Utterance key exists.

18. Still optional / not applied: the `AmbienceChannelTag::MythicLair` ambience
    lines in steps 8-10 are not in Voxygen yet. The lair interior uses vanilla
    sprites and blocks and does not depend on them.

19. World lair interiors: `world/src/site/plot/mythic_lair.rs` paints one
    walk-in lair per territory (`SiteKind::MythicLair`, fixed in
    `Civs::generate` at each territory centre) with its own hazard shape, altar,
    trophy plinth, warning marks and beast spawn. `LAIR_INTERIORS` in
    `common/src/mythic_round7.rs` is the shared data table.

20. Trophies: `/hunt place <beast>` checks the trophy item, places it in the
    world as a visible item drop and records it in `HuntState::placed_trophies`.
    A placed trophy grants a real Reckless + ProtectingWard buff inside its
    territory (applied in `server/src/sys/mythic_beasts.rs`, reported by
    `/hunt buff`). Placing both titan trophies sets `titan_unlocked`, grants
    `common.items.mythic.titanbound_seal` and gives the permanent Titanbound
    damage/guard edge while unlocked.

21. Hunter's guild: `/hunt guild` lists 5 paid contracts
    (`guild_hydra`, `guild_phoenix`, `guild_griffin`, `guild_wyrm`,
    `guild_elder`). `/hunt guild accept <id>` takes the coin fee; skinning pays
    the coin reward and records completion. `/hunt master` shows the master hunt
    and `/hunt master accept` opens only with 3 different mythic trophies; it
    targets the elder dragon and awards `common.items.mythic.master_hunter_seal`.

22. New beasts: `regrowth_hydra` (lost heads regrow weaker until the last) and
    `ashborn_phoenix` (burns to ash and is reborn once per fight) have their own
    models, textures, animations, call families, entity configs, loot tables,
    spawn sets and bestiary entries.
