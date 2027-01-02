# Amalgam: The Shattered Realms - Crowns & Charters

**Kingdoms, structures, and living simulation**  
**Status:** working expansion design, version 1.0  
**Date:** 2026-12-31  
**Companions:** [GAME_VISION.md](GAME_VISION.md), [EXPANSION_ATLAS.md](EXPANSION_ATLAS.md), [TECH_ROADMAP.md](TECH_ROADMAP.md), [PROVENANCE.md](PROVENANCE.md)

---

## 0. The idea in one page

Amalgam already inherits a world that simulates more than the player sees: Veloren's rtsim tracks settlements, factions, resources, quests, reports, and NPC behavior. Crowns & Charters makes that simulation **visible, lovable, and ownable**.

- **Crowns** are NPC kingdoms. They have rulers, courts, laws, treasuries, building projects, moods, envoys, and long memories. They build, trade, argue, celebrate, and occasionally fight - and players can see why.
- **Charters** are player-founded kingdoms. Players earn or are granted a charter, choose a surveyed site, raise a settlement from a camp to a wonder, write limited laws, manage a transparent treasury, appoint officers, and negotiate with NPC crowns and other player kingdoms.
- **Structures** are the physical body of both. A granary that exists in the simulation is also a building players can walk into, defend, repair, or find weathered after a storm. Construction happens in visible stages.
- **Simulation** ties it together. Nothing is a menu-only number: every kingdom decision should eventually show up somewhere in the world, in prices, projects, caravans, dialogue, banners, events, or ruined walls.

**The emotional promise:** *You do not just play in a kingdom. You can help one grow, serve one, found one, or change one - and the world remembers.*

**Core rule:** kings and councils exist to create stories, not chores. No daily upkeep guilt, no pay-to-win titles, no surprise wars, no offline destruction, no forced citizenship, no taxes on new players.

### Release sequencing

| Release | Kingdom scope | Structures | Simulation depth | Required gate |
|---|---|---|---|---|
| **1.0 / Wave 0** (Phase 6) | **NPC Kingdoms v1 (bounded Crown Ledger):** three launch crowns; 1 ruler + 1 steward NPC each; 1 public-works chain per crown with 3 visible stages; 1 repeatable service action; 3 standing bands (Guest/Friend/Honored); Crown tab + "Why?"; no player kingdoms, full Crown Engine, inspector, or warfare | 9 authored public-works stage upgrades in launch hubs and mission sites | One progress/treasury counter, standing, stage and "Why?" state per crown; save/load safe; no multi-need AI, laws, taxes, LOD layers, or successions | Gate 4.5 costed floor plus Phase 6 metrics |
| **Wave 1** | **Crowns & Charters v1:** player kingdoms beta through charters; NPC diplomacy (gifts, trade pacts); roles, taxes, edicts, succession v1 | Tiers 1-3 for charters and NPC growth; more blueprints and culture variants | Player kingdom ledger, project stages, envoys, NPC court reactions, caravans; no offensive wars | Wave 1 business case; Phase 6 metrics still green |
| **Wave 2** | **Crowns & Charters v2:** full NPC diplomacy, dynasties/succession, opt-in kingdom wars and defense campaigns, embassies, consent-based trade and defense pacts | Tier 4 wonders; walls, keeps, docks, airship docks, libraries, festivals, border forts | Active diplomacy, war windows, campaign objectives, caravans, territory influence, dynasty events | Wave 2 business case; stability and moderation health |
| **Wave 3** | **Crowned Realms:** wonders tied to realm endgame, dynastic chronicles, inter-kingdom councils, Unmade crisis campaigns | All realms have their wonder set and culture blueprints | Multi-kingdom crisis campaigns, long-arc dynastic memories, high-fidelity structures | Wave 3 business case; live cadence healthy |
| **Wave 4** | Cross-server diplomacy and shared chronicles | Shared wonder blueprints and server-specific variants | Server-mesh experiments and shared world arcs | Only after server identity, economy ledgers, and social graph are proven |

**Why so late?** Full player kingdoms, warfare, and persistent structures sit on top of identity, economy, anti-grief, moderation, and server stability. Putting them in 1.0 would break the first-hour discipline that makes the rest possible. NPC Kingdoms v1 gives 1.0 the living-world feeling with a bounded, testable scope.

### Part 1 implementation snapshot (2026-12-31)

A bounded first slice of player kingdoms now exists in the server and shared data layer, ahead of the full Wave 1 plan:

- **Founding and claim:** a player places a Kingdom Banner (`common.items.blocks.kingdom_banner`, crafted at a crafting bench) to found a kingdom and claim a square around it. Claim half-extent defaults to 24 blocks (8-48 allowed), claims need a 16-block gap, and one claim per player is the default. Claim state saves to `<data_dir>/kingdoms/state.ron` and survives restart.
- **Kingdom record and panel:** name, owner, members and roles (owner, officer, member), treasury, level, storehouse, claim, farms, and villagers. The Kingdom panel opens from the banner or the `]` key; `/kingdom` commands handle info, invite, accept, decline, officer, demote, rename, resize, recruit, and leave.
- **Permissions:** the existing terrain edit policy now checks claims. Only the owner and officers of the claim can place or break blocks inside it; other players get a clear localized refusal. Admin build mode still bypasses claims. Placing a banner outside claims is allowed even under the default restrictive edit policy.
- **Farms and daily yield:** Farm Plot items (`common.items.blocks.farm_plot`) can be placed only inside the placer's own claim up to a cap. Villagers are recruited as NPCs. At each day boundary, each farm worked by one villager pays data-driven treasury coins and a storehouse item once per day. Rules and values live in `common/src/kingdom.rs` and `assets/common/kingdom/config.ron`.
- **Part 5 (trade, caravans, dynasties, contracts, and tax, 2026-12-31):** another claim in trade range can be offered a trade pact from the kingdom panel; the other side accepts it from its panel. A signed pact sends a merchant caravan NPC from one capital to the other on a day timer; on arrival it pays both treasuries and delivers its goods to the receiving storehouse. A player at war with either owner can hit the caravan once to take part of its goods, and both owners are told. Every kingdom has a dynasty name, a ruler line, one heir chosen from members, abdication to hand over the crown, and automatic succession when the ruler is offline past `heir_absent_days`. A Town Hall opens a 3-job contract board (deliver goods, kill a realm mob, mine a node), each paying coins and replaced by a new job when completed. A tax-rate slider raises farm coin yield but lowers happiness; villager growth stops below the happiness gate. State persists in `state.ron`; panel, logs, notices, and errors have English text and English stopgap text in all 43 locales; server tests cover trade, payout, raid, succession, contracts, and tax.
- **Part 4 (kingdom wars, 2026-12-31):** the Kingdom panel can declare war on another claim in sight for a treasury cost, with a message and log line in both kingdoms, and can make peace from the same panel. Each kingdom can be at war with one kingdom at a time. A Rally Army action gathers up to 8 units at the town hall and walks them as a group to the enemy war claim. Attacking members can mine the enemy war claim at a slower hit rate; every breakable block taken raises the siege score and calls the defender's units to fight. At the capture score the claim flips to the attacker with its buildings, farms, and villagers, and the old owner is told; a lost capital moves to the next town with a Town Hall, or the kingdom falls with no town left. A war that reaches its day limit ends with the defender keeping the land. Tests cover declare/peace, rally, siege score, capture, capital move, and both war limits.
- **Part 3 (live villagers, armies, storage, and status, 2026-12-31):** the counters are now real in the world. Villagers grow, recruit, and restore as spawned farmer NPCs inside the claim; each one walks to its job (farm plot, the claim well at the Town Hall/claim center, or the storehouse/capital). When a tracked villager dies, the villager count drops and the panel updates; villagers removed only by chunk unload keep their count and respawn when a player returns. Recruited Militia, Archer, and Knight NPCs apply their panel stat line to live combat: exact health, armor reduction from defense (`def / (60 + def)`), and attack damage normalized against the base hit damage of the weapon the unit actually spawned with, so one primary hit equals the attack stat; equipment armor and random skills are removed so the numbers cannot drift. Persisted units respawn after a restart and unloaded units respawn without leaving the roster. A dead unit is removed from the roster and the panel updates. Claim-block edits by outsiders and damage to a villager by an outside player (including a lethal hit, processed before death reconcile) log the claim attack and call the nearest units within `claim_defense_radius` (default 64 blocks, up to `max_defenders_per_attack`, default 3) to target the attacker from the villager's real position; kingdom members do not call units on their own claim. The Storehouse Upgrade adds `storehouse_upgrade_capacity` (default 100) to `base_store_capacity` (default 100), daily yield is clamped to free space, and the panel shows storage used/total. A status row shows what is short (villagers, treasury, or upkeep) and hovering it explains why. New text keys are in English and as English stopgap in all 43 locales; server tests cover spawn/death reconcile, unloaded respawns, live unit stats, and store capacity.
- **Part 2 (towns, growth, armies, 2026-12-31):** a Town Hall (`common.items.blocks.town_hall`) placed by the owner inside the claim sets the capital and adds two villager slots. Farms and the Town Hall set villager capacity (up to the claim cap of 8); villagers grow daily and take farm, water, or storehouse jobs. A Town Hall plus 4 villagers raises the claim to town level 2, unlocking one Barracks and one Storehouse Upgrade. At the Barracks, owners and officers recruit Militia, Archer, or Knight (cost, daily upkeep, attack/defense/health stat line, squad cap 3); units spawn as tamed followers of the owner and their summed defense is reported when an unauthorized edit attacks the claim. The kingdom log records Founded, CapitalSet, LevelUp, UnitRecruited, and ClaimAttacked lines. Building and unit names are in all 43 locales (English stopgap).
- **Not yet included:** NPC crowns, charters/surveyed plots, editable laws and taxes, full diplomacy and alliances, siege engines, structure blueprints, villager work animations, and full Wave 1 UI/admin tooling.

