# Changelog

## [Living world Round 8: seasons, waystones, sailing ships, companions and player homes] - 2027-01-02

- Seasons: four seasons turn on the world clock (Spring, Summer, Autumn, Winter; 10 days each in a 40 day year). Each season has its own ground tint, grass tint and leaf tint, its own ground and leaf art (`assets/common/living_world/art/`), two own crops (8 crops total), its own festival on its own day, and its own day length: winter days are 0.75x, summer days 1.25x and spring/autumn 1.0x. Crops grow only in their own season (`advance_crop`), so a season changes what grows, not only the colour.
- Waystones: town waystones exist in the world; a player can craft one base waystone from stone and iron (one per player). Found waystones appear on the `Waystone Travel` page (`WaystoneRegistry::travel_page`); travel costs 15 coins and has a 30 second cooldown. Portals are not changed.
- Sailing ships: craft a boat from wood and iron, board it (2 crew, deck stand spot), set the sail and sail on deep water only. The sail answers the wind: tailwind gives full push, headwind gives much less. Cargo holds 400 units and unloads only while tied up at a dock in reach; a docked boat stays tied up. Tests cover boarding, sailing on deep water and not sailing onto land or shallow water.
- Companions: up to three companions (Mira the Scout, Borin the Porter, Sable the Ranger), each with its own look, tint, voice line, starting level, health, damage and carry capacity. They follow, fight and carry, level up at 100 XP, stop at 1.4 blocks from the player so they never push, and never step into a door cell so they never block doors.
- Player home: one claim per player from a claim block (stone and wood cost). Build and break rights apply inside the claim only (owner and friends); a chest inside opens only for the owner and friends; the owner sets the name sign; breaking the claim block frees the slot.
- Data: `assets/common/living_world/seasons.ron`, `waystones.ron`, `companions.ron`, and 24 generated art files with `round8_art.ron` from `scripts/generate_living_world_round8_art.py`. Not viewed in a game window.

## [Living world Round 7: castle art, NPC models, festival life, crime depth and district feuds] - 2027-01-02

- Block art: 14 unique AA+ block textures for the overworld atlas (castle stone, dressed stone, tower stone, battlement, arrow slit, gate metal, jail bars, jail floor, jail wall, banner cloth, stall wood, stall roof, post, bunting). Atlas is 16 x 19 with 298 layers and 89 block types. Each block owns top, bottom and side layers; a headless test fails if two block types share a texture layer or an albedo file.
- Models: `noble_lord`, `guard_spearman` and `prisoner_convict` each have their own VOX model, 512x512 texture and animation set (idle, walk, jail_escort_walk). A headless test checks the three model ids.
- Festival life: stalls give +10% trade on top of the +25% market bonus (135% total on a festival day), banners and stalls are placed on the day and removed after, the music source is at the square, and villagers gather 10:00-18:00.
- Crime depth: guards warn at 14 blocks, chase, then jail; corrupt nobles show a sign on the Kingdom page and recover after 7 calm days; town crier chat lines announce festivals, jailed offenders, jailed nobles and feuds.
- District feuds: `/kingdom feud declare <a> <b>` drops both districts to 80% production and stops caravans between them; peace costs 40 coins, a festival or 14 days ends it. Feuds save and reload.
- Not viewed in a game window.

## [Kingdoms part 8: item enchantments, school roles, world scaffolds, needs, ledger, offices, and diplomacy] - 2026-12-31

