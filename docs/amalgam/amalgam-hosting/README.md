# Amalgam hosting setup

The Amalgam site (`../android-site/`) is static. The player panel and the server
plans talk to the Cloudflare Worker `amalgam-hosting-api`
(`https://amalgam-hosting-api.amalgam-essentials.workers.dev`). The Worker holds
the owner keys. The browser never sees them.

## What runs where

| Part | Where | Notes |
|---|---|---|
| Site pages | Cloudflare Pages project `amalgam-shattered-realms` | `index.html`, `plans.html`, `panel.html`, `config.js`, `auth.js`, `site.css`, `assets/` |
| Accounts, orders, server records, activity log, customer links | Supabase project `zpmxxokungnfoxzhkvbj` | Tables `amalgam_servers`, `amalgam_events`, `amalgam_customers` (see `schema.sql`), Supabase Auth email + password |
| Hosting calls and checkout | Cloudflare Worker `amalgam-hosting-api` (`worker.js`) | Calls PingCore workspace API at `https://app.pingcore.io/api` with game 242 |

## Auth and customer mapping

- The site login is the Amalgam account (Supabase Auth).
- On the first order, the Worker finds or creates the PingCore customer for that
  Amalgam account (`GET /brand/users?search=<email>`, then `POST /brand/users`
  with the email if missing) and stores the link in `amalgam_customers`
  (`user_id` -> `pingcore_user_id`). No password is shared with PingCore.

## Payment (PingCore storefront checkout)

Flow: player signs in on the Amalgam site, picks plan, location, currency and
optional promo code -> Worker saves the order (`awaiting_payment`) and asks
PingCore to open a storefront checkout for that customer -> the browser goes to
the PingCore checkout page with the card form. No card data touches this site
or the Worker. Until checkout is available the order stays `awaiting_payment`
and no money is taken and no server starts. Nothing is faked.

**Endpoint gap:** PingCore's public OpenAPI specs and docs pages do not list the
storefront checkout URL. Only the key permission `brand.storefront.checkout`
("Sell through your own website") is documented. The Worker therefore uses a
Worker variable for the path:

| Worker variable | Value |
|---|---|
| `PINGCORE_STOREFRONT_CHECKOUT_PATH` | Path on `https://app.pingcore.io/api` for the storefront checkout call, for example `/brand/storefront/checkout`. Empty = checkout reports "not switched on". |

The request sends `userId` (PingCore customer id), `email`, `gameId` 242,
`memoryMb`, `players`, `planId`, `currency`, `promoCode`, `returnUrl` and
`cancelUrl`. It reads `checkoutUrl` (or `url` / `redirectUrl`) and `orderId`
(or `id`) from the response. If PingCore's real path or field names differ,
change those two places in `startCheckout` in `worker.js`.

### Key permissions to tick (PingCore > API keys, for the Worker key)

- `brand.storefront.checkout` - "Sell through your own website". Required for card checkout.
- `brand.users.create` - "Create customer accounts". Required for new Amalgam players.
- Plus the hosting permissions already used: server list/status, start/stop/restart, console log, deployments, locations, pricing.

### PingCore dashboard settings

1. **Billing > Payment Gateways > Stripe**: add Stripe keys. Use **test keys first**, run one test purchase, then switch to live keys.
2. **Manage Pricing** for game **242** (Amalgam): add the prices/packages that match the site plans (Shard $0.09/h $5.99/mo, Seam $0.14/h $8.99/mo, Realm $0.19/h $11.99/mo) unless pricing comes from the plan fields in the checkout call.
3. **Settings > Allow User Registration**: on. Without it `POST /brand/users` fails for new players.
4. Cloudflare Worker secret `PINGCORE_API_KEY`: set the key with the boxes above.

## Worker secrets and variables

| Name | State | Value |
|---|---|---|
| `SUPABASE_SERVICE_ROLE_KEY` | set | Supabase service_role key. Server-side only. |
| `ADMIN_EMAILS` | set | `dcooper22xbox@gmail.com` (comma-separated list). This account sees the admin view. |
| `PINGCORE_API_KEY` | **NOT SET** | PingCore workspace API key. Needed for status, start, stop, restart, console, checkout and server creation. |
| `PINGCORE_STOREFRONT_CHECKOUT_PATH` | **NOT SET** | Storefront checkout path (see Payment). |
| `PINGCORE_DEPLOYMENT_SPEC_ID` | optional | Deployment spec id for game 242. If unset, the Worker asks PingCore for the first spec. |

```sh
npx wrangler secret put PINGCORE_API_KEY --name amalgam-hosting-api
npx wrangler secret put PINGCORE_STOREFRONT_CHECKOUT_PATH --name amalgam-hosting-api
```

## Panel features

