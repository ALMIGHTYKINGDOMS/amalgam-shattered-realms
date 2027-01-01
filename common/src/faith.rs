//! Gods, the church, holy light, and sin bindings.
//!
//! This module uses the existing buff, block, item and NPC systems. Each god
//! has a domain, a shrine block, a small blessing buff and a bane debuff.
//! Holy damage comes from relics and burns undead and shadow mobs. A kingdom
//! can dedicate itself to one god and gain a town bonus and changed relations.
//! God and virtue powers can bind or banish a sin for a time, never kill it.

use crate::{
    comp::{
        Buff, BuffData, BuffKind, BuffSource, Buffs,
        buff::DestInfo,
        inventory::item::ItemDefinitionId,
    },
    resources::{Secs, Time},
    terrain::{Block, BlockKind},
};
use serde::{Deserialize, Serialize};
use vek::Rgb;

/// The six gods of the Amalgam pantheon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum God {
    Sun,
    Storm,
    Harvest,
    Death,
    Forge,
    Sea,
}

pub const ALL_GODS: [God; 6] = [
    God::Sun,
    God::Storm,
    God::Harvest,
    God::Death,
    God::Forge,
    God::Sea,
];

impl God {
    pub const ALL: [Self; 6] = ALL_GODS;

    pub fn id(self) -> &'static str {
        match self {
            Self::Sun => "sun",
            Self::Storm => "storm",
            Self::Harvest => "harvest",
            Self::Death => "death",
            Self::Forge => "forge",
            Self::Sea => "sea",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|god| god.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Sun => "Aurel, the Sun",
            Self::Storm => "Tempest, the Storm",
            Self::Harvest => "Gaea, the Harvest",
            Self::Death => "Morrow, the Death",
            Self::Forge => "Kael, the Forge",
            Self::Sea => "Neris, the Sea",
        }
    }

    pub fn domain(self) -> &'static str {
        match self {
            Self::Sun => "Sun",
            Self::Storm => "Storm",
            Self::Harvest => "Harvest",
            Self::Death => "Death",
            Self::Forge => "Forge",
            Self::Sea => "Sea",
        }
    }

    /// The shrine block this god's shrine item places in the world.
    pub fn shrine_block(self) -> Block {
        let (kind, color) = match self {
            Self::Sun => (BlockKind::Rock, (245, 205, 90)),
            Self::Storm => (BlockKind::Rock, (120, 150, 220)),
            Self::Harvest => (BlockKind::Earth, (150, 180, 80)),
            Self::Death => (BlockKind::Rock, (120, 90, 150)),
            Self::Forge => (BlockKind::Rock, (190, 100, 60)),
            Self::Sea => (BlockKind::Rock, (70, 150, 180)),
        };
        Block::new(kind, Rgb::new(color.0, color.1, color.2))
    }

    /// Block item id for this god's shrine. The item places the shrine block.
    pub fn shrine_item_id(self) -> &'static str {
        match self {
            Self::Sun => "common.items.faith.shrine_sun",
            Self::Storm => "common.items.faith.shrine_storm",
            Self::Harvest => "common.items.faith.shrine_harvest",
            Self::Death => "common.items.faith.shrine_death",
            Self::Forge => "common.items.faith.shrine_forge",
            Self::Sea => "common.items.faith.shrine_sea",
        }
    }

    /// Relic item id for this god. Relics are rare holy items.
    pub fn relic_item_id(self) -> &'static str {
        match self {
            Self::Sun => "common.items.faith.relic_sun",
            Self::Storm => "common.items.faith.relic_storm",
            Self::Harvest => "common.items.faith.relic_harvest",
            Self::Death => "common.items.faith.relic_death",
            Self::Forge => "common.items.faith.relic_forge",
            Self::Sea => "common.items.faith.relic_sea",
        }
    }

    /// The small blessing buff given by this god.
    pub fn blessing(self) -> DivineEffect {
        match self {
            Self::Sun => DivineEffect::new(BuffKind::Regeneration, 1.5, 60.0),
            Self::Storm => DivineEffect::new(BuffKind::Hastened, 0.15, 45.0),
            Self::Harvest => DivineEffect::new(BuffKind::Saturation, 2.0, 60.0),
            Self::Death => DivineEffect::new(BuffKind::Lifesteal, 0.12, 45.0),
            Self::Forge => DivineEffect::new(BuffKind::ProtectingWard, 0.25, 60.0),
            Self::Sea => DivineEffect::new(BuffKind::EnergyRegen, 2.0, 60.0),
        }
    }

    /// The bane debuff sent when this god is angered.
    pub fn bane(self) -> DivineEffect {
        match self {
            Self::Sun => DivineEffect::new(BuffKind::Burning, 2.0, 20.0),
            Self::Storm => DivineEffect::new(BuffKind::Winded, 0.6, 30.0),
            Self::Harvest => DivineEffect::new(BuffKind::Poisoned, 4.0, 30.0),
            Self::Death => DivineEffect::new(BuffKind::Cursed, 0.25, 30.0),
            Self::Forge => DivineEffect::new(BuffKind::Heatstroke, 0.5, 30.0),
            Self::Sea => DivineEffect::new(BuffKind::Chilled, 0.5, 30.0),
        }
    }

    /// Rival god. A kingdom dedicated to one loses standing with the rival.
    pub fn rival(self) -> Self {
        match self {
            Self::Sun => Self::Death,
            Self::Death => Self::Sun,
            Self::Storm => Self::Sea,
            Self::Sea => Self::Storm,
            Self::Harvest => Self::Forge,
            Self::Forge => Self::Harvest,
        }
    }

    /// Settlement bonus while a kingdom is dedicated to this god.
    pub fn town_bonus(self) -> PatronBonus {
        match self {
            Self::Sun => PatronBonus {
                farm_yield_percent: 10,
                happiness: 2,
                defense_percent: 0,
                trade_percent: 0,
            },
            Self::Storm => PatronBonus {
                farm_yield_percent: 0,
                happiness: 0,
                defense_percent: 5,
                trade_percent: 10,
            },
            Self::Harvest => PatronBonus {
                farm_yield_percent: 20,
                happiness: 3,
                defense_percent: 0,
                trade_percent: 0,
            },
            Self::Death => PatronBonus {
                farm_yield_percent: 0,
                happiness: -1,
                defense_percent: 15,
                trade_percent: 0,
            },
            Self::Forge => PatronBonus {
                farm_yield_percent: 0,
                happiness: 1,
                defense_percent: 10,
                trade_percent: 5,
            },
            Self::Sea => PatronBonus {
                farm_yield_percent: 5,
                happiness: 1,
                defense_percent: 0,
                trade_percent: 15,
            },
        }
    }

    /// How strongly this god's holy light burns undead and shadow mobs.
    pub fn holy_multiplier(self) -> f32 {
        match self {
            Self::Sun => 1.75,
            Self::Death => 1.5,
            _ => 1.35,
        }
    }

    /// The item a temple sells as this god's blessing scroll.
    pub fn blessing_item_id(self) -> &'static str {
        match self {
            Self::Sun => "common.items.faith.blessing_sun",
            Self::Storm => "common.items.faith.blessing_storm",
            Self::Harvest => "common.items.faith.blessing_harvest",
            Self::Death => "common.items.faith.blessing_death",
            Self::Forge => "common.items.faith.blessing_forge",
            Self::Sea => "common.items.faith.blessing_sea",
        }
    }

    /// Temple god at a place, chosen deterministically from its layout and name.
    pub fn for_place(info: &crate::villagers::PlaceInfo) -> Self {
        let seed = (info.center.x as u32).wrapping_mul(73_856_093)
            ^ (info.center.y as u32).wrapping_mul(19_349_663)
            ^ (info.layout as u32).wrapping_mul(0x45d9_f3b)
            ^ info.name.bytes().fold(0u32, |a, b| {
                a.wrapping_mul(31).wrapping_add(b as u32)
            });
        Self::ALL[(seed as usize) % Self::ALL.len()]
    }
}

