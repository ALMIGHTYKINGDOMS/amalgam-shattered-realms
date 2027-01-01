# Overworld Fishing and Smithing

Generated/updated with the fishing and smithing pass.

## Gather sources

`assets/common/crafting/overworld_sources.ron` now lists a concrete spawn for
every gathered item: `(item, kind, spawn)`. The spawn names one of:

* `cave_ore:<Sprite>` — ore and gem sprites placed by cave generation
  (`world/src/layer/cave.rs`). All 16 ores and gems appear in cave floors:
  shallow caves have copper, tin and iron; middle caves add coal, cobalt and
  silver; deep crystal caves have gems, gold, bloodstone, lodestone and
  velorite.
* `sprite:<Sprite>` — plant, grass, log, fruit and cave mushroom sprites placed
  by scatter, cave, tree, farm and site generation. Eldwood logs now spawn in
  humid old forests; ironwood logs also appear as fallen logs in dense
  forests. Cave mushrooms (glow, cave, ceiling and lush) now drop the mushroom
  food item.
* `loot:<table>` — the loot table asset that lists the item.
* `trade:<list>` — the trading list that sells the item.
* `terrain:<block>` — the terrain block that drops the item.
* `seed:<realm>/<crop>` and `crop:<realm>/<crop>` — survival crops and seeds.
  Seeds drop from grass (common) and realm nodes (rare) and grow in garden beds.
* `fish:<water>` and `fish:any` — the fishing catch tables.

Headless checks:
* `common/tests/gather_sources.rs` checks items, loot tables, trade lists,
  terrain, survival crops and fish.
* `world/tests/gather_sources.rs` checks that every `sprite:` and
  `cave_ore:` spawn names a sprite the world generators can place, and that
  cave mushroom sprites drop mushrooms.

## Fishing

* 15 fish in `assets/common/crafting/fishing_fish.ron`:
  * River: River Minnow, River Perch, Silver Trout, River Pike.
  * Lake: Lake Roach, Golden Carp, Mirror Bream, Lake Sturgeon.
  * Sea: Sea Sprat, Blue Mackerel, Coral Grouper, Storm Marlin.
  * Cave pool: Blind Cavefish, Glow Loach, Abyssal Eel.
* Each fish has a raw item and a cooked item under
  `common.items.food.fish.*`, each with its own `.vox` icon, item image
  manifest entry, i18n manifest entry and English text (plus English stopgap
  text in all 43 locales). Each fish has its own rarity (Common, Uncommon, Rare
  or Epic) and water type.
* A 20% bycatch gives the existing `common.items.food.meat.fish_raw`.
* `common/src/fishing.rs` holds the cast/bite/reel state machine:
  cast into a water type -> wait `CAST_TO_BITE_SECS` -> bite window
  `REEL_WINDOW_SECS` -> reel. Reel early is `TooEarly`; reel in the window is a
  `Catch`; reel late is `TooLate`. Water type changes the catch table and
  rarity weights.
* All 15 raw fish cook into their own dish at the cooking pot with recipes in
  `assets/common/fishing_recipes.ron`, merged by `common/src/recipe.rs` and
  taught through `assets/common/items/recipes/fishing.ron` and `default.ron`.
* The fishing rod recipe is `ow_tool_fishing_rod` at the crafting table.
* Player flow: hold the rod in the active main hand and right-click water to
  cast. The server finds the water block and water type, starts a session and
  sends `FishingView` to the client. The HUD shows the water type, the rarity
  table, a float line, the wait countdown and the bite prompt. Click or press
  Interact to reel. A wrong click (reel before the bite, quench without water,
  and so on) or a miss sends a chat message and sets a 1.5 s cooldown.
* Headless checks: `common/tests/fishing.rs`.

## Smithing

* Ore smelts into bars at the furnace (`Forge`) and bars forge into tools and
  weapons at the anvil (`Anvil`) through the existing recipe book.
* `common/src/smithing.rs` adds the heat and quench step. Heat 0.7..1.0 and a
  quench within 1.0 s gives a `Master` blade (+25% power); a workable heat and
  quench up to 2.5 s gives `Good` (normal power); cold or slow work gives
  `Poor` (-10% power). The finish is saved on the item and shown in its combat
  stats.
* Anvil repair costs one bar per four durability points lost (at least one
  bar), picks the bar from the item's metal name (iron by default), consumes
  the bars and resets durability. The server `CraftEvent::Repair` handler now
  also accepts an `Anvil` next to the item slot; the repair bench still repairs
  for free.
* The finish is saved in character persistence.
* Player flow: hold a tool or weapon and right-click a Forge to start heating.
  The HUD shows the heat percent. Click or press Interact to pull the blade
  out. Then right-click water (or press Interact while looking at water) to
  quench. The HUD shows Poor, Good or Master and the power bonus. A blade left
  hot too long cools to Poor.
* Headless checks: `common/tests/smithing.rs`.

## Limits

* The HUD shows the float, wait timer and bite prompt as screen text. There is
  no 3D bobber model or fishing line mesh yet.
* The heat and quench step uses a text HUD line, not a separate crafting window.
