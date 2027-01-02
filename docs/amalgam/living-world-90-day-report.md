# Living-world 90-day town simulation report

Test: `rtsim::life_sim::tests::ninety_day_town_simulation_conserves_coins_and_has_births_and_deaths`
Mode: headless, fixed seed `0x9e37_79b9_7f4a_7c15` mixed with the in-game day.

## Start of run

- 8 family households, 4 members each (2 spouses age 30, 1 child age 10, 1 elder age 68).
- Jobs: farmer, trader, miner, lumberjack, smith, guard, farmer, trader.
- Household coins: 200 + 10 per household index. Personal coins: 25 per adult.
- Kingdom purse: 2000.

## Result after 90 in-game days

| Measure | Value |
| --- | ---: |
| Start population | 32 |
| End population | 41 |
| Households at end | 5 |
| Coins before | 4680 |
| Coins after | 4680 |
| Wages paid | 1753 |
| Wages unpaid (purse empty) | 57 |
| Goods produced | 10650 |
| Goods moved by shop restock | 81 |
| Food purchases between households | 1802 |
| Realm caravans delivered | 2 |
| Marriages | 3 |
| Births | 19 |
| Deaths | 10 |
| Shop shortfall days | 0 |
| Mourning NPC-days | 65 |
| Living NPCs with a death memory | 11 |

## Assertions

- Every living villager belongs to an existing household.
- Coins are conserved: start total equals end total, including wages, food
  buying and caravan payments.
- No shop counter ever has negative stock; restock only moves goods from the
  household's own storehouse.
- Births > 0 and deaths > 0.
- Slow clock: first week has no marriage, birth or death roll (first checks at
  day 10 for death, day 12 for birth, day 20 for marriage).
- Caravan trade moves a tool from a smith household to a town without a smith.
- The run does not panic.

## Round 4 district numbers (90-day headless run)

Test: `kingdom::tests::ninety_day_district_run_keeps_numbers_and_save_reload`
Two kingdoms, each with a home district and one outer district (4 districts
in total), 20 home villagers each, 6 farms each, greedy + competent outer
lords at 15% tax.

| Measure | Value |
| --- | ---: |
| Districts | 4 |
| Total population | 100 |
| Total production | 408 |
| Total district tax income | 64 |
| Average happiness | 42 |
| Average loyalty | 50 |
| Total crime | 40 |
| Total treasury coins | 8730 |
| Noble rent coins | 2070 |
| Total kingdom coins (treasury + nobles) | 10800 |

Checks: district rents only move coins from treasury to the noble; district
defection moves the noble and their coins to the new kingdom; save reload
keeps district numbers, noble owners and noble coins.

## Round 5 90-day headless numbers

Test: `kingdom::tests::ninety_day_district_run_keeps_numbers_and_save_reload`
Same two kingdoms, 4 districts, 90 days, now with Round 5 retinues.

| Measure | Value |
| --- | ---: |
| Districts | 4 |
| Total population | 100 |
| Total production | 373 |
| Total district tax income | 52 |
| Average happiness | 41 |
| Average loyalty | 43 |
| Total crime | 68 |
| Total treasury coins | 9090 |
| Noble coins | 1350 |
| Coins paid to retinues | 360 |
| Total kingdom coins (treasury + nobles + retinue pay) | 10800 |

Coins stay conserved: 9090 + 1350 + 360 = 10800. Test numbers vary
run-to-run because homes get different noble traits.

## Round 5 living-world rules

- Nobles keep a retinue of 2 guards, 1 steward and 1 tax collector.
  Upkeep is 1 coin per day, paid from the noble's rent. If the noble cannot
  pay, unpaid days and resentment rise and district loyalty falls by 2.
- Each noble district has a castle or manor position in the map data.
- Each kingdom has 3 guilds (smiths, farmers, merchants), each with a guild
  master, 5% default dues and a price effect of -5% (95% of normal prices).
  Changing dues to 8% changes the price effect to -8% (92%).
- Trade pacts carry a 5 coin toll paid by the arriving caravan to the source
  kingdom. Breaking a pact stops its caravan route and pending spawn.
- Noble-paid festival costs 30 noble coins, adds decorations, 25% market
  bonus and makes villagers gather at the town center instead of working.
- Crime events raise district crime, a guard responds, and the jail term is
  2 days for theft and 4 days for assault. Court fine pays 15 or 30 coins;
  court release frees the offender with no fine.

