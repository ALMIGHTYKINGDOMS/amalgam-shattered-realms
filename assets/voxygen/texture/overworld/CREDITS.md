# Overworld texture credits

All overworld block textures in `assets/voxygen/texture/overworld/` are original
procedural art made for Amalgam: The Shattered Realms. No third-party images
are used.

- Generator: `scripts/generate_overworld_textures.py`
- Source resolution: 512 x 512 pixels per map
- In-game atlas tile: 256 x 256 (downsampled from the 512 sources)
- Atlas: 16 columns x 19 rows, 2 px wrapped padding
- Variants: 2 seeded texture variants per layer; the terrain shader
  adds position-picked rotation and mirror variants (8 combinations per layer)
- Files per layer variant: albedo JPG (PNG RGBA for leaf cutouts), normal JPG,
  separate roughness JPG
- 149 layers, 298 atlas tiles, 89 block types
- Exact per-face mapping: each block type names its own top, bottom and side
  layer in `manifest.ron` and in the generated shader table. The shader does
  not pick layers from block colour.
- Rust block lookup: `voxygen/src/mesh/overworld_materials.rs`
- Old 8-family pack in `assets/voxygen/texture/pbr/` is fallback only
- Realm block textures in `assets/voxygen/texture/realms/` are not changed

## Block types