- Status badges: Running, Starting, Stopping, Stopped, Offline, Error, Creating server, Awaiting payment.
- Auto refresh every 15 s (paused when the tab is hidden) with a "Last updated" time, manual Refresh, loading skeletons, empty state, plain error messages with Retry.
- Confirm dialog before Stop and Restart (keyboard and Escape work).
- Copy-address button, uptime, players online, memory used against the plan, cost quote.
- Console log with filter, auto-scroll toggle and Refresh log; lines are added with `textContent` so no HTML is injected.
- Activity log per server (who did what and when) from `amalgam_events`.
- Admin view (`ADMIN_EMAILS`): all servers, owner, plan, hosting id, Create server button for paid orders, workspace use against 4 GB / 2 servers, and a per-account table.
- Phone layout, visible focus rings, no keys or raw upstream errors in the browser (the Worker maps errors to plain text).

## Plans and prices

Prices are in `../android-site/config.js` (shown on the site) and in `PLANS` in
`worker.js` (checked on order). Change both together. Prices are set by
CommanderDavid. PingCore game 242 allows 2048 to 8192 MB in 256 MB steps, 1 to
16 players, and 2 CPU cores. The current PingCore workspace holds 4 GB memory
and 2 servers, so 4 GB is the top plan.

PingCore resource cost is $3.50 per GB per month. Game 242 has Resource Value
Multiplier 1.45, so PingCore charges about $5.08 per GB per month
(1.45 x $3.50 = $5.075).

| Plan | Players | RAM | CPU | Per hour | Per month | PingCore cost per month |
|---|---|---|---|---|---|---|
| Shard | 8 | 2 GB | 2 cores | $0.02 | $9.99 | $10.15 |
| Seam | 12 | 3 GB | 2 cores | $0.03 | $14.99 | $15.23 |
| Realm | 16 | 4 GB | 2 cores | $0.04 | $19.99 | $20.30 |

EUR and GBP prices use fixed approximate rates (1 USD = 0.92 EUR = 0.79 GBP):

| Plan | EUR per hour | EUR per month | GBP per hour | GBP per month |
|---|---|---|---|---|
| Shard | 0.02 | 9.19 | 0.02 | 7.89 |
| Seam | 0.03 | 13.79 | 0.02 | 11.84 |
| Realm | 0.04 | 18.39 | 0.03 | 15.79 |

Notes on the numbers:

- The site price is an estimate. The PingCore checkout page sets the final price.
- PingCore's resource cost per month is $0.16 (Shard), $0.24 (Seam) and $0.31
  (Realm) more than the site monthly price, about 1.6% more. The site monthly
  price is below that resource cost, so the final checkout total can be a few
  cents higher, plus any taxes or fees Stripe adds.
- 720 hours at the hourly price is $14.40 / $21.60 / $28.80, more than the
  monthly price. The monthly price is a cap for a full month, so monthly is
  cheaper than paying hourly for a full month.
- PingCore's hourly charge, if it bills by resource hours, is about $0.014 /
  $0.021 / $0.028 per hour, less than the site hourly price.

## Hero media

The home page hero plays `../android-site/assets/hero.mp4` muted and looping,
with `assets/hero-poster.jpg` as poster. Until `hero.mp4` exists it plays a
motion hero made from real game frames (`assets/frame-0..4.jpg`). On save-data
or slow connections it shows the poster only; with reduced motion it shows one
still frame.

**To swap in the gameplay clip:** drop a 20 to 30 second muted-friendly MP4
(H.264, 1280x720 or 1024x576, no audio needed) at
`.android-wt/docs/amalgam/android-site/assets/hero.mp4`, then deploy the site
again (`wrangler pages deploy .` in `android-site`). No code change is needed.
If the clip does not load, the frame motion stays.

## Deploy

```sh
# Worker
npx wrangler deploy ../amalgam-hosting/worker.js --name amalgam-hosting-api --compatibility-date 2026-12-30 --no-bundle

# Site (from android-site/)
npx wrangler pages deploy . --project-name amalgam-shattered-realms --branch main
```

## What is not built yet

- **Server creation.** The admin view has a "Create server" button. It calls PingCore `POST /brand/servers/deployments`. It only works after `PINGCORE_API_KEY` is set, server files are uploaded to PingCore game 242 (its data source is still `none`), and a deployment spec exists.
- **PingCore resource rates.** `GET /my-games/pricing` returned empty brackets and empty per-game pricing, so the Worker shows the plan prices from the config, not a live PingCore cost.
- **Live telemetry fields.** Players and memory are read defensively from PingCore status and telemetry; exact field names are not documented publicly, so they show "unknown" when the host does not report them.
- **Online play in the game client.** The server panel is ready, but the Android build still has singleplayer only.
