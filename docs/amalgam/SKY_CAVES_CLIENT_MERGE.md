# Sky Caves client merge lines

Voxygen source was not edited on `sky-caves`. All sky/cave art, audio,
animations, entities, loot tables and data are already in `assets/` and
`common/src/sky_caves.rs`. The client merge chat must add the lines below.
Line numbers are for the `sky-caves` branch after the round 6 push.

## 1. Sound families: `voxygen/src/audio/sfx/mod.rs`

1. `VoiceKind` enum starts at line 246. After `MobTitan,` at line 297, add:

```rust
    MobLeviathan,
    MobAshenColossus,
    MobStarfallHerald,
    MobSkyWhale,
    MobSkyDrifter,
    MobSkySkylark,
    MobSkyPredator,
    MobMossboundColossus,
    MobRimewarden,
    MobMagmaTyrant,
```

2. `voice_for_family` starts at line 300. After `"titan" => VoiceKind::MobTitan,`
   at line 320, add:

```rust
        "leviathan" => VoiceKind::MobLeviathan,
        "ashen_colossus" => VoiceKind::MobAshenColossus,
        "starfall_herald" => VoiceKind::MobStarfallHerald,
        "skywhale" => VoiceKind::MobSkyWhale,
        "skydrifter" => VoiceKind::MobSkyDrifter,
        "skyskylark" => VoiceKind::MobSkySkylark,
        "skypredator" => VoiceKind::MobSkyPredator,
        "mossboundcolossus" => VoiceKind::MobMossboundColossus,
        "rimewardenboss" => VoiceKind::MobRimewarden,
        "magmatyrantboss" => VoiceKind::MobMagmaTyrant,
```

3. `overworld_voice` at line 325 and `overworld_voice_for` at line 333 already
   read the `sound_family` from `mob_art.ron`. If the match on `VoiceKind` in
   the audio layer is exhaustive, cover the ten new variants there.

## 2. Sound events: `assets/voxygen/audio/sfx.ron`

4. For each new `VoiceKind` (`MobLeviathan`, `MobAshenColossus`,
   `MobStarfallHerald`), add `Utterance(Calm, ...)`, `Utterance(Angry, ...)`,
   `Utterance(Hurt, ...)` and `Utterance(Death, ...)` blocks after the
   `MobTitan` blocks at lines 2957-2983, using:

```ron
    Utterance(Calm, MobSkyWhale): (
        files: [
            "voxygen.audio.sfx.overworld_mobs.skywhale_idle_1",
            "voxygen.audio.sfx.overworld_mobs.skywhale_idle_2",
        ],
        threshold: 2.0,
    ),
    Utterance(Angry, MobSkyWhale): (
        files: [
            "voxygen.audio.sfx.overworld_mobs.skywhale_attack_1",
            "voxygen.audio.sfx.overworld_mobs.skywhale_attack_2",
        ],
        threshold: 1.0,
    ),
    Utterance(Hurt, MobSkyWhale): (
        files: ["voxygen.audio.sfx.overworld_mobs.skywhale_hurt_1"],
        threshold: 0.5,
    ),
    Utterance(Death, MobSkyWhale): (
        files: ["voxygen.audio.sfx.overworld_mobs.skywhale_death_1"],
        threshold: 0.5,
    ),
```

5. Repeat the same shape for these families, using the matching
   `assets/voxygen/audio/sfx/overworld_mobs/<family>_<clip>_<n>.ogg` files:

| Family | Mob | Clips |
| --- | --- | --- |
| `skydrifter` | Manta Drifter | idle 1-2, attack 1-2, hurt 1, death 1 |
| `skyskylark` | High Skylark | idle 1-2, attack 1-2, hurt 1, death 1 |
| `skypredator` | Sky Stalker | idle 1-2, attack 1-2, hurt 1, death 1 |
| `mossboundcolossus` | Mossbound Colossus | idle 1-2, attack 1-2, hurt 1, death 1 |
| `rimewardenboss` | Rimewarden | idle 1-2, attack 1-2, hurt 1, death 1 |
| `magmatyrantboss` | Magma Tyrant | idle 1-2, attack 1-2, hurt 1, death 1 |

6. Theme ambience events: `SkyWind` already exists at line 221 of
   `assets/voxygen/audio/sfx.ron` and `SkyWind` is at line 154 of
   `voxygen/src/audio/sfx/mod.rs`. Weather reuses `SkyWind`, so no new event
   variant is needed for gusts, lightning, cloud banks or the void wind.
7. Sky call files already listed in `assets/common/overworld_art/mob_art.ron`
   under `sounds:` at line 2346: `skywhale` (line 2479), `mossboundcolossus`
   (line 2510), `magmatyrantboss` (line 2524). Other sky families follow the
   same block. The client needs only the `sfx.ron` user-facing entries in
   steps 4-5.

## 3. Block face textures

