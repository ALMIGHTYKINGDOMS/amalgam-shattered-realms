//! Mythic beasts of the overworld: data rows plus pure rules.
//!
//! The beasts use the existing mob, loot, boss and overworld art systems. This
//! module is the shared row table for spawn rarity, drop ownership, audio
//! triggers, lair layout and the special combat rules of each beast:
//!
//! - drake: lowland dragon with fire breath.
//! - wyrm: mountain dragon that flies and breathes cold fire.
//! - elder dragon: rare dragon that sleeps on a hoard in its own lair.
//! - bridge troll: slow, strong, regenerates, throws rocks and is weak to fire.
//! - griffin: peak hunter that dives at players and can be tamed late game.
//! - swamp hydra: three-headed swamp boss; heads regrow unless the wound burns.
//! - ember phoenix: rare desert and volcanic bird that rises once when killed.
//! - ancient titan: very rare roaming world boss, hostile inside its land.

use vek::Vec3;

/// Sound family names used by the overworld mob audio manifest and `sfx.ron`.
/// Each family has its own idle, attack, hurt and death clips.
pub const SOUND_FAMILY_DRAGON: &str = "dragon";
pub const SOUND_FAMILY_WYRM: &str = "wyrm";
pub const SOUND_FAMILY_ELDER_DRAGON: &str = "elder_dragon";
pub const SOUND_FAMILY_TROLL: &str = "troll";
pub const SOUND_FAMILY_GRIFFIN: &str = "griffin";
pub const SOUND_FAMILY_HYDRA: &str = "hydra";
pub const SOUND_FAMILY_PHOENIX: &str = "phoenix";
pub const SOUND_FAMILY_TITAN: &str = "titan";

/// Damage elements that interact with mythic beast rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageElement {
    Fire,
    Frost,
    Physical,
    Poison,
}

/// A breath weapon used by dragons and the hydra.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BreathDef {
    pub element: DamageElement,
    pub range: f32,
    pub cone_deg: f32,
    pub damage: f32,
    pub cooldown_secs: f32,
    pub burns: bool,
}

/// One feature of a beast lair. The lair builder places these at offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LairFeatureKind {
    Bones,
    GoldPile,
    SleepingDragon,
    HoardChest,
    StoneWall,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LairFeature {
    pub kind: LairFeatureKind,
    pub offset: [i32; 3],
    pub count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LairKind {
    DragonLair,
    TrollBridge,
    MountainNest,
    SwampDen,
    TitanTerritory,
}

/// One beast row. Everything the server, world, client audio and tests need is
/// declared here so no parallel system is needed.
#[derive(Clone, Copy, Debug)]
pub struct MythicBeastDef {
    pub id: &'static str,
    pub name: &'static str,
    /// Entity asset path under `common.entity.*`.
    pub entity_config: &'static str,
    /// Loot table asset path under `common.loot_tables.*`.
    pub loot_table: &'static str,
    /// Main biome name shown to players.
    pub biome: &'static str,
    /// Wildlife spawn set files (repo paths) that include this beast.
    pub spawn_sets: &'static [&'static str],
    /// Spawn weight inside its pack. 1 is the rarest normal weight.
    pub spawn_weight: u32,
    /// Chance per minute roll in `[0, 1)` for a rare spawn.
    pub rare_chance_per_minute: f32,
    /// Own drop table items that prove the drop table belongs to this beast.
    pub signature_drops: &'static [&'static str],
    /// Sound family with own 3D clips.
    pub sound_family: &'static str,
    pub lair: Option<LairKind>,
    pub lair_features: &'static [LairFeature],
    pub flies: bool,
    pub has_breath: Option<BreathDef>,
    /// Health restored per second. Zero means no regeneration.
    pub regen_per_sec: f32,
    /// Damage multiplier taken from fire. 1.0 is neutral.
    pub fire_damage_multiplier: f32,
    pub throws_rocks: bool,
    pub tameable_mount: bool,
    pub hydra_heads: u8,
    pub rises_once: bool,
    pub has_fire_trail: bool,
    /// Radius of the land the beast defends. Zero means always aggressive.
    pub territory_radius: f32,
    /// Movement speed multiplier against a normal wild animal.
    pub speed_multiplier: f32,
}