- Enchanter: the rolled ability (Fire Ward, Swift Step, Mana Surge) is stored on the real Rare+ gear item as `kingdom_enchantment`, persisted with the item, shown in the item tooltip, and applied in combat each server tick (Fire Ward restores health, Swift Step and Mana Surge restore energy).
- School roles: villagers take scholar, healer, mage, and officer jobs at school level 2-3. They walk to their workplace (school/library, healer's clinic, barracks) and spawn with role looks (merchant, herbalist, alchemist, captain configs). Scholars earn daily coins; healers heal; mages cast the learned spell at raids; officers raise the town guard. Raid reports are stored per kingdom.
- World scaffolds: placing a town building plan puts a real scaffold block on the spot while the job runs. On completion the server changes the terrain block to the finished building, with distinct block colors for levels 1 to 3; upgrades change the block again when complete.
- Town needs: `town_need_targets` computes a free exact build spot inside the claim for each need. The panel shows the need, building name, and coordinates; clicking the need line selects it, shows the selected spot, and sends `FocusNeed` to the server.
- Ledger, offices, diplomacy: `Kingdom.ledger` records daily coins in and out plus enchanter spending. Appoint a steward (+10% tax income), captain (+1 unit cap, +2 guard), or scholar (+5% build speed) from the panel role buttons. `KingdomView.diplomacy` shows each other kingdom as peace, trade, or war as pacts and wars change. Not viewed in a game window.

## [Kingdoms part 7: real town building, shops, schools, drama, and festivals] - 2026-12-31

- Build jobs: place a plan inside the home claim with treasury coins and stored goods. Villagers walk to the plan and add work each game day; the panel shows builders, build speed, work progress, and a scaffold tag. More free villagers and higher happiness (plus school levels) raise build speed. Cancel refunds `cancel_refund_percent` (50%) of the coins and goods.
- Claim expansion: the panel starts an expansion job; villagers clear the land and the claim half-extent moves out by `expansion_size_step` (4) on completion. Coin, goods, and work costs rise with claim size. Only one expansion job runs at a time.
- Town building upgrades: completed town buildings take a second build job on the same spot, up to level 3, for coins and goods. Town buildings show level, price, stock, staff, and upgrade cost in the panel.
- 21 new placeable town buildings with block items, recipes, and English text: fishing dock, grain farm, orchard, windmill, well, smithy, bakery, tailor, alchemist, magic shop, enchanter, general store, market square, warehouse, inn, school, library, drama stage, festival grounds, healer's clinic, and bathhouse.
- Shops: bakery, tailor, alchemist, magic shop, general store, market square, and inn sell stock when staffed by a villager, pay `shop_tax_percent` (10%) tax to the treasury, restock daily, and sell extra to caravans when a trade pact is active. Magic shop stock rotates each week. The enchanter adds an ability to Rare or better gear for `enchant_cost_coins` (40) and a diamond.
- School: free to build and free to attend; levels 1 to 3 add students, then a library wing, then a magic class that teaches the player a spell. Smarter villagers build faster, sell better, and unlock student, scholar, healer, mage, and officer jobs.
- Drama stage and festival grounds: the drama stage puts on a short play about a real recent event (war victory, big harvest, or town life) for a happiness boost; festival grounds host a paid festival day for a bigger boost and a chance of new settlers.
- Town needs: the panel lists simple requests with a pointer to what to build when food is low, happiness is low, there is no defence, or crime is high.
- English stopgap text for all new lines is added to all 42 non-English locales. Server tests cover build cost and time, cancel refund, worker speed, expansion cost and border move, shop prices and tax, school happiness and job unlocks, and the drama/festival boost. Not viewed in a game window.

## [Kingdoms part 6: building levels, town growth, jobs, happiness, and founding] - 2026-12-31

- Building levels: the farm, mine, storehouse, barracks, and town hall now go from level 1 to `max_building_level` (default 3). Each upgrade costs coins (`upgrade_base_coins` 60 plus `upgrade_coin_step` 40 per level) and any stored goods (`upgrade_base_goods` 8 plus `upgrade_goods_step` 4). Gains: farm crop and coin yield scale with farm level; mine ore scales with mine level; storehouse capacity adds its bonus per level; barracks max units gain `barracks_unit_bonus_per_level` (default 2) per level; town hall cuts contract job time by `town_hall_job_time_percent_per_level` (default 30%, floor 40%) and scales contract work needed. The panel shows levels and upgrade buttons.
- New claim buildings: sawmill, quarry, tavern, mine, wall segment, and gate have block items, recipes, English text, and panel counts. Sawmill, quarry, tavern, and mine are single buildings per claim; walls cap at `max_walls_per_claim` (32) and gates at `max_gates_per_claim` (4). Walls and gates block movement (`blocks_movement_at`); breaking a claim block in a siege removes it.
- Villager jobs: each villager takes one job at a farm, mine, sawmill, quarry, tavern, well, or storehouse. Farmers grow crops and coins, miners dig ore, sawmill workers cut wood, and quarry workers cut stone; outputs clamp to free storehouse space. The panel shows worker counts per building.
- Happiness sources: `HappinessBreakdown` shows base, tax, tavern (+`tavern_happiness`, default 15), and full storehouse (-`full_storehouse_happiness_penalty`, default 10 when used space reaches capacity). The panel shows every source.
- Kingdom founding from the panel: a player with `founding_cost_coins` (100) coins and `founding_cost_goods` (5) of `founding_goods_item` (wood) enters a name and founds a kingdom. It gets one starter claim centered on the player, a level 1 town hall, a contract board, and room for up to `max_invited_members` (5) invited players; a sixth invite or accept fails with `KingdomFull`.
- British English stopgap text for every new HUD, command, error, and item line is appended to all 42 non-English locales. Server tests cover upgrade costs and gains, wall and gate blocking plus siege breaking, villager job output and per-building worker counts, happiness sources, and panel founding with the invite limit. Full verify results are in the round report; not viewed in a game window.

## [Kingdoms part 5: trade, caravans, dynasties, contracts, and tax] - 2026-12-31

- Trade pacts and caravans: the Kingdom panel lists other claims in trade range (`trade_range`, default 128 blocks) with a Trade button. An owner or officer offers a pact; the other kingdom accepts it from its panel (incoming offer buttons). A signed pact stores both sides in `state.ron` and schedules a real `common.entity.village.merchant` caravan NPC on a day timer (`caravan_interval_days`, default 2). The caravan walks from one capital to the other and on arrival adds `caravan_payout_coins` (default 30) to both treasuries and delivers the remaining `trade_goods_item` x `trade_goods_amount` (carrot x4) to the receiving storehouse, clamped to free space. Both sides get log lines and chat notices.
- Caravan raids: a player whose kingdom is at war with either caravan owner can hit the caravan. One raid takes `caravan_raid_percent` (default 50%) of its goods into the raider's storehouse, lowers the goods delivered on arrival, logs `CaravanRaided` in both owner kingdoms, and sends the owner a chat notice plus a loot notice to the raider. A caravan can be raided once.
- Dynasty succession: every kingdom has a dynasty name (`House <alias>` by default), a ruler line, and one heir chosen from its members with heir buttons in the panel (owner only). The owner can abdicate to hand the crown to the heir (old ruler becomes a member). If the ruler is not online for `heir_absent_days` (default 7 days), the daily tick promotes the heir and records a `Succession` log line and notice.
- Town-hall contract board: placing a Town Hall fills `contract_board_size` (default 3) jobs: deliver goods, kill a realm mob, and mine a node, each with `contract_reward_coins` (default 50). Completing one pays the treasury, logs `ContractCompleted`, and adds a new job of the same kind. Deliver jobs are turned in with stored goods from the panel button; mob kills and mined blocks progress jobs through server event hooks.
- Tax rate slider: owners and officers can drag a slider in the panel from 0 to `max_tax_rate` (default 50%). Higher tax adds a percentage coin bonus to farm yield, lowers happiness (`base_happiness` 100 minus `tax_happiness_penalty` 2 per percent), and villager growth stops below `growth_happiness_threshold` (default 40). The panel shows tax, happiness, and growth status.
- New English FTL keys for every trade, dynasty, contract, tax, log, notice, and error line live in `en/hud/misc.ftl` and `en/command.ftl`, with English stopgap text appended as a second block to all 42 other locales' `item/items/internal.ftl`. Server tests cover pact offer/accept, caravan spawn route and payout to both treasuries, war-only raid with owner notice and reduced delivery, set heir, abdicate, absent-ruler succession, contract completion and replacement, and the tax/happiness/growth rule. Not viewed in a game window.

## [Kingdoms part 4: kingdom wars] - 2026-12-31

- Declare war: the Kingdom panel now lists other claims in sight (within `war_declare_range`, default 128 blocks) with a Declare War button. Owner or officer pays `war_declare_cost` (default 50 coins) from the treasury; both kingdoms get a short chat message and a `WarDeclared` log line. Each kingdom can be in only one war at a time; peace can be made from the same panel on either side (`PeaceMade` log line and message). Wars persist in `state.ron` and end after `war_duration_days` (default 3) with the defender keeping the land (`WarEnded` log line and message).
- Armies march: a Rally Army panel button gathers up to `army_max_units` (default 8; squad cap raised to 8) tracked units at the kingdom town hall, then marches them as a group on foot to the enemy war claim. Units walk with `NpcActivity::Goto`; the panel shows the rally/march phase and destination. Peace, timeout, capture, and disband cancel the order.
- Siege and capture: members of the attacking kingdom can break blocks inside the defender's war claim. Siege mining needs `siege_mining_hit_penalty` (default 2) extra hits per block; each breakable block taken adds `siege_score_per_block` (default 1) to the war siege score and alerts the defending units to fight the attacker (claim attack log plus defense response). At `siege_capture_score` (default 10) the claim flips to the attacker with its Town Hall, barracks, storehouse upgrade, farms, and villagers; the old owner is told. If the lost claim was the capital, the next town with its Town Hall becomes the home town and capital (`CapitalMoved`), or the kingdom falls if no town remains. Blocks cannot be placed inside an enemy war claim.
- Panel rows show active war status (enemy, attacker/defender, siege score/capture score, deadline), army phase, and visible war targets; new FTL keys for every war line exist in English and as English stopgap text in all 42 other locales' `item/items/internal.ftl`. Config fields and defaults are in `assets/common/kingdom/config.ron`.
- Server tests cover declare and peace (cost, logs, messages, visibility, one-war limit, officer only), rally (up to 8, rally-to-march on foot order state, cancel on peace), siege score and slower mining with defender response, capture (claim flips, buildings stay, old owner told, capital move, last-claim removal), and the war time limit ending with the defender keeping the land. Checks: see the round report; not viewed in a game window.

## [Kingdoms part 3: live villagers, armies, storage, and status] - 2026-12-31

- Villagers are real NPCs: recruiting a villager, daily growth, and persisted villager counts after a restart spawn `common.entity.village.farmer` NPCs inside the claim and track their entity Uids. Each villager walks to its job: farm plot, the claim well (Town Hall or claim center), or the storehouse (Storehouse Upgrade, Town Hall, or claim center). When a tracked villager dies, the villager count drops and every online player's kingdom panel refreshes. Villagers removed only because their chunk unloaded keep their count and respawn when a player comes back.
- Units fight with their panel stats: recruited Militia, Archer, and Knight NPCs now receive exact configured health, armor reduction from defense (`def / (60 + def)`), and attack damage normalized against the base hit damage of the weapon they actually spawned with, so one primary hit equals their `attack` stat; equipment armor and random skill ranks are cleared so live values match the panel. Persisted units respawn after a restart and unloaded units respawn without leaving the roster. A tracked unit that dies is removed from the roster and kingdom view, and the panel updates.
- Real claim defense: unauthorized claim-block edits by outsiders and outside-player damage to a villager (including a lethal hit) record the `ClaimAttacked` log line and queue a response at the attack position. The nearest tracked units within `claim_defense_radius` (default 64 blocks), up to `max_defenders_per_attack` (default 3), target the attacker with hostile awareness. Kingdom members do not call the units on their own claim. Repeated hits on a villager from one damage instance do not spam alerts or defenses.
- Storehouse capacity: `base_store_capacity` (100) plus `storehouse_upgrade_capacity` (100) when the Storehouse Upgrade exists. Daily storehouse yield is clamped to free space, and the kingdom panel shows storage used/total plus the upgrade bonus.
- Kingdom status row: the panel lists what is short (villagers, treasury, upkeep) or says all supplied; hovering the row shows the reason with current numbers (villagers/capacity/town need, treasury vs cheapest unit cost, upkeep vs treasury).
- New English FTL keys for the status row, shortage labels/reasons, and storage line, with the same English stopgap block in all 42 other locales' `item/items/internal.ftl`. Unit tests cover spawn and death reconcile (villagers and unit roster), unloaded-NPC respawn without counter loss, live unit stats (health, attack, armor), store capacity and yield clamping, shortage status, and villager/claim attack defense queueing (including member exclusion and villager position).
- Checks: see the round report. Not run or tested in a game window.

## [Kingdoms part 2: towns, growth, and armies] - 2026-12-31

- Town Hall (`common.items.blocks.town_hall`): placed inside a claim by the kingdom owner only, sets the kingdom capital and writes a `CapitalSet` log line. Breaking it clears the capital and recomputes the level. A claim can have one Town Hall.
- Villager growth: each Farm Plot adds one villager slot and a Town Hall adds two more up to the claim cap (`max_villagers`, default 8). At each day boundary the claim grows up to `villager_growth_per_day` villagers until capacity. Every villager is assigned a job: farm worker (first, one per farm), water carrier (up to `max_water_carriers`), then storehouse hauler. Farm workers pay the configured coins and storehouse item; water carriers and haulers add a configured storehouse bonus each.
- Hamlet to town: with a Town Hall and at least `town_villagers` (default 4) villagers, the kingdom reaches level 2 and writes a `LevelUp` log line. Town level unlocks one Barracks (`common.items.blocks.barracks`) and one Storehouse Upgrade (`common.items.blocks.storehouse_upgrade`), both owner/officer buildings placed inside the claim.
- Army units: at a Barracks, owners and officers recruit three unit types from the treasury: Militia (20 coins, upkeep 2, ATK 4 / DEF 5 / HP 60), Archer (30 coins, upkeep 2, ATK 6 / DEF 2 / HP 45), and Knight (50 coins, upkeep 4, ATK 9 / DEF 8 / HP 100). Squads are capped at 3. Recruited units spawn as the owner's tamed pet NPCs so they follow the owner. Daily upkeep is paid after farm yield; units that cannot be paid desert. An unauthorized edit/attack inside a claim writes a `ClaimAttacked` log line (one per attacker per day) and reports the defending squad size and summed defense power to the attacker.
- Kingdom log: records Founded, CapitalSet, LevelUp, UnitRecruited, and ClaimAttacked lines (64 kept). The Kingdom panel (`]`) now shows capital, buildings, jobs, unit stats, upkeep, squad count, and the last four log lines, with Militia/Archer/Knight recruit buttons when a Barracks exists. New command `/kingdom unit <militia|archer|knight>`; `/kingdom info` shows buildings and units. New crafting bench recipes and voxel icons for the three buildings, and building plus unit names added to all 43 locales' `item/items/internal.ftl` with English stopgap text.
- Checks: see the round report; unit tests cover villager growth caps, job assignment, town hall owner-only placement, level up, town building unlocks, unit cost, upkeep, desertion, squad cap, claim attack log and defense, and restart persistence of the new fields. Not run or tested in a game window.

## [Kingdoms part 1: founding, claims, permissions, and farms; snow and ice item images] - 2026-12-31

- Snow and Ice blocks now have item images: new `snow.vox` and `ice.vox` models under `assets/voxygen/voxel/item/blocks/`, mapped in `assets/voxygen/item_image_manifest.ron`.
- Kingdoms part 1 (founding and land claim): placing a Kingdom Banner founds a player kingdom and claims a square area around it. New shared rules and data-driven settings live in `common/src/kingdom.rs` and `assets/common/kingdom/config.ron` (claim half-extent default 24, limits 8-48, minimum gap 16 blocks between claims, one claim per player by default, farm and villager caps, daily yield per worked farm). Server state is saved atomically to `<data_dir>/kingdoms/state.ron` and reloads across restarts; corrupt files are kept aside.
- The Kingdom record holds name, owner, members with roles (owner, officer, member), treasury, level (from treasury and the configured step), storehouse, claim, farms, villagers, and the last yield day. Commands under `/kingdom`: info, invite, accept, decline, officer, demote, rename, resize, recruit, leave. A new Kingdom panel opens from the banner (interact key) or the `]` key and shows all fields plus a Recruit Villager button (shown to owners and officers).
- Permissions now run through the existing terrain edit policy (`server/src/terrain_editing.rs`): inside a claim, only the owner and officers can place or break blocks, including their own banner and farms. Other players get a clear localized refusal (`hud-edit-refused-claim_denied`). Admin build mode still bypasses claims. Outside claims the server edit policy still applies, except that placing a Kingdom Banner is allowed so a player can found a kingdom under the default `Disabled` policy.
- Farms: new Farm Plot block item (`common.items.blocks.farm_plot`) can be placed only inside the placer's own claim, up to the configured cap. Each day boundary, each farm worked by one villager pays the configured treasury coins and storehouse item amount once (no double yield on the same day or across restart); a system tick in `server/src/sys/kingdom.rs` runs the yield and broadcasts kingdom views. Both new blocks have crafting bench recipes in the default recipe group, item images, and item text.
- Checks: see the round report; unit tests cover claim size limits, distance checks, one claim per player, persistence across restart, owner/officer/member/stranger permissions, admin override, villagers and daily yield limits, and corrupt state recovery. Not run or tested in a game window. Open: in-game verification, native server UI translations, kingdom warfare/diplomacy, and deeper villager work behavior.

## [Sandbox block crafting, snow and ice drops, journal compaction, and offline rollback] - 2026-12-31

- Packed Earth, Turf Block, and Sand Block now have Crafting Bench recipes in the default recipe group (the group every new character receives): `block_earth` makes 4 Packed Earth from 4 stones and 2 twigs; `block_grass` makes 4 Turf Blocks from 4 Packed Earth and 2 twigs; `block_sand` makes 4 Sand Blocks from 1 Stone Block and a craftsman hammer (the hammer is required but not consumed). All three use items a player can gather or craft: stones and twigs from ground sprites, Stone Blocks from the existing `block_stone` recipe (stones and hammer), and the hammer from the existing `craftsman_hammer` recipe (wood and iron ingots). Block item definitions (`earth`, `grass`, `sand`, `stone`, `wood`) now use the tuple form of block color data (`data: (r, g, b)`) so they parse. English item names and descriptions exist for Packed Earth, Turf Block, Sand Block, Snow Block, and Ice Block.
- Snow and ArtSnow blocks now drop `common.items.blocks.snow`, and Ice blocks drop `common.items.blocks.ice` (`common/src/terrain/block.rs`). New placeable block items live in `assets/common/items/blocks/snow.ron` and `ice.ron`. These two items have no item image mapping, so the client shows the not-found icon and logs a warning.
- The terrain edit journal now compacts and prunes old records (`server/src/terrain_persistence.rs`). New settings in `gameplay.player_edit_limits`: `journal_retention_hours` (default 168, seven days) and `max_journal_bytes` (default 67,108,864 bytes, 64 MiB). Pruning runs at startup, after each commit, and from `maintain()` when the oldest record is older than the retention window or the journal is over the size cap. It keeps at most `max_stored_edits` records and always keeps the newest record. Before dropping records, it advances the snapshot of every chunk touched by the removed records to the latest sequence (replaying newer journal records into it), writes that snapshot atomically with backups, then rewrites the journal atomically. Journal reading now accepts a first record sequence greater than 1 after pruning. Chunk state loaded during commit also replays newer journal records, so an offline rollback into an unloaded chunk keeps earlier edits to that chunk. Pending inventory deltas in records older than the retention window are pruned with those records.
- Player edit records now use actor strings `player:<uuid>:<alias>`, and rollback actor matching accepts both `player:<uuid>` and `player:<uuid>:<alias>`. `/rollback_edits <player> <area> <minutes>` now works when the target player is offline: it resolves the target by alias or UUID from the stored journal, uses the journal's latest state for the per-cell after-state check, and commits the same audit record. Online targets keep the extra live-terrain check. Existing journal records with the old `player:<uuid>` actor still match online lookups and offline UUID lookups; offline lookup by alias needs a record written after this change that carries the alias. `/clear_persisted_terrain` now writes one journal marker for the cleared chunks, so offline rollback counts records from those cleared chunks as conflicts instead of restoring removed blocks.
- Checks: `cargo check --offline -p veloren-server-cli` passes. The combined `cargo check --offline -p veloren-server-cli -p veloren-voxygen` in the shared working tree fails with 6 errors in another chat's unstaged class/skill UI code (`voxygen/src/hud/diary.rs` and `voxygen/src/hud/mod.rs`), not in files from this round. The default-group recipe test crafts the block recipes at the Crafting Bench; the new terrain persistence tests (prune with snapshot advancement, reopen after prune, offline actor resolution, clear marker, unloaded-chunk replay) pass; the FTL syntax test passes (4 tests); brand 159/0 dev and 170/0 release, website 550/0, asset check OK, and commercial gate exit 0 pass. Not run or tested in a game. Still open: snow and ice item images, Task 8 roadmap alignment, in-game test, and release rebuild.

## [Player placement, natural mining, edit policy enforcement, and edit rollback] - 2026-12-31

- Player placement now uses a server-validated intent (`ClientGeneral::PlaceBlockFromInventory`). A normal player selects a block item in the hotbar and presses Secondary to place it. The server checks character control, alive state, edit policy, rate limit, duplicate request ID, target cell (replaceable, free of entities, in reach), and the inventory slot. It resolves the block from the server-side item, commits a journal record with the old and new block plus a one-item inventory delta, then sets the block, consumes one item, and sends `ServerGeneral::TerrainEditResult`. The raw `PlaceBlock` and `BreakBlock` messages stay for admin build mode. A refused edit sends a localized chat message; placed blocks reach other players through the usual terrain block broadcast.
- Natural terrain blocks now have mining rules (`Block::mining_rule`): earth, grass, and sand need a shovel (2 hits), snow needs a shovel (1 hit), wood needs an axe (4 hits), rock needs a pick (4 hits), weak rock and glowing weak rock need a pick (2 hits), and ice needs a pick (3 hits). Hits are counted per entity in a transient in-memory map (`PlayerEditGuard`) and are lost on restart. A broken block commits its journal record before the block change, outcome, or drop is broadcast. Drops: earth, grass, and sand give their block items; rock and weak rock give stones; wood gives wood logs; snow and ice are mineable with the right tool but drop no item yet (no suitable existing item exists, and the shared item manifests belong to the Seamcraft work). A drop goes into the inventory when a slot is free (with a collected event), otherwise it becomes a collectible item entity. Sprite mining (ores, gems, grave, mud) keeps its existing damage, drop, and skill rules and now also commits a journal record on the final break. The axe is accepted as a block-breaking tool on the client and in basic melee. Server-side checks validate the tool and eye-to-block reach (5.0) before each hit.
- `PlayerEditPolicy` is now enforced in both edit paths (`server/src/terrain_editing.rs`). Singleplayer stays `ServerWide`. Network servers default to `Disabled`. `BuildAreas` allows edits only inside the `CanBuild` areas granted with `/permit_build`. Admin build mode (`CanBuild.enabled`) still allows raw edits. Refused edits log player, position, and reason, and send a localized message; they make no terrain or inventory change. Limits: `gameplay.player_edit_limits.max_edits_per_second` (default 8) and `max_stored_edits` (default 100,000). Refusal keys are in `assets/voxygen/i18n/en/hud/misc.ftl`.
- Admin `/rollback_edits <player> <area> <minutes>` previews and applies an actor-aware rollback for one player's edits inside a build area since a time window. It checks each candidate cell against the journal and against live terrain, counts each matching cell once, prints matched cells, later-edit conflicts, and unavailable history (currently always 0), then reverts only cells whose current block still equals the recorded after-state. Conflicting cells are not overwritten. The rollback commits a new audit record with actor `admin:<uuid>` through the same journal. Admin block edits (`/make_block`, build-mode raw edits) now record `player:<uuid>` and the character ID. Command help and result messages are in `assets/voxygen/i18n/en/command.ftl`.
- Checks: `cargo check --offline -p veloren-server-cli -p veloren-voxygen` passes; the FTL syntax test passes (3 tests); brand check 159/0 (dev) and 170/0 (release), website check 550/0, asset check OK, commercial gate exit 0. Not run or tested in a game. Open: recipes for packed earth, turf, and sand blocks; snow and ice drops; journal compaction and pruning; `/rollback_edits` requires the target player to be online; Task 8 roadmap alignment; in-game test; release rebuild.

## [Sandbox editing foundation and player edit policy] - 2026-12-31

- Terrain persistence now starts from the standard server path (the experimental switch is gone) and stores edits in a world-scoped, versioned journal with length framing, CRC checks, sequence numbers, and a manifest (`world.ron` with a stable world UUID and schema version). Existing `chunk_<x>_<y>.dat` files are imported once under `VELOREN_TERRAIN` (or the data directory); the import is marked complete only after the imported chunks reopen. Chunk snapshots are atomic, keep three backups, rename corrupt files to `.corrupt`, and startup ignores and reports a truncated or damaged final journal record. Unreadable legacy chunk files are skipped during the import and kept in place; an invalid already-imported chunk is preserved and imported again. Storage failures block new edits until a later flush succeeds.
- New SQLite migration `V72__terrain_edit_cursor.sql` adds a per-character, per-world `terrain_edit_cursor` table. Character load applies pending durable inventory deltas after the saved cursor before the player gets control. Character save writes the inventory and cursor in one transaction, and character deletion removes the cursor rows.
- New placeable block items (`common.items.blocks.earth`, `grass`, `sand`, `stone`, `wood`) with `ItemKind::Block`, item images, and recipes for wood planks (from a log) and stone blocks (from stones). Packed earth, turf, and sand blocks have no source material yet. Admin block edits commit through the durable store, and an edit that cannot be persisted is skipped.
- New `PlayerEditPolicy` (`Disabled`, `ServerWide`, `BuildAreas`) and `PlayerEditLimits` fields in `GameplaySettings`. Singleplayer worlds select `ServerWide`; network servers keep the `Disabled` default. No edit handler enforces the policy yet.
- Player-facing Seamcraft text now goes through new FTL keys: trait names and summaries, tradeoff lines, temper labels, and fusion errors are read with `voxygen/src/ui/widgets/seam_text.rs` from `assets/voxygen/i18n/en/hud/crafting.ftl` (26 new keys, including the unseamed-item trait lines in tooltips) instead of fixed English strings in the tooltip and crafting tab. English stopgap text for all 44 Seamcraft keys (18 tab and panel strings plus the 26 new ones) was added to the 34 other locale `hud/crafting.ftl` files. The FTL syntax test now parses every locale file, checks that all 35 `hud/crafting.ftl` files define the 44 Seamcraft keys, and passes (3 tests). Native translations are still open.
- These changes pass `cargo check --offline -p veloren-server-cli -p veloren-voxygen`. They were not run or tested in a game. Still open: player placement intent with inventory costs, natural-block mining and drops, policy enforcement, rollback, and a release rebuild (the release binaries and zip were not rebuilt in this pass).

## [Seamcraft fusion tab in the crafting window] - 2026-12-30

- Added a Seamcraft tab to the in-game crafting window. The tab appears only when the player is at an Anvil. The player drags two unseamed, unsplit items with seam traits into the slots, picks one trait from each (auto-picked when the item has one trait), toggles Stable or Overcharge, sees the live result preview from `fuse_traits` (name, traits, tradeoffs, or the error reason), and presses Fuse. The request goes through a new HUD event to `Client::seam_fuse_items`; the server rechecks the Anvil and the rules in `CraftEvent::SeamFuse`. Only unseamed, unsplit items with seam traits that are in the inventory can enter the slots; the Fuse button is disabled when the preview is not valid. The craft slots clear after a request. Unseamed items with traits list their Seamcraft traits in item tooltips.
- Added English strings for the tab and panel in `assets/voxygen/i18n/en/hud/crafting.ftl`; the FTL syntax test passes.
- The tab passed `cargo check` for `veloren-voxygen`, but it was not opened or clicked in a running game, so its layout and flow are untested in play.
- Rebuilt the release client (`veloren-voxygen.exe` 77 MB; server and account binaries unchanged) and repacked the portable zip on 2026-12-30: 389.7 MB / 408,594,336 bytes, 10,645 files, SHA-256 `f7134fb27e707148379bc0df1a33f7dd5d67b4d9fcaf966c196773426af4186b`. The `--check` smoke test passed for all three programs.

## [Client window launch and Seamcraft data/server layer] - 2026-12-30

- Started the rebuilt Windows release client from the repository. It opened a 1920x1080 window titled `Amalgam: The Shattered Realms` with the crystal key art, Amalgam wordmark, `Pre-Alpha` label, the Amalgam account notice, and the Servers/Languages/Credits/Quit buttons. A pre-existing Windows firewall prompt for `veloren-server-cli` covered the centre of the screen. Login, join, menu QA at other sizes, and a clean-machine test were not run.
- Seamcraft data and server layer (v0): optional `seam_traits` on `ItemDef` with 7 starter weapons tagged across the six traits; `SeamState` stored on fused `Item` instances; `SeamState` and `fuse_traits` rules in `common/src/seamcraft.rs`; inventory fusion in `common/src/comp/inventory/seam.rs`; `CraftEvent::SeamFuse` with a client `seam_fuse_items` request; a server check that the player is near an Anvil; item tooltip lines for the seam name, trait summaries, and tradeoffs; and persistence of the seam through the item-properties JSON. 16 seam tests pass, including checks that the cached item hash is refreshed when a seam is set or duplicated. The server persistence test loads a real fused item through the item-properties helpers.
- Not built yet: Seamforge station, choose-trait preview/confirm UI, combat stat effects for traits and tradeoffs, translated seam tooltip text, and a quest or vendor introduction.
- Rebuilt the release binaries (`veloren-voxygen.exe` 77 MB, `veloren-server-cli.exe` 47 MB with the `plugins` feature, `amalgam-auth.exe` 2.4 MB) and repacked `dist/Amalgam-The-Shattered-Realms-0.18.0-windows-x64-portable.zip` on 2026-12-30: 389.7 MB / 408,597,930 bytes, 10,645 files, SHA-256 `d52ee110bf37edadbb1108e298b5b81517eba83a71b4b27704d0cbf32078d5e9`. The `--check` smoke test passed for all three programs; the rebuilt client was started again and showed the same 1920x1080 title window.

## [Soundtrack credits, Discord Rich Presence off, automated gates green] - 2026-12-30

- Recorded credits for the 72 active soundtrack files that had no entry in `assets/credits.ron`: title, artist, and artist link come from `assets/voxygen/audio/soundtrack.ron`, and the license is GPL-3.0-or-later, the repository default for files with no separate license. Regenerated `docs/amalgam/ASSET_AUDIT.csv` (668 rows, all 668 documented) and `website/credits.html`.
- Replaced the uncredited `Veloren Title Tune` (used as title music in `voxygen/src/audio/mod.rs`) with a new original 43-second CC0 placeholder generated by `scripts/generate_placeholder_music.py`, and credited it in `assets/credits.ron`.
- Removed the upstream Veloren Discord application ID from `voxygen/src/discord.rs`. Rich Presence now stays off until an Amalgam Discord app exists; set `AMALGAM_DISCORD_APP_ID` (or the constant) to enable it. `python scripts/check-amalgam-brand.py --release` now passes (170 passed, 0 failed).
- `python scripts/check_commercial_gate.py` now exits 0: all measured commercial checks pass (0 noncommercial, 0 uncredited, all audit paths exist, replacement models credited, release brand gate green). Owner steps (price, title, seller account, signing, hosted services, window test) remain open.
- Updated the monetization plan, roadmap, audit, provenance, operations, improvements, platform plan, blueprint, fact sheet, and website text to match. Repacked the local portable zip.

## [Monetization plan and commercial-safe assets] - 2026-12-30

### Money plan

- Added `docs/amalgam/MONETIZATION_PLAN.md`: recommended model (itch.io Supporter Edition now, paid 1.0 later with a free demo, cosmetic-only packs, optional hosted servers), measured blockers, channel comparison, price ladder, cost and revenue estimates, first-90-day phases, owner decisions, risks, and what this pass started.
- Added draft `docs/amalgam/press/STORE_COPY.md` and `docs/amalgam/press/FACT_SHEET.md` for itch.io and Steam listings. Neither is published.
- Linked the plan from the README, `ROADMAP.md`, `OPERATIONS.md`, `GAME_AUDIT_AND_PLAN.md`, `IMPROVEMENTS.md`, `PLATFORM_PORT_PLAN.md`, `RPG_REMAKE_BLUEPRINT.md`, and `GAME_VISION.md`.

### Commercial-safe asset replacements

- Removed the 3 noncommercial-only models: the 10 ingot models are new original 7x4x2 voxel bars (CC0-1.0, generated by `scripts/generate_commercial_safe_assets.py`), the wood log is an oak-brown recolour of the documented hardwood log (GPL-3.0-or-later), and the debug glider now uses the Sunset glider model (`vroom.vox` deleted). Updated `assets/credits.ron` and the glider and item manifests; the debug item keeps its legacy name and translation key.
- Fixed two wrong paths in `assets/credits.ron` and regenerated `docs/amalgam/ASSET_AUDIT.csv`: 668 rows, 0 noncommercial models, 0 missing paths. The 73 uncredited soundtrack files left at that point were credited the same day; the final audit has 668 of 668 rows documented. Regenerated `website/credits.html`.
- Added `scripts/check_commercial_gate.py` and a non-blocking "Commercial gate report" job in the GitHub Actions workflow. Added `scripts/check_asset_files.py` (VOX structure and glider reference checks) to the blocking static-checks job.
- Not done at that point: no store page, seller account, price, title decision, signing certificate, hosted server, or payments; the game window is still untested. (The soundtrack credits and Discord gate were closed the same day; see the top section.)

## [Platform port plan and Windows portable release] - 2026-12-30

### Platform plan

- Added `docs/amalgam/PLATFORM_PORT_PLAN.md`: a measured platform audit (window loop, renderer, runtime shaderc, touch input, feature flags, singleplayer, save paths, 427 MB assets, CI), a 13-item blocker register, what each platform needs, a five-phase order with gates and size ranges, 15 first actions, and owner decisions. Linked it from the README, `RPG_REMAKE_BLUEPRINT.md`, and `GAME_AUDIT_AND_PLAN.md`. The mobile blockers include cleartext HTTP rules, NDK r28+ for 16 KB pages, the Google Play 200 MB base size limit, winit's Android activity feature, in-app account deletion, and the GPL-3.0 / Apple App Store conflict.
- Short finding: PC is near ready. Android (30-60 pd), iOS (15-30 pd after shared mobile work, needs a Mac), web (40-80 pd), and consoles (after 1.0) need real port work. No APK or iOS build exists; this machine has no NDK, Xcode, or test phones.

### Windows release build and portable package

- Built the Windows release binaries with the pinned nightly and native shaderc: `veloren-voxygen.exe` (77 MB), `veloren-server-cli.exe` (47 MB), and `amalgam-auth.exe` (2.4 MB). The client and server link took 55m 39s (fat LTO).
- Added `scripts/package_windows_portable.py` and `packaging/launchers/amalgam-auth.cmd`. The script writes `dist/Amalgam-The-Shattered-Realms-0.18.0-windows-x64-portable.zip` (repacked on 2026-12-30 with the commercial-safe assets, soundtrack credits, and Discord change: 389.7 MB / 408,665,217 bytes, 10,645 files, SHA-256 `b78e12fd3037b0de58f76ee33f106bf39df52190081256884d85ebb26a0a0e33`) with the three programs, launchers, assets (without `assets/test`), LICENSE, and PLAY.txt, plus a `.sha256` file. It uses fixed zip timestamps, streams each file, and its `--check` flag reruns the extracted `--help` checks. `dist/` is git-ignored.
- Smoke-tested the extracted zip in a temp folder: all three programs print help; the client lists OpenGL, DX12, and Vulkan backends and finds the GPU; the packaged server starts, writes `userdata/` beside the executables, and listens on port 14004. The GUI window was not opened; the computer tool failed to start, so no window test was possible.
- Updated the release-build status in `GAME_AUDIT_AND_PLAN.md`, `IMPROVEMENTS.md`, and `ROADMAP.md`.
- Not done: APK, iOS, web, and console builds; no engine code changed; no public download (asset licenses, the Discord gate, and code signing are still open).

## [RPG remake blueprint] - 2026-12-30

### Documentation

- Added `docs/amalgam/RPG_REMAKE_BLUEPRINT.md`: a whole-game audit measured against the "upgraded RPG fantasy remake of Minecraft" target (16-pillar scorecard), and a 103-item add/upgrade list in 12 groups with priorities, size bands, one home wave for every item, a six-wave order, a top-12 shortlist, IP guardrails, metrics, and owner decisions.
- Linked the blueprint from the README document table and the `GAME_AUDIT_AND_PLAN.md` document map.
- Audit key findings: the RPG half is ahead (living simulation, 10 dungeon kinds, six weapon families, 1,312 items, 245 loot tables), while the sandbox half is the hole: admin-only, non-persistent block building, no digging into terrain blocks, no planting or growth loop, and no hunger, temperature, or seasons. The sandbox floor is new scope of about 120-185 core person-days on top of the 268-406 in `GAME_VISION.md`.

## [Amalgam brand art and UI theme] - 2026-12-30

### New logo and art

- Added project-owned source art in `brand/source/`: a painted crystal emblem
  (teal and amber halves split by a molten gold seam) and a voxel key art scene
  of shattered floating islands, a watchtower, a lantern bearer, and the split
  crystal.
- Rebuilt the brand assets from that art: a rounded emblem badge beside the
  outlined Metamorphous wordmark for the horizontal and compact lockups and
  SVGs; a new 1024/256 app icon, `amalgam.ico`, runtime copies, a 1600x600
  banner, a 1920x1080 main-menu backdrop (`bg_main.jpg`), and installer
  bitmaps. Generators: `brand/tools/generate_brand_assets.py` and
  `brand/tools/generate_menu_art.py`.

### In-game UI and HUD theme

- Added `brand/tools/generate_ui_theme.py` and restyled 33 widget and ornament
  images: buttons, translucent selection frames, text box, sliders and
  scrollbars, checkboxes, radio buttons, close buttons, item-slot borders,
  hotbar brackets, key caps, and the menu banner-top ornament. The style is
  midnight-ink panels with bronze frames, amber/gold hover and selection, and
  teal press accents.
- Added `voxygen/src/ui/brand.rs` as the single owner of the UI palette. The
  HUD constants and the menu panels and text colors read from it: warm bone
  panel tint and text, amber highlight glow, teal stamina bar, amber-gold
  experience bar, and ink-and-bronze main-menu panels.
- Regenerated the website assets, credits page, and asset audit.
- Checks: brand development 159 passed, 0 failed; release 169 passed, 1 failed
  (upstream Discord ID only); website check 472 passed, 0 failed; `cargo check
  --bin veloren-voxygen` passes with the new UI constants. The new art and
  widgets were not viewed in a running game window.

### Website hosting

- The live site runs on a Cloudflare Worker (`amalgam-shattered-realms`, source
  `ops/cloudflare/amalgam-site-worker.js`) at
  `https://amalgam-shattered-realms.amalgam-essentials.workers.dev/`. The
  worker serves the published files from `website/` on `main`, caches them at
  the edge for five minutes, and falls back to jsDelivr if GitHub raw fails.
- The Cloudflare Pages project `amalgam-shattered-realms` is unused: the
  account's Pages Git installation returned an error, and Direct Upload
  projects cannot take a Git source. Docs and site copy now give the Worker
  URL.

## [Amalgam on GitHub and Cloudflare] - 2026-12-30

### Published source and website

- Published the repository as `ALMIGHTYKINGDOMS/amalgam-shattered-realms` on
  GitHub under `main`; the local branch `amalgam-rebrand` tracks `origin/main`.
- Published the static website on Cloudflare (Worker `amalgam-shattered-realms`
  at `https://amalgam-shattered-realms.amalgam-essentials.workers.dev/`).
- Added a GitHub Actions workflow (`.github/workflows/amalgam-checks.yml`):
  brand check, website check, a non-blocking release-gate report, and Rust
  tests for the auth service and the translation syntax test.

### Owned links and release gates

- Filled the five AppStream URLs with owned links: homepage and help on the
  Cloudflare site; source, issue tracker, and contact on the GitHub
  repository.
- The first-run notice (English, the five translated drafts, and all locale
  stopgaps) now sends feedback to
  `https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/issues`.
- The brand checker now requires that issue tracker URL in the English notice,
  and the website footer links the source repository and issue tracker.
- Release check: 169 passed, 1 failed (upstream Discord application ID only);
  development check: 159 passed, 0 failed; website check: 472 passed, 0 failed.
- Not done yet: hosting the account service and game server (no host or domain
  yet), the Discord application, and public downloads.

## [Amalgam services start] - 2026-12-30

### Own account service

- Added `services/amalgam-auth`, the Amalgam account and authentication
  service. It speaks the game client's login protocol (`/register`,
  `/generate_token`, `/verify`, `/username_to_uuid`, `/uuid_to_username`),
  keeps the client Argon2i password prehash compatible, stores a second
  random-salt Argon2id hash, issues 30-day game tokens, and serves a
  server-rendered account portal at `/account/` (sign up, sign in, change
  password, sign out all game sessions, delete account).
