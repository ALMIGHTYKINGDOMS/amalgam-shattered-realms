# Amalgam: The Shattered Realms - Living-World Design and Data Plan

**Date:** 2027-01-02
**Status:** design and data plan only. No game code changed in this round.
**Branch:** `living-world-design` (new branch from `e9bf134`, in a separate worktree so the dirty `amalgam-rebrand` tree is untouched).
**Scope:** the living-world layer that sits on top of the existing Veloren 0.18.0 fork:
named NPC lives, invented items, world ages, a local simulation log, an offline AI
layer, and mods that never touch saves.

This document uses three labels in every part:

- **Exists:** this is in the code today, at the path shown.
- **Partial:** some data or a related rule exists, but not the full behaviour.
- **New:** no code or data for this exists today.

RON means Rust Object Notation. It is the text data format the game already uses
for items, recipes and eras. JSONL means one JSON object per line.

---

## 0. Baseline: what exists today

| Area | State | What is really in the code |
|---|---|---|
| Background simulation (`rtsim`) | Exists | `rtsim/src/`. `Data` holds actors, sites, factions, reports, quests, nature, tick, time of day. Saved as MessagePack in `<data_dir>/rtsim/data.dat` (`server/src/rtsim/mod.rs`). A version mismatch or load error **purges** the state or moves it to a backup (`rtsim/src/data/mod.rs`, `CURRENT_VERSION = 11`). |
| rtsim NPC | Partial | `rtsim/src/data/actor.rs`: `Actor` has `home`, `faction`, `role`, `body`, `seed`, `presence`; `Npc` has `personality`, `sentiments`, `job: Option<Job>`, `known_reports`. `Job` is only `Hired` or `Quest`. There is no age, family, money, storehouse, routine, mood or memory. |
| rtsim behaviour | Partial | `rtsim/src/rule/npc_ai/mod.rs`: a combinator-based brain (walk, talk, gather, quest, airship). Dialogue is fixed localized text and questions (`dialogue.rs`). Sentiments move on hit and help (`rule/simulate_npcs.rs`). |
| Overworld villagers | Partial | `common/src/villagers.rs`: 12 jobs, deterministic rosters, home and work points, `DaySchedule { wake_hour, work_start, work_end, dusk_hour, sleep_hour }`, `Activity::{Home, Work, Social}`, static `TradeOffer { item, stock, price }`, one-line `voice`. `server/src/sys/villagers.rs` spawns them near players, and saves only `alive` and `last_pos` to `villagers.json`. Stock and coins are rebuilt fresh on every spawn. |
| Kingdom layer | Partial | `common/src/kingdom.rs` and `server/src/kingdom.rs`: player-owned kingdoms, treasury, a shared `storehouse: BTreeMap<String, u64>`, town buildings with `stock`, village counters, taxes, build jobs, wars, trade pacts, caravans. Saved to `<data_dir>/kingdoms/state.ron`. No NPC family, personal coin purse, will or grief. |
| Market and trade | Partial | `common/src/trade.rs`: player-to-player trade (`PendingTrade`), `Good` categories, `SitePrices`. `common/src/comp/inventory/trade_pricing.rs` derives prices from recipe material frequency. `world/src/civ/econ.rs` is marked `#![expect(dead_code)]`. Trade stock is not a living ledger. |
| Time and weather | Exists | `common/src/resources.rs` (`TimeOfDay`, `DAY = 86_400` game seconds), `common/src/time.rs` (`DAYS_IN_MONTH = 40`), `common/src/weather.rs` and `server/src/weather/sim.rs` (cloud, rain, wind, storm). `day_length` setting controls real day length. There is no year counter and no world-age clock. |
| Tech eras | Partial (different feature) | `common/src/tech_era.rs` and `assets/common/tech_eras.ron`: **per-character** `TechEra` with eras `Stone, Bronze, Iron, Steel, Arcane`, material research costs and named bosses. Saved per character (migration `V77__character_tech_era.sql`). This is not a per-world age and must not be confused with it. |
| Steampunk machines | Exists | `common/src/tech_machines.rs`: Create-style grid rules for water wheels, windmills, steam engines, boilers, shafts, cogwheels, belts, presses, mixers, crushers, conveyors, vaults, pumps, signals, mechanical arms and blueprint tables. Blocks and recipes come from the overworld block library. This is a strong base for the steampunk-medieval era. |
| Items and crafting | Exists | `common/src/comp/inventory/item/mod.rs` (`ItemDef`, `Item`, `Quality`, `Material`), `item/tool.rs` (`tool::Stats`), `item/armor.rs`, `item/modular.rs` (modular weapons: one primary and one secondary component, average material multipliers, generated names and pseudo item IDs), `common/src/recipe.rs` (`Recipe { output, inputs, craft_sprite, era }`), `common/src/crafting.rs` (stations and recipe book). Saved items carry `seam`, `smith_quality`, `gear_tier`, `gear_level` and `gear_bonuses`. |
| Mods | Partial | `common/src/mods.rs` loads `mods/<folder>/mod.ron`, merges blocks, items, recipes, mobs, loot tables, text, UI and hooks, keeps load order and on/off state, skips broken mods and blocks path escape. Sample mod: `mods/copper_lantern/`. The Mods screen is in `voxygen/src/hud/mod.rs`. Only `OnUiBuild` hooks are called today (`voxygen/src/hud/mod.rs:1874`). There is no modpack manifest, signature, checksum, server sync for folder mods, or save-isolation guard. WASM plugins exist under `plugin/` and `common/state/src/plugin/`. |
| AI and voice | Partial (different feature) | No language model, speech-to-text or text-to-speech crate exists. `voxygen/src/voice.rs` and `common/src/player_comm.rs` provide push-to-talk microphone capture and playback for **player-to-player** proximity voice. NPC speech is localized text (`npc-speech-*` keys, villager `voice` strings). |
| Logs and telemetry | Partial | Server metrics use Prometheus counters (`server/src/metrics.rs`, `server/src/sys/metrics.rs`). `rtsim/src/rule/npc_ai/airship_logger.rs` writes a CSV behind a feature flag. There is no local simulation event log, no consent screen and no opt-in upload. |

**Summary:** the skeleton of a living world exists (rtsim, villagers, kingdom
storehouse, steampunk machines, modular items, weather, mod loader), but none of
the six living-world systems in this plan exist end to end. The plan below
builds on those files and does not throw them away.

---

## 1. NPC life

### 1.1 Plain rules

Every named NPC gets one stable record in a world ledger. The ledger is the
truth. A visible entity in the game is only a copy made when a player comes
near. The entity writes changes back to the ledger when it loads, trades, talks,
hurts, marries, gives birth or dies.

An NPC record stores:

- **Identity:** stable `NpcId`, name, race, body seed, birth day, sex.
- **Home:** a `HouseholdId` and a home position or building plot. A household
  can own one house and a small storehouse.
- **Family:** spouse, parents, children. Siblings are derived from shared
  parents, so the tree stays consistent when one parent dies or remarries.
- **Job:** a job from a data table (farmer, blacksmith, baker, miner, guard,
  scholar, inventor, mechanic and so on by era). A job gives a workplace, a
  daily routine and a wage.
- **Storehouse:** real stock of real item IDs (`BTreeMap<String, u32>`), not a
  number on a counter. A household storehouse is private. A town storehouse and
  shop shelves are shared or owned by a shop.
- **Money:** one integer coin balance in copper coins. Coins are an item
  (`common.items.utility.coins`) and a ledger number at the same time. The
  ledger wins on conflict; the server reconciles the item stack from the ledger
  after load.
- **Daily routine:** a list of time blocks by hour. Default blocks are sleep,
  wake, breakfast, work, lunch, market, work, evening meal, social time and bed.
  Jobs shift the hours. Era, town size, weather and mood can shorten or skip a
  block, but the base plan is data.
- **Ageing:** age is computed from the world day count. Life stages are child,
  youth, adult and elder. A person ages one year every `days_per_year` world
  days (default 40 days, one in-game month). Ages are not stored as a float;
  `born_day` is stored and age is derived.
- **Marriage:** two unmarried adults in the same or nearby town can marry when
  their relationship score is at or above the data threshold, both have a
  home, and a deterministic check passes. Marriage moves the spouse into the
  household. Children are born to married couples when the household has food
  and space.
- **Death and inheritance:** every adult can die from old age, illness, hunger,
  violence or accidents. On death the ledger runs the will: spouse first, then
  children, then parents, then the town. Debts and unpaid tax are taken first.
  Shop stock goes to the spouse or an apprentice, else to the town storehouse.
  Known inventions pass to an heir or apprentice only if they were taught.
- **Grief and mood:** each NPC has a small mood vector: happiness, grief,
  hunger, tiredness, safety and loneliness. Real events change it. The death of
  a spouse, child or parent adds a large grief value that decays over days.
  Mood changes work pace, spending and dialogue card text. It never changes
  item stats, prices by itself, drops or saves.

The simulation runs for unloaded NPCs in the background (`rtsim`) on a coarse
tick. When a player loads a chunk, the server turns nearby ledger records into
entities, the same way `server/src/sys/villagers.rs` and `server/src/rtsim/tick.rs`
do today. When a chunk unloads, the server writes position, health and inventory
back to the ledger. Before a long absence, the server can run a fast "catch-up"
pass for important records (households, workshops, rulers, inventors) with a cap
on events per day so a 10-year return does not freeze the server.

### 1.2 Data shapes

