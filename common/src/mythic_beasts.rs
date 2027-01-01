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

use vek::{Vec2, Vec3};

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
pub const SOUND_FAMILY_REGROWTH_HYDRA: &str = "regrowth_hydra";
pub const SOUND_FAMILY_ASHBORN_PHOENIX: &str = "ashborn_phoenix";
pub const SOUND_FAMILY_EMBERHEART_TITAN: &str = "emberheart_titan";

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
        spawn_sets: &[
            "assets/world/wildlife/spawn/tundra/rock.ron",
            "assets/world/wildlife/spawn/mountains/rock.ron",
        ],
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
        spawn_sets: &[
            "assets/world/wildlife/spawn/temperate/rare.ron",
            "assets/world/wildlife/spawn/mountains/rock.ron",
        ],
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
            "assets/world/wildlife/spawn/mountains/rock.ron",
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
        spawn_sets: &[
            "assets/world/wildlife/spawn/tropical/river.ron",
            "assets/world/wildlife/spawn/swamp/den.ron",
        ],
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
            "assets/world/wildlife/spawn/volcanic/ash.ron",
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
            "assets/world/wildlife/spawn/mountains/rock.ron",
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

/// Meridian Leviathan is an existing sea boss with own art in the overworld
/// manifest. It joins the mythic rules without duplicating art assets.
pub const MERIDIAN_LEVIATHAN: MythicBeastDef = MythicBeastDef {
    id: "meridian_leviathan",
    name: "Meridian Leviathan",
    entity_config: "common.entity.bosses.meridian_leviathan",
    loot_table: "common.loot_tables.bosses.meridian_leviathan",
    biome: "ocean and deep ocean",
    spawn_sets: &[
        "assets/world/wildlife/spawn/temperate/ocean.ron",
        "assets/world/wildlife/spawn/tropical/ocean.ron",
        "assets/world/wildlife/spawn/ocean/deep.ron",
    ],
    spawn_weight: 1,
    rare_chance_per_minute: 0.004,
    signature_drops: &["common.items.boss_drops.realm_shard_tide"],
    sound_family: "giant",
    lair: None,
    lair_features: NO_LAIR,
    flies: false,
    has_breath: None,
    regen_per_sec: 0.0,
    fire_damage_multiplier: 0.5,
    throws_rocks: false,
    tameable_mount: false,
    hydra_heads: 0,
    rises_once: false,
    has_fire_trail: false,
    territory_radius: 0.0,
    speed_multiplier: 1.2,
};

/// The two secret bosses use their own combat rows (not the open-world
/// spawn list) so the server system treats them as mythic combatants.
pub const ASHEN_COLOSSUS: MythicBeastDef = MythicBeastDef {
    id: "ashen_colossus",
    name: "The Ashen Colossus",
    entity_config: "common.entity.bosses.ashen_colossus",
    loot_table: "common.loot_tables.creature.overworld.ashen_colossus",
    biome: "hidden ash arena",
    spawn_sets: &[],
    spawn_weight: 0,
    rare_chance_per_minute: 0.0,
    signature_drops: &["common.items.crafting_ing.animal_misc.crown_of_ash"],
    sound_family: "ashen_colossus",
    lair: None,
    lair_features: NO_LAIR,
    flies: false,
    has_breath: None,
    regen_per_sec: 0.0,
    fire_damage_multiplier: 0.0,
    throws_rocks: true,
    tameable_mount: false,
    hydra_heads: 0,
    rises_once: false,
    has_fire_trail: true,
    territory_radius: 0.0,
    speed_multiplier: 0.9,
};

pub const STARFALL_HERALD: MythicBeastDef = MythicBeastDef {
    id: "starfall_herald",
    name: "The Starfall Herald",
    entity_config: "common.entity.bosses.starfall_herald",
    loot_table: "common.loot_tables.creature.overworld.starfall_herald",
    biome: "hidden starfall arena",
    spawn_sets: &[],
    spawn_weight: 0,
    rare_chance_per_minute: 0.0,
    signature_drops: &["common.items.crafting_ing.animal_misc.starfall_sigil"],
    sound_family: "starfall_herald",
    lair: None,
    lair_features: NO_LAIR,
    flies: true,
    has_breath: None,
    regen_per_sec: 0.0,
    fire_damage_multiplier: 1.0,
    throws_rocks: false,
    tameable_mount: false,
    hydra_heads: 0,
    rises_once: false,
    has_fire_trail: false,
    territory_radius: 0.0,
    speed_multiplier: 1.1,
};

/// Round 7: a five-headed mire hydra whose lost heads regrow weaker until the
/// last head, and an ash phoenix that burns and is reborn from ash once per fight.
pub const REGROWTH_HYDRA: MythicBeastDef = MythicBeastDef {
    id: "regrowth_hydra",
    name: "Regrowth Hydra",
    entity_config: "common.entity.wild.aggressive.regrowth_hydra",
    loot_table: "common.loot_tables.creature.overworld.regrowth_hydra",
    biome: "deep swamp",
    spawn_sets: &[
        "assets/world/wildlife/spawn/swamp/den.ron",
        "assets/world/wildlife/spawn/tropical/river.ron",
    ],
    spawn_weight: 1,
    rare_chance_per_minute: 0.012,
    signature_drops: &[
        "common.items.crafting_ing.animal_misc.regrowth_hydra_gall",
        "common.items.crafting_ing.animal_misc.regrowth_hydra_venom",
    ],
    sound_family: SOUND_FAMILY_REGROWTH_HYDRA,
    lair: Some(LairKind::SwampDen),
    lair_features: SWAMP_DEN,
    flies: false,
    has_breath: Some(HYDRA_BREATH),
    regen_per_sec: 0.0,
    fire_damage_multiplier: 1.5,
    throws_rocks: false,
    tameable_mount: false,
    hydra_heads: 5,
    rises_once: false,
    has_fire_trail: false,
    territory_radius: 0.0,
    speed_multiplier: 1.0,
};

pub const ASHBORN_PHOENIX: MythicBeastDef = MythicBeastDef {
    id: "ashborn_phoenix",
    name: "Ashborn Phoenix",
    entity_config: "common.entity.wild.aggressive.ashborn_phoenix",
    loot_table: "common.loot_tables.creature.overworld.ashborn_phoenix",
    biome: "volcanic ash field",
    spawn_sets: &[
        "assets/world/wildlife/spawn/desert/hot.ron",
        "assets/world/wildlife/spawn/volcanic/ash.ron",
    ],
    spawn_weight: 1,
    rare_chance_per_minute: 0.01,
    signature_drops: &[
        "common.items.crafting_ing.animal_misc.ashborn_phoenix_plume",
        "common.items.crafting_ing.animal_misc.ashborn_phoenix_ash",
    ],
    sound_family: SOUND_FAMILY_ASHBORN_PHOENIX,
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
    speed_multiplier: 1.5,
};

