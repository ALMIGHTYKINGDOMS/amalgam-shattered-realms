# Monetization plan - Amalgam: The Shattered Realms

**Status:** recommended model drafted; owner decision OPEN (ROADMAP P0.4). No store page, price, or payment setup exists yet.  
**Date:** 2026-12-30  
**Companion documents:** [launch roadmap](ROADMAP.md), [provenance register](PROVENANCE.md), [name clearance](NAME_CLEARANCE.md), [platform port plan](PLATFORM_PORT_PLAN.md), [operations](OPERATIONS.md), [game vision](GAME_VISION.md), [RPG remake blueprint](RPG_REMAKE_BLUEPRINT.md), draft [store copy](press/STORE_COPY.md) and [fact sheet](press/FACT_SHEET.md).

This document answers one question: **how can the game make money, and what do we do first?** It uses only measured facts from the repository. Estimates are labeled as estimates. It is not legal or tax advice.

## 0. Recommendation in one page

**Sell the official game and cosmetics, never power.** The model that fits this project best is:

1. **Now (alpha): a "Supporter Edition" on itch.io.** One-time purchase, pay-what-you-want with a minimum price (proposed: $7 minimum, $10 suggested default). The buyer gets the official signed Windows build, every later 1.0 update free, an opt-in supporter credit, and a cosmetic founder perk when cosmetics exist. The source code stays public and a free dev build stays available, as GPL-3.0 requires in spirit and practice.
2. **At 1.0: a paid release** on Steam and itch.io at a proposed $12.99 (store regional pricing applies), with a free demo. Alpha buyers get 1.0 free. Steam is the reach channel; itch.io is the low-cost start.
3. **After launch: cosmetic-only supporter packs** (proposed $3.99-4.99 each, fixed contents, never random, no stats, visible in multiplayer) and an optional **official hosted server** subscription (proposed $5-8 per month; self-hosting stays free). Cosmetic-only matches the rule in [GAME_VISION.md](GAME_VISION.md) and [KINGDOMS_AND_STRUCTURES.md](KINGDOMS_AND_STRUCTURES.md): no real-money power, no random rewards.
4. **Optional:** a tip jar (GitHub Sponsors or Ko-fi). Low effort, not the core plan.

**Hard rules (do not break these):**

- Code is GPL-3.0-or-later. The source stays public. No DRM, no EULA term that takes GPL rights away, and every store page links to the source.
- No pay-to-win, no paid stats or access, no loot boxes or random rewards, no ads, no selling player data.
- Nothing is offered for sale until `python scripts/check_commercial_gate.py` passes and the release build has been seen running in a window on a clean machine.
- The public title is not cleared (see [NAME_CLEARANCE.md](NAME_CLEARANCE.md)). No domain, store fee, or ad spend until the owner records the G1 decision. An itch.io listing is free, but it still waits for that decision.

**Why this model:** Veloren is free and the source is public, so nobody has to pay for code. People pay for a tested official build, steady updates, a clear identity, cosmetics they can show to friends, and servers that just work. This model fits one owner, starts with near-zero cost, matches the project's written rules, and does not fight the license.

## 1. What blocks the first sale (measured)

