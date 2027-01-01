//! Combat rules for realm content: special attacks, group calls, ranged
//! keep-away, damage types and weapon feel.

use crate::{
    bosses::RealmMobDef,
    comp::inventory::item::tool::ToolKind,
    realm_content::{
        RealmMobRank, RealmOreDef, RealmWeaponDef, REALM_ORES, realm_mob_rank,
    },
};
use common_i18n::Content;
use serde::{Deserialize, Serialize};
use vek::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DamageType {
    Physical,
    Fire,
    Frost,
    Poison,
    Arcane,
}

impl DamageType {
    pub const ALL: [Self; 5] = [
        Self::Physical,
        Self::Fire,
        Self::Frost,
        Self::Poison,
        Self::Arcane,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Physical => "Physical",
            Self::Fire => "Fire",
            Self::Frost => "Frost",
            Self::Poison => "Poison",
            Self::Arcane => "Arcane",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WeaponEffect {
    Bleed,
    Stagger,
    Burn,
    Slow,
}

impl WeaponEffect {
    pub const ALL: [Self; 4] = [Self::Bleed, Self::Stagger, Self::Burn, Self::Slow];

    pub fn label(self) -> &'static str {
        match self {
            Self::Bleed => "Bleed",
            Self::Stagger => "Stagger",
            Self::Burn => "Burn",
            Self::Slow => "Slow",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElementProfile {
    pub weakness: DamageType,
    pub resistance: DamageType,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpecialAttackDef {
    pub id: &'static str,
    pub name: &'static str,
    pub wind_up_secs: f32,
    pub cooldown_secs: f32,
    pub damage_mult: f32,
    pub radius: f32,
    pub damage_type: DamageType,
    pub sound: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RangedTactic {
    /// Too close. Step back.
    pub min_range: f32,
    /// Good shooting distance.
    pub max_range: f32,
    pub retreat_speed: f32,
    pub cooldown_secs: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangedMove {
    Advance,
    Retreat,
    HoldAndShoot,
}

pub const GROUP_CALL_CHANCE: f32 = 0.65;
pub const GROUP_CALL_RADIUS: f32 = 18.0;
pub const GROUP_MIN_SIZE: usize = 2;
pub const GROUP_MAX_SIZE: usize = 4;

const RANGED_CONFIG_MARKERS: &[&str] = &[
    "goblin_chucker",
    "haniwa.archer",
    "adlet.tracker",
    "myrmidon.marksman",
    "sahagin.sniper",
    "sahagin.sorcerer",
    "cultist.warlock",
    "sea_chapel.sea_cleric",
    "dwarven_quarry.flamekeeper",
    "terracotta.cursekeeper_fake",
    "terracotta.shamanic_spirit",
    "hearthwake_wolf",
    "hearthwake_werewolf",
    "hearthwake_bear",
    "hearthwake_goblin_chucker",
];

fn fnv1a(text: &str) -> u32 {
    let mut hash = 2_166_136_261u32;
    for byte in text.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(16_777_619);
    }
    hash
}

fn realm_theme(realm: &str) -> DamageType {
    match realm {
        "Hearthwake Reach" => DamageType::Fire,
        "Cinderfall Marches" => DamageType::Fire,
        "The Broken Throne" => DamageType::Poison,
        "The New Dawn" => DamageType::Arcane,
        "Drowned Meridian" => DamageType::Frost,
        "Stormfall Crags" => DamageType::Physical,
        "Frostmere Expanse" => DamageType::Frost,
        "Emberwaste Caldera" => DamageType::Fire,
        "Starfall Steppe" => DamageType::Arcane,
        "The Unmade" => DamageType::Poison,
        _ => DamageType::Physical,
    }
}

pub fn realm_mob_by_id(id: &str) -> Option<&'static RealmMobDef> {
    crate::bosses::REALMS
        .iter()
        .flat_map(|realm| realm.mobs.iter())
        .find(|mob| mob.id == id)
}

fn realm_for_mob(mob: &RealmMobDef) -> &'static str {
    crate::bosses::REALMS
        .iter()
        .find(|realm| realm.mobs.iter().any(|row| row.id == mob.id))
        .map_or("", |realm| realm.name)
}

fn content_key(content: &Content) -> Option<&str> {
    match content {
        Content::Key(key) => Some(key),
        Content::WithFallback(content, _) => content_key(content),
        _ => None,
    }
}

/// Find a realm mob row from the entity's display content key or plain nameplate text.
pub fn realm_mob_by_content(content: &Content) -> Option<&'static RealmMobDef> {
    if let Some(key) = content_key(content) {
        let id = key
            .strip_prefix("hud-realm-mob-")?
            .strip_suffix("-name")
            .or_else(|| key.strip_prefix("hud-realm-mob-")?.strip_suffix("-nameplate"))?;
        return realm_mob_by_id(id);
    }
    match content {
        Content::Plain(text) => realm_mob_from_plain_text(text),
        Content::WithFallback(_, fallback) => realm_mob_by_content(fallback),
        _ => None,
    }
}

pub fn ore_damage_type(ore: &RealmOreDef) -> DamageType {
    let roll = fnv1a(ore.id) as usize % DamageType::ALL.len();
    // Keep every realm's ores tied to its theme, but vary the secondary type.
    let base = realm_theme(ore.realm) as usize;
    DamageType::ALL[(base + roll % 2) % DamageType::ALL.len()]
}

pub fn weapon_damage_type(weapon: &RealmWeaponDef) -> DamageType {
    weapon
        .recipe
        .first()
        .and_then(|(ore_id, _)| REALM_ORES.iter().find(|ore| ore.id == *ore_id))
        .map_or_else(|| realm_theme(weapon.realm), ore_damage_type)
}

pub fn weapon_effect(weapon: &RealmWeaponDef) -> WeaponEffect {
    WeaponEffect::ALL[fnv1a(weapon.id) as usize % WeaponEffect::ALL.len()]
}

pub fn weapon_tooltip(weapon: &RealmWeaponDef) -> String {
    format!(
        "{} | {} damage | On hit: {}",
        weapon.description,
        weapon_damage_type(weapon).label(),
        weapon_effect(weapon).label()
    )
}

pub fn weapon_weight(weapon: &RealmWeaponDef) -> f32 {
    match weapon.kind {
        ToolKind::Dagger => 0.35,
        ToolKind::Sword => 0.55,
        ToolKind::Axe => 0.75,
        ToolKind::Hammer => 0.95,
        ToolKind::Shield => 0.85,
        ToolKind::Spear => 0.5,
        ToolKind::Bow => 0.35,
        ToolKind::Staff | ToolKind::Sceptre => 0.4,
        ToolKind::Pick => 0.7,
        ToolKind::Shovel => 0.6,
        ToolKind::Farming => 0.45,
        _ => 0.5,
    }
}

/// Small hit impulse for a realm weapon. Direction is horizontal.
pub fn weapon_knockback(weapon: &RealmWeaponDef, direction: Vec3<f32>) -> Vec3<f32> {
    let dir = Vec3::new(direction.x, direction.y, 0.0)
        .try_normalized()
        .unwrap_or(Vec3::zero());
    dir * (0.35 + weapon_weight(weapon) * 0.65)
}

pub fn weapon_hit_sound(weapon: &RealmWeaponDef) -> &'static str {
    match weapon.kind {
        ToolKind::Sword | ToolKind::Dagger | ToolKind::Axe => "hit_blade",
        ToolKind::Hammer | ToolKind::Shield | ToolKind::Pick | ToolKind::Shovel => "hit_blunt",
        ToolKind::Spear | ToolKind::Bow => "hit_pierce",
        ToolKind::Staff | ToolKind::Sceptre => "hit_magic",
        _ => "hit_tool",
    }
}

/// Small, testable victim state for weapon effects.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CombatVitals {
    pub bleed_stacks: u8,
    pub burn_stacks: u8,
    pub slow_pct: f32,
    pub stagger_secs: f32,
}

pub fn apply_weapon_effect(effect: WeaponEffect, vitals: &mut CombatVitals) {
    match effect {
        WeaponEffect::Bleed => vitals.bleed_stacks = vitals.bleed_stacks.saturating_add(1),
        WeaponEffect::Burn => vitals.burn_stacks = vitals.burn_stacks.saturating_add(1),
        WeaponEffect::Slow => vitals.slow_pct = (vitals.slow_pct + 0.20).min(0.60),
        WeaponEffect::Stagger => vitals.stagger_secs = (vitals.stagger_secs + 0.6).min(2.0),
    }
}

pub fn weapon_effect_damage(effect: WeaponEffect, base: f32) -> f32 {
    match effect {
        WeaponEffect::Bleed => base * 0.20,
        WeaponEffect::Burn => base * 0.25,
        WeaponEffect::Stagger | WeaponEffect::Slow => 0.0,
    }
}

pub fn mob_element_profile(mob: &RealmMobDef) -> ElementProfile {
    let theme = realm_theme(realm_for_mob(mob));
    let roll = fnv1a(mob.id) as usize;
    let weakness = DamageType::ALL[(theme as usize + roll % 3) % DamageType::ALL.len()];
    let mut resistance =
        DamageType::ALL[(weakness as usize + 1 + roll / 3 % (DamageType::ALL.len() - 1))
            % DamageType::ALL.len()];
    if resistance == weakness {
        resistance = DamageType::ALL[(weakness as usize + 1) % DamageType::ALL.len()];
    }
    ElementProfile {
        weakness,
        resistance,
    }
}

pub fn damage_multiplier(attack: DamageType, profile: ElementProfile) -> f32 {
    if attack == profile.weakness {
        1.5
    } else if attack == profile.resistance {
        0.5
    } else {
        1.0
    }
}

pub fn mob_display_name(mob: &RealmMobDef) -> String {
    let profile = mob_element_profile(mob);
    format!(
        "{} (Weak: {})",
        crate::mob_scaling::mob_nameplate_name(mob.name, mob.level),
        profile.weakness.label()
    )
}

pub fn mob_nameplate_content(mob: &RealmMobDef) -> Content {
    Content::Plain(mob_display_name(mob))
}

fn realm_mob_from_plain_text(text: &str) -> Option<&'static RealmMobDef> {
    let stripped = text.strip_prefix("Lv ").and_then(|rest| rest.split_once(' ')).map_or(text, |(_, name)| name);
    let name = stripped
        .split(" [")
        .next()
        .unwrap_or(stripped)
        .split(" (")
        .next()
        .unwrap_or(stripped);
    crate::bosses::REALMS
        .iter()
        .flat_map(|realm| realm.mobs.iter())
        .find(|mob| mob.name == name)
}

