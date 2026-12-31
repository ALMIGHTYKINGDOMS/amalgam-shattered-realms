//! Data-driven cosmetic outfits and the supporter cosmetic pack.
//!
//! Each cosmetic is a RON file under `assets/common/cosmetics/`. Cosmetics
//! change looks only: no stat, skill or combat code reads this module.
//! Supporter cosmetics have `supporter_only: true` and stay locked until a
//! future store grant adds their id to `Outfit::unlocked`.

use crate::assets::{AssetExt, Ron};
use serde::{Deserialize, Serialize};
use specs::{Component, DerefFlaggedStorage, VecStorage};
use std::fmt;

/// Directory that holds cosmetic definitions.
pub const COSMETIC_ASSET_DIR: &str = "common.cosmetics";

/// The four outfit slots a character can fill.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CosmeticSlot {
    Head,
    Back,
    Chest,
    WeaponSkin,
}

impl CosmeticSlot {
    pub const ALL: [Self; 4] = [Self::Head, Self::Back, Self::Chest, Self::WeaponSkin];

    pub fn label(self) -> &'static str {
        match self {
            Self::Head => "Head",
            Self::Back => "Back",
            Self::Chest => "Chest",
            Self::WeaponSkin => "Weapon skin",
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::Head => 0,
            Self::Back => 1,
            Self::Chest => 2,
            Self::WeaponSkin => 3,
        }
    }

    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Head),
            1 => Some(Self::Back),
            2 => Some(Self::Chest),
            3 => Some(Self::WeaponSkin),
            _ => None,
        }
    }
}

impl fmt::Display for CosmeticSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(self.label()) }
}

/// One cosmetic look, built from existing voxel models and recolours.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CosmeticDef {
    /// Stable id, e.g. `free.head.red_bandana`.
    pub id: String,
    /// English name (also the fallback when a locale has no translation).
    pub name: String,
    pub description: String,
    pub slot: CosmeticSlot,
    /// Supporter pack items are premium looks only and never change stats.
    #[serde(default)]
    pub supporter_only: bool,
    /// Manifest key used by the figure renderer (points at existing vox models).
    pub look_id: String,
    /// Existing voxel parts that this look reuses.
    pub reused_parts: String,
}

impl CosmeticDef {
    /// FTL key for the localized cosmetic name.
    pub fn name_key(&self) -> String {
        format!(
            "char_selection-cosmetic-{}-name",
            self.id.replace('.', "-")
        )
    }

    /// Whether this look can be equipped with the given unlocked supporter ids.
    pub fn is_unlocked(&self, unlocked: &[String]) -> bool {
        !self.supporter_only || unlocked.iter().any(|id| id == &self.id)
    }
}

/// Validated set of all cosmetics.
#[derive(Clone, Debug)]
pub struct CosmeticRegistry {
    defs: Vec<CosmeticDef>,
}

impl CosmeticRegistry {
    /// Load every file from `assets/common/cosmetics/` and validate them.
    pub fn load() -> Result<Self, String> {
        let dir = crate::assets::load_rec_dir::<Ron<CosmeticDef>>(COSMETIC_ASSET_DIR)
            .map_err(|err| format!("Could not read {COSMETIC_ASSET_DIR}: {err}"))?;
        let mut defs = Vec::new();
        for asset_id in dir.read().ids() {
            let def = Ron::<CosmeticDef>::load_expect(asset_id).read().0.clone();
            if def.id.trim().is_empty() {
                return Err("Cosmetic has an empty id".to_string());
            }
            if def.name.trim().is_empty() {
                return Err(format!("Cosmetic '{}' has an empty name", def.id));
            }
            if def.description.trim().is_empty() {
                return Err(format!("Cosmetic '{}' has an empty description", def.id));
            }
            if def.look_id.trim().is_empty() {
                return Err(format!("Cosmetic '{}' has an empty look_id", def.id));
            }
            if def.reused_parts.trim().is_empty() {
                return Err(format!("Cosmetic '{}' has empty reused_parts", def.id));
            }
            if defs.iter().any(|d: &CosmeticDef| d.id == def.id) {
                return Err(format!("Duplicate cosmetic id '{}'", def.id));
            }
            if defs.iter().any(|d: &CosmeticDef| d.look_id == def.look_id) {
                return Err(format!("Duplicate cosmetic look_id '{}'", def.look_id));
            }
            defs.push(def);
        }
        defs.sort_by(|a, b| a.id.cmp(&b.id));
        let free = defs.iter().filter(|d| !d.supporter_only).count();
        let supporter = defs.iter().filter(|d| d.supporter_only).count();
        if free < 12 {
            return Err(format!("Expected at least 12 free cosmetics, found {free}"));
        }
        if supporter < 6 {
            return Err(format!(
                "Expected at least 6 supporter cosmetics, found {supporter}"
            ));
        }
        for slot in CosmeticSlot::ALL {
            if !defs.iter().any(|d| d.slot == slot && !d.supporter_only) {
                return Err(format!("No free cosmetic for slot {slot}"));
            }
        }
        Ok(Self { defs })
    }

