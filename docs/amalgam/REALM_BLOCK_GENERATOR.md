# Realm block and crop generator

Every generated realm (Hearthwake Reach, Cinderfall Marches) has its own block
set, crop set, dishes, item assets, block recipes, textures and locale text. All
of it comes from one realm-agnostic script so a new realm is a config entry.

## Rerun

Run from the repository root:

```
python scripts/generate_realm_blocks.py
python scripts/generate_realm_blocks.py --realm hearthwake_reach
python scripts/generate_realm_blocks.py --realm cinderfall_marches
```

Python 3 and Pillow (`PIL`) are needed. The realm config table at the top of
the script holds each realm id, display name, prefix, palette materials, themed
shape/finish names, station names, 40 decor pieces, 12 crops and 4 dish kinds.

## What the generator writes for each realm

- `assets/common/realm_content/<realm>_blocks.ron`
  - 14 materials x 12 shapes x 6 finishes = 1,008 grid blocks.
  - 40 decor blocks.
  - 1,048 block types in total.
  - Each block has an id, unique colour, display name, crafting station and
    station sprite (`Forge`, `Anvil`, `CraftingBench`), recipe, where it is
    found and its texture paths.
- `assets/common/realm_content/<realm>_crops.ron`
  - 12 crops, each with a seed, 4 growth stages, a harvest item and 4 dishes
    that use only that realm's crops.
- `assets/common/items/realm_blocks/<realm>/`
  - One block item per block (placeable `RealmBlock` or `GlowingRealmBlock`
    with its unique colour), plus raw stock and finish binder ingredients.
- `assets/common/items/realm_crops/<realm>/`
  - Seed, harvest and dish items.
- `assets/voxygen/texture/realms/<realm>/blocks/`
  - One 32x32 PNG per block texture map, named `<block_id>_<map>.png`.
  - Maps are `albedo` (colour), `normal`, `roughness`, and `emission` for
    glowing blocks only.
  - Each block gets its own seed, shape pattern, finish pattern and material
    colour, so no two blocks share a texture. Colours are unique across realms.
- `assets/voxygen/texture/realms/<realm>/crops/` and `dishes/`
  - 4 crop stage PNGs per crop and one dish icon per dish.
- `assets/voxygen/i18n/<locale>/item/items/realm_<realm>.ftl`
  - English stopgap names and descriptions for every block, ingredient, crop,
    seed and dish in all 43 locales.

## Shared outputs

These files are rewritten between marker lines so other entries keep working:

- `assets/common/realm_block_recipes.ron` (all block recipes, merged into the
  recipe book by `common/src/recipe.rs`)
- `assets/common/items/recipes/realm_blocks.ron` (recipe group given to new
  and existing characters)
- `assets/common/item_i18n_manifest.ron` (`REALM_BLOCKS_CROPS` section)
- `assets/voxygen/item_image_manifest.ron` (`REALM_BLOCKS_CROPS` section)

## Check

`common/src/realm_blocks.rs` loads both realms and exposes `content_errors()`.
The tests fail when:

- two blocks share a texture (path or content) or a colour,
- a block has no albedo, normal or roughness texture,
- a glowing block has no emission map or a non-glowing block has one,
- the block count or grid/decor counts are wrong,
- a block item, ingredient, crop, seed or dish item asset is missing,
- a block recipe is missing from the recipe manifest or recipe group,
- a crop is missing its seed, 4 growth stages, harvest item or 4 dishes,
- a dish uses a crop from outside its realm,
- any of the 43 locales is missing a name entry.
