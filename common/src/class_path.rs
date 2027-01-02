//! Data-driven class paths and skill trees.
//!
//! Each class path is a RON file under `assets/common/classes/`. A path holds
//! a tree of skill rows with a name, icon id, description, effect, cooldown,
//! cost, ranks and an optional prerequisite. The loader validates all ids so
//! that new paths and skill rows can be added as pure data.

use crate::assets::{AssetExt, Ron};
use serde::{Deserialize, Serialize};
use specs::{Component, DerefFlaggedStorage, VecStorage};
use std::collections::BTreeMap;
use std::fmt;

/// Directory that holds class path definitions.
pub const CLASS_PATH_ASSET_DIR: &str = "common.classes";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkillKind {
    /// Can be cast on demand with the class skill key.
    Active,
    /// Always applies its effect to the owner's stats.
    Passive,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SkillEffect {
    /// Direct damage to hostile entities in a radius.
    Damage {
        amount: f32,
        #[serde(default = "default_radius")]
        radius: f32,
    },
    /// Movement speed increase for a duration (active) or passive bonus.
    Speed {
        amount: f32,
        #[serde(default = "default_duration")]
        duration: f32,
    },
    /// Damage reduction for a duration (active) or passive bonus.
    Defence {
        amount: f32,
        #[serde(default = "default_duration")]
        duration: f32,
    },
    /// Restore health to the owner.
    Healing { amount: f32 },
    /// Spell damage to hostile entities in a radius.
    Spell {
        amount: f32,
        #[serde(default = "default_radius")]
        radius: f32,
    },
}

fn default_radius() -> f32 { 4.0 }
fn default_duration() -> f32 { 6.0 }
fn default_ranks() -> u8 { 1 }

impl SkillEffect {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Damage { .. } => "damage",
            Self::Speed { .. } => "speed",
            Self::Defence { .. } => "defence",
            Self::Healing { .. } => "healing",
            Self::Spell { .. } => "spell",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkillDef {
    /// Unique id inside the path, e.g. `cleave`.
    pub id: String,
    pub name: String,
    /// Icon id that the UI can map to an icon asset.
    pub icon: String,
    pub description: String,
    pub kind: SkillKind,
    pub effect: SkillEffect,
    #[serde(default)]
    pub cooldown: f32,
    #[serde(default)]
    pub cost: f32,
    #[serde(default = "default_ranks")]
    pub ranks: u8,
    #[serde(default)]
    pub prereq: Option<String>,
    #[serde(default)]
    pub tier: u8,
}

/// Broad kind of class path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClassCategory {
    #[default]
    Base,
    Sin,
    God,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClassPathDef {
    /// Path id, e.g. `warrior`. Must match the asset file name.
    pub id: String,
    pub name: String,
    pub description: String,
    /// Icon id for the path in the UI.
    pub icon: String,
    /// Path that must be chosen before this prestige path can be picked.
    #[serde(default)]
    pub prestige_of: Option<String>,
    /// Base class, deadly sin or god-type class.
    #[serde(default)]
    pub category: ClassCategory,
    /// Resource that powers this class, e.g. Rage or Hunger.
    #[serde(default)]
    pub resource: String,
    /// Built-in cost of the class power.
    #[serde(default)]
    pub cost: String,
    /// How the class evolves with level and use.
    #[serde(default)]
    pub evolution: String,
    /// Short fantasy of the class.
    #[serde(default)]
    pub fantasy: String,
    /// Blessing granted by a god class. Empty for other classes.
    #[serde(default)]
    pub blessing: String,
    pub skills: Vec<SkillDef>,
}

impl ClassPathDef {
    pub fn skill(&self, id: &str) -> Option<&SkillDef> {
        self.skills.iter().find(|s| s.id == id)
    }

    /// The active skill that is unlocked first (first active row in the tree).
    pub fn first_active(&self) -> Option<&SkillDef> {
        self.skills.iter().find(|s| s.kind == SkillKind::Active)
    }

    pub fn active_skills(&self) -> impl Iterator<Item = &SkillDef> {
        self.skills.iter().filter(|s| s.kind == SkillKind::Active)
    }

    pub fn passive_skills(&self) -> impl Iterator<Item = &SkillDef> {
        self.skills.iter().filter(|s| s.kind == SkillKind::Passive)
    }

    /// Skills with no prerequisite start a branch of the tree.
    pub fn branch_roots(&self) -> Vec<&SkillDef> {
        self.skills.iter().filter(|s| s.prereq.is_none()).collect()
    }

    /// Number of branches in the skill tree.
    pub fn branch_count(&self) -> usize { self.branch_roots().len() }

    /// Sum of all passive bonuses of this path. Passive `amount` is a modifier
    /// bonus: 0.05 means +5% (or +5% damage reduction for `Defence`).
    pub fn passive_modifiers(&self) -> PassiveModifiers {
        let mut mods = PassiveModifiers::default();
        for skill in self.passive_skills() {
            match &skill.effect {
                SkillEffect::Damage { amount, .. } => mods.attack_damage += amount,
                SkillEffect::Speed { amount, .. } => mods.move_speed += amount,
                SkillEffect::Defence { amount, .. } => mods.damage_reduction += amount,
                SkillEffect::Healing { amount } => mods.max_health += amount,
                SkillEffect::Spell { amount, .. } => mods.max_energy += amount,
            }
        }
        mods
    }
}

/// Passive stat bonuses from a class path.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PassiveModifiers {
    /// Added to `Stats::attack_damage_modifier`.
    pub attack_damage: f32,
    /// Added to `Stats::move_speed_modifier`.
    pub move_speed: f32,
    /// Added to `Stats::damage_reduction.pos_mod`.
    pub damage_reduction: f32,
    /// Multiplier bonus on `Stats::max_health_modifiers.mult_mod`.
    pub max_health: f32,
    /// Multiplier bonus on `Stats::max_energy_modifiers.mult_mod`.
    pub max_energy: f32,
}

impl PassiveModifiers {
    pub fn is_empty(&self) -> bool {
        self.attack_damage.abs() < f32::EPSILON
            && self.move_speed.abs() < f32::EPSILON
            && self.damage_reduction.abs() < f32::EPSILON
            && self.max_health.abs() < f32::EPSILON
            && self.max_energy.abs() < f32::EPSILON
    }
}

/// Validated set of all class paths.
#[derive(Clone, Debug)]
pub struct ClassPathRegistry {
    paths: Vec<ClassPathDef>,
}

impl ClassPathRegistry {
    /// Load every file from `assets/common/classes/` and validate them.
    pub fn load() -> Result<Self, String> {
        let dir = crate::assets::load_rec_dir::<Ron<ClassPathDef>>(CLASS_PATH_ASSET_DIR)
            .map_err(|err| format!("Could not read {CLASS_PATH_ASSET_DIR}: {err}"))?;
        let mut paths = Vec::new();
        for asset_id in dir.read().ids() {
            let def = Ron::<ClassPathDef>::load_expect(asset_id).read().0.clone();
            let expected_id = asset_id
                .rsplit('.')
                .next()
                .unwrap_or(asset_id);
            if def.id != expected_id {
                return Err(format!(
                    "Class path id '{}' does not match asset '{}'",
                    def.id, asset_id
                ));
            }
            paths.push(def);
        }
        paths.sort_by(|a, b| a.id.cmp(&b.id));
        let registry = Self { paths };
        registry.validate()?;
        Ok(registry)
    }

    pub fn validate(&self) -> Result<(), String> {
        let mut seen_paths = std::collections::HashSet::new();
        for path in &self.paths {
            if path.id.trim().is_empty() {
                return Err("Class path has an empty id".into());
            }
            if !seen_paths.insert(path.id.as_str()) {
                return Err(format!("Duplicate class path id '{}'", path.id));
            }
        }
        for path in &self.paths {
            if path.skills.is_empty() {
                return Err(format!("Class path '{}' has no skills", path.id));
            }
            if let Some(prestige_of) = &path.prestige_of {
                if prestige_of == &path.id {
                    return Err(format!("Path '{}' is a prestige of itself", path.id));
                }
                if !seen_paths.contains(prestige_of.as_str()) {
                    return Err(format!(
                        "Path '{}' has unknown prestige_of '{}'",
                        path.id, prestige_of
                    ));
                }
            }
            let mut seen_skills = std::collections::HashSet::new();
            for skill in &path.skills {
                if skill.id.trim().is_empty() {
                    return Err(format!("Path '{}' has a skill with an empty id", path.id));
                }
                if !seen_skills.insert(skill.id.as_str()) {
                    return Err(format!(
                        "Path '{}' has duplicate skill id '{}'",
                        path.id, skill.id
                    ));
                }
                if skill.name.trim().is_empty() {
                    return Err(format!(
                        "Skill '{}/{}' has an empty name",
                        path.id, skill.id
                    ));
                }
                if skill.icon.trim().is_empty() {
                    return Err(format!(
                        "Skill '{}/{}' has an empty icon id",
                        path.id, skill.id
                    ));
                }
                if skill.ranks == 0 {
                    return Err(format!(
                        "Skill '{}/{}' must have at least one rank",
                        path.id, skill.id
                    ));
                }
                if !skill.cooldown.is_finite() || skill.cooldown < 0.0 {
                    return Err(format!(
                        "Skill '{}/{}' has invalid cooldown",
                        path.id, skill.id
                    ));
                }
                if !skill.cost.is_finite() || skill.cost < 0.0 {
                    return Err(format!(
                        "Skill '{}/{}' has invalid cost",
                        path.id, skill.id
                    ));
                }
                let (amount, radius, duration) = match &skill.effect {
                    SkillEffect::Damage { amount, radius }
                    | SkillEffect::Spell { amount, radius } => (*amount, Some(*radius), None),
                    SkillEffect::Speed { amount, duration }
                    | SkillEffect::Defence { amount, duration } => {
                        (*amount, None, Some(*duration))
                    },
                    SkillEffect::Healing { amount } => (*amount, None, None),
                };
                if !amount.is_finite() || amount <= 0.0 {
                    return Err(format!(
                        "Skill '{}/{}' needs a positive effect amount",
                        path.id, skill.id
                    ));
                }
                if skill.kind == SkillKind::Active {
                    if let Some(radius) = radius {
                        if !radius.is_finite() || radius <= 0.0 {
                            return Err(format!(
                                "Skill '{}/{}' needs a positive radius",
                                path.id, skill.id
                            ));
                        }
                    }
                    if let Some(duration) = duration {
                        if !duration.is_finite() || duration <= 0.0 {
                            return Err(format!(
                                "Skill '{}/{}' needs a positive duration",
                                path.id, skill.id
                            ));
                        }
                    }
                }
                if skill.kind == SkillKind::Active && skill.cooldown <= 0.0 {
                    return Err(format!(
                        "Active skill '{}/{}' needs a positive cooldown",
                        path.id, skill.id
                    ));
                }
            }
            for skill in &path.skills {
                if let Some(prereq) = &skill.prereq {
                    if prereq == &skill.id {
                        return Err(format!(
                            "Skill '{}/{}' requires itself",
                            path.id, skill.id
                        ));
                    }
                    if path.skill(prereq).is_none() {
                        return Err(format!(
                            "Skill '{}/{}' requires unknown skill '{}'",
                            path.id, skill.id, prereq
                        ));
                    }
                }
            }
            // Reject prerequisite cycles.
            for skill in &path.skills {
                let mut current = skill;
                let mut hops = 0;
                while let Some(prereq) = &current.prereq {
                    hops += 1;
                    if hops > path.skills.len() {
                        return Err(format!(
                            "Skill '{}/{}' is part of a prerequisite cycle",
                            path.id, skill.id
                        ));
                    }
                    current = path.skill(prereq).ok_or_else(|| {
                        format!(
                            "Skill '{}/{}' requires unknown skill '{}'",
                            path.id, skill.id, prereq
                        )
                    })?;
                }
            }
            if path.first_active().is_none() {
                return Err(format!("Path '{}' has no active skill", path.id));
            }
            if path.category == ClassCategory::Sin
                && [
                    path.resource.as_str(),
                    path.cost.as_str(),
                    path.evolution.as_str(),
                    path.fantasy.as_str(),
                ]
                .iter()
                .any(|value| value.trim().is_empty())
            {
                return Err(format!(
                    "Sin class '{}' needs resource, cost, evolution and fantasy text",
                    path.id
                ));
            }
            if path.category == ClassCategory::God
                && (path.blessing.trim().is_empty() || path.cost.trim().is_empty())
            {
                return Err(format!(
                    "God class '{}' needs a blessing and cost text",
                    path.id
                ));
            }
        }
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&ClassPathDef> {
        self.paths.iter().find(|p| p.id.eq_ignore_ascii_case(id))
    }

    pub fn paths(&self) -> &[ClassPathDef] { &self.paths }

    pub fn total_skill_rows(&self) -> usize { self.paths.iter().map(|p| p.skills.len()).sum() }
}

impl fmt::Display for ClassPathRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} paths, {} skill rows",
            self.paths.len(),
            self.total_skill_rows()
        )
    }
}

