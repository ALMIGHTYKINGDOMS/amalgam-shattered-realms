# Mythic beasts of the overworld

Mythic beasts use the existing wild mob, loot table, overworld art, head regrow,
mount and 3D utterance systems. The shared data rows and rules live in
`common/src/mythic_beasts.rs`.

| Beast | Entity | Where it spawns | Own drops | Special |
|---|---|---|---|---|
| Drake | `common.entity.wild.aggressive.drake` | Temperate plains (lowlands) | Drake Scale | Fire breath |
| Wyrm | `common.entity.wild.aggressive.wyrm` | Tundra rock (mountains) | Wyrm Scale | Flies, frost breath |
| Elder Dragon | `common.entity.wild.aggressive.elder_dragon` | Temperate rare spawns, dragon lair | Elder Dragon Scale | Sleeps on hoard, wakes with a roar, fire breath |
| Bridge Troll | `common.entity.wild.aggressive.bridge_troll` | Under bridges, caves, rock spawns | Troll Heart | Slow, regenerates, throws rocks, weak to fire |
| Griffin | `common.entity.wild.aggressive.griffin` | Tundra and desert rock (high peaks) | Griffin Feather, Griffin Talon | Dives at players, tamable late-game mount |
| Swamp Hydra | `common.entity.wild.aggressive.swamp_hydra` | Tropical river (swamp) | Hydra Venom, Hydra Heart | Three heads, heads regrow unless burned |
| Ember Phoenix | `common.entity.wild.aggressive.ember_phoenix` | Desert hot and wasteland | Phoenix Feather, Phoenix Ash | Rises once from death, fire trail |
| Ancient Titan | `common.entity.wild.aggressive.ancient_titan` | Temperate rare and desert wasteland | Titan Core | Very rare roaming world boss, hostile in its land |
| Regrowth Hydra | `common.entity.wild.aggressive.regrowth_hydra` | Deep swamp, tropical river | Regrowth Hydra Gall, Regrowth Hydra Venom | Five heads; each lost head regrows weaker until the last |
| Ashborn Phoenix | `common.entity.wild.aggressive.ashborn_phoenix` | Desert hot, volcanic ash | Ashborn Phoenix Plume, Ashborn Phoenix Ash | Burns to ash and is reborn once per fight at reduced health |

## Spawn and audio

- Rare spawns roll from `MythicBeastDef::rare_chance_per_minute`.
- A rare encounter shows tracks first, then distant roars before the beast is
  visible (`RARE_ENCOUNTER_CUES`).
- Every beast has its own VOX model, 512 texture, animation set and mono OGG
  voice clips. `sfx.ron` gives each family its own calm, angry, hurt and death
  utterance. `Outcome::Utterance` carries the overworld art id, so a mythic beast
  that shares a body with another mob still uses its own voice.

## Lairs and structures

The elder dragon lair layout is declared in `DRAGON_LAIR`: stone walls, bone
piles, gold piles, a hoard chest and one sleeping elder dragon. Bridge trolls
spawn on bridge plots (`world/src/site/plot/bridge.rs`) and in caves
(`world/src/layer/cave.rs`).

## Head regrow

`RegrowHeadEvent` now skips regrowth while the hydra has the Burning buff. A
burned head stays severed; a normal cut grows back.

## Rebirth

The ember phoenix transforms on death into `common.entity.spot.ember_phoenix_risen`.
The risen phoenix keeps the same drop table and dies for good. It can also rebirth
once from its own ashes at half health unless fire was used on the body.

## Combat depth

Every mythic beast has a `CombatPatternDef` in `common/src/mythic_beasts.rs` with at
least two phases. Each phase owns a telegraph, a strike, a weakness window where it
takes double damage, and a recovery. The server system drives the phase change,
weakness bonus, special strike, phase-change event and hit voice.

- Griffin: dive and grab from range, with a tighter telegraph in phase two.
- Swamp hydra: cut heads regrow after 8 seconds unless the cut was burned. Phase two
  adds stronger poison strikes.
- Ember phoenix: rises once from its ashes. Phase two starts low on health.
- Meridian leviathan: wakes below water when a player comes close, dives to recover,
  then strikes with a wake-and-dive slam and chill.
- Ancient titan: ground slam with knockback. The titan is staggered after a slam and
takes extra damage during the weakness window.

Each family owns hit, death and phase-change clips in `sfx.ron`.

## Troll bridges and dens

Bridge trolls guard bridges (`world/src/site/plot/bridge.rs`) and caves
(`world/src/site/plot/troll_cave.rs`). Interacting with a bridge troll starts a toll
check: 3 gold ore lets the player cross in peace, and refusal turns the troll
hostile. The troll drop table has a rare Bridge Warden item.

## Dragon lairs and hoards

Dragon lairs are placed in mountains and badlands. Each lair has a hoard room, a
perch, a narrow entrance and a bone field outside. The lair picks a Wyrm, Drake or
Elder Dragon variant by biome and player level. The hoard chest is the only source
of Dragonfire Ore and Dragon Eggs.

## Secret bosses

Two secret bosses sit in hidden `SecretArena` sites placed by world generation.
Each arena has a clue chest. Ruin chests can also hold the clue map fragment or
book. A boss stays passive unless a player carries the clue item. Each boss drops
one unique item.

## Distribution

`SPAWN_RULES` sets biome, level band, weight and structure for each beast. Rarer
beasts have smaller weights so they stay special. Leviathan joins the temperate and
tropical ocean spawn sets.

