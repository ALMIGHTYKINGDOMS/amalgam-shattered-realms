# Amalgam hosting setup

The Amalgam site (`../android-site/`) is static. The player panel and the server
plans talk to the Cloudflare Worker `amalgam-hosting-api`
(`https://amalgam-hosting-api.amalgam-essentials.workers.dev`). The Worker holds
the owner keys. The browser never sees them.

## What runs where

| Part | Where | Notes |
|---|---|---|
| Site pages | Cloudflare Pages project `amalgam-shattered-realms` | `index.html`, `plans.html`, `panel.html`, `config.js`, `auth.js`, `site.css` |
| Accounts and server records | Supabase project `zpmxxokungnfoxzhkvbj` | Table `public.amalgam_servers` (see `schema.sql`), Supabase Auth email + password |
| Hosting calls | Cloudflare Worker `amalgam-hosting-api` (`worker.js`) | Calls PingCore workspace API at `https://app.pingcore.io/api` with game 242 |

## Plans

Prices are in `../android-site/config.js` (shown on the site) and in `PLANS` in
`worker.js` (checked on order). Change both together.

| Plan | Players | RAM | CPU | Per hour | Per month |
|---|---|---|---|---|---|
| Shard | 8 | 2 GB | 2 cores | $0.09 | $5.99 |
| Seam | 12 | 3 GB | 2 cores | $0.14 | $8.99 |
| Realm | 16 | 4 GB | 2 cores | $0.19 | $11.99 |

These prices are assumed. PingCore game 242 allows 2048 to 8192 MB in 256 MB
steps, 1 to 16 players, and 2 CPU cores. The current PingCore workspace holds
4 GB memory and 2 servers, so 4 GB is the top plan and a player can hold at most
2 server records.

## Worker secrets

| Name | State | Value |
|---|---|---|
| `SUPABASE_SERVICE_ROLE_KEY` | set | Supabase service_role key. Server-side only. |
| `ADMIN_EMAILS` | set | `dcooper22xbox@gmail.com` (comma-separated list). This account sees the admin view. |
| `PINGCORE_API_KEY` | **NOT SET** | PingCore workspace API key. Needed for status, start, stop, restart, console and server creation. |
| `PINGCORE_DEPLOYMENT_SPEC_ID` | optional | Deployment spec id for game 242. If unset, the Worker asks PingCore for the first spec. |

Set a secret with the Cloudflare dashboard (Worker `amalgam-hosting-api` >
Settings > Variables and Secrets), or with wrangler:

```
npx wrangler secret put PINGCORE_API_KEY --name amalgam-hosting-api
```

Then deploy the new worker version.

## What is not built yet

- **Payment.** "Order a plan" saves a record with status `awaiting_payment` and
  shows the quote. No money is taken. Pick a payment method and connect it
  before a player can really order.
- **Server creation.** The admin view has a "Create server" button. It calls
  PingCore `POST /brand/servers/deployments`. It only works after
  `PINGCORE_API_KEY` is set, server files are uploaded to PingCore game 242
  (its data source is still `none`), and a deployment spec exists.
- **PingCore resource rates.** `GET /my-games/pricing` returned empty brackets
  and empty per-game pricing, so the Worker shows the plan prices from the
  config, not a live PingCore cost.

## Deploy the site

The site is uploaded as a Cloudflare Pages Direct Upload (files listed in the
deployment manifest). Keep `config.js` `apiBase` pointed at the Worker URL.