/// A timed divine buff or debuff that can be applied through the buff system.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DivineEffect {
    pub kind: BuffKind,
    pub strength: f32,
    pub duration_secs: f32,
}

impl DivineEffect {
    pub const fn new(kind: BuffKind, strength: f32, duration_secs: f32) -> Self {
        Self {
            kind,
            strength,
            duration_secs,
        }
    }

    pub fn data(self) -> BuffData {
        BuffData::new(self.strength, Some(Secs(f64::from(self.duration_secs))))
    }

    /// Build a real buff through the existing `Buff::new` path.
    pub fn to_buff(self, now: f64) -> Buff {
        Buff::new(
            self.kind,
            self.data(),
            Vec::new(),
            BuffSource::Block,
            Time(now),
            DestInfo {
                stats: None,
                mass: None,
            },
            None,
            None,
        )
    }

    /// Apply this effect to an entity's existing buff component.
    pub fn apply(self, buffs: &mut Buffs, now: f64) {
        buffs.insert(self.to_buff(now), Time(now));
    }
}

/// The town bonus of a kingdom dedicated to a god.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatronBonus {
    pub farm_yield_percent: u32,
    pub happiness: i32,
    pub defense_percent: u32,
    pub trade_percent: u32,
}

/// Relation change between two kingdoms from their patron gods.
/// Same god raises relations, rival gods lower them, different gods lower
/// them slightly, and a kingdom with no patron is neutral.
pub fn patron_relation_delta(a: Option<God>, b: Option<God>) -> i32 {
    match (a, b) {
        (None, _) | (_, None) => 0,
        (Some(a), Some(b)) if a == b => 20,
        (Some(a), Some(b)) if a.rival() == b => -30,
        (Some(_), Some(_)) => -5,
    }
}