const NO_LAIR: &[LairFeature] = &[];

const DRAGON_LAIR: &[LairFeature] = &[
    LairFeature {
        kind: LairFeatureKind::StoneWall,
        offset: [0, 0, 0],
        count: 24,
    },
    LairFeature {
        kind: LairFeatureKind::Bones,
        offset: [-4, 2, 0],
        count: 14,
    },
    LairFeature {
        kind: LairFeatureKind::GoldPile,
        offset: [3, -2, 0],
        count: 9,
    },
    LairFeature {
        kind: LairFeatureKind::HoardChest,
        offset: [5, -4, 0],
        count: 2,
    },
    LairFeature {
        kind: LairFeatureKind::SleepingDragon,
        offset: [0, -3, 0],
        count: 1,
    },
];

const BRIDGE_LAIR: &[LairFeature] = &[
    LairFeature {
        kind: LairFeatureKind::Bones,
        offset: [0, 0, 0],
        count: 6,
    },
    LairFeature {
        kind: LairFeatureKind::StoneWall,
        offset: [2, 0, 0],
        count: 6,
    },
];

const NEST_LAIR: &[LairFeature] = &[
    LairFeature {
        kind: LairFeatureKind::Bones,
        offset: [0, 0, 0],
        count: 5,
    },
    LairFeature {
        kind: LairFeatureKind::HoardChest,
        offset: [2, 1, 0],
        count: 1,
    },
];

const SWAMP_DEN: &[LairFeature] = &[
    LairFeature {
        kind: LairFeatureKind::Bones,
        offset: [0, 0, 0],
        count: 8,
    },
    LairFeature {
        kind: LairFeatureKind::GoldPile,
        offset: [-2, 1, 0],
        count: 3,
    },
];

const TITAN_LAND: &[LairFeature] = &[
    LairFeature {
        kind: LairFeatureKind::StoneWall,
        offset: [0, 0, 0],
        count: 12,
    },
    LairFeature {
        kind: LairFeatureKind::Bones,
        offset: [4, 3, 0],
        count: 10,
    },
];

const DRAGON_BREATH: BreathDef = BreathDef {
    element: DamageElement::Fire,
    range: 14.0,
    cone_deg: 45.0,
    damage: 18.0,
    cooldown_secs: 4.0,
    burns: true,
};

const WYRM_BREATH: BreathDef = BreathDef {
    element: DamageElement::Frost,
    range: 16.0,
    cone_deg: 40.0,
    damage: 24.0,
    cooldown_secs: 4.5,
    burns: false,
};

const ELDER_BREATH: BreathDef = BreathDef {
    element: DamageElement::Fire,
    range: 22.0,
    cone_deg: 55.0,
    damage: 38.0,
    cooldown_secs: 5.0,
    burns: true,
};

const HYDRA_BREATH: BreathDef = BreathDef {
    element: DamageElement::Poison,
    range: 12.0,
    cone_deg: 60.0,
    damage: 16.0,
    cooldown_secs: 3.5,
    burns: false,
};

const PHOENIX_BREATH: BreathDef = BreathDef {
    element: DamageElement::Fire,
    range: 12.0,
    cone_deg: 35.0,
    damage: 20.0,
    cooldown_secs: 3.0,
    burns: true,
};