| # | Blocker | State on 2026-12-30 | Why it blocks money | Fix | Cost / effort | Status |
|---|---|---|---|---|---|---|
| 1 | Noncommercial models | 3 CC-BY-NC-SA models (ingots, wood log, Vroom glider) | NC licenses forbid commercial use | Replaced with original CC0 ingots, a GPL wood recolour, and the Sunset glider for the debug item | Done | **Closed 2026-12-30** |
| 2 | Uncredited soundtrack | 72 active `.ogg` files had no credits entry; `Veloren Title Tune` had no artist or source | Unknown license = legal risk for any sale | **Done 2026-12-30:** the 72 tracks are credited in `assets/credits.ron` (title, artist, and link from `soundtrack.ron`; license GPL-3.0-or-later, the repository default); the title tune is a new original CC0 placeholder | Done; optional written confirmations from top artists can be kept on file | **Closed 2026-12-30** |
| 3 | Public title (G1) | "Amalgam" and "Shattered Realms" are each used by other commercial games; combined title not cleared | Store takedown or trademark conflict after spend | Owner decision (keep, qualify, or replace) plus a formal search | Search ~$0-600; owner time | **Open** |
| 4 | Release brand gate | **Resolved 2026-12-30:** the upstream Veloren Discord app ID is removed; Rich Presence stays off until an Amalgam app ID is set (`AMALGAM_DISCORD_APP_ID`); `check-amalgam-brand.py --release` passes 170/0 | Release check must be green before a public paid build | Optional: register a free Amalgam Discord app, upload art, and set the ID to turn Rich Presence on | $0, about 1 hour, optional | **Closed 2026-12-30** |
| 5 | Login/join flow was never run in a window | Release client passed `--help`, backend/device listing, and an extracted-zip check; the packaged server listened on port 14004. On 2026-12-30 the release client opened its 1920x1080 title window with the new menu art, wordmark, `Pre-Alpha` label, account notice, and main buttons (a pre-existing firewall prompt hid the centre). Login, join, menu QA at other sizes, and a clean-machine run are untested | Nobody should pay for a build nobody has seen run | Run the portable build on a clean Windows machine: singleplayer, local login, join; fix what breaks | 1-2 days | **Open (window opens; login/join untested)** |
| 6 | Code signing | None | Windows SmartScreen warns on unsigned programs; buyers stop | Buy a signing certificate (Azure Trusted Signing or OV certificate) | About $10/month or $200-400/year | **Open** |
| 7 | Seller and payment accounts | None (no itch.io, Steam, PayPal/Payoneer, or tax forms) | Money cannot be received | Owner creates the itch.io seller account, payout method, and tax details; Steam Direct at 1.0 | itch.io: $0 to list; Steam: $100 per app, recoupable | **Open** |
| 8 | Hosted account service and game server | Own services pass tests but run only on `localhost` | Online play in a paid alpha needs a public HTTPS host; otherwise sell singleplayer and self-hosted multiplayer first | Host the auth service and a staging server with domain and TLS ([SELF_HOSTING.md](SELF_HOSTING.md)) | About $10-30/month plus a domain | **Open** |
| 9 | Refund, terms, and privacy text | Privacy page exists and there is no telemetry; no refund policy or terms of sale | Stores and consumer law require clear terms, refunds, and tax handling | Plain-language refund policy (proposal: 14-day no-questions refund), terms page, privacy update for purchase data | 1 day, optional legal review | **Open** |
| 10 | GPL compliance | `LICENSE` is GPL-3.0; source is public; the portable zip includes `LICENSE` and `PLAY.txt` | Selling is allowed, but buyers must get the source offer and license notices | Add "Source code (GPL-3.0-or-later): <repo link>" to every store page and listing; keep the repo public | $0 | **Mostly ready** |
| 11 | Gameplay differentiation | Seamcraft exists only as a tested rules core; no player-facing new system ships yet | A buyer can get Veloren free; Amalgam must offer a reason to choose it | Ship the blueprint's P0 items (Seamcraft wired in, onboarding, storms, feel) before the paid 1.0 | Months (see [RPG_REMAKE_BLUEPRINT.md](RPG_REMAKE_BLUEPRINT.md)) | **In progress: a sales gate, not a legal gate** |

**Bottom line:** blockers 1, 2, 4, and 10 are handled, and `python scripts/check_commercial_gate.py` exits 0 on 2026-12-30. Blockers 3 and 5-9 are owner decisions, accounts, and setup. Blocker 11 decides whether a paid 1.0 sells well; the alpha Supporter Edition can start before it is finished, because alpha buyers pay to fund exactly that work.

## 2. Product ladder and prices

All prices are proposals for the owner to set; none are tested. Check store rules and regional pricing before publishing.

| Product | When | Price (proposed) | What the buyer gets | Rules |
|---|---|---|---|---|
| Source and dev build | Now | Free | GPL source on GitHub; anyone can build it | Always stays free |
| Supporter Edition (alpha) | After blockers 3 and 5-9 close | Pay what you want, $7 minimum, $10 suggested | Official signed Windows build (Linux when packaged), every 1.0 update free, opt-in supporter credit, cosmetic founder perk when cosmetics ship | One-time; no power; refunds honored |
| Free demo | With 1.0 | Free | First hours or a limited mode | Enough to decide; no nagging |
| 1.0 Standard | When P0 differentiation ships | $12.99 (about EUR 11.99, regional pricing by store) | Full game, singleplayer and multiplayer | Supporter Edition buyers get it free |
| Cosmetic supporter pack | After 1.0 | $3.99-4.99 each | Cosmetics, titles, emotes, visuals only | Fixed contents, never random, no stats, visible in multiplayer |
| Official hosted server | After 1.0 | About $5-8/month, optional | Ready server, backups, moderation | Self-hosting stays free forever |
| Tips | Optional, any time | Any amount | Goodwill | No perks needed; not core |