    pub fn get(&self, id: &str) -> Option<&CosmeticDef> {
        self.defs.iter().find(|d| d.id == id)
    }

    pub fn defs(&self) -> &[CosmeticDef] { &self.defs }

    pub fn defs_for_slot(&self, slot: CosmeticSlot) -> Vec<&CosmeticDef> {
        self.defs.iter().filter(|d| d.slot == slot).collect()
    }
}

impl fmt::Display for CosmeticRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} cosmetics", self.defs.len())
    }
}

fn registry() -> Result<&'static CosmeticRegistry, String> {
    static REGISTRY: std::sync::OnceLock<Result<CosmeticRegistry, String>> =
        std::sync::OnceLock::new();
    REGISTRY
        .get_or_init(CosmeticRegistry::load)
        .as_ref()
        .map_err(|err| err.clone())
}

/// Look up a cosmetic by id.
pub fn cosmetic_def(id: &str) -> Option<&'static CosmeticDef> {
    registry().ok().and_then(|r| r.get(id))
}

/// All cosmetic definitions, sorted by id (free and supporter).
pub fn all_cosmetic_defs() -> &'static [CosmeticDef] {
    static EMPTY: &[CosmeticDef] = &[];
    registry().map(|r| r.defs.as_slice()).unwrap_or(EMPTY)
}

/// The four chosen outfit slots of a character. Looks only; no stat changes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Outfit {
    pub head: Option<String>,
    pub back: Option<String>,
    pub chest: Option<String>,
    pub weapon_skin: Option<String>,
    /// Supporter cosmetic ids granted to this character by a future store grant.
    pub unlocked: Vec<String>,
    /// Whether the creation outfit prompt was already answered or skipped.
    pub prompted: bool,
}

impl Outfit {
    pub fn slot(&self, slot: CosmeticSlot) -> Option<&str> {
        match slot {
            CosmeticSlot::Head => self.head.as_deref(),
            CosmeticSlot::Back => self.back.as_deref(),
            CosmeticSlot::Chest => self.chest.as_deref(),
            CosmeticSlot::WeaponSkin => self.weapon_skin.as_deref(),
        }
    }

    pub fn set_slot(&mut self, slot: CosmeticSlot, id: Option<String>) {
        match slot {
            CosmeticSlot::Head => self.head = id,
            CosmeticSlot::Back => self.back = id,
            CosmeticSlot::Chest => self.chest = id,
            CosmeticSlot::WeaponSkin => self.weapon_skin = id,
        }
    }

    /// Define id chosen in a slot, if any.
    pub fn def_in_slot(&self, slot: CosmeticSlot) -> Option<&'static CosmeticDef> {
        self.slot(slot).and_then(cosmetic_def)
    }

    /// Renderer manifest look id chosen in a slot, if any.
    pub fn look_id(&self, slot: CosmeticSlot) -> Option<&str> {
        self.def_in_slot(slot).map(|def| def.look_id.as_str())
    }

    /// True when the player answered or skipped the first-login outfit prompt.
    pub fn is_prompted(&self) -> bool { self.prompted }

    /// True when no cosmetic is equipped in any slot.
    pub fn is_empty(&self) -> bool {
        self.head.is_none() && self.back.is_none() && self.chest.is_none()
            && self.weapon_skin.is_none()
    }

    pub fn is_unlocked(&self, def: &CosmeticDef) -> bool { def.is_unlocked(&self.unlocked) }
}

impl Component for Outfit {
    type Storage = DerefFlaggedStorage<Self, VecStorage<Self>>;
}