---

## 1. What is a kingdom?

A **kingdom** is a political community with a seat, a ruler or council, a treasury, laws, a claim on land, and a story. The design uses "kingdom" broadly: a hereditary crown, an elected council, a merchant league, a guild republic, a herding march, or a circle of wardens are all kingdoms in the simulation.

| Entity | What it represents | Key data |
|---|---|---|
| **Kingdom (polity)** | The political community | Name, government type, culture, realm, capital, ruler/court, treasury, legitimacy, stability, military, specialties, claims, laws, active projects, relations, chronicle |
| **Crown / Seat** | The office of rule and its title | Title, succession rule, regalia, court seats, current holder, heir/next election |
| **Court / House** | The people and interests around the ruler | Steward, marshal, envoy, loremaster, guildmaster; noble or civic houses with agendas and influence |
| **Settlement / Holding** | A physical place within a claim | Site ID, population, prosperity, loyalty, security, structures, plots, tax base |
| **Plot** | A pre-surveyed building site | Coordinates, tier ceiling, allowed categories, resource affinity, adjacency rules, owner |
| **Structure** | A building with physical and simulation presence | Blueprint, tier, condition, stage, jobs, services, defense, outputs, upkeep |
| **Project** | A construction, upgrade, or repair in progress | Costs, labor, stages, ETA, contributors, treasury allocation, priority |
| **Law / Edict** | A limited, transparent policy | Effect, duration/cooldown, who it affects, public explanation |
| **Treaty / Dispute** | A relationship between kingdoms | Type, terms, expiry, obligations, current tension |
| **Caravan / Route** | Moving goods and people between settlements | Goods, escorts, risk, origin, destination, revenue |
| **Envoy** | A diplomat on a mission | Origin, destination, purpose, progress, player interaction |
| **Chronicle entry** | A recorded deed or decision | Timestamp, actor, public/private flag, Saga hooks, summary line |

### Government types

| Government | Who rules | Strength | Weakness | Examples |
|---|---|---|---|---|
| **Hereditary crown** | A royal line with an heir | Fast decisions, clear succession, strong identity | Bad heirs, court intrigue, succession crises | The Ember Crown of Cinderfall |
| **Elective council-monarchy** | A first binder/council chosen by peers | High resilience, shared ownership | Slow decisions, faction bargaining | The Hearthbinders of Hearthwake |
| **Elder council / wardenship** | Keepers of memory and land | Deep legitimacy with locals, long view | Slow to react, resistant to change | The Moonroot Court of Veilwood |
| **League of shelters** | Wardens of settlements vote by need and contribution | Mutual aid, resilient in crises | Hard to coordinate offense, border disputes | The Lantern League of Frostmere |
| **Guild republic** | Chartered guilds weigh votes by contribution | Industrial, mercantile, inventive | Corruption, inequality, guild deadlock | The Delvers' Compact of Hollowroot |
| **Harbor principality** | Captains and tide-callers elect a prince/princess | Trade wealth, naval reach | Fragile coalitions, storm dependence | The Tidewright Principality of Drowned Meridian |
| **Sky council** | Captains and chart-makers | Mobility, exploration, charters | Thin territory, feuds over routes | The Windward Concord of Skyreach |
| **High march / horde** | Clan marshals elect a High Marshal for a season | Fast, mobile, merit-based | Seasonal loyalty, leadership turnover | The Starwarden March of Starfall Steppe |
| **Anti-crown cells** | Blank Choir cells with no single capital | Hard to defeat, decentralized | No mutual aid, fragile coordination | The Blank Choir of The Unmade |

### Server rulesets

Kingdoms must support different tastes. A server's ruleset is set at world creation and shown before joining:

| Ruleset | What it enables | What it disables |
|---|---|---|
| **NPC only** | NPC Kingdoms v1+; players serve, trade, and petition | Player-founded kingdoms; kingdom wars |
| **Charters (PvE)** | Player kingdoms, economy, projects, diplomacy and pacts | Offensive kingdom wars; forced PvP |
| **Open crowns (opt-in PvP)** | Everything above plus declared, scheduled kingdom wars and defense campaigns | Surprise PvP, offline raiding, spawn camping |
| **Calm realm** | NPC courts may be disabled or kept as background flavor | Player charters, wars, structure damage from conflict |

Official Amalgam servers default to **NPC only** at 1.0 and **Charters (PvE)** for the Wave 1 beta. Opt-in war servers are clearly labeled.

---

## 2. NPC kingdoms (Crowns)

### 2.1 What a player sees

- **In the capital:** a ruler or their steward holding court, a court chamber, heralds, banners, a project board, an envoy desk, and NPC dialogue that references current priorities ("The crown is raising a granary; bring timber and earn the binder's thanks").
- **In the world:** physical public works in visible stages, changing town services, new caravans, repaired bridges, festival decorations, or weathering after a storm.
- **In the UI:** a **Realm / Crown** tab showing the ruler, capital, government, culture, current priorities, public projects, player standing, and one clear petition or service action. A map layer shows capitals and broad cultural influence; it does not clutter the map with agents.
- **In story:** an authored ruler and court for each launch realm, plus a public-works chain that can be completed through ordinary play (quests, crafting, deliveries, storm defense). No mandatory daily check-in.

### 2.2 Launch crowns (1.0)

| Crown | Realm | Ruler and court | Government | Current priority arc | Structure focus |
|---|---|---|---|---|---|
| **The Hearthbinders** | Hearthwake Reach | First Binder and a council of five: steward, span-warden, forge-master, boatwright, lore-keeper | Elective council-monarchy | Rebuild the Broken Span walkway; restore hub lanterns and docks | Lantern waystations, docks, workshop, bridge scaffold |
| **The Ember Crown** | Cinderfall Marches | The Kindled Sovereign, a forge-priest court, and two guild voices | Hereditary crown with guild counsel | Stoke the Anvil That Fell; improve forge roads and heat vents | Forge hall, caravan post, vent wardens, heat-safe storehouse |
| **The Moonroot Court** | Veilwood | The First Warden and a council of lore-keepers, herbalists, and path-wardens | Elder council / wardenship | Reopen the Moonroot paths; restore moon-lantern wards in the mist | Moon-lantern shrines, herb hall, root lift, quiet archive |