- Security basics in the service: Argon2id hashing, constant-time secret
  comparison, session tokens stored as SHA-256 hashes, per-session CSRF tokens,
  Origin/Host form checks, login and sign-up rate limits, security headers,
  and no plaintext passwords in logs. Operator command:
  `amalgam-auth reset-password <username>`.
- Tests: `cargo test -p amalgam-auth` runs 13 unit tests and 6 end-to-end
  tests (protocol payloads, portal flows, CSRF, rate limits, expiry, deletion,
  plus 2 tests in `tests/authc_client.rs` that drive the real game-client
  `authc` library against the service: register, sign in, token validation,
  name lookups, and a portal password cross-check). `cargo test -p
  veloren-voxygen-i18n-helpers --test ftl_syntax` parses the English file and
  the five translated files with the Fluent parser.

### Own defaults and player copy

- `common/src/brand.rs` now holds `AUTH_SERVER_URL` (`http://localhost:8081`)
  and `OFFICIAL_SERVER_ADDRESS` (`localhost:14004`), each replaceable at
  build time with `AMALGAM_AUTH_SERVER_URL` and `AMALGAM_SERVER_ADDRESS`.
- The server default auth address, the client default server list, and the
  client trusted auth servers now use those constants instead of
  `auth.veloren.net` and `server.veloren.net`.
- English first-run notice and multiplayer note now say Amalgam servers use
  Amalgam accounts and name our account portal. The other 25 locale stopgaps
  plus Bulgarian's stale Veloren notice were updated to the same English text.
- Draft translations of the first-run notice, multiplayer note, and loading
  tip for the five priority locales (`de`, `es`, `fr`, `pt-BR`, `ru`). They
  need native review. The checker now requires translated text in those five.

### Website and operations

- Added the static website source in `website/` (home, play, self-host, news,
  privacy, generated credits) with no JavaScript and no external requests.
- Added `scripts/build_website.py` (build and `--check`): generates
  `credits.html` from the asset audit, renders the server registry table from
  `website/servers.json`, copies brand artwork, and validates links, anchors,
  metadata, HTTPS-only external links, and the registry format.
- Added the server registry format (`website/servers.json`,
  `website/servers.schema.json`), currently empty.
- Added `ops/`: `backup_world.py` (SQLite online backup with integrity check
  and rotation), `Caddyfile.example`, systemd unit examples, and `ops/README.md`.
- Added `docs/amalgam/SELF_HOSTING.md` and `.gitlab/CI/amalgam.gitlab-ci.yml`
  (static checks, a non-blocking release-gate report, and Rust tests for the
  auth service and translation syntax, with the `mold` linker installed; needs
  an Amalgam remote with a runner).
- `scripts/check-amalgam-brand.py` now guards the owned defaults and the five
  priority translations: development 158 passed, 0 failed; release 162 passed,
  7 failed (upstream Discord ID, five AppStream URLs, generic support line).

## [Amalgam alpha start] - 2026-12-30

### Music and licensing

- Replaced all seven restricted Veloren-only soundtrack tracks with original CC0
  procedural placeholders from `scripts/generate_placeholder_music.py`:
  Hearthwake Morning, Moonlit Canopy, A Heart's Ice-Cold Protection, Stargazing,
  Cavernous Hollow, Still Heart's Coffin, and Ballerine Macabre (placeholders).
- Rewrote the music section of `assets/credits.ron` to credit the seven CC0
  placeholders and removed the eight restricted GeekyGami music entries.
  GeekyGami's upstream sound and contributor credits are preserved.
- Updated the six active `assets/voxygen/audio/soundtrack.ron` entries (title,
  artist, measured length) for the replaced tracks.
