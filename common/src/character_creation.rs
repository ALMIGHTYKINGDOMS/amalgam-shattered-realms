//! Character creation data: origins, birth signs, patron gods, flaws and the
//! special rules for the seven deadly sin classes and god classes.
//!
//! Races and class paths live in their own data files. This module combines
//! them into live stat totals and holds the rules that the creator, server and
//! UI all read from one place.

use crate::{
    class_path::{ClassPath, PassiveModifiers, all_path_defs, path_def},
    race::{RaceModifiers, race_def},
};
use serde::{Deserialize, Serialize};
use specs::{Component, DerefFlaggedStorage, VecStorage};

/// A block of fractional stat modifiers. 0.05 means +5%.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StatBlock {
    pub health: f32,
    pub energy: f32,
    pub damage: f32,
    pub speed: f32,
    pub defence: f32,
}

impl StatBlock {
    pub const fn zero() -> Self {
        Self {
            health: 0.0,
            energy: 0.0,
            damage: 0.0,
            speed: 0.0,
            defence: 0.0,
        }
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            health: self.health + other.health,
            energy: self.energy + other.energy,
            damage: self.damage + other.damage,
            speed: self.speed + other.speed,
            defence: self.defence + other.defence,
        }
    }

    pub fn from_race(mods: RaceModifiers) -> Self {
        Self {
            health: mods.health,
            energy: mods.energy,
            damage: mods.damage,
            speed: mods.speed,
            defence: mods.defence,
        }
    }

    pub fn from_passive(mods: PassiveModifiers) -> Self {
        Self {
            health: mods.max_health,
            energy: mods.max_energy,
            damage: mods.attack_damage,
            speed: mods.move_speed,
            defence: mods.damage_reduction,
        }
    }

    pub fn to_passive(self) -> PassiveModifiers {
        PassiveModifiers {
            attack_damage: self.damage,
            move_speed: self.speed,
            damage_reduction: self.defence,
            max_health: self.health,
            max_energy: self.energy,
        }
    }

    pub fn has_gain(&self) -> bool {
        self.health > 0.0
            || self.energy > 0.0
            || self.damage > 0.0
            || self.speed > 0.0
            || self.defence > 0.0
    }

    pub fn has_loss(&self) -> bool {
        self.health < 0.0
            || self.energy < 0.0
            || self.damage < 0.0
            || self.speed < 0.0
            || self.defence < 0.0
    }

    fn entries(&self) -> [(&'static str, f32); 5] {
        [
            ("Max Health", self.health),
            ("Max Energy", self.energy),
            ("Attack Damage", self.damage),
            ("Move Speed", self.speed),
            ("Damage Reduction", self.defence),
        ]
    }

    pub fn gains(&self, source: &str) -> Vec<String> {
        self.entries()
            .into_iter()
            .filter(|(_, v)| *v > 0.0)
            .map(|(label, v)| format!("{}: +{}% {}", source, whole_percent(v), label))
            .collect()
    }

    pub fn losses(&self, source: &str) -> Vec<String> {
        self.entries()
            .into_iter()
            .filter(|(_, v)| *v < 0.0)
            .map(|(label, v)| format!("{}: {}% {}", source, whole_percent(v), label))
            .collect()
    }
}

fn whole_percent(value: f32) -> i32 { (value * 100.0).round() as i32 }

/// An origin power with a real drawback, in the style of the Origins mod.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OriginDef {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub power_name: &'static str,
    pub power_desc: &'static str,
    pub passive_name: &'static str,
    pub passive_desc: &'static str,
    pub drawback_name: &'static str,
    pub drawback_desc: &'static str,
    pub modifiers: StatBlock,
    pub home_region: &'static str,
    pub dialogue: &'static str,
}

