# Overworld texture credits

All overworld block textures in `assets/voxygen/texture/overworld/` are original
procedural art made for Amalgam: The Shattered Realms. No third-party images
are used.

- Generator: `scripts/generate_overworld_textures.py`
- Resolution: 512 x 512 pixels per map
- Files per material: `<id>_albedo.png` (RGB) and `<id>_normal.png`
  (RGB tangent-space normal, alpha = roughness)
- Seed: the SHA-256 hash of the material id, so every material has its own
  pattern and a rerun gives the same result
- Atlas layout: 8 columns x 8 rows, 4 px wrapped padding
  per tile, loaded by `voxygen/src/texture_pack.rs`
- Materials: 64 of 64 slots
- Old Veloren-style 8-family pack in `assets/voxygen/texture/pbr/` is kept
  only as a fallback when the overworld pack is missing or invalid
- Realm block textures in `assets/voxygen/texture/realms/` are not changed by
  this pass

## Material list (atlas layer index)

| Layer | Id | Name | Category | Style |
|---|---|---|---|---|
| 0 | `grass_top` | Grass Top | Ground | `grass_top` |
| 1 | `grass_side` | Grass Side | Ground | `grass_side` |
| 2 | `dirt` | Dirt | Ground | `soil` |
| 3 | `coarse_dirt` | Coarse Dirt | Ground | `soil` |
| 4 | `mud` | Mud | Ground | `mud` |
| 5 | `clay` | Clay | Ground | `clay` |
| 6 | `sand` | Sand | Ground | `sand` |
| 7 | `sand_desert` | Desert Sand | Ground | `sand` |
| 8 | `gravel` | Gravel | Ground | `gravel` |
| 9 | `water_edge` | Wet Shore | Ground | `water_edge` |
| 10 | `moss` | Moss | Ground | `moss` |
| 11 | `stone` | Stone | Stone | `stone` |
| 12 | `stone_dark` | Dark Basalt | Stone | `stone` |
| 13 | `stone_cold` | Cold Stone | Stone | `stone` |
| 14 | `stone_warm` | Warm Sandstone | Stone | `stone` |
| 15 | `stone_deep` | Deep Slate | Stone | `stone` |
| 16 | `weak_rock` | Cracked Rock | Stone | `stone` |
| 17 | `glowing_rock` | Glowing Rock | Stone | `glowing_rock` |
| 18 | `granite` | Granite | Stone | `granite` |
| 19 | `obsidian` | Obsidian | Stone | `obsidian` |
| 20 | `cobble` | Cobblestone | Stone | `cobble` |
| 21 | `stone_mossy` | Mossy Stone | Stone | `stone_mossy` |
| 22 | `stone_bricks` | Stone Bricks | Stone | `stone_bricks` |
| 23 | `bricks` | Chipped Bricks | Stone | `bricks` |
| 24 | `plaster` | Plaster | Stone | `plaster` |
| 25 | `roof_tiles` | Roof Tiles | Stone | `roof_tiles` |
| 26 | `thatch` | Thatch | Stone | `thatch` |
| 27 | `straw` | Straw | Stone | `straw` |
| 28 | `hay` | Hay | Stone | `hay` |
| 29 | `wattle` | Woven Wattle | Stone | `wattle` |
| 30 | `snow` | Snow | Cold | `snow` |
| 31 | `snow_packed` | Packed Snow | Cold | `snow` |
| 32 | `ice` | Ice | Cold | `ice` |
| 33 | `log_oak` | Oak Log | Wood | `bark` |
| 34 | `log_pine` | Pine Log | Wood | `bark` |
| 35 | `log_birch` | Birch Log | Wood | `bark` |
| 36 | `log_palm` | Palm Log | Wood | `bark` |
| 37 | `log_acacia` | Acacia Log | Wood | `bark` |
| 38 | `log_redwood` | Redwood Log | Wood | `bark` |
| 39 | `log_frostpine` | Frostpine Log | Wood | `bark` |
| 40 | `log_dead` | Dead Log | Wood | `bark` |
| 41 | `planks_oak` | Oak Planks | Wood | `planks` |
| 42 | `planks_dark` | Dark Planks | Wood | `planks` |
| 43 | `planks_light` | Light Planks | Wood | `planks` |
| 44 | `leaves_oak` | Oak Leaves | Leaves | `leaves` |
| 45 | `leaves_pine` | Pine Leaves | Leaves | `leaves` |
| 46 | `leaves_palm` | Palm Leaves | Leaves | `leaves` |
| 47 | `leaves_cherry` | Cherry Leaves | Leaves | `leaves` |
| 48 | `leaves_autumn` | Autumn Leaves | Leaves | `leaves` |
| 49 | `leaves_frostpine` | Frostpine Leaves | Leaves | `leaves` |
| 50 | `leaves_mangrove` | Mangrove Leaves | Leaves | `leaves` |
| 51 | `glowing_mushroom` | Glowing Mushroom | Leaves | `mushroom` |
| 52 | `ore_coal` | Coal Ore | Ore | `ore` |
| 53 | `ore_copper` | Copper Ore | Ore | `ore` |
| 54 | `ore_iron` | Iron Ore | Ore | `ore` |
| 55 | `ore_tin` | Tin Ore | Ore | `ore` |
| 56 | `ore_silver` | Silver Ore | Ore | `ore` |
| 57 | `ore_gold` | Gold Ore | Ore | `ore` |
| 58 | `ore_cobalt` | Cobalt Ore | Ore | `ore` |
| 59 | `ore_velorite` | Velorite Ore | Ore | `ore` |
| 60 | `ore_lodestone` | Lodestone Ore | Ore | `ore` |
| 61 | `ore_bloodstone` | Bloodstone Ore | Ore | `ore` |
| 62 | `gem_amethyst` | Amethyst Ore | Ore | `gem` |
| 63 | `gem_ruby` | Ruby Ore | Ore | `gem` |
