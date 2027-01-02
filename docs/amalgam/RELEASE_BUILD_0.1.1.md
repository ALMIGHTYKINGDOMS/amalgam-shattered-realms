# Amalgam 0.1.1 release build

Version: 0.1.1 (engine version in `common/src/brand.rs` and `VERSION.txt`)
Base: `voxygen-fix` at `a10bb14`
Release branch: `release-0.1.1`, pushed to `voxygen-fix`
Build commit: `3375db1` (exe and assets) plus the docs commit that adds this note.

## Merges into release-0.1.1

Each branch merged separately, one commit each, both features kept:

| Branch | Commit | Conflicts |
| --- | --- | --- |
| `mythic-beasts` | `c8b988f` | 20 (mob_art union, i18n, recipes, block/rtsim site union) |
| `sky-caves` | `8a15e94` (round 9) | 9 (sfx.ron/sfx mod union, hud/mod.rs, load.rs imports) |
| `hearthwake-wire` | `12a44c7` | 8 (bosses.rs tables, internal.ftl, story imports) |
| `navy-pirates` | `8244142` | 16 (particle.rs, load.rs, sfx.ron 17 Navy blocks) |
| `ocean-deep` | `baf46ab` | 28 (3-way text merges; bosses/kingdoms kept ours) |

## Compile fixes

- Removed a duplicate `id_for_block` in `common/src/overworld_blocks.rs`.
- Removed a duplicate match arm in `rtsim/src/generate/site.rs`.
- Restored `handle_class` and `handle_class_point` in `server/src/cmd.rs`.
- Fixed the navy ship event name and two borrows in `server/src/events/interaction.rs`.
- Repaired the broken `Outcome::NavySfx` and `Outcome::OceanBossSfx` match arms and duplicate enum variants in `voxygen/src/audio/sfx/mod.rs`.
- Restored the shipyard panel fields, drawing and look code in `voxygen/src/hud/mod.rs` and `voxygen/src/session/mod.rs` that the navy merge had deleted.
- `cargo check --release` clean for `veloren-common`, `veloren-world`, `veloren-server`, `veloren-voxygen`.

## Data repairs after the merges

- Rebuilt `assets/voxygen/audio/sfx.ron` (595 entries). Merge damage had left 43 blocks without closing brackets.
- Rebuilt `assets/common/overworld_art/mob_art.ron` (264 mobs, 46 sound families). Adds the 4 new mythic/sky mobs, the 10 Hearthwake delve bosses (their branch had appended them after the end of the file) and restored the 4 navy entries with shallow indentation.
- Added 10 delve boss voice kinds in `voxygen/src/audio/sfx/mod.rs` and their 40 Utterance blocks in `sfx.ron`.
- Added a `run` clip to the 10 delve boss animations and rewrote their textures as valid 512x512 PNGs (the generator had written 16x16 files with chunks in wrong order).
- Fixed `fishing.ftl`: golden carp description and the ice cod entries.
- Updated mob/family counts in `common/tests/overworld_mobs.rs` and `common/tests/overworld_art_resolution.rs` and allowed the `realm_delve_bosses` model folder there.

## Tests

- `veloren-common` targeted reruns: `hearthwake_art` (3 passed), `fishing` (5), `mythic_round7` (6), `overworld_art_resolution` (3), `overworld_mobs` (1), `sky_caves` (21) all pass.
- First full `veloren-common` run before the data repairs: 554 lib tests passed, 1 failed (`engine::parallel::tests::parallel_meshing_gains_on_multiple_chunks`, a timing test that fails under CPU load), plus the failures fixed above.
- Full test reruns and world/voxygen test counts: see the final report of the build turn.