pub fn mythic_beast(id: &str) -> Option<&'static MythicBeastDef> {
    if id == "leviathan" || id == "meridian_leviathan" {
        return Some(&MERIDIAN_LEVIATHAN);
    }
    match id {
        "ashen_colossus" => Some(&ASHEN_COLOSSUS),
        "starfall_herald" => Some(&STARFALL_HERALD),
        "regrowth_hydra" => Some(&REGROWTH_HYDRA),
        "ashborn_phoenix" => Some(&ASHBORN_PHOENIX),
        _ => MYTHIC_BEASTS.iter().find(|beast| beast.id == id),
    }
}

// ---------------------------------------------------------------------------
// Boss combat depth: phases, telegraphs, weakness windows, special moves
// ---------------------------------------------------------------------------

/// Which special move a beast uses in a combat phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackAction {
    GriffinDiveGrab,
    HydraHeadRegrow,
    PhoenixRebirth,
    LeviathanWakeDive,
    TitanGroundSlam,
    DrakeBreath,
    WyrmBreath,
    ElderBreath,
    TrollRockThrow,
    AshenFlameNova,
    StarfallJudgement,
}

/// Step inside one attack cycle. Big hits always come after a telegraph and
/// leave a weakness window before the beast recovers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackStep {
    Telegraph,
    Strike,
    WeaknessWindow,
    Recovery,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhaseDef {
    pub phase: u8,
    /// This phase starts when health fraction falls to this value or lower.
    /// Phase 1 always uses 1.0.
    pub enters_at_fraction: f32,
    pub action: AttackAction,
    pub telegraph_secs: f32,
    pub strike_secs: f32,
    pub weakness_secs: f32,
    pub damage: f32,
    pub radius: f32,
}

/// Sound kinds each mythic beast must own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeastSoundKind {
    Hit,
    Death,
    PhaseChange,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CombatPatternDef {
    pub beast_id: &'static str,
    pub sound_family: &'static str,
    pub phases: &'static [PhaseDef],
}

const GRIFFIN_PHASES: &[PhaseDef] = &[
    PhaseDef {
        phase: 1,
        enters_at_fraction: 1.0,
        action: AttackAction::GriffinDiveGrab,
        telegraph_secs: 0.9,
        strike_secs: 0.35,
        weakness_secs: 1.5,
        damage: 18.0,
        radius: 6.0,
    },
    PhaseDef {
        phase: 2,
        enters_at_fraction: 0.5,
        action: AttackAction::GriffinDiveGrab,
        telegraph_secs: 0.7,
        strike_secs: 0.3,
        weakness_secs: 2.0,
        damage: 26.0,
        radius: 7.0,
    },
];

const HYDRA_PHASES: &[PhaseDef] = &[
    PhaseDef {
        phase: 1,
        enters_at_fraction: 1.0,
        action: AttackAction::HydraHeadRegrow,
        telegraph_secs: 1.0,
        strike_secs: 0.4,
        weakness_secs: 1.8,
        damage: 16.0,
        radius: 8.0,
    },
    PhaseDef {
        phase: 2,
        enters_at_fraction: 0.5,
        action: AttackAction::HydraHeadRegrow,
        telegraph_secs: 0.8,
        strike_secs: 0.4,
        weakness_secs: 2.2,
        damage: 24.0,
        radius: 10.0,
    },
];

const PHOENIX_PHASES: &[PhaseDef] = &[
    PhaseDef {
        phase: 1,
        enters_at_fraction: 1.0,
        action: AttackAction::PhoenixRebirth,
        telegraph_secs: 0.8,
        strike_secs: 0.3,
        weakness_secs: 1.5,
        damage: 20.0,
        radius: 8.0,
    },
    PhaseDef {
        phase: 2,
        enters_at_fraction: 0.35,
        action: AttackAction::PhoenixRebirth,
        telegraph_secs: 0.6,
        strike_secs: 0.3,
        weakness_secs: 2.0,
        damage: 30.0,
        radius: 10.0,
    },
];

const LEVIATHAN_PHASES: &[PhaseDef] = &[
    PhaseDef {
        phase: 1,
        enters_at_fraction: 1.0,
        action: AttackAction::LeviathanWakeDive,
        telegraph_secs: 1.2,
        strike_secs: 0.5,
        weakness_secs: 2.0,
        damage: 24.0,
        radius: 10.0,
    },
    PhaseDef {
        phase: 2,
        enters_at_fraction: 0.5,
        action: AttackAction::LeviathanWakeDive,
        telegraph_secs: 0.9,
        strike_secs: 0.5,
        weakness_secs: 2.5,
        damage: 36.0,
        radius: 13.0,
    },
];

const TITAN_PHASES: &[PhaseDef] = &[
    PhaseDef {
        phase: 1,
        enters_at_fraction: 1.0,
        action: AttackAction::TitanGroundSlam,
        telegraph_secs: 1.3,
        strike_secs: 0.4,
        weakness_secs: 2.5,
        damage: 28.0,
        radius: 9.0,
    },
    PhaseDef {
        phase: 2,
        enters_at_fraction: 0.45,
        action: AttackAction::TitanGroundSlam,
        telegraph_secs: 1.0,
        strike_secs: 0.4,
        weakness_secs: 2.0,
        damage: 40.0,
        radius: 12.0,
    },
];

const DRAKE_PHASES: &[PhaseDef] = &[
    PhaseDef {
        phase: 1,
        enters_at_fraction: 1.0,
        action: AttackAction::DrakeBreath,
        telegraph_secs: 0.9,
        strike_secs: 0.35,
        weakness_secs: 1.5,
        damage: 18.0,
        radius: 10.0,
    },
    PhaseDef {
        phase: 2,
        enters_at_fraction: 0.5,
        action: AttackAction::DrakeBreath,
        telegraph_secs: 0.7,
        strike_secs: 0.35,
        weakness_secs: 2.0,
        damage: 26.0,
        radius: 12.0,
    },
];

const WYRM_PHASES: &[PhaseDef] = &[
    PhaseDef {
        phase: 1,
        enters_at_fraction: 1.0,
        action: AttackAction::WyrmBreath,
        telegraph_secs: 1.0,
        strike_secs: 0.35,
        weakness_secs: 1.6,
        damage: 24.0,
        radius: 10.0,
    },
    PhaseDef {
        phase: 2,
        enters_at_fraction: 0.5,
        action: AttackAction::WyrmBreath,
        telegraph_secs: 0.8,
        strike_secs: 0.35,
        weakness_secs: 2.0,
        damage: 32.0,
        radius: 12.0,
    },
];