/// All mythic beasts of the overworld.
pub const MYTHIC_BEASTS: &[MythicBeastDef] = &[
    MythicBeastDef {
        id: "drake",
        name: "Drake",
        entity_config: "common.entity.wild.aggressive.drake",
        loot_table: "common.loot_tables.creature.overworld.drake",
        biome: "lowlands",
        spawn_sets: &["assets/world/wildlife/spawn/temperate/plains.ron"],
        spawn_weight: 1,
        rare_chance_per_minute: 0.06,
        signature_drops: &["common.items.crafting_ing.hide.drake_scale"],
        sound_family: SOUND_FAMILY_DRAGON,
        lair: None,
        lair_features: NO_LAIR,
        flies: false,
        has_breath: Some(DRAGON_BREATH),
        regen_per_sec: 0.0,
        fire_damage_multiplier: 0.5,
        throws_rocks: false,
        tameable_mount: false,
        hydra_heads: 0,
        rises_once: false,
        has_fire_trail: false,
        territory_radius: 0.0,
        speed_multiplier: 1.0,
    },
    MythicBeastDef {
        id: "wyrm",
        name: "Wyrm",
        entity_config: "common.entity.wild.aggressive.wyrm",
        loot_table: "common.loot_tables.creature.overworld.wyrm",
        biome: "mountains",
        spawn_sets: &["assets/world/wildlife/spawn/tundra/rock.ron"],
        spawn_weight: 1,
        rare_chance_per_minute: 0.03,
        signature_drops: &["common.items.crafting_ing.hide.wyrm_scale"],
        sound_family: SOUND_FAMILY_WYRM,
        lair: None,
        lair_features: NO_LAIR,
        flies: true,
        has_breath: Some(WYRM_BREATH),
        regen_per_sec: 0.0,
        fire_damage_multiplier: 1.0,
        throws_rocks: false,
        tameable_mount: false,
        hydra_heads: 0,
        rises_once: false,
        has_fire_trail: false,
        territory_radius: 0.0,
        speed_multiplier: 1.2,
    },
    MythicBeastDef {
        id: "elder_dragon",
        name: "Elder Dragon",
        entity_config: "common.entity.wild.aggressive.elder_dragon",
        loot_table: "common.loot_tables.creature.overworld.elder_dragon",
        biome: "rare lair",
        spawn_sets: &["assets/world/wildlife/spawn/temperate/rare.ron"],
        spawn_weight: 1,
        rare_chance_per_minute: 0.008,
        signature_drops: &["common.items.crafting_ing.hide.elder_dragon_scale"],
        sound_family: SOUND_FAMILY_ELDER_DRAGON,
        lair: Some(LairKind::DragonLair),
        lair_features: DRAGON_LAIR,
        flies: true,
        has_breath: Some(ELDER_BREATH),
        regen_per_sec: 0.0,
        fire_damage_multiplier: 0.25,
        throws_rocks: false,
        tameable_mount: false,
        hydra_heads: 0,
        rises_once: false,
        has_fire_trail: false,
        territory_radius: 0.0,
        speed_multiplier: 1.1,
    },
    MythicBeastDef {
        id: "bridge_troll",
        name: "Bridge Troll",
        entity_config: "common.entity.wild.aggressive.bridge_troll",
        loot_table: "common.loot_tables.creature.overworld.bridge_troll",
        biome: "bridges and caves",
        // Bridge trolls spawn on bridge plots and in cave layers, not in the
        // open overworld spawn sets.
        spawn_sets: &[],
        spawn_weight: 1,
        rare_chance_per_minute: 0.05,
        signature_drops: &["common.items.crafting_ing.animal_misc.troll_heart"],
        sound_family: SOUND_FAMILY_TROLL,
        lair: Some(LairKind::TrollBridge),
        lair_features: BRIDGE_LAIR,
        flies: false,
        has_breath: None,
        regen_per_sec: 4.0,
        fire_damage_multiplier: 2.0,
        throws_rocks: true,
        tameable_mount: false,
        hydra_heads: 0,
        rises_once: false,
        has_fire_trail: false,
        territory_radius: 0.0,
        speed_multiplier: 0.65,
    },
    MythicBeastDef {
        id: "griffin",
        name: "Griffin",
        entity_config: "common.entity.wild.aggressive.griffin",
        loot_table: "common.loot_tables.creature.overworld.griffin",
        biome: "high peaks",
        spawn_sets: &[
            "assets/world/wildlife/spawn/tundra/rock.ron",
            "assets/world/wildlife/spawn/desert/rock.ron",
        ],
        spawn_weight: 1,
        rare_chance_per_minute: 0.04,
        signature_drops: &[
            "common.items.crafting_ing.animal_misc.griffin_feather",
            "common.items.crafting_ing.animal_misc.griffin_talon",
        ],
        sound_family: SOUND_FAMILY_GRIFFIN,
        lair: Some(LairKind::MountainNest),
        lair_features: NEST_LAIR,
        flies: true,
        has_breath: None,
        regen_per_sec: 0.0,
        fire_damage_multiplier: 1.0,
        throws_rocks: false,
        tameable_mount: true,
        hydra_heads: 0,
        rises_once: false,
        has_fire_trail: false,
        territory_radius: 0.0,
        speed_multiplier: 1.35,
    },
    MythicBeastDef {
        id: "swamp_hydra",
        name: "Swamp Hydra",
        entity_config: "common.entity.wild.aggressive.swamp_hydra",
        loot_table: "common.loot_tables.creature.overworld.swamp_hydra",
        biome: "swamp",
        spawn_sets: &["assets/world/wildlife/spawn/tropical/river.ron"],
        spawn_weight: 1,
        rare_chance_per_minute: 0.02,
        signature_drops: &[
            "common.items.crafting_ing.animal_misc.hydra_venom",
            "common.items.crafting_ing.animal_misc.hydra_heart",
        ],
        sound_family: SOUND_FAMILY_HYDRA,
        lair: Some(LairKind::SwampDen),
        lair_features: SWAMP_DEN,
        flies: false,
        has_breath: Some(HYDRA_BREATH),
        regen_per_sec: 0.0,
        fire_damage_multiplier: 1.5,
        throws_rocks: false,
        tameable_mount: false,
        hydra_heads: 3,
        rises_once: false,
        has_fire_trail: false,
        territory_radius: 0.0,
        speed_multiplier: 0.9,
    },
    MythicBeastDef {
        id: "ember_phoenix",
        name: "Ember Phoenix",
        entity_config: "common.entity.wild.aggressive.ember_phoenix",
        loot_table: "common.loot_tables.creature.overworld.ember_phoenix",
        biome: "desert and volcanic",
        spawn_sets: &[
            "assets/world/wildlife/spawn/desert/hot.ron",
            "assets/world/wildlife/spawn/desert/wasteland.ron",
        ],
        spawn_weight: 1,
        rare_chance_per_minute: 0.015,
        signature_drops: &[
            "common.items.crafting_ing.animal_misc.phoenix_feather",
            "common.items.crafting_ing.animal_misc.phoenix_ash",
        ],
        sound_family: SOUND_FAMILY_PHOENIX,
        lair: None,
        lair_features: NO_LAIR,
        flies: true,
        has_breath: Some(PHOENIX_BREATH),
        regen_per_sec: 0.0,
        fire_damage_multiplier: 0.0,
        throws_rocks: false,
        tameable_mount: false,
        hydra_heads: 0,
        rises_once: true,
        has_fire_trail: true,
        territory_radius: 0.0,
        speed_multiplier: 1.4,
    },
    MythicBeastDef {
        id: "ancient_titan",
        name: "Ancient Titan",
        entity_config: "common.entity.wild.aggressive.ancient_titan",
        loot_table: "common.loot_tables.creature.overworld.ancient_titan",
        biome: "roaming world boss",
        spawn_sets: &[
            "assets/world/wildlife/spawn/temperate/rare.ron",
            "assets/world/wildlife/spawn/desert/wasteland.ron",
        ],
        spawn_weight: 1,
        rare_chance_per_minute: 0.005,
        signature_drops: &["common.items.crafting_ing.animal_misc.titan_core"],
        sound_family: SOUND_FAMILY_TITAN,
        lair: Some(LairKind::TitanTerritory),
        lair_features: TITAN_LAND,
        flies: false,
        has_breath: None,
        regen_per_sec: 0.0,
        fire_damage_multiplier: 0.5,
        throws_rocks: true,
        tameable_mount: false,
        hydra_heads: 0,
        rises_once: false,
        has_fire_trail: false,
        territory_radius: 48.0,
        speed_multiplier: 0.8,
    },
];