/// A player's vow state for one god.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaithState {
    pub patron: Option<God>,
    pub vow_broken: bool,
    pub anger: u32,
    pub cursed_by: Option<God>,
    pub sin_bindings: Vec<SinBinding>,
}

impl Default for FaithState {
    fn default() -> Self {
        Self {
            patron: None,
            vow_broken: false,
            anger: 0,
            cursed_by: None,
            sin_bindings: Vec::new(),
        }
    }
}

impl FaithState {
    /// Risk that angering a god sends a curse, from 0.0 to 1.0.
    pub fn curse_chance(anger: u32) -> f32 {
        (0.35 + 0.15 * anger as f32).clamp(0.0, 0.95)
    }

    /// Dedicate to a god. This restores the blessing and lifts a curse.
    pub fn dedicate(&mut self, god: God) -> FaithEvent {
        self.patron = Some(god);
        self.vow_broken = false;
        self.cursed_by = None;
        FaithEvent::Blessed { god, effect: god.blessing() }
    }

    /// Break a vow to a god. This removes the blessing. A roll below the
    /// curse chance sends the god's bane as a curse.
    pub fn break_vow(&mut self, god: God, roll: f32) -> Vec<FaithEvent> {
        self.patron = None;
        self.vow_broken = true;
        self.anger = self.anger.saturating_add(1);
        let mut events = vec![FaithEvent::BlessingRemoved { god }];
        if roll < Self::curse_chance(self.anger) {
            self.cursed_by = Some(god);
            events.push(FaithEvent::Cursed { god, effect: god.bane() });
        }
        events
    }

    /// Anger a god (for example by a cruel act or by smashing a shrine).
    pub fn anger_god(&mut self, god: God, roll: f32) -> Vec<FaithEvent> {
        let was_patron = self.patron == Some(god);
        let mut events = Vec::new();
        self.anger = self.anger.saturating_add(1);
        if was_patron {
            self.patron = None;
            self.vow_broken = true;
            events.push(FaithEvent::BlessingRemoved { god });
        }
        if roll < Self::curse_chance(self.anger) {
            self.cursed_by = Some(god);
            events.push(FaithEvent::Cursed { god, effect: god.bane() });
        }
        events
    }

    pub fn active_blessing(&self) -> Option<DivineEffect> {
        self.patron
            .filter(|_| !self.vow_broken)
            .map(God::blessing)
    }

    pub fn active_curse(&self) -> Option<DivineEffect> {
        self.cursed_by.map(God::bane)
    }

    pub fn lift_curse(&mut self) {
        self.cursed_by = None;
        self.anger = 0;
    }

    /// Bind or banish a sin for a time. The sin is never killed.
    pub fn use_power_on_sin(
        &mut self,
        power: DivinePower,
        sin: Sin,
        roll: f32,
        now: f64,
    ) -> SinOutcome {
        let outcome = bind_or_banish_sin(power, sin, roll);
        if let Some(binding) = outcome.binding() {
            self.sin_bindings.retain(|b| !(b.sin == sin && b.until > now));
            self.sin_bindings.push(SinBinding {
                sin,
                power,
                kind: binding.kind,
                turns: binding.turns,
                until: now + f64::from(binding.turns) * 5.0,
            });
        }
        outcome
    }

