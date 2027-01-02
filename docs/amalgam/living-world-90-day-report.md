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
| End population | 46 |
| Households at end | 5 |
| Coins before | 4680 |
| Coins after | 4680 |
| Wages paid | 1663 |
| Wages unpaid (purse empty) | 127 |
| Goods produced | 10510 |
| Goods moved by shop restock | 110 |
| Food purchases between households | 1754 |
| Marriages | 3 |
| Births | 22 |
| Deaths | 8 |
| Shop shortfall days | 0 |
| Mourning NPC-days | 28 |
| Living NPCs with a death memory | 4 |

## Assertions

- Every living villager belongs to an existing household.
- Coins are conserved: start total equals end total.
- No shop counter ever has negative stock; restock only moves goods from the
  household's own storehouse.
- Births > 0 and deaths > 0.
- Slow clock: first week has no marriage, birth or death roll (first checks at
  day 10 for death, day 12 for birth, day 20 for marriage).
- The run does not panic.

## Save compatibility

- Rtsim save version is now 13.
- Version 11 saves load and migrate to 13.
- Version 12 saves load and migrate to 13: missing `life_day` becomes 0,
  missing `kingdom_purse` becomes default 1000, legacy living fields are
  kept, and household owners are filled in.
- Server `villagers.json` writes the new shared family household shape
  (numeric household ids, shared `Household<String>` with `storehouse` and
  `shop_stock`). Legacy round-one save JSON with houses keyed by villager id
  is parsed and migrated on load.
