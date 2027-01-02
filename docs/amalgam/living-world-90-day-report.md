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