## Round 6 binding, structures and live behaviour

Chat commands in `/kingdom` now bind to real kingdom data: `pay`, `guild`,
`pact sign|break`, `festival`, `retinue`, `jail list|fine|release`, and
`crime steal|assault|corrupt`. The command list stays sorted (test passes).
The Kingdom panel shows district owners, retinue size, guild masters, festival
state and prisoners from `KingdomView`, with a responsive layout for 1280x720
and 720x1600 and wrapped game-font text.

Each district now queues a real hollow voxel castle (stone walls, doorway,
corner towers, battlements) plus a reachable jail cell with an open doorway
next to it. Noble festivals queue real town-square banner, stall and post
blocks and leave the center open so villagers walk to the square. These
blocks go through `BlockChange` and are committed to `TerrainPersistence`,
so they load again from the terrain journal after a reload.

Live guard orders walk a real guard NPC from the castle area to the offender,
jail him, and walk to the jail cell. Overworld NPCs accept player theft,
assault and corruption: assault on a tracked villager, or `/kingdom crime`
near any live villager, raises district crime at once and queues a jail term.
A corrupt noble raises crime immediately and lowers next-day district
production and tax output.

Headless run results:

- Structures: the first day queues more than 120 real block changes for the
  district castle and jail. The south castle doorway and interior stay open,
  the jail doorway stays open, and the jail shell is a real block ring.
- Festival: a noble-paid festival queues town-square decoration blocks and
  leaves the square center open for villagers.
- Live guard (villagers test): the guard starts 10 blocks from the offender,
  walks to him, jails him at the jail cell, and stops within 1.5 blocks of
  the cell. The jail build has more than 20 blocks.
- Corrupt noble: with the same town, production fell from 68 to 55, crime
  rose from 0 to 24, tax stayed at 6, and retinue size was 4. The test
  requires lower production, no higher tax, and higher crime.
- 90-day run: districts=4 pop=100 production=345 tax_income=48
  avg_happiness=45 avg_loyalty=45 crime=61 treasury=9270 noble_coins=1170
  retinue_paid=360 total_coins=10800. Save and reload match.
- Tests: nobility 5 passed, common kingdom old-save 1 passed, command list
  sorted 1 passed, server kingdom 53 passed, villagers 14 passed, terrain
  reload 1 passed, voxygen Kingdom panel layout 1 passed.

## Save compatibility

- Rtsim save version stays at 13 with additive defaulted fields: old version
  11 and 12 saves load and migrate to 13.
- Version 12 saves load and migrate to 13: missing `life_day` becomes 0,
  missing `kingdom_purse` becomes default 1000, legacy living fields are
  kept, and household owners are filled in.
- Server `villagers.json` writes the shared family household shape
  (numeric household ids, shared `Household<String>` with `storehouse`,
  `shop_stock`, `shop_target`, mood and memories for talk answers, and
  in-flight caravans). Legacy round-one save JSON with houses keyed by
  villager id is parsed and migrated on load.
- Kingdom `state.ron` keeps schema version 1. New fields `districts`,
  `nobles` and `nobles_initialized` use serde defaults, so old saves load,
  then get a default home district and noble. District numbers (population,
  production, happiness, loyalty, crime, tax income, tax rate, work priority,
  buildings) all save.
- Round 6 fields use serde defaults: district `castle_built`, jail term
  offender position, jail cell position and offender UUID, kingdom
  `festival_built_day` and `KingdomView.jails`. Old saves load and get
  defaults.
- Round 5 fields use serde defaults: noble retinue, district castle position,
  hunger and unpaid wages, kingdom guilds, festivals, jails, festival market
  bonus, and trade pact toll. A pre-Round-5 save loads, then `ensure_districts`
  creates the default retinue, guilds and castle position. Old villager saves
  also get default noble, guard and guild master talk roles on load.

## Round 7 art, models, festival life, crime depth and district feuds

### Block and model art

- Overworld block atlas: 16 columns x 19 rows (304 slots), 298 layer
  entries (149 face layers x 2 variants) and 89 block types (75 base + 14
  new). The 14 new types are castle stone, dressed stone, tower stone,
  battlement, arrow slit, gate metal, jail bars, jail floor, jail wall,
  banner cloth, stall wood, stall roof, post and bunting.