/// Cached registry loaded from assets.
pub fn registry() -> Result<&'static ClassPathRegistry, String> {
    use std::sync::OnceLock;
    static REGISTRY: OnceLock<Result<ClassPathRegistry, String>> = OnceLock::new();
    match REGISTRY.get_or_init(ClassPathRegistry::load) {
        Ok(registry) => Ok(registry),
        Err(err) => Err(err.clone()),
    }
}

/// Get a path definition from the cached registry.
pub fn path_def(id: &str) -> Option<&'static ClassPathDef> {
    registry().ok().and_then(|r| r.get(id))
}

/// All class path definitions, sorted by id.
pub fn all_path_defs() -> &'static [ClassPathDef] {
    static EMPTY: &[ClassPathDef] = &[];
    registry().map(|r| r.paths.as_slice()).unwrap_or(EMPTY)
}

/// Number of cast keys and assignment slots (Z, X, C).
pub const CLASS_SKILL_SLOTS: usize = 3;
/// Class points a character starts with after picking a path.
pub const STARTER_POINTS: u32 = 3;
/// Extra effect multiplier for every rank above the first (25% per rank).
pub const RANK_BONUS_PER_RANK: f32 = 0.25;

/// Character component that stores the picked class path, unlocked skill ranks,
/// points, chosen cast keys and active skill cooldowns. Synced to the owner's
/// client so the passive stats and HUD match the server.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClassPath {
    /// Picked path id, e.g. `warrior`. `None` means the player has not picked
    /// a path yet.
    pub path: Option<String>,
    /// Server time (seconds) until which each cast slot is on cooldown.
    pub active_cooldowns: [f64; CLASS_SKILL_SLOTS],
    /// Unlocked skill id -> rank (1..=ranks). Missing means locked.
    pub unlocked: BTreeMap<String, u8>,
    /// Class points available to spend.
    pub points: u32,
    /// Total class points spent on ranks (kept for persistence/reporting).
    pub spent_points: u32,
    /// Highest total skill-point count already converted to class points.
    pub claimed_points: u32,
    /// Active skill id assigned to each cast key (Z, X, C).
    pub slots: [Option<String>; CLASS_SKILL_SLOTS],
}