8. `assets/voxygen/texture/sky_caves/` has 27 face sets: for every id in
   `SKY_BLOCK_ART` (see `common/src/sky_caves.rs`), the files
   `<id>_top_{albedo,normal,roughness}.png` and
   `<id>_side_{albedo,normal,roughness}.png`.
9. `assets/voxygen/texture/overworld/manifest.ron`: add one
   `OverworldLayer` line per face id after the last layer before the closing
   `],` at line 224. Each line has this shape:

```ron
        OverworldLayer(id: "sky_stone_top", albedo: "voxygen.texture.overworld.sky_caves.sky_stone_top_albedo", normal: "voxygen.texture.overworld.sky_caves.sky_stone_top_normal", roughness: "voxygen.texture.overworld.sky_caves.sky_stone_top_roughness"),
```

   The 27 ids are: `moss_stone`, `crystal_stone`, `fungal_stone`, `ice_stone`,
   `lava_stone`, `abyss_stone`, `moss_light`, `crystal_light`, `fungal_light`,
   `ice_light`, `lava_light`, `abyss_light`, `moss_ore`, `crystal_ore`,
   `fungal_ore`, `ice_ore`, `lava_ore`, `abyss_ore`, `crystal_cluster`,
   `mushroom_shelf`, `ice_spike`, `lava_crust`, `hanging_moss`,
   `abyss_pillar`, `sky_stone`, `sky_ore`, `mine_ore`.
10. `voxygen/src/mesh/overworld_materials.rs`: generated file.
    `TYPE_COUNT` is at line 6 and `block_type` starts at line 9. Add colour
    and kind arms for every `SKY_BLOCK_ART` kind (`BlockKind` values `0x50`
    through `0x71`, see `common/src/terrain/block.rs`), plus the new block
    colours used by round 6: cloud shelf `[236, 240, 248]` (kind `SkyStone`,
    `0x53`) and the mine level blocks `MossOre` (`0x5D`), `CrystalOre`
    (`0x5E`), `SkyStone` rockfall `[150, 142, 130]`, `CrystalCluster`
    `[188, 224, 255]`. Raise `TYPE_COUNT` if the generator adds new rows.
11. Weather, dungeon floors, mine depth levels and the airship dock reuse
    existing block kinds (`SkyStone`, `Wood`, `GlowingCrystal`, `MineRail`,
    `Minecart`, `MossOre`, `CrystalOre`, `CrystalCluster`, `GlowingFungus`).
    No new client block kind is needed for round 6.

## 4. Bestiary reading and checks

12. Bestiary and lore live in game data in `common/src/sky_caves.rs`
    (`SKY_BESTIARY`, 8 entries). A player reads one entry per talk with Elder
    Windrose in any windwright village. The same text is in
    `docs/amalgam/SKY_CAVES_BESTIARY.md`.
13. After the client lines, run `cargo check -p veloren-voxygen` and check
    that `sky_caves` block textures load, the sky/boss voices play and the
    `SkyWind` ambience loop is audible.

## Round 7 client lines

No new client lines are required for round 7. Airship boarding, steering, cargo,
passengers and weather damage; sky creature routines, nests, feeding, migration
and taming; the late Windwright quests and final choice; the Deep Abyss breach
invasion and seal; and cave lakes, farmable cave plants and night cave
creatures are all server/data driven and reuse existing client assets and chat.
If the merge chat adds airship or cave-lake art later, add the new block kinds
and airship model in the same places listed above.

## Round 8 client lines

Round 8 adds two sky bosses with their own models, textures, animations and sound sets:
`dusk_stormcaller` (Duskhollow) and `sunspire_abyss_warden` (Sunspire breach).
The model, texture, animation, entity, loot table and sound files are already in
`assets/`. The client merge chat must add these sound lines.

1. In `voxygen/src/audio/sfx/mod.rs`, add to `VoiceKind` after `MobMagmaTyrant,`:

```rust
    MobDuskStormcaller,
    MobSunspireAbyssWarden,
```

2. In `voice_for_family`, add:

```rust
        "duskstormcaller" => VoiceKind::MobDuskStormcaller,
        "sunspirewarden" => VoiceKind::MobSunspireAbyssWarden,
```

3. In `assets/voxygen/audio/sfx.ron`, add the same four Utterance blocks
   (`Calm`, `Angry`, `Hurt`, `Death`) for `MobDuskStormcaller` and
   `MobSunspireAbyssWarden`, using the files:

