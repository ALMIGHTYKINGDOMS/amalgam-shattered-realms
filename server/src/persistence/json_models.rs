use common::comp;
use common_base::dev_panic;
use hashbrown::HashMap;
use serde::{Deserialize, Serialize};
use std::{num::NonZeroU32, string::ToString};
use vek::{Vec2, Vec3};

#[derive(Serialize, Deserialize)]
pub struct HumanoidBody {
    pub species: u8,
    pub body_type: u8,
    pub hair_style: u8,
    pub beard: u8,
    pub eyes: u8,
    pub accessory: u8,
    pub hair_color: u8,
    pub skin: u8,
    pub eye_color: u8,
    #[serde(default = "default_height_scale")]
    pub height_scale: u8,
}

fn default_height_scale() -> u8 { u8::MAX / 2 }

impl From<&comp::humanoid::Body> for HumanoidBody {
    fn from(body: &comp::humanoid::Body) -> Self {
        HumanoidBody {
            species: body.species as u8,
            body_type: body.body_type as u8,
            hair_style: body.hair_style,
            beard: body.beard,
            eyes: body.eyes,
            accessory: body.accessory,
            hair_color: body.hair_color,
            skin: body.skin,
            eye_color: body.eye_color,
            height_scale: body.height_scale,
        }
    }
}

/// A serializable model used to represent a generic Body. Since all variants
/// of Body except Humanoid (currently) have the same struct layout, a single
/// struct is used for persistence conversions.
#[derive(Serialize, Deserialize)]
pub struct GenericBody {
    pub species: String,
    pub body_type: String,
}

macro_rules! generic_body_from_impl {
    ($body_type:ty) => {
        impl From<&$body_type> for GenericBody {
            fn from(body: &$body_type) -> Self {
                GenericBody {
                    species: body.species.to_string(),
                    body_type: body.body_type.to_string(),
                }
            }
        }
    };
}

generic_body_from_impl!(comp::quadruped_low::Body);
generic_body_from_impl!(comp::quadruped_medium::Body);
generic_body_from_impl!(comp::quadruped_small::Body);
generic_body_from_impl!(comp::bird_medium::Body);
generic_body_from_impl!(comp::crustacean::Body);

#[derive(Serialize, Deserialize)]
pub struct CharacterPosition {
    pub waypoint: Option<Vec3<f32>>,
    pub map_marker: Option<Vec2<i32>>,
}

pub fn skill_group_to_db_string(skill_group: comp::skillset::SkillGroupKind) -> String {
    use comp::{item::tool::ToolKind, skillset::SkillGroupKind::*};
    let skill_group_string = match skill_group {
        General => "General",
        Weapon(ToolKind::Sword) => "Weapon Sword",
        Weapon(ToolKind::Axe) => "Weapon Axe",
        Weapon(ToolKind::Hammer) => "Weapon Hammer",
        Weapon(ToolKind::Bow) => "Weapon Bow",
        Weapon(ToolKind::Staff) => "Weapon Staff",
        Weapon(ToolKind::Sceptre) => "Weapon Sceptre",
        Weapon(ToolKind::Pick) => "Weapon Pick",
        Weapon(ToolKind::Dagger)
        | Weapon(ToolKind::Shield)
        | Weapon(ToolKind::Spear)
        | Weapon(ToolKind::Blowgun)
        | Weapon(ToolKind::Debug)
        | Weapon(ToolKind::Farming)
        | Weapon(ToolKind::Instrument)
        | Weapon(ToolKind::Throwable)
        | Weapon(ToolKind::Empty)
        | Weapon(ToolKind::Natural)
        | Weapon(ToolKind::Shovel) => panic!(
            "Tried to add unsupported skill group to database: {:?}",
            skill_group
        ),
    };
    skill_group_string.to_string()
}

pub fn db_string_to_skill_group(skill_group_string: &str) -> comp::skillset::SkillGroupKind {
    use comp::{item::tool::ToolKind, skillset::SkillGroupKind::*};
    match skill_group_string {
        "General" => General,
        "Weapon Sword" => Weapon(ToolKind::Sword),
        "Weapon Axe" => Weapon(ToolKind::Axe),
        "Weapon Hammer" => Weapon(ToolKind::Hammer),
        "Weapon Bow" => Weapon(ToolKind::Bow),
        "Weapon Staff" => Weapon(ToolKind::Staff),
        "Weapon Sceptre" => Weapon(ToolKind::Sceptre),
        "Weapon Pick" => Weapon(ToolKind::Pick),

        _ => panic!(
            "Tried to convert an unsupported string from the database: {}",
            skill_group_string
        ),
    }
}