Each launch crown gets exactly the bounded 1.0 sheet in section 7.1: 1 ruler NPC and 1 steward NPC (other court seats are text-only), 8-12 authored dialogue lines in total, 1 public-works chain with 3 visible stages, 1 repeatable service action, 3 standing bands (Guest/Friend/Honored), and a Crown tab with a "Why?" explanation. Additional court roles, multiple priorities, ranked petitions, two active laws, envoy chains, and 4-6 upgrades per crown belong to Wave 1 NPC expansion, not 1.0.

### 2.3 Standing and service

Every player has a **standing** value with each crown, separate from global renown. Standing rises through public works, petitions, storm aid, protected caravans, and respectful diplomacy; it falls through hostile acts, broken agreements, or attacking that kingdom on a consenting PvP server.

| Standing band | What unlocks | What it does not unlock |
|---|---|---|
| **Guest (1.0)** | Basic services, rumor dialogue, public project donations | Any authority over crown projects |
| **Friend (1.0)** | Crown vendor discounts, the repeatable service action, access to the public-works board | Land, titles, or command |
| **Honored (1.0)** | Title, an advisory vote on the crown's next-priority poll, house access | Kingship or treasury access |
| **Office (Wave 1+)** | Court office (e.g., Crown Envoy, Storm Warden, Master Artisan), special commissions, envoy errands, a desk in the court | Ownership of the crown; players cannot seize an NPC crown in v1 |
| **Chartered (Wave 1+)** | The crown may endorse a player charter (Wave 1+) or sign a formal pact (Wave 2) | Automatic permission to ignore server rules or other players |

**Reputation memory:** standing changes are logged with a reason and source. Crown dialogue and envoys remember recent service or betrayal. At the same time, players cannot be permanently locked out of 1.0 story content: service paths always exist.

### 2.4 From the 1.0 Crown Ledger to the full Crown Engine

**1.0 ships the bounded Crown Ledger, not the full engine.** Each launch crown has a treasury/progress counter, one active public-works chain of three visible stages, standing, and a "Why?" line. Slow NPC baseline progress plus player donations and one repeatable service action advance the stage. The Crown Ledger saves and reloads cleanly and is benchmarked at 3 crowns and 9 stages. It has no multi-need AI, multiple project queue, laws, taxes, diplomatic agents, LOD layers, or inspector. Those belong to the Wave 1+ Crown Engine.

The full Crown Engine (Wave 1+) thinks on a slow, visible cycle. It does not need a generative language model; the loop is deterministic rules plus authored content. Note that rtsim 0.18.0 has no treasury, tax, price, stockpile, trade, caravan, or project state; the kingdom layer and its resource/economic inputs are new work, even where they reuse rtsim sites, factions, reports, and existing trade/pricing data.

1. **Assess needs.** Food, materials, coin, security, legitimacy, stability, population, trade access, storm damage, and active obligations.
2. **Set priorities.** The ruler's traits, court agendas, government type, culture, and recent events weigh priorities: build, trade, fortify, festival, research, diplomacy, recovery.
3. **Choose a project or policy.** A project must have a surveyed plot, a blueprint, a costed basket of materials, and a visible justification in the "Why?" panel ("Grain reserves are low; the steward proposes a granary").
4. **Fund and staff it.** Treasury pays part; NPC builders and suppliers contribute; players can donate, take contracts, or escort caravans to accelerate. Projects never extort or halt player progress.
5. **Resolve events.** Storms, shortages, envoys, court disputes, festivals, and neighboring relations generate events; the court reacts according to its laws and temperament.
6. **Write the chronicle.** Major choices produce public chronicle entries, town dialogue, structure changes, and Saga hooks.

**Full Crown Engine simulation layers (Wave 1+):**

| Layer | When active | Updates | What is simulated |
|---|---|---|---|
| **Near** | A player is within the settlement/region | Real-time or short ticks | NPC routines, construction stages, caravans, court NPCs, structure services |
| **Active** | No player nearby, but kingdom is active | Coarser ticks (game minutes/hours) | Treasury, resources, project progress, standing, court events, trade |
| **Dormant** | Distant or long inactive | Daily/multi-day catch-up ticks | Coarse needs, projects, diplomacy, succession, decay, with deterministic catch-up rules |

**Full Crown Engine targets (measured, not assumed):**

- 1.0 v1 benchmark: 3 crowns and 9 public-works stages save/reload cleanly with a trivial measured tick cost.
- Wave 1 benchmark: 5 NPC crowns, 3 player charters on one server, and 100 structures stay within the server tick budget in the test scenario.
- Wave 2-3 stress scenario: 30 active polities (NPC and player, across the test cluster) and 100 structures stay within 1% of the server tick budget.
- A full save/load restores the same project progress, treasury, standing, and structure conditions, with zero duplicate grants.
- A 30-day catch-up produces explainable state: no phantom projects, no impossible treasuries, no vanished heirs.
- Every large state change in the UI has a "why" entry generated from the same data.

### 2.5 Laws, trade, and diplomacy (Wave 1+)

- **Laws:** each crown has two or three active policies with transparent effects, such as **Open Granaries** (lower food prices, higher stability cost when reserves are low) or **Forge Levy** (faster forge projects, higher material demand). Players see the effect, the affected groups, and when it was enacted.
- **Trade:** settlements have specialties. NPC caravans move goods between settlements and trade partners; players can escort, supply, or trade at destination prices. Shortages are visible before they become punishing.
- **Diplomacy (Wave 1-2):** relations run from hostile to allied. Treaties include trade pacts, non-aggression, defensive pacts, and culture exchanges. NPC-to-NPC tension produces envoys, border closures, and skirmish events; full offensive war exists only under the server ruleset and is scheduled with notice.
- **No surprise punishment:** a crown that is about to restrict trade, raise a levy, or close a border announces it through in-world heralds and the Crown tab at least a full in-game day ahead, with a way to influence the decision.

### 2.6 Succession and dynastic memory (Wave 2+)

- Rulers have a title, a house, an heir or election cycle, and a reign chronicle. Their traits come from authored templates and are visible in court UI.
- When a ruler dies, retires, or is removed, the government type resolves succession: hereditary heir, council election, guild vote, or captain vote. A regency handles minority/absence.
- A succession is an event chain, not a random stat swap: court factions campaign, players can support a candidate through service or petitions, and the outcome changes priorities.
- In 1.0, succession is light-touch: authored rulers do not vanish into chaotic regime changes; a ruler's priorities can shift via authored events. Full succession arrives in Wave 2.

---

## 3. Player kingdoms (Charters)

### 3.1 Founding: from service to charter

A player does not buy a kingdom. The charter is an earned, server-recognized social contract.

**Prerequisites (Wave 1 beta; tune at Gate 4.5):**

- Reach mid-game renown and complete at least one crown service chain (or an equivalent charter service on custom servers).
- Be attested by a founding group: at least three named players in good standing, or a registered guild/company. Solo founders may petition with a higher resource pledge; they still need one witness.
- Secure a **Charter**: granted by an NPC crown at Honored standing (or higher, with a petition), by a guild coalition, or by a server admin for community events.
- Choose a surveyed **frontier or restoration plot** that is unclaimed, not blocking starter zones, dungeons, roads, or another settlement's access.
- Assemble the founding materials (tier-1 construction costs) and raise a **Charter Stone**.

**Founding flow:**

1. **Petition** at a crown's court or a charter registrar. The UI explains requirements, costs, and the plot options.
2. **Charter granted.** Choose settlement name, realm, government type, founding colors, and a sigil built from patterns (not uploaded images at first).
3. **Survey the site.** Walk the plot, preview boundaries and adjacent plots, confirm no conflicting claim.
4. **Raise the Charter Stone.** The stone claims the settlement plot, creates a tier-1 treasury, and begins the kingdom record.
5. **Build the first camp.** Supply Post, Well, Palisade, and a Workshop or Storehouse teach the construction loop.
6. **Welcome citizens.** Invite players and assign guests/citizens; NPC settlers arrive as housing and stability grow. Open a first public project.
7. **Enter the simulation.** The kingdom starts its ticks; the map layer and Crown/Kingdom UI unlock.