const ELDER_PHASES: &[PhaseDef] = &[
    PhaseDef {
        phase: 1,
        enters_at_fraction: 1.0,
        action: AttackAction::ElderBreath,
        telegraph_secs: 1.1,
        strike_secs: 0.4,
        weakness_secs: 1.8,
        damage: 38.0,
        radius: 12.0,
    },
    PhaseDef {
        phase: 2,
        enters_at_fraction: 0.4,
        action: AttackAction::ElderBreath,
        telegraph_secs: 0.8,
        strike_secs: 0.4,
        weakness_secs: 2.4,
        damage: 52.0,
        radius: 15.0,
    },
];

const ASHEN_COLOSSUS_PHASES: &[PhaseDef] = &[
    PhaseDef {
        phase: 1,
        enters_at_fraction: 1.0,
        action: AttackAction::AshenFlameNova,
        telegraph_secs: 1.2,
        strike_secs: 0.4,
        weakness_secs: 2.0,
        damage: 30.0,
        radius: 10.0,
    },
    PhaseDef {
        phase: 2,
        enters_at_fraction: 0.66,
        action: AttackAction::AshenFlameNova,
        telegraph_secs: 1.0,
        strike_secs: 0.4,
        weakness_secs: 2.2,
        damage: 38.0,
        radius: 12.0,
    },
    PhaseDef {
        phase: 3,
        enters_at_fraction: 0.33,
        action: AttackAction::AshenFlameNova,
        telegraph_secs: 0.8,
        strike_secs: 0.35,
        weakness_secs: 2.5,
        damage: 46.0,
        radius: 14.0,
    },
];

const STARFALL_HERALD_PHASES: &[PhaseDef] = &[
    PhaseDef {
        phase: 1,
        enters_at_fraction: 1.0,
        action: AttackAction::StarfallJudgement,
        telegraph_secs: 1.1,
        strike_secs: 0.4,
        weakness_secs: 2.0,
        damage: 32.0,
        radius: 11.0,
    },
    PhaseDef {
        phase: 2,
        enters_at_fraction: 0.66,
        action: AttackAction::StarfallJudgement,
        telegraph_secs: 0.9,
        strike_secs: 0.4,
        weakness_secs: 2.2,
        damage: 40.0,
        radius: 13.0,
    },
    PhaseDef {
        phase: 3,
        enters_at_fraction: 0.33,
        action: AttackAction::StarfallJudgement,
        telegraph_secs: 0.7,
        strike_secs: 0.35,
        weakness_secs: 2.5,
        damage: 48.0,
        radius: 15.0,
    },
];

const TROLL_PHASES: &[PhaseDef] = &[
    PhaseDef {
        phase: 1,
        enters_at_fraction: 1.0,
        action: AttackAction::TrollRockThrow,
        telegraph_secs: 1.2,
        strike_secs: 0.3,
        weakness_secs: 1.5,
        damage: 14.0,
        radius: 8.0,
    },
    PhaseDef {
        phase: 2,
        enters_at_fraction: 0.5,
        action: AttackAction::TrollRockThrow,
        telegraph_secs: 0.9,
        strike_secs: 0.3,
        weakness_secs: 2.0,
        damage: 20.0,
        radius: 10.0,
    },
];

pub const COMBAT_PATTERNS: &[CombatPatternDef] = &[
    CombatPatternDef {
        beast_id: "griffin",
        sound_family: "griffin",
        phases: GRIFFIN_PHASES,
    },
    CombatPatternDef {
        beast_id: "swamp_hydra",
        sound_family: "hydra",
        phases: HYDRA_PHASES,
    },
    CombatPatternDef {
        beast_id: "ember_phoenix",
        sound_family: "phoenix",
        phases: PHOENIX_PHASES,
    },
    CombatPatternDef {
        beast_id: "meridian_leviathan",
        sound_family: "giant",
        phases: LEVIATHAN_PHASES,
    },
    CombatPatternDef {
        beast_id: "ancient_titan",
        sound_family: "titan",
        phases: TITAN_PHASES,
    },
    CombatPatternDef {
        beast_id: "drake",
        sound_family: "dragon",
        phases: DRAKE_PHASES,
    },
    CombatPatternDef {
        beast_id: "wyrm",
        sound_family: "wyrm",
        phases: WYRM_PHASES,
    },
    CombatPatternDef {
        beast_id: "elder_dragon",
        sound_family: "elder_dragon",
        phases: ELDER_PHASES,
    },
    CombatPatternDef {
        beast_id: "bridge_troll",
        sound_family: "troll",
        phases: TROLL_PHASES,
    },
    CombatPatternDef {
        beast_id: "ashen_colossus",
        sound_family: "ashen_colossus",
        phases: ASHEN_COLOSSUS_PHASES,
    },
    CombatPatternDef {
        beast_id: "starfall_herald",
        sound_family: "starfall_herald",
        phases: STARFALL_HERALD_PHASES,
    },
    CombatPatternDef {
        beast_id: "regrowth_hydra",
        sound_family: "regrowth_hydra",
        phases: HYDRA_PHASES,
    },
    CombatPatternDef {
        beast_id: "ashborn_phoenix",
        sound_family: "ashborn_phoenix",
        phases: PHOENIX_PHASES,
    },
];

pub fn combat_pattern(beast_id: &str) -> Option<&'static CombatPatternDef> {
    let id = match beast_id {
        "leviathan" | "meridian_leviathan" => "meridian_leviathan",
        "hydra" | "swamp_hydra" => "swamp_hydra",
        "phoenix" | "ember_phoenix" => "ember_phoenix",
        "titan" | "ancient_titan" => "ancient_titan",
        other => other,
    };
    COMBAT_PATTERNS.iter().find(|p| p.beast_id == id)
}

/// Pick the active phase for a health fraction. A phase with a lower entry
/// threshold always wins once health drops to it.
pub fn phase_for_health(pattern: &CombatPatternDef, health_fraction: f32) -> &'static PhaseDef {
    let health_fraction = health_fraction.clamp(0.0, 1.0);
    pattern
        .phases
        .iter()
        .filter(|p| health_fraction <= p.enters_at_fraction)
        .max_by_key(|p| p.phase)
        .unwrap_or(&pattern.phases[0])
}

/// Position in the attack cycle at `elapsed` seconds after the cycle started.
pub fn attack_step_at(phase: &PhaseDef, elapsed: f32) -> AttackStep {
    let t = elapsed.max(0.0);
    if t < phase.telegraph_secs {
        AttackStep::Telegraph
    } else if t < phase.telegraph_secs + phase.strike_secs {
        AttackStep::Strike
    } else if t < phase.telegraph_secs + phase.strike_secs + phase.weakness_secs {
        AttackStep::WeaknessWindow
    } else {
        AttackStep::Recovery
    }
}