#[derive(Serialize, Deserialize)]
pub struct DatabaseAbilitySet {
    mainhand: String,
    offhand: String,
    abilities: Vec<String>,
}

fn aux_ability_to_string(ability: comp::ability::AuxiliaryAbility) -> String {
    use common::comp::ability::AuxiliaryAbility;
    match ability {
        AuxiliaryAbility::MainWeapon(index) => format!("Main Weapon:index:{}", index),
        AuxiliaryAbility::OffWeapon(index) => format!("Off Weapon:index:{}", index),
        AuxiliaryAbility::Glider(index) => format!("Glider:index:{}", index),
        AuxiliaryAbility::Empty => String::from("Empty"),
    }
}

fn aux_ability_from_string(ability: &str) -> comp::ability::AuxiliaryAbility {
    use common::comp::ability::AuxiliaryAbility;
    let mut parts = ability.split(":index:");
    match parts.next() {
        Some("Main Weapon") => match parts
            .next()
            .map(|index| index.parse::<usize>().map_err(|_| index))
        {
            Some(Ok(index)) => AuxiliaryAbility::MainWeapon(index),
            Some(Err(error)) => {
                dev_panic!(format!(
                    "Conversion from database to ability set failed. Unable to parse index for \
                     mainhand abilities: {}",
                    error
                ));
                AuxiliaryAbility::Empty
            },
            None => {
                dev_panic!(String::from(
                    "Conversion from database to ability set failed. Unable to find an index for \
                     mainhand abilities"
                ));
                AuxiliaryAbility::Empty
            },
        },
        Some("Off Weapon") => match parts
            .next()
            .map(|index| index.parse::<usize>().map_err(|_| index))
        {
            Some(Ok(index)) => AuxiliaryAbility::OffWeapon(index),
            Some(Err(error)) => {
                dev_panic!(format!(
                    "Conversion from database to ability set failed. Unable to parse index for \
                     offhand abilities: {}",
                    error
                ));
                AuxiliaryAbility::Empty
            },
            None => {
                dev_panic!(String::from(
                    "Conversion from database to ability set failed. Unable to find an index for \
                     offhand abilities"
                ));
                AuxiliaryAbility::Empty
            },
        },
        Some("Glider") => match parts
            .next()
            .map(|index| index.parse::<usize>().map_err(|_| index))
        {
            Some(Ok(index)) => AuxiliaryAbility::Glider(index),
            Some(Err(error)) => {
                dev_panic!(format!(
                    "Conversion from database to ability set failed. Unable to parse index for \
                     offhand abilities: {}",
                    error
                ));
                AuxiliaryAbility::Empty
            },
            None => {
                dev_panic!(String::from(
                    "Conversion from database to ability set failed. Unable to find an index for \
                     offhand abilities"
                ));
                AuxiliaryAbility::Empty
            },
        },
        Some("Empty") => AuxiliaryAbility::Empty,
        unknown => {
            dev_panic!(format!(
                "Conversion from database to ability set failed. Unknown auxiliary ability: {:#?}",
                unknown
            ));
            AuxiliaryAbility::Empty
        },
    }
}

fn tool_kind_to_string(tool: Option<comp::item::tool::ToolKind>) -> String {
    use common::comp::item::tool::ToolKind::*;
    String::from(match tool {
        Some(Sword) => "Sword",
        Some(Axe) => "Axe",
        Some(Hammer) => "Hammer",
        Some(Bow) => "Bow",
        Some(Staff) => "Staff",
        Some(Sceptre) => "Sceptre",
        Some(Dagger) => "Dagger",
        Some(Shield) => "Shield",
        Some(Spear) => "Spear",
        Some(Blowgun) => "Blowgun",
        Some(Pick) => "Pick",
        Some(Shovel) => "Shovel",

        // Toolkinds that are not anticipated to have many active abilities (if any at all)
        Some(Farming) => "Farming",
        Some(Debug) => "Debug",
        Some(Natural) => "Natural",
        Some(Instrument) => "Instrument",
        Some(Throwable) => "Throwable",
        Some(Empty) => "Empty",
        None => "None",
    })
}