```ron
    Utterance(Calm, MobDuskStormcaller): (
        files: [
            "voxygen.audio.sfx.overworld_mobs.duskstormcaller_idle_1",
            "voxygen.audio.sfx.overworld_mobs.duskstormcaller_idle_2",
        ],
        threshold: 2.0,
    ),
    Utterance(Angry, MobDuskStormcaller): (
        files: [
            "voxygen.audio.sfx.overworld_mobs.duskstormcaller_attack_1",
            "voxygen.audio.sfx.overworld_mobs.duskstormcaller_attack_2",
        ],
        threshold: 1.0,
    ),
    Utterance(Hurt, MobDuskStormcaller): (
        files: ["voxygen.audio.sfx.overworld_mobs.duskstormcaller_hurt_1"],
        threshold: 0.5,
    ),
    Utterance(Death, MobDuskStormcaller): (
        files: ["voxygen.audio.sfx.overworld_mobs.duskstormcaller_death_1"],
        threshold: 0.5,
    ),
```

   Repeat the shape for `MobSunspireAbyssWarden` with family `sunspirewarden`.

4. `assets/common/overworld_art/mob_art.ron` already lists both bosses and their
   sound families (`duskstormcaller`, `sunspirewarden`).
5. No new block kinds are needed for round 8. The airship use marker, cave plant
   use marker, shipwright NPC and home plots reuse existing blocks and assets.

## Round 9 client lines

Round 9 binds the round 8-9 sky content in voxygen and adds the sky screens.
All of this is now applied on `sky-caves`; the merge chat only needs to keep
these lines if it resolves conflicts.

1. Boss models and calls. `VoiceKind` now has `MobDuskStormcaller` and
   `MobSunspireAbyssWarden` (after `MobTitan`, the last existing variant) with
   `voice_for_family` arms `"duskstormcaller"` and `"sunspirewarden"`. The four
   `Calm`/`Angry`/`Hurt`/`Death` `Utterance` blocks for both bosses are in
   `assets/voxygen/audio/sfx.ron`, using the existing `overworld_mobs` OGGs.
   The models (`assets/voxygen/voxel/overworld_mobs/dusk_stormcaller.vox`,
   `sunspire_abyss_warden.vox`) and textures are resolved through
   `voxygen/src/sky_caves.rs`.
2. Client registry and test. `voxygen/src/sky_caves.rs` is the client path for
   every sky mob and boss (`sky_mob_client_art`), every sky item
   (`sky_item_card` reads `assets/common/item_i18n_manifest.ron`) and every
   screen action (`SkyAction::command_args`). Its tests
   `every_sky_mob_and_boss_uses_client_art_and_boss_calls_are_bound` and
   `every_sky_item_manifest_entry_is_used_by_client_cards` fail if a sky mob,
   boss, boss voice, boss call or sky item manifest entry is not used.
3. Sky screens. `voxygen/src/hud/sky_panel.rs` (`SkyPanel`) is opened by the
   client command `/skyui` (`ClientChatCommand::SkyUi`) or
   `/skyui <shop|home|dock|waystones|pirates>`. It has tabs for:
   - Shipwright shop (`AIRSHIP_UPGRADES`, cost item and count, Fit action);
   - Sky home plots (`ISLAND_LOOKS`: ground block, plant, creature set and
     Claim / Chest / Bed / Waystone actions);
   - Docks and routes (`TRADE_ROUTES`: from/to, next departure countdown, trip
     time, cargo item and amount, cargo price, pay coins, Join action);
   - Waystone travel (each island, travel action);
   - Sky pirates (`SKY_PIRATES`: route, hull, Attack / Board / Take actions).
   The panel sends server commands through `Event::SendCommand("sky", args)`;
   the server handles `/sky` in `server/src/cmd.rs` with actions `shop`,
   `upgrade <id>`, `home <claim|chest|bed|waystone> <island>`,
   `waystone <island>`, `run <route>` and `pirate <attack|board|take> <id>`.
4. Sky pirates. Three pirate airships (`red_keel`, `storm_jackdaw`,
   `ash_hook`) patrol trade routes. The server ticks them in
   `server/src/sys/sky_caves.rs`; they chase and damage players in their
   attack range, and the player can fire from the deck, board a ship below half
   hull and take its loot and bounty.
5. Six islands, six looks. Each `ISLAND_LOOKS` row has its own ground block and
   texture (`moss_stone`, `crystal_stone`, `fungal_stone`, `ice_stone`,
   `lava_stone`, `abyss_stone`), its own plant texture under
   `assets/voxygen/texture/sky_islands/<island>_plant.png` and its own disjoint
   creature set. The world layer places the ground blocks, plants and island
   creatures (skipping boss mobs, which use their boss spawns).
6. Moving air and clouds. `common/src/states/glide.rs` applies
   `apply_vertical_wind` (three updrafts lift, three downdrafts push down).
   The world layer places four cloud platforms (`CLOUD_PLATFORMS`) to land on.
7. No new block kinds are needed for round 9. Updates `docs/amalgam/SKY_CAVES_CLIENT_MERGE.md`;
   merge with `origin/mythic-beasts` and run the full common suite plus
   `cargo check --release -p veloren-voxygen` and `cargo check --release -p veloren-server`.
