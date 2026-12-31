use crate::{
    comp::item::{Item, ItemKind},
    recipe::{Recipe, RecipeBookManifest},
};
use hashbrown::HashSet;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RecipeBook {
    recipe_groups: Vec<Item>,
    recipes: HashSet<String>,
}

impl RecipeBook {
    pub(super) fn get<'a>(
        &'a self,
        recipe_key: &str,
        rbm: &'a RecipeBookManifest,
    ) -> Option<&'a Recipe> {
        if self.recipes.iter().any(|r| r == recipe_key) {
            rbm.get(recipe_key)
        } else {
            None
        }
    }

    pub(super) fn len(&self) -> usize { self.recipes.len() }

    pub(super) fn iter(&self) -> impl ExactSizeIterator<Item = &String> { self.recipes.iter() }

    pub(super) fn iter_groups(&self) -> impl ExactSizeIterator<Item = &Item> {
        self.recipe_groups.iter()
    }

    pub(super) fn get_available_iter<'a>(
        &'a self,
        rbm: &'a RecipeBookManifest,
    ) -> impl Iterator<Item = (&'a String, &'a Recipe)> + 'a {
        self.recipes
            .iter()
            .filter_map(|recipe: &String| rbm.get(recipe).map(|rbm_recipe| (recipe, rbm_recipe)))
    }

    pub(super) fn reset(&mut self) {
        self.recipe_groups.clear();
        self.recipes.clear();
    }

    /// Pushes a group of recipes to the recipe book. If group already exists
    /// return the recipe group.
    pub(super) fn push_group(&mut self, group: Item) -> Result<(), Item> {
        if self
            .recipe_groups
            .iter()
            .any(|rg| rg.item_definition_id() == group.item_definition_id())
        {
            Err(group)
        } else {
            self.recipe_groups.push(group);
            self.update();
            Ok(())
        }
    }

    /// Syncs recipes hashset with recipe_groups vec
    pub(super) fn update(&mut self) {
        self.recipe_groups.iter().for_each(|group| {
            if let ItemKind::RecipeGroup { recipes } = &*group.kind() {
                self.recipes.extend(recipes.iter().map(String::from))
            }
        })
    }

    pub fn recipe_book_from_persistence(mut recipe_groups: Vec<Item>) -> Self {
        // Existing characters also learn the generated realm block recipes and
        // the overworld crafting recipes.
        for group_id in [
            crate::realm_blocks::RECIPE_GROUP_ITEM,
            crate::crafting::RECIPE_GROUP_ITEM,
        ] {
            let group = Item::new_from_asset_expect(group_id);
            if !recipe_groups
                .iter()
                .any(|existing| existing.item_definition_id() == group.item_definition_id())
            {
                recipe_groups.push(group);
            }
        }
        let mut book = Self {
            recipe_groups,
            recipes: HashSet::new(),
        };
        book.update();
        book
    }

    pub fn persistence_recipes_iter_with_index(&self) -> impl Iterator<Item = (usize, &Item)> {
        self.recipe_groups.iter().enumerate()
    }

    pub(super) fn is_known(&self, recipe_key: &str) -> bool { self.recipes.contains(recipe_key) }
}

#[cfg(test)]
mod tests {
    use crate::{
        comp::{
            Inventory,
            item::{
                Item, ItemBase, ItemKind, MaterialStatManifest, tool::AbilityMap,
            },
        },
        recipe::{RecipeInput, complete_recipe_book, default_component_recipe_book},
        terrain::SpriteKind,
    };
    use hashbrown::HashSet;

    fn load_recipe_items() -> Vec<Item> {
        Item::new_from_asset_glob("common.items.recipes.*").expect("The directory should exist")
    }

    fn load_recipe_list() -> HashSet<String> {
        let recipe_book = complete_recipe_book();
        let component_recipe_book = default_component_recipe_book();

        recipe_book
            .read()
            .keys()
            .cloned()
            .chain(
                component_recipe_book
                    .read()
                    .iter()
                    .map(|(_, cr)| &cr.recipe_book_key)
                    .cloned(),
            )
            .collect::<HashSet<_>>()
    }