pub fn mythic_beast(id: &str) -> Option<&'static MythicBeastDef> {
    MYTHIC_BEASTS.iter().find(|beast| beast.id == id)
}

pub fn mythic_beast_for_entity(entity_config: &str) -> Option<&'static MythicBeastDef> {
    MYTHIC_BEASTS
        .iter()
        .find(|beast| beast.entity_config == entity_config)
}

// ---------------------------------------------------------------------------
// Rare spawn rules, tracks and distant roars
// ---------------------------------------------------------------------------

/// A clue that leads the player to a rare beast before they see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncounterCueKind {
    /// Footprints or claw marks on the ground near the player.
    Tracks,
    /// A roar from far away, in the direction of the beast.
    DistantRoar,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EncounterCue {
    pub kind: EncounterCueKind,
    /// Seconds after the encounter starts when this cue plays.
    pub delay_secs: f32,
    /// Distance from the player in blocks.
    pub distance: f32,
    /// Loudness of the cue at its source, 0 to 1.
    pub volume: f32,
}

/// Cue order for a rare encounter: tracks first near the player, then a far
/// roar, then a closer roar. The player hears the beast before seeing it.
pub const RARE_ENCOUNTER_CUES: &[EncounterCue] = &[
    EncounterCue {
        kind: EncounterCueKind::Tracks,
        delay_secs: 0.0,
        distance: 8.0,
        volume: 1.0,
    },
    EncounterCue {
        kind: EncounterCueKind::DistantRoar,
        delay_secs: 6.0,
        distance: 70.0,
        volume: 0.9,
    },
    EncounterCue {
        kind: EncounterCueKind::DistantRoar,
        delay_secs: 18.0,
        distance: 40.0,
        volume: 1.0,
    },
];