- Each new block owns 3 unique face layers (top, bottom, side), 42 new
  layers and 84 unique albedo files (plus matching normal and roughness).
  No two block types point at the same layer. The headless test
  `noble_and_festival_blocks_have_unique_face_textures` fails if two block
  types share a layer, if any face is missing, or if two albedo files are
  byte-identical. Exact `(0x10, r, g, b)` block-colour matches in
  `overworld_materials.rs` map each placed block to its own type.
- Three NPC models with their own ids, VOX models, 512x512 textures and
  animation sets (idle, walk, jail_escort_walk):
  `noble_lord` (38x50x22, 4214 voxels), `guard_spearman` (36x50x22,
  2235 voxels) and `prisoner_convict` (30x38x20, 1176 voxels). The test
  `three_npc_model_ids_each_have_own_model_texture_and_animation` checks
  the three ids, model files, textures and clips. Guard NPCs spawned for
  villages use the `guard_spearman` art id.

### Festival life

- Festival trade bonus numbers: market +25% and festival stalls +10%, so
  the shop sales multiplier is 135% on a festival day against 100% on a
  normal day. The test asserts 100 + 25 + 10 = 135.
- `FestivalView` carries `stall_bonus_percent` (10) and `music_pos` (the
  district center square). Banners, stalls, posts and bunting have real
  art blocks; `queue_festival_blocks` places them on the festival day and
  sets every festival block back to air after the festival, so banners
  come and go with the festival state.
- Villagers gather at the festival square from 10:00 and leave at 18:00
  (headless test checks 9:00, 10:00, 17:30 and 18:00).
- The town crier sends a chat line when a festival starts.

### Crime depth

- Guard response steps: walk into range, Warn at 14 blocks, Chase until
  within 3 blocks, then Jail and walk to the real jail cell. The headless
  guard test asserts the order warn, chase, jail.
- A corrupt noble shows a `CORRUPT` sign on the Kingdom page line
  (`DistrictMapView.noble_corrupt`) and recovers after 7 calm days with
  no reported crime (`Noble::advance_corruption_day`). A new crime resets
  the calm counter.
- Town crier chat lines are queued when an offender is jailed, when a
  noble is jailed (`/kingdom jail noble <district_id> [days]`), when a
  feud starts or ends, and when peace is paid.

### District feuds

- `/kingdom feud declare <district_a> <district_b>` starts a feud;
  `/kingdom feud peace <feud_id>` pays 40 coins from the treasury for
  peace. The 40 coins go to the two district nobles, so total coins are
  conserved.
- Both feuding districts produce at 80% (test asserts baseline * 80 / 100
  on both sides). Caravans between the two districts do not leave, and a
  running caravan between them is cancelled; guards in a feuding district
  stop trading (`guard_trade_allowed` is false).
- A feud ends by paid peace, by a festival in either district, or after
  14 days. Feuds are saved and reloaded (`state.ron`), and the reload test
  checks the feud is still active on the same day.

### Headless checks and window-only items

- Headless: common `nobility_art` 2 tests; server kingdom Round 7 tests
  (festival bonus numbers and banner placement/removal, feud production
  drop/peace/festival/14-day expiry/reload, crime crier, corrupt sign and
  7-day recovery, jailed noble crier); villagers tests (guard warn/chase/
  jail steps, festival gather/leave hours, feud caravan block and resume).
- Still needs a window run: how the new block textures look in the
  world, the noble/guard/prisoner models and their animations in game,
  the actual festival music playback (the music source position is sent
  in `FestivalView.music_pos`), and the Kingdom page corrupt/feud labels
  on screen.

## Round 8: seasons, waystones, sailing ships, companions and player homes

### Seasons (world clock)

- `common/src/seasons.rs` loads `assets/common/living_world/seasons.ron`.
  Four seasons turn on the world clock: Spring, Summer, Autumn and
  Winter, ten days each in a forty day year (`DAYS_PER_YEAR = 40`,
  `DAYS_PER_SEASON = 10`).
- Each season has its own ground and leaf look: `ground_tint`,
  `grass_tint`, `leaf_tint`, `ground_texture` and `leaf_texture`. The
  textures are generated PNG files in `assets/common/living_world/art/`
  by `scripts/generate_living_world_round8_art.py`, listed in
  `round8_art.ron`.
