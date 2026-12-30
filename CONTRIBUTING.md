# Contributing to Amalgam

Amalgam: The Shattered Realms is a community rebranding fork of
[Veloren](https://veloren.net). Until the fork has its own public contributor
portal, keep changes scoped to this repository and open them against the
Amalgam fork's issue tracker.

## Fork guidelines

- Preserve upstream copyright, license, and credit notices. Never remove a
  credited author to make the fork look more original.
- Record every new or replacement sound, image, model, font, and logo in
  [docs/amalgam/PROVENANCE.md](docs/amalgam/PROVENANCE.md), including its
  source and license.
- Generated brand artwork lives under `brand/` and is rebuilt by
  `brand/tools/generate_brand_assets.py`. Keep generated files and the
  generator in the same change.
- Run `python scripts/check-amalgam-brand.py` before opening a brand-related
  change. Run it with `--release` before cutting any public build.
- Compatibility identifiers (`veloren-*` crates, binaries, `VELOREN_*`
  variables, userdata folders, plugin namespaces, and network protocol
  values) are deliberate. Do not mass-rename them as part of visual rebrand
  work.

## Upstream Veloren contributions

The upstream project's contribution rules and review process are separate from
this fork's. Read the [Veloren book](https://book.veloren.net) before sending
anything upstream, and do not describe this fork's generated brand artwork as
upstream-approved work.
