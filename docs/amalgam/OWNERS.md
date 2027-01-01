# Amalgam ownership map

**Date:** 2027-01-01

Amalgam is built by several chats at the same time. Each chat owns one area.
One file has one owner. A chat edits only files in its own area.

## 1. Areas and owners

| Area | Owner | Main files and folders |
|---|---|---|
| Kingdom | Kingdom chat | `common/src/kingdom.rs`, `common/src/kingdom/`, kingdom UI in `voxygen/src/hud/kingdom*` |
| Quests | Quests chat | `common/src/quest*`, quest UI and quest data |
| Realm | Realm chat | `common/src/realm*`, `rtsim/src/realm*`, realm portal and site code |
| Blocks | Blocks chat | `common/src/comp/block*`, `common/src/block*`, block item and recipe data, `scripts/generate_overworld_block*`, `scripts/generate_block_*` |
| Mobs | Mobs chat | `common/src/comp/agent*`, `common/src/comp/behavior*`, mob spawn data and mob balance tests |
| UI | UI chat | `voxygen/src/hud/`, `voxygen/src/menu/`, `voxygen/src/settings/`, `assets/voxygen/i18n/` |
| Renderer | Renderer chat | `voxygen/src/render/`, `voxygen/src/scene/`, `voxygen/src/anim/`, shaders |
| Build | Build chat | `Cargo.toml`, `Cargo.lock`, `scripts/`, `docs/amalgam/`, `ops/`, `installer/`, `services/amalgam-auth` |

New files that do not belong to a listed area go to the Build chat first, then
the owner is named here.

## 2. Clean-tree rules

1. **One worktree per chat.** Do not edit files in another chat's worktree or in
   the main `veloren-master` folder.
2. **Own branch per chat.** Work on a branch named after the area (for example
   `kingdom`, `ui`, `renderer`, `foundation`). Never commit on another chat's
   branch.
3. **Commit only your files.** `git status` must show no other chat's files.
   Stage paths by name (`git add path1 path2`), not `git add -A`.
4. **Leave the tree clean when you stop.** Commit your work or put it on a
   stash. Temporary copies used for a check (for example another crate's fixed
   file) must be removed before you commit.
5. **Do not commit missing-file patches for another area.** If `common` does not
   compile because a file in another area is missing, report the exact file to
   the owner. Do not push a copy of it on your branch.
6. **No push on a red build.** Do not push while `scripts/check.ps1` fails.
   The pre-push hook enforces this.
7. **Shared target dir only.** Use one shared cargo target directory
   (`CARGO_TARGET_DIR`) for all chats on the same machine, so crates compile
   once. Do not delete or clean the shared target dir while another chat is
   building.
8. **No windows in the background.** Chats run batch or headless only. Do not
   start the game window on the owner's PC.
9. **Small, named commits.** One change per commit. The message says what and
   why.
10. **Cross-area changes need a note.** If your change needs an edit in another
    area, write the exact edit in your report and let that owner make it.

## 3. Area change requests

When a chat needs a change in another area:

1. Do not edit the other area's file.
2. Write the file, the function or lines, and the reason in your report.
3. Name the owner in `OWNERS.md`. The owner makes the edit and reports back.