### 3.2 Government and succession

| Player government | Who decides | Succession | Best for |
|---|---|---|---|
| **Council** | Founding officers, with citizens voting on major edicts | Council appoints a new steward; founder can name an heir | Friends and small communities |
| **Elective** | Citizens with active charter standing vote | Periodic election; founder sets initial term | Larger, open communities |
| **Hereditary** | Ruler with officer council checks | Founder names an heir; inactive rule passes to regent then council | Long-lived guild stories |
| **Guild republic** | Guild charters hold seats weighted by contribution, capped to prevent capture | Seat rotation or election | Multi-guild alliances |

**Safeguards:**

- A founder who is offline for 21 days triggers a **regency**; after 45 days the council or eligible citizens may elect a successor. The founder keeps an emeritus/historical title and can reclaim by unanimous council vote or a scheduled election.
- No selling, gifting, or trading a kingdom for real money or out-of-game favors. Transfers happen only through in-game succession or admin action for rule violations.
- Server admins may freeze a kingdom under investigation or reset it with a published reason and appeal path; chronicles and blueprints are archived, not silently deleted.

### 3.3 Roles and permissions

Permissions are explicit, revocable, and logged. The UI shows a simple table, not a wall of checkboxes.

| Role | Can do | Cannot do |
|---|---|---|
| **Monarch / First Citizen** | Appoint officers, set edicts within caps, propose diplomacy, approve budgets above a threshold, name an heir | Unilaterally dissolve other players' projects; exceed tax caps; bypass server rules |
| **Steward** | Manage treasury categories, construction queue, supply contracts, public reports | Declare war; change government alone |
| **Marshal** | Manage defense roster, repair priorities, opt-in war sign-ups, border watch | Tax citizens; change laws; spend above an agreed threshold |
| **Envoy** | Negotiate with NPC/player crowns, sign pacts within charter limits, receive ambassadors | Commit the treasury to long-term debt without approval |
| **Artisan** | Queue blueprints, manage workshop specialization, contribute materials | Change taxes or roles |
| **Citizen** | Vote where applicable, join projects, receive services, use claim-bound storage rules, leave freely | Spend the treasury |
| **Guest** | Visit, trade, use public services, take public contracts | Vote, hold office, access protected storage |
| **NPC Envoy / Steward** | Deliver NPC court messages or run routine tasks | Replace player authority |

**Treasury safeguards:** large withdrawals above a configured threshold need a second officer's approval; all transactions show in a citizen-visible ledger; no officer can delete the ledger; a charter-freeze state can lock spending pending admin review.

### 3.4 Laws, taxes, and community life

- **Tax caps:** a kingdom may set small tax bands on its own citizens' eligible transactions. New players, guests, and non-citizens are **never taxed**. Maximum tax rate is capped by charter tier and legitimacy; if a kingdom runs a high tax, it gets slower growth, not more power.
- **Edicts:** a short list with clear tradeoffs, changed on a cooldown, e.g., **Open Gates** (+trade, +visitor access, +security cost), **Grain Reserve** (+stability, -short-term treasury), **Festival Season** (+legitimacy and tourism for a few days), **Artisan Charters** (+production, -tax flexibility), **Fortify** (+defense, -prosperity). Edicts are public on the kingdom page and visible at gates.
- **Public projects:** citizens vote or donate to a shortlist; the ruler picks within the result. No pay-to-win votes; one active citizen, one vote where the system uses votes.
- **Citizenship is voluntary:** players can join, leave, and remain guests. Leaving removes protected storage access but never deletes personal items. No forced conscription; defense sign-ups are opt-in.
- **Internal projects:** housing for NPC residents, public commons, guild embassy, arena league, festival, library. These make the settlement feel lived-in and give non-rulers meaningful work.

### 3.5 Diplomacy with NPC crowns

| Action | Requirement | Effect | Cooldown / limit |
|---|---|---|---|
| **Send gift** | Envoy role or ruler; goods from treasury or personal gift | Raises standing/relations modestly | Daily per kingdom |
| **Trade pact** | Trade Post built; friendly relations | Opens caravan route; tariff set within treaty cap | One per crown per season |
| **Non-aggression pact** | Embassy or trade post; Envoy role | Neither side joins an offensive action against the other; visible trust bonus | Renewed each campaign season |
| **Culture exchange** | Library or Festival Grounds; standing Friend+ | Cosmetic shared festival, small research/legitimacy bonus, new dialogue | Once per crown per season |
| **Defensive pact** | Embassy + strong relations + charter tier 3 | Calls allies into defense campaigns on opt-in war servers | Only on Open Crowns ruleset |
| **Border accord** | Overlapping or adjacent claims | Defines shared road access and border plots; unlocks joint project | Needed before contested expansion |
| **Settle dispute** | Envoy; specific dispute event | Resolves a claim/trade insult through gifts, arbitration, or a shared project | Event-driven |

**No vassalage trap:** "non-feudal, consent-based ties" means pacts can always be exited with notice and a reputation consequence. No kingdom can force another player's kingdom into permanent submission.

### 3.6 Opt-in kingdom conflict (Wave 2)

War is optional, scheduled, objective-based, and designed to create stories rather than ruin someone's week.

- **Ruleset required:** only on servers labeled Open Crowns (or a campaign zone with explicit consent).
- **Declaration:** posted at least 24 hours before the first battle window, with a stated grievance and objective. New players and non-combatants have a shield.
- **Objectives:** border fort control, caravan protection/interdiction, resource grove, bridge, or a dungeon gate - never "delete the enemy's buildings" or "camp the spawn."
- **Battle windows:** 1-2 hours at scheduled times, announced in-game and on the launcher/calendar. No offline raiding. Structures outside windows are protected.
- **Damage caps and repair:** border and military structures can be damaged to a **Ruined** state and must be repaired via projects; core civic structures, housing, and the Charter Stone cannot be destroyed. A kingdom never loses its claim from one war.
- **Resolution:** campaign score from objectives; winner gains modest renown, cosmetic trophies, temporary resource access, or a border plot lease; loser gets a recovery project and a guaranteed truce. No permanent stat crushing.
- **NPC wars:** on NPC-only and Charters (PvE) servers, conflicts between NPC crowns are expressed as border tension, trade closures, envoy missions, and limited skirmish events, not forced PvP or massive AI battles.

### 3.7 Player kingdom legality, safety, and fairness

- **No surprise PvP.** No offensive action against players outside opt-in systems.
- **No offline raiding, spawn camping, or permanent destruction.** Core structures protected; damage caps; scheduled windows; repair defines the aftermath.
- **No land-grab snowball.** Claim area is capped, frontier plots are limited by settlement tier and population, inactive claims decay into "unsettled" after a generous grace period with warnings and a reclaim window.
- **No forced labor or taxation of non-citizens.** Citizen taxes within caps; projects rely on opt-in contracts, donations, and hired NPC builders.
- **No real-money power.** Kingdom names, sigils, titles, and structures are earned in-game; supporter cosmetics stay cosmetic and post-name-gate.
- **Moderation tools.** Admins can inspect claims, freeze treasuries/projects, resolve border disputes, archive a kingdom, and repair corrupted state. Every administrative action is logged.
- **Accessibility and language.** Kingdom names and charters follow the server conduct policy; the UI supports text labels, high contrast, and keyboard/controller navigation for every core action.

---

## 4. Structures

Structures are where the simulation becomes a place. Every structure has a **physical form** in the voxel world, a **blueprint** with construction stages, a **simulation effect**, and a **social role**.

### 4.1 Build philosophy

