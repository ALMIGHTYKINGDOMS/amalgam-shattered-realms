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
- Round 5 fields use serde defaults: noble retinue, district castle position,
  hunger and unpaid wages, kingdom guilds, festivals, jails, festival market
  bonus, and trade pact toll. A pre-Round-5 save loads, then `ensure_districts`
  creates the default retinue, guilds and castle position. Old villager saves
  also get default noble, guard and guild master talk roles on load.