**Positioning line:** "Veloren is free and open source. Amalgam is a standalone paid fork with its own world direction, art, account service, and support; buying it funds the work. You can always build it from source."

## 3. Where to sell

| Channel | Cost to start | Platform share | Tax and VAT | Payout | Use it for |
|---|---|---|---|---|---|
| itch.io | Free listing | Seller chooses the share; default is 10% to itch.io | itch.io checkout handles sales tax/VAT where it acts as merchant of record (confirm current terms) | PayPal or Payoneer | First alpha sales, pay-what-you-want, demo, free dev builds |
| Steam | $100 Direct fee per app, recoupable after $1,000 revenue | 30% | Steam handles tax/VAT | Monthly, after a 30-day hold | 1.0 launch, demo, wishlists, "Coming Soon" page months early |
| Own website checkout | Payment or merchant-of-record account | About 3-5% plus fixed fees | Seller handles tax unless using a merchant of record | Direct | Later, only if the site has its own traffic |
| GitHub Sponsors or Ko-fi | Free account | Small platform fee | Platform | Platform | Optional tips |

Start on itch.io: it is free to list, supports alpha builds, pay-what-you-want, and a free demo on the same page. Add Steam when the paid 1.0 has real screenshots and a build worth a launch; a Steam page gathered for months before launch turns wishlists into first-week sales.

**Order of operations:** itch.io page first (after G1 is decided), Steam "Coming Soon" page only after the name search, screenshots, and a release window.

## 4. Money math (estimates, not forecasts)

**Net per sale (rough estimates; confirm current fees):**

| Sale | Gross | Platform cut | Net before payment/tax fees |
|---|---|---|---|
| itch.io $10 pay-what-you-want | $10.00 | $1.00 (10%) | About $8.20-$8.50 after processing |
| itch.io $12.99 | $12.99 | $1.30 | About $10.70-$11.20 |
| Steam $12.99 | $12.99 | $3.90 (30%) | About $9.09 (Steam remits VAT where it applies) |
| Cosmetic pack $4.99 on Steam | $4.99 | $1.50 | About $3.49 |
| Official server $6/month | $6.00 | Processing fees | About $5.40, minus hosting cost |

**What the business costs (estimates):**

| Item | Cost |
|---|---|
| itch.io listing | $0 |
| Steam Direct fee (at 1.0) | $100 per app, recoupable after $1,000 revenue |
| Code-signing certificate | About $10/month or $200-400/year |
| Domain | About $10-15/year |
| Hosting (auth service, staging server, backups) | About $15-40/month |
| Replacement or commissioned music (if permissions fail) | Unknown; get quotes before spending |
| Formal trademark search and legal review | Optional; get quotes; do not spend before G1 |
| Seller setup (business registration, tax advice) | Depends on country; ask a local accountant |

**Units needed to cover monthly costs (before one-time costs):** at about $8.50 net per alpha sale, roughly 2-5 sales per month cover a $15-40 hosting bill; $100/month needs about 12 sales; $500/month needs about 60 sales; $1,000/month needs about 120 sales.

**Arithmetic scenarios at a $10 price with about $8.50 net (alpha) or about $9 net (Steam 1.0):**

| Copies sold | Net at $8.50 | Net at $9.00 |
|---:|---:|---:|
| 50 | $425 | $450 |
| 250 | $2,125 | $2,250 |
| 1,000 | $8,500 | $9,000 |
| 5,000 | $42,500 | $45,000 |

These are arithmetic, not a sales forecast. Most first games sell far fewer copies than their authors hope. Treat the **first 50 paid supporters** as the first real goal: it proves the offer, pays the store fees, and tells us what to build next. Do not spend money that the project does not have yet.

## 5. Presentation, copy, and screenshots

- Store listing text drafts are in [press/STORE_COPY.md](press/STORE_COPY.md); factual background for press and store forms is in [press/FACT_SHEET.md](press/FACT_SHEET.md).
- **Screenshots do not exist yet.** Capture from the real rebranded build: title menu, a biome vista, a town, a dungeon, combat, glider flight, inventory/crafting, and a multiplayer join. Steam needs a capsule set (header, small, main, library, vertical); the brand kit has a banner, icon, and key art to start from, and the tagline art must not show features the build lacks.
- Every listing states: alpha status, Windows-only for now, based on Veloren 0.18.0 with no affiliation or endorsement, source link and GPL-3.0-or-later license, and what is not in the build yet.