pub const ORIGINS: &[OriginDef] = &[
    OriginDef {
        id: "blacksmith",
        name: "Blacksmith",
        description: "Raised at the forge, you bend metal and heat alike.",
        power_name: "Forge Mastery",
        power_desc: "Forge and repair work costs 20% less, and fire damage is reduced.",
        passive_name: "Quenched Skin",
        passive_desc: "+8% damage reduction from your forge-hardened body.",
        drawback_name: "Hollow Magic",
        drawback_desc: "-10% max energy and -5% attack damage. Spells come hard to you.",
        modifiers: StatBlock {
            health: 0.02,
            energy: -0.10,
            damage: -0.05,
            speed: 0.0,
            defence: 0.08,
        },
        home_region: "The Deep Halls of Khazad",
        dialogue: "You still smell of coal and hot iron. The forge remembers you.",
    },
    OriginDef {
        id: "hunter",
        name: "Forest Hunter",
        description: "You read tracks and move quietly through woodland.",
        power_name: "Beast Tracker",
        power_desc: "You can track animals and move 10% faster while in forest.",
        passive_name: "Keen Senses",
        passive_desc: "+4% attack damage from steady aim and calm breathing.",
        drawback_name: "Outsider",
        drawback_desc: "-8% max energy. Townsfolk watch you and trade deals go cold.",
        modifiers: StatBlock {
            health: 0.0,
            energy: -0.08,
            damage: 0.04,
            speed: 0.08,
            defence: 0.0,
        },
        home_region: "The Silverwood",
        dialogue: "The trees know your step. City walls still feel wrong to you.",
    },
    OriginDef {
        id: "temple_acolyte",
        name: "Temple Acolyte",
        description: "You served at the altar and learned the old prayers.",
        power_name: "Holy Light",
        power_desc: "A healing light that also burns the undead.",
        passive_name: "Devout Ward",
        passive_desc: "+10% max energy and +4% max health.",
        drawback_name: "Shadow Weakness",
        drawback_desc: "-6% attack damage. Shadow magic wounds you more deeply.",
        modifiers: StatBlock {
            health: 0.04,
            energy: 0.10,
            damage: -0.06,
            speed: 0.0,
            defence: 0.0,
        },
        home_region: "The Green Realm",
        dialogue: "Your blessing is still warm. The temple has not forgotten its acolyte.",
    },
    OriginDef {
        id: "street_thief",
        name: "Street Thief",
        description: "You grew up in alleys and learned to be quick and unseen.",
        power_name: "Shadow Step",
        power_desc: "You can sneak unseen and slip simple locks.",
        passive_name: "Light Fingers",
        passive_desc: "+5% attack damage when you strike first.",
        drawback_name: "Marked Name",
        drawback_desc: "-6% max health and -3% damage reduction. Town guards distrust you.",
        modifiers: StatBlock {
            health: -0.06,
            energy: 0.0,
            damage: 0.05,
            speed: 0.10,
            defence: -0.03,
        },
        home_region: "The Sunlit Isles",
        dialogue: "A quiet step and a quick hand. The alley folk remember you.",
    },
    OriginDef {
        id: "noble_exile",
        name: "Noble Exile",
        description: "You lost your title but kept your manners and your purse.",
        power_name: "Old Name",
        power_desc: "You get better prices from traders and move easily through courts.",
        passive_name: "Courtly Poise",
        passive_desc: "+8% max energy and +4% damage reduction.",
        drawback_name: "Disgraced Blood",
        drawback_desc: "-4% max health and -3% attack damage. Nobles despise you.",
        modifiers: StatBlock {
            health: -0.04,
            energy: 0.08,
            damage: -0.03,
            speed: 0.0,
            defence: 0.04,
        },
        home_region: "The Green Realm",
        dialogue: "They still bow when they think no one watches. You know the court.",
    },
    OriginDef {
        id: "miner",
        name: "Miner",
        description: "You worked deep seams where light never reaches.",
        power_name: "Deep Sight",
        power_desc: "You see clearly in darkness and mine 15% faster.",
        passive_name: "Stone Hardened",
        passive_desc: "+5% max health and +6% damage reduction.",
        drawback_name: "Heavy Lungs",
        drawback_desc: "-8% move speed and -6% max energy. You tire faster.",
        modifiers: StatBlock {
            health: 0.05,
            energy: -0.06,
            damage: 0.0,
            speed: -0.08,
            defence: 0.06,
        },
        home_region: "The Deep Halls of Khazad",
        dialogue: "Dark stone holds no fear for you. The deep places know your name.",
    },
    OriginDef {
        id: "sailor",
        name: "Sailor",
        description: "You crossed cold seas and learned to swim before you could walk.",
        power_name: "Tidecaller",
        power_desc: "You swim 25% faster and hold your breath twice as long.",
        passive_name: "Sea Legs",
        passive_desc: "+8% move speed and +5% max energy.",
        drawback_name: "Dry Fear",
        drawback_desc: "-5% max health and -4% damage reduction. Fire burns you badly.",
        modifiers: StatBlock {
            health: -0.05,
            energy: 0.05,
            damage: 0.0,
            speed: 0.08,
            defence: -0.04,
        },
        home_region: "The Sunlit Isles",
        dialogue: "Salt wind and a steady deck. You still hear the tide in your sleep.",
    },
];

pub fn origin_def(id: &str) -> Option<&'static OriginDef> {
    ORIGINS.iter().find(|o| o.id.eq_ignore_ascii_case(id))
}

#[cfg(test)]
mod origin_spelling_tests {
    use super::ORIGINS;

    #[test]
    fn blacksmith_origin_is_spelled_correctly_and_has_its_own_text() {
        let blacksmith = ORIGINS.iter().find(|o| o.id == "blacksmith").unwrap();
        assert_eq!(blacksmith.name, "Blacksmith");
        assert!(blacksmith.description.contains("forge"));
        for origin in ORIGINS {
            assert!(!origin.name.eq_ignore_ascii_case("Blacksmyth"));
            assert!(!origin.name.trim().is_empty());
        }
    }
}

pub const BLACKSMITH: &str = "blacksmith";
pub const HUNTER: &str = "hunter";
pub const TEMPLE_ACOLYTE: &str = "temple_acolyte";
pub const STREET_THIEF: &str = "street_thief";
pub const NOBLE_EXILE: &str = "noble_exile";
pub const MINER: &str = "miner";
pub const SAILOR: &str = "sailor";

/// A birth sign constellation with a small perk and a small cost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BirthSignDef {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub perk: &'static str,
    pub modifiers: StatBlock,
}