    fn valid_recipe(recipe: &str) -> bool {
        let recipe_list = load_recipe_list();
        recipe_list.contains(recipe)
    }

    /// Verify that all recipes in recipe items point to a valid recipe
    #[test]
    fn validate_recipes() {
        let recipe_items = load_recipe_items();
        for item in recipe_items {
            let ItemKind::RecipeGroup { recipes } = &*item.kind() else {
                panic!("Expected item to be of kind RecipeGroup")
            };
            assert!(recipes.iter().all(|r| valid_recipe(r)));
        }
    }

    /// Verify that all recipes are contained in a recipe item
    #[test]
    fn recipes_reachable() {
        let recipe_items = load_recipe_items();
        let reachable_recipes = recipe_items
            .iter()
            .flat_map(|i| {
                if let ItemKind::RecipeGroup { recipes } = &*i.kind() {
                    recipes.to_vec()
                } else {
                    Vec::new()
                }
            })
            .collect::<HashSet<_>>();

        let recipe_list = load_recipe_list();

        for recipe in recipe_list.iter() {
            assert!(
                reachable_recipes.contains(recipe),
                "{recipe} was not found in a recipe item"
            );
        }
    }

    #[test]
    fn block_and_seamforge_recipes_craft_at_the_crafting_bench() {
        let recipe_book = complete_recipe_book();
        let rbm = recipe_book.read();
        let ability_map = AbilityMap::load().read();
        let msm = MaterialStatManifest::load().read();
        let expected = [
            ("block_earth", "common.items.blocks.earth"),
            ("block_grass", "common.items.blocks.grass"),
            ("block_sand", "common.items.blocks.sand"),
            ("block_stone", "common.items.blocks.stone"),
            ("block_wood_planks", "common.items.blocks.wood"),
            ("block_kingdom_banner", "common.items.blocks.kingdom_banner"),
            ("block_farm_plot", "common.items.blocks.farm_plot"),
            ("block_seamforge", "common.items.blocks.seamforge"),
        ];

        // The default recipe group is the one every new character receives.
        let default_group = Item::new_from_asset_expect("common.items.recipes.default");
        let ItemKind::RecipeGroup { recipes: default_keys } = &*default_group.kind() else {
            panic!("default recipe item must be a recipe group");
        };

        for (recipe_key, output_id) in expected {
            assert!(
                default_keys.iter().any(|key| key == recipe_key),
                "{recipe_key} is not in the default recipe group"
            );
            let recipe = rbm
                .get(recipe_key)
                .unwrap_or_else(|| panic!("missing recipe {recipe_key}"));
            assert_eq!(
                recipe.craft_sprite,
                Some(SpriteKind::CraftingBench),
                "{recipe_key} must be craftable at the crafting bench"
            );
            assert_eq!(recipe.output.0.id(), output_id, "{recipe_key} output");

            let mut inventory = Inventory::with_empty();
            for (input, amount, _) in recipe.inputs() {
                let RecipeInput::Item(def) = input else {
                    panic!("{recipe_key} uses a non-item ingredient");
                };
                let mut item = Item::new_from_item_base(
                    ItemBase::Simple(def.clone()),
                    Vec::new(),
                    &ability_map,
                    &msm,
                );
                if amount > 1 {
                    item.set_amount(amount)
                        .expect("recipe ingredient must be stackable");
                }
                inventory
                    .push(item)
                    .expect("test inventory has room for ingredients");
            }

            let slots = recipe
                .inventory_contains_ingredients(&inventory, 1)
                .unwrap_or_else(|missing| panic!("{recipe_key} missing ingredients: {missing:?}"));
            let crafted = recipe
                .craft_simple(&mut inventory, slots, &ability_map, &msm)
                .unwrap_or_else(|missing| panic!("{recipe_key} could not craft: {missing:?}"));
            assert_eq!(crafted.len(), recipe.output.1 as usize);
            assert!(crafted.iter().all(|item| item.item_definition_id().to_owned()
                == crate::comp::item::ItemDefinitionIdOwned::Simple(output_id.to_owned())));
        }
    }
}