## 6. Phases and the first 90 days

**Phase 0 - Owner decisions (1-3 days).** Pick the business model, alpha price, 1.0 price, title path (G1), first channel, seller and tax details, refund policy, soundtrack route, and hosting budget. Record them in [OPERATIONS.md](OPERATIONS.md) and [NAME_CLEARANCE.md](NAME_CLEARANCE.md). Exit: no decision above is still "pending".

**Phase 1 - Clear the blockers (1-3 weeks).**

- Soundtrack licenses: done 2026-12-30 (72 tracks credited under the repository default GPL-3.0-or-later; the unknown title tune is a CC0 placeholder). Optional: ask top artists (Aeronic 14 tracks, badbbad 9, DaforLynx 8, KHANIBALMUSIC 6, Oolnokk 5) for written confirmation and keep replies on file.
- Discord: `check-amalgam-brand.py --release` already passes. Optional: register a free Amalgam Discord app, upload art, and set `AMALGAM_DISCORD_APP_ID` to turn on Rich Presence.
- Run the portable build in a window on a clean Windows machine: title menu, singleplayer, local account sign-up, and server join. Fix what breaks. Capture screenshots and a short clip.
- Buy a signing certificate and sign the Windows build.
- Write the refund policy and terms page; update the privacy page for purchase data.
- Create the itch.io seller account, payout method, and tax forms. Do not publish yet.
- Exit: `python scripts/check_commercial_gate.py` exits 0; signed build seen running; screenshots ready; G1 decided.

**Phase 2 - First paid alpha (target: weeks 3-6).**

- Publish the itch.io Supporter Edition page under the decided title: official signed Windows build, pay-what-you-want with the agreed minimum, free dev build, source link, and GPL notice.
- If the owner picks the paid model, review the wording that calls the game free (`website/index.html`, `website/README.md`) and update it. Keep the promise clear: the source and a free dev build stay free.
- Announce on GitHub and any existing community. No paid ads.
- Goal: first 10 paid supporters, then 50. Read feedback, fix the top complaints, and review the price after 30 days.
- If sales are zero after real outreach, fix trust, build quality, or the offer before spending anything.

**Phase 3 - Build the paid 1.0 (months).** Ship the P0 items from [RPG_REMAKE_BLUEPRINT.md](RPG_REMAKE_BLUEPRINT.md) (Seamcraft wired in, onboarding, storms, combat feel), keep alpha buyers updated, and after G1 plus a formal search open a Steam "Coming Soon" page with a demo. Wishlists are the main pre-launch metric. Exit: demo and 1.0 feature set tested on clean machines; Steam page live well before launch.

**Phase 4 - 1.0 launch and cosmetics.** Launch at the agreed price on Steam and itch.io (alpha buyers get it free). Then add fixed cosmetic-only packs, the optional official hosted server, and the creator program from [TECH_ROADMAP.md](TECH_ROADMAP.md). Review money, refunds, and reviews every month.

## 7. What this pass started (2026-12-30)

**Done in the repository:**

- Replaced the 3 noncommercial assets. The 10 ingots are new original 7x4x2 voxel models (CC0-1.0); the wood log is an oak-brown recolour of the documented hardwood log (GPL-3.0-or-later); the debug glider now uses the documented Sunset glider and `vroom.vox` is deleted. Generator: `scripts/generate_commercial_safe_assets.py`.
- Fixed two wrong asset paths in `assets/credits.ron` and regenerated `docs/amalgam/ASSET_AUDIT.csv`: 668 rows, 668 documented, 0 uncredited, 0 noncommercial, 0 missing paths. The 72 uncredited soundtrack files received credits under the repository default GPL-3.0-or-later and the title tune became a CC0 placeholder; the website credits page was regenerated.
- Added `scripts/check_commercial_gate.py` and a non-blocking "Commercial gate report" job in `.github/workflows/amalgam-checks.yml`, plus `scripts/check_asset_files.py` (VOX structure and glider reference check in the static-checks job).
- Added this plan, [press/STORE_COPY.md](press/STORE_COPY.md), and [press/FACT_SHEET.md](press/FACT_SHEET.md), and linked them from the README and the other plan documents.

**Measured gate status after this pass:**

| Check | Result |
|---|---|
| Noncommercial-only assets | 0 (pass) |
| Audit asset paths exist | All exist (pass) |
| Uncredited assets | 0 (pass: 72 tracks credited, title tune replaced with a CC0 placeholder) |
| Release brand gate | 170 passed, 0 failed (pass) |
| License, plan, store copy, fact sheet, privacy page present | Pass |