fn tool_kind_from_string(tool: String) -> Option<comp::item::tool::ToolKind> {
    use common::comp::item::tool::ToolKind::*;
    match tool.as_str() {
        "Sword" => Some(Sword),
        "Axe" => Some(Axe),
        "Hammer" => Some(Hammer),
        "Bow" => Some(Bow),
        "Staff" => Some(Staff),
        "Sceptre" => Some(Sceptre),
        "Dagger" => Some(Dagger),
        "Shield" => Some(Shield),
        "Spear" => Some(Spear),
        "Blowgun" => Some(Blowgun),
        "Pick" => Some(Pick),
        "Farming" => Some(Farming),
        "Debug" => Some(Debug),
        "Natural" => Some(Natural),
        "Empty" => Some(Empty),
        "None" => None,
        unknown => {
            dev_panic!(format!(
                "Conversion from database to ability set failed. Unknown toolkind: {:#?}",
                unknown
            ));
            None
        },
    }
}

pub fn active_abilities_to_db_model(
    active_abilities: &comp::ability::ActiveAbilities,
) -> Vec<DatabaseAbilitySet> {
    active_abilities
        .auxiliary_sets
        .iter()
        .map(|((mainhand, offhand), abilities)| DatabaseAbilitySet {
            mainhand: tool_kind_to_string(*mainhand),
            offhand: tool_kind_to_string(*offhand),
            abilities: abilities
                .iter()
                .map(|ability| aux_ability_to_string(*ability))
                .collect(),
        })
        .collect::<Vec<_>>()
}

pub fn active_abilities_from_db_model(
    ability_sets: Vec<DatabaseAbilitySet>,
) -> comp::ability::ActiveAbilities {
    let ability_sets = ability_sets
        .into_iter()
        .map(
            |DatabaseAbilitySet {
                 mainhand,
                 offhand,
                 abilities,
             }| {
                let mut auxiliary_abilities =
                    vec![comp::ability::AuxiliaryAbility::Empty; comp::ability::BASE_ABILITY_LIMIT];
                for (empty, ability) in auxiliary_abilities.iter_mut().zip(abilities) {
                    *empty = aux_ability_from_string(&ability);
                }
                (
                    (
                        tool_kind_from_string(mainhand),
                        tool_kind_from_string(offhand),
                    ),
                    auxiliary_abilities,
                )
            },
        )
        .collect::<HashMap<_, _>>();
    comp::ability::ActiveAbilities::from_auxiliary(
        ability_sets,
        Some(comp::ability::BASE_ABILITY_LIMIT),
    )
}

/// Struct containing item properties in the format that they get persisted to
/// the database. Adding new fields is generally safe as long as they are
/// optional. Renaming or removing old fields will require a migration.
#[derive(Serialize, Deserialize)]
pub struct DatabaseItemProperties {
    #[serde(skip_serializing_if = "Option::is_none")]
    durability: Option<NonZeroU32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    durability_drain_progress: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seam: Option<common::seamcraft::SeamState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kingdom_enchantment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    smith_quality: Option<common::smithing::BladeQuality>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gear_tier: Option<common::gear_tier::GearTier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gear_level: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    gear_tier_cap: Option<common::gear_tier::GearTier>,
    #[serde(default = "default_gear_bonuses")]
    gear_bonuses: [Option<common::gear_tier::GearBonusRoll>; 3],
}

fn default_gear_bonuses() -> [Option<common::gear_tier::GearBonusRoll>; 3] { [None; 3] }

pub fn item_properties_to_db_model(item: &comp::Item) -> DatabaseItemProperties {
    DatabaseItemProperties {
        durability: item.persistence_durability(),
        durability_drain_progress: item.persistence_durability_drain_progress(),
        seam: item.seam().copied(),
        kingdom_enchantment: item.kingdom_enchantment().map(str::to_string),
        smith_quality: item.smith_quality(),
        gear_tier: item.persistence_gear_tier(),
        gear_level: item.persistence_gear_level(),
        gear_tier_cap: item.persistence_gear_tier_cap(),
        gear_bonuses: item.persistence_gear_bonuses(),
    }
}

pub fn apply_db_item_properties(item: &mut comp::Item, properties: &DatabaseItemProperties) {
    let DatabaseItemProperties {
        durability,
        durability_drain_progress,
        seam,
        kingdom_enchantment,
        smith_quality,
        gear_tier,
        gear_level,
        gear_tier_cap,
        gear_bonuses,
    } = properties;
    item.persistence_set_durability(*durability);
    item.persistence_set_durability_drain_progress(*durability_drain_progress);
    if let Some(seam) = seam {
        item.set_seam(*seam);
    }
    if let Some(ability) = kingdom_enchantment {
        item.set_kingdom_enchantment(Some(ability.clone()));
    }
    if let Some(smith_quality) = smith_quality {
        item.set_smith_quality(Some(*smith_quality));
    }
    item.persistence_set_gear(
        *gear_tier,
        *gear_level,
        *gear_tier_cap,
        *gear_bonuses,
    );
}