impl ClassPath {
    /// Creates a fresh class path with starter unlocks and starter points.
    pub fn new(path: impl Into<String>) -> Self {
        let mut class_path = Self {
            path: Some(path.into()),
            ..Default::default()
        };
        class_path.grant_starter_unlocks();
        class_path
    }

    pub fn path_id(&self) -> Option<&str> { self.path.as_deref() }

    pub fn def(&self) -> Option<&'static ClassPathDef> {
        self.path.as_deref().and_then(path_def)
    }

    /// Auto-unlocks the opening active skill and the first two passives at
    /// rank 1, and puts the opening active skill on slot 0.
    fn grant_starter_unlocks(&mut self) {
        let Some(def) = self.def() else {
            return;
        };
        if let Some(active) = def.first_active() {
            self.unlocked.entry(active.id.clone()).or_insert(1);
            if self.slots[0].is_none() {
                self.slots[0] = Some(active.id.clone());
            }
        }
        for passive in def.passive_skills().take(2) {
            self.unlocked.entry(passive.id.clone()).or_insert(1);
        }
        if self.points < STARTER_POINTS {
            self.points = STARTER_POINTS;
        }
    }

    /// Fixes up saves made before ranks and slots existed, and drops references
    /// to skills that are no longer in the path data.
    pub fn normalize(&mut self) {
        if self.path.is_none() {
            return;
        }
        if self.unlocked.is_empty() {
            self.grant_starter_unlocks();
        }
        if let Some(def) = self.def() {
            self.unlocked.retain(|id, rank| {
                def.skill(id).is_some_and(|skill| {
                    *rank = (*rank).min(skill.ranks.max(1));
                    *rank >= 1
                })
            });
            let ranks = self.unlocked.clone();
            for slot in &mut self.slots {
                let valid = slot
                    .as_deref()
                    .and_then(|id| def.skill(id))
                    .is_some_and(|skill| {
                        skill.kind == SkillKind::Active
                            && ranks.get(&skill.id).copied().unwrap_or(0) >= 1
                    });
                if !valid {
                    *slot = None;
                }
            }
            if let Some(active) = def.first_active()
                && ranks.get(&active.id).copied().unwrap_or(0) >= 1
                && !self.slots.iter().any(|s| s.as_deref() == Some(active.id.as_str()))
                && let Some(empty) = self.slots.iter_mut().find(|s| s.is_none())
            {
                *empty = Some(active.id.clone());
            }
        } else {
            self.unlocked.clear();
            self.slots = [None, None, None];
        }
    }

    pub fn rank(&self, skill_id: &str) -> u8 {
        self.unlocked.get(skill_id).copied().unwrap_or(0)
    }

    pub fn is_unlocked(&self, skill_id: &str) -> bool { self.rank(skill_id) >= 1 }

    /// Checks if the prerequisites of a skill are met.
    pub fn prereq_met(&self, def: &ClassPathDef, skill: &SkillDef) -> bool {
        skill
            .prereq
            .as_deref()
            .is_none_or(|prereq| self.rank(prereq) >= 1 && def.skill(prereq).is_some())
    }

    /// Passive bonuses from unlocked passive ranks. `amount` is a modifier
    /// bonus per rank: 0.05 means +5%.
    pub fn passive_modifiers(&self) -> PassiveModifiers {
        let mut mods = PassiveModifiers::default();
        let Some(def) = self.def() else {
            return mods;
        };
        for skill in def.passive_skills() {
            let rank = self.rank(&skill.id) as f32;
            if rank <= 0.0 {
                continue;
            }
            let amount = match &skill.effect {
                SkillEffect::Damage { amount, .. }
                | SkillEffect::Speed { amount, .. }
                | SkillEffect::Defence { amount, .. }
                | SkillEffect::Healing { amount }
                | SkillEffect::Spell { amount, .. } => amount * rank,
            };
            match &skill.effect {
                SkillEffect::Damage { .. } => mods.attack_damage += amount,
                SkillEffect::Speed { .. } => mods.move_speed += amount,
                SkillEffect::Defence { .. } => mods.damage_reduction += amount,
                SkillEffect::Healing { .. } => mods.max_health += amount,
                SkillEffect::Spell { .. } => mods.max_energy += amount,
            }
        }
        mods
    }

    pub fn active_skill(&self) -> Option<&'static SkillDef> {
        self.def().and_then(ClassPathDef::first_active)
    }

    /// Skill assigned to a cast slot and its unlocked rank.
    pub fn slot_skill(&self, slot: usize) -> Option<(&'static SkillDef, u8)> {
        let skill_id = self.slots.get(slot)?.as_deref()?;
        let def = self.def()?;
        let skill = def.skill(skill_id)?;
        let rank = self.rank(skill_id);
        (rank >= 1).then_some((skill, rank))
    }

    /// Spends one class point to unlock the next rank of a skill.
    pub fn unlock_skill(&mut self, def: &ClassPathDef, skill_id: &str) -> Result<u8, String> {
        let Some(skill) = def.skill(skill_id) else {
            return Err(format!("Unknown skill '{skill_id}'"));
        };
        let current = self.rank(skill_id);
        if current >= skill.ranks {
            return Err(format!(
                "{} is already at max rank ({}/{})",
                skill.name, current, skill.ranks
            ));
        }
        if !self.prereq_met(def, skill) {
            let prereq_name = skill
                .prereq
                .as_deref()
                .and_then(|id| def.skill(id))
                .map(|s| s.name.as_str())
                .unwrap_or("the prerequisite");
            return Err(format!("{} requires {} first", skill.name, prereq_name));
        }
        if self.points == 0 {
            return Err("No class points left. Gain skill points in combat to earn more class points.".into());
        }
        self.points -= 1;
        self.spent_points = self.spent_points.saturating_add(1);
        let new_rank = current.saturating_add(1);
        self.unlocked.insert(skill_id.to_string(), new_rank);
        if skill.kind == SkillKind::Active
            && current == 0
            && !self.slots.iter().any(|s| s.as_deref() == Some(skill_id))
            && let Some(empty) = self.slots.iter_mut().find(|s| s.is_none())
        {
            *empty = Some(skill_id.to_string());
        }
        Ok(new_rank)
    }

    /// Assigns an unlocked active skill to one of the three cast keys.
    pub fn assign_slot(
        &mut self,
        def: &ClassPathDef,
        slot: usize,
        skill_id: &str,
    ) -> Result<(), String> {
        if slot >= CLASS_SKILL_SLOTS {
            return Err("Invalid cast key slot".into());
        }
        let Some(skill) = def.skill(skill_id) else {
            return Err(format!("Unknown skill '{skill_id}'"));
        };
        if skill.kind != SkillKind::Active {
            return Err("Only active skills can be put on a cast key".into());
        }
        if self.rank(skill_id) < 1 {
            return Err(format!("Unlock {} first", skill.name));
        }
        for existing in &mut self.slots {
            if existing.as_deref() == Some(skill_id) {
                *existing = None;
            }
        }
        self.slots[slot] = Some(skill_id.to_string());
        Ok(())
    }

    /// Effect amount for a skill at the given rank.
    pub fn effective_amount(skill: &SkillDef, rank: u8) -> f32 {
        let multiplier = 1.0 + RANK_BONUS_PER_RANK * rank.saturating_sub(1) as f32;
        let base = match &skill.effect {
            SkillEffect::Damage { amount, .. }
            | SkillEffect::Speed { amount, .. }
            | SkillEffect::Defence { amount, .. }
            | SkillEffect::Healing { amount }
            | SkillEffect::Spell { amount, .. } => *amount,
        };
        base * multiplier
    }

    pub fn is_slot_ready(&self, slot: usize, time: f64) -> bool {
        self.active_cooldowns
            .get(slot)
            .is_some_and(|until| time >= *until)
    }

    pub fn remaining_cooldown(&self, slot: usize, time: f64) -> f32 {
        self.active_cooldowns
            .get(slot)
            .map(|until| (until - time).max(0.0) as f32)
            .unwrap_or(0.0)
    }

    pub fn set_cooldown(&mut self, slot: usize, time: f64, cooldown: f32) {
        if let Some(until) = self.active_cooldowns.get_mut(slot) {
            *until = time + cooldown as f64;
        }
    }

    /// Converts newly earned skill points (from combat XP) into class points.
    pub fn claim_class_points(&mut self, total_earned_sp: u32) -> u32 {
        let earned = total_earned_sp.saturating_sub(self.claimed_points);
        if earned > 0 {
            self.claimed_points = total_earned_sp;
            self.points = self.points.saturating_add(earned);
        }
        earned
    }
}