- Fixed the placeholder generator: it now encodes Ogg Vorbis through `ffmpeg`
  instead of soundfile (which crashed and wrote zero-frame files) and rejects
  zero-frame or wrong-duration output.
- Deleted nine unreferenced legacy combat tracks (`barred_paths`, `clash`,
  `reversal`) that had no recorded license and no active manifest entry.
- `docs/amalgam/ASSET_AUDIT.csv` is no longer ignored by `.gitignore` (commit
  it with this change) and was regenerated: 658 rows, 0 restricted music, 73
  uncredited active music files, 3 noncommercial-only models.
- The `--release` brand check now passes its restricted-music gate and also
  checks the client's default server list and trusted auth servers (135
  passed, 10 failed; the remaining failures are owned service gates).

### Localization

- Replaced the stale localized first-run notice, multiplayer account note, and
  pre-alpha loading tip in 30 non-English `main.ftl` files with the accurate
  English text as a stopgap; recorded the translation status in
  `assets/voxygen/i18n/README.md`.

### Gameplay start

- Added `common/src/seamcraft.rs`, the pure Seamcraft v0 rules core: six traits,
  conflict checks, stable and overcharge previews, deterministic naming, and
  unit tests (8 passing). It is not yet connected to items, inventory, the
  server, or the UI.

### Build

- Recorded the native shaderc build setup and the env/feature notes in README.

### Documentation

- Added `docs/amalgam/IMPROVEMENTS.md`: measured audit summary and a
  prioritized improvement list for Amalgam-owned servers (auth, official game
  servers, downloads, status), the website, gameplay, audio, and release work.
- Updated `PROVENANCE.md`, `OPERATIONS.md`, and `GAME_AUDIT_AND_PLAN.md` to
  reflect the resolved restricted-music gate and the remaining 73 uncredited
  tracks.

## [Amalgam identity pass] - 2026-12-29

This repository is now rebranded as **Amalgam: The Shattered Realms**, derived
from the Veloren 0.18.0 source snapshot. Entries below this section are the
preserved upstream Veloren changelog and are not claims of upstream endorsement.

### Planning

- Added `docs/amalgam/GAME_VISION.md`: a four-act, eleven-phase game-improvement
  master plan with a 10/10 player-experience bar, signature systems (Seamcraft,
  Realm Storms, Seam Alliances, Sagas, Realmwrights, Crowns & Charters),
  concrete upgrades for every phase, metrics, kill lines, QoL backlog,
  staffing, and live-ops plan.
- Added `docs/amalgam/EXPANSION_ATLAS.md`: a nine-realm world atlas (three
  launch realms plus six post-launch realms in gated waves), Shard Scar border
  zones, dungeons, raids, events, factions, and wave health gates.
- Added `docs/amalgam/KINGDOMS_AND_STRUCTURES.md`: Crowns & Charters - simulated
  NPC kingdoms, player-founded kingdoms, physical structures, diplomacy,
  opt-in conflict, succession, and living-world simulation (NPC Kingdoms v1 in
  Phase 6/1.0; player charters in Wave 1; full diplomacy in Wave 2).
- Added `docs/amalgam/TECH_ROADMAP.md` (sixteen technology tracks, phase
  delivery, SLOs, moonshots, and what not to build) and
  `docs/amalgam/EXPANSION_LIBRARY.md` (prioritized extra modes, weapon
  families, systems, quality-of-life, accessibility, creator tools, and dream
  backlog).
- Updated `docs/amalgam/GAME_VISION.md`, the launch roadmap, README, and product
  decisions to link the expansions; added Crowns & Charters as a sixth
  signature system, folded a bounded Crown Ledger (NPC Kingdoms v1) into
  Phase 6, and revised the 1.0 core effort to 268-406 person-days.
  Post-launch waves are excluded from that total and priced in their own
  business cases (planning envelopes: Wave 1 110-190, Wave 2 115-195,
  Wave 3 85-150 core person-days).

### Added

- New brand system under `brand/`: mark, compact and horizontal lockups, app
  icon, multi-size Windows icon, and README banner, generated by
  `brand/tools/generate_brand_assets.py`.
- Shared `common::brand` constants for the product name, desktop app ID,
  window class, and version labels.
- Brand guidelines, provenance/release-blocker register, design spec, and
  implementation roadmap under `docs/`.
- `scripts/check-amalgam-brand.py` consistency checker with a `--release`
  gate for restricted upstream assets.

### Changed

- Window title, Wayland app ID/class, main-menu logo and version labels,
  character-selection version label, HUD version label, crash dialog, Discord
  presence note, client/server CLI descriptions, and default server name/MOTD.
- Desktop entry, AppStream metadata, Nix package metadata, Windows icon, and
  runtime icon assets now use the Amalgam identity and
  `com.amalgam.shatteredrealms`.
- English welcome notice, multiplayer account note, loading tips, and one
  armor flavor line now describe Amalgam and disclose that online play still
  uses Veloren account services.
- README, contributing guide, plugin README, and localization README now lead
  with Amalgam and document upstream lineage.

### Preserved

- Internal crate/binary names, environment variables, userdata paths, plugin
  WIT namespaces, multiplayer protocol, and account/auth endpoints.
- Upstream GPL license text, asset credits, and historical changelog.

### Release blockers

- Restricted soundtrack entries and other license-audit items are tracked in
  `docs/amalgam/PROVENANCE.md`; `python scripts/check-amalgam-brand.py --release`
  fails until they are resolved.

---

<!--
  Please, when documenting your changes in this changelog,
  remember to end your sentences with periods when applicable.
-->

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Translators can now use fragment-based templates for modular weapons.
- Airship captains can now be asked where they're currently heading, and where they're heading after reaching the current destination.
- Courier, fetch, and messenger quests that can be started by talking to various civilized NPC's that can afford to pay you to get the job done.
- Internationalization feature for singleplayer MOTDs
- Added bullet character (•) to EnterCommand font
- Checks to prevent players from being teleported in the ground
- Checks on certain server commands to prevent players from being teleported into the ground
- Hunters now function as traders and sell weapons
- `GradientBrick` fill allows structures to have a brick pattern while also having a gradient between two colors
- Moon phases
- CLI Command to list every available graphics devices
- Some sprites are now destroyed instead of left floating after block changes.
- Controller icons now show up next to items and entities in the game world when using a controller
- Sword dual wielding animation
- Savannah guard huts
- Added market stands and other small structures to villages
- Added a custom conrod rich text widget to render in-line images
- Added 5 new Firestaff abilities.
- Server-side Prometheus metrics for entity deaths, locations, and causes of death
- New river ambience
- Softer rain/ambience when indoors
- Tall characters will now squat when under low obstacles
- You can now customise your character's height
- Initial menu input support was added (starting with the player inventory)
- Menu inputs can now be remapped in settings->controls
- Selecting an inventory slot will now open a new context menu
- A 'flat' cloud rendering mode
- A 'particle chance' slider to control the amount of particles
- An area kind where players can change battlemode: `/area_add name battlemode_change ...`
- Toggle for the biome change popup
- Overlay tint when game is paused
- Sfx priority system; more important sfx can override less important ones
- Added a "Remember password" option to the menu for securely storing login credentials on Linux
- Speech bubble text now fades off based on distance from player.

### Changed

- Can now swim through lillypads.
- The default inventory size has been changed from 18 to 36.
- Music changes when entering a new site.
- Flat bridge exteriors are gradients from surface block color to the construction stone color
- Player icon on (mini)map now reflects the player orientation, not camera orientation.
- Repairing items no longer costs resources.
- Characters are now slightly taller
- Parry no longer depends on armor
- Mindflayer drops glowing remains with 25% chance
- Quests now give larger coin rewards, and trader NPCs have higher amounts of coins to be able to afford to pay for the larger quest rewards
- Improved LoD voxel effect
- Improved dual wielding animations
- Complete inventory/bag redesign
- Rewrote sprite rendering using voxel tracing (DDA). Large sprite view distances are now much faster, thanks to its fragment-limited nature.
- Login UI now only asks for username and credentials when server asks for it

### Removed

- Removed Firestaff ability upgrades.

### Fixed

- Traders sell items they are supposed to sell, no herbalists selling swords
- Chat command autocomplete now works correctly again.
- Resources in spots are now tracked by rtsim.
- Fix Orientation of Wildskin Drum's Thumbnail
- Fast river sfx
- All NPCs don't go to bed & wake up at the same time.
- Mounted NPC can now properly utilize their free will.
- Fish no longer walk on land.
- Panic related to lag spikes
- Plugins now properly initialize on clients and don't abort during first download due to Outcome messages
- Plugin to player message sending and many plugin loading fixes
- Speech bubbles are now overlayed on screen based on distance from camera.

## [0.18.0] - 2026-01-23

### Added

- State of the window is saved between game launches.
- Barns that can spawn at the edge of towns.
- One new dungeon track and two new town tracks.
- You can now engage NPCs in two-way conversation.
- NPCs can now be hired for a short time.
- Pairs of Airships now travel between designated sites.
- Added ability to jump off walls.
- All metal lineage armor sets have helmets.
- Added `/goto_rand` command for admins to teleport to random position.
- Town road variations.
- Gamepad bindings can now be viewed in the 'Controls Settings' menu.
- New instruments: Rhythmo, Starlight Conch, Timbrel of Chaos, Viola Pizzicato.
- Time estimate to erosion.
- The ability to ask NPCs for directions to nearby establishments.
- Type /wiki to open the Veloren wiki or /wiki [topic] to search for a specific topic.
- Adding a space after chat mode commands changes chat modes.
- New and more granular options for the `/kit` command.
- Beds now regen health when mounted.
- Setting dropdown for SFX channel capacity.
- New Buccaneer entity spawn at the Pirate Hideout, including a new T2 obtainable buccaneer set.
- Serverside gizmos for debugging things like pathfinding.
- A potion which permanently changes the characters body type.
- Internal settings for audio samplerate and buffer size.
- Added fire gigas.
- Consumables drop their container after getting consumed.
- Added separate settings to toggle rain effects.
- Pirates sometimes going to raid towns.
- Croatian language support.
- Made space for airship travel agent at docks.
- Hired adventurers will now go to taverns in towns while the employer stays in the town.
- New hide lineage armor set known as Serpentscale.
- Added more varieties of house-building materials
- New LoD models for all five AirshipDock plots.
- Structures now support a `Choice()` block to allow for randomized spawns.
- Added `DiscardTransparency` experimental shader.
- Added Minimap options for Scale, Show Coordinates and Colored Player Marker.
- Simple quest system
- Quest: Escort a merchant
- Quest: Slay a monster
- Add separate wall jump button
- Added elephants
- More and improved fire particle effects
- Added Cloth Armor Lineage helmets and new Cotton Armor Set.
- New glider for Fire Gigas crafting drop.
- Support for directional lanterns
- Rebind controller buttons in-game.
- Adds a cyclable hotbar for improved controller support.
- Close button for dialogues.
- A new tutorial system that introduces mechanics during gameplay without breaking immersion
- Added more sprite effects
- Arthropod footsteps
- Added new bench and door sprites
- Bow
- New directional lanterns.

### Changed

- Axe balance tweaks.
- Mountability now depends on mass, with the exception of ships and humanoids.
- Hammer skill icons.
- Renamed 'Bag' control setting to 'Inventory' and changed default keybind to 'i'.
- Improved interaction HUD consistency and prioritized important interactions over others.
- Sword balance tweaks.
- Vampire Castle chests are now the same as Haniwa chests.
- Increased kelpies' swim speed.
- Crippled balance tweaks.
- Track assignment for dungeons.
- Mineral ingot sprites recoloured.
- Hammer balance tweaks.
- Minor balance change to Terracotta Statue blast attack.
- Poise bar is shown by default.
- Purple Geode is dropped again, now from Basilisks.
- Updated velorite and fragment item models to match mining sprites.
- Tavern changes, cellars, better layout, more rtsim behaviour related to taverns.
- Town layout improvements, lantern pole sprites at the sides of roads, more smooth paths.
- Reworked climbing controls.
- You now need to hold the give up button to give up.
- Dealing damage to an npc reduces sentiment, helping a downed npc increases sentiment.
- Metal lineage armor model updates.
- No longer show names of most sprite interactions.
- Animation fix for flamekeeper and forgemaster: the ring of fire attack spreads outwards AFTER their weapon strikes the ground.
- Wolves are deadlier.
- New messages of the day for singleplayer worlds.
- Nerf npc aimbot.
- Minor improvements to NPC pathfinding to reduce illegal pathing around obstacles.
- Updated rat model.
- Recipes now have relevant quality (colour) ratings.
- Changed how RtSim handles repopulating NPCs. Instead of instantly creating a new one when one dies, it has a queue with a minimum time before trying to repopulate.
- Sitting at a campfire is now required to set your spawn point.
- Automatic item merging only applies to inventory events.
- Parry now has the same precision power as backstab.
- Improved safety railings on airships to mitigate surprise skydiving.
- Updated tradable recipes and balanced some prices.
- Merged craftable lanterns into a single recipe.
- Updated campfire and bed interaction texts.
- Witch and Pirate sets (T3 and T1 respectively) are now obtainable and have been given new models, alongside Twig Set being changed out for Adventurer Set.
- Updated Tidal Warrior model.
- Emitted sfx now take into account both player and camera position, instead of just camera position, when determining volume.
- Danari horns are now showed when wearing a hat or helmet.
- Debuff icons have been updated to be more vibrant and identifiable.
- Made hammer skills descrptions clearer.
- Updated airship docks to add more space between docking platforms.
- Airships now travel along routes of many docks rather than out and back between two docks.
- Airship docking time is reduced from 90 to 60 seconds.
- All hide lienage armor sets now have helmets.
- Increased gem spawn rates in caves; each gem node has a specific biome in which they generate more frequently.
- Cliff town airship docks now have extra space around the dock to preclude taller cliff buildings from interferring.
- Collars now require 2 tin ingots instead of an iron ingot, and their quality attribute has been changed to common instead of moderate.
- Barns can spawn some items.
- Significantly increased the frequency/number of recipes dropped from dungeon chests.
- More attacks and interactions can be aimed while mounted.
- Minimum camera clamp angle is now 0 degrees.
- Sprite and entity materials have been overhauled and improved
- Cloth Armor Lineage model updates.
- Removed bloodsteel ingots from Vampire Castle mini-boss loot.
- Chest and mining drops now have a shorter ownership timeout.
- Tweaked attack timings and orientation rates for a variety of entities.
- Builds for Linux are now with compressed debuginfo, this should reduce the size of the game on disk.
- Changed default controller controls.
- Re-ordered controls list to group related actions.
- Airship movement is according to timing of route schedule, no longer autonomous.
- Added height to City airship docs located near sloping terrain for airship docking clearance.
- switch to Naga for default Shader compiler instead of shaderc
- Changed doors on DefaultAirship vehicle
- Changed lanterns and bench on Skiff vehicle
- Slight early-game lantern lighting buff.

### Removed

- NPCs will no longer randomly ambush players.
- Combat music temporarily removed.
- Hotkey hints
- Bags and other superficial equipment no longer cost resources to repair
- Removed natural glow from gem deposits, and increased Velorite glowiness to compensate for the resulting darker caves.

### Fixed

- Realignment of tree and entrance for Haniwa Catacomb sites.
- Riders no longer lag behind mounts.
- Can no longer ride while dead.
- Realignment of airship dock signs in forest towns.
- Fixed rotation of Bloodmoon Relic.
- Captains no longer turn towards sounds or targets.
- Soldier Crabs no longer spawn under the floor at Sahagin Island dungeons.
- Minimap zooming can no longer exceed limits when zooming with hotkeys, making the behaviour consistent for using the interface buttons or the hotkeys.
- Fix "Uid was not mapped to any entity" errors.
- Fixes sprite orientations and placement.
- Caves now show up in the map again.
- Fixed airship dock position.
- Fixed throwables pickup sound.
- Re-oriented LoD model for Haniwa Catacombs.
- Made it easier to interact with sprites on moving airships.
- Fixed mismatches in some armour item drop models.
- Gnarling Chieftain's totem summons now face their target.
- Game should no longer crash when encountering bad audio device configuration.
- Audio backend tries to switch to a lower samplerate when detecting an abnormally high one.
- Fixed music tracks playing straight after one another sometimes.
- Fixed some summons taking control of the boss.
- Desert area wildlife is back to spawning in hot temperatures.
- Ambience (e.g. wind) loops properly.
- Can no longer get bags with items still in them into the inventory by "using" another bag.
- Npcs don't get angry if you kill a monster infront of them, and can get happy if you saved them from it.
- Map markers are kept between character selection screens.
- Using "/clear" now works when chat is not shown.
- A server crash when loading some myrmidon arenas.
- Fixed agents spamming healing items, causing them not to heal.
- Fixed agents not picking up their items.
- Fixed the issue where cliff town airship docks were sometimes missing.
- Elusive bridge trolls are no longer at risk spawning in terrain.
- Npc pathing.
- More beds heal
- RTsim airships now stay at flying height except when docking.
- Adjust airship's propellers and rudder offset
- Fix offset of BenchCoastal sprite
- Adjust marine vehicles center alignment
- Various sprite lighting issues
- Spatial SFX no longer pop at the very start of their sound.
- AppStream metadata for Veloren is now fully valid.
- Not being able to target ores when zoom out.
- Dark/black in-game environment rendering problems when using Naga shaders and lighting mode A or B, on some systems.