| Type | Id | Name | Top | Bottom | Side | Rotated side |
|---|---|---|---|---|---|---|
| 0 | `grass` | Grass Block | `grass_top` | `grass_bottom` | `grass_side` | - |
| 1 | `dirt` | Dirt | `dirt_top` | `dirt_bottom` | `dirt_side` | - |
| 2 | `coarse_dirt` | Coarse Dirt | `coarse_dirt` | `coarse_dirt` | `coarse_dirt` | - |
| 3 | `mud` | Mud | `mud` | `mud` | `mud` | - |
| 4 | `clay` | Clay | `clay` | `clay` | `clay` | - |
| 5 | `sand` | Sand | `sand_top` | `sand_top` | `sand_side` | - |
| 6 | `sand_desert` | Desert Sand | `sand_desert` | `sand_desert` | `sand_desert` | - |
| 7 | `gravel` | Gravel | `gravel` | `gravel` | `gravel` | - |
| 8 | `water_edge` | Wet Shore | `water_edge` | `water_edge` | `water_edge` | - |
| 9 | `moss` | Moss | `moss` | `moss` | `moss` | - |
| 10 | `path` | Dirt Path | `path_top` | `dirt_bottom` | `path_side` | - |
| 11 | `farmland` | Farmland | `farmland_top` | `dirt_bottom` | `farmland_side` | - |
| 12 | `crop_soil` | Crop Soil | `crop_soil` | `crop_soil` | `crop_soil` | - |
| 13 | `snow` | Snow Block | `snow_top` | `snow_bottom` | `snow_side` | - |
| 14 | `snow_packed` | Packed Snow | `snow_packed` | `snow_packed` | `snow_packed` | - |
| 15 | `ice` | Ice | `ice` | `ice` | `ice` | - |
| 16 | `stone` | Stone | `stone_top` | `stone_bottom` | `stone_side` | - |
| 17 | `stone_dark` | Dark Basalt | `stone_dark_top` | `stone_dark_side` | `stone_dark_side` | - |
| 18 | `stone_cold` | Cold Stone | `stone_cold_top` | `stone_cold_side` | `stone_cold_side` | - |
| 19 | `stone_warm` | Warm Sandstone | `stone_warm_top` | `stone_warm_side` | `stone_warm_side` | - |
| 20 | `stone_deep` | Deep Slate | `stone_deep_top` | `stone_deep_side` | `stone_deep_side` | - |
| 21 | `weak_rock` | Cracked Rock | `weak_rock` | `weak_rock` | `weak_rock` | - |
| 22 | `glowing_rock` | Glowing Rock | `glowing_rock` | `glowing_rock` | `glowing_rock` | - |
| 23 | `granite` | Granite | `granite` | `granite` | `granite` | - |
| 24 | `obsidian` | Obsidian | `obsidian` | `obsidian` | `obsidian` | - |
| 25 | `cobble` | Cobblestone | `cobble` | `cobble` | `cobble` | - |
| 26 | `stone_mossy` | Mossy Stone | `stone_mossy` | `stone_mossy` | `stone_mossy` | - |
| 27 | `stone_bricks` | Stone Bricks | `stone_bricks_top` | `stone_bricks_bottom` | `stone_bricks_side` | - |
| 28 | `bricks` | Bricks | `bricks_top` | `bricks_bottom` | `bricks_side` | - |
| 29 | `plaster` | Plaster | `plaster` | `plaster` | `plaster` | - |
| 30 | `roof_tiles` | Roof Tiles | `roof_tiles_top` | `roof_tiles_top` | `roof_tiles_side` | - |
| 31 | `thatch` | Thatch | `thatch_top` | `thatch_side` | `thatch_side` | - |
| 32 | `straw` | Straw | `straw` | `straw` | `straw` | - |
| 33 | `hay` | Hay | `hay` | `hay` | `hay` | - |
| 34 | `wattle` | Woven Wattle | `wattle` | `wattle` | `wattle` | - |
| 35 | `log_oak` | Oak Log | `log_oak_end` | `log_oak_end` | `log_oak` | - |
| 36 | `log_pine` | Pine Log | `log_pine_end` | `log_pine_end` | `log_pine` | - |
| 37 | `log_birch` | Birch Log | `log_birch_end` | `log_birch_end` | `log_birch` | - |
| 38 | `log_palm` | Palm Log | `log_palm_end` | `log_palm_end` | `log_palm` | - |
| 39 | `log_acacia` | Acacia Log | `log_acacia_end` | `log_acacia_end` | `log_acacia` | - |
| 40 | `log_redwood` | Redwood Log | `log_redwood_end` | `log_redwood_end` | `log_redwood` | - |
| 41 | `log_frostpine` | Frostpine Log | `log_frostpine_end` | `log_frostpine_end` | `log_frostpine` | - |
| 42 | `log_dead` | Dead Log | `log_dead_end` | `log_dead_end` | `log_dead` | - |
| 43 | `planks_oak` | Oak Planks | `planks_oak` | `planks_oak` | `planks_oak` | `planks_oak_rot` |
| 44 | `planks_dark` | Dark Planks | `planks_dark` | `planks_dark` | `planks_dark` | `planks_dark_rot` |
| 45 | `planks_light` | Light Planks | `planks_light` | `planks_light` | `planks_light` | `planks_light_rot` |
| 46 | `leaves_oak` | Oak Leaves | `leaves_oak` | `leaves_oak` | `leaves_oak` | - |
| 47 | `leaves_pine` | Pine Leaves | `leaves_pine` | `leaves_pine` | `leaves_pine` | - |
| 48 | `leaves_palm` | Palm Leaves | `leaves_palm` | `leaves_palm` | `leaves_palm` | - |
| 49 | `leaves_cherry` | Cherry Leaves | `leaves_cherry` | `leaves_cherry` | `leaves_cherry` | - |
| 50 | `leaves_autumn` | Autumn Leaves | `leaves_autumn` | `leaves_autumn` | `leaves_autumn` | - |
| 51 | `leaves_frostpine` | Frostpine Leaves | `leaves_frostpine` | `leaves_frostpine` | `leaves_frostpine` | - |
| 52 | `leaves_mangrove` | Mangrove Leaves | `leaves_mangrove` | `leaves_mangrove` | `leaves_mangrove` | - |
| 53 | `glowing_mushroom` | Glowing Mushroom | `glowing_mushroom` | `glowing_mushroom` | `glowing_mushroom` | - |
| 54 | `ore_coal` | Coal Ore | `ore_coal` | `ore_coal` | `ore_coal` | - |
| 55 | `ore_copper` | Copper Ore | `ore_copper` | `ore_copper` | `ore_copper` | - |
| 56 | `ore_iron` | Iron Ore | `ore_iron` | `ore_iron` | `ore_iron` | - |
| 57 | `ore_tin` | Tin Ore | `ore_tin` | `ore_tin` | `ore_tin` | - |
| 58 | `ore_silver` | Silver Ore | `ore_silver` | `ore_silver` | `ore_silver` | - |
| 59 | `ore_gold` | Gold Ore | `ore_gold` | `ore_gold` | `ore_gold` | - |
| 60 | `ore_cobalt` | Cobalt Ore | `ore_cobalt` | `ore_cobalt` | `ore_cobalt` | - |
| 61 | `ore_velorite` | Velorite Ore | `ore_velorite` | `ore_velorite` | `ore_velorite` | - |
| 62 | `ore_lodestone` | Lodestone Ore | `ore_lodestone` | `ore_lodestone` | `ore_lodestone` | - |
| 63 | `ore_bloodstone` | Bloodstone Ore | `ore_bloodstone` | `ore_bloodstone` | `ore_bloodstone` | - |
| 64 | `gem_amethyst` | Amethyst Ore | `gem_amethyst` | `gem_amethyst` | `gem_amethyst` | - |
| 65 | `gem_ruby` | Ruby Ore | `gem_ruby` | `gem_ruby` | `gem_ruby` | - |
| 66 | `metal_iron` | Iron Block | `metal_iron` | `metal_iron` | `metal_iron` | - |
| 67 | `metal_gold` | Gold Block | `metal_gold` | `metal_gold` | `metal_gold` | - |
| 68 | `metal_copper` | Copper Block | `metal_copper` | `metal_copper` | `metal_copper` | - |
| 69 | `metal_steel` | Steel Block | `metal_steel` | `metal_steel` | `metal_steel` | - |
| 70 | `glass` | Glass | `glass` | `glass` | `glass` | - |
| 71 | `wool_white` | White Wool | `wool_white` | `wool_white` | `wool_white` | - |
| 72 | `wool_red` | Red Wool | `wool_red` | `wool_red` | `wool_red` | - |
| 73 | `wool_blue` | Blue Wool | `wool_blue` | `wool_blue` | `wool_blue` | - |
| 74 | `cloth` | Cloth | `cloth` | `cloth` | `cloth` | - |
| 75 | `noble_castle_stone` | Castle Stone | `noble_castle_stone_top` | `noble_castle_stone_bottom` | `noble_castle_stone_side` | - |
| 76 | `noble_dressed_stone` | Dressed Stone | `noble_dressed_stone_top` | `noble_dressed_stone_bottom` | `noble_dressed_stone_side` | - |
| 77 | `noble_tower_stone` | Tower Stone | `noble_tower_stone_top` | `noble_tower_stone_bottom` | `noble_tower_stone_side` | - |
| 78 | `noble_battlement` | Battlement | `noble_battlement_top` | `noble_battlement_bottom` | `noble_battlement_side` | - |
| 79 | `noble_arrow_slit` | Arrow Slit | `noble_arrow_slit_top` | `noble_arrow_slit_bottom` | `noble_arrow_slit_side` | - |
| 80 | `noble_gate_metal` | Gate Metal | `noble_gate_metal_top` | `noble_gate_metal_bottom` | `noble_gate_metal_side` | - |
| 81 | `noble_jail_bars` | Jail Bars | `noble_jail_bars_top` | `noble_jail_bars_bottom` | `noble_jail_bars_side` | - |
| 82 | `noble_jail_floor` | Jail Floor | `noble_jail_floor_top` | `noble_jail_floor_bottom` | `noble_jail_floor_side` | - |
| 83 | `noble_jail_wall` | Jail Wall | `noble_jail_wall_top` | `noble_jail_wall_bottom` | `noble_jail_wall_side` | - |
| 84 | `festival_banner_cloth` | Festival Banner Cloth | `festival_banner_cloth_top` | `festival_banner_cloth_bottom` | `festival_banner_cloth_side` | - |
| 85 | `festival_stall_wood` | Festival Stall Wood | `festival_stall_wood_top` | `festival_stall_wood_bottom` | `festival_stall_wood_side` | - |
| 86 | `festival_stall_roof` | Festival Stall Roof | `festival_stall_roof_top` | `festival_stall_roof_bottom` | `festival_stall_roof_side` | - |
| 87 | `festival_post` | Festival Post | `festival_post_top` | `festival_post_bottom` | `festival_post_side` | - |
| 88 | `festival_bunting` | Festival Bunting | `festival_bunting_top` | `festival_bunting_bottom` | `festival_bunting_side` | - |

