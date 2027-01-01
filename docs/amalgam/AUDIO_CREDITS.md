# Amalgam Audio Credits

All sounds added for Amalgam 3D overworld audio are free CC0. No paid or
unknown-licence audio is used. Positional one-shot sounds are small mono OGG
files.

## 1. Positional playback sounds (reused)

These files already exist in the repository. Their authors and licences are in
`assets/credits.ron` (entries under `sounds`).

| Use | File(s) | Source | Licence |
| --- | --- | --- | --- |
| Footsteps | `assets/voxygen/audio/sfx/footsteps/*.ogg` | Veloren upstream asset set, listed in `assets/credits.ron` | See entry in `assets/credits.ron` (CC0 / CC BY per upstream credit) |
| Block break / mining | `assets/voxygen/audio/sfx/footsteps/stone_step_1.ogg`, `assets/voxygen/audio/sfx/abilities/pickaxe_*.ogg` | Veloren upstream asset set | See `assets/credits.ron` |
| Seam forge craft | `assets/voxygen/audio/sfx/crafting/hammer.ogg` | Veloren upstream asset set | See `assets/credits.ron` |
| Fishing splash | `assets/voxygen/audio/sfx/footsteps/splash_small.ogg`, `splash_medium.ogg` | Veloren upstream asset set | See `assets/credits.ron` |
| Overworld mob calls, hurt, death | `assets/voxygen/audio/sfx/overworld_mobs/*.ogg` | Amalgam project, generated from scratch by `scripts/generate_overworld_art.py` | CC0-1.0 (original procedural synthesis, no third-party samples). Baby mobs play the same family clips at a higher pitch (scale below 0.9 raises playback rate up to 1.5x). |

## 2. Place ambience and weather loops

| Use | File(s) | Source | Licence |
| --- | --- | --- | --- |
| Open wind | `assets/voxygen/audio/ambience/wind.ogg` | Veloren upstream asset set | See `assets/credits.ron` |
| Rain loop | `assets/voxygen/audio/ambience/rain.ogg` | Veloren upstream asset set | See `assets/credits.ron` |
| Thunder crack | `assets/voxygen/audio/sfx/ambient/lightning_1.ogg` | Veloren upstream asset set | See `assets/credits.ron` |
| Forest birdsong (4 variants), mountain wind, lake water, cave drips, cave rumble, village chatter, market chatter, night crickets, snow hush, storm wind | `assets/voxygen/audio/ambience/*.ogg` listed below | Amalgam project, generated from scratch by `scripts/generate_amalgam_audio.py` | CC0-1.0 (original procedural synthesis, no third-party samples) |

Weather sounds:

- Rain loop uses the existing `ambience/rain.ogg` and fades with local rain.
- Thunder crack uses the existing `sfx/ambient/lightning_1.ogg` on lightning
  events, delayed by distance at about 340 m/s.
- Snow hush (`snow_hush.ogg`) blends in cold snowy or cloudy weather.
- Storm wind (`storm_wind.ogg`) blends in strong wind, with slow gust swells.

New ambience files generated for this feature:

- `assets/voxygen/audio/ambience/forest_birds_1.ogg`
- `assets/voxygen/audio/ambience/forest_birds_2.ogg`
- `assets/voxygen/audio/ambience/forest_birds_3.ogg`
- `assets/voxygen/audio/ambience/forest_birds_4.ogg`
- `assets/voxygen/audio/ambience/mountain_wind.ogg`
- `assets/voxygen/audio/ambience/lake_water.ogg`
- `assets/voxygen/audio/ambience/cave_drips.ogg`
- `assets/voxygen/audio/ambience/cave_rumble.ogg`
- `assets/voxygen/audio/ambience/village_chatter.ogg`
- `assets/voxygen/audio/ambience/market_chatter.ogg`
- `assets/voxygen/audio/ambience/crickets_night.ogg`
- `assets/voxygen/audio/ambience/snow_hush.ogg`
- `assets/voxygen/audio/ambience/storm_wind.ogg`

## 3. Settings and mobile audio routing

- `AudioSettings` now stores `mob_volume` and `sound_carry_distance` next to the
  other audio values. Both load from `settings.ron` like the existing sliders.
- Sound settings window shows Master, Inactive Window, Music, Sound Effects,
  Instrument, Ambience, Mob, Sound Carry Distance, rain, indoor, music spacing
  and SFX channel capacity controls.
- `sound_carry_distance` ranges from 32 to 640 blocks and controls positional
  culling, attenuation and spatial track distance.