pub const BIRTH_SIGNS: &[BirthSignDef] = &[
    BirthSignDef {
        id: "the_forge",
        name: "The Forge",
        description: "A constellation of hammer and anvil.",
        perk: "Born under steady heat: sturdier, but a little slower.",
        modifiers: StatBlock {
            health: 0.03,
            energy: 0.0,
            damage: 0.0,
            speed: -0.02,
            defence: 0.04,
        },
    },
    BirthSignDef {
        id: "the_wolf",
        name: "The Wolf",
        description: "A hunter star that never rests.",
        perk: "Sharp first strike, thinner guard.",
        modifiers: StatBlock {
            health: 0.0,
            energy: 0.0,
            damage: 0.05,
            speed: 0.02,
            defence: -0.03,
        },
    },
    BirthSignDef {
        id: "the_sage",
        name: "The Sage",
        description: "A quiet star of ink and candlelight.",
        perk: "Deep well of energy, fragile frame.",
        modifiers: StatBlock {
            health: -0.03,
            energy: 0.08,
            damage: 0.0,
            speed: 0.0,
            defence: 0.0,
        },
    },
    BirthSignDef {
        id: "the_wanderer",
        name: "The Wanderer",
        description: "A lone star that moves across the sky.",
        perk: "Fast feet, shorter breath.",
        modifiers: StatBlock {
            health: 0.0,
            energy: -0.04,
            damage: 0.0,
            speed: 0.06,
            defence: 0.0,
        },
    },
];

pub fn birth_sign_def(id: &str) -> Option<&'static BirthSignDef> {
    BIRTH_SIGNS.iter().find(|s| s.id.eq_ignore_ascii_case(id))
}

/// A patron god and the blessing that god grants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatronGodDef {
    pub id: &'static str,
    pub name: &'static str,
    pub domain: &'static str,
    pub blessing_name: &'static str,
    pub blessing_desc: &'static str,
    pub modifiers: StatBlock,
}

pub const PATRON_GODS: &[PatronGodDef] = &[
    PatronGodDef {
        id: "dawnfather",
        name: "The Dawnfather",
        domain: "Light and mercy",
        blessing_name: "Dawn's Comfort",
        blessing_desc: "Your health is lifted by warm light.",
        modifiers: StatBlock {
            health: 0.05,
            energy: -0.02,
            damage: 0.0,
            speed: 0.0,
            defence: 0.0,
        },
    },
    PatronGodDef {
        id: "hearthmother",
        name: "The Hearthmother",
        domain: "Home and harvest",
        blessing_name: "Hearth Ward",
        blessing_desc: "A sturdy home blessing guards your body.",
        modifiers: StatBlock {
            health: 0.04,
            energy: 0.0,
            damage: -0.02,
            speed: 0.0,
            defence: 0.02,
        },
    },
    PatronGodDef {
        id: "warden",
        name: "The Warden",
        domain: "Oaths and stone walls",
        blessing_name: "Bulwark Oath",
        blessing_desc: "Your guard is strong, but your steps are measured.",
        modifiers: StatBlock {
            health: 0.0,
            energy: 0.0,
            damage: 0.0,
            speed: -0.02,
            defence: 0.05,
        },
    },
    PatronGodDef {
        id: "silent_guide",
        name: "The Silent Guide",
        domain: "Roads and secrets",
        blessing_name: "Quiet Path",
        blessing_desc: "Swift travel and clear thought, thinner life.",
        modifiers: StatBlock {
            health: -0.02,
            energy: 0.04,
            damage: 0.0,
            speed: 0.04,
            defence: 0.0,
        },
    },
    PatronGodDef {
        id: "stormbringer",
        name: "The Stormbringer",
        domain: "War and thunder",
        blessing_name: "Thunder Mark",
        blessing_desc: "Harder blows in exchange for a lighter guard.",
        modifiers: StatBlock {
            health: 0.0,
            energy: 0.0,
            damage: 0.05,
            speed: 0.0,
            defence: -0.02,
        },
    },
    PatronGodDef {
        id: "last_ember",
        name: "The Last Ember",
        domain: "Fire and endurance",
        blessing_name: "Ember Spark",
        blessing_desc: "Bright inner fire, but your body burns hot.",
        modifiers: StatBlock {
            health: -0.03,
            energy: 0.05,
            damage: 0.03,
            speed: 0.0,
            defence: 0.0,
        },
    },
];

pub fn patron_god_def(id: &str) -> Option<&'static PatronGodDef> {
    PATRON_GODS.iter().find(|g| g.id.eq_ignore_ascii_case(id))
}

/// A flaw taken for extra class points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlawDef {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub drawback: &'static str,
    pub extra_points: u32,
    pub modifiers: StatBlock,
}

pub const FLAWS: &[FlawDef] = &[
    FlawDef {
        id: "fragile",
        name: "Fragile",
        description: "Your bones break easily.",
        drawback: "-15% max health.",
        extra_points: 2,
        modifiers: StatBlock {
            health: -0.15,
            energy: 0.0,
            damage: 0.0,
            speed: 0.0,
            defence: 0.0,
        },
    },
    FlawDef {
        id: "heavy_sleeper",
        name: "Heavy Sleeper",
        description: "You wake slowly and move slowly at first light.",
        drawback: "-5% move speed.",
        extra_points: 2,
        modifiers: StatBlock {
            health: 0.0,
            energy: 0.0,
            damage: 0.0,
            speed: -0.05,
            defence: 0.0,
        },
    },
    FlawDef {
        id: "cursed",
        name: "Cursed",
        description: "Old magic clings to you and turns aside your guard.",
        drawback: "-8% damage reduction.",
        extra_points: 2,
        modifiers: StatBlock {
            health: 0.0,
            energy: 0.0,
            damage: 0.0,
            speed: 0.0,
            defence: -0.08,
        },
    },
    FlawDef {
        id: "greedy",
        name: "Greedy",
        description: "You never stop counting coin and never rest well.",
        drawback: "-8% max energy.",
        extra_points: 2,
        modifiers: StatBlock {
            health: 0.0,
            energy: -0.08,
            damage: 0.0,
            speed: 0.0,
            defence: 0.0,
        },
    },
];

