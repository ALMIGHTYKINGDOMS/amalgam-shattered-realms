# Amalgam website

Static website source for Amalgam: The Shattered Realms. It uses plain HTML,
CSS, and JSON with no JavaScript, no cookies, and no external requests.

## Pages

| File | Purpose |
|---|---|
| `index.html` | What Amalgam is, project status, build-from-source steps |
| `play.html` | Local stack steps, official server status, server registry, rules draft |
| `self-host.html` | Server and account service guide for operators |
| `news.html` | Devlog entries |
| `credits.html` | Generated from `assets/credits.ron` and `docs/amalgam/ASSET_AUDIT.csv`; do not edit by hand |
| `privacy.html` | Current privacy note for the website and account service |
| `servers.json` | Public server registry (currently empty) |
| `servers.schema.json` | JSON Schema for the registry |
| `style.css` | Shared styles using the palette in `docs/amalgam/BRAND.md` |
| `assets/` | Copies of brand artwork; generated, do not edit by hand |

The account pages (sign-up, sign-in, password, sessions, delete) are served by
the account service at `/account/`, not by these static files. Locally that is
`http://localhost:8081/account/`.

## Build and check

```sh
python scripts/build_website.py           # regenerate credits, registry table, asset copies
python scripts/build_website.py --check   # verify generated files and site structure
```

The build script needs only the Python standard library. The check verifies
that required metadata is present, all internal links and anchors resolve,
external links use HTTPS with `rel="noopener noreferrer"`, there is no
JavaScript, no mixed content, and the registry matches its rules.

## Preview locally

```sh
python -m http.server 8080 --directory website
```

Then open `http://localhost:8080/`. The account portal is a separate service
(`cargo run --release --bin amalgam-auth`).

## Add a public server

Edit `website/servers.json` and run `python scripts/build_website.py`. Required
fields: `name`, `address` (`host:port`), `region`, `modes` (`pve`, `pvp`,
`social`, `events`), `auth` (`amalgam`, `veloren`, `none`), and `description`
(200 characters or less). Optional: `version`, `max_players`, `whitelist`,
`contact` (an `https://` URL). Bump `updated` to the edit date.

The list is empty on purpose: no public Amalgam server is live yet. Add a
server only after the rules, moderation, and contact link are real.

## Deploying

The live site is served by a Cloudflare Worker that reads the published files
from this folder on the `main` branch of the GitHub repository:

- URL: <https://amalgam-shattered-realms.amalgam-essentials.workers.dev/>
- Worker script: `amalgam-shattered-realms` (source:
  `ops/cloudflare/amalgam-site-worker.js`)
- Source repository: <https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms>

The worker serves only the six `.html` pages, `style.css`, and `assets/` from
`website/` on `main`, so a push to `main` updates the site. It caches
successful answers at the edge for five minutes and falls back to jsDelivr if
GitHub raw fails. It does not serve `README.md`, `servers.json`, or
`servers.schema.json`. Redeploy the worker only after you change the worker
script itself.

Before a public account service opens, also:

1. Update the localhost account link in `assets/voxygen/i18n/en/main.ftl` and
   the other locale files to the public account URL.
2. Serve the account portal under the same site (for example `/account/`).
3. Replace the working note in `privacy.html` with a full notice.
4. Run `python scripts/build_website.py --check` and
   `python scripts/check-amalgam-brand.py --release`.

Do not put placeholder domains into player-facing links.