/// Length of one full attack cycle in seconds.
pub const ATTACK_RECOVERY_SECS: f32 = 1.2;

pub fn attack_cycle_secs(phase: &PhaseDef) -> f32 {
    phase.telegraph_secs + phase.strike_secs + phase.weakness_secs + ATTACK_RECOVERY_SECS
}

/// Damage multiplier on the beast while it is in a weakness window.
pub const WEAKNESS_DAMAGE_MULTIPLIER: f32 = 2.0;

pub fn weakness_damage_multiplier(step: AttackStep) -> f32 {
    if step == AttackStep::WeaknessWindow {
        WEAKNESS_DAMAGE_MULTIPLIER
    } else {
        1.0
    }
}

/// Clip id for a beast-owned hit, death or phase-change sound.
pub fn beast_sound_clip(family: &str, kind: BeastSoundKind) -> String {
    let clip = match kind {
        BeastSoundKind::Hit => "hurt_1",
        BeastSoundKind::Death => "death_1",
        BeastSoundKind::PhaseChange => "phase_change_1",
    };
    format!("voxygen.audio.sfx.overworld_mobs.{family}_{clip}")
}

// Special move tuning -------------------------------------------------------

pub const GRIFFIN_DIVE_MIN_RANGE: f32 = 8.0;
pub const GRIFFIN_DIVE_MAX_RANGE: f32 = 26.0;
pub const GRIFFIN_GRAB_SECS: f32 = 2.5;

pub fn griffin_can_dive(distance: f32) -> bool {
    (GRIFFIN_DIVE_MIN_RANGE..=GRIFFIN_DIVE_MAX_RANGE).contains(&distance)
}

/// Velocity for a griffin in the air. It circles its target at a height, then
/// dives straight at the player when `diving` is true.
pub fn griffin_circling_velocity(
    beast_pos: Vec3<f32>,
    target_pos: Vec3<f32>,
    time_secs: f32,
    diving: bool,
) -> Vec3<f32> {
    if diving {
        return target_pos - beast_pos;
    }
    let current_rel = beast_pos - target_pos;
    let radius = 18.0_f32;
    let angle = time_secs * 0.65;
    let desired_rel = Vec3::new(angle.cos() * radius, angle.sin() * radius, 8.0);
    let tangent = Vec3::new(-angle.sin(), angle.cos(), 0.0) * (radius * 0.65);
    let offset = current_rel - desired_rel;
    tangent - offset * 0.35
}

pub const HYDRA_HEAD_REGROW_SECS: f32 = 8.0;
pub const HYDRA_MAX_HEADS: u8 = 3;

/// Heads after a cut and time passing. A burned cut never regrows.
pub fn hydra_heads_tick(heads: u8, burned: bool, seconds_since_cut: f32) -> u8 {
    if !burned && seconds_since_cut >= HYDRA_HEAD_REGROW_SECS {
        (heads + 1).min(HYDRA_MAX_HEADS)
    } else {
        heads
    }
}

/// Health a phoenix returns with from its own ashes, if it still has a rebirth.
pub fn phoenix_rebirth_health(max_health: f32, times_risen: u32, burned: bool) -> Option<f32> {
    if phoenix_rises(times_risen) && !burned {
        Some(max_health * PHOENIX_RISE_HEALTH_FRACTION)
    } else {
        None
    }
}

pub const PHOENIX_ASH_BURN_SECS: f32 = 4.0;
pub const LEVIATHAN_WAKE_RANGE: f32 = 22.0;
pub const LEVIATHAN_DIVE_RANGE: f32 = 14.0;

/// A leviathan sleeps below water and wakes when a player comes close.
pub fn leviathan_wakes(distance: f32, submerged: bool) -> bool {
    submerged && distance <= LEVIATHAN_WAKE_RANGE
}

/// A leviathan dives away once its target leaves or while it recovers.
pub fn leviathan_dives(distance: f32, in_recovery: bool) -> bool {
    in_recovery || distance > LEVIATHAN_WAKE_RANGE + 10.0
}

pub const TITAN_SLAM_KNOCKBACK: f32 = 8.0;
pub const TITAN_STAGGER_SECS: f32 = 3.0;
pub const TITAN_STAGGER_DAMAGE_MULTIPLIER: f32 = 1.5;

/// True when a target is inside the ground slam radius.
pub fn titan_slam_hits(phase: &PhaseDef, distance: f32) -> bool {
    phase.action == AttackAction::TitanGroundSlam && distance <= phase.radius
}

/// Titans take extra damage while staggered after a slam.
pub fn titan_damage_multiplier(staggered: bool) -> f32 {
    if staggered {
        TITAN_STAGGER_DAMAGE_MULTIPLIER
    } else {
        1.0
    }
}

// ---------------------------------------------------------------------------
// Bridge trolls: toll dialogue, den and rare bridge-warden item
// ---------------------------------------------------------------------------

pub const TROLL_TOLL_ITEM: &str = "common.items.mineral.ore.gold";
pub const TROLL_TOLL_AMOUNT: u32 = 3;
pub const TROLL_TOLL_LINE: &str = "Halt. This bridge is mine. Pay three gold ore, or turn back.";
pub const TROLL_PAID_LINE: &str = "Toll paid. Cross in peace, little traveller.";
pub const TROLL_REFUSAL_LINE: &str = "Then I break your bones and keep your purse.";
pub const BRIDGE_WARDEN_ITEM: &str = "common.items.crafting_ing.animal_misc.bridge_warden";
pub const BRIDGE_WARDEN_DROP_CHANCE: f32 = 0.08;
pub const TROLL_DEN_ENTITY: &str = "common.entity.wild.aggressive.bridge_troll";

pub fn troll_toll_can_pay(gold_ore: u32) -> bool { gold_ore >= TROLL_TOLL_AMOUNT }

pub fn troll_toll_dialogue(paid: bool, can_pay: bool) -> &'static str {
    if paid {
        TROLL_PAID_LINE
    } else if can_pay {
        TROLL_TOLL_LINE
    } else {
        TROLL_REFUSAL_LINE
    }
}

// ---------------------------------------------------------------------------
// Dragon lairs: variants, spawns, hoard-only drops
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragonLairVariant {
    Wyrm,
    Drake,
    ElderDragon,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragonLairVariantDef {
    pub variant: DragonLairVariant,
    pub dragons: &'static [&'static str],
    pub biomes: &'static [&'static str],
    pub min_level: u16,
    pub spawn_chance: f32,
    pub entrance_width: u8,
}