pub fn flaw_def(id: &str) -> Option<&'static FlawDef> {
    FLAWS.iter().find(|f| f.id.eq_ignore_ascii_case(id))
}

/// Player choices stored on a character and saved with it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterCreation {
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub birth_sign: String,
    #[serde(default)]
    pub patron_god: String,
    #[serde(default)]
    pub flaw: Option<String>,
}

impl CharacterCreation {
    pub fn new(
        origin: impl Into<String>,
        birth_sign: impl Into<String>,
        patron_god: impl Into<String>,
        flaw: Option<String>,
    ) -> Self {
        Self {
            origin: origin.into(),
            birth_sign: birth_sign.into(),
            patron_god: patron_god.into(),
            flaw,
        }
    }

    pub fn is_valid(&self) -> bool {
        origin_def(&self.origin).is_some()
            && birth_sign_def(&self.birth_sign).is_some()
            && patron_god_def(&self.patron_god).is_some()
            && self
                .flaw
                .as_deref()
                .is_none_or(|id| flaw_def(id).is_some())
    }

    pub fn origin(&self) -> Option<&'static OriginDef> { origin_def(&self.origin) }

    pub fn birth_sign(&self) -> Option<&'static BirthSignDef> {
        birth_sign_def(&self.birth_sign)
    }

    pub fn patron_god(&self) -> Option<&'static PatronGodDef> {
        patron_god_def(&self.patron_god)
    }

    pub fn flaw(&self) -> Option<&'static FlawDef> {
        self.flaw.as_deref().and_then(flaw_def)
    }

    pub fn stat_block(&self) -> StatBlock {
        let mut block = StatBlock::zero();
        if let Some(origin) = self.origin() {
            block = block.add(origin.modifiers);
        }
        if let Some(sign) = self.birth_sign() {
            block = block.add(sign.modifiers);
        }
        if let Some(god) = self.patron_god() {
            block = block.add(god.modifiers);
        }
        if let Some(flaw) = self.flaw() {
            block = block.add(flaw.modifiers);
        }
        block
    }

    pub fn extra_class_points(&self) -> u32 {
        self.flaw().map_or(0, |f| f.extra_points)
    }
}

impl Component for CharacterCreation {
    type Storage = DerefFlaggedStorage<Self, VecStorage<Self>>;
}

/// Live stat sheet for one combination of choices.
#[derive(Clone, Debug, PartialEq)]
pub struct CreationTotals {
    pub race: StatBlock,
    pub origin: StatBlock,
    pub class: StatBlock,
    pub birth_sign: StatBlock,
    pub patron_god: StatBlock,
    pub flaw: StatBlock,
    pub total: StatBlock,
    pub passive: PassiveModifiers,
    pub gains: Vec<String>,
    pub losses: Vec<String>,
}

impl CreationTotals {
    /// Base values shown before any choice is applied.
    pub const BASE_HEALTH: f32 = 100.0;
    pub const BASE_ENERGY: f32 = 100.0;
    pub const BASE_DAMAGE: f32 = 100.0;
    pub const BASE_SPEED: f32 = 100.0;

    pub fn max_health(&self) -> f32 {
        (Self::BASE_HEALTH * (1.0 + self.total.health)).max(10.0)
    }

    pub fn max_energy(&self) -> f32 {
        (Self::BASE_ENERGY * (1.0 + self.total.energy)).max(10.0)
    }

    pub fn attack_damage(&self) -> f32 { (Self::BASE_DAMAGE * (1.0 + self.total.damage)).max(10.0) }

    pub fn move_speed(&self) -> f32 { (Self::BASE_SPEED * (1.0 + self.total.speed)).max(10.0) }

    pub fn damage_reduction(&self) -> f32 { (self.total.defence * 100.0).max(-90.0) }

    pub fn stat_lines(&self) -> Vec<String> {
        vec![
            format!("Max Health: {:.0}", self.max_health()),
            format!("Max Energy: {:.0}", self.max_energy()),
            format!("Attack Damage: {:.0}%", self.attack_damage()),
            format!("Move Speed: {:.0}%", self.move_speed()),
            format!("Damage Reduction: {:.0}%", self.damage_reduction()),
        ]
    }
}

