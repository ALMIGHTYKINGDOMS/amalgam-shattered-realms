//! Data-driven playable races.
//!
//! Each race is a RON file under `assets/common/races/`. A race holds its
//! stat modifiers, one racial passive, favoured class paths and an appearance
//! preset built from the existing humanoid voxel body models. New races can be
//! added as pure data without code changes.

use crate::{
    assets::{AssetExt, Ron},
    class_path::PassiveModifiers,
    comp::{
        Body,
        body::humanoid::{self, BodyType, Species},
    },
};
use serde::{Deserialize, Serialize};
use specs::{Component, DerefFlaggedStorage, VecStorage};
use std::fmt;

/// Directory that holds race definitions.
pub const RACE_ASSET_DIR: &str = "common.races";

/// The five stat channels a race can change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RaceStat {
    Health,
    Energy,
    Damage,
    Speed,
    Defence,
}

impl RaceStat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Health => "Max Health",
            Self::Energy => "Max Energy",
            Self::Damage => "Attack Damage",
            Self::Speed => "Move Speed",
            Self::Defence => "Damage Reduction",
        }
    }
}

/// Fractional race stat modifiers. 0.05 means +5%.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RaceModifiers {
    pub health: f32,
    pub energy: f32,
    pub damage: f32,
    pub speed: f32,
    pub defence: f32,
}

impl RaceModifiers {
    pub fn is_empty(&self) -> bool {
        self.health.abs() < f32::EPSILON
            && self.energy.abs() < f32::EPSILON
            && self.damage.abs() < f32::EPSILON
            && self.speed.abs() < f32::EPSILON
            && self.defence.abs() < f32::EPSILON
    }

    fn to_passive_modifiers(&self) -> PassiveModifiers {
        PassiveModifiers {
            attack_damage: self.damage,
            move_speed: self.speed,
            damage_reduction: self.defence,
            max_health: self.health,
            max_energy: self.energy,
        }
    }
}

/// The single always-on racial passive of a race. It adds an extra bonus to
/// one stat channel on top of the base race stat modifiers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RacePassive {
    pub name: String,
    pub description: String,
    pub stat: RaceStat,
    pub amount: f32,
}

impl RacePassive {
    fn to_passive_modifiers(&self) -> PassiveModifiers {
        let mut mods = PassiveModifiers::default();
        match self.stat {
            RaceStat::Health => mods.max_health = self.amount,
            RaceStat::Energy => mods.max_energy = self.amount,
            RaceStat::Damage => mods.attack_damage = self.amount,
            RaceStat::Speed => mods.move_speed = self.amount,
            RaceStat::Defence => mods.damage_reduction = self.amount,
        }
        mods
    }
}

/// One of the small colour presets of a race.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RaceColor {
    pub name: String,
    pub skin: u8,
    pub hair_color: u8,
    pub eye_color: u8,
    #[serde(default = "default_height_scale")]
    pub height_scale: u8,
}

fn default_height_scale() -> u8 { 128 }

/// Appearance preset for a race, using existing humanoid species and parts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RaceAppearance {
    /// Humanoid species name, e.g. `Human` or `Orc`.
    pub species: String,
    /// `Male` or `Female`.
    pub body_type: String,
    pub hair_style: u8,
    #[serde(default)]
    pub beard: u8,
    #[serde(default)]
    pub eyes: u8,
    #[serde(default)]
    pub accessory: u8,
    pub color_choices: Vec<RaceColor>,
}

impl RaceAppearance {
    pub fn species(&self) -> Option<Species> {
        match self.species.to_ascii_lowercase().as_str() {
            "danari" => Some(Species::Danari),
            "dwarf" => Some(Species::Dwarf),
            "elf" => Some(Species::Elf),
            "human" => Some(Species::Human),
            "orc" => Some(Species::Orc),
            "draugr" => Some(Species::Draugr),
            _ => None,
        }
    }

    pub fn body_type(&self) -> Option<BodyType> {
        match self.body_type.to_ascii_lowercase().as_str() {
            "male" => Some(BodyType::Male),
            "female" => Some(BodyType::Female),
            _ => None,
        }
    }

    pub fn color(&self, index: u8) -> Option<&RaceColor> {
        if self.color_choices.is_empty() {
            None
        } else {
            self.color_choices
                .get(index as usize % self.color_choices.len())
        }
    }