    /// True while a sin is bound or banished at `now`.
    pub fn sin_is_bound(&self, sin: Sin, now: f64) -> bool {
        self.sin_bindings
            .iter()
            .any(|b| b.sin == sin && b.until > now)
    }
}

/// A result of dedication, vow-breaking or angering a god.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FaithEvent {
    Blessed { god: God, effect: DivineEffect },
    BlessingRemoved { god: God },
    Cursed { god: God, effect: DivineEffect },
}

/// A temple shrine a player built gives its blessing to the whole settlement.
/// One shrine gives the base blessing; more shrines add a little strength.
pub fn settlement_blessing(god: God, shrines: u32) -> Option<DivineEffect> {
    if shrines == 0 {
        return None;
    }
    let scale = (1.0 + 0.1 * (shrines.saturating_sub(1).min(5) as f32)).min(1.5);
    let mut effect = god.blessing();
    effect.strength *= scale;
    Some(effect)
}

// =====================
//      HOLY LIGHT
// =====================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CreatureNature {
    Mortal,
    Undead,
    Shadow,
}

/// Mob ids (existing overworld art ids and entity names) that are undead or
/// shadow creatures. Holy damage burns these harder.
pub const UNDEAD_MOB_IDS: &[&str] = &[
    "dullahan",
    "wendigo",
    "bonerattler",
    "deadwood",
    "vampire",
    "bloodservant",
    "bloodmoon_heiress",
    "strigoi",
    "executioner",
    "harlequin",
    "vampire_bat",
    "bloodmoon_bat",
    "husk",
    "husk_brute",
    "lich",
    "skeleton",
    "zombie",
    "ghost",
    "wraith",
    "spectre",
    "mummy",
];

pub const SHADOW_MOB_IDS: &[&str] = &[
    "cultist",
    "warlock",
    "warlord",
    "mindflayer",
    "beastmaster",
    "hound",
    "turret",
    "the_unmade",
    "unmade_avatar",
    "mire_crone",
    "shade",
    "shadow",
    "void",
];

pub fn classify_mob(id: &str) -> CreatureNature {
    let id = id.to_ascii_lowercase().replace([' ', '-'], "_");
    if UNDEAD_MOB_IDS.iter().any(|needle| id.contains(needle)) {
        CreatureNature::Undead
    } else if SHADOW_MOB_IDS.iter().any(|needle| id.contains(needle)) {
        CreatureNature::Shadow
    } else {
        CreatureNature::Mortal
    }
}

pub fn is_undead_or_shadow(id: &str) -> bool {
    classify_mob(id) != CreatureNature::Mortal
}

/// Base holy damage multiplier against undead and shadow creatures.
pub const HOLY_DAMAGE_MULTIPLIER: f32 = 1.5;

/// Extra damage when a holy relic strikes an undead or shadow mob.
pub fn holy_damage(base: f32, target: CreatureNature) -> f32 {
    match target {
        CreatureNature::Undead | CreatureNature::Shadow => {
            base * HOLY_DAMAGE_MULTIPLIER
        },
        CreatureNature::Mortal => base,
    }
}

/// Holy damage multiplier for a target id when the attacker carries a relic.
/// A relic uses its god's holy multiplier.
pub fn relic_holy_damage_multiplier(attacker_relic: Option<God>, target_id: &str) -> f32 {
    match (attacker_relic, classify_mob(target_id)) {
        (Some(god), CreatureNature::Undead | CreatureNature::Shadow) => god.holy_multiplier(),
        _ => 1.0,
    }
}

/// First equipped relic god in an inventory, if any.
pub fn equipped_relic_god(
    inventory: &crate::comp::Inventory,
) -> Option<God> {
    inventory.equipped_items().find_map(|item| {
        let id = item.item_definition_id();
        let id: &str = match &id {
            ItemDefinitionId::Simple(id) => id.as_ref(),
            ItemDefinitionId::Compound { simple_base, .. } => simple_base.as_ref(),
            ItemDefinitionId::Modular { .. } => return None,
        };
        God::ALL.into_iter().find(|god| god.relic_item_id() == id)
    })
}

/// True if the item id is one of the six holy relics.
pub fn is_holy_relic_id(item_id: &str) -> bool {
    God::ALL.into_iter().any(|god| god.relic_item_id() == item_id)
}

/// Holy healing restores health and is stronger for the faithful.
pub const HOLY_HEAL_BASE: f32 = 12.0;

