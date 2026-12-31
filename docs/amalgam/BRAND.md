# Amalgam brand guidelines

Version 1.0 - 2026-12-29 - applies to Amalgam: The Shattered Realms, a community
rebrand of the open-source game Veloren.

## 1. Brand core

**Formal name:** Amalgam: The Shattered Realms  
**Short name:** Amalgam  
**Tagline:** The Shattered Realms  
**Campaign line:** A world forged from what broke.  
**Category:** multiplayer voxel action-adventure RPG  
**Current state:** pre-alpha identity fork of Veloren 0.18.0

### Positioning

Amalgam is what happens after the map breaks. It keeps the open, systemic,
multiplayer world of a voxel RPG and gives it a sharper promise: every region,
people, and ruin is a fragment of something older, bound to the others by
uneasy seams. The player explores, fights, trades, builds, and decides what the
new world is welded into.

### Story premise

The old realms did not simply fall; they were shattered and then fused. Now
teal shardlands and amber ember-reaches share one sky, one economy, and one
fracturing peace. The mark is the world in miniature: two unlike halves held
together by a burning seam.

This is brand framing for original Amalgam storytelling. The inherited world
simulation, entities, and procedural content remain Veloren-derived until the
differentiation work in the roadmap replaces or reworks them.

### Brand pillars

1. **Fractured, not ruined.** Broken pieces are raw material, not decoration.
   The tone is resourceful and tensile, not grimdark.
2. **Many realms, one world.** Difference is the point. Cool and warm, old and
   new, solo and multiplayer all share one system.
3. **A seam you can feel.** Craft, combat, travel, and trade should feel
   physical: weight, heat, friction, and the click of something fitting.
4. **Open by construction.** The code stays free software, the credits stay
   visible, and the community can inspect and reshape the world.

### Voice

Short. Concrete. Slightly molten, never purple.

- Prefer verbs and objects: forge, bind, split, cross, mend, hold.
- Use "fracture", "shard", "seam", "realm", and "forge" as a family, not in
  every sentence.
- Do not call Amalgam a sequel, remake, or official Veloren edition.
- Do not invent loyalty claims, player counts, or lore facts not present in
  the build.
- Always disclose the upstream relationship in first-run, store, and support
  copy.

Example copy:

- "A world forged from what broke."
- "Two skies. One seam. Hold it together."
- "Every realm fell. Something new is taking shape."
- "Fight across the fracture. Build where the pieces meet."

## 2. Name rules

| Context | Approved form |
|---|---|
| Window title, store listing, formal heading | `Amalgam: The Shattered Realms` |
| In-game version label, compact lockup, short reference | `Amalgam` |
| Engine name | `Amalgam engine` |
| Explaining lineage | `Amalgam, based on Veloren`, `Amalgam engine, based on Veloren`, or `built on the Veloren codebase` |
| Tagline in copy | `The Shattered Realms` only when Amalgam is already named nearby |

- Keep the colon in the formal title. Do not write `Amalgam - The Shattered
  Realms`, `Amalgam Shattered Realms`, or `Amalgam: Shattered Realms` in new
  copy.
- Do not abbreviate the title to `ASR` or `TSR`. Use `Amalgam`.
- Do not use `Veloren 2`, `New Veloren`, or anything implying succession or
  endorsement by the Veloren project.
- `Veloren` remains a proper noun and is never translated. `Amalgam` also stays
  untranslated. Only translate `The Shattered Realms` through the approved
  localization glossary.
- **Launch gate:** public naming and storefront clearance is not complete.
  Existing Steam products use both `Amalgam` and `Shattered Realms`; see the
  provenance and roadmap documents before buying domains, merchandise, or store
  placement.

## 3. Visual identity

### The mark

The emblem is a tall faceted crystal shard split into two halves by a jagged
molten-gold seam on a rounded midnight-navy badge:

- **Teal half (left):** the cool, living, arcane side of the fracture.
- **Amber half (right):** the warm, forged, contested side.
- **Gold seam:** raw energy binding unlike pieces into one object.

The seam is deliberately jagged. A clean straight line would read as a normal
gem; the break is the identity. The emblem and the key art are painted source
art (`brand/source/emblem.jpg` and `brand/source/key-art.jpg`); the key art
shows the same split crystal above a voxel world of floating islands, a
watchtower, and a lantern bearer. The wordmark stays outlined Metamorphous
beside the emblem badge.

The UI palette maps the same tokens into the game: midnight-ink panels
(`#081320`, `#040A12`), bronze resting frames (`#86643A`), amber highlight
(`#F2BC68`), teal press and stamina accents (`#2ED9C8`), and bone text
(`#F4EFE4`).

### Color palette

| Token | Hex | Role |
|---|---|---|
| Realm Ink | `#07111D` | Primary background, dark plates |
| Deep Current | `#0F2638` | Secondary surfaces, cards, headers |
| Night Glass | `#0C1A28` | In-game logo preview and dim surfaces |
| Fracture Teal | `#2ED9C8` | Cool accent, primary interactive highlight |
| Shard Light | `#6AF1DF` | Teal gradient highlight |
| Deep Teal | `#08687D` | Teal gradient shadow |
| Molten Gold | `#F2BC68` | Warm accent, seams, links on dark, subtitle |
| Seam Glow | `#FFC857` | Logo seam core and high-emphasis states |
| Ember | `#C86A2D` | Warm gradient shadow |
| Bone | `#F4EFE4` | Primary text and wordmark on dark |
| Slate Mist | `#9DB0C0` | Secondary text on dark, captions |
| Fracture Red | `#E5674C` | Destructive actions and urgent errors only |

