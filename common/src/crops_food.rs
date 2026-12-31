//! Survival crops and food for the six realms.
//!
//! The data lives in `assets/common/survival/crops_food.ron`. Item definitions,
//! icons, recipes and locale entries are generated from the same table. This
//! module exposes the table and checks that the table, items, icons, recipes and
//! translations stay in sync.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

use crate::{comp::BuffKind, terrain::SpriteKind};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum SeedSource {
    GrassDrop,
    VillageFarmPlot,
    RealmNode,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
pub enum FoodEffect {
    Heal,
    Stamina,
    Warmth,
    HeatResist,
    StormResist,
    TideResist,
}

impl FoodEffect {
    /// Buff kinds applied by the generated consumable item for this effect.
    pub fn buff_kinds(self) -> &'static [BuffKind] {
        match self {
            FoodEffect::Heal => &[BuffKind::Saturation, BuffKind::Regeneration],
            FoodEffect::Stamina => &[BuffKind::EnergyRegen],
            FoodEffect::Warmth => &[BuffKind::Regeneration, BuffKind::IncreaseMaxHealth],
            FoodEffect::HeatResist => &[BuffKind::ProtectingWard],
            FoodEffect::StormResist => &[BuffKind::Fortitude, BuffKind::ProtectingWard],
            FoodEffect::TideResist => &[BuffKind::EnergyRegen, BuffKind::Fortitude],
        }
    }

    /// Effect that cures the given realm hazard.
    pub fn for_hazard(hazard: &str) -> Option<Self> {
        match hazard {
            "tide" | "drown" => Some(FoodEffect::TideResist),
            "heat" => Some(FoodEffect::HeatResist),
            "shock" => Some(FoodEffect::StormResist),
            "freeze" => Some(FoodEffect::Warmth),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum CureDrinkKind {
    Cure,
    Drink,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Ingredient {
    pub crop: String,
    pub amount: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CropDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub seed_name: String,
    pub seed_description: String,
    /// Item id whose generated icon is used for the crop.
    pub icon: String,
    /// Item id whose generated icon is used for the seed.
    pub seed_icon: String,
    pub stages: u8,
    pub grow_time_secs: f32,
    pub plot_tier: u8,
    pub yield_min: u32,
    pub yield_max: u32,
    pub seed_sources: Vec<SeedSource>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FoodDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub effect: FoodEffect,
    pub buff_secs: f32,
    pub ingredients: Vec<Ingredient>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CureDrinkDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub kind: CureDrinkKind,
    pub effect: FoodEffect,
    pub buff_secs: f32,
    pub targets_hazard: Option<String>,
    pub ingredients: Vec<Ingredient>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RealmSurvival {
    pub id: String,
    pub name: String,
    pub theme: String,
    /// Realm hazard id: `heat`, `freeze`, `drown`, `tide` or `shock`.
    pub hazard: String,
    pub crops: Vec<CropDef>,
    pub foods: Vec<FoodDef>,
    pub cures_drinks: Vec<CureDrinkDef>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CropsFoodData {
    pub realms: Vec<RealmSurvival>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurvivalItemKind {
    Seed,
    Crop,
    Food,
    CureDrink,
}

#[derive(Clone, Debug)]
pub struct SurvivalItemSpec {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon_source: String,
    pub kind: SurvivalItemKind,
}

const DATA_RON: &str = include_str!("../../assets/common/survival/crops_food.ron");

static DATA: OnceLock<CropsFoodData> = OnceLock::new();

pub fn data() -> &'static CropsFoodData {
    DATA.get_or_init(|| ron::from_str(DATA_RON).expect("valid survival crops and food data"))
}

impl CropsFoodData {
    pub fn realm(&self, id: &str) -> Option<&RealmSurvival> {
        self.realms.iter().find(|realm| realm.id == id)
    }

    pub fn crop(&self, realm_id: &str, crop_id: &str) -> Option<&CropDef> {
        self.realm(realm_id)?
            .crops
            .iter()
            .find(|crop| crop.id == crop_id)
            .or_else(|| crate::realm_blocks::crop_def(realm_id, crop_id))
    }

    /// All item ids, names, descriptions and icon sources implied by the table.
    pub fn item_specs(&self) -> Vec<SurvivalItemSpec> {
        let mut items = Vec::new();
        for realm in &self.realms {
            for crop in &realm.crops {
                items.push(SurvivalItemSpec {
                    id: seed_item_id(&realm.id, &crop.id),
                    name: crop.seed_name.clone(),
                    description: crop.seed_description.clone(),
                    icon_source: crop.seed_icon.clone(),
                    kind: SurvivalItemKind::Seed,
                });
                items.push(SurvivalItemSpec {
                    id: crop_item_id(&realm.id, &crop.id),
                    name: crop.name.clone(),
                    description: crop.description.clone(),
                    icon_source: crop.icon.clone(),
                    kind: SurvivalItemKind::Crop,
                });
            }
            for food in &realm.foods {
                items.push(SurvivalItemSpec {
                    id: item_id(&realm.id, &food.id),
                    name: food.name.clone(),
                    description: food.description.clone(),
                    icon_source: food.icon.clone(),
                    kind: SurvivalItemKind::Food,
                });
            }
            for cure in &realm.cures_drinks {
                items.push(SurvivalItemSpec {
                    id: item_id(&realm.id, &cure.id),
                    name: cure.name.clone(),
                    description: cure.description.clone(),
                    icon_source: cure.icon.clone(),
                    kind: SurvivalItemKind::CureDrink,
                });
            }
        }
        items
    }

    /// Every cooking recipe key for foods, cures and drinks.
    pub fn recipe_keys(&self) -> Vec<String> {
        let mut keys = Vec::new();
        for realm in &self.realms {
            for food in &realm.foods {
                keys.push(recipe_key(&realm.id, &food.id));
            }
            for cure in &realm.cures_drinks {
                keys.push(recipe_key(&realm.id, &cure.id));
            }
        }
        keys
    }
}

pub fn item_id(realm_id: &str, item: &str) -> String {
    format!("common.items.survival.{realm_id}.{item}")
}

pub fn crop_item_id(realm_id: &str, crop_id: &str) -> String {
    item_id(realm_id, crop_id)
}

pub fn seed_item_id(realm_id: &str, crop_id: &str) -> String {
    item_id(realm_id, &format!("{crop_id}_seed"))
}

pub fn recipe_key(realm_id: &str, item: &str) -> String {
    format!("survival_{realm_id}_{item}")
}

pub fn i18n_key(item_id: &str) -> String {
    if let Some(key) = crate::realm_blocks::item_i18n_key(item_id) {
        return key;
    }
    let suffix = item_id
        .strip_prefix("common.items.")
        .unwrap_or(item_id)
        .replace('.', "-");
    suffix
}

/// Visual growth family of a crop. Every family has its own 4-stage art.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CropFamily {
    Grain,
    Leafy,
    Root,
    Legume,
    Berry,
    Gourd,
    Spice,
}

impl CropFamily {
    pub const ALL: [CropFamily; 7] = [
        CropFamily::Grain,
        CropFamily::Leafy,
        CropFamily::Root,
        CropFamily::Legume,
        CropFamily::Berry,
        CropFamily::Gourd,
        CropFamily::Spice,
    ];

    pub fn id(self) -> &'static str {
        match self {
            CropFamily::Grain => "grain",
            CropFamily::Leafy => "leafy",
            CropFamily::Root => "root",
            CropFamily::Legume => "legume",
            CropFamily::Berry => "berry",
            CropFamily::Gourd => "gourd",
            CropFamily::Spice => "spice",
        }
    }
}

/// Classify a crop id into its visual family.
pub fn crop_family(crop_id: &str) -> Option<CropFamily> {
    if crop_id.contains("berry") {
        Some(CropFamily::Berry)
    } else if ["pea", "bean", "lentil", "soy"]
        .iter()
        .any(|keyword| crop_id.contains(keyword))
    {
        Some(CropFamily::Legume)
    } else if ["cabbage", "cress", "leek", "kale", "lettuce"]
        .iter()
        .any(|keyword| crop_id.contains(keyword))
    {
        Some(CropFamily::Leafy)
    } else if [
        "beet", "onion", "radish", "turnip", "potato", "carrot", "root", "yam",
    ]
    .iter()
    .any(|keyword| crop_id.contains(keyword))
    {
        Some(CropFamily::Root)
    } else if ["pumpkin", "melon", "squash", "gourd"]
        .iter()
        .any(|keyword| crop_id.contains(keyword))
    {
        Some(CropFamily::Gourd)
    } else if crop_id.contains("pepper") {
        Some(CropFamily::Spice)
    } else if [
        "barley", "oats", "wheat", "rye", "rice", "corn", "millet", "grain",
    ]
    .iter()
    .any(|keyword| crop_id.contains(keyword))
    {
        Some(CropFamily::Grain)
    } else {
        None
    }
}

/// Sprite kind for a crop family at one of the four visual growth stages.
pub fn crop_sprite(family: CropFamily, visual_stage: u8) -> SpriteKind {
    match (family, visual_stage.min(3)) {
        (CropFamily::Grain, 0) => SpriteKind::SurvivalGrainStage0,
        (CropFamily::Grain, 1) => SpriteKind::SurvivalGrainStage1,
        (CropFamily::Grain, 2) => SpriteKind::SurvivalGrainStage2,
        (CropFamily::Grain, _) => SpriteKind::SurvivalGrainStage3,
        (CropFamily::Leafy, 0) => SpriteKind::SurvivalLeafyStage0,
        (CropFamily::Leafy, 1) => SpriteKind::SurvivalLeafyStage1,
        (CropFamily::Leafy, 2) => SpriteKind::SurvivalLeafyStage2,
        (CropFamily::Leafy, _) => SpriteKind::SurvivalLeafyStage3,
        (CropFamily::Root, 0) => SpriteKind::SurvivalRootStage0,
        (CropFamily::Root, 1) => SpriteKind::SurvivalRootStage1,
        (CropFamily::Root, 2) => SpriteKind::SurvivalRootStage2,
        (CropFamily::Root, _) => SpriteKind::SurvivalRootStage3,
        (CropFamily::Legume, 0) => SpriteKind::SurvivalLegumeStage0,
        (CropFamily::Legume, 1) => SpriteKind::SurvivalLegumeStage1,
        (CropFamily::Legume, 2) => SpriteKind::SurvivalLegumeStage2,
        (CropFamily::Legume, _) => SpriteKind::SurvivalLegumeStage3,
        (CropFamily::Berry, 0) => SpriteKind::SurvivalBerryStage0,
        (CropFamily::Berry, 1) => SpriteKind::SurvivalBerryStage1,
        (CropFamily::Berry, 2) => SpriteKind::SurvivalBerryStage2,
        (CropFamily::Berry, _) => SpriteKind::SurvivalBerryStage3,
        (CropFamily::Gourd, 0) => SpriteKind::SurvivalGourdStage0,
        (CropFamily::Gourd, 1) => SpriteKind::SurvivalGourdStage1,
        (CropFamily::Gourd, 2) => SpriteKind::SurvivalGourdStage2,
        (CropFamily::Gourd, _) => SpriteKind::SurvivalGourdStage3,
        (CropFamily::Spice, 0) => SpriteKind::SurvivalSpiceStage0,
        (CropFamily::Spice, 1) => SpriteKind::SurvivalSpiceStage1,
        (CropFamily::Spice, 2) => SpriteKind::SurvivalSpiceStage2,
        (CropFamily::Spice, _) => SpriteKind::SurvivalSpiceStage3,
    }
}

pub fn is_survival_crop_sprite(sprite: SpriteKind) -> bool {
    CropFamily::ALL.iter().any(|family| {
        (0..4).any(|stage| crop_sprite(*family, stage) == sprite)
    })
}

/// Dish art family. Dishes are grouped by family in art and manifests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DishFamily {
    SoupStew,
    Porridge,
    Bread,
    Pastry,
    Platter,
    Cure,
    Drink,
}

impl DishFamily {
    pub const ALL: [DishFamily; 7] = [
        DishFamily::SoupStew,
        DishFamily::Porridge,
        DishFamily::Bread,
        DishFamily::Pastry,
        DishFamily::Platter,
        DishFamily::Cure,
        DishFamily::Drink,
    ];

    pub fn id(self) -> &'static str {
        match self {
            DishFamily::SoupStew => "soup_stew",
            DishFamily::Porridge => "porridge",
            DishFamily::Bread => "bread",
            DishFamily::Pastry => "pastry",
            DishFamily::Platter => "platter",
            DishFamily::Cure => "cure",
            DishFamily::Drink => "drink",
        }
    }
}

/// Classify a food/cure/drink id into its dish art family.
pub fn dish_family(item: &str, kind: Option<CureDrinkKind>) -> DishFamily {
    if ["pie", "tart"].iter().any(|keyword| item.contains(keyword)) {
        DishFamily::Pastry
    } else if ["porridge", "gruel", "pudding"]
        .iter()
        .any(|keyword| item.contains(keyword))
    {
        DishFamily::Porridge
    } else if [
        "bread", "roll", "cake", "flatbread", "fishcake", "bake",
    ]
    .iter()
    .any(|keyword| item.contains(keyword))
    {
        DishFamily::Bread
    } else if ["soup", "stew", "chowder", "broth", "pot", "bowl"]
        .iter()
        .any(|keyword| item.contains(keyword))
    {
        DishFamily::SoupStew
    } else if kind == Some(CureDrinkKind::Cure) {
        DishFamily::Cure
    } else if kind == Some(CureDrinkKind::Drink) {
        DishFamily::Drink
    } else {
        DishFamily::Platter
    }
}

/// Compact shared-palette texture set for one realm.
#[derive(Clone, Debug, Deserialize)]
pub struct RealmTextureSet {
    pub id: String,
    pub palette: Vec<(u8, u8, u8)>,
    pub crops: String,
    pub ores: String,
    pub blocks: String,
    pub crop_names: Vec<String>,
    pub ore_names: Vec<String>,
    pub block_names: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct RealmTextureManifest {
    realms: Vec<RealmTextureSet>,
}

const REALM_TEXTURE_RON: &str = include_str!("../../assets/voxygen/texture/realms/manifest.ron");
static REALM_TEXTURES: OnceLock<Vec<RealmTextureSet>> = OnceLock::new();

/// The per-realm texture sets. One 8-colour palette is shared by the crops,
/// ores and building block textures of each realm.
pub fn realm_texture_sets() -> &'static [RealmTextureSet] {
    REALM_TEXTURES
        .get_or_init(|| {
            ron::from_str::<RealmTextureManifest>(REALM_TEXTURE_RON)
                .expect("valid realm texture manifest")
                .realms
        })
        .as_slice()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashSet, fs, path::PathBuf};

    fn repo_path(relative: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join(relative)
    }

    fn read_repo_file(relative: &str) -> String {
        fs::read_to_string(repo_path(relative))
            .unwrap_or_else(|err| panic!("could not read {relative}: {err}"))
    }

    const EXPECTED_REALMS: [&str; 6] = [
        "hearthwake_reach",
        "cinderfall_marches",
        "drowned_meridian",
        "stormfall_crags",
        "frostmere_expanse",
        "emberwaste_caldera",
    ];

    #[test]
    fn crop_table_has_six_realms_and_six_crops_each() {
        let data = data();
        let realm_ids: Vec<&str> = data.realms.iter().map(|realm| realm.id.as_str()).collect();
        assert_eq!(realm_ids.len(), 6);
        assert_eq!(realm_ids.iter().copied().collect::<HashSet<_>>().len(), 6);
        for expected in EXPECTED_REALMS {
            assert!(data.realm(expected).is_some(), "missing realm {expected}");
        }

        for realm in &data.realms {
            assert_eq!(
                realm.crops.len(),
                6,
                "{} must have 6 crops",
                realm.id
            );
            let mut crop_ids = HashSet::new();
            for crop in &realm.crops {
                assert!(crop_ids.insert(crop.id.clone()), "duplicate crop {}", crop.id);
                assert!(!crop.name.is_empty() && !crop.description.is_empty());
                assert!(!crop.seed_name.is_empty() && !crop.seed_description.is_empty());
                assert!(
                    (3..=6).contains(&crop.stages),
                    "{} stages out of range",
                    crop.id
                );
                assert!(
                    (1..=3).contains(&crop.plot_tier),
                    "{} plot tier out of range",
                    crop.id
                );
                assert!(
                    crop.grow_time_secs.is_finite() && (45.0..=300.0).contains(&crop.grow_time_secs),
                    "{} grow time out of range",
                    crop.id
                );
                assert!(crop.yield_min >= 1 && crop.yield_max >= crop.yield_min);
                assert!(
                    crop.seed_sources.contains(&SeedSource::GrassDrop)
                        && crop.seed_sources.contains(&SeedSource::VillageFarmPlot)
                        && crop.seed_sources.contains(&SeedSource::RealmNode),
                    "{} must have all three seed sources",
                    crop.id
                );
            }
            assert_eq!(
                crop_ids.len(),
                realm.crops.len(),
                "crop ids must be unique in {}",
                realm.id
            );
        }
    }

    #[test]
    fn grow_time_and_yield_are_valid_and_theme_scaled() {
        let data = data();
        for realm in &data.realms {
            for crop in &realm.crops {
                assert!(crop.grow_time_secs >= 45.0);
                assert!(crop.grow_time_secs <= 300.0);
                assert!(crop.yield_min >= 1);
                assert!(crop.yield_max >= crop.yield_min);
                assert!(crop.yield_max <= 5);
            }
        }
        // Cold and hot high-tier crops take longer than easy starter crops.
        let frost = data.realm("frostmere_expanse").unwrap();
        let frost_times: Vec<f32> = frost.crops.iter().map(|c| c.grow_time_secs).collect();
        assert!(frost_times.iter().all(|&t| t >= 135.0));
        let hearth = data.realm("hearthwake_reach").unwrap();
        let barley = hearth.crops.iter().find(|c| c.id == "barley").unwrap();
        assert_eq!(barley.grow_time_secs, 90.0);
        assert_eq!((barley.yield_min, barley.yield_max), (2, 4));
        let ice_berry = frost.crops.iter().find(|c| c.id == "ice_berry").unwrap();
        assert!(ice_berry.grow_time_secs > barley.grow_time_secs);
        assert!(ice_berry.plot_tier > barley.plot_tier);
    }

    #[test]
    fn every_realm_has_12_to_15_foods_with_effect_and_timer() {
        let data = data();
        for realm in &data.realms {
            assert!(
                (12..=15).contains(&realm.foods.len()),
                "{} has {} foods",
                realm.id,
                realm.foods.len()
            );
            let crop_ids: HashSet<&str> = realm.crops.iter().map(|c| c.id.as_str()).collect();
            let mut food_ids = HashSet::new();
            for food in &realm.foods {
                assert!(food_ids.insert(food.id.clone()), "duplicate food {}", food.id);
                assert!(!food.name.is_empty() && !food.description.is_empty());
                assert!(food.buff_secs > 0.0 && food.buff_secs <= 120.0);
                assert!(
                    !food.effect.buff_kinds().is_empty(),
                    "{} has no buff kinds",
                    food.id
                );
                assert!(!food.ingredients.is_empty());
                for ingredient in &food.ingredients {
                    assert!(ingredient.amount > 0);
                    assert!(
                        crop_ids.contains(ingredient.crop.as_str()),
                        "{} uses foreign crop {}",
                        food.id,
                        ingredient.crop
                    );
                }
                assert_eq!(
                    food.icon,
                    item_id(&realm.id, &food.id),
                    "{} must use its own generated icon",
                    food.id
                );
            }
            let effects: HashSet<FoodEffect> = realm.foods.iter().map(|f| f.effect).collect();
            assert!(
                effects.contains(&FoodEffect::Heal) && effects.contains(&FoodEffect::Stamina),
                "{} needs heal and stamina foods",
                realm.id
            );
        }
        let has = |realm_id: &str, effect: FoodEffect| {
            data.realm(realm_id)
                .unwrap()
                .foods
                .iter()
                .any(|food| food.effect == effect)
        };
        assert!(has("frostmere_expanse", FoodEffect::Warmth));
        assert!(has("cinderfall_marches", FoodEffect::HeatResist));
        assert!(has("emberwaste_caldera", FoodEffect::HeatResist));
        assert!(has("stormfall_crags", FoodEffect::StormResist));
        assert!(has("hearthwake_reach", FoodEffect::TideResist));
        assert!(has("drowned_meridian", FoodEffect::TideResist));
    }

    #[test]
    fn every_realm_has_two_cures_and_drinks() {
        let data = data();
        for realm in &data.realms {
            assert_eq!(
                realm.cures_drinks.len(),
                2,
                "{} needs 2 cures/drinks",
                realm.id
            );
            let crop_ids: HashSet<&str> = realm.crops.iter().map(|c| c.id.as_str()).collect();
            let cures: Vec<&CureDrinkDef> = realm
                .cures_drinks
                .iter()
                .filter(|c| c.kind == CureDrinkKind::Cure)
                .collect();
            let drinks: Vec<&CureDrinkDef> = realm
                .cures_drinks
                .iter()
                .filter(|c| c.kind == CureDrinkKind::Drink)
                .collect();
            assert_eq!(cures.len(), 1);
            assert_eq!(drinks.len(), 1);
            let cure = cures[0];
            assert_eq!(cure.targets_hazard.as_deref(), Some(realm.hazard.as_str()));
            assert_eq!(
                Some(cure.effect),
                FoodEffect::for_hazard(&realm.hazard),
                "{} cure must match hazard",
                realm.id
            );
            assert!(cure.buff_secs >= 90.0);
            let drink = drinks[0];
            assert!(drink.targets_hazard.is_none());
            assert!(drink.buff_secs >= 180.0);
            for item in &realm.cures_drinks {
                assert!(!item.name.is_empty() && !item.description.is_empty());
                assert_eq!(
                    item.icon,
                    item_id(&realm.id, &item.id),
                    "{} must use its own generated icon",
                    item.id
                );
                assert!(!item.ingredients.is_empty());
                for ingredient in &item.ingredients {
                    assert!(crop_ids.contains(ingredient.crop.as_str()));
                }
            }
        }
    }

    #[test]
    fn recipes_are_in_recipe_book_and_default_group() {
        let data = data();
        let keys = data.recipe_keys();
        let expected_recipes: usize = data
            .realms
            .iter()
            .map(|r| r.foods.len() + r.cures_drinks.len())
            .sum();
        assert_eq!(keys.len(), expected_recipes);
        assert_eq!(keys.iter().collect::<HashSet<_>>().len(), keys.len());

        let manifest = read_repo_file("assets/common/recipe_book_manifest.ron");
        let default_group = read_repo_file("assets/common/items/recipes/default.ron");
        for realm in &data.realms {
            let crop_ids: HashSet<&str> = realm.crops.iter().map(|c| c.id.as_str()).collect();
            for (item, drink) in realm
                .foods
                .iter()
                .map(|f| (f.id.as_str(), false))
                .chain(realm.cures_drinks.iter().map(|c| (c.id.as_str(), true)))
            {
                let key = recipe_key(&realm.id, item);
                assert!(manifest.contains(&format!("\"{key}\": (")), "recipe manifest missing {key}");
                assert!(
                    manifest.contains(&format!(
                        "output: (\"{}\", 1)",
                        item_id(&realm.id, item)
                    )),
                    "recipe output missing for {key}"
                );
                assert!(
                    default_group.contains(&format!("\"{key}\"")),
                    "default recipe group missing {key}"
                );
                let entry_start = manifest.find(&format!("\"{key}\": (")).unwrap();
                let entry_end = manifest[entry_start..]
                    .find("    ),")
                    .map(|i| entry_start + i)
                    .unwrap_or(manifest.len());
                let entry = &manifest[entry_start..entry_end];
                assert!(entry.contains("craft_sprite: Some(CookingPot),"));
                assert!(entry.contains("era: Stone,"));
                if drink {
                    assert!(entry.contains("common.items.crafting_ing.empty_vial"));
                }
                for ingredient in realm
                    .foods
                    .iter()
                    .find(|f| f.id == item)
                    .map(|f| &f.ingredients)
                    .or_else(|| {
                        realm
                            .cures_drinks
                            .iter()
                            .find(|c| c.id == item)
                            .map(|c| &c.ingredients)
                    })
                    .unwrap()
                {
                    assert!(crop_ids.contains(ingredient.crop.as_str()));
                    assert!(entry.contains(&format!(
                        "common.items.survival.{}.{}",
                        realm.id, ingredient.crop
                    )));
                }
            }
        }
    }

    #[test]
    fn item_assets_icons_and_locales_are_complete() {
        let data = data();
        let specs = data.item_specs();
        assert_eq!(specs.len(), 156);

        let image_manifest = read_repo_file("assets/voxygen/item_image_manifest.ron");
        let i18n_manifest = read_repo_file("assets/common/item_i18n_manifest.ron");
        let en_ftl = read_repo_file("assets/voxygen/i18n/en/item/items/survival.ftl");

        let locales: Vec<String> = fs::read_dir(repo_path("assets/voxygen/i18n"))
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(locales.len(), 43, "expected 43 locales, got {}", locales.len());

        let mut locale_files = Vec::new();
        for locale in &locales {
            let path = repo_path(&format!(
                "assets/voxygen/i18n/{locale}/item/items/survival.ftl"
            ));
            let content = fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("missing locale file {locale}: {err}"));
            locale_files.push((locale.clone(), content));
        }

        for spec in &specs {
            // Item RON file exists on disk under its item path.
            let asset_path = format!(
                "assets/common/items/{}.ron",
                spec.id
                    .strip_prefix("common.items.")
                    .expect("item id prefix")
                    .replace('.', "/")
            );
            assert!(repo_path(&asset_path).exists(), "missing {asset_path}");

            // Each item has its own generated icon entry.
            assert_eq!(
                spec.icon_source, spec.id,
                "{} must reference its own icon",
                spec.id
            );
            assert!(
                image_manifest.contains(&format!("Simple(\"{}\"): VoxTrans(", spec.id)),
                "image manifest missing {}",
                spec.id
            );

            // Name and description exist in the item i18n manifest and every locale.
            let key = i18n_key(&spec.id);
            assert!(
                i18n_manifest.contains(&format!("Simple(\"{}\"): \"{key}\"", spec.id)),
                "item i18n manifest missing {}",
                spec.id
            );
            assert!(en_ftl.contains(&format!("{key} = {}", spec.name)));
            assert!(en_ftl.contains(&format!(".desc = {}", spec.description)));
            let entry = format!("{key} = {}\n    .desc = {}\n", spec.name, spec.description);
            for (locale, content) in &locale_files {
                assert!(
                    content.contains(&entry),
                    "{locale} survival.ftl is missing {key}"
                );
            }
        }
    }

    fn manifest_model(manifest: &str, item_id: &str) -> Option<String> {
        let needle = format!("Simple(\"{item_id}\"): VoxTrans(");
        let start = manifest.find(&needle)? + needle.len();
        let rest = &manifest[start..];
        let end = rest.find("),")?;
        let entry = &rest[..end];
        let open = entry.find('"')? + 1;
        let close = entry[open..].find('"')? + open;
        Some(entry[open..close].to_string())
    }

    fn voxel_asset_path(specifier: &str) -> PathBuf {
        let rel = specifier
            .strip_prefix("voxel.")
            .unwrap_or(specifier)
            .replace('.', "/");
        repo_path(&format!("assets/voxygen/voxel/{rel}.vox"))
    }

    #[test]
    fn every_survival_crop_dish_storage_and_tech_era_item_has_real_icon() {
        let data = data();
        let manifest = read_repo_file("assets/voxygen/item_image_manifest.ron");
        let mut checked = Vec::new();
        for realm in &data.realms {
            for crop in &realm.crops {
                checked.push(seed_item_id(&realm.id, &crop.id));
                checked.push(crop_item_id(&realm.id, &crop.id));
            }
            for food in &realm.foods {
                let id = item_id(&realm.id, &food.id);
                let family = dish_family(&food.id, None);
                let model = manifest_model(&manifest, &id)
                    .unwrap_or_else(|| panic!("missing icon for {id}"));
                assert!(
                    model.contains(&format!(".dishes.{}.{}", family.id(), realm.id)),
                    "dish {id} must use a {}-family dish icon, got {model}",
                    family.id()
                );
                checked.push(id);
            }
            for cure in &realm.cures_drinks {
                let id = item_id(&realm.id, &cure.id);
                let family = dish_family(&cure.id, Some(cure.kind));
                let model = manifest_model(&manifest, &id)
                    .unwrap_or_else(|| panic!("missing icon for {id}"));
                assert!(
                    model.contains(&format!(".dishes.{}.{}", family.id(), realm.id)),
                    "dish {id} must use a {}-family dish icon, got {model}",
                    family.id()
                );
                checked.push(id);
            }
        }
        // Garden bed, storage blocks and every tech era research cost.
        checked.push("common.items.survival.garden_bed".to_string());
        for id in [
            "common.items.blocks.small_crate",
            "common.items.blocks.locker",
            "common.items.blocks.vault",
        ] {
            checked.push(id.to_string());
        }
        let tech_eras = read_repo_file("assets/common/tech_eras.ron");
        for line in tech_eras.lines() {
            if let Some(start) = line.find("item: \"") {
                let rest = &line[start + 7..];
                if let Some(end) = rest.find('"') {
                    checked.push(rest[..end].to_string());
                }
            }
        }
        assert!(checked.len() >= 156 + 5 + 5);
        for id in &checked {
            let model = manifest_model(&manifest, id)
                .unwrap_or_else(|| panic!("missing icon for {id}"));
            assert!(
                !model.starts_with("voxel.item.food.") && !model.contains(".lettuce"),
                "{id} still uses placeholder icon {model}"
            );
            let path = voxel_asset_path(&model);
            let bytes = fs::read(&path)
                .unwrap_or_else(|err| panic!("missing icon model {} for {id}: {err}", path.display()));
            assert!(
                bytes.starts_with(b"VOX "),
                "icon model {} for {id} is not a vox file",
                path.display()
            );
        }
        // Every dish family is represented and mapped by the table.
        let families: HashSet<DishFamily> = data
            .realms
            .iter()
            .flat_map(|realm| {
                realm
                    .foods
                    .iter()
                    .map(|food| dish_family(&food.id, None))
                    .chain(
                        realm
                            .cures_drinks
                            .iter()
                            .map(|cure| dish_family(&cure.id, Some(cure.kind))),
                    )
            })
            .collect();
        for family in DishFamily::ALL {
            assert!(families.contains(&family), "no dishes use family {}", family.id());
        }
    }

    #[test]
    fn garden_bed_has_four_growth_stage_models_per_crop_family() {
        let data = data();
        let manifest = read_repo_file("assets/voxygen/voxel/sprite_manifest.ron");
        let mut used_families = HashSet::new();
        for realm in &data.realms {
            for crop in &realm.crops {
                let family = crop_family(&crop.id)
                    .unwrap_or_else(|| panic!("no visual family for {}", crop.id));
                used_families.insert(family);
            }
        }
        assert_eq!(used_families.len(), CropFamily::ALL.len());
        let mut kinds = HashSet::new();
        for family in CropFamily::ALL {
            for stage in 0..4u8 {
                let kind = crop_sprite(family, stage);
                assert!(kinds.insert(kind), "duplicate stage sprite for {} {stage}", family.id());
                assert!(is_survival_crop_sprite(kind));
                let model = format!("voxygen.voxel.sprite.survival_crops.{}_stage{stage}", family.id());
                assert!(
                    manifest.contains(&format!("model: \"{model}\"")),
                    "sprite manifest missing {model}"
                );
                let path = voxel_asset_path(model.trim_start_matches("voxygen."));
                let bytes = fs::read(&path)
                    .unwrap_or_else(|err| panic!("missing plant sprite {}: {err}", path.display()));
                assert!(bytes.starts_with(b"VOX "));
            }
        }
        assert_eq!(kinds.len(), 28);
    }

    fn png_chunk_list(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
        assert!(bytes.starts_with(b"\x89PNG\x0d\x0a\x1a\x0a"), "not a PNG");
        let mut chunks = Vec::new();
        let mut pos = 8;
        while pos + 8 <= bytes.len() {
            let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
            let tag = String::from_utf8_lossy(&bytes[pos + 4..pos + 8]).to_string();
            let data = bytes[pos + 8..pos + 8 + len].to_vec();
            chunks.push((tag, data));
            pos += 12 + len;
        }
        chunks
    }

    #[test]
    fn realm_textures_use_one_compact_shared_palette_per_realm() {
        let sets = realm_texture_sets();
        let data = data();
        assert_eq!(sets.len(), 6);
        for set in sets {
            let realm = data
                .realm(&set.id)
                .unwrap_or_else(|| panic!("unknown realm {}", set.id));
            assert!((4..=8).contains(&set.palette.len()), "{} palette too large", set.id);
            let unique: HashSet<_> = set.palette.iter().copied().collect();
            assert_eq!(unique.len(), set.palette.len());
            assert_eq!(set.crop_names.len(), realm.crops.len());
            assert!(!set.ore_names.is_empty() && !set.block_names.is_empty());
            for spec in [&set.crops, &set.ores, &set.blocks] {
                let rel = spec
                    .strip_prefix("voxygen.")
                    .unwrap_or(spec)
                    .replace('.', "/");
                let path = repo_path(&format!("assets/voxygen/{rel}.png"));
                let bytes = fs::read(&path)
                    .unwrap_or_else(|err| panic!("missing realm texture {}: {err}", path.display()));
                assert!(
                    bytes.len() <= 1024,
                    "{} is too large for a low-memory realm texture: {} bytes",
                    path.display(),
                    bytes.len()
                );
                let chunks = png_chunk_list(&bytes);
                let ihdr = chunks.iter().find(|(tag, _)| tag == "IHDR").unwrap();
                let width = u32::from_be_bytes(ihdr.1[0..4].try_into().unwrap());
                let height = u32::from_be_bytes(ihdr.1[4..8].try_into().unwrap());
                assert_eq!((width, height), (16, 16));
                assert_eq!(ihdr.1[9], 3, "texture must be indexed PNG");
                let plte = chunks.iter().find(|(tag, _)| tag == "PLTE").unwrap();
                let palette: Vec<(u8, u8, u8)> = plte
                    .1
                    .chunks(3)
                    .map(|c| (c[0], c[1], c[2]))
                    .collect();
                assert_eq!(palette, set.palette, "{} does not share its realm palette", path.display());
            }
        }
    }
}
