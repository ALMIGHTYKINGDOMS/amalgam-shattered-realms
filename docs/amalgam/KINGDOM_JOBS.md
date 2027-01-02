# Amalgam: The Shattered Realms - Kingdom Jobs

**Status:** current implementation, January 2027
**Scope:** every town job on the kingdom job list: what it produces, where it works, what it holds, what it looks like, and whether it is automated today.

Automation values used in the table:

- **World loop**: a real villager NPC walks to the workplace, works, hauls the load to the town stockpile, and deposits it into town storage. Progress is saved with the town.
- **Daily role**: the job is resolved at the day boundary from the job assignment. The villager walks to its workplace, and the output is paid once per day.
- **Building only**: the workplace or building exists, but no dedicated villager job runs for it yet.
- **Unit only**: the role exists as a recruitable army unit, not as a town worker.
- **Not implemented**: no workplace, worker job, or output exists yet.

## How the automated loops work today

### Builder

When a player pays for a town build plan, a town upgrade, or a claim expansion, the kingdom creates a `BuildJob`. The job needs `build_work` (or more for upgrades and expansions). Work is added over game time by `Kingdom::advance_build_time`, at the rate of `build_work_per_villager` per builder per game day, scaled by `build_speed_percent` (Town Hall level and Scholar office).

A builder villager is assigned first in `Kingdom::job_assignment`, so the first villager slots go to active build jobs / upgrades. `KingdomManager::villager_job_target` sends the builder NPC to the active job site. While the builder stands at the site, the block changes through visible stages:

| Progress | Block shown |
|---|---|
| Plan paid | Scaffold block (`TownBuildingKind::scaffold_block`) |
| 34 percent | Stone foundation block (`TownBuildingKind::foundation_block`) |
| 67 percent | Timber frame block (`TownBuildingKind::frame_block`) |
| 100 percent | Finished building block for the target level (`block_for_level`) |

A finished plan adds the building to `town_buildings`. A finished upgrade raises the building level. A finished expansion moves the claim border. A cancelled job restores the old block and refunds part of the cost.

### Lumberjack, miner, and quarryman

The day boundary assigns each production worker one carried load:

- Lumberjack: `sawmill_yield_item` (`common.items.log.wood`), `sawmill_yield_amount_per_worker` (2).
- Miner: `mine_yield_item` (`common.items.mineral.ore.iron`), `mine_yield_amount_per_worker` (2) times the Mine level.
- Quarry miner: `quarry_yield_item` (`common.items.blocks.stone`), `quarry_yield_amount_per_worker` (2).

Each worker has a saved daily cycle in `Kingdom::worker_cycles` (`slot`, `kind`, `day`, `phase`, `work_pos`, `carried_item`, `carried_amount`, `delivered`). The cycle moves through three phases:

1. **Working**: walk to the workplace. A lumberjack looks for the nearest wood block in a ring around the sawmill, remembers it as `work_pos`, walks to it, and chops the trunk column. A miner walks to the Mine structure. A quarry miner walks to the Quarry structure.
2. **Hauling**: walk back to the town stockpile (Storehouse Upgrade, then Town Hall, then claim center).
3. **Done**: near the stockpile, deposit the carried load into `storehouse`, limited by free storage space. `delivered` records how much went in. The next day resets the cycle to Working with a fresh load.

The phase changes and deposits are saved in the kingdom state file (`kingdoms/state.ron`), so a restart keeps the same worker loops. The daily yield report sums each worker's `delivered` amount into `mine_gained`, `sawmill_gained`, and `quarry_gained`.

## The full job list