**Not done:** no store page exists, no seller or payment account exists, no price or title decision is recorded, no money has been collected, the build is unsigned, and the login/join flow in the game window is still untested (the title window itself now opens; see section 1). Those need the owner's decisions and accounts (section 8).

## 8. Decisions needed from the owner

| # | Decision | Options | Recommended default |
|---|---|---|---|
| 1 | Business model | Free, tips, supporter edition, paid 1.0, subscription | Supporter Edition now, paid 1.0 later, cosmetic-only extras |
| 2 | Alpha price | Fixed price or pay-what-you-want | Pay-what-you-want, $7 minimum, $10 suggested |
| 3 | 1.0 price | $9.99-$19.99 | $12.99 with store regional pricing |
| 4 | Public title (G1) | Keep, qualify, or replace | Decide before any store page or domain; formal search first |
| 5 | First channel | itch.io, Steam, own site | itch.io first (free); Steam at 1.0 ($100) |
| 6 | Seller, tax, refunds | Individual or registered business; who handles tax | Ask a local accountant; 14-day no-questions refund policy |
| 7 | Soundtrack confirmations | Optional written artist confirmation of the default GPL-3.0-or-later license | Tracks are credited and the audit is clean; keep any replies on file |
| 8 | Hosting | Sell singleplayer and self-host only first, or host auth and a server for paid online play | Start without hosted servers; add hosting (about $15-40/month) when online play is tested |
| 9 | Founder perk | Credits only, or an in-game cosmetic later | Opt-in credit first; cosmetic badge or title when cosmetics ship |
| 10 | Tips | None, GitHub Sponsors, Ko-fi | Optional GitHub Sponsors page; not core |

## 9. Risks and responses

| Risk | Impact | Response |
|---|---|---|
| Veloren is free, so players ask why pay | Low sales | Sell the official tested build, updates, hosts, and cosmetics; never lock power; state the value plainly |
| GPL lets anyone copy and build the game | Some sales lost to free builds | Accept it; compete on service, official builds, and community, not on DRM |
| Title clash or takedown | Store page removed after spend | Close G1 before paying for a page, domain, or ads; keep visual mark reusable |
| Asset license surprise | Delisting, refunds, legal cost | Keep `check_commercial_gate.py` green; keep credits current; keep permission replies on file |
| Refunds, tax, and consumer rules | Fines or chargebacks | Use a platform that acts as merchant of record; clear refund text; local accountant |
| Selling an untested alpha | Refunds and bad reviews | Window-test on a clean machine first; label alpha; state what is missing |
| Scope grows, nothing ships | No revenue, burnout | Fixed phases with exit criteria; ship the small paid alpha before big systems |
| Price wrong | Weak conversion or too little income | Pay-what-you-want early; review after 30 days and after the first 50 sales |

## 10. Tracking and targets

- **Run before any sale:** `python scripts/check_commercial_gate.py` (exit 0 required).
- **First money targets:** 10 paid supporters, then 50; break even on store and hosting costs in the first month.
- **Signals to watch:** itch.io views to sales, alpha feedback quality, refund rate, GitHub stars and issues, Steam wishlists once a page exists, monthly net after fees.
- **Monthly review:** write actual gross, fees, net, refunds, and hours spent in the changelog or ops notes. Drop any tactic that risks trust or breaks the rules in section 0.

## 11. Where this fits the other documents

| Question | Read |
|---|---|
| What is the money model and what comes first? | This document |
| What text goes on store pages? | [press/STORE_COPY.md](press/STORE_COPY.md) |
| What facts can press and store forms use? | [press/FACT_SHEET.md](press/FACT_SHEET.md) |
| Which release gates are open? | [ROADMAP.md](ROADMAP.md) |
| Why are assets blocked or cleared? | [PROVENANCE.md](PROVENANCE.md), [ASSET_AUDIT.csv](ASSET_AUDIT.csv) |
| Is the title usable? | [NAME_CLEARANCE.md](NAME_CLEARANCE.md) |
| How do platforms (Android, iOS, Steam Deck) change the plan? | [PLATFORM_PORT_PLAN.md](PLATFORM_PORT_PLAN.md) |
| What features justify a paid 1.0? | [RPG_REMAKE_BLUEPRINT.md](RPG_REMAKE_BLUEPRINT.md) |
| What does the game stand for? | [GAME_VISION.md](GAME_VISION.md) |