    /// Build a humanoid body from this preset and a colour choice.
    pub fn body(&self, color_index: u8) -> Option<Body> {
        let species = self.species()?;
        let body_type = self.body_type()?;
        let color = self.color(color_index)?;
        let mut body = humanoid::Body {
            species,
            body_type,
            hair_style: self.hair_style,
            beard: self.beard,
            eyes: self.eyes,
            accessory: self.accessory,
            hair_color: color.hair_color,
            skin: color.skin,
            eye_color: color.eye_color,
            height_scale: color.height_scale,
        };
        body.validate();
        Some(Body::Humanoid(body))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RaceDef {
    /// Race id, e.g. `human`. Must match the asset file name.
    pub id: String,
    pub name: String,
    /// Homeland or realm the race comes from.
    #[serde(default)]
    pub origin: String,
    pub description: String,
    pub modifiers: RaceModifiers,
    pub passive: RacePassive,
    /// Class path ids that this race favours.
    #[serde(default)]
    pub favoured_paths: Vec<String>,
    pub appearance: RaceAppearance,
}

impl RaceDef {
    /// Combined stat effect of the race modifiers and its racial passive.
    pub fn stat_modifiers(&self) -> PassiveModifiers {
        let mut mods = self.modifiers.to_passive_modifiers();
        let passive = self.passive.to_passive_modifiers();
        mods.attack_damage += passive.attack_damage;
        mods.move_speed += passive.move_speed;
        mods.damage_reduction += passive.damage_reduction;
        mods.max_health += passive.max_health;
        mods.max_energy += passive.max_energy;
        mods
    }

    pub fn color_choice(&self, index: u8) -> Option<&RaceColor> { self.appearance.color(index) }

    pub fn body(&self, color_index: u8) -> Option<Body> { self.appearance.body(color_index) }
}

/// Validated set of all races.
#[derive(Clone, Debug)]
pub struct RaceRegistry {
    races: Vec<RaceDef>,
}

impl RaceRegistry {
    /// Load every file from `assets/common/races/` and validate them.
    pub fn load() -> Result<Self, String> {
        let dir = crate::assets::load_rec_dir::<Ron<RaceDef>>(RACE_ASSET_DIR)
            .map_err(|err| format!("Could not read {RACE_ASSET_DIR}: {err}"))?;
        let mut races = Vec::new();
        for asset_id in dir.read().ids() {
            let def = Ron::<RaceDef>::load_expect(asset_id).read().0.clone();
            let expected_id = asset_id.rsplit('.').next().unwrap_or_default();
            if def.id != expected_id {
                return Err(format!(
                    "Race '{}' must have id matching its file '{}'",
                    def.id, expected_id
                ));
            }
            if def.name.trim().is_empty() {
                return Err(format!("Race '{}' has an empty name", def.id));
            }
            if def.origin.trim().is_empty() {
                return Err(format!("Race '{}' has an empty origin", def.id));
            }
            if def.description.trim().is_empty() {
                return Err(format!("Race '{}' has an empty description", def.id));
            }
            if def.passive.name.trim().is_empty() || def.passive.description.trim().is_empty() {
                return Err(format!("Race '{}' has an incomplete passive", def.id));
            }
            if !def.passive.amount.is_finite() || def.passive.amount.abs() < f32::EPSILON {
                return Err(format!("Race '{}' has an invalid passive amount", def.id));
            }
            for value in [
                def.modifiers.health,
                def.modifiers.energy,
                def.modifiers.damage,
                def.modifiers.speed,
                def.modifiers.defence,
            ] {
                if !value.is_finite() || value.abs() > 1.0 {
                    return Err(format!("Race '{}' has an invalid stat modifier", def.id));
                }
            }
            if def.favoured_paths.is_empty() {
                return Err(format!("Race '{}' must favour at least one class path", def.id));
            }
            for path in &def.favoured_paths {
                if crate::class_path::path_def(path).is_none() {
                    return Err(format!(
                        "Race '{}' favours unknown class path '{}'",
                        def.id, path
                    ));
                }
            }
            if def.appearance.species().is_none() || def.appearance.body_type().is_none() {
                return Err(format!("Race '{}' has an unknown species or body type", def.id));
            }
            if def.appearance.color_choices.is_empty() {
                return Err(format!("Race '{}' needs at least one colour choice", def.id));
            }
            if races.iter().any(|r: &RaceDef| r.id == def.id) {
                return Err(format!("Duplicate race id '{}'", def.id));
            }
            races.push(def);
        }
        races.sort_by(|a, b| a.id.cmp(&b.id));
        if races.len() < 6 {
            return Err(format!("Expected at least 6 races, found {}", races.len()));
        }
        Ok(Self { races })
    }

    pub fn get(&self, id: &str) -> Option<&RaceDef> {
        self.races.iter().find(|r| r.id.eq_ignore_ascii_case(id))
    }

    pub fn races(&self) -> &[RaceDef] { &self.races }
}

impl fmt::Display for RaceRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} races", self.races.len())
    }
}

/// Cached registry loaded from assets.
pub fn registry() -> Result<&'static RaceRegistry, String> {
    use std::sync::OnceLock;
    static REGISTRY: OnceLock<Result<RaceRegistry, String>> = OnceLock::new();
    match REGISTRY.get_or_init(RaceRegistry::load) {
        Ok(registry) => Ok(registry),
        Err(err) => Err(err.clone()),
    }
}

/// Get a race definition from the cached registry.
pub fn race_def(id: &str) -> Option<&'static RaceDef> { registry().ok().and_then(|r| r.get(id)) }

/// All race definitions, sorted by id.
pub fn all_race_defs() -> &'static [RaceDef] {
    static EMPTY: &[RaceDef] = &[];
    registry().map(|r| r.races.as_slice()).unwrap_or(EMPTY)
}

/// Character component that stores the picked race and colour choice. Synced
/// to the owner's client so the racial stat passives and panel match the server.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Race {
    /// Picked race id, e.g. `human`. `None` means the player has not picked yet.
    pub race: Option<String>,
    /// Index into the race appearance `color_choices`.
    pub color: u8,
}

impl Race {
    pub fn new(race: impl Into<String>, color: u8) -> Self {
        Self {
            race: Some(race.into()),
            color,
        }
    }

    pub fn race_id(&self) -> Option<&str> { self.race.as_deref() }

    pub fn def(&self) -> Option<&'static RaceDef> { self.race.as_deref().and_then(race_def) }

    /// Combined race + racial passive stat effect.
    pub fn stat_modifiers(&self) -> PassiveModifiers {
        self.def().map(RaceDef::stat_modifiers).unwrap_or_default()
    }

    pub fn body(&self) -> Option<Body> {
        let def = self.def()?;
        def.body(self.color)
    }
}

impl Component for Race {
    type Storage = DerefFlaggedStorage<Self, VecStorage<Self>>;
}