Shared data types live in `common` so the server, rtsim and UI agree. The
background simulation uses the same structs through `rtsim`.

```rust
// common/src/living/npc.rs (new)
pub struct NpcId(pub u32);            // dense, stable per world; saved as u32
pub struct HouseholdId(pub u32);
pub struct ProtoId(pub u32);
pub struct WorldDay(pub u64);         // whole in-world days since world start

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LifeStage { Child, Youth, Adult, Elder }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sex { Female, Male }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NpcRecord {
    pub id: NpcId,
    pub name: String,
    pub sex: Sex,
    pub born_day: WorldDay,
    pub household: Option<HouseholdId>,
    pub home_site: Option<u32>,       // rtsim SiteId as a plain number
    pub home_pos: Option<[f32; 3]>,
    pub job: JobId,                   // data row id, e.g. "blacksmith"
    pub workplace: Option<[f32; 3]>,
    pub spouse: Option<NpcId>,
    pub parents: Vec<NpcId>,
    pub children: Vec<NpcId>,
    pub coins: u32,
    pub money_reason_last: Option<String>,
    pub routine: RoutineId,           // data row id, e.g. "smith_default"
    pub mood: Mood,
    pub relationships: BTreeMap<NpcId, i16>, // -1000..1000
    pub skills: BTreeMap<String, u16>,       // job, invention, trade, craft
    pub health: f32,
    pub alive: bool,
    pub died_day: Option<WorldDay>,
    pub known_prototypes: Vec<ProtoId>,
    pub memory: Vec<MemoryLine>,      // last N short facts, capped (default 16)
    pub last_seen_day: WorldDay,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Household {
    pub id: HouseholdId,
    pub site: u32,
    pub members: Vec<NpcId>,
    pub house_pos: [f32; 3],
    pub storehouse: BTreeMap<String, u32>, // item def id -> count
    pub coins: u32,                        // shared purse, split on death
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Mood {
    pub happiness: i16, //  0..1000
    pub grief: i16,     //  0..1000
    pub hunger: i16,    //  0..1000 (higher is worse)
    pub tiredness: i16, //  0..1000 (higher is worse)
    pub safety: i16,    // -500..500
    pub loneliness: i16,//  0..1000
    pub last_reason: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MemoryLine {
    pub day: WorldDay,
    pub kind: MemoryKind,     // Met, Traded, Taught, Grief, Born, Built, Fight...
    pub other: Option<NpcId>,
    pub text_key: String,     // localized key, not free-form AI text
    pub arg: Option<String>,
}
```

Routine and event data are data rows, not code branches:

```rust
// common/src/living/routine.rs (new)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoutineDef {
    pub id: String,
    pub blocks: Vec<RoutineBlock>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoutineBlock {
    pub start_hour: u8,      // 0..23
    pub end_hour: u8,
    pub activity: ActivityKind,
    pub place: ActivityPlace, // Home, Work, Market, Tavern, Shrine, TownHall
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum ActivityKind { Sleep, Meal, Work, Market, Social, Study, Create, Rest }
```

Draft data file: `assets/common/living_world/npc_life.ron` (in this branch).
It holds routines, job rows, ageing constants, mood deltas, relationship and
marriage thresholds, inheritance order and carry limits.

### 1.3 Routine example

A blacksmith in a town uses this default plan:

| Hour | Block | Place |
|---|---|---|
| 21:00-06:00 | Sleep | Home |
| 06:00-07:00 | Meal (breakfast) | Home |
| 07:00-12:00 | Work (forge) | Work |
| 12:00-13:00 | Meal (lunch) + Market if stock is short | Home, Market |
| 13:00-17:00 | Work (forge) | Work |
| 17:00-18:00 | Market (sell wares, buy ore and food) | Market |
| 18:00-19:00 | Meal (evening) | Home |
| 19:00-21:00 | Social (tavern or square) | Tavern |
| 21:00 | Sleep | Home |

Rules in data:

- A worker buys food from the market when household food is below
  `food_days_min` (default 2 days). Hunger rises slowly without food.
- A shop has `stock` on its shop row. Sales remove stock and add coins. Crafting
  adds stock and removes materials. Restock happens at the work block, not on
  spawn.
- Wages are paid by the workplace owner (household, town or player kingdom) at
  the end of a work day. If the owner has no coins, the worker is owed an `IOU`
  record and mood drops. Debt is paid from the owner's storehouse or treasury
  first.
- Weather can change a block. Heavy storm makes outdoor jobs stop and social
  time move indoors. Summer and winter shift outdoor work hours by a small,
  data-set amount.

### 1.4 Ageing, marriage, inheritance, grief

Constants are data in `npc_life.ron`:

```ron
ageing: (
    days_per_year: 40,
    stages: [
        (stage: "child", min_age_years: 0,  max_age_years: 13),
        (stage: "youth", min_age_years: 14, max_age_years: 17),
        (stage: "adult", min_age_years: 18, max_age_years: 64),
        (stage: "elder", min_age_years: 65, max_age_years: 999),
    ],
    adult_years: 18,
    elder_years: 65,
    base_death_chance_per_year: 0.002,
    elder_death_chance_per_year: 0.06,
    birth_min_interval_days: 120,
    max_children_per_household: 5,
),
marriage: (
    min_relationship: 550,
    max_distance_tiles: 1200,
    cost_coins: 20,
    move_into: "larger_house",
),
inheritance: (
    order: ["spouse", "children", "parents", "town"],
    spouse_share_percent: 100,
    town_share_percent: 100,
    debt_first: true,
    teach_to_heir_only: true,
),
```

Rules:

- **Ageing:** on each new world year, every living NPC changes stage at the
  thresholds. Elders lose a little health in winter. Death rolls use a seeded
  deterministic RNG per NPC and day so catch-up is repeatable.
- **Marriage:** each adult checks once per month. The check scores relationship,
  shared job or trade, house capacity and food. The server picks one match, logs
  it as a real event, spends `cost_coins`, merges households and updates both
  family records. No AI text decides this.
- **Birth:** a married adult pair can have a child when the household has at
  least `food_days_min` food, a spare bed and the interval has passed. The child
  starts as `Child`, inherits the household and family ids, and receives a name
  from the race and culture name table.
- **Death and inheritance:** a death event first clears the body entity, then
  runs the will. Coin and storehouse items go to the first living class in the
  order. If two or more children exist, items split by round-robin and coins by
  whole coin with the remainder to the eldest. Debt and tax are paid first. If
  nobody is left, the town takes the stock and coin. Known prototypes transfer
  only when the heir or apprentice has the matching skill and the prototype had
  reached `Tested`. Everything is logged (see part 4).
- **Grief and mood:** event deltas are data (`npc_life.ron:mood_deltas`).
  Examples: `spouse_died: grief +600`, `child_died: grief +700`,
  `parent_died: grief +350`, `ate_meal: hunger -400`, `sold_good: happiness +30`,
  `slept: tiredness -500`, `near_death: safety -250`. Grief decays by a data
  rate per day. A high grief value blocks social blocks for a few days, lowers
  work pace by up to 30% and changes the dialogue card tone. It is a rule, not
  a prompt.

### 1.5 Save layout and migration

Do **not** add this state to the existing rtsim `data.dat`. That file hard-purges
on version mismatch. Put the living ledger in its own versioned sidecar per
server save:

- Save path: `<data_dir>/living/state.ron` (or `.dat` with MessagePack if size
  becomes a problem). One file per world/save folder, so two worlds never share
  a ledger. The world seed and a world UUID are stored in the envelope and
  checked on load.
- Characters stay in SQLite (`db.sqlite`). Kingdoms stay in
  `<data_dir>/kingdoms/state.ron`. `villagers.json` stays for the simple
  overworld roster until the ledger takes over that role; a migration imports
  its `alive` and `last_pos` by matching villager id to NpcId.
- Each record has a stable numeric id. Removing an NPC leaves a tombstone record
  (`alive: false`, `died_day`) so family links and memories never dangle.
- Schema version is on the envelope. A loader supports the last two versions
  and migrates older files by adding default fields. Unknown future versions are
  not overwritten; the file is left alone and a warning is logged, as
  `server/src/kingdom.rs` already does for kingdom state.

```rust
// common/src/living/save.rs (new)
pub const LIVING_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LivingState {
    pub schema_version: u32,
    pub world_uuid: [u8; 16],
    pub world_seed: u32,
    pub clock: WorldClock,              // day, hour, year
    pub next_ids: NextIds,
    pub npcs: Vec<NpcRecord>,
    pub households: Vec<Household>,
    pub shops: Vec<ShopRecord>,
    pub prototypes: Vec<PrototypeRecord>, // part 2
    pub world_era: WorldEraState,         // part 3
    pub simlog_cursor: u64,
    pub rng_seed: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldClock {
    pub day: u64,        // whole days since world start
    pub seconds: f64,    // 0..86400 time of day
    pub year: u32,       // 1-based, day 0..40 = year 1
    pub season: Season,  // Spring, Summer, Autumn, Winter (10 days each)
}
```

Example of one saved record (RON):