fn realm_special_prefix(realm: &str) -> &'static str {
    match realm {
        "Hearthwake Reach" => "Ember",
        "Cinderfall Marches" => "Cinder",
        "The Broken Throne" => "Ruin",
        "The New Dawn" => "Dawn",
        "Drowned Meridian" => "Tide",
        "Stormfall Crags" => "Storm",
        "Frostmere Expanse" => "Frost",
        "Emberwaste Caldera" => "Magma",
        "Starfall Steppe" => "Star",
        "The Unmade" => "Void",
        _ => "Realm",
    }
}

pub fn special_attack_for(mob: &RealmMobDef) -> Option<SpecialAttackDef> {
    let rank = realm_mob_rank(mob);
    if rank == RealmMobRank::Normal {
        return None;
    }
    let prefix = realm_special_prefix(realm_for_mob(mob));
    let (name, wind_up_secs, cooldown_secs, damage_mult, radius, sound) = match (rank, prefix) {
        (RealmMobRank::Rare, _) => (
            match prefix {
                "Ember" => "Ember Nova",
                "Cinder" => "Cinder Quake",
                "Ruin" => "Ruin Curse",
                "Dawn" => "Dawn Judgement",
                "Tide" => "Tide Crush",
                "Storm" => "Storm Strike",
                "Frost" => "Frost Shatter",
                "Magma" => "Magma Eruption",
                "Star" => "Star Fall",
                "Void" => "Void Collapse",
                _ => "Realm Wrath",
            },
            1.4,
            9.0,
            1.9,
            5.0,
            "special_rare",
        ),
        (RealmMobRank::Elite, prefix) => (
            match prefix {
                "Ember" => "Ember Lash",
                "Cinder" => "Cinder Slam",
                "Ruin" => "Ruin Hex",
                "Dawn" => "Dawn Flash",
                "Tide" => "Tide Wave",
                "Storm" => "Storm Bolt",
                "Frost" => "Frost Bite",
                "Magma" => "Magma Spew",
                "Star" => "Star Shard",
                "Void" => "Void Rend",
                _ => "Realm Blow",
            },
            0.9,
            5.5,
            1.5,
            3.5,
            "special_elite",
        ),
        (RealmMobRank::Normal, _) => return None,
    };
    Some(SpecialAttackDef {
        id: "realm_special",
        name,
        wind_up_secs,
        cooldown_secs,
        damage_mult,
        radius,
        damage_type: realm_theme(realm_for_mob(mob)),
        sound,
    })
}