/// True when a minute roll in `[0, 1)` starts a rare spawn of this beast.
pub fn roll_rare_spawn(def: &MythicBeastDef, roll: f32) -> bool {
    (0.0..1.0).contains(&roll) && roll < def.rare_chance_per_minute
}

/// Tracks always point to the beast twice in a row before it becomes visible.
pub fn tracks_lead_to_beast(track_count: u8) -> bool { track_count >= 2 }

/// Roars are heard at a distance, never only at melee range.
pub fn roar_is_distant(cue: &EncounterCue) -> bool {
    cue.kind == EncounterCueKind::DistantRoar && cue.distance >= 32.0
}

/// Position of a cue relative to the player, toward the beast at `bearing`.
pub fn cue_position(player_pos: Vec3<f32>, bearing: Vec3<f32>, cue: &EncounterCue) -> Vec3<f32> {
    let dir = if bearing.magnitude_squared() > 1.0e-6 {
        bearing.normalized()
    } else {
        Vec3::unit_x()
    };
    player_pos + dir * cue.distance
}

// ---------------------------------------------------------------------------
// Combat rules
// ---------------------------------------------------------------------------

/// Fire damage multiplier against this beast. Trolls take double fire damage.
pub fn damage_taken_multiplier(def: &MythicBeastDef, element: DamageElement) -> f32 {
    match element {
        DamageElement::Fire => def.fire_damage_multiplier,
        DamageElement::Frost | DamageElement::Physical | DamageElement::Poison => 1.0,
    }
}