- **Prebuilt blueprints on surveyed plots.** At launch, players choose from authored blueprints placed on pre-surveyed plots. Freeform voxel construction comes later, if at all, for interiors and decoration. This protects performance, art quality, navigation, and moderation.
- **Visible stages.** Every structure passes through Foundation -> Frame -> Fit-out -> Open: earthworks and stakes, then timber/stone framing, then walls, roofs, banners, lanterns, and workers. The change is visible in the world and in the project UI.
- **Offline progress, active acceleration.** NPC builders and passive labor advance projects over time; players accelerate through material deliveries, contracts, and escorts. No mobile-game timers or paid speed-ups.
- **Weathered, not vaporized.** Neglect, storms, and opt-in war make structures Weathered or Ruined (reduced function, visible damage). They can be repaired; a kingdom's core identity is never erased overnight.
- **Style and culture.** Each realm has a blueprint family and palette; player charters pick a style from their culture plus colors and a chosen sigil. Banners, paint, and decorative trims make identity readable at a distance.

### 4.2 The structure catalogue

#### Tier 1 - Outpost (first settlement)

| Structure | Physical form | Simulation effect | Notes |
|---|---|---|---|
| **Charter Stone** | Standing rune-cut stone with the kingdom sigil and glowing seam | Establishes claim, treasury, and kingdom identity | Cannot be destroyed; only moved by admin/relocation project |
| **Waystone** | Carved standing stone linked to the Waystone network | Unlocks a travel point for citizens/guests; connects to roads | One per settlement at tier 1; further ones need a road project |
| **Supply Post** | Timber depot with crates, a small crane, and a notice board | Stores construction materials; exposes project donation contracts | First construction project |
| **Palisade** | Sharpened log wall with a gate | Adds basic security and a clear settlement boundary | Visual outline for claim/plot layout |
| **Well** | Stone well with a bucket and roof | Population health, settlement desirability | Aesthetic social hub |
| **Storehouse** | Small warehouse with a ramp and tally board | Increases resource capacity; reduces spoilage from storms | Upgradeable to Granary at tier 2 |
| **Workshop Shed** | Open-sided bench with tools and forge/saw | Enables basic crafting services and one artisan job | Culture variants: Hearthbinder timber, Kindled stone, Rootwarden root |
| **Signpost** | Carved post with readable realm directions and kingdom crest | Navigation and discovery; server-readable place names | Cosmetic/social function |

#### Tier 2 - Village

| Structure | Physical form | Simulation effect | Notes |
|---|---|---|---|
| **Town Hall / Charter Hall** | Timber-and-stone hall with a bell tower and open court | Unlocks laws/edicts, officer roles, public projects, and citizen ledger | Core civic building; upgrade to Keep at tier 3 |
| **Market Stalls** | Colored awnings, counters, hanging goods, price boards | Enables local trade, caravans, and tax base; improves prosperity | Player stalls available later |
| **Tavern** | Warm two-story building with sign, chimney, and outdoor benches | Raises morale and visitor traffic; rumor board; social hub | Supports bard circles and local events |
| **Granary** | Raised stone/timber storehouse with vented roof | Food security and stability; softens storm/shortage events | Strong Hearthbinder identity |
| **Watchtower** | Tall timber-and-stone tower with beacon | Security, early warning for storms/raids, claim visibility | Upgrades to border fort at tier 3 |
| **Dock** | Wooden pier with mooring posts and a small boat crane | Enables boat traffic, fishing/ferry services, and water caravans | Coastal/river settlements |
| **Cottage row** | Cluster of 3-5 small homes | Adds NPC/player housing capacity and resident jobs | Blueprint variants per culture |
| **Shrine / Lantern Ward** | Small open shrine or lantern post with carved seam | Legitimacy and culture bonuses; specific realm effect (e.g., safer mist paths) | Unlocks realm-specific public rituals |
| **Repair Yard** | Scaffolds, tool racks, material stacks | Speeds repair projects and reduces storm damage recovery time | Essential after blizzards/storms |
| **Embassy Annex** | Modest guest house with an envoy desk | Enables envoy missions and minor treaties | Upgrade to full Embassy at tier 3 |

#### Tier 3 - Town

| Structure | Physical form | Simulation effect | Notes |
|---|---|---|---|
| **Keep / Palace** | Fortified seat with banner hall, audience chamber, and courtyard | Full ruler/council functions, diplomacy, larger project queue, stronger defense | Government-specific variants |
| **Stone Walls and Gate** | Curtain wall with towers and a main gatehouse | Defense, security, clear urban identity; controls who enters during conflicts | Only on Open Crowns servers can war damage them |
| **Barracks** | Drill yard, armory, and bunkhouse | Defense roster, opt-in war sign-ups, faster repair of border structures | No standing army drain in PvE rulesets |
| **Border Fort** | Compact stone fort with beacon and gatehouse on a frontier plot | Campaign objective anchor, early warning, defense for border claims; supports opt-in war scoring | Wave 2; built on a border/fort plot |
| **Guild Hall** | Large hall with a courtyard, guild banners, and a project board | Enables guild charters, joint projects, and company diplomacy | One or more per kingdom |
| **Library / Archive** | Domed archive with scrolls, tables, and a public reading room | Research, lore/codex unlocks, culture exchange, civic chronicle access | Waves 2+ can upgrade to Academy |
| **Academy** | Teaching halls and an observatory/workshop | Advanced Seamcraft recipes or research projects; faster charter research | Unlocks on higher settlement tier |
| **Harbor / Shipyard** | Quays, cranes, keel frames, and sail lofts | Builds boats and cargo ships; unlocks sea caravans; larger dock capacity | Drowned Meridian identity |
| **Airship Dock** | Sky-anchored platform with mooring masts and wind vanes | Enables airship routes and cargo; link to Skyreach networks | Wave 2, Skyreach identity |
| **Festival Grounds** | Open green with stages, lanterns, and stalls | Periodic festivals, legitimacy, visitor income, social events | No FOMO; cosmetic rewards |
| **Arena** | Open combat ring with stands and wards | Opt-in duels/arena events and spectator space | No exclusive power rewards |

#### Tier 4 - Kingdom wonders

| Wonder | Physical form | Simulation effect | Wave |
|---|---|---|---:|
| **Grand Bridge** | Spanning bridge with towers, lanterns, and a market deck | Connects two settlements/Shard Scar; boosts trade and travel; one of the most visible builds in the world | 2 |
| **Citadel** | Layered fortress with gatehouses and signal beacons | Major defense and security; regional campaign anchor | 2 |
| **Great Forge** | Colossal forge complex with glowing seam channels | Realm-wide forge project: temporary cheaper overcharge or better Seamcraft stability, with server cooldown | 2 |
| **Observatory** | Elevated star-dome with rotating lenses | Better Starfall forecasts, astronomy/codex projects, and a unique festival | 2-3 |
| **Worldroot Garden** | Cultivated giant-root sanctuary | Enhances Lamplight Bloom or a realm-wide growth event; a living wonder that changes over seasons | 2-3 |
| **Sky Harbor** | Floating docks with airship masts and wind capture sails | Opens airship routes and rapid travel between sky islands and allied settlements | 2-3 |
| **Worldspine Gate** | Seamway arch linking distant regions through stabilized space | Endgame travel hub and rally point for Realm Storms; expensive, visible, and strategic | 3 |
| **Hall of Chronicles** | Monumental hall with carved Saga walls and banners | Displays server/kingdom history; anchors dynasty chronicles and prestige; no stat advantage | 3 |

### 4.3 Construction simulation

| Stage | Physical cue | What happens in the simulation |
|---|---|---|
| **Survey** | Stakes, rope boundaries, a surveyor's table | Plot reserved; cost preview locked; conflict checks pass |
| **Foundation** | Earthworks, stone footings, scaffolding | Initial materials and treasury cost paid; build timer starts |
| **Frame** | Beams, arches, walls rising | Workers/jobs assigned; storms/events can pause work |
| **Fit-out** | Roof, doors, windows, tools, banners, lights | Service effects queued; contributor list finalized |
| **Opening** | Lanterns lit, ribbon/rope cut, workers and residents arrive | Structure becomes active; chronicle entry; public project credit awarded |