pub fn holy_healing(base: f32, faithful: bool) -> f32 {
    if faithful { base * 1.5 } else { base }
}

/// Holy water item shared by all temples.
pub const HOLY_WATER_ITEM_ID: &str = "common.items.faith.holy_water";

/// Relic drop table asset id and file path.
pub const RELIC_LOOT_TABLE: &str = "common.loot_tables.faith.relics";
pub const RELIC_LOOT_TABLE_PATH: &str = "assets/common/loot_tables/faith/relics.ron";

/// Weight of each relic in the relic drop table.
pub const RELIC_DROP_WEIGHT: &[(God, f32)] = &[
    (God::Sun, 10.0),
    (God::Storm, 10.0),
    (God::Harvest, 10.0),
    (God::Death, 12.0),
    (God::Forge, 10.0),
    (God::Sea, 10.0),
];

/// Chance that an eligible drop is a relic at all. Relics are rare.
pub const RELIC_DROP_CHANCE: f32 = 0.04;

/// Roll for a relic drop. `roll` is 0.0..1.0. Returns a god's relic when the
/// roll passes the rare chance, then picks from the relic table weights.
pub fn roll_relic_drop(roll: f32, pick: f32) -> Option<God> {
    if roll >= RELIC_DROP_CHANCE {
        return None;
    }
    let total: f32 = RELIC_DROP_WEIGHT.iter().map(|(_, w)| *w).sum();
    let mut point = pick.clamp(0.0, 0.999_999) * total;
    for (god, weight) in RELIC_DROP_WEIGHT {
        if point < *weight {
            return Some(*god);
        }
        point -= *weight;
    }
    RELIC_DROP_WEIGHT.last().map(|(god, _)| *god)
}

// =====================
//        TEMPLE
// =====================

/// The three temple roles in a town or city.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TempleRole {
    Priest,
    Acolyte,
    Paladin,
}

impl TempleRole {
    pub const ALL: [Self; 3] = [Self::Priest, Self::Acolyte, Self::Paladin];

    pub fn id(self) -> &'static str {
        match self {
            Self::Priest => "priest",
            Self::Acolyte => "acolyte",
            Self::Paladin => "paladin",
        }
    }

    pub fn job(self) -> crate::villagers::VillagerJob {
        match self {
            Self::Priest => crate::villagers::VillagerJob::Priest,
            Self::Acolyte => crate::villagers::VillagerJob::Acolyte,
            Self::Paladin => crate::villagers::VillagerJob::Paladin,
        }
    }
}

/// What a temple NPC does at an hour of the day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempleAction {
    Walk,
    Pray,
    SellBlessings,
}

/// Temple NPC action by hour. Morning they walk the town, midday they pray at
/// the temple, afternoon and evening they sell blessings.
pub fn temple_action(hour: f32) -> TempleAction {
    let hour = hour.rem_euclid(24.0);
    if (11.0..14.0).contains(&hour) {
        TempleAction::Pray
    } else if (7.0..11.0).contains(&hour) {
        TempleAction::Walk
    } else if (14.0..20.0).contains(&hour) {
        TempleAction::SellBlessings
    } else {
        TempleAction::Walk
    }
}

/// Blessing items a temple of a god sells.
pub fn temple_blessing_goods(god: God) -> [&'static str; 2] {
    [HOLY_WATER_ITEM_ID, god.blessing_item_id()]
}

// =====================
//     SIN AND VIRTUE
// =====================

/// The seven sin classes of the lore, as enemy archetypes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sin {
    Pride,
    Greed,
    Wrath,
    Envy,
    Lust,
    Gluttony,
    Sloth,
}

pub const ALL_SINS: [Sin; 7] = [
    Sin::Pride,
    Sin::Greed,
    Sin::Wrath,
    Sin::Envy,
    Sin::Lust,
    Sin::Gluttony,
    Sin::Sloth,
];

impl Sin {
    pub const ALL: [Self; 7] = ALL_SINS;

