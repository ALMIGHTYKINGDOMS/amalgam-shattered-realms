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
The risen phoenix keeps the same drop table and dies for good.