pub const DRAGON_LAIR_VARIANTS: &[DragonLairVariantDef] = &[
    DragonLairVariantDef {
        variant: DragonLairVariant::Wyrm,
        dragons: &["common.entity.wild.aggressive.wyrm"],
        biomes: &["mountains", "tundra"],
        min_level: 15,
        spawn_chance: 0.45,
        entrance_width: 3,
    },
    DragonLairVariantDef {
        variant: DragonLairVariant::Drake,
        dragons: &["common.entity.wild.aggressive.drake"],
        biomes: &["badlands", "desert"],
        min_level: 8,
        spawn_chance: 0.55,
        entrance_width: 5,
    },
    DragonLairVariantDef {
        variant: DragonLairVariant::ElderDragon,
        dragons: &["common.entity.wild.aggressive.elder_dragon"],
        biomes: &["mountains", "badlands"],
        min_level: 25,
        spawn_chance: 0.12,
        entrance_width: 3,
    },
];

pub const LAIR_ONLY_ORE: &str = "common.items.mineral.ore.dragonfire";
pub const LAIR_ONLY_EGG: &str = "common.items.crafting_ing.animal_misc.dragon_egg";
pub const LAIR_HOARD_LOOT_TABLE: &str = "common.loot_tables.creature.overworld.dragon_lair_hoard";

pub fn dragon_lair_variant_for(biome: &str) -> DragonLairVariant {
    let biome = biome.to_ascii_lowercase();
    if biome.contains("mount") || biome.contains("tundra") || biome.contains("rock") {
        DragonLairVariant::Wyrm
    } else if biome.contains("bad") || biome.contains("desert") {
        DragonLairVariant::Drake
    } else {
        DragonLairVariant::ElderDragon
    }
}

pub fn dragon_lair_variant_def(variant: DragonLairVariant) -> &'static DragonLairVariantDef {
    DRAGON_LAIR_VARIANTS
        .iter()
        .find(|def| def.variant == variant)
        .unwrap()
}

pub fn dragon_lair_dragon_for(variant: DragonLairVariant) -> &'static str {
    dragon_lair_variant_def(variant).dragons[0]
}

/// A lair spawns its dragon only for a player at or above the variant level.
pub fn dragon_lair_spawns_for(variant: DragonLairVariant, player_level: u16, roll: f32) -> bool {
    let def = dragon_lair_variant_def(variant);
    (0.0..1.0).contains(&roll) && player_level >= def.min_level && roll < def.spawn_chance
}

/// Lair hoard holds the only best ore and dragon egg source.
pub fn lair_hoard_contains_only_source(item: &str) -> bool {
    item == LAIR_ONLY_ORE || item == LAIR_ONLY_EGG
}

// ---------------------------------------------------------------------------
// Secret bosses: clues in the world, arena gate and unique drop
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClueKind {
    MapFragment,
    Book,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SecretBossDef {
    pub id: &'static str,
    pub name: &'static str,
    pub entity_config: &'static str,
    pub clue_item: &'static str,
    pub clue_kind: ClueKind,
    pub clue_loot_table: &'static str,
    pub arena_site: &'static str,
    pub min_player_level: u16,
    pub unique_drop: &'static str,
}

pub const SECRET_BOSSES: &[SecretBossDef] = &[
    SecretBossDef {
        id: "ashen_colossus",
        name: "The Ashen Colossus",
        entity_config: "common.entity.bosses.ashen_colossus",
        clue_item: "common.items.crafting_ing.animal_misc.clue_ashen_map",
        clue_kind: ClueKind::MapFragment,
        clue_loot_table: "common.loot_tables.secret.ashen_map_cache",
        arena_site: "SecretArenaAsh",
        min_player_level: 20,
        unique_drop: "common.items.crafting_ing.animal_misc.crown_of_ash",
    },
    SecretBossDef {
        id: "starfall_herald",
        name: "The Starfall Herald",
        entity_config: "common.entity.bosses.starfall_herald",
        clue_item: "common.items.crafting_ing.animal_misc.clue_starfall_book",
        clue_kind: ClueKind::Book,
        clue_loot_table: "common.loot_tables.secret.starfall_book_cache",
        arena_site: "SecretArenaStarfall",
        min_player_level: 25,
        unique_drop: "common.items.crafting_ing.animal_misc.starfall_sigil",
    },
];

pub fn secret_boss(id: &str) -> Option<&'static SecretBossDef> {
    SECRET_BOSSES.iter().find(|def| def.id == id)
}

pub fn secret_boss_for_entity(entity_config: &str) -> Option<&'static SecretBossDef> {
    SECRET_BOSSES
        .iter()
        .find(|def| def.entity_config == entity_config)
}

pub fn secret_boss_for_art(art: &str) -> Option<&'static SecretBossDef> {
    SECRET_BOSSES
        .iter()
        .find(|def| def.entity_config.rsplit('.').next() == Some(art))
}

pub fn secret_boss_for_clue(clue_item: &str) -> Option<&'static SecretBossDef> {
    SECRET_BOSSES.iter().find(|def| def.clue_item == clue_item)
}

/// A secret arena opens only for a player with the clue item and enough level.
pub fn secret_arena_open(def: &SecretBossDef, has_clue: bool, player_level: u16) -> bool {
    has_clue && player_level >= def.min_player_level
}

/// Which hidden arena belongs to a site centre. Matches the world site plot
/// generator so the clue marker points at the right arena.
pub fn secret_arena_index(center: Vec2<i32>) -> usize {
    ((center.x.unsigned_abs() ^ center.y.unsigned_abs()) as usize) % SECRET_BOSSES.len()
}

/// Resume the secret-boss chain from a picked-up clue to the unique drop.
/// This is the pure server chain and is walked end to end by the integration
/// test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretChainStep {
    NeedClue,
    ClueFound,
    MarkerSet,
    ArenaAwake,
    Phase(u8),
    Slain,
    UniqueDropCollected,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SecretChainState {
    pub boss_id: &'static str,
    pub clue_item: &'static str,
    pub unique_drop: &'static str,
    pub step: SecretChainStep,
    pub marker: Option<Vec2<i32>>,
    pub phases_seen: Vec<u8>,
    pub unique_dropped: bool,
}

impl SecretChainState {
    pub fn new(def: &SecretBossDef) -> Self {
        Self {
            boss_id: def.id,
            clue_item: def.clue_item,
            unique_drop: def.unique_drop,
            step: SecretChainStep::NeedClue,
            marker: None,
            phases_seen: Vec::new(),
            unique_dropped: false,
        }
    }