pub fn ranged_tactic_for(mob: &RealmMobDef) -> Option<RangedTactic> {
    RANGED_CONFIG_MARKERS
        .iter()
        .any(|marker| mob.entity_config.contains(*marker))
        .then_some(RangedTactic {
            min_range: 5.0,
            max_range: 22.0,
            retreat_speed: 0.85,
            cooldown_secs: 1.2,
        })
}

/// Decide how a ranged mob moves at the given distance to its target.
pub fn ranged_move_decision(tactic: RangedTactic, distance: f32) -> RangedMove {
    if distance < tactic.min_range {
        RangedMove::Retreat
    } else if distance > tactic.max_range {
        RangedMove::Advance
    } else {
        RangedMove::HoldAndShoot
    }
}

pub fn group_size_for(seed: u32) -> usize {
    GROUP_MIN_SIZE + (seed as usize % (GROUP_MAX_SIZE - GROUP_MIN_SIZE + 1))
}

pub fn group_call_roll(roll: f32) -> bool { roll < GROUP_CALL_CHANCE }

/// Pick nearby group members to answer a call for help.
pub fn nearby_allies(
    caller_index: usize,
    positions: &[Vec3<f32>],
    radius: f32,
) -> Vec<usize> {
    let Some(caller_pos) = positions.get(caller_index).copied() else {
        return Vec::new();
    };
    let radius_sq = radius * radius;
    positions
        .iter()
        .enumerate()
        .filter(|(index, pos)| {
            *index != caller_index && pos.distance_squared(caller_pos) <= radius_sq
        })
        .map(|(index, _)| index)
        .collect()
}