/// Compute live totals for a full set of creator choices.
pub fn compute_totals(
    race_id: &str,
    origin_id: &str,
    class_id: &str,
    birth_sign_id: &str,
    patron_god_id: &str,
    flaw_id: Option<&str>,
    class_path: Option<&ClassPath>,
) -> Option<CreationTotals> {
    let race = race_def(race_id)?;
    let origin = origin_def(origin_id)?;
    let class_def = path_def(class_id)?;
    let sign = birth_sign_def(birth_sign_id)?;
    let god = patron_god_def(patron_god_id)?;
    let flaw = match flaw_id {
        Some(id) => Some(flaw_def(id)?),
        None => None,
    };
    let owned_path;
    let class_path = match class_path {
        Some(path) if path.path_id().is_some_and(|id| id.eq_ignore_ascii_case(&class_def.id)) => path,
        _ => {
            owned_path = ClassPath::new(class_def.id.clone());
            &owned_path
        }
    };

    let race_block = StatBlock::from_passive(race.stat_modifiers());
    let origin_block = origin.modifiers;
    let class_block = StatBlock::from_passive(class_path.passive_modifiers());
    let sign_block = sign.modifiers;
    let god_block = god.modifiers;
    let flaw_block = flaw.map_or_else(StatBlock::zero, |f| f.modifiers);
    let total = race_block
        .add(origin_block)
        .add(class_block)
        .add(sign_block)
        .add(god_block)
        .add(flaw_block);

    let mut gains = Vec::new();
    let mut losses = Vec::new();
    let sources = [
        ("Race", race_block),
        ("Origin", origin_block),
        ("Class", class_block),
        ("Birth sign", sign_block),
        ("Patron god", god_block),
        ("Flaw", flaw_block),
    ];
    for (label, block) in sources {
        gains.extend(block.gains(label));
        losses.extend(block.losses(label));
    }

    Some(CreationTotals {
        race: race_block,
        origin: origin_block,
        class: class_block,
        birth_sign: sign_block,
        patron_god: god_block,
        flaw: flaw_block,
        total,
        passive: total.to_passive(),
        gains,
        losses,
    })
}

/// Passive stat modifiers from a loaded character's saved choices, race and
/// class ranks. Used by the server when a character spawns.
pub fn saved_passive_modifiers(
    race: Option<&str>,
    class_path: &ClassPath,
    creation: &CharacterCreation,
) -> PassiveModifiers {
    let mut block = StatBlock::zero();
    if let Some(race_id) = race
        && let Some(def) = race_def(race_id)
    {
        block = block.add(StatBlock::from_passive(def.stat_modifiers()));
    }
    if creation.is_valid() {
        block = block.add(creation.stat_block());
    }
    block = block.add(StatBlock::from_passive(class_path.passive_modifiers()));
    block.to_passive()
}

/// Apply passive character modifiers to live stats. Multipliers are combined
/// into the existing multiplier fields so other systems keep working.
pub fn apply_passive_modifiers_to_stats(
    stats: &mut crate::comp::Stats,
    mods: PassiveModifiers,
) {
    stats.max_health_modifiers.mult_mod *= 1.0 + mods.max_health;
    stats.max_energy_modifiers.mult_mod *= 1.0 + mods.max_energy;
    stats.attack_damage_modifier += mods.attack_damage;
    stats.move_speed_modifier += mods.move_speed;
    if mods.damage_reduction >= 0.0 {
        stats.damage_reduction.pos_mod += mods.damage_reduction;
    } else {
        stats.damage_reduction.neg_mod += mods.damage_reduction;
    }
}

/// Apply the difference between two passive stat sets. Used when a race or
/// class changes on a live character.
pub fn apply_passive_change_to_stats(
    stats: &mut crate::comp::Stats,
    old: PassiveModifiers,
    new: PassiveModifiers,
) {
    let health_ratio = (1.0 + new.max_health) / (1.0 + old.max_health).max(0.05);
    let energy_ratio = (1.0 + new.max_energy) / (1.0 + old.max_energy).max(0.05);
    stats.max_health_modifiers.mult_mod *= health_ratio;
    stats.max_energy_modifiers.mult_mod *= energy_ratio;
    stats.attack_damage_modifier += new.attack_damage - old.attack_damage;
    stats.move_speed_modifier += new.move_speed - old.move_speed;
    stats.damage_reduction.pos_mod += new.damage_reduction.max(0.0) - old.damage_reduction.max(0.0);
    stats.damage_reduction.neg_mod += new.damage_reduction.min(0.0) - old.damage_reduction.min(0.0);
}

/// Class ids of the seven deadly sins.
pub const SIN_CLASS_IDS: [&str; 7] = [
    "wrath",
    "greed",
    "pride",
    "envy",
    "lust",
    "gluttony",
    "sloth",
];

/// Class ids of the god-type classes.
pub const GOD_CLASS_IDS: [&str; 2] = ["demigod", "blessed"];

pub fn is_sin_class(class_id: &str) -> bool { SIN_CLASS_IDS.iter().any(|id| id.eq_ignore_ascii_case(class_id)) }

pub fn is_god_class(class_id: &str) -> bool { GOD_CLASS_IDS.iter().any(|id| id.eq_ignore_ascii_case(class_id)) }

/// Rules for sin and god classes. A sin can never be destroyed: a god or
/// virtue class can only bind it or banish it for a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SinResolution {
    Bound,
    Banished,
}

pub const SIN_CAN_BE_DESTROYED: bool = false;

/// A god class binds or banishes a sin. Other classes cannot resolve it.
pub fn resolve_sin(actor_class_id: &str, _sin_class_id: &str, actor_is_virtue: bool) -> Option<SinResolution> {
    if !SIN_CAN_BE_DESTROYED && (is_god_class(actor_class_id) || actor_is_virtue) {
        Some(if is_god_class(actor_class_id) {
            SinResolution::Bound
        } else {
            SinResolution::Banished
        })
    } else {
        None
    }
}