**Planning build-time targets (tune with Gate 4.5):**

- Tier 1: 15-30 minutes with active contributions, 1-2 hours passive.
- Tier 2: 1-2 hours active, 4-8 hours passive.
- Tier 3: 4-8 hours active, 1-2 days passive.
- Tier 4 wonder: 2-4 days active server contribution, 5-10 days passive.

Offline progress uses server time and stops/slows during declared storms or war windows where relevant. Projects are designed for a weekend or a week of shared play, never as a second job. All times are transparent on the project board and can be tuned per server.

**Costs and upkeep:** every project needs a mix of local materials, one processed good, coin from the treasury, and labor. Upkeep is deliberately small: a structure can become Weathered if ignored, but it never drains a player's personal bank or forces daily play. Repair projects use a percentage of original materials and scale with damage.

### 4.4 Physical and technical implementation

- **Plots and prefabs:** world/bundle data defines plot anchors, tier ceiling, allowed categories, resource affinities, and adjacency rules. Structures are authored voxel prefab packages with stage variants; completed structures are not arbitrary voxel edits.
- **Chunk-light persistence:** the saved world stores kingdom/structure state, plot ownership, stage, condition, style, colors, sigil, and any interior decoration IDs. Distant structures load from prefab + state when a player approaches, so even dormant kingdoms stay cheap.
- **Navigation and collision:** every blueprint ships collision, stairs/ladders, spawn points, doors, NPC job spots, and a navmesh validation report. CI validates new blueprints before they can appear in content.
- **Lighting and VFX budgets:** lanterns, forges, banners, and wonder effects have explicit budgets and LODs; at night, distant kingdoms read as silhouettes and light clusters rather than hundreds of simulated lights.
- **Save/load:** every stage, condition, treasury move, and charter action is versioned and migration-tested. Save backups and rollback are shown in the operator kit. Running a War rollback restores the pre-war snapshot if needed.
- **Tooling:** a Blueprint Editor for plots/stages, a Kingdom Inspector for tick decisions, a Project Simulator for cost/time curves, and a Structure Audit page for construction-stage screenshots and per-blueprint performance. These are Wave 1+ tools, priced in the wave business case; 1.0 needs only a minimal read-only Crown Ledger debug view and the nine authored stage states.
- **Performance budgets:** target 30 active kingdoms and 100 structures simulated within the server tick budget; structure streaming adds no more than the project's accepted frame-time budget on reference hardware. If the numbers fail, reduce simulation frequency before reducing player capability.

---

## 5. Living simulation: how kingdoms, storms, and players interlock

| Existing system | How Crowns & Charters connects | Player-visible result |
|---|---|---|
| **rtsim sites, factions, reports, and existing trade data** | rtsim supplies sites, factions, reports, and NPC context; existing trade/pricing systems supply price inputs. The Crown Ledger/Crown Engine adds needs, treasury, projects, standing, and priorities - new state, not something rtsim 0.18.0 already simulates. Kingdom services write project and standing state; the economy ledger handles transactions. | A crown raises its granary after a storm; a route changes; prices move for a reason the player can see in the "Why?" panel |
| **Realm Storms** | Kingdoms prepare, shelter, repair, and request aid; storms can damage exposed structures to Weathered/Ruined | Shelters open, caravans reroute, a town visibly rebuilds after Whiteout Tide |
| **Seamcraft** | Project costs use realm materials; wonders unlock modest server-wide crafting benefits with cooldowns | A Great Forge opens a festival of overcharged seams; a Rootwarden garden feeds Dreamsap growth |
| **Seam Alliances** | Alliances are server-wide campaigns; kingdoms are territorial actors within them. Players can aid a campaign directly or through their kingdom | A kingdom's granary feeds an alliance push; a citadel anchors a border campaign |
| **Guilds / companies** | A guild can sponsor a player charter or hold a guild hall; roles separate from guild roles | A guild founds a village, builds its hall, and sends an envoy to a neighboring crown |
| **Sagas** | Offices, charters, wonder openings, diplomatic acts, and wars create Saga deeds | "Founder of [Kingdom]", "Opened the Grand Bridge", "Held the wall during the Whiteout" |
| **Market / trade** | Kingdom tariffs, treasury purchases, and caravans feed the economy ledger with audit trails | Regional prices differ; protectionism has visible costs and benefits |
| **PvP systems** | Only on opt-in rulesets; kingdom wars are scheduled campaigns with clear objectives | A banner appears on the launcher for a battle window; no one is dragged into a fight unaware |
| **Modding API** | New `amalgam:kingdoms` hooks arrive in Wave 2-3 for read-only kingdom queries, custom projects, and blueprint packs | Creators can build a quest mod around a kingdom's projects or add a new structure blueprint |

**Example: a storm week in Hearthwake**

1. The Hearthbinders' court sees storm damage to a dock and a granary; grain reserves are low.
2. They queue a Rebuild Dock project and publish a call for sea-glass and timber contracts.
3. Players donate materials, escort a supply caravan, and clear a nearby Glass Shore nest. The project completes ahead of schedule.
4. The dock opens with lanterns lit; a new boat route appears. The Hearthbinders' stability rises; the player's standing increases; the deed is written to their Saga.
5. A neighboring player-founded kingdom offers timber; the Hearthbinders sign a trade pact, and a weekly caravan begins running under the new road.

That is the whole design goal: the simulation does something, the player understands it, the player matters, and the world looks different afterward.

---

## 6. UI and experience

### 6.1 Crown tab (player)

One clean panel, no spreadsheet:

The full panel below belongs to the Wave 1+ Crown Engine. The 1.0 Crown tab is the cut-down sheet in section 7.1: ruler, one public-works chain, standing, progress, a "Why?" line, and a donate/contract action.

- **Header:** crown name, ruler title and name (or "Regency"), government type, capital, realm, current public mood.
- **Now:** the crown's top priority, active public project with progress and ETA, and one clear action ("Donate materials", "Take supply contract", "Escort caravan", "Petition the court").
- **You:** standing band, progress to the next band, titles/offices, current obligation (if any), recent changes.
- **World:** visible structure changes in this realm, trade/treaty status, upcoming festival/storm notices.
- **Why:** a short explanation of the current priority from the simulation ("Grain reserves are below target; the steward proposed a granary").

### 6.2 Kingdom tab (charter members)

- **Overview:** name, colors/sigil, tier, population, prosperity, stability, current priorities, and the next shared goal.
- **Projects:** available blueprints, costs, stage progress, donate/assign contracts, queue order, damage/repair state.
- **Treasury:** income, spending, balances, and ledger; large-spend requests needing a second approval.
- **People:** citizens, guests, officers, permissions, pending applications, charter founding group.
- **Laws:** active edicts with plain-language effects and cooldowns; tax band slider with its consequences visible before confirming.
- **Diplomacy:** known crowns and player kingdoms, relations, pacts, current envoys, and open disputes.
- **Defense:** only on Open Crowns servers; roster sign-ups, border status, next battle window, repair priorities.
- **Chronicle:** the kingdom's story so far, with links to Sagas where permitted.

### 6.3 Construction board

- Lists surveyed plots, eligible blueprints, costs, passive/active ETA, stage, and condition.
- Shows which materials are missing and links to source info.
- Shows recent contributors and public project credit.
- Has an accessibility-friendly list view and a map preview; text never depends on color alone.

### 6.4 Notifications

- One digest on login: project finished, envoy arrived, storm damaged X, election/treaty deadline.
- No hourly nagging, no "your crops are dying" timers. Only genuine decisions and opportunities trigger a notification, and every notification has a timer-off or digest option.
- War windows and elections are announced at least one full day ahead.

---

## 7. Delivery plan and estimates

### 7.1 Phase 6 in 1.0 - NPC Kingdoms v1

**Goal:** make the three launch realms feel politically alive without risking the first-hour plan.