/// Number of group members that answer, capped at the max group size minus
/// the caller.
pub fn answering_allies(
    caller_index: usize,
    positions: &[Vec3<f32>],
    radius: f32,
    roll: f32,
) -> Vec<usize> {
    if !group_call_roll(roll) {
        return Vec::new();
    }
    let mut allies = nearby_allies(caller_index, positions, radius);
    allies.truncate(GROUP_MAX_SIZE.saturating_sub(1));
    allies
}

/// Used by the server to check the content tables stay complete.
pub fn ranged_types_for_realm(realm: &str) -> usize {
    crate::bosses::realm_def(realm).map_or(0, |def| {
        def.mobs
            .iter()
            .filter(|mob| ranged_tactic_for(mob).is_some())
            .count()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bosses::REALMS,
        realm_content::{REALM_CONTENT_DROPS, REALM_MOB_RANKS, REALM_WEAPONS},
    };

    #[test]
    fn group_call_pulls_nearby_members() {
        for mob in REALMS.iter().flat_map(|realm| realm.mobs.iter()) {
            for seed in 0..12 {
                let size = group_size_for(seed);
                assert!((GROUP_MIN_SIZE..=GROUP_MAX_SIZE).contains(&size));
            }
            assert_eq!(mob.roam_radius > 0.0, true);
        }
        let positions = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(100.0, 0.0, 0.0),
        ];
        assert_eq!(nearby_allies(0, &positions, GROUP_CALL_RADIUS), vec![1]);
        assert!(group_call_roll(0.1));
        assert!(!group_call_roll(0.9));
        assert_eq!(answering_allies(0, &positions, GROUP_CALL_RADIUS, 0.1), vec![1]);
        assert!(GROUP_CALL_CHANCE >= 0.6, "lone pulls should often get two");
        // Four packed mobs never answer with more than three allies.
        let packed = [Vec3::zero(); 5];
        assert_eq!(answering_allies(0, &packed, GROUP_CALL_RADIUS, 0.0).len(), 3);
    }

    #[test]
    fn ranged_mobs_keep_away_and_stop_to_shoot() {
        for realm in REALMS {
            let ranged = realm
                .mobs
                .iter()
                .filter(|mob| ranged_tactic_for(mob).is_some())
                .count();
            assert!(
                ranged >= 4,
                "{} has only {ranged} ranged mob types",
                realm.name
            );
        }
        let tactic = RangedTactic {
            min_range: 5.0,
            max_range: 22.0,
            retreat_speed: 0.85,
            cooldown_secs: 1.2,
        };
        assert_eq!(ranged_move_decision(tactic, 2.0), RangedMove::Retreat);
        assert_eq!(ranged_move_decision(tactic, 12.0), RangedMove::HoldAndShoot);
        assert_eq!(ranged_move_decision(tactic, 30.0), RangedMove::Advance);
        assert_eq!(tactic.retreat_speed, 0.85);
    }

    #[test]
    fn weakness_math_scales_damage() {
        let mut seen_weakness = 0;
        for mob in REALMS.iter().flat_map(|realm| realm.mobs.iter()) {
            let profile = mob_element_profile(mob);
            assert_ne!(profile.weakness, profile.resistance);
            assert_eq!(damage_multiplier(profile.weakness, profile), 1.5);
            assert_eq!(damage_multiplier(profile.resistance, profile), 0.5);
            let neutral = DamageType::ALL
                .iter()
                .copied()
                .find(|kind| *kind != profile.weakness && *kind != profile.resistance)
                .unwrap();
            assert_eq!(damage_multiplier(neutral, profile), 1.0);
            let name = mob_display_name(mob);
            assert!(name.contains("Weak:"));
            assert!(matches!(&mob_nameplate_content(mob), Content::Plain(text) if text.contains("Weak:") && text.contains("Lv ")));
            assert!(realm_mob_by_content(&mob_nameplate_content(mob)).is_some());
            if damage_multiplier(profile.weakness, profile) > 1.0 {
                seen_weakness += 1;
            }
        }
        assert!(seen_weakness > 0);
        // Special attacks belong to elites and rares only.
        for mob in REALMS.iter().flat_map(|realm| realm.mobs.iter()) {
            let special = special_attack_for(mob);
            match realm_mob_rank(mob) {
                RealmMobRank::Normal => assert!(special.is_none()),
                RealmMobRank::Elite | RealmMobRank::Rare => {
                    let special = special.expect("elite/rare special");
                    assert!(special.wind_up_secs > 0.5);
                    assert!(special.cooldown_secs >= 4.0);
                    assert!(!special.sound.is_empty());
                    assert!(!special.name.is_empty());
                },
            }
        }
    }

    #[test]
    fn weapons_have_types_effects_and_weight() {
        let mut seen_effects = std::collections::HashSet::new();
        for weapon in REALM_WEAPONS {
            let damage = weapon_damage_type(weapon);
            let effect = weapon_effect(weapon);
            seen_effects.insert(effect);
            assert!(DamageType::ALL.contains(&damage));
            let tip = weapon_tooltip(weapon);
            assert!(tip.contains(damage.label()) && tip.contains(effect.label()));
            assert!(!weapon_hit_sound(weapon).is_empty());
            let mut vitals = CombatVitals::default();
            apply_weapon_effect(effect, &mut vitals);
            match effect {
                WeaponEffect::Bleed => assert_eq!(vitals.bleed_stacks, 1),
                WeaponEffect::Burn => assert_eq!(vitals.burn_stacks, 1),
                WeaponEffect::Slow => assert!(vitals.slow_pct > 0.0),
                WeaponEffect::Stagger => assert!(vitals.stagger_secs > 0.0),
            }
            assert!(weapon_effect_damage(effect, 10.0) >= 0.0);
        }
        assert_eq!(seen_effects.len(), WeaponEffect::ALL.len());
        for ore in REALM_ORES {
            assert!(DamageType::ALL.contains(&ore_damage_type(ore)));
        }
        let dagger = REALM_WEAPONS
            .iter()
            .find(|weapon| weapon.kind == ToolKind::Dagger)
            .unwrap();
        let hammer = REALM_WEAPONS
            .iter()
            .find(|weapon| weapon.kind == ToolKind::Hammer)
            .unwrap();
        assert!(weapon_weight(hammer) > weapon_weight(dagger));
        let dir = Vec3::new(1.0, 0.0, 0.0);
        assert!(weapon_knockback(hammer, dir).x > weapon_knockback(dagger, dir).x);
        assert!(weapon_knockback(hammer, dir).x > 0.0 && weapon_knockback(hammer, dir).x < 1.5);
        // Every content mob has drops and a rank row.
        for realm in REALMS {
            for mob in realm.mobs {
                assert!(REALM_CONTENT_DROPS.iter().any(|row| row.mob_id == mob.id));
                assert!(REALM_MOB_RANKS.iter().any(|row| row.mob_id == mob.id));
            }
        }
    }
}