/// Wrath's Hunger bar and phantom lives.
#[derive(Clone, Debug, PartialEq)]
pub struct WrathState {
    /// Hunger bar, 0..=100. In phantom form this replaces health.
    pub hunger: f32,
    /// Phantom lives left. Each phantom return uses one.
    pub lives: u8,
    pub phantom: bool,
    /// Rage stacks built in combat.
    pub rage: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrathDamage {
    /// True when the hit drains Hunger instead of health.
    pub drained_hunger: bool,
    /// True when normal health damage applies (Hunger at or below 30%).
    pub normal_damage: bool,
    /// True when the phantom ran out of Hunger and dies.
    pub phantom_ended: bool,
}

impl WrathState {
    pub const HUNGER_MAX: f32 = 100.0;
    pub const PHANTOM_THRESHOLD: f32 = 30.0;

    pub fn new(lives: u8) -> Self {
        Self {
            hunger: Self::HUNGER_MAX,
            lives,
            phantom: false,
            rage: 0.0,
        }
    }

    pub fn start_phantom(&mut self) -> bool {
        if self.lives == 0 {
            return false;
        }
        self.lives -= 1;
        self.phantom = true;
        self.hunger = Self::HUNGER_MAX;
        true
    }

    /// Armor reduces how much the Hunger bar drains.
    pub fn take_damage(&mut self, amount: f32, armour_reduction: f32) -> WrathDamage {
        if !self.phantom {
            return WrathDamage {
                drained_hunger: false,
                normal_damage: true,
                phantom_ended: false,
            };
        }
        let drain = amount.max(0.0) * (1.0 - armour_reduction.clamp(0.0, 0.95));
        let was_above = self.hunger > Self::PHANTOM_THRESHOLD;
        self.hunger = (self.hunger - drain).max(0.0);
        let normal_damage = self.hunger <= Self::PHANTOM_THRESHOLD;
        if self.hunger <= 0.0 {
            self.phantom = false;
            return WrathDamage {
                drained_hunger: true,
                normal_damage,
                phantom_ended: true,
            };
        }
        WrathDamage {
            drained_hunger: true,
            normal_damage: normal_damage || !was_above && self.hunger <= Self::PHANTOM_THRESHOLD,
            phantom_ended: false,
        }
    }

    pub fn eat(&mut self, food: f32) {
        self.hunger = (self.hunger + food.max(0.0)).min(Self::HUNGER_MAX);
    }

    pub fn gain_rage(&mut self, amount: f32) {
        self.rage = (self.rage + amount.max(0.0)).min(100.0);
    }

    pub fn damage_multiplier(&self) -> f32 { 1.0 + self.rage / 100.0 }
}

/// Greed's soul quota and morphing armory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GreedState {
    pub souls: u32,
    pub quota: u32,
    pub armory_tier: u32,
}

impl GreedState {
    pub fn new(quota: u32) -> Self {
        Self {
            souls: 0,
            quota,
            armory_tier: 1,
        }
    }

    pub fn kill(&mut self) {
        self.souls = self.souls.saturating_add(1);
    }

    pub fn pleased(&self) -> bool { self.souls >= self.quota }

    pub fn souls_left(&self) -> u32 { self.quota.saturating_sub(self.souls) }

    pub fn evolve(&mut self, souls_per_tier: u32) {
        let cost = souls_per_tier.max(1);
        while self.souls >= cost {
            self.souls -= cost;
            self.armory_tier = self.armory_tier.saturating_add(1);
        }
    }

    /// The Sword of Greed morphs into a weapon form from the growing Armory.
    pub fn armory_form(&self) -> &'static str {
        match self.armory_tier {
            0 | 1 => "Sword of Greed",
            2 => "Greed Bow",
            3 => "Greed Shield",
            4 => "Greed Armour",
            5 => "Greed Blade",
            _ => "Greed Armory",
        }
    }
}

/// Sloth's slow, heavy-hit build. Speed, Strength and Vitality let a Sloth
/// overcome the slowness and still hit hard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlothState {
    pub speed: f32,
    pub strength: f32,
    pub vitality: f32,
    /// Seconds spent slowed in the current fight.
    pub slowed_secs: f32,
}

impl SlothState {
    pub fn new(speed: f32, strength: f32, vitality: f32) -> Self {
        Self {
            speed,
            strength,
            vitality,
            slowed_secs: 0.0,
        }
    }

    /// Multiplier on action delay. Higher means slower. Speed helps most,
    /// Strength helps a little.
    pub fn action_delay_multiplier(&self) -> f32 {
        (1.45 - 0.06 * self.speed.max(0.0) - 0.03 * self.strength.max(0.0)).max(0.35)
    }

    /// Heavy hit multiplier grows with Strength, Vitality and time slowed.
    pub fn heavy_hit_multiplier(&self) -> f32 {
        (1.35 + 0.06 * self.strength.max(0.0)
            + 0.04 * self.vitality.max(0.0)
            + 0.01 * self.slowed_secs.max(0.0).min(30.0))
        .min(4.0)
    }

    pub fn tick_slowed(&mut self, seconds: f32) {
        self.slowed_secs = (self.slowed_secs + seconds.max(0.0)).min(30.0);
    }
}