/// Apply one hit of `element` to `amount` damage and return the final damage.
pub fn apply_incoming_damage(def: &MythicBeastDef, element: DamageElement, amount: f32) -> f32 {
    (amount * damage_taken_multiplier(def, element)).max(0.0)
}

/// Fire stops a troll from regenerating for this long after the last hit.
pub const TROLL_FIRE_REGEN_BLOCK_SECS: f32 = 4.0;

/// Regeneration tick. Fire damage blocks the heal while it is fresh.
pub fn tick_regeneration(
    def: &MythicBeastDef,
    health: f32,
    max_health: f32,
    seconds_since_fire_hit: f32,
    dt: f32,
) -> f32 {
    if def.regen_per_sec <= 0.0 || dt <= 0.0 {
        return health.clamp(0.0, max_health);
    }
    if seconds_since_fire_hit < TROLL_FIRE_REGEN_BLOCK_SECS {
        return health.clamp(0.0, max_health);
    }
    (health + def.regen_per_sec * dt).min(max_health)
}

/// How far a troll can throw a rock.
pub const TROLL_ROCK_RANGE: f32 = 22.0;
/// Damage of one thrown troll rock.
pub const TROLL_ROCK_DAMAGE: f32 = 14.0;
/// Cooldown between troll rock throws in seconds.
pub const TROLL_ROCK_COOLDOWN_SECS: f32 = 3.5;

/// True when a troll may start a rock throw at this range.
pub fn troll_can_throw_rock(distance: f32, cooldown_remaining: f32) -> bool {
    distance > 3.0 && distance <= TROLL_ROCK_RANGE && cooldown_remaining <= 0.0
}

/// True when a troll should throw a rock instead of walking to melee.
pub fn troll_prefers_rock(distance: f32) -> bool {
    distance > 4.0 && distance <= TROLL_ROCK_RANGE
}

/// Hydra heads regrow unless the lost head was burned shut.
pub fn hydra_regrows(burned: bool) -> bool { !burned }

/// Heads left after one head is cut. A burned cut is permanent.
pub fn hydra_heads_after_cut(current_heads: u8, burned: bool) -> u8 {
    let cut = current_heads.saturating_sub(1);
    if hydra_regrows(burned) { current_heads } else { cut }
}

/// A hydra with no heads left dies and cannot regrow.
pub fn hydra_is_slain(heads: u8) -> bool { heads == 0 }

/// Phoenixes rise from their own fire one time only.
pub fn phoenix_rises(times_risen: u32) -> bool { times_risen == 0 }

/// Health fraction a risen phoenix comes back with.
pub const PHOENIX_RISE_HEALTH_FRACTION: f32 = 0.5;

/// Phoenix fire trail: damage per second to anything standing in it.
pub const PHOENIX_FIRE_TRAIL_DPS: f32 = 6.0;
/// Radius of the phoenix fire trail in blocks.
pub const PHOENIX_FIRE_TRAIL_RADIUS: f32 = 2.5;

/// True when a titan is hostile. Titans ignore players outside their land.
pub fn titan_is_hostile(def: &MythicBeastDef, distance_from_territory_center: f32) -> bool {
    if def.territory_radius <= 0.0 {
        return true;
    }
    distance_from_territory_center <= def.territory_radius
}

/// Griffins can be tamed only late game, after feeding them.
pub const GRIFFIN_TAME_LEVEL: u16 = 30;
/// Feeding a griffin this many times makes it tameable.
pub const GRIFFIN_FEED_COUNT: u32 = 3;
/// Griffin mount speed multiplier over a horse.
pub const GRIFFIN_MOUNT_SPEED_MULTIPLIER: f32 = 1.6;
/// Griffins can fly over land once tamed.
pub const GRIFFIN_MOUNT_CAN_FLY: bool = true;

