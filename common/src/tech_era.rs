//! Data-driven player tech eras.
//!
//! The five eras live in `assets/common/tech_eras.ron` together with the
//! research cost, the named story boss that opens each later era and the
//! race-specific recipes. Every recipe carries its own `EraId`; this module
//! only supplies the definitions, gating checks and the saved per-character
//! `TechEra` component.

use crate::assets::{AssetExt, Ron};
use serde::{Deserialize, Serialize};
use specs::{Component, DerefFlaggedStorage, VecStorage};
use std::sync::OnceLock;

/// The five player eras in advancement order.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum EraId {
    #[default]
    Stone,
    Bronze,
    Iron,
    Steel,
    Arcane,
}

impl EraId {
    pub const ALL: [Self; 5] = [
        Self::Stone,
        Self::Bronze,
        Self::Iron,
        Self::Steel,
        Self::Arcane,
    ];

    pub fn id_str(self) -> &'static str {
        match self {
            Self::Stone => "stone",
            Self::Bronze => "bronze",
            Self::Iron => "iron",
            Self::Steel => "steel",
            Self::Arcane => "arcane",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Stone => "Stone Age",
            Self::Bronze => "Bronze Age",
            Self::Iron => "Iron Age",
            Self::Steel => "Steel Age",
            Self::Arcane => "Arcane Age",
        }
    }

    pub fn name_key(self) -> String { format!("hud-tech_era-era-{}", self.id_str()) }

    pub fn unlock_key(self) -> String { format!("hud-tech_era-unlock-{}", self.id_str()) }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|era| era.id_str() == id)
    }

    pub fn next(self) -> Option<Self> {
        match self {
            Self::Stone => Some(Self::Bronze),
            Self::Bronze => Some(Self::Iron),
            Self::Iron => Some(Self::Steel),
            Self::Steel => Some(Self::Arcane),
            Self::Arcane => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResearchCost {
    /// Item definition id, e.g. `common.items.crafting_ing.stones`.
    pub item: String,
    pub amount: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EraDef {
    pub id: EraId,
    pub name: String,
    /// Materials consumed by the Seamforge research step that opens this era.
    /// Stone is the starting era and has no research cost.
    #[serde(default)]
    pub research_cost: Vec<ResearchCost>,
    /// Named story boss whose defeat opens this era as a breakthrough.
    #[serde(default)]
    pub boss_id: Option<String>,
    #[serde(default)]
    pub boss_name: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RaceRecipeTier {
    Early,
    Late,
}

impl RaceRecipeTier {
    pub fn label(self) -> &'static str {
        match self {
            Self::Early => "early",
            Self::Late => "late",
        }
    }
}

/// A recipe only the named race can learn and craft.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaceRecipeDef {
    pub race: String,
    pub recipe: String,
    pub tier: RaceRecipeTier,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TechEraData {
    pub eras: Vec<EraDef>,
    #[serde(default)]
    pub race_recipes: Vec<RaceRecipeDef>,
}

impl TechEraData {
    pub fn def(&self, era: EraId) -> Option<&EraDef> {
        self.eras.iter().find(|def| def.id == era)
    }

    pub fn race_recipe(&self, recipe_key: &str) -> Option<&RaceRecipeDef> {
        self.race_recipes
            .iter()
            .find(|race_recipe| race_recipe.recipe == recipe_key)
    }
}

fn data() -> &'static TechEraData {
    static DATA: OnceLock<TechEraData> = OnceLock::new();
    DATA.get_or_init(|| {
        Ron::<TechEraData>::load_expect("common.tech_eras")
            .read()
            .0
            .clone()
    })
}

/// All era definitions and race-specific recipes.
pub fn tech_era_data() -> &'static TechEraData { data() }

pub fn era_def(era: EraId) -> &'static EraDef {
    data()
        .def(era)
        .expect("every EraId has a definition in assets/common/tech_eras.ron")
}

pub fn next_era(current: EraId) -> Option<EraId> { current.next() }

/// The research step that opens the next era after `current`.
pub fn next_research(current: EraId) -> Option<&'static EraDef> {
    current.next().and_then(|next| data().def(next))
}

/// Named story boss whose defeat opens the next era after `current`.
pub fn next_boss(current: EraId) -> Option<&'static EraDef> { next_research(current) }

pub fn boss_for_era(era: EraId) -> Option<&'static EraDef> { Some(era_def(era)) }

pub fn boss_id_for_era(era: EraId) -> Option<&'static str> {
    era_def(era).boss_id.as_deref()
}

pub fn race_recipe(recipe_key: &str) -> Option<&'static RaceRecipeDef> {
    data().race_recipe(recipe_key)
}

pub fn race_marker_key(race: &str) -> String { format!("hud-tech_era-race-{race}") }

/// True when `race_id` matches the race requirement of `recipe_key`, or when
/// the recipe has no race requirement.
pub fn race_can_use_recipe(recipe_key: &str, race_id: Option<&str>) -> bool {
    race_recipe(recipe_key).is_none_or(|req| race_id == Some(req.race.as_str()))
}

/// Full gate for a recipe: current era must reach the recipe era and the
/// character race must match for race-specific recipes.
pub fn can_use_recipe(
    recipe_key: &str,
    recipe_era: EraId,
    current_era: EraId,
    race_id: Option<&str>,
) -> bool {
    recipe_era <= current_era && race_can_use_recipe(recipe_key, race_id)
}

/// Human-readable cost list used by the UI and chat messages.
pub fn research_cost_text(def: &EraDef) -> String {
    if def.research_cost.is_empty() {
        return "free".to_string();
    }
    def.research_cost
        .iter()
        .map(|cost| {
            let short = cost.item.rsplit('.').next().unwrap_or(cost.item.as_str());
            format!("{} x{}", short.replace('_', " "), cost.amount)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Per-character tech era progress, saved with the character.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TechEra {
    /// Highest era era reached by research or a boss breakthrough.
    pub current: EraId,
    /// Boss ids already credited as breakthroughs for this character.
    #[serde(default)]
    pub breakthroughs: Vec<String>,
}

impl Default for TechEra {
    fn default() -> Self {
        Self {
            current: EraId::Stone,
            breakthroughs: Vec::new(),
        }
    }
}

impl TechEra {
    pub fn current(&self) -> EraId { self.current }

    /// Advance to `era` if it is later than the current era. Returns true when
    /// the era advanced.
    pub fn unlock_era(&mut self, era: EraId) -> bool {
        if era > self.current {
            self.current = era;
            true
        } else {
            false
        }
    }

    pub fn record_breakthrough(&mut self, boss_id: &str) -> bool {
        if !self.breakthroughs.iter().any(|id| id == boss_id) {
            self.breakthroughs.push(boss_id.to_string());
        }
        era_def_target_for_boss(boss_id).is_some_and(|era| self.unlock_era(era))
    }

    /// The next era after the current one, if any.
    pub fn next(&self) -> Option<EraId> { self.current.next() }

    pub fn can_use_recipe(&self, recipe_key: &str, recipe_era: EraId, race_id: Option<&str>) -> bool {
        can_use_recipe(recipe_key, recipe_era, self.current, race_id)
    }
}

fn era_def_target_for_boss(boss_id: &str) -> Option<EraId> {
    data()
        .eras
        .iter()
        .find(|def| def.boss_id.as_deref() == Some(boss_id))
        .map(|def| def.id)
}

impl Component for TechEra {
    type Storage = DerefFlaggedStorage<Self, VecStorage<Self>>;
}