## [0.17.0] - 2024-12-28

### Added

- Added reworked Cultist Dungeon
- Petting animals tamed by you or someone else!
- Updated furniture sprites.
- Added Abyssal rings
- Sprite models can now change depending on sprite attributes.
- Dwarven-Mine update and activation.
- Craftable orichalcum helmet
- Protocol to query game server information (player count, version, etc.) and make ping tests.
- Unlockable recipes
- Localization support for prompt dialogs, diary sections, trade and group invitations, command descriptions.
- Added Freezing Potion
- Clear command to delete chat messages.
- List unlocked recipes from recipe scroll items in tooltips
- Hydra.
- NPC animations in plugins, multiple types of plugins
- New model for admin vroom glider.
- Transform death effect used by the Vampire castle boss
- Balanced Terracotta, Dwarven mines, Haniwa and Vampire castle dungeons and other balance changes
- Craftable kora instrument
- Added "recipes" to /kit command.
- Karkatha boss and Soldier Crab mob for Sahagin Island dungeons
- Added Golemite armor
- Silent spectator mode for moderators.
- Glider courses
- Reworked Myrmidon dungeon
- Wild Legoom and Goblin mobs
- Bloodservants, Strigoi, and Scarlet Spectacles added to Halloween event
- IP Bans
- Wild Cactid mob.
- Npcs can catch you stealing.
- Button to show unknown recipes.
- Water splashes and river particles.
- Custom furniture for Coastal Houses.
- Airship docks for desert cities, coastal towns and mesa towns.
- Health tracking for NPCs in unloaded chunks.
- More snow covered variants of grass and flowers
- A downed state, at the moment of death humanoids survive with 1 hp, and have to be helped up.

### Changed

- Fireworks and bombs are (again) available from chests (Sahagin and above).
- Increased brinestone armor recipe cost and repair cost.
- Hammer skill tree overhaul
- Recipe for orichalcum ingots changed to use new alchemical ingredients
- Refresh of voxel models for orichalcum armour
- Toned down the health of most wild entities.
- Rocksnapper received new abilities and AI
- Rebalanced cultist dungeon loot tables; among other things, the drop Ankh of Life from Mindflayer is now 25x more frequent.
- Improved Mindflayer anticheese measures.
- Recipe pricing with NPCs.
- Broad entity and loot updates to Gnarling Fortifications
- Reworked spacing and labels in crafting menu.
- Reworked design of repair equipment interface in crafting menu.
- Help command can be used on client commands too.
- Sword animations.
- Beam collision.
- Complete Taiwanese(zh-Hant) translation
- Require multiple hits to mine ores
- Ban expiration dates are now shown on the ban screen.
- Revamped armor stat scaling, akin to weapons.
- (un)equipping sceptres and staffs changed to default sound
- Sprite deletion timeouts added for spider webs and Harvester vines
- RiposteMelee attacks have a recovery phase after missing
- Switched from Rodio to Kira
- Ambient noise now gets filtered when underwater.
- Renamed Site Savannah Pit to Savannah Town
- Replaced building Savannah Pit with Savannah Town Airship Dock
- Server authoritative physics forces now persist across server restarts.
- Defensive basics block instead of parry.
- Add line in recipe tooltips to show if a recipe is already known

### Removed

- Obsolete localization keys
- Help Window option in interface settings

### Fixed

- NPC path-finding, especially for merchants and travellers is now less dumb.
- Moderate buff to wild large bipeds, to bring in line with other balancing
- Loot protection for solo players and NPCs works again
- New cultist dungeons are less overly abundant, sahagin dungeons spawn again.
- Cultist dungeons now always have exactly one portal which leads to the boss room.
- Image-export for wiki now produces correct images of items as they look like in-game.
- Limit the minimum vertical scaling value in the world generation UI to 0.1 to prevent an overflow
- Wood log and worker/linen clothing pricing.
- Charm recipes can now be found in the Potions tab of the crafting menu
- Black minimap when some terrain blocks are deleted.
- Text overflow and flickering in the crafting menu.
- Crash when deleting entries from the server list.
- Active buttons in repair equipment interface when missing requirements.
- Ability to send trade requests to every entity.
- Naming of entries in controls settings.
- Percentage values in descriptions of potion sickness and agility potion.
- Potentially fixed graphical issues with the vulkan backend on AMD windows platforms.
- Default audio settings button now works properly.
- Positional audio is less glitchy.
- Thunder sfx (corresponding with lightning) is now controlled by ambience volume.
- Moderator badge alignment.
- Reduced generation of towns/cities without workshops or houses.

## [0.16.0] - 2024-03-30

### Added

- Esperanto translation.
- Complete Spanish (Spain) translation.
- Item quantity sort in player inventory.
- Using Block(`Alt` key by default) in Defensive Stance now feels stronger.
- Recipe for twigs from wooden logs.
- First version of multisalvage that allows to obtain more than one piece of material from salvage.
- Combat music toggle.
- Spawn rtsim wyverns that travel the world, providing dragon scale loot drops.
- Hardwood in tropical forests, frostwood in cold forests, and iron wood on the top of giant trees.
- Recipe for shovel, which is used to dig in mud and graves.
- Recipe for a new leather pack.
- Key binds for zooming the camera (Defaults: `]` for zooming in and `[` for zooming out).
- Added the ability to make pets sit, they wont follow nor defend you in this state.
- Portals that spawn in place of the last staircase at old style dungeons to prevent stair cheesing.
- Multiple singleplayer worlds and map generation UI.
- New arena building in desert cities, suitable for PVP, also NPCs like to watch the fights too.
- The loading screen now displays status updates for singleplayer server and client initialization progress.
- New Frost Gigas attacks & AI.
- Allow plugins to add weapon and armor items.
- New voxelised LoD shader effect.
- Allow plugins to add recipes and item images.
- `SnowGlitter` experimental shader.
- Crafting recipe for Cloverleaf glider.
- Burning Potion that applies the Burning effect to the user.
- Precision.
- A few new commands, `/tether`, `/destroy_tethers`, `/mount` and `/dismount`.
- A way to target non-player entities with commands. With rtsim_id: `rtsim@<id>`, with uid: `uid@<id>`.
- Shorthand in voxygen for specific entities in commands, some examples `@target`, `@mount`, `@viewpoint`.
- Added hit_timing to BasicMelee abilities.
- A tavern building where NPCs go to relax.
- Toggle for walking instead of running (Default: `I`).
- Added day duration slider configuration on map creation UI.
- Potion of Agility.
- A way for servers to specify must-accept rules for players.
- A flag argument type for commands.
- The ability to turn lamp-like sprites on and off.
- Added Autumn Forests, Cherry Blossom Forests, and Maple Trees.
- Added reworked dungeon: Haniwa Catacombs.
- Added dungeon: Terracotta Ruins.
- Sand and crystal cave biome.
- In commands that reference assets you can now use `#name` and press the `Tab` key to cycle through assets with that name.
- Allow moving and resizing the chat with left and right mouse button respectively.
- Missing plugins are requested from the server and cached locally.
- Support for adding spots in plugins.
- Added real colours to LOD trees and rooftops, unique models for most tree kinds, and models for several buildings.
- `/aura` command.
- Friendly Fire and Forced PvP auras to desert city arenas.

### Changed