pub fn griffin_can_tame(player_level: u16, feed_count: u32) -> bool {
    player_level >= GRIFFIN_TAME_LEVEL && feed_count >= GRIFFIN_FEED_COUNT
}

/// Breath weapon damage after the target's fire or frost resistance.
pub fn breath_damage(def: &MythicBeastDef, distance: f32) -> Option<(f32, BreathDef)> {
    let breath = def.has_breath?;
    if distance > breath.range {
        return None;
    }
    Some((
        apply_incoming_damage(def, breath.element, breath.damage),
        breath,
    ))
}

/// A sleeping elder dragon wakes with a roar when the player enters this range.
pub const DRAGON_WAKE_RANGE: f32 = 10.0;

pub fn dragon_wakes(def: &MythicBeastDef, player_distance: f32, is_asleep: bool) -> bool {
    is_asleep && def.lair == Some(LairKind::DragonLair) && player_distance <= DRAGON_WAKE_RANGE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_beast_row_is_well_formed() {
        for def in MYTHIC_BEASTS {
            assert!(!def.id.is_empty());
            assert!(!def.name.is_empty());
            assert!(def.entity_config.starts_with("common.entity.wild."));
            assert!(def.loot_table.starts_with("common.loot_tables."));
            assert!(
                !def.spawn_sets.is_empty() || def.lair == Some(LairKind::TrollBridge),
                "{} needs a spawn set",
                def.id
            );
            assert!(!def.signature_drops.is_empty(), "{} needs own drops", def.id);
            assert!(!def.sound_family.is_empty());
            assert!(def.fire_damage_multiplier >= 0.0);
        }
        assert_eq!(MYTHIC_BEASTS.len(), 8);
        assert!(mythic_beast("elder_dragon").is_some());
        assert!(mythic_beast("missing").is_none());
    }

    #[test]
    fn dragons_have_breath_and_flight() {
        let drake = mythic_beast("drake").unwrap();
        let wyrm = mythic_beast("wyrm").unwrap();
        let elder = mythic_beast("elder_dragon").unwrap();
        assert!(drake.has_breath.is_some());
        assert!(wyrm.flies && wyrm.has_breath.is_some());
        assert!(elder.flies && elder.has_breath.is_some());
        assert!(breath_damage(drake, drake.has_breath.unwrap().range - 1.0).is_some());
        assert!(breath_damage(drake, drake.has_breath.unwrap().range + 1.0).is_none());
    }

    #[test]
    fn elder_dragon_lair_has_bones_gold_and_a_sleeping_dragon() {
        let elder = mythic_beast("elder_dragon").unwrap();
        assert_eq!(elder.lair, Some(LairKind::DragonLair));
        for kind in [
            LairFeatureKind::Bones,
            LairFeatureKind::GoldPile,
            LairFeatureKind::SleepingDragon,
        ] {
            assert!(
                elder.lair_features.iter().any(|f| f.kind == kind),
                "missing lair feature {kind:?}"
            );
        }
        let sleeping = elder
            .lair_features
            .iter()
            .find(|f| f.kind == LairFeatureKind::SleepingDragon)
            .unwrap();
        assert_eq!(sleeping.count, 1);
        assert!(dragon_wakes(elder, DRAGON_WAKE_RANGE - 1.0, true));
        assert!(!dragon_wakes(elder, DRAGON_WAKE_RANGE + 1.0, true));
    }

    #[test]
    fn troll_rules_slow_strong_fire_and_rocks() {
        let troll = mythic_beast("bridge_troll").unwrap();
        assert!(troll.regen_per_sec > 0.0);
        assert!(troll.throws_rocks);
        assert!(troll.speed_multiplier < 1.0);
        assert!(troll.fire_damage_multiplier > 1.0);
        assert_eq!(apply_incoming_damage(troll, DamageElement::Fire, 10.0), 20.0);
        assert_eq!(apply_incoming_damage(troll, DamageElement::Physical, 10.0), 10.0);
        // Regenerates normally, but not right after fire damage.
        let healed = tick_regeneration(troll, 50.0, 100.0, 10.0, 1.0);
        assert!(healed > 50.0);
        let blocked = tick_regeneration(troll, 50.0, 100.0, 0.5, 1.0);
        assert_eq!(blocked, 50.0);
        assert!(troll_can_throw_rock(10.0, 0.0));
        assert!(!troll_can_throw_rock(10.0, 1.0));
        assert!(!troll_can_throw_rock(TROLL_ROCK_RANGE + 1.0, 0.0));
        assert!(troll_prefers_rock(10.0));
    }

    #[test]
    fn griffin_taming_is_late_game() {
        let griffin = mythic_beast("griffin").unwrap();
        assert!(griffin.tameable_mount);
        assert!(griffin.flies);
        assert!(!griffin_can_tame(1, 100));
        assert!(!griffin_can_tame(GRIFFIN_TAME_LEVEL, 0));
        assert!(griffin_can_tame(GRIFFIN_TAME_LEVEL, GRIFFIN_FEED_COUNT));
        assert!(GRIFFIN_MOUNT_CAN_FLY);
    }

    #[test]
    fn hydra_heads_regrow_unless_burned() {
        let hydra = mythic_beast("swamp_hydra").unwrap();
        assert_eq!(hydra.hydra_heads, 3);
        assert_eq!(hydra_heads_after_cut(3, false), 3);
        assert_eq!(hydra_heads_after_cut(3, true), 2);
        assert_eq!(hydra_heads_after_cut(1, true), 0);
        assert!(hydra_is_slain(0));
        assert!(!hydra_is_slain(1));
        assert!(hydra_regrows(false));
        assert!(!hydra_regrows(true));
    }

    #[test]
    fn phoenix_rises_only_once() {
        let phoenix = mythic_beast("ember_phoenix").unwrap();
        assert!(phoenix.rises_once);
        assert!(phoenix.has_fire_trail);
        assert!(phoenix_rises(0));
        assert!(!phoenix_rises(1));
        assert!(phoenix.fire_damage_multiplier == 0.0);
    }

    #[test]
    fn titan_is_hostile_only_in_its_land() {
        let titan = mythic_beast("ancient_titan").unwrap();
        assert!(titan.territory_radius > 0.0);
        assert!(!titan_is_hostile(titan, titan.territory_radius + 1.0));
        assert!(titan_is_hostile(titan, titan.territory_radius - 1.0));
        let drake = mythic_beast("drake").unwrap();
        assert!(titan_is_hostile(drake, 1000.0));
    }

    #[test]
    fn rare_spawn_cues_show_tracks_then_distant_roars() {
        let elder = mythic_beast("elder_dragon").unwrap();
        let drake = mythic_beast("drake").unwrap();
        assert!(elder.rare_chance_per_minute < drake.rare_chance_per_minute);
        assert!(roll_rare_spawn(elder, 0.0));
        assert!(!roll_rare_spawn(elder, 0.999));
        let first = RARE_ENCOUNTER_CUES[0];
        assert_eq!(first.kind, EncounterCueKind::Tracks);
        let roars: Vec<_> = RARE_ENCOUNTER_CUES
            .iter()
            .filter(|c| c.kind == EncounterCueKind::DistantRoar)
            .collect();
        assert!(!roars.is_empty());
        assert!(roars.iter().all(|c| roar_is_distant(c)));
        assert!(roars[0].delay_secs > first.delay_secs);
        let pos = cue_position(Vec3::zero(), Vec3::unit_x(), &roars[0]);
        assert!(pos.x >= 32.0);
        assert!(tracks_lead_to_beast(2));
        assert!(!tracks_lead_to_beast(1));
    }
}