/// Checks that every sin and god class has a playable definition loaded.
pub fn all_classes_valid() -> bool {
    all_path_defs().iter().all(|def| {
        if def.category == crate::class_path::ClassCategory::Sin {
            is_sin_class(&def.id)
                && !def.resource.is_empty()
                && !def.cost.is_empty()
                && !def.evolution.is_empty()
                && !def.fantasy.is_empty()
        } else if def.category == crate::class_path::ClassCategory::God {
            is_god_class(&def.id) && !def.blessing.is_empty() && !def.cost.is_empty()
        } else {
            true
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_race_and_origin_has_gains_and_losses() {
        let races = crate::race::all_race_defs();
        assert_eq!(races.len(), 6);
        for race in races {
            let raw = StatBlock::from_race(race.modifiers);
            assert!(raw.has_gain(), "{} needs a positive modifier", race.id);
            assert!(raw.has_loss(), "{} needs a negative modifier", race.id);
            let totals = compute_totals(
                &race.id,
                BLACKSMITH,
                "warrior",
                "the_forge",
                "dawnfather",
                None,
                None,
            )
            .expect("totals");
            assert!(totals.gains.iter().any(|g| g.starts_with("Race:")));
            assert!(totals.losses.iter().any(|g| g.starts_with("Race:")));
            assert!(totals.max_health() > 0.0);
        }
        assert_eq!(ORIGINS.len(), 7);
        for origin in ORIGINS {
            assert!(origin.modifiers.has_gain(), "{} needs a power", origin.id);
            assert!(origin.modifiers.has_loss(), "{} needs a drawback", origin.id);
            let totals = compute_totals(
                "human",
                origin.id,
                "mage",
                "the_sage",
                "last_ember",
                None,
                None,
            )
            .expect("totals");
            assert!(totals.gains.iter().any(|g| g.starts_with("Origin:")));
            assert!(totals.losses.iter().any(|g| g.starts_with("Origin:")));
            assert!(origin.power_name.len() > 3);
            assert!(origin.drawback_name.len() > 3);
        }
    }

    #[test]
    fn stat_totals_add_race_origin_class_signs_and_flaws() {
        let race = race_def("orc").expect("orc");
        let origin = origin_def(BLACKSMITH).expect("blacksmith");
        let path = ClassPath::new("warrior");
        let totals = compute_totals(
            "orc",
            BLACKSMITH,
            "warrior",
            "the_wolf",
            "stormbringer",
            Some("fragile"),
            Some(&path),
        )
        .expect("totals");
        let expected = StatBlock::from_passive(race.stat_modifiers())
            .add(origin.modifiers)
            .add(StatBlock::from_passive(path.passive_modifiers()))
            .add(birth_sign_def("the_wolf").unwrap().modifiers)
            .add(patron_god_def("stormbringer").unwrap().modifiers)
            .add(flaw_def("fragile").unwrap().modifiers);
        assert!((totals.total.health - expected.health).abs() < 0.0001);
        assert!((totals.total.defence - expected.defence).abs() < 0.0001);
        assert!((totals.max_health() - 100.0 * (1.0 + expected.health)).abs() < 0.01);
        assert!((totals.attack_damage() - 100.0 * (1.0 + expected.damage)).abs() < 0.01);
        assert_eq!(totals.gains.len() + totals.losses.len() > 4, true);
    }

    #[test]
    fn every_class_loads_with_base_sin_and_god_rules() {
        assert!(all_classes_valid());
        let classes = all_path_defs();
        assert!(classes.len() >= 13);
        for id in ["warrior", "ranger", "rogue", "mage"] {
            let def = path_def(id).expect("base class");
            assert_eq!(def.category, crate::class_path::ClassCategory::Base);
            assert_eq!(def.active_skills().count(), 12, "{id} needs 12 actives");
            assert_eq!(def.passive_skills().count(), 3, "{id} needs 3 passives");
            assert_eq!(def.branch_count(), 3, "{id} needs a three-branch tree");
        }
        for id in SIN_CLASS_IDS {
            let def = path_def(id).expect("sin class");
            assert_eq!(def.category, crate::class_path::ClassCategory::Sin);
            assert!(is_sin_class(id));
            assert!(!is_god_class(id));
            assert!(!def.resource.is_empty());
            assert!(!def.cost.is_empty());
            assert!(!def.evolution.is_empty());
            assert!(def.first_active().is_some());
        }
        for id in GOD_CLASS_IDS {
            let def = path_def(id).expect("god class");
            assert_eq!(def.category, crate::class_path::ClassCategory::God);
            assert!(is_god_class(id));
            assert!(!def.blessing.is_empty());
            assert!(!def.cost.is_empty());
            assert!(def.first_active().is_some());
        }
    }

    #[test]
    fn skill_tree_ranks_spend_points_and_survive_save() {
        let def = path_def("warrior").unwrap();
        let mut path = ClassPath::new("warrior");
        assert_eq!(path.points, crate::class_path::STARTER_POINTS);
        assert_eq!(path.rank("cleave"), 1);
        // Cleave is already unlocked at rank 1 from the starter kit.
        assert_eq!(path.spent_points, 0);
        // Unlock the second rank of Cleave.
        let rank = path.unlock_skill(def, "cleave").expect("unlock");
        assert_eq!(rank, 2);
        assert_eq!(path.spent_points, 1);
        assert_eq!(path.rank("cleave"), 2);
        // Shield Bash requires Cleave, which is unlocked.
        let rank = path.unlock_skill(def, "shield_bash").expect("unlock branch");
        assert_eq!(rank, 1);
        assert_eq!(path.spent_points, 2);
        assert!(path.slots.iter().any(|slot| slot.as_deref() == Some("shield_bash")));
        // A tier 2 skill needs its tier 1 prerequisite first.
        assert!(path.unlock_skill(def, "bulwark").is_err());
        let json = serde_json::to_string(&path).unwrap();
        let loaded: ClassPath = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.rank("cleave"), 2);
        assert_eq!(loaded.spent_points, 2);
        assert_eq!(loaded.path_id(), Some("warrior"));
    }

    #[test]
    fn sin_rules_bind_or_banish_but_never_destroy() {
        assert!(!SIN_CAN_BE_DESTROYED);
        assert_eq!(resolve_sin("demigod", "wrath", false), Some(SinResolution::Bound));
        assert_eq!(resolve_sin("blessed", "greed", false), Some(SinResolution::Bound));
        assert_eq!(resolve_sin("warrior", "wrath", true), Some(SinResolution::Banished));
        assert_eq!(resolve_sin("warrior", "wrath", false), None);
        for sin in SIN_CLASS_IDS {
            assert!(is_sin_class(sin));
        }
        for god in GOD_CLASS_IDS {
            assert!(is_god_class(god));
        }
    }

    #[test]
    fn wrath_hunger_bar_phantom_rules() {
        let mut wrath = WrathState::new(2);
        assert!(wrath.start_phantom());
        assert_eq!(wrath.lives, 1);
        assert!(wrath.phantom);
        // Above 30% Hunger: real damage is blocked and damage drains Hunger.
        let hit = wrath.take_damage(20.0, 0.5);
        assert!(hit.drained_hunger);
        assert!(!hit.normal_damage);
        assert!(!hit.phantom_ended);
        assert!((wrath.hunger - 90.0).abs() < 0.001);
        // Eating refills the bar.
        wrath.eat(5.0);
        assert!((wrath.hunger - 95.0).abs() < 0.001);
        // Drop below 30%: normal damage applies again while the phantom lives.
        let hit = wrath.take_damage(75.0, 0.0);
        assert!(hit.drained_hunger);
        assert!(hit.normal_damage);
        assert!(!hit.phantom_ended);
        assert!(wrath.phantom);
        assert!(wrath.hunger <= WrathState::PHANTOM_THRESHOLD);
        // Hunger reaches zero: phantom ends and one life was already used.
        let hit = wrath.take_damage(100.0, 0.0);
        assert!(hit.phantom_ended);
        assert!(!wrath.phantom);
        assert_eq!(wrath.lives, 1);
        // The last life can return once more, then no more phantom returns.
        assert!(wrath.start_phantom());
        let hit = wrath.take_damage(100.0, 0.0);
        assert!(hit.phantom_ended);
        assert!(!wrath.start_phantom());
        // Rage builds in a long fight and raises damage.
        wrath.gain_rage(50.0);
        assert!((wrath.damage_multiplier() - 1.5).abs() < 0.001);
    }

    #[test]
    fn greed_souls_and_morphing_armory() {
        let mut greed = GreedState::new(3);
        assert!(!greed.pleased());
        assert_eq!(greed.armory_form(), "Sword of Greed");
        greed.kill();
        greed.kill();
        assert_eq!(greed.souls_left(), 1);
        greed.kill();
        assert!(greed.pleased());
        greed.evolve(3);
        assert_eq!(greed.armory_tier, 2);
        assert_eq!(greed.armory_form(), "Greed Bow");
        greed.kill();
        greed.kill();
        greed.kill();
        greed.evolve(3);
        assert_eq!(greed.armory_tier, 3);
        assert_eq!(greed.armory_form(), "Greed Shield");
    }

    #[test]
    fn sloth_slow_heavy_hits_scale_with_speed_strength_vitality() {
        let weak = SlothState::new(0.0, 0.0, 0.0);
        let built = SlothState::new(8.0, 8.0, 8.0);
        assert!(built.action_delay_multiplier() < weak.action_delay_multiplier());
        assert!(built.action_delay_multiplier() >= 0.35);
        assert!(built.heavy_hit_multiplier() > weak.heavy_hit_multiplier());
        let mut slow_fight = weak;
        slow_fight.tick_slowed(10.0);
        assert!(slow_fight.heavy_hit_multiplier() > weak.heavy_hit_multiplier());
        // Pure Speed fixes the slowness but not the hit weight.
        let speed_only = SlothState::new(8.0, 0.0, 0.0);
        assert!(speed_only.action_delay_multiplier() < weak.action_delay_multiplier());
        assert!((speed_only.heavy_hit_multiplier() - weak.heavy_hit_multiplier()).abs() < 0.001);
    }

    #[test]
    fn creation_choices_and_flaw_points_save_and_reload() {
        let creation = CharacterCreation::new(BLACKSMITH, "the_forge", "warden", Some("fragile".into()));
        assert!(creation.is_valid());
        assert_eq!(creation.extra_class_points(), 2);
        assert_eq!(creation.origin().unwrap().id, BLACKSMITH);
        assert_eq!(creation.birth_sign().unwrap().id, "the_forge");
        assert_eq!(creation.patron_god().unwrap().blessing_name, "Bulwark Oath");
        let json = serde_json::to_string(&creation).unwrap();
        let loaded: CharacterCreation = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded, creation);
        assert!(CharacterCreation::new("missing", "the_forge", "warden", None).extra_class_points() == 0);
        assert!(!CharacterCreation::new("missing", "the_forge", "warden", None).is_valid());
        assert_eq!(birth_sign_def("the_wolf").unwrap().id, "the_wolf");
    }
}