```ron
(
    id: 1042,
    name: "Cora Ashdown",
    sex: Female,
    born_day: 1120,
    household: Some(87),
    home_site: Some(12),
    home_pos: Some((1832.5, -940.0, 64.0)),
    job: "blacksmith",
    workplace: Some((1840.0, -936.0, 64.0)),
    spouse: Some(1043),
    parents: [902, 903],
    children: [1190, 1191],
    coins: 148,
    routine: "smith_default",
    mood: (happiness: 610, grief: 120, hunger: 80, tiredness: 220, safety: 300, loneliness: 90, last_reason: Some("sold_good")),
    relationships: { 1043: 780, 1190: 600, 1191: 560 },
    skills: { "smithing": 14, "invention": 6, "trade": 4 },
    health: 0.92,
    alive: true,
    died_day: None,
    known_prototypes: [3, 7],
    memory: [
        (day: 1460, kind: Taught, other: Some(1190), text_key: "living.memory.taught", arg: Some("brass_lamp")),
        (day: 1452, kind: Traded, other: Some(77), text_key: "living.memory.traded", arg: Some("iron_ingot")),
    ],
    last_seen_day: 1470,
)
```

### 1.6 Files and modules - Part 1

**Exists (reuse, do not duplicate):**

- `rtsim/src/data/actor.rs` - `Actor`, `Npc`, `Role`, `home`, `faction`, current `Job`.
- `rtsim/src/rule/npc_ai/mod.rs`, `dialogue.rs`, `simulate_npcs.rs` - brain and dialogue.
- `common/src/villagers.rs` - jobs, `DaySchedule`, `Villager`, rosters, local prices.
- `server/src/sys/villagers.rs` - spawn/despawn, entity creation, `VillagerStore` JSON save.
- `server/src/rtsim/mod.rs` and `tick.rs` - rtsim save/load and entity sync.
- `server/src/kingdom.rs` - existing `storehouse`, `TownBuilding.stock`, save pattern to copy.
- `common/src/trade.rs` - coin item `common.items.utility.coins`, `SitePrices`.

**New:**

- `common/src/living/mod.rs` - shared ids, clock, time and season helpers.
- `common/src/living/npc.rs` - `NpcRecord`, `Household`, `Mood`, `MemoryLine`, `LifeStage`.
- `common/src/living/routine.rs` - `RoutineDef`, `RoutineBlock`, activity lookup.
- `common/src/living/family.rs` - family links, marriage, birth, death, inheritance rules.
- `common/src/living/mood.rs` - mood deltas, decay, mood-to-behaviour limits.
- `rtsim/src/living/mod.rs` - background rules: `SimulateNpcLife`, `CatchUpNpcLife`, `HouseholdTrade`.
- `server/src/living/mod.rs` - ledger owner, load/save, RNG, world UUID check.
- `server/src/living/npc.rs` - entity-to-ledger sync, wages, shop stock, household stock.
- `server/src/sys/living.rs` - ECS system for loaded NPCs (spawn from ledger, write back).
- `assets/common/living_world/npc_life.ron` - routines, jobs, ageing, mood, inheritance (draft in this branch).
- `voxygen/src/hud/npc_card.rs` (new) - read-only family/mood/job panel for a target NPC.
- Migration helper: `server/src/living/migrate.rs` - import `villagers.json` and tombstones.
- Save: `<data_dir>/living/state.ron`.

**Tests that must exist before play:** deterministic 20-year run with seeded
RNG; inheritance order tests; save/load roundtrip; unloaded six-month catch-up
does not explode item counts; tombstones keep family links valid.

---

## 2. Invented items

### 2.1 Plain rules

Players and skilled NPCs can invent new items by joining parts from a grammar.
The grammar is a small data schema per item family:

- **Weapon:** `blade + guard + grip + material` (guard and grip can be optional
  on simple weapons).
- **Cart or wagon:** `chassis + wheels + axle`.
- **Engine:** `engine + fuel` (fuel is a consumable component or fuel type; the
  engine row says which fuels work).
- Later families can add rows without code changes: tool (`head + haft +
  binding`), lamp (`housing + burner + fuel`), building machine (`frame + drive +
  tool_head`).

Each part is a real item in the world (an ingot, a carved grip, a wheel, a
boiler). Parts have data attributes: weight, hardness, edge, balance, price and
durability, plus material class and tags. Workmanship and skill modify the
result a little. The result gets a generated name, a stat block, a price, a
durability value, an owner and a prototype state.

The player or NPC sees a **preview card** before creation. The card shows the
parts, the predicted stats, the stat range, the material cost, the workshop and
skill requirement, the era gate, the estimated price, the durability, warnings
from the balance checks, and a compare line against the item currently held.
The preview and the final item call the same pure function. The server stores a
draft with its seed and recomputes on confirm. If the recomputed result differs,
the server rejects the craft.

### 2.2 Component grammar and data

```rust
// common/src/living/item_grammar.rs (new)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GrammarSet {
    pub schema_version: u32,
    pub formulas: FormulaDefs,
    pub families: Vec<FamilyDef>,
    pub parts: Vec<PartDef>,
    pub era_budgets: BTreeMap<String, f32>, // era id -> power budget
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FamilyDef {
    pub id: String,                      // "melee_weapon", "cart", "engine"
    pub slots: Vec<SlotDef>,             // ordered grammar slots
    pub base: BTreeMap<String, f32>,     // base values, e.g. "base_power" -> 32.0
    pub stats: Vec<String>,              // output stat names
    pub effects: Vec<EffectDef>,         // non-combat effects (capacity, fuel...)
    pub min_skill: u16,
    pub workshop: Vec<String>,           // allowed workshop kinds
    pub era: String,                     // minimum world era id
    pub prototype: ProtoPenalty,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SlotDef {
    pub id: String,                      // "blade", "guard", "grip"
    pub required: bool,
    pub part_roles: Vec<String>,         // part role tags accepted here
    pub allowed_material_kinds: Vec<String>, // Metal, Wood, Hide...
    pub weight_share: f32,               // for balance weighting, 0..1
    pub durability_factor: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PartDef {
    pub id: String,                      // "blade_iron"
    pub role: String,                    // "blade"
    pub material: String,                // "iron"
    pub material_kind: String,           // "Metal"
    pub source_item: String,             // "common.items.mineral.ingot.iron"
    pub weight: f32,                     // kilograms in world units
    pub hardness: f32,                   // 0..1
    pub edge: f32,                       // 0..1
    pub balance: f32,                    // -1..1 (negative = toward grip)
    pub durability: f32,                 // base durability points
    pub price: u32,                      // base coins of the part
    pub tags: Vec<String>,
}
```

Draft grammar data: `assets/common/living_world/item_grammar.ron` (in this
branch). It contains the three families above, sample parts for iron, wood,
brass and leather, the formula coefficients and per-era budgets.

### 2.3 Stat formulas

The formulas are a pure function `compute_item(parts, formula, skill, era)`.
All inputs are rounded to 4 decimals, outputs to 2 decimals (integer for price
and durability). No random numbers are used during confirm. If an experiment
roll is wanted, it is drawn when the draft is made and saved in the draft, then
shown in the preview card.

Definitions for a set of parts `i`:

- `W = sum(weight_i) * proto_weight_mult` (total weight)
- `H = sum(weight_i * hardness_i) / sum(weight_i)` (weighted hardness, 0..1)
- `E = sum(edge_i * slot_edge_factor_i)` (edge score, clamped 0..1.5)
- `B = clamp(0, 1, 1 - 1.5 * abs(sum(weight_i * balance_i)) / W)` (balance)
- `Q = clamp(0.5, 1.5, 1.0 + (skill - required_skill) * 0.02 + workshop_bonus + experiment_roll)`
- `S = sum(durability_i * slot_durability_factor_i)` (raw durability)

Then for a melee weapon:

- `power = round2(base_power * (0.35 + 0.65*H) * (0.35 + 0.65*E) * (0.5 + 0.5*B) * Q * proto_power_mult)`
- `speed = round2(base_speed / (1 + W / weight_ref) * (0.7 + 0.3*B))`
- `durability = round(base_durability * S * Q * proto_dur_mult)`
- `range = round2(base_range * (0.8 + 0.2 * grip_quality))`
- `price = max(1, round((sum(part_price) + labor_coins) * (0.8 + 0.4*Q) * era_price_mult * proto_price_mult))`
- `weight = round2(W)`

For a cart and an engine, the same pattern produces the family's listed output
stats (for example `carry_capacity`, `travel_speed`, `fuel_per_tick`, `torque`):

- `carry_capacity = round(base_capacity * chassis_strength * (0.6 + 0.4 * wheel_count / max_wheels))`
- `travel_speed = round2(base_speed * (1 - 0.35 * W / max_weight) * wheel_quality * (0.8 + 0.2 * axle_quality))`
- `fuel_per_tick = round2(base_fuel / (0.5 + 0.5 * engine_efficiency))`
- `torque = round2(base_torque * engine_power * fuel_energy)` (fuel energy comes
  from the fuel part row and the era fuel table)

Example numbers for an iron sword with `blade_iron`, `guard_iron`,
`grip_leather` and skill at the requirement (`Q = 1.0`):

- parts: weights 1.2 + 0.3 + 0.2 = 1.7; hardness 0.7; edge 0.8; balance score
  about 0.84; durability sum 1.0; part price 12 + 4 + 3 = 19; labor 8.
- `power = 32 * 0.805 * 0.87 * 0.92 = 20.62`
- `speed = 1.4 / (1 + 1.7/3.0) * 0.95 = 0.85`
- `price = ((19 + 8) * 1.2 * 1.0) = 32` coins (era multiplier 1.0)
- `durability = base 100 * 1.0 * 1.0 = 100`

All coefficients (`base_power`, `base_speed`, `weight_ref`, `labor_coins`, era
multipliers and caps) live in `item_grammar.ron`. Formula code stays small and
shared by client preview and server confirm.