impl Component for ClassPath {
    type Storage = DerefFlaggedStorage<Self, VecStorage<Self>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_and_validates_class_paths() {
        let registry = ClassPathRegistry::load().expect("class paths should load");
        assert!(registry.paths().len() >= 4);
        for expected in ["warrior", "ranger", "mage", "rogue"] {
            let path = registry.get(expected).expect("starter path exists");
            assert!(
                path.first_active().is_some(),
                "{} must have an active skill",
                path.id
            );
            assert!(
                path.passive_skills().count() >= 2,
                "{} must have at least two passives",
                path.id
            );
            assert!(path.skills.len() >= 10, "{} tree should be filled", path.id);
            for skill in &path.skills {
                assert!(!skill.icon.is_empty());
                assert!(!skill.description.is_empty());
                assert!(skill.ranks >= 1);
            }
        }
    }

    #[test]
    fn rejects_bad_ids() {
        let good = ClassPathDef {
            id: "test".into(),
            name: "Test".into(),
            description: String::new(),
            icon: "icon".into(),
            prestige_of: None,
            category: ClassCategory::Base,
            resource: String::new(),
            cost: String::new(),
            evolution: String::new(),
            fantasy: String::new(),
            blessing: String::new(),
            skills: vec![SkillDef {
                id: "strike".into(),
                name: "Strike".into(),
                icon: "icon".into(),
                description: "desc".into(),
                kind: SkillKind::Active,
                effect: SkillEffect::Damage {
                    amount: 10.0,
                    radius: 3.0,
                },
                cooldown: 5.0,
                cost: 0.0,
                ranks: 1,
                prereq: None,
                tier: 0,
            }],
        };
        let mut registry = ClassPathRegistry {
            paths: vec![good.clone()],
        };
        assert!(registry.validate().is_ok());

        // Duplicate path id.
        registry.paths.push(good.clone());
        assert!(registry.validate().is_err());

        // Unknown prerequisite.
        let mut bad = good;
        bad.skills[0].prereq = Some("missing".into());
        assert!(ClassPathRegistry { paths: vec![bad] }.validate().is_err());
    }