- Axe skill tree overhaul.
- Plugins now target wasm32-unknown-wasi and all wasm cfgs are gone.
- Slightly reduced quantities of ingredients needed to craft cooked foods.
- Improved and cleaned loot tables for T1 and T2 dungeons as well as large cave monsters. Good bye, Bowls and Stones!
- Defensive Fell Strike's dmg raised.
- Defensive Cascade's more effective against parried foes.
- Defensive Riposte's buildup duration raised a bit.
- Capabilities of strikes to parry & block now more reliable.
- Defensive Disengage now more responsive and can block melee.
- Deflect no longer parry melee hits.
- Changed recipes for some bags to make them more horizontal.
- Increase inventory slots on some bags to improve early game experience.
- Made helmets, necklaces, rings, twig armors and some gliders salvageable.
- Tweaked stats on some foods so they generally increase a tiny bit more HP.
- Reduced idle time after consumption from 5 to 4 seconds.
- Reduced interaction time for harvestable and collectible items to smooth the gameplay.
- Gliders no longer drop from cave creatures.
- Tweaked Archaeos, Basilisk, Dreadhorn, Dullahan, Mammoth, Ngoubou, Ntouka and Roshwalr loot tables to be a bit more rewarding.
- Removed weapon and armor drops from standard NPCs.
- Tweaked dungeons mobs and chests loot tables to be more balanced and rewarding.
- Changed iron ore to iron ingots in the instruments' recipes.
- Changed gold ore to gold ingots in the brinestone armor set recipes.
- Updated windowing library, Wayland may work better.
- Portal model has been updated by @Nectical.
- Chat command responses sent by the server can now be localized.
- Frost Gigas spawns in cold areas (but isn't forced to stay there).
- The ability limit for non-humanoids has been removed.
- Improved running, wielding, and riding animations.
- Fixed offset of items carried on backs when wearing cloaks and backpacks.
- Linearize light colors on the CPU rather than in shaders on the GPU.
- You can no longer stack self buffs.
- Renamed "Burning Potion" to "Potion of Combustion".
- Render LoD terrain on the character selection screen.
- Camera no longer jumps on first mouse event after cursor grab is released on macOS.
- Updated wgpu. Now supports OpenGL. Dx11 no longer supported.
- Changes center_cursor to be reset_cursor_position so the cursor is effectively grabbed.
- Plugin interface based on WASI 0.2 WIT, wasmtime executes these components.
- Balance changes; Smoother entity progression consisting of larger variety in (effective) health pools, DPS, entity flee_health alterations, and minor weight distribution changes for entity spawns.
- Made power of weapon tiers scale non-linearly.
- Sword Changes; Pommel Strike has been nerfed -> increased energy cost, increased durations, and decreased poise damage. Heavy Sweep has been nerfed -> decreased poise damage and stun vulnerability damage. Pillar Thrust has been altered -> decreased maximum base damage with an increase in stun vulnerability damage.
- Weapons block are based on poise.
- Wooden Shield recipe.
- Overhauled the visuals of several cave biomes.
- Dropped items now merge dynamically (including non-stackables).
- You no longer need to unlock health, energy and roll skills to get to max.
- Rolls now don't skip recovery, and instead have increased buildup during ability interrupts.
- Changed default world map.

### Removed

- Medium and large potions from all loot tables.
- LoD pop-in effect.
- Removed Dullahans from Halloween event.
- Random critical hits.

### Fixed

- Fixed wild roaming cyclops loot table to not drop the quarry key.
- Dungeons now have an outer wall, preventing them from intersecting with caves or leaving holes in sides of mountains.
- Location names are displayed in character selection dialog.
- You can no longer write messages to old groups after being kicked and not having updated your chat mode.
- Location names are now also correct after editing and creating characters.
- NPCs wont pick up recently dropped items (if not hostile towards you).
- Fixed "low fps" of different shaders caused by low floating point precision when using time.
- Fixed bug where airship captains would mass generate after using `/reload_chunks`.
- Fixed French translation "Énergie Consommée" -> "Regain d'Énergie".
- Fixed Perforate icon not displaying.
- Make cave entrances easier to follow.
- Renamed Twiggy Shoulders to match the Twig Armor set.
- No longer stack buffs of the same kind with equal attributes, this could lead to a DoS if for example an entity stayed long enough in lava.
- Nerfed Earthsplitter.
- Burning buff is now contagious.

## [0.15.0] - 2023-07-01

### Added

- Command to toggle experimental shaders.
- Faster Energy Regeneration while sitting.
- Lantern glow for dropped lanterns.
- Suggests commands when an invalid one is entered in chat and added client-side commands to `/help`.
- Moderator badge in the chat.
- More aggressive scene culling based on camera position to improve performance.
- Some chests requiring lockpicks or keys.
- Unlockable door blocks.
- Sprite rotation for Spots.
- Better entity placement options for spots.
- Camera zoom can now be locked, to prevent accidental zooming while rolling in combat.
  It comes with a key bind to enable/disable the setting,
  and an Auto/Toggle behavior setting. Auto behavior.
  will only lock the camera zoom while movement and combat inputs are also being pressed.
- Custom spots can be added without recompilation (only ron and vox files).
- Setting in userdata/server/server_config/settings.ron that controls the length of each day/night cycle.
- Starting site can now be chosen during character creation.
- Durability loss of equipped items on death.
- Reputation system: crimes will be remembered and NPCs will tell each other about crimes they witness.
- NPCs will now talk to players and to each other.
- NPCs now have dedicated professions and will act accordingly.
- NPCs other than merchants can be traded with.
- NPCs will seek out a place to sleep when night comes.
- Merchants now travel between towns.
- Travellers and merchants will stay a while in each town they visit and converse with the locals.
- Resource tracking: resources in the world can be temporarily exhausted, requiring time to replenish.
- Airships now have pilot NPCs.
- Simulated NPCs now have repopulation mechanics.
- NPCs now have unique names.
- A `/scale` command that can be used to change the in-game scale of players.
- Merchants will flog their wares in towns, encouraging nearby character to buy goods from them.
- NPCs will now tell you about nearby towns and how to visit them.
- NPCs will migrate to new towns if they are dissatisfied with their current town.
- Female humanoids now have a greeting sound effect.
- Loot that drops multiple items is now distributed fairly between damage contributors.
- Added accessibility settings tab.
- Setting to enable subtitles describing SFX.
- Item drops that are spatially close and compatible will now merge with one-another to reduce performance problems.
- Airships can now have sprites, which can be interacted with.
- Some sprites can be sat on.
- Pet birds can now sit on the player's shoulder as they explore the world.
- Adlet caves.
- Durability free areas (`/area_add <area_name> no_durability ...`).
- Added Brazilian Portuguese translation.
- Added additional confirmation when trading for nothing.
- Esperanto translation.
- Item quantity sort in player inventory.

### Changed

- Bats move slower and use a simple proportional controller to maintain altitude.
- Bats now have less health.
- Climbing no longer requires having 10 energy.
- Castles will now be placed close to towns.
- Sword skill tree overhaul.
- Rescaling of images for the UI is now done when sampling from them on the GPU.
  Improvements are particularly noticeable when opening the map screen
  (which involves rescaling a few large images) and also when using the voxel minimap view
  (where a medium size image is updated often).
- Towns now have a variety of sizes.
- The game now starts in fullscreen by default.
- Default audio volume should be less likely to destroy ear drums.
- Creatures flee less quickly when low on health.
- All `/build_area_*` commands have been renamed to `/area_*`, and you will have to pass an additional area type.
- Collision damage can now be applied in horizontal axes, in addition to the vertical axis.
- Items will vanish after 5 minutes to minimise performance problems.
- The language identifiers used by the i18n translation system have been converted to IETF BCP 47 (RFC 5646) language tags.
- Improved particle performance for lava and leaves.
- The wander-radius of entities can be defined in their .ron config now.
- Dwarven-Mine themed dungeon.
- Multiple item types can be dropped from enemies and chests now.
- Readable signs.
- Plugins now target wasm32-unknown-wasi and all wasm cfgs are gone.
- Slightly reduced quantities of ingredients needed to craft cooked foods.
- Improved and cleaned loot tables for T1 and T2 dungeons as well as large cave monsters. Good bye, Bowls and Stones!
- Added coastal towns.

### Removed

- Plugins can no longer prevent users from logging in.

### Fixed

- Doors.
- Debug hitboxes now scale with the `Scale` component.
- Potion quaffing no longer makes characters practically immortal.
- Stat diff now displays correctly for armor.
- Lamps, embers and campfires use glowing indices.
- Non-potion drinks no longer heal as much as potions.
- Added SFX to the new sword abilities.
- Fixed various issues with showing the correct text hint for interactable blocks.
- Intert entities like arrows no longer obstruct interacting with nearby entities/blocks.
- Underwater fall damage.
- The scale component now behaves properly.
- Multiple model support for dropped items (orichalcum armor).
- Made rtsim monsters not go into too deep water, and certainly not outside the map.
- Fixed bug where NPCs would be dismounted from vehicles if loaded/unloaded in a certain order.
- Fixed a slow leak on the server where UID -> Entity mappings weren't cleaned up.
- Clients going back into the character screen now properly have their old entity cleaned up on other clients.

## [0.14.0] - 2023-01-07

### Added

- Setting for disabling flashing lights.
- Spectate mode for moderators.
- Currently playing music track and artist now shows in the debug menu.
- Added a setting to influence the gap between music track plays.
- Added a Craft All button.
- Server: Vacuum database on startup.
- SeaChapel, Greek/Latin inspired dungeon for ocean biome coasts.
- Entity view distance setting added (shown in graphics and network tabs).
  This setting controls the distance at which entities are synced to the client
  and which entities are displayed in.
  This is clamped to be no more than the current overall view distance setting.
- View distance settings that are lowered by the server limit (or other factors)
  now display an extra ghost slider cursor when set above the limit
  (instead of snapping back to the limit).
  Limits on the view distance by the server no longer affect the settings saved on the client.
- HQX upscaling shader for people playing on low internal resolutions.
- Pets can now be traded with.
- Crafting recipe for black lantern.
- Added redwood and dead trees.
- Water will now move according to its apparent flow direction.
- Added screen-space reflection and refraction shaders.
- Added reflection quality setting.
- UI: Added a poise indicator to the player's status bars.
- FxUpscale AA mode for higher quality graphics at reduced internal resolutions.
- Graphics presets.
- Sword.
- Doors now animate opening when entities are near them.
- Musical instruments can now be crafted, looted and played.
- NPCs now move to their target's last known position.
- Experience bar below the hotbar.
- Bridges.
- Tool for exporting PNG images of all in-game models (`cargo img-export`).
- Calendar event soundtracks.

### Changed

- Use Fluent for translations.
- First tab on Login screen triggers username focus.
- Certain NPCs will now attack when alone with victim.
- `/kill_npcs` no longer leaves drops behind and also has bug causing it to not destroy entities.
- Default present mode changed to FIFO (also known as 'Vsync capped').
- Old "Entity View Distance" setting renamed to "Entity Detail Distance"
  (since this controls the distance at which lower detail models are used for entities).
- Present mode options renamed for clarity: FIFO -> 'Vsync capped', Mailbox -> 'Vsync uncapped',
  Immediate -> 'Vsync off'.
- Item pickup UI now displays items that members of your group pick up.
- Improved shiny water shaders.
- Tweaked armor stats.
- Move bag icon to skill bar.
- Improved inventory sorting by Category.

### Fixed

- Fixed NPCs not handling interactions while fighting (especially merchants in trade).
- Fixed bug where you would still be burning after dying in lava.
- Workaround for rayon bug that caused lag spikes in slow jobs.
- Fixed crash due to zooming out very far.
- Client properly knows trade was cancelled when exiting to the character screen
  (and no longer tries to display the trade window when rejoining).
- Cancel trades for an entity when it is deleted
  (note this doesn't effect trades between players since their entities are not removed).
- Fixed bug where the view distance selection was not immediately applied to entity
  syncing when first joining a server and when changing the view distance
  (previously this required moving to a new chunk for the initial setting or
  subsequent change to apply).
- Moderators and admins are no longer blocked from logging in when there are too many players.
- FXAA now behaves correctly at non-1.0x internal resolutions.
- Pets no longer aggro on pet owners after being healed.
- Pets no longer lose their intrinsic weapons/armour when loaded on login.
- Fixed NPCs using `/say` instead of `/tell`.
- Camera jittering in third person has been significantly reduced.
- Many water shader issues have been fixed.
- Flee if attacked even if attacker is not close.
- `/time` command will never rewind time, only advance it to not break rtsim.

## [0.13.0] - 2022-07-23

### Added

- Chat commands to mute and unmute players.
- Waypoints saved between sessions and shared with group members.
- New rocks.
- Weapon trails.
- Hostile agent will now abort pursuing their target based on multiple metrics.
- Admin command to reload all chunks on the server.
- Furniture and waypoints in site2 towns.
- Text input for trading.
- Themed Site CliffTown, Hoodoo/Arabic inspired stone structures inhabited by mountaineer NPCs.
- NPCs now have rudimentary personalities.
- Added Belarusian translation.
- Add FOV check for agents scanning for targets they are hostile to.
- Implemented an LoD system for objects, making trees visible far beyond the view distance.
- Add stealth stat on Bag UI.
- Water caves.
- Modular weapons.
- Added Thai translation.
- Skiing and ice skating.
- Added loot ownership for NPC drops.
- Bamboo collectibles now spawn near rivers.
- Chest sprites can longer be exploded.
- Smoke varies by temperature, humidity, time of day and house.
- Added loot ownership for drops from mining.
- Added an option for experience number accumulation.
- Added an option for damage number rounding (when greater than or equal to 1.0).
- Added sliders for incoming/non-incoming damage accumulation duration.
- New ambience sounds.
- Slider for ambience volume.
- Weather generated on server is sent to clients, and seen on clients as rain/clouds.
- Updated Brazilian Portuguese Translation.
- Lightning storms.
- More varied ambient birdcalls.
- Cave biomes.
- Updated the Polish translation.

### Changed

- Improved site placement.
- [Server] Kick clients who send messages on the wrong stream.
- Reworked Merchant trade price calculation. Merchants offer more wares.
- Enable new giant trees, changed what entities spawn at them.
- Stealth is now shown as a percentage in Stats Diary UI.
- Stealth effects from sneaking and armor are evaluated independently. Armor now has effects even when not sneaking.
- Zoom-in effect when aiming bow is now optional.
- Non-Humanoid NPCs now pick up consumables when less than full health and use them to heal up.
- Changed module component modifier costs to the following scheme, based on base material: 1 -> 2 -> 5 -> 10 -> 15 -> 25.
- Damage from the same source dealt in the same tick will now be grouped up.
- Critical hits are now shown differently in the damage numbers.
- Fall damage and some (extra) buffs/debuffs now show up in the damage numbers.
- Optimized sprite processing decreasing the startup time of voxygen
  (and long freezes when trying to enter the world when this hasn't finished).
- Metadata added to music files. Listen to the soundtrack more easily!
- Overhauled caves: they're now a multi-layer network spanning the entire world.

### Removed

- Removed the options for single and cumulated damage.

### Fixed

- Fixed bug that would sometimes cause taking a screenshot to panic because a buffer was mapped at the wrong time.
- Players can no longer push waypoints around.
- Sites will now also be placed near the edge of the map.
- Fix a bug causing NPCs to jitter on interaction and randomly run away.
- Harvester boss arenas should be more accessible and easier to exit.
- Fix agents not idling.
- Fixed an error where `{amount} Exp` floater did not use existing localizations.
- Fix villagers seeing cultists and familiar enemies through objects.
- Menacing agents are now less spammy with their menacing messages.
- Fixed the title screen FPS cap not applying when the background FPS limit was set higher than 60 FPS.
- Fixed an issue where the hurt animation would "jump" whenever you lost/gained health.
- Fixed a bug where multiple damage sources in the same tick would show up as a singular attack.
- Fixed an issue where, if the same amount of healing and damage was received in the same tick, nothing would be shown.
- UI SFX now play from UI instead of from camera (allowing stereo SFX).
- Most SFX now correctly play when camera is underwater.
- All sounds now stop upon quitting to main menu.
- Combat music now loops and ends properly.
- Modular weapons now have a selling price.
- Closing a subwindow now only regrabs the cursor if no other subwindow requires it.

## [0.12.0] - 2022-02-19

### Added

- Added a setting to always show health and energy bars.
- Added a crafting station icon to the crafting menu sidebar for items that could be crafted at a crafting station.
- Added a setting to disable the hotkey hints.
- Added a credits screen in the main menu which shows attributions for assets.
- Shrubs, a system for spawning smaller tree-like plants into the world.
- Waterfalls.
- Sailing boat (currently requires spawning in).
- Added a filter search function for crafting menu, use `input:______` to search for recipe inputs.
- Added Catalan (Catalonia) language translation.
- Sneaking with weapons drawn.
- Stealth stat values on (some) armors.
- All new dismantling interface found at your nearest dismantling station.
- Wearable headgear, including hood, crown, bandanas.
- Bomb sprites (can be exploded with arrows or other explosions).
- Campfire waypoints in towns.
- Arbitrary volume entities.
- New outfit for merchants.
- Nightly Linux Aarch64 builds are now produced (distribution via airshipper will follow soon).
- Worldgen wildlife density modifier in features.ron.
- Rivers now make ambient sounds (again).
- Added a setting to see own speech bubbles.
- Added an option to allow players to remove key bindings.
- Piercing damage now ignores an amount of protection equal to damage value.
- Slashing damage now reduces target's energy by an amount equal to damage dealt to target post-mitigation.
- Crushing damage now does poise damage to a target equal to the amount mitigated by armor.
- UI to select abilities and assign to hotbar.
- Position of abilities on hotbar is now persisted through the server.
- Interaction hints now appear for sprites and entities.
- Players can now mount and ride pets.
- Experimental shaders, that can be enabled in Voxygen's settings (see the book for more information).
- Key binding customization to set waypoint on Map.
- Added arthropods.
- A 'point light glow' effect, making lanterns and other point lights more visually pronounced.
- Generate random name for site2 sites.
- Shader dithering to remove banding from scenes with large colour gradients.
- Convert giant trees to site2.
- Add new upgraded travelers.
- Wall running.

### Changed

- Made dungeon tiers 3, 4, and 5 more common.
- Put date at the beginning of the log file instead of the end to allow MIME type recognition.
- Tweaked CR and experience calculation formula.
- Sprite spawn rates.
- The Interact button can be used on campfires to sit.
- Made map icons fade out when near the edge of the map display.
- Roughly doubled the speed of entity vs terrain physics checks.
- Updated client facing error messages to be localizable strings.
- Nerfed some skill values.
- Tweaked critical chance of legendary weapons.
- Agents using fireball projectiles aim at the feet instead of the eyes.
- Explosions can now have a nonzero minimum falloff.
- EXP on kill is now shared based on damage contribution.
- Dungeons have somewhat proper scaling. The higher the dungeon the harder it gets, Cultist staying unchanged while Mino is now at its level.
- Parallelized entity sync system on the server.
- Item color backgrounds are now lighter.
- All items that used the PNG file format now have a VOX file instead.
- Yeti loot table modified.
- Phoenix feathers are now Legendary quality.
- Green/Red lantern now shine their respective color instead of the default lantern color.
- Poise damage dealt to a target that is in a stunned state is now converted to health damage at an efficiency dependent on the severity of the stunned state.
- You are now immune to poise damage for 1 second after leaving a stunned state.
- Removed or reduced poise damage from most abilities.
- Made the hotbar link to items by item definition id and component composition instead of specific inventory slots.
- Made loot boxes drop items instead of doing nothing in order to loot forcing.
- Refactored agent code file structure.
- Changed the way light strength is rendered by moving processing from shader code (GPU) to CPU code.
- Bumped tracing-subscriber to resolve [RUSTSEC-2022-0006](https://rustsec.org/advisories/RUSTSEC-2022-0006).
- Made `/home` command a mod+ exclusive.
- Friendly creatures will now defend each other.
- Creatures will now defend their pets.
- [WorldGen] Change path colors.
- Render item drops instead of placeholder textures.
- Arthropods are rebalanced.
- Slight hat item rebalance (hats are more specialized and befitting of their rarity rank).
- Harvester boss buffed in stats.

### Removed

- Removed unused PNG files.
- Removed bomb_pile.

### Fixed

- The menu map now properly handles dragging the map, zooming, and setting the waypoint when hovering icons.
- Falling through an airship in flight should no longer be possible (although many issues with airship physics remain).
- Avoided black hexagons when bloom is enabled by suppressing NaN/Inf pixels during the first bloom blur pass.
- Many know water generation problems.
- Trading over long distances using ghost characters or client-side exploits is no longer possible.
- Merchant cost percentages displayed as floored, whole numbers.
- Bodies of water no longer contain black chunks on the voxel minimap.
- Agents can flee once again, and more appropriately.
- Items in hotbar no longer change when sorting inventory.
- Lantern color changes when swapping lanterns.
- NPCs no longer wander off cliffs.
- Guards will defend villagers instead of simply threatening the attacker.
- Seafaring ships no longer spawn on dry land.

## [0.11.0] - 2021-09-11

### Added

- Added a skill tree for mining, which gains XP from mining ores and gems.
- Added debug line info to release builds, enhancing the usefulness of panic backtraces.
- NPCs and animals can now make sounds in response to certain events.
- Players can press the `H` key to greet others.
- Ability to toggle chat visibility.
- Added gem rings with various stat improvements.
- Animations for using consumables.
- New danari character customizations.
- Bald hairstyles for humans and danari.
- AI for sceptre wielders and sceptre cultists in tier 5 dungeons.
- HUD debug info now displays current biome and site.
- Quotes and escape codes can be used in command arguments.
- Toggle chat with a shortcut (default is F5).
- Pets are now saved on logout 🐕 🦎 🐼.
- Dual-wielded, one-handed swords as starting weapons (will be replaced by daggers in the future!).
- Healing sceptre crafting recipe.
- NPCs can now warn players before engaging in combat.
- Custom error message when a supported graphics backend can not be found.
- Add server setting with PvE/PvP switch.
- Can now tilt glider while only wielding it.
- Experimental terrain persistence (see server documentation).
- Add GPU filtering using WGPU_ADAPTER environment variable.
- Explosions no longer change block colours within safe zones.
- The 'spot' system, which generates smaller site-like structures and scenarios.
- Chestnut and cedar tree varieties.
- Shooting sprites, such as apples and hives, can knock them out of trees.
- Sprite pickup animations.
- Add VELOREN_ASSETS_OVERRIDE variable for specifying folder to partially override assets.
- Cultist raiders.
- Bloom Slider.

### Changed

- Entity-entity pushback is no longer applied in forced movement states like rolling and leaping.
- Updated audio library (rodio 0.13 -> 0.14).
- Improve entity-terrain physics performance by reducing the number of voxel lookups.
- Clay Golem uses shockwave only after specific fraction of health and other difficulty adjustments.
- Made strafing slightly slower.
- Food now has limited regeneration strength but longer duration.
- Harvester boss now has new abilities and AI.
- Death particles and SFX.
- Default key bindings were made more consistent.
- Adjusted Yeti difficulty.
- Now most of the food gives Saturation in the process of eating.
- Mushroom Curry gives long-lasting Regeneration buff.
- Trades now consider if items can stack in full inventories.
- The types of animals that can be tamed as pets are now limited to certain species, pending further balancing of pets.
- Made server-cli admin add/remove command use positional arguments again.
- Usage of "stamina" replaced with "energy".
- Glider dimensions now depend on character height.
- Glider dimensions somewhat increased overall.
- Dungeon difficulty level starts at 1 instead of 0.
- The radius of the safe zone around the starting town has been doubled.
- NPCs can sometimes drop no loot at all.

### Removed

- Enemies no longer spawn in dungeon boss room.
- Melee critical hit no longer applies after reduction by armour.
- Enemies no more spawn in dungeon boss room.
- Melee critical hit no more applies after reduction by armour.
- Removed Healing Sceptre as a starting weapon as it is considered an advanced weapon.
- The ability to pickup sprites through walls.

### Fixed

- Crafting Stations aren't explosive anymore.
- Cases where no audio output could be produced before.
- Significantly improved the performance of playing sound effects.
- Dismantle and Material crafting tabs don't have duplicated recipes.
- Campfires now despawn when underwater.
- Players no longer spawn underground if their waypoint is underground.
- Map will now zoom around the cursor's position and drag correctly.
- No more jittering while running down slopes with the glider out.
- Axe normal attack rewards energy without skill points.
- Gliders no longer suffer from unreasonable amounts of induced drag.
- Camera is now clipping a lot less.

## [0.10.0] - 2021-06-12

### Added

- New Skills for Climbing: Climbing Speed and Climbing Cost.
- Pickaxes (can be used to collect gems and mine weak rock).
- You can now jump out of rolls for a slight jump boost.
- Dungeons now have multiple kinds of stairs.
- Trades now display item prices in tooltips.
- Admin designated build areas.
- Indicator text to collectable terrain sprites.
- You can now auto-request exact change by ctrl-clicking in a trade, and can quick-add individual items with shift-click.
- Buy and sell prices in tooltips when trading with a merchant now have colors.
- Attacks now emit sound effects from the target on hit.
- Crafting menu tabs.
- Auto camera setting, making the game easier to play with one hand.
- Topographic map option.
- Search bars for social and crafting window.
- RTsim travellers now follow paths between towns.
- "Poise" renamed to "Stun resilience".
- Stun resilience stat display.
- Villagers and guards now spawn with potions, and know how to use them.
- Combat music in dungeons when within range of enemies.
- New `/kit` command to place a set of items into your inventory.
- Added `--sql-log-mode` profile/trace parameter to veloren-server-cli.
- Added `/disconnect_all_players` admin command.
- Added `disconnectall` CLI command.
- One handed weapons can now be used and found in the world.
- Players can now opt-in to server-authoritative physics in gameplay settings.
- Added `/server_physics` admin command.
- Sort inventory button.
- Option to change the master volume when window is unfocused.
- Crafting stations in towns.
- Option to change the master volume when window is unfocused.
- Entities now have mass.
- Entities now have density.
- Buoyancy is calculated from the difference in density between an entity and surrounding fluid.
- Drag is now calculated based on physical properties.
- Terrain chunks are now deflate-compressed when sent over the network.
- Missing translations can be displayed in English.
- New large birds NPCs.
- Day period dependant wildlife spawns.
- You can now block and parry with melee weapons.
- Lift is now calculated for gliders based on dimensions (currently same for all).
- Specific music tracks can now play exclusively in towns.
- Custom map markers can be placed now.
- Fundamentals/prototype for wiring system.
- Mountain peak and lake markers on the map.
- There's now a checkbox in the graphics tab to opt-in to receiving lossy compressed terrain colors.
- `/buff` command which allows you to cast a buff on player.
- Warn the user with an animated red text in the second phase of a trade in which a party is offering nothing.
- `/skill_preset` command which allows you to apply skill presets.
- Added timed bans and ban history.
- Added non-admin moderators with limit privileges and updated the security model to reflect this.
- Added a minimap mode that visualizes terrain within a chunk.
- Chat tabs.
- NPCs now hear certain sounds.
- Renamed "animal trainers" to "beastmasters" and gave them their own set of armor to wear.
- ChargedRanged attacks (such as some bow attacks) use an FOV zoom effect to indicate charge.
- Add chest to each dungeon with unique loot.
- Added a new option in the graphics menu to enable GPU timing (not always supported). The timing values can be viewed in the HUD debug info (F3) and will be saved as chrome trace files in the working directory when taking a screenshot.
- Added new Present Mode option in the graphics menu. Selecting FIFO (i.e. vsync) or Mailbox can be used to eliminate screen tearing.
- Quality color indicators next to recipe names in crafting menu.
- New cave visuals: Ridges, pits, new sprites, colors.
- Veins in caves to dig through to uncover ore.
- Armor material system with 6 armor sets each in hide, mail and cloth categories.
- New armor stats including max energy, energy reward, critical hit damage.
- Meat drops from animals.
- New ores, plants and hides to be looted from the world and processed into craft ingredients.
- Added more crafting stations, loom, spinning wheel, tanning rack, forge.

### Changed

- Admins can now grant normal players plots to place blocks within.
- Diamonds are now much more than twice as expensive as twigs.
- Permission to build is no longer tied to being an admin.
- Separated character randomization buttons into appearance and name.
- Reworked mindflayer to have unique attacks.
- Glowing remains are now `Armor` instead of `Ingredients`.
- Generated a new world map.
- Overhauled clouds for more verticality and performance.
- New tooltip for items with stats comparison.
- Improved bow feedback, added arrow particles.
- Retired most sceptres and staves.
- Loot tables can now recursively reference loot tables.
- "max_sfx_channels" default now set to 30.
- Merchants now have stacks of stackable items instead of just one per slot.
- Bag tooltips only show slots now.
- Removed infinite armour values from most admin items.
- Item tooltips during trades will now inform the user of what ctrl-click and shift-click do.
- International keyboards can now display more key names on Linux and Windows instead of `Unknown`.
- There is now a brief period after a character leaves the world where they cannot rejoin until their data is saved.
- Certain uses of client-authoritative physics now subject the player to server-authoritative physics.
- Dodge roll iframes and staff explosion are now unlocked by default, with points refunded for existing characters.
- Dash melee now stops after hitting something. Infinite dash also now replaced with dash through.
- Collisions, knockbacks, jumping and drag are now physical forces applied to the entity's body mass.
- Turning rate has been made more consistent across angles.
- Gravity has been lowered so that physics can work more reasonably.
- Jump has been decreased in height but extended in length as a result of the new gravity.
- Fall damage has been adjusted with the new gravity in mind.
- Projectiles now generally have a different arc because they no longer have their own gravity modifier.
- Increased agent system target search efficiency speeding up the server.
- Added more parallelization to terrain serialization and removed extra cloning speeding up the server.
- Energy now recharges while gliding.
- Debug Kit is split to "admin_cosmetics" and "debug".
- Potion Kit is renamed to "consumables" and gives potions and mushroom curry.
- Cultist Kit gives cape, rings and necklace in addition to armour and weapons.
- Reworked minotaur to have unique attacks.
- Wiring is now Turing complete.
- Better active/inactive master sound slider logic.
- Cultist Husk no longer drops weapons and armor.
- Animal Trainers now spawn in tier-5 dungeon and not in tier-3.
- Reworked clay golem to have unique attacks.
- Merchants now use `/tell` instead of `/say` to communicate prices.
- Entities catch on fire if they stand too close to campfires.
- Water extinguishes entities on fire.
- Item pickups are shown in separate window and inventory-full shows above item.
- Reworked bow.
- Switched to the `wgpu` graphics library giving us support for vulkan, dx12, metal, and dx11 (support for opengl is lost for the moment). This improves the graphics performance for many users.
- Reworked sprite rendering to vastly reduce the CPU work. Large sprite view distances are now much more performant.
- Optimized rendering of quads (most of the graphics in the game) using an index buffer, decreasing the number of vertices that need to be processed by 33%.
- Moved the rest of screenshot work into the background. Screenshotting no longer induces large pauses.
- Reworked tidal warrior to have unique attacks.
- Reworked yeti to have unique attacks.
- Widened recipe name list in crafting menu.
- Reworked animal loot tables.
- NPC hitboxes better fit their model.

### Removed

- Removed the `/debug` command. Use `/kit debug` instead.
- Gravity component has been removed.
- In-air movement has been removed.
- Energy cost of deploying the glider has been removed.
- Removed steel and cultist loot tables.

### Fixed

- Server kicks old client when a user is trying to log in again (often the case when a user's original connection gets dropped).
- Added a raycast check to beams to prevent their effect applying through walls.
- Flying agents raycast more angles to check for obstacles.
- Mouse Cursor now locks to the center of the screen when menu is not open.
- Social window no longer moves when group is open.
- Combat rating no longer takes buffs into account.
- Minimap icons are now displayed in both map modes.
- Server now denies any running trades when a user exits to the character selection screen.
- SFX volume changes now also change the ambient sounds volume.
- Staff fire shockwave ability no longer has an unlimited vertical range.
- Skill bar buttons correctly account for skill points when checking if player has enough stamina for the ability.
- Burning Debuff icon is now displayed correctly.
- Villagers in safe zones no longer spam messages upon seeing an enemy.
- Wolf AI will no longer circle into walls and will instead use the power of raycasts to stop early.
- Squirrels are no longer immune to arrows at some angles.
- `/spawn` command's auto-complete now works for species names.
- Mindflayer AI now correctly summons husks at certain HP thresholds.
- Far away NPCs respond to being damaged by a projectile.
- Fixed terrain clipping with glider.
- Fixed an issue where prices weren't properly making their way from econsim to the actual trade values.
- Fixed entities with voxel colliders being off by one physics tick for collision.
- Airships no longer oscillate dramatically into the sky due to mistaking velocity for acceleration.
- The login and character selection screens no longer cause high GPU usage when the framerate limit is set to Unlimited.
- Deadwood will now attack targets who are at different elevations than itself.

## [0.9.0] - 2021-03-20

### Added

- Plugin can now retrieve data from ECS.
- Added chat commands for inviting, kicking, leaving, and promoting in groups.
- Aura system.
- Campfire resting heal.
- Initial support for game plugins, both server-side and client-side.
- Reflective LoD water.
- Map indicators for group members.
- Hot-reloading for i18n, sounds, loot lotteries, and more.
- Initial support for alternate style keyboards.
- Flying birds travel the world.
- Plugin system now based on Wasmer 1.0.0.
- Added 4x Bag loadout slots, used for upgrading inventory space.
- Added an additional Ring loadout slot.
- The inventory can now be expanded to fill the whole window.
- Added `/dropall` admin command (drops all inventory items on the ground).
- Skill trees.
- Lactose tolerant golems.
- 6 different gems. (Topaz, Amethyst, Sapphire, Emerald, Ruby and Diamond).
- Poise system.
- Snow particles.
- Basic NPC interaction.
- Lights in dungeons.
- Trading system (bound to the `R` key by default, currently only works with players).
- Support for dual wielding (not accessible as animations still needed).
- Support for modular weapons.
- Saturation buff (healing from food) now queues.
- Coral reefs, kelp forests, and seagrass.
- Talk animation.
- New bosses in 5 lower dungeons.
- New enemies in 5 lower dungeons.
- Added on join event in plugins.
- Item stacking and splitting.
- Procedural trees (currently only oaks and pines are procedural).
- Cliffs on steep slopes.
- Giant tree sites.
- Reset button for graphics settings.
- Gave weapons critical strike {chance, multiplier} stats.
- A system to add glow and reflection effects to figures (i.e: characters, armour, weapons, etc.).
- Merchants will trade wares with players.
- Airships that can be mounted and flown, and also walked on (`/airship` admin command).
- RtSim airships that fly between towns.

### Changed

- Doubled range of ScaleMode slider when set to Custom.
- Glider can now be deployed mid-air at the cost of some stamina based on fall speed.
- Translations are now folders with multiple files instead of a huge single file.
- Default inventory slots reduced to 18 - existing characters given 3x 6-slot bags as compensation.
- Protection rating was moved to the top left of the loadout view.
- Changed camera smoothing to be off by default.
- Footstep SFX is now dependant on distance moved, not time since last play.
- Adjusted most NPCs hitboxes to better fit their models.
- Changed crafting recipes involving shiny gems to use diamonds instead.
- Cave scatter now includes all 6 gems.
- Adjusted Stonework Defender loot table to remove mindflayer drops (bag, staff, glider).
- Made humanoid NPCs use gliders (if equipped) when falling.
- Changed default controller key bindings.
- Improved network efficiency by ≈ factor 10 by using `tokio`.
- Added item tooltips to trade window.
- "Quest" given to new players converted to being a short tutorial.
- Items can be requested from the counterparty's inventory during trade.
- Savanna grasses restricted to savanna, cacti to desert.
- Fireworks recursively shoot more fireworks.
- Improved static light rendering and illumination.
- Improved the tree spawning model to allow for overlapping forests.
- Changed sunlight (and, in general, static light) propagation through blocks to allow for more material properties.
- Overhauled the sceptre.
- Make the `/time` command relative to the current day.
- Spatial partitioning via a grid for entity versus entity collisions was added which can more than halve the total tick time at higher entity counts (> ~1000).
- Improved efficiency of entity versus terrain collisions (they now take less than half the time).
- The loading screen will now display random animations.

### Removed

- SSAAx4 option.
- The Stats button and associated screen were removed.
- Levels.
- Shiny Gems (replaced with diamonds).

### Fixed

- Fixed a bug that would cause a server crash when a player levelled up or fired
  a projectile in very specific circumstances.
- Fixed a bug where buff/debuff UI elements would flicker when you had more than
  one of them active at the same time.
- Made zooming work on Wayland.
- Fixed AI behavior so only humanoids will attempt to roll.
- Fixed missing GameInputs (sneak, swimup, swimdown) in controller mapping.
- Fixed missing controller actions (dance and crafting).
- Fixed a bug where the stairs to the boss floor in dungeons would sometimes not spawn.
- Fixed waypoints being placed underwater.
- Objects and golems are not affected by bleed debuff anymore.
- Fixed RtSim entity memory loss.
- Mandated that merchants not wander away during a trade.
- Fixed the villager conception of evil by encouraging them to react violently to characters wearing cultist gear.

## [0.8.0] - 2020-11-28

### Added

- New level of detail feature, letting you see all the world's terrain at any view distance.
- Point and directional lights now cast realistic shadows, using shadow mapping.
- Added leaf and chimney particles.
- Some more combat sound effects.
- Beehives and bees.
- Fireflies.
- Fullscreen modes now show two options (exclusive and borderless).
- Added banlist and `/ban`, `/unban`, and `/kick` commands for admins.
- A new dungeon boss (venture there and discover it yourself).
- Adaptive stride setup for more dynamic run behavior.
- Theropod body.
- Several new animals.
- Item quality indicators.
- Added a jump/burst attack for the bow to the skill bar.
- Gave the axe a third attack.
- A new secondary charged melee attack for the hammer.
- Added Dutch translations.
- Buff system.
- Sneaking lets you be closer to enemies without being detected.
- Flight.
- Roll dodges melee attacks, and reduces the height of your hitbox.
- Persistent waypoints (start from the last camp fire you visited).
- NPCs use all three weapon skills in combat.
- Speed stat to weapons which affects weapon attack speed.
- Saving of the last selected character in the character selection screen.
- Auto-selecting the newly created character.
- Deselecting when the selected character is deleted.
- Upscaling support.
- Added "Persist Combo from Combo Melee State" when rolling mid-combo.
- You can no longer spam hammer and bow special when stamina is 0.
- Biome and site specific music system.
- Ambient SFX emitted from terrain blocks.
- Campfire SFX.
- Wind SFX system.
- Added Norwegian language.
- Roll can now interrupt attacks.
- Birch forests.
- Willow forests.
- More significant temperature variation across the world.
- Initial implementation of real-time world simulation.
- Travellers that explore the world.
- HDR rendering.
- Map site icons.
- Map panning.
- Innumerable minor improvements to world generation.
- Variable dungeon difficulty.
- Aurora Borealis (localised entirely within the kitchen).
- Block-based voxel lighting.
- Animals now have customized attacks and AI.

### Changed

- The world map has been refactored to support arbitrary sizes and compute horizon maps.
- Veloren's lighting has been completely overhauled.
- The graphics options were made much more flexible and configurable.
- Many shader optimizations.
- Voxel model creation was switched to use greedy meshing, improving performance.
- Animation and terrain math were switched to use SIMD where possible, improving performance.
- The way we cache glyphs was refactored, fixed, and optimized.
- Colors for models and figures were adjusted to account for the saturation hack.
- Overhauled world colours.
- Improved projectile physics.
- Improved overhead aiming.
- Improved first person aiming.
- Figure meshing no longer blocks the main thread.
- Overhauled persistence layer including no longer storing serialized JSON items in the database.
- Overhauled representation of blocks to permit fluid and sprite coexistence.
- Overhauled sword.
- Reworked healing sceptre.
- Split out the sections of the server settings that can be edited and saved by the server.
- Revamped structure of where settings, logs, and game saves are stored so that almost everything is in one place.
- Moved hammer leap attack to skill bar.
- Reworked fire staff.
- Overhauled cloud shaders to add mist, light attenuation, an approximation of rayleigh scattering, etc.
- Allowed collecting nearby blocks without aiming at them.
- Made voxygen wait until singleplayer server is initialized before attempting to connect, removing the chance for it to give up on connecting if the server takes a while to start.
- Log where userdata folder is located.
- Switched to a Whittaker map for better tree spawning patterns.
- Switched to procedural snow cover on trees.
- Significantly improved terrain generation performance.
- Significantly stabilized the game clock, to produce more "constant" TPS.
- Transitioned main menu and character selection screen to a using iced for the UI (fixes paste key binding on macOS, removes password field limits, adds tabbing between input fields in the main menu, adds language selection in the main menu).
- Made settings less likely to reset when the format changes.
- Adjusted some key bindings.
- Consumables can now trigger multiple effects and buffs.
- Overhauled overworld spawns depending on chunk attributes.
- Improved cloud and water shader quality.

### Removed

- MSAA has been removed due to incompatibility with greedy meshing.
- Removed a saturation hack that led to colors being improperly displayed.

### Fixed

- Fixed a bug where leaving the Settings menu by pressing the `N` key in single player kept the game paused.
- Fixed a bug where the closest item would be picked up instead of a selected item.
- Fixed a bug where camera zoom in and zoom out distance didn't match.
- Fixed a bug where a nearby item would also be collected when collecting collectible blocks.
- Fixed a bug where firing fast projectile at a downwards angle caused them to veer off at a higher angle.
- Fixed a bug where UI scale in the login menu was not updated when changed in-game.
- Fixed a bug which caused campfires and other stuff to duplicate.
- Significantly improved water movement AI to stop entities getting stuck.
- Prevented entities, sprites and particles being lit when not visible to the sun.

## [0.7.0] - 2020-08-15

### Added

- Display item name over loot/dropped items.
- Added Lottery system for loot.
- Added context-sensitive crosshair.
- Announce alias changes to all clients.
- Dance animation.
- Speech bubbles appear when nearby players talk.
- NPCs call for help when attacked.
- Eyebrows and shapes can now be selected.
- Character name and level information to chat, social tab and `/players` command.
- Added inventory, armour and weapon saving.
- Show where screenshots are saved in the chat.
- Added basic auto walk.
- Added weapon/attack sound effects.
- M2 attack for bow.
- Hotbar persistence.
- Alpha version Disclaimer.
- Server whitelist.
- Optional server-side maximum view distance.
- MOTD on login.
- Added group chat `/join_group` `/group`.
- Added faction chat `/join_faction` `/faction`.
- Added regional, local, and global chat (`/region`, `/say`, and `/world`, respectively).
- Added command shortcuts for each of the above chat modes (`/g`, `/f`, `/r`, `/s`, and `/w`, respectively and `/t` for `/tell`).
- Ability to wield 2 × 1h weapons and shields (Note: 1h weapons & shields are not currently available, see [!1095](https://gitlab.com/veloren/veloren/-/merge_requests/1095) for more info).
- Zoomable Map.
- M2 attack for hammer.
- Spawnable training dummies.
- New quadruped_low body for reptile-likes.
- Added new animals.
- Better pathfinding.
- Bombs.
- Training dummy items.
- Added spin attack for axe.
- Creature specific stats.
- Minimap compass.
- Initial crafting system implementation.
- Protection stat to armor that reduces incoming damage.
- Loading-Screen tips.
- Feeding animation for some animals.
- Power stat to weapons which affects weapon damage.
- Add detection of entities under the cursor.
- Functional group-system with experience-sharing and disabled damage to group members.
- Some Campfire, fireball & bomb; particle, light & sound effects.
- Added firework recipe.
- Added setting to change resolution.
- Rare (unfinished) castles.
- Caves with monsters and treasure.
- Furniture and decals in towns.

### Changed

- Improved camera aiming.
- Made civsim, sites, etc. deterministic from the same seed.
- Improved animations by adding orientation variation.
- new tail bone for quad_small body.
- slim the game size through lossless asset optimization.
- Lanterns now stop glowing if you throw a lit one out of your inventory.
- Fixed a crash caused by certain audio devices on OSX.
- Bow animations now show held arrows.
- Fixed a bug where walk/run SFX played while a character rolled/dodged.
- Energy regen resets on last ability use instead of on wield.
- Fixed unable to use ability; Secondary and ability3 (fire rod) will now automatically wield.
- Gliding is now a toggle that can be triggered from the ground.
- Replaced `log` with `tracing` in all crates.
- Switch to a new network backend that will allow several improvements in the future.
- Connection screen fails after 4 minutes if it can't connect to the server instead of 80 minutes.
- Rebuilt quadruped_medium/quadruped_small animation and assets.
- Disabled destruction of most blocks by explosions.
- Disable damage to pets.
- Made pets healable.
- Rebalanced fire staff.
- Animals are more effective in combat.
- Pathfinding is much smoother and pets are cleverer.
- Animals run/turn at different speeds.
- Updated windowing library (winit 0.19 -> 0.22).
- Bow M2 is now a charged attack that scales the longer it's held.
- Fixed window resizing on Mac OS X.
- De-hardcoded many item variants.
- Tooltips avoid the mouse better and disappear when hovered.
- Improved social window functions and visuals.
- Changed agent behaviour to allow fleeing.
- Waypoints now spawn on dungeon staircases.

### Removed

- Wield requirement to swap loadout; fixes issue with unable swap loadout outside of combat.
- Disclaimer wall of text on first startup.

## [0.6.0] - 2020-05-16

### Added

- Added music system.
- Added zoomable and rotatable minimap.
- Added rotating orientation marker to main-map.
- Added daily Mac builds.
- Allow spawning individual pet species, not just generic body kinds.
- Configurable fonts.
- Configurable key bindings from the Controls menu.
- Translation status tracking.
- Added gamma setting.
- Added new orc hairstyles.
- Added SFX for wielding/unwielding weapons.
- Fixed NPCs attacking the player forever after killing them.
- Added SFX for collecting, dropping and using inventory items.
- New attack animation.
- Weapon control system.
- Game pauses when in single player and pause menu.
- Added authentication system (to play on the official server register on <https://account.veloren.net>).
- Added gamepad/controller support.
- Added player feedback when attempting to pickup an item with a full inventory.
- Added free look.
- Added Italian translation.
- Added Portuguese translation.
- Added Turkish translation.
- Added Traditional Chinese translation.
- Complete rewrite of the combat system into a state machine.
- Abilities like Dash and Triplestrike.
- Armor can now be equipped as items.
- Fireball explosions.
- Inventory supports stacking.
- Many new armors and weapons to find in chests.
- Fleshed out "attack" animation into alpha, beta and spin type attacks.
- Fleshed out range attack into charging and shooting animations for staff/bow.
- Customized attack animation for hammers and axes.
- Added German translation.
- Added a silhouette for players when they are occluded.
- Added transparency to the player when zooming in.
- Made armor and hotbar slots actually function.
- Added dragging and right-click to use functionality to inventory, armor & hotbar slots.
- Added capes, lanterns, tabards, rings, helmets & necklaces as wearable armor.
- 6 new music tracks.
- Added basic world and civilization simulation.
- Added overhauled towns.
- Added fields, crops and scarecrows.
- Added paths.
- Added bridges.
- Added procedural house generation.
- Added lampposts.
- Added NPCs that spawn in towns.
- Added simple dungeons.
- Added sub-voxel noise effect.
- Added waypoints next to dungeons.
- Made players spawn in towns.
- Added non-uniform block heights.
- Added `/sudo` command.
- Added a Level of Detail (LoD) system for terrain sprites and entities.
- Added owl, hyena, parrot, cockatrice, red dragon NPCs.
- Added dungeon entrances.
- Villagers tools and clothing.
- Cultists clothing.
- You can start the game by pressing the `Enter` key from the character selection menu.
- Added server-side character saving.
- Player now starts with a lantern. Equipping/unequipping a lantern has the same effect as the `/lantern` command.
- Added tab completion in chat for player names and chat commands.
- Added server persistence for character stats.
- Added a popup when setting your character's waypoint.
- Added dungeon arenas.
- Added dungeon bosses and rare boss loot.
- Added 2 sets of armour. One Steel and one Leather.

### Changed

- The `/give_item` command can now specify the amount of items. Syntax is now `/give_item <name> [num]`.
- Brighter/higher contrast main-map.
- Removed highlighting of non-collectible sprites.
- Fixed `/give_exp` ignoring player argument.
- Extend run SFX to small animals to prevent sneak attacks by geese.
- Decreased client-side latency of ServerEvent mediated effects (e.g. projectiles, inventory operations, etc).
- Started changing the visual theme of the UI.
- Merge of the bag and character-Screen.
- Merge of the map and quest log.
- Overhauled icon art.
- Asset cleanup to lower client-size.
- Rewrote the humanoid skeleton to be more ideal for attack animations.
- Arrows can no longer hurt their owners.
- Increased overall character scale.
- `/sudo player /tp` is short for `/sudo player /tp me`.
- The `/object` command can create any object in comp::object::Body.
- The `/help` command takes an optional argument. `/help /sudo` will show you information about only the sudo command.

## [0.5.0] - 2020-01-31

### Added

- Added new debug item.
- Bows give experience by projectiles having an owner.
- Allow cancelling chunk generation.
- Include licence in assets.
- Added dropping items.
- Added initial region system implementation.
- Added `/giveitem` command.
- Strip Linux executables.
- Added moon.
- Added clouds.
- Added tarpaulin coverage.
- Added ability to jump while underwater.
- Added proper SFX system.
- Added changelog.
- Added animated Map and Minimap position indicator.
- Added visuals to indicate strength compared to the player.
- Added Scrolling Combat Text (SCT) & Settings for it.
- Added a Death Screen and Hurt Screen.
- Added randomly selected Loading Screen background images.
- Added options to disable clouds and to use cheaper water rendering.
- Added client-side character saving.
- Added a localization system to provide multi-language support to voxygen.
- Added French language for Voxygen.
- Added rivers and lakes which follow realistic physical paths.
- Added a sophisticated erosion system for world generation which dramatically changes the world layout.
- Added tracking of sediment vs. bedrock, which is visually reflected in the world.
- Added map saving and loading for altitude and bedrock, with built in versioning for forwards compatibility.
- Added a default map, which is used to speed up starting single player.
- Added a 3D rendered map, which is also used by the server to send the map to the client.
- Added fullscreen and window size to settings so that they can be persisted.
- Added coverage based scaling for pixel art.
- 28 new mobs.
- Added waypoints.
- Added pathfinding to NPCs.
- Overhauled NPC AI.
- Pets now attack enemies and defend their owners.
- Added collars to tame wild animals.

### Changed

- Controls pane in settings window now shows actual configured keys.
- Fixed scroll wheel and roll keys on OS X.
- Fixed near and far view planes.
- Improvements to armor names.
- Animation fixes to line up with true positions.
- Proper message for command permission check failure.
- Improved meshing.
- Improved dusk.
- Improved movement and climbing.
- Improved water rendering and chunk render order.
- Moved computations to terrain fragment shaders.
- Fixed title music.
- Made rolling less violent when changing directions.
- Fixed single player crash.
- Improved error information in client and server.
- Store items as RON files.
- Updated download info in readme.
- Fixed cloud performance.
- Fixed region display name.
- Fixed the bow fire rate.
- Health bars now flash on critical health.
- Fixed ghosts when going back to character screen.
- Fixed not being able to unmount.
- Fixed non-humanoids being able to climb and glide.
- Made shadows and lights use interpolated positions.
- Changed "Create Character" button position.
- Made clouds bigger, more performant and prettier.
- Terrain meshing optimized further.
- Tree leaves no longer color blended.
- Actual character stats displayed in character window.
- Made significant changes to the noise functions used for world generation.
- Improved colors during world generation.
- Significantly reduced the use of warp during world generation.
- Parallelized and otherwise sped up significant parts of world generation.
- Various performance improvements to world generation.
- Nametags now a fixed size and shown in a limited range.
- Non-humanoid skeletons now utilize configs for hot-loading, and skeletal attributes.
- Names of NPCs spawned in the wild now include their species.

### Removed

- Remove heaptrack as it is now deprecated.
- Remove coin counter at the bottom of inventories.

## [0.4.0] - 2019-10-10

### Added

- Added adjustable FOV slider.
- Added the `/explosion` command.
- Added first person switch.
- Added single player server settings.
- Added admin check for commands.
- Started asset reloading system.
- Added SRGB conversion in shaders.
- Added `/adminify` to give temporary administrator privileges.

### Changed

- Collision and fall damage fixes.
- Switched to eventbus system.
- Improved seed generation, diffusion function.
- Switch to hashbrown in server/client.
- Improved colors and lighting.
- Replaced view distance culling with frustum culling.

## [0.3.0] - 2019-08-04

### Added

- Added enemies.
- Added player info to debug window.
- Added server info.
- Game settings persist after closing.
- Added caves.
- Added random NPC names.
- Added tree roots, houses, basic lights.
- Added XP and leveling.
- Added build mode.
- Character customization, multiple races.
- Inventories (WIP).
- Day/night, better shaders, voxel shadows.

### Changed

- Fixed attack delay.
- Fixed disclaimer to show only once.
- Only send physics updates for entities within view distance.
- Fix for headphones and invalid device parameters.
- Fixed asset names for consistency.
- Fixes animals jumping after their target no matter how far.
- Improved SFX in caves.
- Better combat, movement, and animations.
- Many performance optimizations.
- Better world generation, more biomes.

## [0.2.0] - 2019-05-28

### Added

- Hang gliding.
- Pets: Pig and Wolf. They can be spawned with the `/pig` and `/wolf` commands.
- Name tags: You can finally know who is this guy with the blue shirt!
- single player: No need to start a server just to play alone.
- Character customization: It isn't fully complete but still allows you to look different than others.
- Music!
- Major performance improvements related to the fact that we rewrote the entire game.
- 0% chance to get a deadlock.
- Animations: You finally can move your limbs!
- Combat: You can finally swing your sword that has been on your back. Enemies are coming soon, but you can always fight with other players.
- When a server dies the game no longer crashes - you will be just kicked to the main menu.

## [0.1.0] - 2018-XX-XX

> Note: 0.1.0 was part of the legacy engine.

[unreleased]: https://gitlab.com/veloren/veloren/compare?from=v0.18.0&to=master
[0.18.0]: https://gitlab.com/veloren/veloren/compare?from=v0.17.0&to=v0.18.0
[0.17.0]: https://gitlab.com/veloren/veloren/compare?from=v0.16.0&to=v0.17.0
[0.16.0]: https://gitlab.com/veloren/veloren/compare?from=v0.15.0&to=v0.16.0
[0.15.0]: https://gitlab.com/veloren/veloren/compare?from=v0.14.0&to=v0.15.0
[0.14.0]: https://gitlab.com/veloren/veloren/compare?from=v0.13.0&to=v0.14.0
[0.13.0]: https://gitlab.com/veloren/veloren/compare?from=v0.12.0&to=v0.13.0
[0.12.0]: https://gitlab.com/veloren/veloren/compare?from=v0.11.0&to=v0.12.0
[0.11.0]: https://gitlab.com/veloren/veloren/compare?from=v0.10.0&to=v0.11.0
[0.10.0]: https://gitlab.com/veloren/veloren/compare?from=v0.9.0&to=v0.10.0
[0.9.0]: https://gitlab.com/veloren/veloren/compare?from=v0.8.0&to=v0.9.0
[0.8.0]: https://gitlab.com/veloren/veloren/compare?from=v0.7.0&to=v0.8.0
[0.7.0]: https://gitlab.com/veloren/veloren/compare?from=v0.6.0&to=v0.7.0
[0.6.0]: https://gitlab.com/veloren/veloren/compare?from=v0.5.0&to=v0.6.0
[0.5.0]: https://gitlab.com/veloren/veloren/compare?from=v0.4.0&to=v0.5.0
[0.4.0]: https://gitlab.com/veloren/veloren/compare?from=v0.3.0&to=v0.4.0
[0.3.0]: https://gitlab.com/veloren/veloren/compare?from=v0.2.0&to=v0.3.0
[0.2.0]: https://gitlab.com/veloren/veloren/compare?from=7d17f8b67a2a6d5aa00730f028cedc430fd5075a&to=v0.2.0
[0.1.0]: https://gitlab.com/veloren/game