    /// Clue looted from a ruin or arena chest. Sets the marker to the arena
    /// site that matches this secret boss.
    pub fn find_clue(&mut self, marker: Vec2<i32>) -> Result<(), &'static str> {
        if self.step != SecretChainStep::NeedClue {
            return Err("clue already found");
        }
        self.marker = Some(marker);
        self.step = SecretChainStep::MarkerSet;
        Ok(())
    }

    /// A player with the clue and enough level enters the arena. The dormant
    /// boss wakes and the fight starts in phase 1.
    pub fn wake(&mut self, def: &SecretBossDef, has_clue: bool, player_level: u16) -> bool {
        if self.step != SecretChainStep::MarkerSet
            || self.marker.is_none()
            || !secret_arena_open(def, has_clue, player_level)
        {
            return false;
        }
        self.step = SecretChainStep::ArenaAwake;
        self.observe_phase(1);
        true
    }

    pub fn observe_phase(&mut self, phase: u8) {
        let fighting = matches!(
            self.step,
            SecretChainStep::ArenaAwake | SecretChainStep::Phase(_)
        );
        if fighting && !self.phases_seen.contains(&phase) {
            self.phases_seen.push(phase);
            self.step = SecretChainStep::Phase(phase);
        }
    }

    /// The boss dies. The unique drop is present in its loot table and can be
    /// collected by the player.
    pub fn slay(&mut self, unique_in_loot: bool) -> Result<(), &'static str> {
        if self.step == SecretChainStep::NeedClue || self.marker.is_none() {
            return Err("arena was never found");
        }
        if self.phases_seen.len() < 3 {
            return Err("boss did not pass through three phases");
        }
        if !unique_in_loot {
            return Err("unique drop missing from loot");
        }
        self.unique_dropped = true;
        self.step = SecretChainStep::Slain;
        Ok(())
    }

    pub fn collect_unique(&mut self, picked_up: bool) -> bool {
        if picked_up && self.unique_dropped && self.step == SecretChainStep::Slain {
            self.step = SecretChainStep::UniqueDropCollected;
            true
        } else {
            false
        }
    }
}

// ---------------------------------------------------------------------------
// Distribution: level and biome spawn rules, rarity tuned per beast
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpawnRuleDef {
    pub beast_id: &'static str,
    pub biomes: &'static [&'static str],
    pub min_level: u16,
    pub max_level: u16,
    pub weight: u32,
    pub structure: Option<&'static str>,
}

pub const SPAWN_RULES: &[SpawnRuleDef] = &[
    SpawnRuleDef {
        beast_id: "drake",
        biomes: &["temperate_plains", "badlands"],
        min_level: 5,
        max_level: 40,
        weight: 3,
        structure: Some("DragonLair"),
    },
    SpawnRuleDef {
        beast_id: "wyrm",
        biomes: &["tundra_rock", "mountains"],
        min_level: 15,
        max_level: 60,
        weight: 2,
        structure: Some("DragonLair"),
    },
    SpawnRuleDef {
        beast_id: "elder_dragon",
        biomes: &["mountains", "badlands"],
        min_level: 25,
        max_level: 60,
        weight: 1,
        structure: Some("DragonLair"),
    },
    SpawnRuleDef {
        beast_id: "bridge_troll",
        biomes: &["river", "bridge"],
        min_level: 5,
        max_level: 60,
        weight: 6,
        structure: Some("TrollDen"),
    },
    SpawnRuleDef {
        beast_id: "griffin",
        biomes: &["tundra_rock", "desert_rock", "mountains"],
        min_level: 12,
        max_level: 60,
        weight: 2,
        structure: Some("MountainNest"),
    },
    SpawnRuleDef {
        beast_id: "swamp_hydra",
        biomes: &["tropical_river", "swamp"],
        min_level: 15,
        max_level: 60,
        weight: 1,
        structure: Some("SwampDen"),
    },
    SpawnRuleDef {
        beast_id: "ember_phoenix",
        biomes: &["desert_hot", "wasteland", "volcanic"],
        min_level: 18,
        max_level: 60,
        weight: 1,
        structure: None,
    },
    SpawnRuleDef {
        beast_id: "ancient_titan",
        biomes: &["temperate_rare", "desert_wasteland", "mountains"],
        min_level: 25,
        max_level: 60,
        weight: 1,
        structure: Some("TitanTerritory"),
    },
    SpawnRuleDef {
        beast_id: "meridian_leviathan",
        biomes: &["ocean", "deep_ocean"],
        min_level: 20,
        max_level: 60,
        weight: 1,
        structure: None,
    },
    SpawnRuleDef {
        beast_id: "regrowth_hydra",
        biomes: &["swamp", "tropical_river"],
        min_level: 18,
        max_level: 60,
        weight: 1,
        structure: Some("SwampDen"),
    },
    SpawnRuleDef {
        beast_id: "ashborn_phoenix",
        biomes: &["desert_hot", "volcanic"],
        min_level: 20,
        max_level: 60,
        weight: 1,
        structure: None,
    },
];

pub fn spawn_rule(beast_id: &str) -> Option<&'static SpawnRuleDef> {
    let id = match beast_id {
        "leviathan" | "meridian_leviathan" => "meridian_leviathan",
        "hydra" => "swamp_hydra",
        "phoenix" => "ember_phoenix",
        "titan" => "ancient_titan",
        other => other,
    };
    SPAWN_RULES.iter().find(|rule| rule.beast_id == id)
}

pub fn spawn_allowed(rule: &SpawnRuleDef, biome: &str, player_level: u16) -> bool {
    rule.biomes.contains(&biome) && player_level >= rule.min_level && player_level <= rule.max_level
}

/// Chance weight compared with a common beast weight of 10. Rarer beasts have
/// a smaller weight so they stay special.
pub fn spawn_weight_share(rule: &SpawnRuleDef) -> f32 { rule.weight as f32 / 10.0 }

// ---------------------------------------------------------------------------
// Bestiary: readable lore for every mythic creature and secret boss
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BestiaryEntryDef {
    pub id: &'static str,
    pub name: &'static str,
    /// What the creature looks like in the field.
    pub look: &'static str,
    /// Where the creature lives.
    pub habitat: &'static str,
    /// What hurts it most and when to strike.
    pub weakness: &'static str,
    /// The first way a player can find it, not a menu.
    pub first_find: &'static str,
}