**Bounded 1.0 sheet (exact scope):**

| Deliverable | 1.0 count | Not in 1.0 (Wave 1+ unless noted) |
|---|---|---|
| Launch crowns | 3: Hearthbinders, Ember Crown, Moonroot Court | Expansion crowns; regime changes |
| Speaking NPCs per crown | 1 ruler + 1 steward (other court seats are text-only) | Full court NPC schedules, intrigue, succession events |
| Dialogue lines per crown | 8-12 | Envoy quest chains, 24-36 line court arcs |
| Public works | 1 active chain per crown with 3 visible stages (9 stages total) | 4-6 upgrades per crown, multiple simultaneous projects |
| Standing bands | Guest, Friend, Honored | Office, Chartered, formal pacts |
| Repeatable action | 1 service action per crown (donate/contract) | Ranked petitions, law voting, caravans |
| UI | Cut-down Crown tab: ruler, priority, progress, standing, Why?, donate/contract | Full Crown Engine UI, laws, diplomacy, Kingdom Inspector |
| Simulation | Crown Ledger: one progress/treasury counter, standing, stage, and Why? state per crown; save/load safe; 3-crown/9-stage benchmark | Multi-need AI, LOD layers, taxes, laws, envoys, succession, warfare |

Player kingdoms are not part of 1.0: no charter UI, no player claims, no kingdom PvP, no player-run diplomacy.

**Planning range:** included in the updated Phase 6 estimate of **38-56 core person-days** (10-16 of those for bounded NPC Kingdoms v1), with commissioned structure art/audio and translation priced at Gate 4.5. If Phase 6 is squeezed, cut map layers and optional dialogue before cutting ruler/steward clarity, the three-stage chain, or save/load safety.

**Exit gate:**

- 8 of 10 new testers can name their capital crown's ruler and current priority after 20 minutes.
- 60% complete at least one crown service action in the first session; 70% notice a physical structure change after a project completes.
- Crown Ledger state is save/load safe for 3 crowns and 9 stages with trivial measured tick cost; no critical performance regression on the Phase 3 reference benchmark; every visible structure effect has a "why" explanation.

### 7.2 Wave 1 - Crowns & Charters v1 (player kingdoms beta)

**Goal:** prove that players want to found and run places, not just visit them.

- Charter petition flow, surveyed frontier/restoration plots, four government types, roles/permissions, transparent treasury and capped taxes, five edicts, succession v1, regency/inactivity rules.
- Tiers 1-3 structures (including Town Hall, Keep, Guild Hall, Library, Tavern, Market, walls/watchtower, docks; realm-gated Airship Dock waits for Wave 2), culture blueprint variants, colors/sigils; visible stage construction, passive progress, active contributions, repair/weathering.
- NPC crown diplomacy v1: gift, trade pact, non-aggression, envoy missions; NPC court reactions to charters.
- One to three player kingdoms per server (server setting), claim caps, plot survey and border-accord flow; no offensive wars.
- Sagas integration and Kingdom Inspector/Admin tools; guide and tutorials for charter founders.

**Planning range:** **32-46 core person-days**, covering the full Crown Engine, charter flow and UI, the tiers 1-3 structure system, anti-grief/admin tooling, and the Kingdom Inspector; commissioned structure/UI art and translation are priced separately in the Wave 1 business case.

**Exit gate:**

- At least 10 charters founded across test servers; 70% of founders complete their first three structures without admin help.
- 80% of citizens can find the treasury ledger and leave a kingdom in under one minute; zero critical land-claim or treasury-loss bugs.
- Re-visit intent for chartered settlements is at least 55%; founder and citizen satisfaction 4/5 or higher.
- No kingdom becomes a new-player trap: a fresh player can enter, understand guest status, and leave freely.
- Non-citizen tax test: a guest, a new player, and a non-citizen receive zero kingdom tax deductions across trade, salvage, and project contributions.

**Kill line:** if fewer than 10 charters are founded across test servers, or fewer than 70% of founders complete their first three structures without admin help, pause further charter features and fix onboarding and anti-grief; no war tooling or tier-4 wonders start until this gate passes. If the non-citizen tax test fails, block the build.

### 7.3 Wave 2 - Crowns & Charters v2 (full diplomacy and opt-in conflict)

**Goal:** let kingdoms be true political actors and give Wave 2 its "living history" spine.

- Full NPC diplomacy: relation matrix, trade pacts, non-aggression, defensive pacts, culture exchanges, border accords, envoy events, court intrigue; NPC succession and dynasties v1.
- Opt-in Open Crowns servers: war declaration, scheduled battle windows, objectives, damage caps/repair, truce/recovery, campaign scoring, anti-camping/new-player shields, admin rollback.
- Tier 4 wonders, embassies, border forts, expanded building styles, caravans and regional trade ties, academy/observatory, festival calendar.
- Forums-free diplomacy UI: simple proposals, clear effects, notice periods; no hidden clauses.
- Mod hooks v1 for kingdom events and custom project/building packs (read/write permissions scoped by capability).

**Planning range:** **28-42 core person-days** plus art/audio/translation, priced in the Wave 2 business case. War tooling, moderation, and load testing are part of the estimate, not free extras.

**Exit gate:**

- In a controlled 30-player Open Crowns test, a declared war completes with no offline damage, no spawn camping incidents, and a clean rollback path.
- 70% of surveyed players on PvE servers say NPC kingdom actions are understandable and feel fair; 0 forced-PvP incidents.
- Save/load and tick benchmarks hold with 30 active polities and 100 structures; rollback drill under 30 minutes.
- At least 8 unique kingdom chronicles generated across the test, each readable in under a minute.

**Kill line:** any offline damage or forced-PvP incident in the controlled 30-player Open Crowns test cuts kingdom war capability immediately; PvE diplomacy ships while war waits for a clean retest. If the 30-polity/100-structure benchmark fails, reduce simulation frequency and freeze new kingdom features; Wave 3 kingdom scope waits.

### 7.4 Wave 3 - Crowned Realms (endgame and dynasty)

- Wonder projects connected to realm endgame and the Unmade crisis; inter-kingdom councils; dynasty chronicles; contested-but-consensual realm campaigns; dynamic borders and trade agreement shifts; advanced player-charter cosmetics/blueprints.
- **Planning range:** **16-26 core person-days** plus art/audio/translation, priced in the Wave 3 business case. No new player-facing power tied to real money.
- **Kill line:** if dynasty/chronicle comprehension misses 70% or live moderation load exceeds staffed capacity, ship wonders for existing realms only and postpone inter-kingdom crisis campaigns to Wave 4.

### 7.5 Wave 4 and horizon

Cross-server diplomacy, federated chronicles, shared wonder projects, server-mesh identities. Only after server identity, economy ledgers, and social graph are proven in production.

---

## 8. Metrics, safeguards, and review cadence

| Area | Metric | Target | When measured |
|---|---|---:|---|
| Clarity | New tester can name ruler and current priority of their capital crown | ≥8 of 10 after 20 min | Phase 6 |
| Participation | Players completing at least one crown service action | ≥60% in first session | Phase 6 |
| Visible change | Testers noticing a completed structure changed the hub | ≥70% | Phase 6 |
| Simulation health (1.0 v1) | 3 crowns + 9 stages save/load cleanly; trivial measured tick cost | 0 duplicate grants; no measurable tick spike | Phase 6 |
| Simulation health (full engine) | Wave 1: 5 crowns + 3 charters + 100 structures; Wave 2-3 stress: 30 polities + 100 structures | Within server tick budget; clean roundtrip | Wave 1 and Wave 2-3 |
| Tax safety | Guest, new-player, and non-citizen tax deductions | 0 across trade, salvage, and project contributions | Wave 1+ |
| Charters | Founders completing first three structures without admin help | ≥70% | Wave 1 |
| Fairness | Treasury/border/claim critical bugs | 0 open release blockers | Wave 1+ |
| New-player safety | Fresh players who can leave a kingdom and understand guest status | 100% in moderated test | Wave 1+ |
| Conflict safety | Offline raids or forced-PvP incidents in Open Crowns test | 0 | Wave 2 |
| Live health | Kingdom-related support tickets per 1,000 active players | Trends down after first month; top issue fixed each patch | Live |