- Each season has two own crops (eight season crops: Spring Barley, Spring
  Pea, Summer Oats, Summer Berry, Autumn Beet, Autumn Cabbage, Winter
  Kale, Winter Turnip), each with its own art, growth days and yield item.
  `SeasonTable::advance_crop` adds growth only in the crop's own season;
  out of season the growth value does not move. So a season changes what
  grows, not only the colour.
- Each season has its own festival on its own day inside the season:
  Seedtide Planting Fair (Spring day 4), Suntide Sun Fair (Summer day 5),
  Harvesttide Feast (Autumn day 6), Frosttide Lantern Night (Winter day 7).
- Day length follows the season: winter days are 0.75x, summer days are
  1.25x, spring and autumn are 1.0x (`SeasonTable::day_minutes`).

### Waystones

- `common/src/waystones.rs` loads `waystones.ron`. Town waystones stand
  in towns from the start (`WaystoneKind::Town`). A player can craft one
  base waystone from 6 stone and 2 iron ingots; one base waystone per
  player (`craft_at_base`).
- The travel page (`WaystoneRegistry::travel_page`, title `Waystone
  Travel`) lists only waystones that player has found (`discover`). Each
  entry shows cost and cooldown left.
- Travel costs 15 coins and starts a 30 second cooldown. A second travel
  during the cooldown returns `OnCooldown(seconds_left)`. Travel to an
  unfound waystone is refused. Portals are not changed.

### Sailing ships

- `common/src/sailing.rs`: a boat is built from 20 wood and 4 iron ingots
  (`craft_boat`), has a deck stand spot (`stand_position`), two crew
  places (`board`, `leave`), a sail trim (0..1) and 400 cargo units
  (`load_cargo`).
- Wind comes from the world clock (`wind_at(tick_secs, day)`), so it is
  repeatable. `sail_thrust` answers the wind: a tailwind gives full push,
  a headwind gives much less, a furled sail gives zero.
- `sail_step` moves the boat only when the next hull cell is deep water
  (depth >= 2). On land or shallow water it returns `BlockedByLand` and
  the boat stays where it is.
- Docking: `dock` ties up at the nearest dock in reach (8 blocks), a
  tied boat stays tied up, `unload_cargo` works only while docked, and
  `undock` casts off.
- Server tests cover boarding, sailing on deep water, headwind versus
  tailwind, cargo, docking and refusing to sail onto land or shallow
  water.

### Companions

- `common/src/companions.rs` loads `companions.ron`. A player can have
  at most three companions. The data has three companions: Mira the Scout
  (level 2), Borin the Porter (level 1) and Sable the Ranger (level 3).
  Each has its own look art, look tint, voice line, health, damage and
  carry capacity.
- They follow (`follow_step`), fight (`choose_target`, `attack`) and
  carry (`carry`), limited by carry capacity. Every 100 XP gives a level,
  which raises health, damage and carry capacity.
- Companions never push the player: `companion_pushes_player` is false and
  `follow_step` stops at 1.4 blocks from the player. They never block
  doors: `companion_can_block_door` is false and `follow_step` refuses to
  step into a door cell.

### Player home

- `common/src/homestead.rs`: one claim per player (`place_claim_block`),
  started by a claim block that costs 8 stone and 4 wood. The claim is a
  33 x 33 x 33 block box around the claim block. A second claim for the
  same player returns `AlreadyOwnsHome`.
- Build and break rights: `can_build_or_break` is true only inside the
  claim for the owner and friends, and false outside the claim and for
  strangers inside it.
- A chest placed in the claim opens only for the owner and friends
  (`chest`, `store_in_chest`); strangers get `NotAllowed`. The owner sets
  the name sign (`set_sign`); others cannot change it. Breaking the claim
  block (`break_claim_block`, owner only) frees the claim slot.

### Headless checks and window-only items

- Round 8 art: 24 generated PNG files and `round8_art.ron` from
  `scripts/generate_living_world_round8_art.py`.
- Server `living_world_r8` tests (5): seasons turn on the world clock and
  change growth, look, festival and day length; waystone craft, travel
  page, cost and cooldown; ship build, board, sail deep water, refuse land,
  wind, cargo and dock; companions max three, own look/voice/level, follow,
  fight, carry, level up, no push and no door block; player home one
  claim, build/break rights, chest access and name sign.
- Still needs a window run: how the season ground and leaf textures look
  on the terrain, the season crop and companion art in game, the sailing
  boat on water with real wind, the waystone travel page on screen, and
  the home claim bounds and name sign in the world.