### 2.4 Skill, workshop and era requirements

A creation attempt needs:

- **Skill:** actor `skills["invention"]` >= family `min_skill`, and the acting
  skill (`smithing`, `carpentry`, `mechanics`) at or above a per-family floor.
- **Workshop:** a built workshop of an allowed kind within reach: `smithy`,
  `workshop`, `school`, `library` or `factory` (era dependent). NPCs use the
  town's buildings; players use the crafting station or a placed workshop block.
  The kingdom layer already has `TownBuildingKind::Smithy`, `Library`, `School`
  and a build-job system to extend with `Workshop` and `Factory`.
- **Materials:** every part is consumed from inventory or the workshop
  storehouse. Labor costs coins or work-time.
- **Research:** the town workshop spends research points (see part 3) from its
  `research` pool. A player invention costs the player's time and a small coin
  fee; an NPC invention costs workshop time and materials.
- **Era:** the item's family and parts must be allowed in the current world era,
  or the item is a deliberate prototype one era ahead (higher cost, lower
  durability, and it cannot be mass-produced until the era arrives).

### 2.5 Prototype status and spread

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProtoState { Draft, Prototype, Tested, Published }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrototypeRecord {
    pub id: u32,
    pub name_key: String,
    pub family: String,
    pub part_ids: Vec<String>,          // data rows used
    pub author: ActorRef,               // NpcId or player UUID (stored as text)
    pub created_day: u64,
    pub state: ProtoState,
    pub stats_snapshot: BTreeMap<String, f32>, // computed and frozen for this def
    pub price: u32,
    pub durability: u32,
    pub era: String,
    pub taught_to: Vec<WorkshopRef>,    // workshop id + town + day
    pub towns_known: Vec<u32>,
    pub use_count: u32,                 // real uses / trades / fights
    pub trade_count: u32,
    pub checksum: u64,                  // over parts + formula version + stats
    pub revision: u16,                  // increases only on balance rebalance
}
```

Lifecycle:

1. **Draft:** saved in the inventor's workshop, visible only to the inventor.
   Preview card is built here.
2. **Prototype:** first successful creation. One physical item exists plus the
   recipe draft. Stats are 90% power and 65% durability, price x1.2, weight
   x1.05 (all data). The item is usable and can be lost or sold. A prototype
   cannot be mass-produced.
3. **Tested:** the prototype item has `use_count >= 10` real events (combat uses,
   cart trips, engine run hours) or `trade_count >= 3` different towns have seen
   it. A workshop with enough skill can now copy it at high cost.
4. **Published:** a workshop with the skill requirement teaches it and logs a
   `taught` event. After `min_towns` (default 2) and `min_workshops` (default 4)
   the recipe becomes a normal workshop recipe in the town ledger.
5. **Spread through trade:** every time an item with `proto_id` is sold by a
   player, an NPC merchant, a market stall or a kingdom caravan to a new town,
   the server logs `ItemTraded` and adds the town to `towns_known`. When a
   travelling apprentice, merchant or player uses `Teach`, the target workshop
   learns the recipe if it has the skill and pays or owes a fee. Reverse
   engineering needs a `Tested` item plus double the skill and research points.
   Invention does not teleport: a recipe reaches a new town only through a
   carried item, a person or a trade route.

### 2.6 Checks that stop unbalanced items

The server runs these checks on every preview and again on confirm. The client
can show them, but only the server's result counts.

1. **Grammar check:** exact family, all required slots filled, optional slots
   valid, each part role accepted by the slot, material kind allowed, no part
   used twice unless the slot allows it, all parts exist as items or data rows.
2. **Era and skill gate:** family era <= current world era (or prototype-ahead
   flag set); actor skill and workshop kind meet the row minimum.
3. **Finite and range check:** no NaN, no infinity, no negative weight, price,
   durability or stat; every value clamped to the family's data min and max.
4. **Power budget:** a weighted `power_score` (sum of normalized output stats)
   must be <= the era budget (`steampunk_medieval: 100`, `electricity: 160`,
   `combustion: 240`, `modern: 340` in draft data), with a small data novelty
   margin for prototypes. The score must also be >= a minimum so junk parts do
   not make a zero-cost best item.
5. **Dominance check:** compare against every reference item of the same family
   and era whose price is <= new price * 1.05. Reject if the new item is better
   in every main stat by more than 2% while costing no more. Reject if a single
   stat is more than 1.6x the reference median at that price.
6. **Price soundness:** material cost comes from the real part prices and
   `TradePricing`; final price must be within 0.6x to 1.6x of material value plus
   labor. Price cannot be set by the player. Coins cannot go negative.
7. **Durability cap:** durability <= family base * material max * quality max;
   prototype durability is strictly lower than a published copy.
8. **Trade and economy guard:** a prototype cannot be sold to an NPC merchant
   for more than its material value until `Tested`; shop restock cannot create
   copies of a recipe the town does not know.
9. **Server recompute:** the server stores the draft seed and recomputes the
   whole stat block from the part item ids. A mismatch with the client preview
   rejects the craft and logs the event. The server never trusts client stats.
10. **Identity and save guard:** every invented item gets a UUID and a frozen
    `stats_snapshot` on the item instance. Item save JSON stores `proto_id`,
    `snapshot_version` and checksum. A later balance pass changes the recipe
    revision, never an already saved item's stats silently.
11. **Rate and text guard:** one new prototype per workshop per `7` world days
    and a research cost floor; names are generated from parts and a short epithet
    list, length-limited, profanity-filtered with the existing server banned
    words, and cannot contain markup, URLs or control characters.

Item instances use a new pseudo base `veloren.core.pseudo_items.invented.<id>`
next to the existing modular prefix in `item/modular.rs`. Because the current
`ItemBase` only knows `Simple` and `Modular`, implementation adds an `Invented`
variant and a migration for saved items. The item definition snapshot has to be
saved with the item because a player invention is not a file under
`assets/common/items/`.

### 2.7 Files and modules - Part 2

**Exists (reuse):**

- `common/src/comp/inventory/item/modular.rs` - component pattern, material
  multiplier, pseudo item ID persistence, generated names.
- `common/src/comp/inventory/item/tool.rs` - `tool::Stats` fields (`power`,
  `speed`, `range`, `energy_efficiency`, `buff_strength`, `equip_time_secs`).
- `common/src/comp/inventory/item/mod.rs` - `ItemDef`, `Item`, `Quality`,
  `Material`, `ItemTag`, save fields.
- `common/src/recipe.rs` - `Recipe`, `RecipeInput`, era field, component inputs.
- `common/src/comp/inventory/trade_pricing.rs` - material value pricing.
- `common/src/crafting.rs` - stations and recipe book.
- `common/src/tech_machines.rs` - machine roles to connect engine and cart
  effects to real block behaviour.
- `common/src/smithing.rs`, `common/tests/smithing.rs` - existing forging path
  that can supply quality and finish data.
- `server/src/events/inventory_manip.rs` - server-authoritative craft requests.
- `voxygen/src/hud/crafting.rs` - existing crafting UI and preview pattern.

**New:**

- `common/src/living/item_grammar.rs` - grammar structs and `compute_item`.
- `common/src/living/invented.rs` - `InventedDef`, `ProtoState`,
  `PrototypeRecord`, preview card shape, validation report.
- `common/src/living/checks.rs` - all balance checks as pure functions.
- `rtsim/src/living/invention.rs` - NPC inventors, teaching, workshop research.
- `server/src/living/invention.rs` - server craft flow, draft store, checks,
  spread events from trades and caravans.
- `server/src/events/trade.rs` and `server/src/kingdom.rs` hooks (calls only) -
  log `ItemTraded` when an invented item changes town.
- `server/src/living/save.rs` - prototype records and recipe knowledge in
  `living/state.ron`; item instance snapshot in character item properties.
- `voxygen/src/hud/invention.rs` - workshop bench, slot picker and preview card.
- `assets/common/living_world/item_grammar.ron` - draft families, parts,
  formulas and budgets (in this branch).
- `server/src/migrations/` - next free migration adds invented item fields to
  item persistence. Not written this round.

**Tests before play:** preview equals confirm; dominance rejection; price band;
prototype-to-published transition; trade spreads to a new town only once;
old saves keep item snapshots after a formula change.

---

## 3. World ages

### 3.1 Plain rules

The world ages are **per world**, not per player. A world starts in
**Steampunk Medieval**. Later ages are **Electricity**, **Combustion** and
**Modern**. The existing per-character `TechEra` (Stone to Arcane) stays
separate for now, because changing it would break character saves and recipe
data. The new type is `WorldEraId`, with its own data file and its own save
field in `living/state.ron`.

To enter the next age, the world must meet **all three** conditions for the
whole requirement window:

1. **Time:** at least a minimum number of in-world years since world start and
   since entering the current age. Years are `world_day / days_per_year`, with
   40 days per year. The target is a world that advances through the ages over
   about 10 to 20 years, so the three gates sit at years 4, 8 and 12.
2. **Research:** at least a total of **millions** of accumulated research
   points. Points come from real work: schools and libraries, scholars,
   workshops, NPC inventors, player study and successful new prototypes. A
   world cannot buy points with coins alone. The counters are per era and
   lifetime, and they are saved with the world.
3. **Teaching:** the gate invention of that age must be taught to many
   workshops and many towns. A "taught" event is a real `Teach` action by an NPC
   apprentice, a travelling inventor, a player with the skill, or a school
   class. Selling the item is a sighting, not a teaching. A town counts once
   when it has at least one taught workshop. Workshops count individually.

The age change is one server event. It updates `world_era`, logs `EraChanged`,
applies the new unlock rows, schedules the visual swaps in towns and sends a
banner to online players. Old world saves keep their saved era. If an old world
has no era field, the migration writes the start era (`steampunk_medieval`) and
records `migrated_from_legacy: true`; it does not reset an era that already
exists. A server setting can lock an era for a themed server, but the lock is
still saved with the world.

### 3.2 Data shape

```rust
// common/src/living/world_era.rs (new)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WorldEraId { SteampunkMedieval, Electricity, Combustion, Modern }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldEraDef {
    pub id: String,                  // "electricity"
    pub name: String,
    pub order: u8,
    pub min_world_years: f32,
    pub min_years_in_previous_era: f32,
    pub research_points_required: u64, // millions
    pub gate_inventions: Vec<String>,  // e.g. ["electric_dynamo"]
    pub taught_workshops_required: u32,
    pub taught_towns_required: u32,
    pub unlocks: EraUnlocks,
    pub visible_changes: Vec<String>,  // localization keys for the age panel
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EraUnlocks {
    pub recipes: Vec<String>,
    pub blocks: Vec<String>,
    pub machines: Vec<String>,
    pub jobs: Vec<String>,
    pub items: Vec<String>,
    pub vehicle_kinds: Vec<String>,
    pub building_styles: Vec<String>,
    pub sounds: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldEraState {
    pub current: String,                  // data row id, saved as text
    pub entered_day: u64,
    pub lifetime_research_points: u64,
    pub era_research_points: u64,
    pub research_by_source: BTreeMap<String, u64>, // school, workshop, inventor, player
    pub taught_workshops: BTreeMap<String, Vec<WorkshopRef>>, // invention id -> workshops
    pub taught_towns: BTreeMap<String, Vec<u32>>,
    pub history: Vec<EraChangeRecord>,
    pub locked: bool,
    pub migrated_from_legacy: bool,
}
```

Draft data file: `assets/common/living_world/world_eras.ron` (in this branch).
The gate values are:

| Era to enter | Minimum world year | Minimum years in previous era | Research points | Gate invention | Taught workshops | Taught towns |
|---|---:|---:|---:|---|---:|---:|
| Steampunk Medieval (start) | 0 | 0 | 0 | none | 0 | 0 |
| Electricity | 4 | 3 | 2,000,000 | `electric_dynamo` | 12 | 5 |
| Combustion | 8 | 3 | 6,000,000 | `combustion_engine` | 30 | 12 |
| Modern | 12 | 3 | 12,000,000 | `modern_power_grid` | 60 | 20 |

### 3.3 What visibly changes in each age

Each row below becomes data in `EraUnlocks` and in block/job/item tables. The
server applies them to town generation, recipes, jobs and lighting.

**Steampunk Medieval (start):**

- Brass, copper, iron, wood and brick buildings; smithies, windmills and water
  wheels; oil and lantern light.
- Steam engines, boilers, shafts, cogwheels, belts, presses, pumps and
  conveyors from `common/src/tech_machines.rs`; airships.
- Jobs: farmer, blacksmith, baker, miner, fisherman, guard, merchant, scholar,
  inventor, engineer (steam), airship crew.
- Travel is walking, horse, boat and airship. Night streets are dark except
  lantern posts near homes and shops.
- No electric grid, no motor vehicles, no concrete towers.

**Electricity:**

- Copper wire poles, street lamps that light at dusk, lit windows, a town
  grid meter; electric pump, electric press and electric lighting blocks.
- Telegraph office: town news and prices arrive faster; new job `telegraphist`;
  school research speed rises.
- Recipes and parts: dynamo, wire spool, filament lamp, electric motor, battery.
- Visual changes: bright street pools at night, lit signs, small sparks at
  working machines, new lamp sounds; towns with the gate invention show a
  power line from the workshop to the square.
- Travel is still mostly walking, boat, airship and rail-less carts; combustion
  vehicles do not exist yet.

**Combustion:**

- Oil wells and refineries (new town buildings), fuel cans, motor wagons,
  buses and small trains on laid track; paved roads and garages; smoke and
  engine sound; new jobs `driver`, `mechanic`, `oil_worker`.
- Fuel demand changes trade: oil, coal and rubber become real goods; caravans
  move faster and visit more towns; gameplay gets a real fuel sink.
- Factories with conveyor lines and combustion generators; town skyline adds
  brick chimneys, water towers and warehouses.
- Visual changes: smoke plumes, road paving, vehicle traffic, warmer window
  light, factory hum; weather interacts with smoke (rain clears it faster).

**Modern:**

- Concrete and glass buildings, paved roads with lane marks, electric grid
  with transformers, modern lamps, radio mast, clinic and school upgrades.
- Automated factories, computers/terminals in the town hall, modern medicine
  (healer clinic upgrade), radio news, faster research and wider caravans.
- Jobs: `technician`, `programmer`, `doctor`, `radio_operator`, `factory_worker`.
- Travel: motor vehicles and trains; airships still exist as legacy machines.
- Visual changes: glass towers, bright white lamps, road signs, antennas,
  modern vehicles and modern clothing palettes in the same settlements; old
  steampunk machines remain as heritage objects unless the town rebuilds.

All visible changes are content swaps driven by the era id. A world with an old
saved era keeps the old block palette, recipes and job list on load.

### 3.4 Files and modules - Part 3

**Exists (reuse, do not break):**

- `common/src/tech_era.rs`, `assets/common/tech_eras.ron` - existing per-character
  eras. Keep them; add a mapping layer later if character recipes should respect
  world era.
- `server/src/sys/tech_era.rs`, `server/src/cmd.rs` research commands, migration
  `V77__character_tech_era.sql`.
- `common/src/tech_machines.rs` - steampunk machine rules and roles.
- `common/src/overworld_blocks.rs`, `assets/common/overworld_crafting_recipes.ron`
  - block and recipe tables to extend per era.
- `common/src/kingdom.rs` - `TownBuildingKind`, build jobs, town places, jobs.
- `common/src/weather.rs`, `server/src/weather/sim.rs` - weather to combine with
  era visuals and smoke.
- `common/src/villagers.rs` - job roster and routine tables to extend by era.

**New:**

- `common/src/living/world_era.rs` - `WorldEraId`, `WorldEraDef`, `WorldEraState`,
  gate evaluation `can_advance_era(state, clock, data)`.
- `rtsim/src/living/era.rs` - research point accrual from schools, workshops,
  inventors and scholars; teaching events; era advance rule.
- `server/src/living/era.rs` - save/load era state per world, `EraChanged`
  handler, town visual swap queue, banner to clients.
- `server/src/sys/living_era.rs` - ECS system that applies current era to
  spawning towns, lighting and recipe availability.
- `assets/common/living_world/world_eras.ron` - thresholds, gate inventions,
  visible change keys (draft in this branch).
- Era content tables: `assets/common/living_world/era_blocks.ron`,
  `era_jobs.ron`, `era_recipes.ron` (next round).
- `voxygen/src/hud/era_panel.rs` - world age page: current age, progress bars
  for years, research points and teaching counts, next age preview.
- `docs/amalgam/living-world-design.md` - this file.
- Saves: `world_era` inside `<data_dir>/living/state.ron`; migration from old
  worlds adds the start era once and keeps it forever.

**Tests before play:** old world keeps saved era after update; gates require all
three conditions; no era skip; 10-20 year seeded simulation reaches Modern
between years 12 and 20; research points cannot overflow or be bought with coins.

---

## 4. Data collection

### 4.1 Plain rules

The game writes a **local simulation log** of real events. It stays on the
player's PC. Events come from the server-authoritative ledger, not from AI
text and not from guesses.

What is logged:

- trades (NPC-to-NPC, player-to-NPC, caravans, stall sales), with item id,
  amount, price, town and day;
- inventions (draft, prototype, test, teach, publish, balance reject) with
  author id hash and checksum;
- births, marriages, deaths and inheritances;
- price points (per town and good, aggregate);
- grief and mood milestones that change behaviour;
- era changes, research milestones and teaching counts;
- world settings changes that affect the living layer.

What is **not** logged: chat text, voice audio, passwords, account tokens, IP
addresses, exact player names, full inventory contents of players, or server
console logs.

Rules:

- **Local only by default.** The log lives at `<data_dir>/living/simlog.jsonl`
  (one JSON object per line, append-only). It is plain text the player can
  open, export or delete.
- **Bounded.** Rotate at `32 MB` per file and keep 3 files
  (`simlog.jsonl`, `.1`, `.2`). Old events drop off. A settings counter shows
  size and event count.
- **Privacy built in.** Player references use a per-install salted hash, never
  the account UUID or name. NPC ids are local numbers. Town ids are local
  numbers plus a name key.
- **Opt-in anonymous upload only when online and agreed.** Upload is off by
  default. The player must turn on a standing switch in Settings and see a clear
  notice. Even with the switch on, an upload happens only while the game is
  online, and the upload batch is shown as a preview the first time and on the
  consent screen. The player can pause, revoke and delete queued data. There is
  no silent telemetry and no upload in offline singleplayer.
- **Upload shape.** Batches are sampled and aggregated where possible: counts
  per day, era timeline milestones, price percentiles per good and era, event
  kind histogram, plus at most `max_raw_events` (default 500) redacted event
  rows per upload. No save files and no mod file contents are uploaded. A batch
  carries a schema version and an anonymous install hash that rotates every
  `90` days.
- **Retry and failure.** Failed uploads stay in a local queue with a cap
  (`10 MB`). The game never blocks on upload. An upload is a background worker
  with a short timeout and clear status in Settings.
- **Server optional.** The base game works without any upload endpoint. Official
  servers can point to the Amalgam research endpoint when it exists; self-hosted
  servers keep local logs only.

### 4.2 Data shapes

```rust
// common/src/living/simlog.rs (new)
pub const SIMLOG_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SimEvent {
    pub seq: u64,           // monotonic per world
    pub day: u64,
    pub hour: f32,
    pub world_hash: u64,    // salted install hash, never the raw seed
    pub kind: SimEventKind, // tagged enum, one JSON line each
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SimEventKind {
    Trade { town: u32, good: String, qty: u32, price: u32, proto: Option<u32> },
    Invention { proto: u32, family: String, era: String, state: String, checksum: u64 },
    Taught { proto: u32, workshop: u32, town: u32, teacher: ActorRefHash },
    Birth { child: u32, town: u32, parents: [u32; 2] },
    Marriage { a: u32, b: u32, town: u32 },
    Death { npc: u32, town: u32, cause: String, age_years: f32 },
    Inheritance { npc: u32, heir: Option<u32>, coins: u32, items: u32, taught: u32 },
    PricePoint { town: u32, good: String, min: u32, median: u32, max: u32 },
    MoodShift { npc: u32, reason: String, grief: i16, happiness: i16 },
    EraChanged { from: String, to: String, day: u64 },
    Research { era: String, points_added: u64, source: String, total: u64 },
    BalanceReject { family: String, reason: String, score: f32 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UploadBatch {
    pub schema_version: u32,
    pub install_hash: String,     // rotates every 90 days
    pub game_version: String,
    pub batch_day: u64,
    pub aggregates: Vec<AggregateRow>,
    pub sampled_events: Vec<SimEvent>,
    pub consent_id: String,       // local receipt, not an account id
}
```

Example JSONL line:

```json
{"seq":48211,"day":1461,"hour":13.25,"world_hash":128844779913,"type":"trade","town":12,"good":"common.items.mineral.ingot.iron","qty":4,"price":13,"proto":null}
{"seq":48212,"day":1461,"hour":14.0,"world_hash":128844779913,"type":"invention","proto":7,"family":"melee_weapon","era":"electricity","state":"prototype","checksum":991827441}
{"seq":48213,"day":1462,"hour":9.5,"world_hash":128844779913,"type":"price_point","town":12,"good":"common.items.food.cheese","min":4,"median":5,"max":6}
```

Consent state is a small local file next to the log:

```rust
// server/src/living/consent.rs (new)
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UploadConsent {
    pub opted_in: bool,            // default false
    pub endpoint: Option<String>,
    pub allow_raw_events: bool,    // default false: aggregates only
    pub max_raw_events: u32,       // default 500
    pub install_hash_epoch_day: u64,
    pub last_upload_day: Option<u64>,
    pub queue_bytes: u64,
    pub consent_text_version: u16,
}
```

### 4.3 Files and modules - Part 4

**Exists (reuse):**

- `server/src/metrics.rs`, `server/src/sys/metrics.rs` - Prometheus metric
  patterns for internal counters.
- `rtsim/src/rule/npc_ai/airship_logger.rs` - existing example of a local log.
- `common/src/living/save.rs` (new in part 1) - event source for births, deaths,
  trades, eras and inventions.
- `server/src/data_dir.rs` - data directory handling.

**New:**

- `common/src/living/simlog.rs` - `SimEvent`, `SimEventKind`, `UploadBatch`.
- `server/src/living/log.rs` - append-only JSONL writer, rotation, local reader,
  redaction, export.
- `server/src/living/consent.rs` - `UploadConsent`, local consent file.
- `server/src/living/upload.rs` - opt-in background worker, batch preview,
  queue, retry, delete, online check.
- `server/src/living/events.rs` - one place that maps ledger events to simlog
  rows, so logging is not scattered.
- `voxygen/src/hud/settings/living_data.rs` (new) - log size, open folder,
  export, delete, opt-in switch, batch preview and revoke.
- `assets/common/living_world/simlog_schema.ron` - draft rotation, consent and
  event kind rows (in this branch).
- Optional service later: `services/amalgam-research/` - receives opt-in batches.
  Not started this round.
- Saves: `<data_dir>/living/simlog.jsonl`, `<data_dir>/living/upload_consent.ron`,
  `<data_dir>/living/upload_queue/`.

**Tests before play:** local log never contains account UUID or player names;
opt-in off means zero network calls; online false means zero network calls;
rotation keeps the cap; delete removes all local log data; batch stays under a
size cap.

---

## 5. AI layer fit

### 5.1 The hard rule

**AI never decides stats, money, drops, saves or world state.** It does not run
the economy, family, invention, era or balance rules. Those stay deterministic
in `rtsim` and the server.

The AI layer has one job: turn a small, server-built **NPC card** of real facts
into a short spoken or written line. The server validates the line, limits its
size, and treats it as text at the end. If the model is missing, slow, crashes
or says something odd, the game uses a localized written bark and continues.

Enforcement is architectural, not a prompt promise:

- The AI process runs as a separate local worker. It receives only the card text
  and returns only text and audio bytes. It has no database path, no save path,
  no network permission and no write access to game folders.
- The server builds the card from the ledger. The model never sees raw saves.
- The server checks the returned text: max length, no URLs, no markup, no
  control characters, no command prefixes, locale-valid characters. Numbers in
  the reply are compared with the card; unreferenced numbers are stripped or the
  reply falls back to a bark. A reply with a forbidden pattern is dropped and
  logged as a fallback event.
- Hooks that change stats, money, drops or saves never exist in the AI module.
- The player can turn spoken AI off and keep written barks; the game stays
  fully playable with no model installed.

### 5.2 One shared offline model, one card per NPC

The game bundles one shared offline text model in the 1.5B-3B parameter range
(for example a Qwen 1.5B or Qwen 3B instruct model in a quantized file). Qwen is
the default family named in this plan; the worker reads a manifest, so a newer
compatible quantized model can replace it through a pack. There is no cloud
call.

The card is assembled per NPC at talk time and capped at a fixed size (about 250
tokens of facts):

```rust
// common/src/living/ai_card.rs (new)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NpcCard {
    pub schema_version: u32,
    pub npc_id: u32,
    pub name: String,
    pub role: String,             // job label, e.g. "Blacksmith"
    pub town: String,
    pub era: String,              // world era display name
    pub mood: CardMood,           // happy, grieving, hungry, angry, calm, afraid
    pub mood_reason: Option<String>, // "spouse_died" -> safe phrase key
    pub memory: Vec<String>,      // up to 5 short localized facts with day age
    pub world_clock: CardClock,   // year, season, day, hour, day period
    pub weather: String,          // Clear, Cloudy, Rain, Storm, snow, heat
    pub recent_events: Vec<String>, // up to 5 real event phrases in town
    pub relationship: Option<CardRelation>, // stranger, neighbor, friend, rival, player
    pub topic: CardTopic,         // Greeting, Trade, Rumour, Grief, Work, Era
    pub max_words: u8,            // 6..40, data by topic
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CardClock { pub year: u32, pub season: String, pub day: u64, pub hour: f32, pub period: String }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CardRelation { pub standing: String, pub last_meet_days: u32 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AiReply {
    pub request_id: u64,
    pub text: String,
    pub voice_id: Option<String>,
    pub audio_ref: Option<String>, // local cache file, WAV/OGG
    pub elapsed_ms: u32,
    pub used_fallback: bool,
    pub source: ReplySource,       // Model, Bark, Cached
}
```

Card rules:

- Facts only. No prompt can invent a price, a crime, a relationship or an event.
  If the card does not contain it, the model is told not to claim it, and the
  validator drops numeric claims that are not in the card.
- Memory and recent events are already localized phrases chosen from real
  ledger rows. The model rephrases them; it does not author new facts.
- Each NPC has a voice recipe: race, age, sex, personality and region map to a
  pitch/speed offset and one Piper voice file. The same card plus the same seed
  gives a stable style.

### 5.3 Voice in and voice out

**Voice in (player speaks):**

1. The player holds push-to-talk. `voxygen/src/voice.rs` already captures mono
   samples with CPAL. Add a local recording path that keeps samples in memory
   when the "talk to NPC" key is held (do not replace the existing player
   voice chat).
2. On release, the client sends no raw audio to any server. The local worker
   runs Whisper (speech-to-text) on the clip (`whisper.cpp` or a Rust binding)
   and returns text plus a language tag.
3. The client sends a normal text question to the server (`TalkToNpc` intent)
   with the recognized text. The server treats it like typed text: it maps to a
   fixed set of intents (greet, ask trade, ask news, ask work, ask family, ask
   era, ask direction, goodbye). Anything outside the intent set gets a polite
   fallback and never changes state.
4. The transcript is shown in the dialogue box before the reply so the player
   can see what was heard. Text input always works when speech is off or the
   microphone fails.

**Voice out (NPC speaks):**

1. The server sends the approved reply text and `voice_id` to the local worker.
2. Piper (text-to-speech) renders a short line with that NPC's voice preset.
   Audio is cached by `(text_hash, voice_id)` for common lines to save time.
3. The client plays the audio through the existing audio device path and shows
   subtitles from the same approved text. Subtitles are always on by default
   when voice is on.
4. If synthesis fails or exceeds the timeout, the reply is shown as text and a
   short bark plays from the existing sound system.

**2-4 second reply target:**

| Stage | Budget (warm) | Hard cap |
|---|---:|---:|
| Card build on server | 5 ms | 50 ms |
| Card to local worker (IPC) | 5 ms | 50 ms |
| Model time to first token | 300-900 ms | 2,000 ms |
| Text stream and validation | 100-700 ms | 1,500 ms |
| Piper first audio chunk | 150-600 ms | 1,000 ms |
| Audio start on client | 50 ms | 200 ms |
| **Total to first spoken word** | **0.6-2.4 s (target 2-4 s)** | **4.0 s** |

How the target is kept:

- The model runs with a small context, short output limit and a pre-warmed
  process; the worker starts with the game and keeps the model warm if the
  player enabled AI voice.
- Replies are short (`max_words` 6-40). The first sentence is streamed and can
  start TTS before the full reply ends.
- Common topics use a local line cache and templates first; the model is for
  variety, not the only path.
- A 4-second timeout always falls back to a written bark plus text. A slow PC
  gets a shorter `max_words` and cached lines.
- Latency is measured per stage and written to the local sim log as
  `AiReplyLatency` (no audio is stored).

**Written barks for combat:** combat never waits for a model. Every combat
bark is a short localized template or a pre-generated line, triggered by a real
event tag: `ally_hurt`, `ally_down`, `enemy_flee`, `victory`, `low_health`,
`guard_alert`, `grief_angry`. They are 1-5 words, data rows in
`assets/common/living_world/barks.ron`, with language keys. The model can
pre-generate extra variants into a local cache during calm time, tagged by
event and NPC voice; the server still validates and rate-limits them, and the
template is the fallback. Barks never include damage numbers or loot claims.

### 5.4 Install scan tiers and Custom AI Pack

The installer and the game settings run a hardware scan and propose one tier.
The scan does not change gameplay. Every tier is optional; the game runs with
no AI files (written barks and text only).

| Tier | Disk budget | Typical contents | Target hardware |
|---|---:|---|---|
| **Light** | **2 GB** | Qwen 1.5B quantized (about 1.0-1.2 GB), Whisper tiny/base (about 0.2-0.5 GB), 3 Piper voices (about 0.15 GB), manifest and cache reserve | 8 GB RAM, 2 GB VRAM or CPU-only, low-end laptops and handhelds |
| **Standard** | **5 GB** | Qwen 3B quantized (about 2.0 GB) or 1.5B with larger context, Whisper small (about 0.5 GB), 8-12 Piper voices (about 0.8 GB), cache reserve | 16 GB RAM, 4 GB VRAM, typical gaming PC |
| **High** | **9 GB** | Qwen 3B higher-quality quantization (about 2.5-3.2 GB), Whisper medium/large (about 1.5 GB), 20+ Piper voices (about 2 GB), pre-generated bark cache | 32 GB RAM, 8 GB VRAM, high-end PC |
| **Custom AI Pack** | player chosen | Any compatible Qwen-family GGUF model, Whisper model and Piper voices with a valid manifest | Any PC that meets the pack's own stated minimums |

Scan rules:

- The scan reads RAM, free disk space on the install drive, CPU features
  (AVX2/AVX-512), core count, and GPU memory when a supported backend is
  present. It shows the facts it read and the tier it suggests. It never
  enables AI by default.
- The chosen tier is shown with its download size and disk cost before any
  download. If free disk is below the tier plus a safety margin (default
  2 GB), the installer offers Light or "no AI pack".
- Tiers can be switched later in Settings. Old model files are removed only
  after the new tier is validated; a player can keep two tiers if disk allows.
- No AI pack is required to join or host a server. AI is local per client.
  Servers do not require clients to have a model; written barks always work.
- **Custom AI Pack:** a folder or archive with `ai_pack.ron`:

```ron
// Custom AI pack manifest (shape)
(
    schema_version: 1,
    id: "my_custom_pack",
    name: "My Custom AI Pack",
    version: "1.0.0",
    author: "Player",
    license: "CC-BY-4.0",
    min_ram_gb: 16,
    disk_mb: 6200,
    models: [
        (role: "chat", family: "qwen", file: "models/qwen-3b-q4.gguf", sha256: "…", size_mb: 2100),
        (role: "stt", family: "whisper", file: "models/ggml-small.bin", sha256: "…", size_mb: 500),
    ],
    voices: [
        (id: "blacksmith_old", piper_file: "voices/old_man.onnx", sha256: "…", size_mb: 60),
    ],
    max_words: 40,
)
```

  The loader checks the manifest, hashes, file roles, size, and that the files
  are local. It does not execute scripts from a pack. Missing or invalid files
  disable the pack and fall back to written barks. A custom pack never changes
  gameplay rules.

### 5.5 Files and modules - Part 5

**Exists (reuse, different purpose):**

- `voxygen/src/voice.rs`, `common/src/player_comm.rs` - CPAL capture and playback
  for player proximity voice. Add a separate NPC talk path, do not break this.
- NPC text dialogue: `rtsim/src/rule/npc_ai/dialogue.rs`, `common/src/rtsim.rs`
  (`Content`, `Dialogue`), `common/src/villagers.rs` (`voice_line`), locale FTL
  files under `assets/voxygen/i18n/`.
- `common/src/weather.rs` and `common/src/resources.rs` - weather and clock for
  the card.
- `server/src/data_dir.rs` - local data folder for model and cache files.
- `installer/Amalgam-Setup.nsi`, `scripts/build-windows-installer.ps1` - existing
  installer to add the scan step to.
- `common/src/engine/asset_budget.rs` - existing budget helper pattern.

**New:**

- `services/amalgam-ai/` (new local sidecar Rust binary) or `tools/living-ai/` -
  wraps llama.cpp, whisper.cpp and Piper; speaks a small local IPC protocol;
  no network, no save access.
- `common/src/living/ai_card.rs` - `NpcCard`, `AiReply`, validation rules.
- `common/src/living/barks.rs` - bark event tags and lookup.
- `server/src/living/ai.rs` - builds the card, sends request, validates reply,
  enforces timeout and fallback, logs latency.
- `server/src/living/barks.rs` - server-side bark selection from real events.
- `server/src/living/ai_capability.rs` - explicit allow-list and tests that the
  AI path has no call sites into stats, coins, loot tables or save functions.
- `voxygen/src/living/ai_voice.rs` (new) - push-to-talk to Whisper, Piper
  playback, subtitle sync, local cache.
- `voxygen/src/hud/dialogue_voice.rs` (new) - talk UI with transcript, reply,
  subtitles and fallback indicator.
- `voxygen/src/hud/settings/ai_tier.rs` (new) - tier scan results, switch,
  custom pack install/remove, disable AI.
- `assets/common/living_world/ai_tiers.ron` - Light/Standard/High/Custom rows
  (draft in this branch).
- `assets/common/living_world/npc_voices.ron`, `barks.ron` (next round).
- Installer changes: `installer/Amalgam-Setup.nsi`,
  `scripts/build-windows-installer.ps1` add a read-only hardware scan page.
- Model files live in `<user_data>/amalgam/ai/<tier>/` (outside saves), with
  `ai_pack.ron` for custom packs.

**Tests before play:** timeout fallback under 4 s; forbidden output is rejected
before TTS; AI module has no write handle to saves; speech off still shows
barks and text; scan never downloads without confirmation; invalid custom pack
is rejected without touching saves.

---

## 6. Mods

### 6.1 Plain rules

There are three kinds of content:

1. **Official content packs:** made by Amalgam, signed/checksummed, versioned
   with the game, same data format as mods. They can add items, blocks,
   recipes, NPC jobs, barks, buildings and quests. They are tested with the
   base game at release.
2. **Player mods:** folders under `mods/<id>/` with `mod.ron`, content files and
   optional hooks, as today. A mod can add or override content by id, in load
   order. A broken mod is skipped with a plain reason and the game keeps
   running.
3. **Modpacks:** a single manifest that lists mods and official packs with
   versions, sources, checksums, dependencies, conflicts and load order. A
   player enables a modpack once; the launcher/Mods screen can fetch or verify
   the listed local folders and show what is missing. A modpack is shareable as
   one small file.

**Mods never touch saves.** This is a hard rule made true by design:

- The base game owns the save files (`db.sqlite`, `living/state.ron`,
  `kingdoms/state.ron`, `rtsim/data.dat`, `villagers.json`) and their schemas.
  Mods get no file path to them, no save-write API and no database handle.
- A mod hook is a pure callback on game events. It can return content changes
  (for example a block id or extra drop row) and read public state. The server
  applies the result and persists only values that are valid under the base
  game's schema. A mod cannot write a save byte, a coin balance, an NPC record
  or a prototype record directly.
- Existing `HookPoint::OnSave` must be narrowed before the living layer ships.
  It currently advertises "before and after the world is saved". In the new
  design it becomes a read-only notification for UI/logging, or the save event
  is removed and mods use `OnWorldSavePreview` with read-only data. Only the
  base game writes the file, and it writes the same file with or without mods.
- **Tombstones for mod content:** a save may refer to a mod item, NPC job or
  block. On load, if the mod is missing, the record is kept as a read-only
  "orphan" snapshot (id, display key, essential numbers) and the game does not
  crash. If the mod is re-enabled, the record reconnects. The base game never
  rewrites the save to delete mod data and never requires a mod to load a save.
  A save can always be opened with zero mods and keeps its world, NPCs, coins
  and era.
- **Server-side rules:** a server declares its mod list and hashes. A client
  with a different required content set is told what is missing; optional
  cosmetic packs do not block join. Folder mods are currently loaded only in
  the client UI path, so server enforcement and content sync are new work.
- **Safety:** checksums and signatures for modpacks, path escape blocking
  (already in `common/src/mods.rs`), size caps, no native code in data mods,
  and WASM plugins stay capability-based as described in `plugin/README.md`.
  A modpack manifest never runs scripts during install.
- **No marketplace requirement:** player mods can be shared as files. Official
  curation is separate.

### 6.2 Folding the best content into the base game every 6 months

Twice a year (review windows on January 1 and July 1) the Amalgam team reviews
the best official-pack and player-made content and can fold it into the base
game:

- **What can be folded in:** NPC packs (new jobs, routines, names, family
  stories), buildings and town pieces, items and invention parts, recipes,
  machines, barks and voice scripts, localization and small QoL mods.
- **Entry rules:** the creator opts in and grants a compatible license; content
  passes the same data checks and balance checks as base content; no copied
  IP; no performance regression; text has localization keys; save IDs stay
  stable so existing mod saves still match.
- **Review:** a public list of candidates, a playtest check, and a short
  decision note. The best set is merged into the base content tables under a
  new base version. The original mod remains usable and credited.
- **Credit:** creator name in `assets/credits.ron`, changelog note and in-game
  content credit. A pay/royalty policy is separate and needs an owner decision;
  folding in never requires giving up the right to use the mod.
- **Save promise:** folding in is additive. Existing worlds keep their era and
  NPC records; new base content uses new ids or identical ids with compatible
  data. Mod data in old saves is still handled by tombstones.

### 6.3 Data shapes

```rust
// common/src/living/modpack.rs (new)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModPackManifest {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub license: String,
    pub game_version: String,          // compatible base version range
    pub official: bool,
    pub save_policy: SavePolicy,       // must be ContentOnly
    pub description_key: String,
    pub mods: Vec<ModPackEntry>,
    pub load_order: Vec<String>,
    pub conflicts: Vec<ConflictRule>,
    pub save_isolation: SaveIsolation,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveIsolation {
    pub writes_save_files: bool,       // must be false
    pub stores_state_in_mod_folder: bool,
    pub orphan_tombstones_required: bool,
    pub requires_server_sync: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavePolicy { ContentOnly }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModPackEntry {
    pub id: String,
    pub version: String,
    pub source: ModSource,             // Folder, OfficialPack, LocalArchive
    pub folder: Option<String>,        // relative path inside mods/ or official packs
    pub checksum: String,              // "sha256:…"
    pub required: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConflictRule {
    pub a: String,
    pub b: String,
    pub reason: String,
}
```

Draft modpack example: `assets/common/living_world/modpack_example.ron` (in this
branch). It shows one player mod plus one official pack, checksums and load
order.

Save-isolation tests that must exist before play:

- Enable a mod that adds items and jobs, play, save, disable the mod, load the
  same save with zero mods: world loads, NPCs and coins match, orphan rows are
  readable and no crash occurs.
- Enable a mod whose hook raises a mob's stats, save, remove the mod: saved
  stats and integrity match the base rules.
- A malicious manifest with `../` paths, a missing checksum, a script file or a
  `save_policy` other than `ContentOnly` is rejected before load.
- Save file bytes before and after a mod load cycle are identical when no game
  action happened.

### 6.4 Files and modules - Part 6

**Exists (reuse):**

- `common/src/mods.rs` - `ModManifest`, `ModContentRefs`, `ModPreferences`,
  `ModTables`, `load_mods`, safe relative path check, broken-mod skip, load
  order, hooks list.
- `mods/copper_lantern/` - working sample mod folder.
- `voxygen/src/hud/mod.rs` (Mods screen, around line 1868), `voxygen/src/main.rs`
  (mod load at start), `voxygen/src/settings/mod.rs` (`settings.mods`).
- `plugin/wit/veloren.wit`, `plugin/examples/`, `common/state/src/plugin/` -
  WASM plugin capability base.
- `assets/credits.ron`, `docs/amalgam/ASSET_AUDIT.csv` - credit pipeline.

**New:**

- `common/src/mods.rs` changes (later round): `save_policy`, checksum/signature
  fields, `ModPackManifest`, conflict report, orphan/tombstone content types.
  Narrow `HookPoint::OnSave` to read-only.
- `common/src/living/modpack.rs` - modpack manifest, resolver, verifier.
- `server/src/living/mod_guard.rs` - server-side mod manifest check, client
  content handshake, no save write access for mod hooks.
- `server/src/living/orphans.rs` - tombstone/orphan record store in
  `living/state.ron` (references only, no mod writes).
- `voxygen/src/hud/mods/pack.rs` (new) - modpack enable/disable/verify screen.
- `assets/common/living_world/modpack_example.ron` - draft example (this branch).
- `assets/common/living_world/official_packs/` - official content pack manifests
  (next round).
- `scripts/` - a check script for modpack schema, checksums and path safety;
  a fold-in review checklist under `docs/amalgam/`.
- Save rule: saves stay in base files only; `living/state.ron` gets an optional
  `orphans` table with base-owned snapshots.

**Tests before play:** save loads with zero mods; bad pack rejected; official
pack and folder mod conflict report; checksum mismatch stops load; no hook can
reach save files.

---

## 7. Top 10 gaps found in the current code

These are the main real gaps I found while reading the code on `e9bf134`. They
are ordered by impact on this plan.

1. **rtsim has no personal life state at all.** `rtsim/src/data/actor.rs` stores
   only `home`, `faction`, `role`, `seed`, `presence`, `personality`,
   `sentiments`, `job: Hired|Quest` and `known_reports`. There is no age, family,
   coins, storehouse, routine, mood or memory.
2. **rtsim data is hard-purged on version mismatch.** `rtsim/src/data/mod.rs`
   (`CURRENT_VERSION = 11`) and `server/src/rtsim/mod.rs` discard state on a
   version change or load error. A long-lived 10-20 year world needs a
   versioned, migratable living ledger that is not tied to this purge path.
3. **Villager economy resets on spawn.** `server/src/sys/villagers.rs:build_inventory`
   gives a trader 600 coins and the full static `TradeOffer.stock` every time
   the entity spawns, and `villagers.json` saves only `alive` and `last_pos`.
   There is no persistent shop stock, coin balance, wage, consumption or debt.
4. **No NPC family, marriage, inheritance, ageing or grief model exists.**
   `common/src/villagers.rs` has fixed job rosters and one shared schedule
   template. `common/src/kingdom.rs` has `villagers: u32` counters and a shared
   kingdom `storehouse`, not personal households, wills or relationships.
5. **The existing tech era is per-character, not per-world, and is a different
   ladder.** `common/src/tech_era.rs` and `assets/common/tech_eras.ron` use
   `Stone, Bronze, Iron, Steel, Arcane` with boss kills and small material costs,
   saved per character in `V77__character_tech_era.sql`. There is no world clock
   year, world research pool, teaching count or saved per-world
   `SteampunkMedieval -> Electricity -> Combustion -> Modern` state.
6. **Invention stops at fixed modular weapons and recipes.** `common/src/comp/inventory/item/modular.rs`
   supports only one modular base (`Tool`), one primary plus one secondary
   component, and fixed asset recipes. There is no multi-slot grammars for
   blades/guards/grips, carts or engines, no 3-rule balance gate, no preview
   card, no prototype/test/publish lifecycle, no teaching, and no trade spread.
7. **Trade and market are not a real ledger.** `common/src/trade.rs` has player
   barter and `TradePricing`; `common/src/villagers.rs` has static offers and one
   local multiplier; `world/src/civ/econ.rs` is `dead_code`. `rtsim` has no
   trade, price, stock or caravan state, and kingdom caravans in
   `server/src/kingdom.rs` are a separate narrow counter.
8. **No local simulation log, consent, or safe upload path exists.** Server
   metrics are Prometheus counters for operators (`server/src/metrics.rs`). There
   is no local event log with rotation, no redaction, no opt-in consent screen,
   no online-only upload queue and no delete/export control.
9. **No AI runtime exists, and the only voice code is player proximity chat.**
   There are no LLM, Whisper or Piper dependencies in any `Cargo.toml`;
   `voxygen/src/voice.rs` captures and plays player voice over `player_comm`.
   There is no NPC card, no reply validator, no latency budget, no combat barks
   and no install tier scan or Custom AI Pack.
10. **Mods are not save-isolated and have no modpack format or server
    enforcement.** `common/src/mods.rs` has a mod folder loader with hooks,
    including an `OnSave` hook, but content merges are loaded only in the client
    UI/start path (`voxygen/src/main.rs`, `voxygen/src/hud/mod.rs:1868`), there
    are no checksums, dependencies, conflicts, modpacks, orphan records, or
    server mod handshake. A save that references a disabled mod has no
    tombstone path today.

Smaller but still real gaps noticed: `DaySchedule` has only `Home`, `Work`,
`Social` (no meal, market, bed blocks); `common/src/villagers.rs` voice lines
are hardcoded English strings; `server/src/kingdom.rs` NPC job list differs from
`common/src/villagers.rs` jobs; and the `assets/common/tech_eras.ron` cost is a
small item list, not a research-point system.