    #[test]
    fn passive_modifiers_sum_by_effect() {
        let path = ClassPathDef {
            id: "test".into(),
            name: "Test".into(),
            description: String::new(),
            icon: "icon".into(),
            prestige_of: None,
            category: ClassCategory::Base,
            resource: String::new(),
            cost: String::new(),
            evolution: String::new(),
            fantasy: String::new(),
            blessing: String::new(),
            skills: vec![
                SkillDef {
                    id: "a".into(),
                    name: "A".into(),
                    icon: "icon".into(),
                    description: String::new(),
                    kind: SkillKind::Passive,
                    effect: SkillEffect::Damage {
                        amount: 0.1,
                        radius: 1.0,
                    },
                    cooldown: 0.0,
                    cost: 0.0,
                    ranks: 1,
                    prereq: None,
                    tier: 0,
                },
                SkillDef {
                    id: "b".into(),
                    name: "B".into(),
                    icon: "icon".into(),
                    description: String::new(),
                    kind: SkillKind::Passive,
                    effect: SkillEffect::Speed {
                        amount: 0.05,
                        duration: 1.0,
                    },
                    cooldown: 0.0,
                    cost: 0.0,
                    ranks: 1,
                    prereq: None,
                    tier: 1,
                },
            ],
        };
        let mods = path.passive_modifiers();
        assert!((mods.attack_damage - 0.1).abs() < f32::EPSILON);
        assert!((mods.move_speed - 0.05).abs() < f32::EPSILON);
    }
}