| Job | Produces | Workplace | Tool | Look (entity config) | Automated today |
|---|---|---|---|---|---|
| Builder | Finished building, upgrade, or claim expansion; visible stages over game time | Active `BuildJob` site | Flimsy hammer (`common.items.weapons.hammer.flimsy_hammer`) | Blacksmith loadout, humanoid (`common.entity.village.builder`) | **World loop** (walks to site; build time runs while the kingdom has builders) |
| Lumberjack | Logs (`common.items.log.wood`, 2 per day) into town storage | Sawmill structure; nearby trees | Notched axe (`common.items.weapons.axe.starter_axe`) | Farmer loadout, humanoid (`common.entity.village.lumberjack`) | **World loop** (walks to tree, chops trunk, hauls logs) |
| Miner | Iron ore (`common.items.mineral.ore.iron`, 2 times Mine level) into town storage | Mine structure | Pickaxe (`common.items.weapons.tool.pickaxe`) | Mountaineer loadout, orc (`common.entity.village.miner`) | **World loop** (walks to mine, hauls ore) |
| Quarryman | Stone blocks (`common.items.blocks.stone`, 2 per day) into town storage | Quarry structure | Pickaxe (`common.items.weapons.tool.pickaxe`) | Mountaineer loadout, orc (`common.entity.village.miner`) | **World loop** (walks to quarry, hauls stone) |
| Farmer | Coins (`farm_yield.treasury_coins_per_worker` per worked farm) and carrots (`common.items.food.carrot`) | Assigned farm plot | Hoe, rake, or shovel (farmer NPC) | Farmer loadout (`common.entity.village.farmer`) | **Daily role** (walks to farm plot; yield at day boundary) |
| Fisher | Fish and fishing dock services | Fishing Dock building | Fishing rod asset exists; no fisher NPC job | Base villager (`common.entity.village.farmer`) | **Building only** (no fisher worker job) |
| Hunter | Meat and hides (outside kingdom jobs) | Hunter camp / wilds | Bow or weapon (hunter NPC) | Hunter look (`common.entity.village.hunter`) | **Building only** (NPC exists, no kingdom job) |
| Herbalist | Healing role uses the herbalist look; no herb gathering job | Healers Clinic or School for healer role | None | Herbalist look (`common.entity.village.herbalist`) | **Building only** (clinic exists; healer role covers healing) |
| Carpenter | Timber buildings and repairs | None dedicated (lumberjack supplies logs) | Hammer assets exist | Builder uses blacksmith look | **Not implemented** as a separate worker |
| Mason | Stone buildings and repairs | None dedicated (quarryman supplies stone) | Pickaxe assets exist | Builder uses blacksmith look | **Not implemented** as a separate worker |
| Blacksmith | Smithy shop stock and sales tax | Smithy building | Hammer / pickaxe assets exist | Blacksmith look (`common.entity.village.blacksmith`); builder reuses this look | **Building only** (Smithy is a shop staffed by the shop job) |
| Tailor | Tailor shop stock and sales tax | Tailor building | None | Base villager (`common.entity.village.farmer`) | **Building only** (Tailor is a shop staffed by the shop job) |
| Cook | Tavern food and happiness | Tavern structure or Inn building | None | Base villager (`common.entity.village.farmer`) | **Daily role** via tavern worker (happiness, not cooked items) |
| Enchanter | Enchantments on player gear (`Fire Ward`, `Swift Step`, `Mana Surge`) | Enchanter building | None | Base villager (`common.entity.village.farmer`) | **Building only** (player uses the enchanter service; no villager worker) |
| Baker | Bakery shop stock and sales tax | Bakery building | None | Base villager (`common.entity.village.farmer`) | **Building only** (Bakery is a shop staffed by the shop job) |
| Brewer | Ale and tavern drinks | Tavern / Inn | None | Base villager (`common.entity.village.farmer`) | **Building only** (tavern gives happiness; no brewer job) |
| Innkeeper | Inn rest and happiness | Inn building | None | Base villager (`common.entity.village.farmer`) | **Building only** (no innkeeper job) |
| Shopkeeper | Shop stock sales, tax coins into the treasury | Any shop building (Smithy, Bakery, Tailor, Alchemist, Magic Shop, General Store and others) | None | Base villager (`common.entity.village.farmer`) | **Daily role** (one villager per shop staffs it each day) |
| Merchant | Trade caravan goods and coins | Trade route between two kingdoms | None | Merchant look (`common.entity.village.merchant`) | **Daily role** for caravans (NPC caravans pay out coins on arrival); no merchant villager job |
| Courier | Caravan delivery of goods | Trade route / caravan post | None | Merchant look (`common.entity.village.merchant`) | **Daily role** via trade caravans; no separate courier job |
| Clerk | Office bonuses (Steward tax bonus, ledger entries) | Town Hall / offices | None | Any villager; office is an appointment | **Not implemented** as a worker (office passive exists) |
| Teacher | Students, happiness, and job unlocks at School levels 2-3 | School building | None | Scholar role uses merchant look (`common.entity.village.merchant`) | **Daily role** for the Scholar job (coins per day at School); no separate teacher job |
| Healer | Healing per day and in raids | Healers Clinic or School | None | Herbalist look (`common.entity.village.herbalist`) | **Daily role** (unlocked at School level 3) |
| Bard | Drama stage performances and happiness | Drama Stage building | None | Actor uses base villager (`common.entity.village.farmer`) | **Building only** (player-triggered play exists; no bard job) |
| Actor | Play at the Drama Stage | Drama Stage building | None | Base villager (`common.entity.village.farmer`) | **Building only** (player-triggered play exists; no actor job) |
| Guard | Claim defense and guard posts | Barracks | Guard gear; no tool | Guard look (`common.entity.village.guard`, used by Militia unit) | **Unit only** (Militia unit; Officer role raises guards daily) |
| Militia | Claim defense and army orders | Barracks | No tool | Guard look (`common.entity.village.guard`) | **Unit only** (recruitable unit; defends claim and marches on orders) |
| Archer | Ranged claim defense and army orders | Barracks | Bow (unit gear) | Bowman look (`common.entity.village.bowman`) | **Unit only** (recruitable unit) |
| Knight | Strong melee defense and army orders | Barracks | Sword and shield (unit gear) | Captain look (`common.entity.village.captain`) | **Unit only** (recruitable unit) |
| Captain | Army size bonus (Captain office) and knight look | Town Hall / barracks | None | Captain look (`common.entity.village.captain`) | **Not implemented** as a worker (office passive and Knight unit exist) |
| Stablehand | Mount care and stables | None dedicated | None | Base villager (`common.entity.village.farmer`) | **Not implemented** |