pub const BESTIARY: &[BestiaryEntryDef] = &[
    BestiaryEntryDef {
        id: "griffin",
        name: "Griffin",
        look: "Storm-grey eagle head and wings on a tawny lion body, with hooked talons and a long tufted tail.",
        habitat: "High mountain, tundra rock and desert rock ledges above the tree line.",
        weakness: "It is light and frail in the air. Dodge the dive, then strike while it recovers on the ground. Fire burns it well.",
        first_find: "Follow griffin tracks and the distant screech on high rock, or find one circling a mountain nest.",
    },
    BestiaryEntryDef {
        id: "swamp_hydra",
        name: "Swamp Hydra",
        look: "A low green-black swamp body with three long necks, horned heads, webbed feet and glowing fungus patches.",
        habitat: "Tropical rivers and warm swamps where the water is slow and dark.",
        weakness: "Cut heads regrow unless the wound is burned. Use fire on a cut neck, then hit the body during its weakness window.",
        first_find: "Follow the hiss and the trampled reeds along a tropical river into a swamp den.",
    },
    BestiaryEntryDef {
        id: "ember_phoenix",
        name: "Ember Phoenix",
        look: "A slim burning bird with flame wings, a swept crest of fire feathers and a long trailing tail of embers.",
        habitat: "Hot desert, wasteland and volcanic ground.",
        weakness: "It rises once from its ashes at half health. Burn the ashes or strike fast before it can rise, and use frost against it.",
        first_find: "Look for a drifting ember trail and a bright wingbeat over hot desert or volcanic rock.",
    },
    BestiaryEntryDef {
        id: "meridian_leviathan",
        name: "Meridian Leviathan",
        look: "A long armoured sea serpent with a finned maw, glowing green eyes, whale-like plates and a tall dorsal sail.",
        habitat: "Deep temperate and tropical oceans.",
        weakness: "It wakes below water near ships and dives to recover. Strike during its weakness window after the wake-and-dive slam.",
        first_find: "Watch for a wake and a tall fin on the open sea, then sail close to wake it.",
    },
    BestiaryEntryDef {
        id: "ancient_titan",
        name: "Ancient Titan",
        look: "A colossal stone giant with slab shoulders, a broken crown and glowing lava seams across its chest.",
        habitat: "Rare temperate wilds and wide desert wastelands.",
        weakness: "It only turns hostile inside its own land. Stagger it after a ground slam; it takes double damage in the weakness window.",
        first_find: "Look for broken standing stones and a trail of huge footprints in rare temperate or desert ground.",
    },
    BestiaryEntryDef {
        id: "wyrm",
        name: "Wyrm",
        look: "A long pale frost dragon with two wing pairs, swept ice horns and a spined tail.",
        habitat: "Cold mountain and frozen rock peaks.",
        weakness: "Its long frost breath is slow to charge. Close the gap during the telegraph, then burn it with fire in the weakness window.",
        first_find: "Enter a mountain or badlands dragon lair and follow the frost-bitten bones to the roost.",
    },
    BestiaryEntryDef {
        id: "drake",
        name: "Drake",
        look: "A heavy wingless fire drake with a broad horned head, ember vents on its neck and a flame-tipped tail.",
        habitat: "Warm plains, badlands and woodland edges.",
        weakness: "It has no wings and turns slowly. Strike from the flank and use frost while its fire breath cools.",
        first_find: "Enter a warm badlands dragon lair or follow claw marks along a lowland plain.",
    },
    BestiaryEntryDef {
        id: "elder_dragon",
        name: "Elder Dragon",
        look: "An ancient dark red dragon with four swept horns, four wings, heavy claws and old glowing scars.",
        habitat: "Deep mountain and badlands lairs above mountain passes.",
        weakness: "Its breath is deadly at range. Use the narrow lair entrance for cover, then hit hard during the long weakness window.",
        first_find: "Read the warning murals at a mountain or badlands dragon lair, then pass the narrow door to the hoard.",
    },
    BestiaryEntryDef {
        id: "bridge_troll",
        name: "Bridge Troll",
        look: "A hunched grey-green troll with river-stone shoulders, heavy tusks, moss hair and a ward stone strapped on its back.",
        habitat: "Bridges over rivers, caves and dens near crossings.",
        weakness: "Fire stops its regeneration. It asks a toll of three gold ore; pay to cross or refuse and fight while it recovers from a rock throw.",
        first_find: "Walk up to a bridge troll on a river bridge and talk to it, or find its den in a cave nearby.",
    },
    BestiaryEntryDef {
        id: "ashen_colossus",
        name: "The Ashen Colossus",
        look: "A charred giant in black slab armour with broken crown spikes, burning fists and ember cracks over its whole body.",
        habitat: "A hidden ash arena on high ground.",
        weakness: "It sleeps until a player who carries the Ashen Map Fragment comes near. Use frost in its weakness window after a slam.",
        first_find: "Find the Ashen Map Fragment in a ruin or arena chest, then follow it to the hidden ash arena.",
    },
    BestiaryEntryDef {
        id: "starfall_herald",
        name: "The Starfall Herald",
        look: "A tall star-metal herald in layered robe armour with a seven-pointed star halo, a glowing visor and a crystal staff.",
        habitat: "A hidden starfall arena on high ground.",
        weakness: "It stays passive without its clue. Break its guard with fire after the staff strike, when its weakness window opens.",
        first_find: "Find the Book of Falling Stars in a ruin or arena chest, then follow it to the hidden starfall arena.",
    },
    BestiaryEntryDef {
        id: "regrowth_hydra",
        name: "Regrowth Hydra",
        look: "A five-headed green mire hydra with horned heads, glowing growth cysts and webbed feet.",
        habitat: "Deep swamps and warm tropical river banks.",
        weakness: "Each lost head regrows weaker, so keep cutting; the last head cannot regrow. Burn cut necks to stop the weaker heads sooner.",
        first_find: "Follow the slime trails and trampled reeds into a deep swamp den, then strike the heads one by one.",
    },
    BestiaryEntryDef {
        id: "ashborn_phoenix",
        name: "Ashborn Phoenix",
        look: "A grey-and-gold phoenix with ash-crusted wings, a glowing crown of embers and long burial-ash tail streamers.",
        habitat: "Hot desert and volcanic ash fields.",
        weakness: "It burns to ash and is reborn once per fight at reduced health. Save a burst for the rebirth; frost cuts its fire short.",
        first_find: "Look for a drifting grey ember trail above volcanic ash or hot desert sand.",
    },
];