#[cfg(test)]
pub mod tests {
    #[test]
    fn test_default_item_properties() {
        use super::DatabaseItemProperties;
        const DEFAULT_ITEM_PROPERTIES: &str = "{}";
        let _ = serde_json::de::from_str::<DatabaseItemProperties>(DEFAULT_ITEM_PROPERTIES).expect(
            "Default value should always load to ensure that changes to item properties is always \
             forward compatible with migration V50.",
        );
    }

    #[test]
    fn test_seam_item_properties_roundtrip() {
        use super::{
            DatabaseItemProperties, apply_db_item_properties, item_properties_to_db_model,
        };
        use common::{
            comp::Item,
            seamcraft::{SeamKind, SeamState, SeamTrait},
        };
        const SWORD: &str = "common.items.weapons.sword_1h.starter";
        let seam = SeamState::new(
            [SeamTrait::Keen, SeamTrait::Stormcalled],
            SeamKind::Overcharged,
        )
        .expect("valid seam");
        let mut item = Item::new_from_asset_expect(SWORD);
        item.set_seam(seam);
        let json = serde_json::to_string(&item_properties_to_db_model(&item))
            .expect("serialize properties");
        let decoded: DatabaseItemProperties =
            serde_json::de::from_str(&json).expect("deserialize properties");
        let mut loaded = Item::new_from_asset_expect(SWORD);
        apply_db_item_properties(&mut loaded, &decoded);
        assert_eq!(loaded.seam(), Some(&seam));
        assert_eq!(loaded.item_hash(), item.item_hash());

        let legacy: DatabaseItemProperties =
            serde_json::de::from_str("{}").expect("legacy properties load");
        let mut plain = Item::new_from_asset_expect(SWORD);
        apply_db_item_properties(&mut plain, &legacy);
        assert!(plain.seam().is_none());
        assert!(plain.persistence_durability_drain_progress().is_none());
    }

    #[test]
    fn test_fractional_durability_progress_roundtrip() {
        use super::{
            DatabaseItemProperties, apply_db_item_properties, item_properties_to_db_model,
        };
        use common::{
            comp::{
                Item,
                inventory::item::{MaterialStatManifest, tool::AbilityMap},
            },
            seamcraft::{SeamKind, SeamState, SeamTrait},
        };
        const SWORD: &str = "common.items.weapons.sword_1h.starter";
        let ability_map = AbilityMap::load().read();
        let msm = MaterialStatManifest::load().read();
        // Hollowbound adds 20% durability drain, so one death leaves 0.2 of a point.
        let seam = SeamState::new([SeamTrait::Hollowbound, SeamTrait::Keen], SeamKind::Stable)
            .expect("valid seam");
        let mut item = Item::new_from_asset_expect(SWORD);
        item.set_seam(seam);
        item.increment_damage(&ability_map, &msm);
        let progress = item
            .persistence_durability_drain_progress()
            .expect("fractional progress should be tracked");
        assert!((progress - 0.2).abs() < 1e-5, "progress was {progress}");
        assert_eq!(item.durability_lost(), Some(1));

        let json = serde_json::to_string(&item_properties_to_db_model(&item))
            .expect("serialize properties");
        assert!(json.contains("durability_drain_progress"), "json was {json}");
        let decoded: DatabaseItemProperties =
            serde_json::de::from_str(&json).expect("deserialize properties");
        let mut loaded = Item::new_from_asset_expect(SWORD);
        apply_db_item_properties(&mut loaded, &decoded);
        assert_eq!(loaded.seam(), Some(&seam));
        let loaded_progress = loaded
            .persistence_durability_drain_progress()
            .expect("progress should load");
        assert!((loaded_progress - 0.2).abs() < 1e-5);

        // Four more deaths with the loaded fraction make five deaths in total,
        // which must cost six points (0.2 + 4 * 1.2 = 5 extra points).
        for _ in 0..4 {
            loaded.increment_damage(&ability_map, &msm);
        }
        assert_eq!(loaded.durability_lost(), Some(6));
        assert!(loaded.persistence_durability_drain_progress().is_none());
    }
}