    pub fn id(self) -> &'static str {
        match self {
            Self::Pride => "pride",
            Self::Greed => "greed",
            Self::Wrath => "wrath",
            Self::Envy => "envy",
            Self::Lust => "lust",
            Self::Gluttony => "gluttony",
            Self::Sloth => "sloth",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Pride => "Pride",
            Self::Greed => "Greed",
            Self::Wrath => "Wrath",
            Self::Envy => "Envy",
            Self::Lust => "Lust",
            Self::Gluttony => "Gluttony",
            Self::Sloth => "Sloth",
        }
    }

    /// The virtue that opposes this sin.
    pub fn opposing_virtue(self) -> Virtue {
        match self {
            Self::Pride => Virtue::Humility,
            Self::Greed => Virtue::Charity,
            Self::Wrath => Virtue::Patience,
            Self::Envy => Virtue::Kindness,
            Self::Lust => Virtue::Chastity,
            Self::Gluttony => Virtue::Temperance,
            Self::Sloth => Virtue::Diligence,
        }
    }

    /// The god whose power binds this sin.
    pub fn binding_god(self) -> God {
        match self {
            Self::Pride => God::Sun,
            Self::Greed => God::Forge,
            Self::Wrath => God::Storm,
            Self::Envy => God::Harvest,
            Self::Lust => God::Sea,
            Self::Gluttony => God::Death,
            Self::Sloth => God::Forge,
        }
    }
}

/// The seven virtues that oppose the sins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Virtue {
    Humility,
    Kindness,
    Patience,
    Diligence,
    Charity,
    Chastity,
    Temperance,
}

impl Virtue {
    pub const ALL: [Self; 7] = [
        Self::Humility,
        Self::Kindness,
        Self::Patience,
        Self::Diligence,
        Self::Charity,
        Self::Chastity,
        Self::Temperance,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Humility => "humility",
            Self::Kindness => "kindness",
            Self::Patience => "patience",
            Self::Diligence => "diligence",
            Self::Charity => "charity",
            Self::Chastity => "chastity",
            Self::Temperance => "temperance",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Humility => "Humility",
            Self::Kindness => "Kindness",
            Self::Patience => "Patience",
            Self::Diligence => "Diligence",
            Self::Charity => "Charity",
            Self::Chastity => "Chastity",
            Self::Temperance => "Temperance",
        }
    }
}

/// A god or virtue power used against a sin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DivinePower {
    God(God),
    Virtue(Virtue),
}

impl DivinePower {
    /// A matching god or opposing virtue is stronger against a sin.
    pub fn effectiveness(self, sin: Sin) -> f32 {
        match self {
            DivinePower::God(god) if god == sin.binding_god() => 1.5,
            DivinePower::Virtue(virtue) if virtue == sin.opposing_virtue() => 1.5,
            _ => 1.0,
        }
    }
}

/// Bind or banish a sin for a time. There is deliberately no death outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SinOutcome {
    Bound { turns: u32, power: DivinePower },
    Banished { turns: u32, power: DivinePower },
    Resisted { power: DivinePower },
}

impl SinOutcome {
    pub fn binding(self) -> Option<SinBindResult> {
        match self {
            SinOutcome::Bound { turns, power } => Some(SinBindResult {
                kind: SinBindKind::Bound,
                turns,
                power,
            }),
            SinOutcome::Banished { turns, power } => Some(SinBindResult {
                kind: SinBindKind::Banished,
                turns,
                power,
            }),
            SinOutcome::Resisted { .. } => None,
        }
    }

    /// A sin is never killed by a god or virtue power.
    pub const fn sin_survives(self) -> bool { true }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SinBindKind {
    Bound,
    Banished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SinBindResult {
    pub kind: SinBindKind,
    pub turns: u32,
    pub power: DivinePower,
}

/// Records one active binding or banishment on a player's faith state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SinBinding {
    pub sin: Sin,
    pub power: DivinePower,
    pub kind: SinBindKind,
    pub turns: u32,
    pub until: f64,
}

/// Roll a god or virtue power against a sin. A strong roll binds the sin; a
/// weaker roll banishes it for a shorter time. The sin never dies.
pub fn bind_or_banish_sin(power: DivinePower, sin: Sin, roll: f32) -> SinOutcome {
    let effectiveness = power.effectiveness(sin);
    let quality = (roll.clamp(0.0, 1.0) * effectiveness).clamp(0.0, 1.0);
    if quality < 0.2 {
        SinOutcome::Resisted { power }
    } else if quality >= 0.65 {
        let turns = (2.0 + quality * 4.0).round() as u32;
        SinOutcome::Banished { turns: turns.max(2), power }
    } else {
        let turns = (1.0 + quality * 4.0).round() as u32;
        SinOutcome::Bound { turns: turns.max(1), power }
    }
}