## Finished art, animation and sound

`scripts/generate_mythic_assets.py` builds the finished look and sound:

- Every creature owns a VOX model, a 512x512 texture and an animation set with
  idle, move, attack, hit, death and phase-change clips. Models, textures and
  animations are not shared with other creatures.
- Every creature owns a synthesized sound family with idle, roar, wingbeat or
  footfall, attack, hurt/hit, death and phase-change clips.
- The dragon lair has a wind and bone-rattle ambience loop.
- The Ashen Colossus and Starfall Herald each have their own theme sting.
- Lair and arena props (hoard pile, egg clutch, bone field, perch, pillars, ring,
  warning mural) have own VOX models and textures in
  `assets/common/overworld_art/mythic_props.ron`.
- `assets/common/overworld_art/mythic_audio.ron` lists every audio clip and its
  event use.

## Gear from the hunt

`scripts/generate_mythic_gear.py` adds Hydra Scale, Phoenix Ember and Titan Plate
to the beast loot tables. Seventeen recipes in
`assets/common/overworld_crafting_recipes.ron` turn hunt parts into real gear and
food: weapons, chest armour, leggings, pauldrons, helmet, ring, charm and two
complex foods. Every recipe has real item stats and item text.

## Lair and arena dressing

Dragon lairs have a dressed entrance path, warning bones along the path, carved
warning murals, fire bowls and glowing lights, and a gold sight line from the door
to the hoard. Secret arenas have a gate gap and path, star-cut floor rings and
spokes, bones along the approach, pillar fire bowls, street lamps and wall murals.

## Bestiary

The player-readable lore lives in `BESTIARY` in `common/src/mythic_beasts.rs` and
in `docs/amalgam/BESTIARY.md`. Each entry gives look, habitat, weakness and the
first way to find the creature.

## Round 6: territories, hunts, gear, titans and drop tables

- Territories live in `common/src/mythic_content.rs` (`TERRITORIES`): each of
the 9 open-world mythic beasts owns a named region with a lair centre, local
signs, weather and prey. `/hunt territory [beast]` reports the nearest or named
territory.
- Five contracts (`stormwing`, `marshmother`, `cinderplume`, `abyssal_maw`,
`stonefather`) have a 3-step hunt: `/hunt track`, `/hunt bait` with the contract's
`bait_item`, `/hunt trap` with its `trap_item` to weaken the beast, then kill and
`/hunt skin` for the trophy and a short story line.
- Each of the 9 open-world beasts has 3 mythic gear pieces (`GEAR_SETS`: weapon,
armour and trinket) with unique stats and a 2-piece/3-piece set bonus
(`SET_BONUSES`, evaluated by `set_bonus_state`). `/hunt gear [beast]` lists them.
- Two titan-class group fights live in `TITANS`: `ancient_titan` (`rubble_rings`)
and `emberheart_titan` (`lava_vents`). Each needs 4+ players, has 3 phases and a
telegraphed lair hazard.
- `all_drop_table_owners()` lists a unique table for every mythic mob (12),
ripe crop (8) and breakable block (43); `common/tests/mythic_round6.rs` checks
that no two share one and that crop/block tables yield their own item.


## Round 7: client binding, lairs, placeable trophies and guild

- All 12 non-titan mythic beasts and both titans (`MYTHIC_CLIENT_CREATURES`,
  14 rows) now draw their own model, texture and animation through the existing
  `voxygen/src/scene/figure/overworld.rs` manifest resolver and play their own
  calls through `VoiceKind` mappings in `voxygen/src/audio/sfx/mod.rs` and
  `assets/voxygen/audio/sfx.ron`. `common/tests/mythic_round7.rs` fails if any
  mythic manifest entry is unused or missing a clip, Utterance or family mapping.
- New beasts: `regrowth_hydra` starts with 5 heads, each regrowth is weaker
  (`RegrowthHydraState`, `regrowth_hydra_damage_mult`), and the last head cannot
  regrow; `ashborn_phoenix` is reborn once per fight at 40% health
  (`ashborn_phoenix_death`), the second death is final. Both have own entity
  configs, loot tables, call families, spawn sets and bestiary entries.
- Lair interiors: each of the 9 territories has a walk-in lair painted by
  `world/src/site/plot/mythic_lair.rs` and placed at the territory centre by
  `Civs::generate`. Each lair has a unique hazard (burning vent, ice floor, fire
  breath, river surge, wind gust, venom pool, fire wall, falling rubble, tide
  well), an altar, a trophy plinth, warning marks and a beast spawn.
- Trophies: `/hunt place <beast>` places a matching trophy as a visible world
  drop. Inside that territory it grants a small real Reckless + ProtectingWard
  buff (`TROPHY_BUFFS`, `trophy_buff_for`, `/hunt buff`). Placing both titan
  trophies unlocks `common.items.mythic.titanbound_seal` and the permanent
  Titanbound +5% damage / +3 guard edge while unlocked.
- Hunter's guild: `/hunt guild` lists 5 paid contracts with a coin fee and a
  coin reward on skinning; `/hunt guild accept <id>` takes the fee. `/hunt
  master` / `/hunt master accept` opens only with 3 different mythic trophies,
  targets the elder dragon and awards `common.items.mythic.master_hunter_seal`.
- `/hunt lair [beast]` reports the lair name, entrance, hazard, altar and plinth
  and sets the marker at the territory centre.