pub fn bestiary_entry(id: &str) -> Option<&'static BestiaryEntryDef> {
    BESTIARY.iter().find(|entry| entry.id == id)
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

    #[test]
    fn every_combat_pattern_has_two_phases_telegraph_and_weakness() {
        for id in [
            "griffin",
            "swamp_hydra",
            "ember_phoenix",
            "leviathan",
            "ancient_titan",
            "regrowth_hydra",
            "ashborn_phoenix",
        ] {
            let pattern = combat_pattern(id).unwrap_or_else(|| panic!("{id}: no pattern"));
            assert!(pattern.phases.len() >= 2, "{id}: needs at least two phases");
            for phase in pattern.phases {
                assert!(phase.telegraph_secs > 0.0, "{id}: no telegraph");
                assert!(phase.weakness_secs > 0.0, "{id}: no weakness window");
                let step = attack_step_at(phase, phase.telegraph_secs * 0.5);
                assert_eq!(step, AttackStep::Telegraph);
                let weak = phase.telegraph_secs + phase.strike_secs + 0.01;
                assert_eq!(attack_step_at(phase, weak), AttackStep::WeaknessWindow);
                assert_eq!(weakness_damage_multiplier(AttackStep::WeaknessWindow), 2.0);
                assert_eq!(weakness_damage_multiplier(AttackStep::Strike), 1.0);
            }
            let p1 = phase_for_health(pattern, 1.0);
            let p2 = phase_for_health(pattern, 0.2);
            assert_eq!(p1.phase, 1);
            assert!(p2.phase >= 2);
            for kind in [BeastSoundKind::Hit, BeastSoundKind::Death, BeastSoundKind::PhaseChange] {
                let clip = beast_sound_clip(pattern.sound_family, kind);
                assert!(clip.starts_with("voxygen.audio.sfx.overworld_mobs."));
            }
        }
    }

    #[test]
    fn special_moves_do_their_job() {
        let griffin = combat_pattern("griffin").unwrap();
        assert_eq!(griffin.phases[0].action, AttackAction::GriffinDiveGrab);
        assert!(griffin_can_dive(14.0));
        assert!(!griffin_can_dive(2.0));

        assert_eq!(hydra_heads_tick(2, false, HYDRA_HEAD_REGROW_SECS + 1.0), 3);
        assert_eq!(hydra_heads_tick(2, true, HYDRA_HEAD_REGROW_SECS + 1.0), 2);
        assert_eq!(hydra_heads_after_cut(3, true), 2);

        let phoenix = mythic_beast("ember_phoenix").unwrap();
        assert_eq!(phoenix_rebirth_health(80.0, 0, false), Some(40.0));
        assert_eq!(phoenix_rebirth_health(80.0, 1, false), None);
        assert_eq!(phoenix_rebirth_health(80.0, 0, true), None);
        assert!(phoenix.rises_once);

        let leviathan = combat_pattern("leviathan").unwrap();
        assert_eq!(leviathan.phases[0].action, AttackAction::LeviathanWakeDive);
        assert!(leviathan_wakes(10.0, true));
        assert!(!leviathan_wakes(10.0, false));
        assert!(leviathan_dives(60.0, false));

        let titan = combat_pattern("ancient_titan").unwrap();
        assert_eq!(titan.phases[0].action, AttackAction::TitanGroundSlam);
        assert!(titan_slam_hits(&titan.phases[0], 5.0));
        assert!(!titan_slam_hits(&titan.phases[0], 30.0));
        assert_eq!(titan_damage_multiplier(true), 1.5);
    }

    #[test]
    fn troll_toll_and_rare_drop_rules() {
        assert!(troll_toll_can_pay(TROLL_TOLL_AMOUNT));
        assert!(!troll_toll_can_pay(TROLL_TOLL_AMOUNT - 1));
        assert_eq!(troll_toll_dialogue(false, true), TROLL_TOLL_LINE);
        assert_eq!(troll_toll_dialogue(true, true), TROLL_PAID_LINE);
        assert_eq!(troll_toll_dialogue(false, false), TROLL_REFUSAL_LINE);
        assert!(BRIDGE_WARDEN_DROP_CHANCE > 0.0 && BRIDGE_WARDEN_DROP_CHANCE < 0.2);
    }

    #[test]
    fn dragon_lair_variants_spawn_and_hold_only_drops() {
        let mountain = dragon_lair_variant_for("mountains");
        assert_eq!(mountain, DragonLairVariant::Wyrm);
        assert_eq!(dragon_lair_variant_for("badlands"), DragonLairVariant::Drake);
        assert_eq!(
            dragon_lair_dragon_for(DragonLairVariant::Wyrm),
            "common.entity.wild.aggressive.wyrm"
        );
        assert!(dragon_lair_spawns_for(DragonLairVariant::ElderDragon, 30, 0.05));
        assert!(!dragon_lair_spawns_for(DragonLairVariant::ElderDragon, 10, 0.05));
        assert!(lair_hoard_contains_only_source(LAIR_ONLY_ORE));
        assert!(lair_hoard_contains_only_source(LAIR_ONLY_EGG));
    }

    #[test]
    fn secret_bosses_need_their_clue_and_level() {
        assert_eq!(SECRET_BOSSES.len(), 2);
        for def in SECRET_BOSSES {
            assert!(!def.clue_item.is_empty());
            assert_ne!(def.unique_drop, def.clue_item);
            assert_eq!(secret_boss_for_clue(def.clue_item).unwrap().id, def.id);
            assert_eq!(secret_boss_for_entity(def.entity_config).unwrap().id, def.id);
            assert!(!secret_arena_open(def, false, 60));
            assert!(!secret_arena_open(def, true, 1));
            assert!(secret_arena_open(def, true, def.min_player_level));
        }
    }

    #[test]
    fn bestiary_covers_every_mythic_creature_and_boss() {
        assert_eq!(BESTIARY.len(), 13);
        for id in [
            "griffin",
            "swamp_hydra",
            "ember_phoenix",
            "meridian_leviathan",
            "ancient_titan",
            "wyrm",
            "drake",
            "elder_dragon",
            "bridge_troll",
            "ashen_colossus",
            "starfall_herald",
            "regrowth_hydra",
            "ashborn_phoenix",
        ] {
            let entry = bestiary_entry(id).unwrap_or_else(|| panic!("{id}: no bestiary entry"));
            assert!(!entry.name.is_empty());
            assert!(entry.look.len() > 20);
            assert!(entry.habitat.len() > 10);
            assert!(entry.weakness.len() > 20);
            assert!(entry.first_find.len() > 20);
        }
        for def in SECRET_BOSSES {
            assert!(bestiary_entry(def.id).is_some());
        }
    }

    #[test]
    fn spawn_rules_are_level_and_biome_gated_with_special_rarity() {
        let drake = spawn_rule("drake").unwrap();
        let elder = spawn_rule("elder_dragon").unwrap();
        let secret_leviathan = spawn_rule("leviathan").unwrap();
        assert!(spawn_allowed(drake, "temperate_plains", 10));
        assert!(!spawn_allowed(drake, "temperate_plains", 1));
        assert!(!spawn_allowed(drake, "ocean", 30));
        assert!(spawn_allowed(elder, "mountains", 30));
        assert!(!spawn_allowed(elder, "mountains", 10));
        assert!(elder.weight < drake.weight);
        assert!(spawn_weight_share(secret_leviathan) <= 0.1);
    }
}