Usage ratio: roughly 70% dark neutrals, 20% bone/slate text, 10% teal and amber
accents combined. Never put Teal and Gold at equal saturation behind body copy.

The SVG masters use gradient values close to these tokens. UI work should map
the same palette into existing game settings with contrast checked against
WCAG AA for body text.

### Typography

- **Display / wordmark:** Metamorphous Regular, bundled under
  `assets/voxygen/font/` with its OFL license. The logo is delivered as
  outlined vector paths and PNG, not live text.
- **Supporting / taglines:** Open Sans Regular, bundled with its license file,
  set in tracked uppercase for lockups.
- **In-game body and UI:** retain the existing bundled localization fonts.
  Do not replace UI fonts until glyph coverage is verified for every supported
  script.

### Lockup rules

Use the supplied assets from [`brand/README.md`](../../brand/README.md).

- The horizontal lockup is the full signature on dark backgrounds.
- The compact lockup is for the main menu and narrow placements.
- The icon is for app shells, executables, favicons, and square placements.
- Minimum widths: horizontal 360 px, compact 160 px, icon 16 px.
- Clear space: at least half the mark width on every side.
- Never place the ivory wordmark directly on white.
- Never add outlines, bevels, drop shadows, neon glows, or extra shards.
- Do not recreate the wordmark by typing `AMALGAM` in Metamorphous; the spacing
  and outlines in the supplied lockups are authoritative.
- Do not use the Veloren logo, `V` icon, or upstream banner in Amalgam
  materials.

### Desktop and app identity

| Surface | Value |
|---|---|
| Formal product name | `Amalgam: The Shattered Realms` |
| App ID / desktop file | `com.amalgam.shatteredrealms` |
| Window title | `Amalgam: The Shattered Realms` |
| Wayland app ID | `com.amalgam.shatteredrealms` |
| Window class | `amalgam` |
| Desktop icon name | `com.amalgam.shatteredrealms` |
| Main-menu compact logo | `assets/voxygen/element/v_logo.png` |
| Windows icon resource | `assets/voxygen/logo.ico` |
| Source of truth in code | `common/src/brand.rs` |

The Rust package names (`veloren-voxygen`, `veloren-server-cli`) stay unchanged
so the build stays compatible, but the player-facing executables are `amalgam`
and `amalgam-server`, and the engine name in player-visible text is
`Amalgam engine`. The old `userdata/voxygen` config folder and system `veloren`
userdata folder are copied to `amalgam` folders on first run.

## 4. Copy and localization

### First-run disclosure

Every first-run notice and store description must make these points clear:

1. Amalgam is a community rebrand built on Veloren.
2. Amalgam is not endorsed by the Veloren project.
3. Online play currently uses Veloren account services until the Amalgam auth
   service is live.
4. Code is GPL-3.0-or-later and upstream credits are preserved.

The English source of truth is
`assets/voxygen/i18n/en/main.ftl` and
`assets/voxygen/i18n/en/item/armor/armor.ftl`. Other locales were not rewritten
in this first pass; update them through the translation workstream rather than
literal find-and-replace, because several languages inflect the old name.

### Localization glossary

| English term | Rule |
|---|---|
| Amalgam | Product name; never translate or transliterate |
| The Shattered Realms | Subtitle; keep in English until the locale glossary is approved |
| Veloren | Upstream project name; never translate |
| shard | Prefer a concrete word for a broken piece, not "crystal" unless lore says so |
| seam | The binding crack; avoid words meaning a normal cloth seam when context is magical |
| realm | Match the game's existing locale word for region/world where possible |

Do not translate URLs, binary names, app IDs, or environment variables.

### Stale-copy rule

In player-facing English copy, `Veloren` may appear only in:

- an explicit lineage or non-endorsement statement,
- a live upstream account/doc/community link that is labeled as upstream,
- preserved credits or license text.

Anywhere else, use Amalgam or rewrite the line. The brand checker enforces the
current English surfaces.

## 5. Surfaces that intentionally keep Veloren names

These are compatibility identifiers, not brand defects:

| Surface | Why it stays |
|---|---|
| `veloren-*` crates and Cargo packages | Renaming breaks the workspace, patches, and external references for zero player benefit |
| `VELOREN_*` env vars | Accepted as legacy aliases; the new `AMALGAM_*` names are primary |
| old `veloren` userdata and `userdata/voxygen` config paths | Read once on first run and copied into the new `amalgam` folders so saves and settings keep loading |
| plugin WIT namespace `veloren:*` | Existing plugins would stop loading |
| network/query protocol identifiers | Multiplayer compatibility with existing servers and clients |
| upstream wiki/book links | They still resolve to the working upstream resource and are labeled as upstream; account and server defaults are now Amalgam-owned constants in `common/src/brand.rs` |

When a compatibility identifier is eventually replaced, provide an alias or
migration. Never combine an alias change with a visual redesign.

## 6. Asset approval checklist

- [ ] The correct lockup/icon file is used for the surface and background.
- [ ] Clear space and minimum size are respected.
- [ ] No Veloren logo or banner remains in new material.
- [ ] The formal title uses a colon and correct capitalization.
- [ ] Any mention of Veloren is attribution, disclosure, or a labeled upstream link.
- [ ] New music/art has a recorded source and license compatible with release.
- [ ] `python scripts/check-amalgam-brand.py` passes in development mode.
- [ ] Before a public build, `python scripts/check-amalgam-brand.py --release` passes.