**Standing review cadence:** weekly simulation health and economy review during alpha; monthly kingdom chronicle and player-feedback review in live; a formal post-wave review before the next wave starts. If a metric fails, the next wave's business case is not approved.

---

## 9. Risks and mitigations

| Risk | Impact | Probability | Mitigation |
|---|---|---|---|
| Player kingdoms become a griefing tool | High | Medium | Surveyed plots, claim caps, adjacency/road rules, protected core structures, decay/reclaim, admin freeze, consent-based conflict |
| Simulation complexity overwhelms the server | High | Medium | Layered LOD ticks, benchmark gate, project limits, dormant catch-up rules, 30 polity/100 structure test target |
| Rulers quit or disappear | Medium | High | Regency, inactivity windows, heir/election rules, emeritus titles, archive instead of deletion |
| Taxes/officers exploit citizens | High | Medium | Capped tax bands, second-approval thresholds, public ledger, no non-citizen taxes, leave freedom, admin audit |
| NPC crowns feel like vending machines | Medium | High | Authored rulers/courts, visible priorities, "why" panels, physical public works, court dialogue and memory, succession events |
| Structure art/tech cost balloons | High | High | Shared prefab kit, tiered blueprints, culture palette variants, strict validation pipeline, Gate 4.5/wave costing |
| PvP conflict ruins new players | High | Medium | Open Crowns-only ruleset, shields, scheduled windows, objective-based campaigns, protected core structures, no offline raiding |
| Real-money or dark-pattern creep | High | Low | No paid power or votes; cosmetic policy after monetization decision; explicit design review |
| Save migration breaks old worlds | High | Medium | Versioned kingdom data, golden-save migration tests, backups, rollback, feature flags for new systems |
| Modded projects bypass fairness | Medium | Medium | Capability-scoped API, server-side validation, no client-authoritative resources, catalogue checks |

---

## 10. What Crowns & Charters will not do

- No daily login chores, crop timers, or "your kingdom is starving" guilt notifications.
- No pay-to-win titles, paid votes, paid speed-ups, or paid structure skins that affect function.
- No forced taxation of guests/new players; no forced conscription or labor.
- No surprise PvP, offline raiding, spawn camping, or permanent erase-a-kingdom war.
- No unrestricted block building on launch; plots and blueprints first, interior decoration later.
- No generative-AI-run rulers or automatically invented laws; authored tone and deterministic simulation rules.
- No purchasable kingdoms, no real-money transfer of charters, no kingdom markets for out-of-game currency.
- No player kingdoms in 1.0; charters beta starts in Wave 1 after the NPC foundation is proven.
- No kingdom wipes without an archived chronicle and a published admin reason.

---

## 11. Decisions needed from the owner

1. **1.0 default ruleset:** official servers at launch are recommended as **NPC only**; confirm or choose Charters (PvE) at launch.
2. **Founder limits:** maximum player kingdoms per server (recommended 1-3 in Wave 1, rising with server capacity), founder count per charter (recommended 3+ or a guild), and claim area caps.
3. **Conflict appetite:** Opt-in Open Crowns war servers only, or no kingdom wars at all in Wave 2. The design recommends opt-in only.
4. **Housing and decoration:** blueprint-only structures at Wave 1 with interior decoration; freeform exterior building remains parked.
5. **Naming and moderation:** whether charter/kingdom names and sigils need pre-approval or use an in-game report/moderation flow.
6. **Owner and team (gate requirement):** before Phase 6 starts, the owner names a Kingdom Systems Lead (simulation/backend), a Kingdom Content Lead (courts/projects), a UI/UX designer, and a charter moderation owner, and Gate 4.5 records their names and allocations. If those people are not assigned, NPC Kingdoms v1 drops to one launch crown or moves to Wave 1, and the rest of Phase 6 ships without it.
7. **Expansion funding:** approve Wave 1 only when its aggregate business case fits the 110-190 core person-day planning envelope in [EXPANSION_LIBRARY.md](EXPANSION_LIBRARY.md) section 13 plus commissioned art/audio/localization quotes. No wave starts on optimism.

---

## 12. Closing standard

A kingdom is not a bigger inventory. It is a promise that other people can walk into the thing you built, see who you are, and find a reason to stay.

If Crowns & Charters works, players will tell stories that were never scripted: the guild that rebuilt a frozen harbor, the ruler who lost an election and kept the library open, the small charter that held a border objective while its ally's capital was buried in a blizzard. That is the living world Amalgam is for.

## Implementation note: Part 6 (2026-12-31)

- Core buildings (farm, mine, storehouse, barracks, town hall) have levels 1-3 in `Kingdom`. Upgrades spend treasury coins and total storehouse goods; each level raises output, capacity, unit cap, or cuts contract time.
- New placeable buildings use block items `mine`, `sawmill`, `quarry`, `tavern`, `wall_segment`, and `gate`. Walls and gates are stored per claim, block movement, and are removed when broken during a siege.
- Villager jobs cover farm, mine, sawmill, quarry, tavern, well, and storehouse; the panel shows worker counts per building and happiness sources (base, tax, tavern, full storehouse).
- The panel can found a named kingdom for 100 coins and 5 wood: one starter claim with a level 1 town hall and up to 5 invited players.

## Implementation note: Part 7 (2026-12-31)

- `Kingdom` carries `town_buildings`, `build_jobs`, `learned_spells`, `enchanted_abilities`, `school_students`, drama/festival timers, and last war/harvest days. `BuildJob` covers new buildings, upgrades, and claim expansion; villagers assigned to `jobs.build` add daily work, faster with more free villagers, higher happiness, and school levels. Cancel refunds half of the coins and goods. Expansion moves the claim border when complete; costs rise with size.
- `TownBuildingKind` holds the 21 placeable town buildings, each with a block item in `assets/common/items/blocks/`, a recipe, and a panel entry. Shops staff one villager each, sell daily stock, restock, pay tax, and sell more with an active trade pact; magic shop stock rotates weekly. The enchanter upgrades Rare or better gear for coins and a diamond.
- The school is free to build; levels 1-3 add students, a library wing, and a magic class that teaches a spell. Smarter villagers build and sell faster and unlock scholar, healer, mage, and officer jobs. Drama plays cover real recent events for a happiness boost; festival grounds give a paid boost with a chance of new settlers. `town_needs` lists requests with build pointers for low food, low happiness, no defence, and high crime.

## Implementation note: Part 8 (2026-12-31)

- Item enchantments: `Item` carries `kingdom_enchantment` (serialized with the item and its database properties). The enchanter sets the rolled ability on the real gear slot, the item tooltip prints it, and the kingdom server system applies its combat effect each tick through the owner's health and energy from any enchanted item in the inventory.
- School roles: `VillagerJobs` includes scholar, healer, mage, and officer. `villager_job_target` walks them to the school/library, healer's clinic, or barracks; the villager spawn event carries a role so each role uses its own NPC look config. `role_raid_actions` gives raid spell casts, heals, and guards, applied in `record_claim_attack` and stored as the last raid report.
- World scaffolds and levels: town building placement writes `TownBuildingKind::scaffold_block()` to the terrain; completing a new building or upgrade queues the final `block_for_level(level)` and the kingdom server system applies it through `BlockChange`. Levels 1 to 3 have visible color shifts.
- Actionable needs: `KingdomView.town_need_targets` gives a free spot inside the claim, the building name, and coordinates. The panel renders each need line as a click target, marks the selected need, and the server `FocusNeed` action confirms the spot.
- Next layer: daily `ledger` entries track coins in and out; three appointed offices (steward, captain, scholar) give tax, unit/guard, and build-speed unlocks and are listed with holders in the panel; `diplomacy` views show peace, trade, or war for every other kingdom based on active trade pacts and wars.