## Layers

| Index | Id | Style | Variants |
|---|---|---|---|
| 0 | `grass_top` | grass_top | 2 |
| 1 | `grass_side` | grass_side | 2 |
| 2 | `grass_bottom` | soil | 2 |
| 3 | `dirt_top` | soil | 2 |
| 4 | `dirt_side` | soil | 2 |
| 5 | `dirt_bottom` | soil | 2 |
| 6 | `coarse_dirt` | soil | 2 |
| 7 | `mud` | mud | 2 |
| 8 | `clay` | clay | 2 |
| 9 | `sand_top` | sand | 2 |
| 10 | `sand_side` | sand | 2 |
| 11 | `sand_desert` | sand | 2 |
| 12 | `gravel` | gravel | 2 |
| 13 | `water_edge` | water_edge | 2 |
| 14 | `moss` | moss | 2 |
| 15 | `path_top` | path | 2 |
| 16 | `path_side` | path_side | 2 |
| 17 | `farmland_top` | farmland | 2 |
| 18 | `farmland_side` | farmland_side | 2 |
| 19 | `crop_soil` | crop_soil | 2 |
| 20 | `snow_top` | snow | 2 |
| 21 | `snow_side` | snow_side | 2 |
| 22 | `snow_bottom` | snow | 2 |
| 23 | `snow_packed` | snow | 2 |
| 24 | `ice` | ice | 2 |
| 25 | `stone_top` | stone | 2 |
| 26 | `stone_side` | stone | 2 |
| 27 | `stone_bottom` | stone | 2 |
| 28 | `stone_dark_top` | stone | 2 |
| 29 | `stone_dark_side` | stone | 2 |
| 30 | `stone_cold_top` | stone | 2 |
| 31 | `stone_cold_side` | stone | 2 |
| 32 | `stone_warm_top` | stone | 2 |
| 33 | `stone_warm_side` | stone | 2 |
| 34 | `stone_deep_top` | stone | 2 |
| 35 | `stone_deep_side` | stone | 2 |
| 36 | `weak_rock` | stone | 2 |
| 37 | `glowing_rock` | glowing_rock | 2 |
| 38 | `granite` | granite | 2 |
| 39 | `obsidian` | obsidian | 2 |
| 40 | `cobble` | cobble | 2 |
| 41 | `stone_mossy` | stone_mossy | 2 |
| 42 | `stone_bricks_top` | stone_bricks | 2 |
| 43 | `stone_bricks_side` | stone_bricks | 2 |
| 44 | `stone_bricks_bottom` | stone_bricks | 2 |
| 45 | `bricks_top` | bricks | 2 |
| 46 | `bricks_side` | bricks | 2 |
| 47 | `bricks_bottom` | bricks | 2 |
| 48 | `plaster` | plaster | 2 |
| 49 | `roof_tiles_top` | roof_tiles | 2 |
| 50 | `roof_tiles_side` | roof_tiles | 2 |
| 51 | `thatch_top` | thatch | 2 |
| 52 | `thatch_side` | thatch | 2 |
| 53 | `straw` | straw | 2 |
| 54 | `hay` | hay | 2 |
| 55 | `wattle` | wattle | 2 |
| 56 | `log_oak` | bark | 2 |
| 57 | `log_oak_end` | log_ring | 2 |
| 58 | `log_pine` | bark | 2 |
| 59 | `log_pine_end` | log_ring | 2 |
| 60 | `log_birch` | bark | 2 |
| 61 | `log_birch_end` | log_ring | 2 |
| 62 | `log_palm` | bark | 2 |
| 63 | `log_palm_end` | log_ring | 2 |
| 64 | `log_acacia` | bark | 2 |
| 65 | `log_acacia_end` | log_ring | 2 |
| 66 | `log_redwood` | bark | 2 |
| 67 | `log_redwood_end` | log_ring | 2 |
| 68 | `log_frostpine` | bark | 2 |
| 69 | `log_frostpine_end` | log_ring | 2 |
| 70 | `log_dead` | bark | 2 |
| 71 | `log_dead_end` | log_ring | 2 |
| 72 | `planks_oak` | planks | 2 |
| 73 | `planks_oak_rot` | planks_rot | 2 |
| 74 | `planks_dark` | planks | 2 |
| 75 | `planks_dark_rot` | planks_rot | 2 |
| 76 | `planks_light` | planks | 2 |
| 77 | `planks_light_rot` | planks_rot | 2 |
| 78 | `leaves_oak` | leaf_cluster | 2 |
| 79 | `leaves_pine` | leaf_cluster | 2 |
| 80 | `leaves_palm` | leaf_cluster | 2 |
| 81 | `leaves_cherry` | leaf_cluster | 2 |
| 82 | `leaves_autumn` | leaf_cluster | 2 |
| 83 | `leaves_frostpine` | leaf_cluster | 2 |
| 84 | `leaves_mangrove` | leaf_cluster | 2 |
| 85 | `glowing_mushroom` | mushroom | 2 |
| 86 | `ore_coal` | ore | 2 |
| 87 | `ore_copper` | ore | 2 |
| 88 | `ore_iron` | ore | 2 |
| 89 | `ore_tin` | ore | 2 |
| 90 | `ore_silver` | ore | 2 |
| 91 | `ore_gold` | ore | 2 |
| 92 | `ore_cobalt` | ore | 2 |
| 93 | `ore_velorite` | ore | 2 |
| 94 | `ore_lodestone` | ore | 2 |
| 95 | `ore_bloodstone` | ore | 2 |
| 96 | `gem_amethyst` | gem | 2 |
| 97 | `gem_ruby` | gem | 2 |
| 98 | `metal_iron` | metal | 2 |
| 99 | `metal_gold` | metal | 2 |
| 100 | `metal_copper` | metal | 2 |
| 101 | `metal_steel` | metal | 2 |
| 102 | `glass` | glass | 2 |
| 103 | `wool_white` | wool | 2 |
| 104 | `wool_red` | wool | 2 |
| 105 | `wool_blue` | wool | 2 |
| 106 | `cloth` | cloth | 2 |
| 107 | `noble_castle_stone_top` | noble_stone | 2 |
| 108 | `noble_castle_stone_bottom` | noble_stone | 2 |
| 109 | `noble_castle_stone_side` | noble_stone | 2 |
| 110 | `noble_dressed_stone_top` | noble_stone | 2 |
| 111 | `noble_dressed_stone_bottom` | noble_stone | 2 |
| 112 | `noble_dressed_stone_side` | noble_stone | 2 |
| 113 | `noble_tower_stone_top` | noble_stone | 2 |
| 114 | `noble_tower_stone_bottom` | noble_stone | 2 |
| 115 | `noble_tower_stone_side` | noble_stone | 2 |
| 116 | `noble_battlement_top` | noble_stone | 2 |
| 117 | `noble_battlement_bottom` | noble_stone | 2 |
| 118 | `noble_battlement_side` | noble_stone | 2 |
| 119 | `noble_arrow_slit_top` | noble_stone | 2 |
| 120 | `noble_arrow_slit_bottom` | noble_stone | 2 |
| 121 | `noble_arrow_slit_side` | noble_stone | 2 |
| 122 | `noble_gate_metal_top` | noble_gate | 2 |
| 123 | `noble_gate_metal_bottom` | noble_gate | 2 |
| 124 | `noble_gate_metal_side` | noble_gate | 2 |
| 125 | `noble_jail_bars_top` | noble_bars | 2 |
| 126 | `noble_jail_bars_bottom` | noble_bars | 2 |
| 127 | `noble_jail_bars_side` | noble_bars | 2 |
| 128 | `noble_jail_floor_top` | noble_stone | 2 |
| 129 | `noble_jail_floor_bottom` | noble_stone | 2 |
| 130 | `noble_jail_floor_side` | noble_stone | 2 |
| 131 | `noble_jail_wall_top` | noble_stone | 2 |
| 132 | `noble_jail_wall_bottom` | noble_stone | 2 |
| 133 | `noble_jail_wall_side` | noble_stone | 2 |
| 134 | `festival_banner_cloth_top` | noble_cloth | 2 |
| 135 | `festival_banner_cloth_bottom` | noble_cloth | 2 |
| 136 | `festival_banner_cloth_side` | noble_cloth | 2 |
| 137 | `festival_stall_wood_top` | noble_wood | 2 |
| 138 | `festival_stall_wood_bottom` | noble_wood | 2 |
| 139 | `festival_stall_wood_side` | noble_wood | 2 |
| 140 | `festival_stall_roof_top` | noble_cloth | 2 |
| 141 | `festival_stall_roof_bottom` | noble_cloth | 2 |
| 142 | `festival_stall_roof_side` | noble_cloth | 2 |
| 143 | `festival_post_top` | noble_wood | 2 |
| 144 | `festival_post_bottom` | noble_wood | 2 |
| 145 | `festival_post_side` | noble_wood | 2 |
| 146 | `festival_bunting_top` | noble_cloth | 2 |
| 147 | `festival_bunting_bottom` | noble_cloth | 2 |
| 148 | `festival_bunting_side` | noble_cloth | 2 |