## Data and configuration

- Job assignment order in `Kingdom::job_assignment`: build, farm, mine, lumberjack (sawmill), quarry, tavern, shop, scholar, healer, mage, officer, water, haul.
- Worker slot order in `Kingdom::worker_slots`: miner, lumberjack, quarry miner, using the same villager index order as `villager_job_target`.
- Worker look and tool config keys in `assets/common/kingdom/config.ron`:
  - `builder_entity_config = "common.entity.village.builder"`
  - `lumberjack_entity_config = "common.entity.village.lumberjack"`
  - `miner_entity_config = "common.entity.village.miner"`
  - `villager_entity_config = "common.entity.village.farmer"` (base look for other jobs)
- Entity configs live in `assets/common/entity/village/`: `builder.ron`, `lumberjack.ron`, `miner.ron`. Worker names reuse existing village name keys (`name-custom-village-blacksmith`, `name-custom-village-farmer`, `name-custom-village-mountaineer`) so no new translation keys are needed.
- Worker loops are saved with the town in `Kingdom::worker_cycles` inside `kingdoms/state.ron`. Older saves load with empty worker loops and get fresh loops at the next day or tick.

## Tests

Headless tests cover the loops:

- `common`: `nearest_tree_block_and_worker_slots_follow_jobs`, `scaffold_block_and_building_levels_change_in_world`.
- `server`: `builder_villager_builds_plan_in_stages_over_game_time`, `lumberjack_miner_and_quarry_worker_loop_saves_with_town`, `town_build_job_costs_goods_takes_time_and_refunds_on_cancel`, `worker_speed_rises_with_more_free_villagers`, `scaffold_and_completed_upgrade_queue_world_blocks`.
