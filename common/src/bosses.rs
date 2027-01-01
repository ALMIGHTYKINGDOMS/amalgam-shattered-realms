//! Heads-up: This module is intentionally a plain row table so new bosses and
//! realm portals can be added without touching server logic.
//!
//! Each boss row points at:
//! - a real entity asset for its body and weapon,
//! - a fixed named arena landmark placed by world generation,
//! - a loot table under `common.loot_tables.bosses.*`,
//! - an optional story shard that opens a realm portal.
//!
//! A portal row points at a fixed frame landmark, the shard item it needs, and
//! the target position of the next realm. The server keeps the open state in a
//! small save file so an opened portal stays open after a reload.

use common_i18n::{Content, LocalizationArg};

use crate::{
    comp::{
        Item,
        inventory::{Inventory, item::{MaterialStatManifest, tool::AbilityMap}},
    },
    lottery::LootSpec,
    seamcraft::{SeamKind, SeamState, SeamTrait},
    terrain::SpriteKind,
};
use vek::{Vec2, Vec3};

/// Time in seconds between a boss attack marker and the damage landing.
/// The client ground marker uses the same 0.5 second timing.
pub const BOSS_ATTACK_TELEGRAPH_SECS: f64 = 0.5;
/// Clear wind-up time for each boss attack type. Damage lands only after the
/// wind-up, so every close, area and ranged hit can be dodged.
pub const BOSS_MELEE_WINDUP_SECS: f64 = 0.45;
pub const BOSS_AREA_WINDUP_SECS: f64 = 1.0;
pub const BOSS_RANGED_WINDUP_SECS: f64 = 0.8;

/// Boss role. The role sets the health bar colour and the map marker icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossKind {
    /// A short realm fight with its own arena.
    MiniBoss,
    /// A story boss that drops a realm shard.
    StoryBoss,
    /// The final boss of the Broken Throne.
    WorldBoss,
}

/// Maximum number of players in a boss party.
pub const PARTY_MAX_SIZE: u32 = 5;

/// Radius of a mini-boss clearing floor and marked ring.
pub const MINI_ARENA_RADIUS: i32 = 11;
/// Outer wall radius of a story boss arena.
pub const STORY_ARENA_RADIUS: i32 = 18;
/// Radius of the world boss open field.
pub const WORLD_ARENA_RADIUS: i32 = 24;
/// Radius of a realm portal frame floor and arch.
pub const PORTAL_FRAME_RADIUS: i32 = 7;

/// Radius used by world generation to find chunks that touch an arena,
/// including gates and ruin pads outside the main floor.
pub fn arena_overlap_radius(kind: BossKind) -> i32 {
    match kind {
        BossKind::MiniBoss => 15,
        BossKind::StoryBoss => 28,
        BossKind::WorldBoss => 24,
    }
}

/// Maximum distance from the arena centre that an idle boss may move.
/// A boss may leave this circle only while it is chasing a player.
pub fn arena_leash_radius(kind: BossKind) -> i32 {
    match kind {
        BossKind::MiniBoss => 9,
        BossKind::StoryBoss => 15,
        BossKind::WorldBoss => 20,
    }
}

/// Playable radius inside an arena. Players inside this radius at boss death
/// share the party credit.
pub fn arena_credit_radius(kind: BossKind) -> i32 {
    match kind {
        BossKind::MiniBoss => MINI_ARENA_RADIUS,
        BossKind::StoryBoss => STORY_ARENA_RADIUS,
        BossKind::WorldBoss => WORLD_ARENA_RADIUS,
    }
}

/// Health and damage multiplier for a boss fight with `party_size` players in
/// the party inside the arena. Values above five clamp to five players.
pub fn boss_party_scale(party_size: u32) -> f32 {
    let party_size = party_size.clamp(1, PARTY_MAX_SIZE);
    1.0 + 0.45 * (party_size - 1) as f32
}

/// Who gets boss credit for a kill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedCreditTarget<Id, G> {
    /// Every member of this party who is in the arena at death.
    Party(G),
    /// A solo player, if they are in the arena at death.
    Solo(Id),
}

/// Pick the players who receive shared boss credit. Each entry is
/// `(player id, party id, is in arena)`.
pub fn shared_credit_recipients<Id: Copy + Eq, G: Copy + Eq>(
    target: SharedCreditTarget<Id, G>,
    arena_players: &[(Id, Option<G>, bool)],
) -> Vec<Id> {
    match target {
        SharedCreditTarget::Party(party) => arena_players
            .iter()
            .filter_map(|&(id, group, in_arena)| (in_arena && group == Some(party)).then_some(id))
            .collect(),
        SharedCreditTarget::Solo(solo) => arena_players
            .iter()
            .filter_map(|&(id, _, in_arena)| (in_arena && id == solo).then_some(id))
            .collect(),
    }
}

/// Result of checking the party revive rule for a downed player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartyReviveDecision {
    Allow,
    NoBossFight,
    NotPartyMember,
    AlreadyRevived,
}

/// A party member may revive a downed party member once per boss fight.
pub fn party_revive_decision(
    same_party: bool,
    already_revived_this_fight: bool,
    boss_fight_active: bool,
) -> PartyReviveDecision {
    if !boss_fight_active {
        PartyReviveDecision::NoBossFight
    } else if !same_party {
        PartyReviveDecision::NotPartyMember
    } else if already_revived_this_fight {
        PartyReviveDecision::AlreadyRevived
    } else {
        PartyReviveDecision::Allow
    }
}

/// Attacks a boss can use. Melee always applies; Ranged and GroundSlam are
/// checked against the row's attack pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossAttack {
    Melee,
    Ranged,
    GroundSlam,
    /// Final phase attack: a wide ring blast around the boss.
    VoidNova,
    /// Final phase attack: falling star markers around the target.
    StarfallRain,
}

/// Extra attacks and damage that a boss gains in its second phase.
#[derive(Clone, Copy, Debug)]
pub struct BossSecondPhaseDef {
    pub boss_id: &'static str,
    pub health_fraction: f32,
    pub added_attacks: &'static [BossAttack],
    pub damage_multiplier: f32,
}

/// Bosses with a second phase when their health falls below the threshold.
pub const BOSS_SECOND_PHASES: &[BossSecondPhaseDef] = &[
    BossSecondPhaseDef {
        boss_id: "ashen_warden",
        health_fraction: 0.5,
        added_attacks: &[BossAttack::StarfallRain],
        damage_multiplier: 1.2,
    },
    BossSecondPhaseDef {
        boss_id: "cinder_colossus",
        health_fraction: 0.5,
        added_attacks: &[BossAttack::VoidNova, BossAttack::StarfallRain],
        damage_multiplier: 1.25,
    },
    BossSecondPhaseDef {
        boss_id: "shattered_king",
        health_fraction: 0.5,
        added_attacks: &[BossAttack::VoidNova],
        damage_multiplier: 1.2,
    },
    BossSecondPhaseDef {
        boss_id: "golden_warden",
        health_fraction: 0.5,
        added_attacks: &[BossAttack::StarfallRain],
        damage_multiplier: 1.2,
    },
    BossSecondPhaseDef {
        boss_id: "meridian_leviathan",
        health_fraction: 0.5,
        added_attacks: &[BossAttack::VoidNova],
        damage_multiplier: 1.25,
    },
    BossSecondPhaseDef {
        boss_id: "stormcrown_tyrant",
        health_fraction: 0.5,
        added_attacks: &[BossAttack::StarfallRain],
        damage_multiplier: 1.25,
    },
    BossSecondPhaseDef {
        boss_id: "frost_matriarch",
        health_fraction: 0.5,
        added_attacks: &[BossAttack::VoidNova, BossAttack::StarfallRain],
        damage_multiplier: 1.3,
    },
    BossSecondPhaseDef {
        boss_id: "emberheart_titan",
        health_fraction: 0.5,
        added_attacks: &[BossAttack::VoidNova, BossAttack::StarfallRain],
        damage_multiplier: 1.3,
    },
    BossSecondPhaseDef {
        boss_id: "starfall_archon",
        health_fraction: 0.5,
        added_attacks: &[BossAttack::VoidNova, BossAttack::StarfallRain],
        damage_multiplier: 1.25,
    },
    BossSecondPhaseDef {
        boss_id: "the_unmade",
        health_fraction: 0.5,
        added_attacks: &[BossAttack::VoidNova, BossAttack::StarfallRain],
        damage_multiplier: 1.25,
    },
    BossSecondPhaseDef {
        boss_id: "unmade_avatar",
        health_fraction: 0.5,
        added_attacks: &[BossAttack::VoidNova, BossAttack::StarfallRain],
        damage_multiplier: 1.3,
    },
    BossSecondPhaseDef {
        boss_id: "forge_heart_warden",
        health_fraction: 0.5,
        added_attacks: &[BossAttack::VoidNova, BossAttack::StarfallRain],
        damage_multiplier: 1.3,
    },
    BossSecondPhaseDef {
        boss_id: "kiln_wraith",
        health_fraction: 0.5,
        added_attacks: &[BossAttack::StarfallRain],
        damage_multiplier: 1.25,
    },
];

pub fn second_phase_for(boss_id: &str) -> Option<&'static BossSecondPhaseDef> {
    BOSS_SECOND_PHASES.iter().find(|phase| phase.boss_id == boss_id)
}

/// Clear wind-up time in seconds for a boss attack.
pub fn boss_attack_windup_secs(attack: BossAttack) -> f64 {
    match attack {
        BossAttack::Melee => BOSS_MELEE_WINDUP_SECS,
        BossAttack::GroundSlam | BossAttack::VoidNova | BossAttack::StarfallRain => {
            BOSS_AREA_WINDUP_SECS
        },
        BossAttack::Ranged => BOSS_RANGED_WINDUP_SECS,
    }
}

/// True when the attack shows a warning mark on the ground before it lands.
pub fn boss_attack_has_ground_mark(attack: BossAttack) -> bool {
    matches!(
        attack,
        BossAttack::GroundSlam | BossAttack::VoidNova | BossAttack::StarfallRain
    )
}

/// Adds stop once the boss falls to 20% health.
pub const BOSS_ADD_STOP_FRACTION: f32 = 0.2;
/// Health points where the boss calls a wave of realm mobs.
pub const BOSS_ADD_WAVE_FRACTIONS: [f32; 2] = [0.75, 0.5];

/// Number of realm mobs in one add wave: 2 to 4.
pub fn boss_add_wave_count(boss_idx: usize, wave: usize) -> usize {
    2 + (boss_idx + wave) % 3
}

/// Next add wave due at this health fraction, with its wave index and count.
/// No wave is called at or below 20% health.
pub fn boss_add_wave_due(
    health_fraction: f32,
    called: &[bool; 2],
    boss_idx: usize,
) -> Option<(usize, usize)> {
    if health_fraction <= BOSS_ADD_STOP_FRACTION {
        return None;
    }
    for (wave, threshold) in BOSS_ADD_WAVE_FRACTIONS.iter().enumerate() {
        if !called[wave] && health_fraction <= *threshold {
            return Some((wave, boss_add_wave_count(boss_idx, wave)));
        }
    }
    None
}

/// Portal that opens from a given shard.
pub fn portal_for_shard(shard_item: &str) -> Option<&'static RealmPortalDef> {
    REALM_PORTALS
        .iter()
        .find(|portal| portal.requires_shard == shard_item)
}

/// Plain shard drop message for a boss death.
pub fn shard_drop_message(def: &BossDef) -> String {
    match def.shard_item {
        Some(shard) => format!(
            "{} dropped its realm shard ({}). The next realm portal is open.",
            def.name, shard
        ),
        None => format!("{} dropped no realm shard.", def.name),
    }
}

/// One rare world boss spawn row. The world boss can appear in any realm.
#[derive(Clone, Copy, Debug)]
pub struct WorldBossSpawnDef {
    pub boss_id: &'static str,
    /// Chance per minute or per realm roll, in the range 0.0 to 1.0.
    pub spawn_chance: f32,
    pub any_realm: bool,
}

/// Rare world boss spawn table. Keep the chance very low.
pub const WORLD_BOSS_SPAWNS: &[WorldBossSpawnDef] = &[WorldBossSpawnDef {
    boss_id: "unmade_avatar",
    spawn_chance: 0.004,
    any_realm: true,
}];

pub fn world_boss_spawn_def(boss_id: &str) -> Option<&'static WorldBossSpawnDef> {
    WORLD_BOSS_SPAWNS
        .iter()
        .find(|row| row.boss_id == boss_id)
}

/// Roll a world boss spawn from a value in `[0.0, 1.0)`.
pub fn roll_world_boss_spawn(roll: f32) -> Option<&'static BossDef> {
    if !(0.0..1.0).contains(&roll) {
        return None;
    }
    WORLD_BOSS_SPAWNS
        .iter()
        .filter(|row| roll < row.spawn_chance)
        .find_map(|row| BOSSES.iter().find(|boss| boss.id == row.boss_id))
}

/// Server-wide announce text when a rare world boss appears in a realm.
pub fn world_boss_spawn_content(boss: &BossDef, realm: &RealmDef) -> Content {
    let args = [
        (
            "name",
            LocalizationArg::Content(boss_name_content(boss)),
        ),
        (
            "realm",
            LocalizationArg::Content(realm_name_content(realm)),
        ),
    ];
    Content::WithFallback(
        Box::new(Content::localized_with_args("hud-boss-world-spawn", args)),
        Box::new(Content::Plain(format!(
            "{} has risen in {}!",
            boss.name, realm.name
        ))),
    )
}

/// Phase change announce text for a boss.
pub fn phase_change_content(boss: &BossDef, phase: u32) -> Content {
    let args = [
        ("name", LocalizationArg::Content(boss_name_content(boss))),
        ("phase", LocalizationArg::from(phase as u64)),
    ];
    Content::WithFallback(
        Box::new(Content::localized_with_args("hud-boss-phase-change", args)),
        Box::new(Content::Plain(format!(
            "{} enters phase {}!",
            boss.name, phase
        ))),
    )
}

/// One boss row.
#[derive(Clone, Copy, Debug)]
pub struct BossDef {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub kind: BossKind,
    pub realm: &'static str,
    pub level: u16,
    pub health: f32,
    pub damage: f32,
    pub attack_patterns: &'static [BossAttack],
    /// Name of the fixed landmark built around `arena_pos` by world generation.
    pub arena_place: &'static str,
    /// Fixed world position (x, y in blocks) of the arena centre and boss spawn.
    pub arena_pos: [i32; 2],
    /// Existing entity asset that provides body, loadout, and visuals.
    pub entity_config: &'static str,
    /// Loot table asset for regular drops.
    pub loot_table: &'static str,
    /// Unique story shard dropped by this boss, if this is a story boss.
    pub shard_item: Option<&'static str>,
    /// Reward item that drops with a real Seamcraft seam already applied.
    pub seamed_reward: &'static str,
    pub seamed_traits: [SeamTrait; 2],
    pub seamed_kind: SeamKind,
    pub scale: f32,
}

/// One realm portal frame row.
#[derive(Clone, Copy, Debug)]
pub struct RealmPortalDef {
    pub id: &'static str,
    pub name: &'static str,
    pub realm: &'static str,
    /// Fixed world position (x, y in blocks) of the portal frame landmark.
    pub frame_pos: [i32; 2],
    /// Where the portal sends the player once open.
    pub target_pos: [i32; 2],
    /// Shard item consumed to open this portal.
    pub requires_shard: &'static str,
    /// The final gate needs every story shard held at once.
    pub requires_all_shards: bool,
    /// Name of the realm beyond this portal.
    pub opens_realm: &'static str,
}

/// Colour palette used by world generation for a realm's biome layer, arenas
/// and portal frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RealmPaletteDef {
    pub floor: [u8; 3],
    pub stone: [u8; 3],
    pub dark: [u8; 3],
    pub accent: [u8; 3],
    pub wood: [u8; 3],
    pub glow: [u8; 3],
    pub ruin: [u8; 3],
}

/// One mob type placed in a realm biome. `level` sits near the realm tier;
/// world generation maps `roam_radius` and `aggro_radius` onto the agent.
#[derive(Clone, Copy, Debug)]
pub struct RealmMobDef {
    pub id: &'static str,
    pub name: &'static str,
    pub entity_config: &'static str,
    pub level: u16,
    pub roam_radius: f32,
    pub aggro_radius: f32,
    pub scale: f32,
}

/// A native hazard type for a realm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RealmHazardKind {
    Heat,
    Freeze,
    Drown,
    Shock,
}

impl RealmHazardKind {
    pub fn id(self) -> &'static str {
        match self {
            RealmHazardKind::Heat => "heat",
            RealmHazardKind::Freeze => "freeze",
            RealmHazardKind::Drown => "drown",
            RealmHazardKind::Shock => "shock",
        }
    }
}

/// One realm-themed arena hazard. It hurts both the boss and the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ArenaHazardKind {
    FireVent,
    Icefall,
    PoisonPool,
    Lightning,
    ShiftingSand,
}

impl ArenaHazardKind {
    pub fn id(self) -> &'static str {
        match self {
            ArenaHazardKind::FireVent => "fire_vent",
            ArenaHazardKind::Icefall => "icefall",
            ArenaHazardKind::PoisonPool => "poison_pool",
            ArenaHazardKind::Lightning => "lightning",
            ArenaHazardKind::ShiftingSand => "shifting_sand",
        }
    }
}

/// One arena hazard row tied to a realm boss. The hazard pulses inside a
/// circle around the arena centre and damages every target in it.
#[derive(Clone, Copy, Debug)]
pub struct BossArenaHazardDef {
    pub boss_id: &'static str,
    pub realm: &'static str,
    pub kind: ArenaHazardKind,
    pub name: &'static str,
    pub warning: &'static str,
    pub damage_per_tick: f32,
    pub tick_secs: f64,
    /// Offset from the arena centre, x and y.
    pub offset: [f32; 2],
    pub radius: f32,
}

/// One arena hazard for each of the ten realm bosses.
pub const BOSS_ARENA_HAZARDS: &[BossArenaHazardDef] = &[
    BossArenaHazardDef {
        boss_id: "ashen_warden",
        realm: "Hearthwake Reach",
        kind: ArenaHazardKind::FireVent,
        name: "Ash Fire Vent",
        warning: "A fire vent erupts in the arena. It burns the boss too.",
        damage_per_tick: 10.0,
        tick_secs: 2.0,
        offset: [4.0, 0.0],
        radius: 3.5,
    },
    BossArenaHazardDef {
        boss_id: "cinder_colossus",
        realm: "Cinderfall Marches",
        kind: ArenaHazardKind::FireVent,
        name: "Cinder Fire Vent",
        warning: "A cinder vent erupts in the arena. It burns the boss too.",
        damage_per_tick: 12.0,
        tick_secs: 2.0,
        offset: [5.0, 1.0],
        radius: 4.0,
    },
    BossArenaHazardDef {
        boss_id: "shattered_king",
        realm: "The Broken Throne",
        kind: ArenaHazardKind::PoisonPool,
        name: "Throne Poison Pool",
        warning: "A poison pool spreads in the arena. It poisons the boss too.",
        damage_per_tick: 12.0,
        tick_secs: 2.0,
        offset: [0.0, 5.0],
        radius: 4.0,
    },
    BossArenaHazardDef {
        boss_id: "golden_warden",
        realm: "The New Dawn",
        kind: ArenaHazardKind::ShiftingSand,
        name: "Dawn Shifting Sand",
        warning: "Shifting sand drags you down. It slows the boss too.",
        damage_per_tick: 10.0,
        tick_secs: 2.0,
        offset: [5.0, 0.0],
        radius: 4.5,
    },
    BossArenaHazardDef {
        boss_id: "meridian_leviathan",
        realm: "Drowned Meridian",
        kind: ArenaHazardKind::Icefall,
        name: "Meridian Icefall",
        warning: "Ice falls in the arena. It hurts the boss too.",
        damage_per_tick: 12.0,
        tick_secs: 2.0,
        offset: [0.0, 5.0],
        radius: 4.0,
    },
    BossArenaHazardDef {
        boss_id: "stormcrown_tyrant",
        realm: "Stormfall Crags",
        kind: ArenaHazardKind::Lightning,
        name: "Storm Crown Lightning",
        warning: "Lightning strikes the arena. It shocks the boss too.",
        damage_per_tick: 14.0,
        tick_secs: 2.0,
        offset: [5.0, 0.0],
        radius: 4.0,
    },
    BossArenaHazardDef {
        boss_id: "frost_matriarch",
        realm: "Frostmere Expanse",
        kind: ArenaHazardKind::Icefall,
        name: "Frostmere Icefall",
        warning: "Ice falls in the arena. It hurts the boss too.",
        damage_per_tick: 14.0,
        tick_secs: 2.0,
        offset: [4.0, 0.0],
        radius: 4.0,
    },
    BossArenaHazardDef {
        boss_id: "emberheart_titan",
        realm: "Emberwaste Caldera",
        kind: ArenaHazardKind::FireVent,
        name: "Caldera Fire Vent",
        warning: "A caldera vent erupts in the arena. It burns the boss too.",
        damage_per_tick: 16.0,
        tick_secs: 2.0,
        offset: [5.0, 0.0],
        radius: 4.5,
    },
    BossArenaHazardDef {
        boss_id: "starfall_archon",
        realm: "Starfall Steppe",
        kind: ArenaHazardKind::Lightning,
        name: "Starfall Lightning",
        warning: "Starfall lightning strikes the arena. It shocks the boss too.",
        damage_per_tick: 16.0,
        tick_secs: 2.0,
        offset: [0.0, 5.0],
        radius: 4.0,
    },
    BossArenaHazardDef {
        boss_id: "the_unmade",
        realm: "The Unmade",
        kind: ArenaHazardKind::PoisonPool,
        name: "Unmade Poison Pool",
        warning: "An unmade poison pool spreads in the arena. It poisons the boss too.",
        damage_per_tick: 18.0,
        tick_secs: 2.0,
        offset: [5.0, 5.0],
        radius: 5.0,
    },
    BossArenaHazardDef {
        boss_id: "forge_heart_warden",
        realm: "Hearthwake Reach",
        kind: ArenaHazardKind::FireVent,
        name: "Forge-Heart Fire Vent",
        warning: "A forge vent erupts in the lair. It burns the warden too.",
        damage_per_tick: 14.0,
        tick_secs: 2.0,
        offset: [3.0, 0.0],
        radius: 4.0,
    },
    BossArenaHazardDef {
        boss_id: "kiln_wraith",
        realm: "Hearthwake Reach",
        kind: ArenaHazardKind::FireVent,
        name: "Kiln Ember Vent",
        warning: "A kiln vent erupts in the hollow. It burns the wraith too.",
        damage_per_tick: 13.0,
        tick_secs: 2.0,
        offset: [0.0, 4.0],
        radius: 3.8,
    },
];

pub fn arena_hazard_for_boss(boss_id: &str) -> Option<&'static BossArenaHazardDef> {
    BOSS_ARENA_HAZARDS
        .iter()
        .find(|hazard| hazard.boss_id == boss_id)
}

/// Arena hazard centre from the boss arena anchor.
pub fn arena_hazard_pos(hazard: &BossArenaHazardDef, anchor: Vec3<f32>) -> Vec3<f32> {
    Vec3::new(
        anchor.x + hazard.offset[0],
        anchor.y + hazard.offset[1],
        anchor.z,
    )
}

/// True when a target stands inside the hazard circle.
/// The hazard hurts both the boss and the player.
pub fn arena_hazard_inside(
    hazard: &BossArenaHazardDef,
    anchor: Vec3<f32>,
    target_pos: Vec3<f32>,
) -> bool {
    let center = arena_hazard_pos(hazard, anchor);
    let dx = target_pos.x - center.x;
    let dy = target_pos.y - center.y;
    dx * dx + dy * dy <= hazard.radius * hazard.radius
}

/// True when the hazard pulse timer is due.
pub fn arena_hazard_pulse_due(now: f64, next_pulse: f64) -> bool { now >= next_pulse }

/// One native hazard row. The server damages players inside the realm biome
/// and the HUD shows the warning line while they stay inside.
#[derive(Clone, Copy, Debug)]
pub struct RealmHazardDef {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: RealmHazardKind,
    pub warning: &'static str,
    pub damage_per_tick: f32,
    pub tick_secs: f64,
    /// Carrying this item protects the player from the hazard.
    pub ward_item: &'static str,
    /// A safe spot inside the realm where the hazard does not damage.
    pub shelter_pos: [i32; 2],
    pub shelter_radius: f32,
}

/// True when a position is inside the hazard's safe shelter circle.
pub fn hazard_sheltered(hazard: &RealmHazardDef, pos: Vec2<f32>) -> bool {
    let dx = pos.x - hazard.shelter_pos[0] as f32;
    let dy = pos.y - hazard.shelter_pos[1] as f32;
    dx * dx + dy * dy <= hazard.shelter_radius * hazard.shelter_radius
}

/// One mineable or harvestable resource node unique to a realm.
#[derive(Clone, Copy, Debug)]
pub struct RealmNodeDef {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    /// Item dropped by the node sprite when mined.
    pub item: &'static str,
    /// Existing mineable sprite placed in the realm biome.
    pub sprite: SpriteKind,
    /// World position of the node blocks.
    pub node_pos: [i32; 2],
    /// World position of the node's place marker on the map.
    pub marker_pos: [i32; 2],
}

/// One realm row. `biome_radius` of zero marks a legacy realm whose biome layer
/// is the normal world; new realms paint their own palette and population.
#[derive(Clone, Copy, Debug)]
pub struct RealmDef {
    pub id: &'static str,
    pub name: &'static str,
    /// Realm tier. Boss and mob levels sit near this number.
    pub tier: u16,
    pub center: [i32; 2],
    pub biome_radius: i32,
    pub palette: RealmPaletteDef,
    pub mobs: &'static [RealmMobDef],
    pub node: Option<RealmNodeDef>,
    pub hazard: Option<RealmHazardDef>,
}

/// Drop list for one realm mob type.
#[derive(Clone, Copy, Debug)]
pub struct RealmMobDropDef {
    pub mob_id: &'static str,
    pub drops: &'static [&'static str],
}

#[allow(dead_code)]
const DROWNED_MERIDIAN_MOBS: [RealmMobDef; 10] = [
    RealmMobDef {
        id: "drowned_snapper",
        name: "Drowned Snapper",
        entity_config: "common.entity.wild.aggressive.reefsnapper",
        level: 43,
        roam_radius: 26.0,
        aggro_radius: 14.0,
        scale: 1.05,
    },
    RealmMobDef {
        id: "tide_crocodile",
        name: "Tide Crocodile",
        entity_config: "common.entity.wild.aggressive.sea_crocodile",
        level: 44,
        roam_radius: 30.0,
        aggro_radius: 16.0,
        scale: 1.1,
    },
    RealmMobDef {
        id: "sahagin_raider",
        name: "Sahagin Raider",
        entity_config: "common.entity.dungeon.sahagin.spearman",
        level: 44,
        roam_radius: 24.0,
        aggro_radius: 15.0,
        scale: 1.0,
    },
    RealmMobDef {
        id: "sahagin_tidecaller",
        name: "Sahagin Tidecaller",
        entity_config: "common.entity.dungeon.sahagin.sorcerer",
        level: 46,
        roam_radius: 22.0,
        aggro_radius: 18.0,
        scale: 1.0,
    },
    RealmMobDef {
        id: "sahagin_brute",
        name: "Sahagin Brute",
        entity_config: "common.entity.dungeon.sahagin.tidalwarrior",
        level: 47,
        roam_radius: 26.0,
        aggro_radius: 15.0,
        scale: 1.15,
    },
    RealmMobDef {
        id: "sunken_hound",
        name: "Sunken Hound",
        entity_config: "common.entity.wild.aggressive.akhlut",
        level: 45,
        roam_radius: 34.0,
        aggro_radius: 17.0,
        scale: 1.1,
    },
    RealmMobDef {
        id: "deep_one",
        name: "Deep One",
        entity_config: "common.entity.dungeon.sea_chapel.dagonite",
        level: 46,
        roam_radius: 25.0,
        aggro_radius: 15.0,
        scale: 1.0,
    },
    RealmMobDef {
        id: "coral_golem",
        name: "Coral Golem",
        entity_config: "common.entity.dungeon.sea_chapel.coralgolem",
        level: 48,
        roam_radius: 20.0,
        aggro_radius: 14.0,
        scale: 1.1,
    },
    RealmMobDef {
        id: "meridian_wyvern",
        name: "Meridian Wyvern",
        entity_config: "common.entity.wild.aggressive.seawyvern",
        level: 48,
        roam_radius: 40.0,
        aggro_radius: 22.0,
        scale: 1.15,
    },
    RealmMobDef {
        id: "drowned_hydra",
        name: "Drowned Hydra",
        entity_config: "common.entity.wild.aggressive.hydra",
        level: 49,
        roam_radius: 30.0,
        aggro_radius: 20.0,
        scale: 1.2,
    },
];

#[allow(dead_code)]
const STORMFALL_CRAGS_MOBS: [RealmMobDef; 10] = [
    RealmMobDef {
        id: "crag_roc",
        name: "Crag Roc",
        entity_config: "common.entity.wild.aggressive.roc",
        level: 55,
        roam_radius: 42.0,
        aggro_radius: 20.0,
        scale: 1.2,
    },
    RealmMobDef {
        id: "ash_hound",
        name: "Ash Hound",
        entity_config: "common.entity.wild.aggressive.wolf",
        level: 55,
        roam_radius: 32.0,
        aggro_radius: 17.0,
        scale: 1.2,
    },
    RealmMobDef {
        id: "storm_saurok",
        name: "Storm Saurok",
        entity_config: "common.entity.wild.aggressive.mighty_saurok",
        level: 57,
        roam_radius: 28.0,
        aggro_radius: 18.0,
        scale: 1.15,
    },
    RealmMobDef {
        id: "ash_troll",
        name: "Ash Troll",
        entity_config: "common.entity.wild.aggressive.cave_troll",
        level: 57,
        roam_radius: 26.0,
        aggro_radius: 16.0,
        scale: 1.2,
    },
    RealmMobDef {
        id: "thunder_ogre",
        name: "Thunder Ogre",
        entity_config: "common.entity.wild.aggressive.ogre",
        level: 58,
        roam_radius: 24.0,
        aggro_radius: 16.0,
        scale: 1.25,
    },
    RealmMobDef {
        id: "cinder_drake",
        name: "Cinder Drake",
        entity_config: "common.entity.wild.aggressive.lavadrake",
        level: 59,
        roam_radius: 36.0,
        aggro_radius: 21.0,
        scale: 1.2,
    },
    RealmMobDef {
        id: "crag_wendigo",
        name: "Crag Wendigo",
        entity_config: "common.entity.wild.aggressive.wendigo",
        level: 58,
        roam_radius: 30.0,
        aggro_radius: 19.0,
        scale: 1.15,
    },
    RealmMobDef {
        id: "storm_tusker",
        name: "Storm Tusker",
        entity_config: "common.entity.wild.aggressive.tursus",
        level: 59,
        roam_radius: 32.0,
        aggro_radius: 18.0,
        scale: 1.25,
    },
    RealmMobDef {
        id: "thunder_cyclops",
        name: "Thunder Cyclops",
        entity_config: "common.entity.wild.aggressive.cyclops",
        level: 60,
        roam_radius: 26.0,
        aggro_radius: 17.0,
        scale: 1.25,
    },
    RealmMobDef {
        id: "storm_drake",
        name: "Storm Drake",
        entity_config: "common.entity.wild.aggressive.cloudwyvern",
        level: 61,
        roam_radius: 40.0,
        aggro_radius: 23.0,
        scale: 1.25,
    },
];

const HEARTHWAKE_NODE: RealmNodeDef = RealmNodeDef {
    id: "hearthwake_ember_ruby",
    name: "Hearthwake Ember Ruby",
    description: "An ember-red ruby cluster in the Hearthwake woodland. Mine it with a pick.",
    item: "common.items.mineral.gem.ruby",
    sprite: SpriteKind::Ruby,
    node_pos: [120, 112],
    marker_pos: [120, 112],
};

const CINDERFALL_NODE: RealmNodeDef = RealmNodeDef {
    id: "cinderfall_ember_topaz",
    name: "Cinderfall Ember Topaz",
    description: "A heat-scarred topaz seam in the Cinderfall ashland. Mine it with a pick.",
    item: "common.items.mineral.gem.topaz",
    sprite: SpriteKind::Topaz,
    node_pos: [228, 146],
    marker_pos: [228, 146],
};

const BROKEN_THRONE_NODE: RealmNodeDef = RealmNodeDef {
    id: "crownless_emerald_vein",
    name: "Crownless Emerald Vein",
    description: "Green emerald crystals in the Broken Throne ruins. Mine them with a pick.",
    item: "common.items.mineral.gem.emerald",
    sprite: SpriteKind::Emerald,
    node_pos: [252, 238],
    marker_pos: [252, 238],
};

const DAWN_NODE: RealmNodeDef = RealmNodeDef {
    id: "dawnlit_sun_amethyst",
    name: "Dawnlit Sun Amethyst",
    description: "Violet amethyst crystals glow in the Dawnlit golden fields. Mine them with a pick.",
    item: "common.items.mineral.gem.amethyst",
    sprite: SpriteKind::Amethyst,
    node_pos: [338, 204],
    marker_pos: [338, 204],
};

const DROWNED_MERIDIAN_NODE: RealmNodeDef = RealmNodeDef {
    id: "drowned_sapphire_cluster",
    name: "Drowned Sapphire Cluster",
    description: "A barnacle-crusted sapphire cluster on the sunken shore. Mine it with a pick.",
    item: "common.items.mineral.gem.sapphire",
    sprite: SpriteKind::Sapphire,
    node_pos: [384, 232],
    marker_pos: [384, 232],
};

const STORMFALL_CRAGS_NODE: RealmNodeDef = RealmNodeDef {
    id: "stormcobalt_outcrop",
    name: "Stormcobalt Outcrop",
    description: "Cobalt veins split by lightning in the ash crag. Mine it with a pick.",
    item: "common.items.mineral.ore.cobalt",
    sprite: SpriteKind::Cobalt,
    node_pos: [552, 432],
    marker_pos: [552, 432],
};

#[allow(dead_code)]
const FROSTMERE_EXPANSE_MOBS: [RealmMobDef; 10] = [
    RealmMobDef {
        id: "frostfang_stalker",
        name: "Frostfang Stalker",
        entity_config: "common.entity.wild.aggressive.frostfang",
        level: 67,
        roam_radius: 28.0,
        aggro_radius: 18.0,
        scale: 1.15,
    },
    RealmMobDef {
        id: "ice_drake",
        name: "Ice Drake",
        entity_config: "common.entity.wild.aggressive.icedrake",
        level: 69,
        roam_radius: 36.0,
        aggro_radius: 21.0,
        scale: 1.25,
    },
    RealmMobDef {
        id: "rime_ogre",
        name: "Rime Ogre",
        entity_config: "common.entity.wild.aggressive.ogre",
        level: 69,
        roam_radius: 24.0,
        aggro_radius: 16.0,
        scale: 1.2,
    },
    RealmMobDef {
        id: "snow_leopard",
        name: "Snow Leopard",
        entity_config: "common.entity.wild.aggressive.snow_leopard",
        level: 67,
        roam_radius: 30.0,
        aggro_radius: 19.0,
        scale: 1.15,
    },
    RealmMobDef {
        id: "frost_troll",
        name: "Frost Troll",
        entity_config: "common.entity.wild.aggressive.cave_troll",
        level: 70,
        roam_radius: 26.0,
        aggro_radius: 17.0,
        scale: 1.25,
    },
    RealmMobDef {
        id: "glacier_yeti",
        name: "Glacier Yeti",
        entity_config: "common.entity.dungeon.adlet.yeti",
        level: 71,
        roam_radius: 32.0,
        aggro_radius: 20.0,
        scale: 1.35,
    },
    RealmMobDef {
        id: "frost_wyvern",
        name: "Frost Wyvern",
        entity_config: "common.entity.wild.aggressive.frostwyvern",
        level: 72,
        roam_radius: 40.0,
        aggro_radius: 23.0,
        scale: 1.3,
    },
    RealmMobDef {
        id: "rime_cyclops",
        name: "Rime Cyclops",
        entity_config: "common.entity.wild.aggressive.cyclops",
        level: 71,
        roam_radius: 26.0,
        aggro_radius: 17.0,
        scale: 1.3,
    },
    RealmMobDef {
        id: "ice_saurok",
        name: "Ice Saurok",
        entity_config: "common.entity.wild.aggressive.mighty_saurok",
        level: 72,
        roam_radius: 28.0,
        aggro_radius: 18.0,
        scale: 1.2,
    },
    RealmMobDef {
        id: "aurora_wendigo",
        name: "Aurora Wendigo",
        entity_config: "common.entity.wild.aggressive.wendigo",
        level: 73,
        roam_radius: 34.0,
        aggro_radius: 21.0,
        scale: 1.25,
    },
];

#[allow(dead_code)]
const EMBERWASTE_CALDERA_MOBS: [RealmMobDef; 10] = [
    RealmMobDef {
        id: "magma_hound",
        name: "Magma Hound",
        entity_config: "common.entity.wild.aggressive.wolf",
        level: 79,
        roam_radius: 30.0,
        aggro_radius: 19.0,
        scale: 1.25,
    },
    RealmMobDef {
        id: "lava_drake",
        name: "Lava Drake",
        entity_config: "common.entity.wild.aggressive.lavadrake",
        level: 82,
        roam_radius: 38.0,
        aggro_radius: 22.0,
        scale: 1.35,
    },
    RealmMobDef {
        id: "ash_ogre",
        name: "Ash Ogre",
        entity_config: "common.entity.wild.aggressive.ogre",
        level: 80,
        roam_radius: 25.0,
        aggro_radius: 17.0,
        scale: 1.3,
    },
    RealmMobDef {
        id: "ember_cyclops",
        name: "Ember Cyclops",
        entity_config: "common.entity.wild.aggressive.cyclops",
        level: 83,
        roam_radius: 27.0,
        aggro_radius: 18.0,
        scale: 1.4,
    },
    RealmMobDef {
        id: "cinder_saurok",
        name: "Cinder Saurok",
        entity_config: "common.entity.wild.aggressive.mighty_saurok",
        level: 82,
        roam_radius: 30.0,
        aggro_radius: 20.0,
        scale: 1.25,
    },
    RealmMobDef {
        id: "basalt_troll",
        name: "Basalt Troll",
        entity_config: "common.entity.wild.aggressive.cave_troll",
        level: 81,
        roam_radius: 27.0,
        aggro_radius: 18.0,
        scale: 1.35,
    },
    RealmMobDef {
        id: "inferno_hydra",
        name: "Inferno Hydra",
        entity_config: "common.entity.wild.aggressive.hydra",
        level: 84,
        roam_radius: 42.0,
        aggro_radius: 24.0,
        scale: 1.35,
    },
    RealmMobDef {
        id: "caldera_lizard",
        name: "Caldera Lizard",
        entity_config: "common.entity.wild.aggressive.sunlizard",
        level: 80,
        roam_radius: 32.0,
        aggro_radius: 20.0,
        scale: 1.3,
    },
    RealmMobDef {
        id: "pyre_roc",
        name: "Pyre Roc",
        entity_config: "common.entity.wild.aggressive.roc",
        level: 83,
        roam_radius: 40.0,
        aggro_radius: 23.0,
        scale: 1.7,
    },
    RealmMobDef {
        id: "cinder_wendigo",
        name: "Cinder Wendigo",
        entity_config: "common.entity.wild.aggressive.wendigo",
        level: 85,
        roam_radius: 36.0,
        aggro_radius: 22.0,
        scale: 1.35,
    },
];

#[allow(dead_code)]
const STARFALL_STEPPE_MOBS: [RealmMobDef; 10] = [
    RealmMobDef {
        id: "starfall_hound",
        name: "Starfall Hound",
        entity_config: "common.entity.wild.aggressive.wolf",
        level: 91,
        roam_radius: 28.0,
        aggro_radius: 18.0,
        scale: 1.5,
    },
    RealmMobDef {
        id: "steppe_roc",
        name: "Steppe Roc",
        entity_config: "common.entity.wild.aggressive.roc",
        level: 93,
        roam_radius: 40.0,
        aggro_radius: 23.0,
        scale: 1.75,
    },
    RealmMobDef {
        id: "thunder_tusker",
        name: "Thunder Tusker",
        entity_config: "common.entity.wild.aggressive.tursus",
        level: 93,
        roam_radius: 32.0,
        aggro_radius: 19.0,
        scale: 1.65,
    },
    RealmMobDef {
        id: "starfall_wyvern",
        name: "Starfall Wyvern",
        entity_config: "common.entity.wild.aggressive.cloudwyvern",
        level: 95,
        roam_radius: 40.0,
        aggro_radius: 24.0,
        scale: 1.75,
    },
    RealmMobDef {
        id: "void_ogre",
        name: "Void Ogre",
        entity_config: "common.entity.wild.aggressive.ogre",
        level: 93,
        roam_radius: 26.0,
        aggro_radius: 17.0,
        scale: 1.65,
    },
    RealmMobDef {
        id: "meteor_cyclops",
        name: "Meteor Cyclops",
        entity_config: "common.entity.wild.aggressive.cyclops",
        level: 94,
        roam_radius: 28.0,
        aggro_radius: 18.0,
        scale: 1.7,
    },
    RealmMobDef {
        id: "starfall_saurok",
        name: "Starfall Saurok",
        entity_config: "common.entity.wild.aggressive.mighty_saurok",
        level: 95,
        roam_radius: 30.0,
        aggro_radius: 20.0,
        scale: 1.6,
    },
    RealmMobDef {
        id: "aurora_drake",
        name: "Aurora Drake",
        entity_config: "common.entity.wild.aggressive.flamewyvern",
        level: 96,
        roam_radius: 42.0,
        aggro_radius: 25.0,
        scale: 1.75,
    },
    RealmMobDef {
        id: "steppe_yeti",
        name: "Steppe Yeti",
        entity_config: "common.entity.dungeon.adlet.yeti",
        level: 94,
        roam_radius: 32.0,
        aggro_radius: 20.0,
        scale: 1.85,
    },
    RealmMobDef {
        id: "eclipse_wendigo",
        name: "Eclipse Wendigo",
        entity_config: "common.entity.wild.aggressive.wendigo",
        level: 97,
        roam_radius: 36.0,
        aggro_radius: 22.0,
        scale: 1.65,
    },
];

#[allow(dead_code)]
const UNMADE_MOBS: [RealmMobDef; 10] = [
    RealmMobDef {
        id: "hollow_hound",
        name: "Hollow Hound",
        entity_config: "common.entity.wild.aggressive.wolf",
        level: 103,
        roam_radius: 30.0,
        aggro_radius: 20.0,
        scale: 1.75,
    },
    RealmMobDef {
        id: "void_wyvern",
        name: "Void Wyvern",
        entity_config: "common.entity.wild.aggressive.cloudwyvern",
        level: 105,
        roam_radius: 42.0,
        aggro_radius: 25.0,
        scale: 1.95,
    },
    RealmMobDef {
        id: "unmade_ogre",
        name: "Unmade Ogre",
        entity_config: "common.entity.wild.aggressive.ogre",
        level: 104,
        roam_radius: 28.0,
        aggro_radius: 19.0,
        scale: 1.85,
    },
    RealmMobDef {
        id: "rift_cyclops",
        name: "Rift Cyclops",
        entity_config: "common.entity.wild.aggressive.cyclops",
        level: 106,
        roam_radius: 30.0,
        aggro_radius: 20.0,
        scale: 1.9,
    },
    RealmMobDef {
        id: "night_saurok",
        name: "Night Saurok",
        entity_config: "common.entity.wild.aggressive.mighty_saurok",
        level: 105,
        roam_radius: 32.0,
        aggro_radius: 21.0,
        scale: 1.8,
    },
    RealmMobDef {
        id: "abyss_troll",
        name: "Abyss Troll",
        entity_config: "common.entity.wild.aggressive.cave_troll",
        level: 104,
        roam_radius: 28.0,
        aggro_radius: 19.0,
        scale: 1.85,
    },
    RealmMobDef {
        id: "void_hydra",
        name: "Void Hydra",
        entity_config: "common.entity.wild.aggressive.hydra",
        level: 107,
        roam_radius: 44.0,
        aggro_radius: 26.0,
        scale: 1.8,
    },
    RealmMobDef {
        id: "rift_lizard",
        name: "Rift Lizard",
        entity_config: "common.entity.wild.aggressive.sunlizard",
        level: 104,
        roam_radius: 34.0,
        aggro_radius: 21.0,
        scale: 1.85,
    },
    RealmMobDef {
        id: "dread_roc",
        name: "Dread Roc",
        entity_config: "common.entity.wild.aggressive.roc",
        level: 106,
        roam_radius: 44.0,
        aggro_radius: 26.0,
        scale: 2.05,
    },
    RealmMobDef {
        id: "unmade_wendigo",
        name: "Unmade Wendigo",
        entity_config: "common.entity.wild.aggressive.wendigo",
        level: 109,
        roam_radius: 38.0,
        aggro_radius: 24.0,
        scale: 1.95,
    },
];

/// Drops owned by the realm mob rows. Each mob type has its own list.
pub const REALM_MOB_DROPS: &[RealmMobDropDef] = &[
    RealmMobDropDef {
        mob_id: "frostfang_stalker",
        drops: &[
            "common.items.crafting_ing.leather.thick_leather",
            "common.items.crafting_ing.glacial_crystal",
        ],
    },
    RealmMobDropDef {
        mob_id: "ice_drake",
        drops: &[
            "common.items.crafting_ing.glacial_crystal",
            "common.items.mineral.gem.diamond",
        ],
    },
    RealmMobDropDef {
        mob_id: "rime_ogre",
        drops: &[
            "common.items.crafting_ing.leather.thick_leather",
            "common.items.crafting_ing.stones",
        ],
    },
    RealmMobDropDef {
        mob_id: "snow_leopard",
        drops: &[
            "common.items.crafting_ing.leather.thick_leather",
            "common.items.consumable.potion_minor",
        ],
    },
    RealmMobDropDef {
        mob_id: "frost_troll",
        drops: &[
            "common.items.crafting_ing.glacial_crystal",
            "common.items.crafting_ing.stones",
        ],
    },
    RealmMobDropDef {
        mob_id: "glacier_yeti",
        drops: &[
            "common.items.crafting_ing.leather.thick_leather",
            "common.items.crafting_ing.glacial_crystal",
            "common.items.crafting_ing.stones",
        ],
    },
    RealmMobDropDef {
        mob_id: "frost_wyvern",
        drops: &[
            "common.items.crafting_ing.glacial_crystal",
            "common.items.mineral.gem.diamond",
            "common.items.consumable.potion_minor",
        ],
    },
    RealmMobDropDef {
        mob_id: "rime_cyclops",
        drops: &[
            "common.items.crafting_ing.stones",
            "common.items.mineral.gem.diamond",
        ],
    },
    RealmMobDropDef {
        mob_id: "ice_saurok",
        drops: &[
            "common.items.consumable.potion_minor",
            "common.items.crafting_ing.glacial_crystal",
            "common.items.crafting_ing.stones",
        ],
    },
    RealmMobDropDef {
        mob_id: "aurora_wendigo",
        drops: &[
            "common.items.crafting_ing.glacial_crystal",
            "common.items.consumable.potion_minor",
        ],
    },
    RealmMobDropDef {
        mob_id: "magma_hound",
        drops: &[
            "common.items.crafting_ing.leather.thick_leather",
            "common.items.mineral.ore.bloodstone",
        ],
    },
    RealmMobDropDef {
        mob_id: "lava_drake",
        drops: &[
            "common.items.mineral.ore.bloodstone",
            "common.items.mineral.ore.cobalt",
        ],
    },
    RealmMobDropDef {
        mob_id: "ash_ogre",
        drops: &[
            "common.items.crafting_ing.stones",
            "common.items.mineral.ore.bloodstone",
        ],
    },
    RealmMobDropDef {
        mob_id: "ember_cyclops",
        drops: &[
            "common.items.mineral.ore.bloodstone",
            "common.items.consumable.potion_minor",
        ],
    },
    RealmMobDropDef {
        mob_id: "cinder_saurok",
        drops: &[
            "common.items.mineral.ore.cobalt",
            "common.items.consumable.potion_minor",
        ],
    },
    RealmMobDropDef {
        mob_id: "basalt_troll",
        drops: &[
            "common.items.crafting_ing.stones",
            "common.items.mineral.ore.cobalt",
        ],
    },
    RealmMobDropDef {
        mob_id: "inferno_hydra",
        drops: &[
            "common.items.mineral.ore.bloodstone",
            "common.items.consumable.potion_minor",
            "common.items.mineral.ore.cobalt",
        ],
    },
    RealmMobDropDef {
        mob_id: "caldera_lizard",
        drops: &[
            "common.items.crafting_ing.leather.thick_leather",
            "common.items.mineral.ore.bloodstone",
            "common.items.consumable.potion_minor",
        ],
    },
    RealmMobDropDef {
        mob_id: "pyre_roc",
        drops: &[
            "common.items.mineral.ore.bloodstone",
            "common.items.mineral.ore.cobalt",
            "common.items.crafting_ing.leather.thick_leather",
        ],
    },
    RealmMobDropDef {
        mob_id: "cinder_wendigo",
        drops: &[
            "common.items.mineral.ore.bloodstone",
            "common.items.consumable.potion_minor",
            "common.items.crafting_ing.stones",
        ],
    },
    RealmMobDropDef {
        mob_id: "starfall_hound",
        drops: &[
            "common.items.mineral.gem.amethyst",
            "common.items.crafting_ing.leather.thick_leather",
        ],
    },
    RealmMobDropDef {
        mob_id: "steppe_roc",
        drops: &[
            "common.items.crafting_ing.leather.thick_leather",
            "common.items.crafting_ing.stones",
            "common.items.crafting_ing.dwarven_battery",
        ],
    },
    RealmMobDropDef {
        mob_id: "thunder_tusker",
        drops: &[
            "common.items.mineral.gem.amethyst",
            "common.items.mineral.ore.cobalt",
        ],
    },
    RealmMobDropDef {
        mob_id: "starfall_wyvern",
        drops: &[
            "common.items.crafting_ing.glacial_crystal",
            "common.items.mineral.gem.amethyst",
            "common.items.mineral.gem.diamond",
        ],
    },
    RealmMobDropDef {
        mob_id: "void_ogre",
        drops: &[
            "common.items.crafting_ing.stones",
            "common.items.mineral.ore.cobalt",
            "common.items.crafting_ing.dwarven_battery",
        ],
    },
    RealmMobDropDef {
        mob_id: "meteor_cyclops",
        drops: &[
            "common.items.mineral.ore.cobalt",
            "common.items.mineral.gem.amethyst",
            "common.items.consumable.potion_minor",
        ],
    },
    RealmMobDropDef {
        mob_id: "starfall_saurok",
        drops: &[
            "common.items.crafting_ing.dwarven_battery",
            "common.items.consumable.potion_minor",
            "common.items.crafting_ing.leather.thick_leather",
        ],
    },
    RealmMobDropDef {
        mob_id: "aurora_drake",
        drops: &[
            "common.items.mineral.gem.diamond",
            "common.items.crafting_ing.glacial_crystal",
            "common.items.mineral.gem.amethyst",
        ],
    },
    RealmMobDropDef {
        mob_id: "steppe_yeti",
        drops: &[
            "common.items.crafting_ing.leather.thick_leather",
            "common.items.crafting_ing.stones",
            "common.items.crafting_ing.glacial_crystal",
        ],
    },
    RealmMobDropDef {
        mob_id: "eclipse_wendigo",
        drops: &[
            "common.items.mineral.gem.amethyst",
            "common.items.mineral.gem.diamond",
            "common.items.consumable.potion_minor",
        ],
    },
    RealmMobDropDef {
        mob_id: "hollow_hound",
        drops: &[
            "common.items.crafting_ing.leather.thick_leather",
            "common.items.mineral.ore.velorite",
        ],
    },
    RealmMobDropDef {
        mob_id: "void_wyvern",
        drops: &[
            "common.items.mineral.ore.velorite",
            "common.items.crafting_ing.brinestone",
            "common.items.mineral.ore.cobalt",
        ],
    },
    RealmMobDropDef {
        mob_id: "unmade_ogre",
        drops: &[
            "common.items.crafting_ing.stones",
            "common.items.mineral.ore.velorite",
            "common.items.mineral.ore.bloodstone",
        ],
    },
    RealmMobDropDef {
        mob_id: "rift_cyclops",
        drops: &[
            "common.items.mineral.ore.bloodstone",
            "common.items.mineral.ore.cobalt",
            "common.items.mineral.gem.diamond",
        ],
    },
    RealmMobDropDef {
        mob_id: "night_saurok",
        drops: &[
            "common.items.crafting_ing.brinestone",
            "common.items.crafting_ing.leather.thick_leather",
            "common.items.consumable.potion_minor",
        ],
    },
    RealmMobDropDef {
        mob_id: "abyss_troll",
        drops: &[
            "common.items.crafting_ing.stones",
            "common.items.mineral.ore.velorite",
            "common.items.crafting_ing.leather.thick_leather",
        ],
    },
    RealmMobDropDef {
        mob_id: "void_hydra",
        drops: &[
            "common.items.mineral.ore.velorite",
            "common.items.mineral.ore.bloodstone",
            "common.items.crafting_ing.brinestone",
        ],
    },
    RealmMobDropDef {
        mob_id: "rift_lizard",
        drops: &[
            "common.items.mineral.ore.cobalt",
            "common.items.crafting_ing.leather.thick_leather",
            "common.items.mineral.ore.velorite",
        ],
    },
    RealmMobDropDef {
        mob_id: "dread_roc",
        drops: &[
            "common.items.mineral.gem.diamond",
            "common.items.crafting_ing.leather.thick_leather",
            "common.items.crafting_ing.brinestone",
        ],
    },
    RealmMobDropDef {
        mob_id: "unmade_wendigo",
        drops: &[
            "common.items.mineral.ore.velorite",
            "common.items.mineral.ore.bloodstone",
            "common.items.consumable.potion_minor",
        ],
    },
];

const FROSTMERE_EXPANSE_NODE: RealmNodeDef = RealmNodeDef {
    id: "frostmere_diamond_vein",
    name: "Frostmere Diamond Vein",
    description: "Clear diamond crystals locked in blue ice. Mine them with a pick.",
    item: "common.items.mineral.gem.diamond",
    sprite: SpriteKind::Diamond,
    node_pos: [648, 328],
    marker_pos: [648, 328],
};

const EMBERWASTE_CALDERA_NODE: RealmNodeDef = RealmNodeDef {
    id: "emberwaste_bloodstone_seam",
    name: "Emberwaste Bloodstone Seam",
    description: "Red bloodstone glows in the hot basalt. Mine it with a pick.",
    item: "common.items.mineral.ore.bloodstone",
    sprite: SpriteKind::Bloodstone,
    node_pos: [808, 448],
    marker_pos: [808, 448],
};

const FROSTMERE_EXPANSE_HAZARD: RealmHazardDef = RealmHazardDef {
    id: "freeze",
    name: "Killing Frost",
    kind: RealmHazardKind::Freeze,
    warning: "Warning: killing frost drains your health. Carry a dwarven battery or stay near a gate!",
    damage_per_tick: 8.0,
    tick_secs: 2.0,
    ward_item: "common.items.crafting_ing.dwarven_battery",
    shelter_pos: [688, 408],
    shelter_radius: 18.0,
};

const EMBERWASTE_CALDERA_HAZARD: RealmHazardDef = RealmHazardDef {
    id: "heat",
    name: "Caldera Heat",
    kind: RealmHazardKind::Heat,
    warning: "Warning: caldera heat burns you. Carry brinestone or stay near a gate!",
    damage_per_tick: 10.0,
    tick_secs: 2.0,
    ward_item: "common.items.crafting_ing.brinestone",
    shelter_pos: [760, 564],
    shelter_radius: 18.0,
};

const STARFALL_STEPPE_NODE: RealmNodeDef = RealmNodeDef {
    id: "starfall_starstone_outcrop",
    name: "Starfall Starstone Outcrop",
    description: "Violet starstone glows in the night rock. Mine it with a pick.",
    item: "common.items.mineral.gem.amethyst",
    sprite: SpriteKind::Amethyst,
    node_pos: [800, 232],
    marker_pos: [800, 232],
};

const UNMADE_NODE: RealmNodeDef = RealmNodeDef {
    id: "unmade_velorite_heart",
    name: "Unmade Velorite Heart",
    description: "Dark velorite pulses in the broken ground. Mine it with a pick.",
    item: "common.items.mineral.ore.velorite",
    sprite: SpriteKind::Velorite,
    node_pos: [560, 672],
    marker_pos: [560, 672],
};

const STARFALL_STATIC_HAZARD: RealmHazardDef = RealmHazardDef {
    id: "starfall_static",
    name: "Starfall Static",
    kind: RealmHazardKind::Shock,
    warning: "Warning: starfall static shocks you. Carry a dwarven battery or stay near a gate!",
    damage_per_tick: 12.0,
    tick_secs: 2.0,
    ward_item: "common.items.crafting_ing.dwarven_battery",
    shelter_pos: [808, 168],
    shelter_radius: 18.0,
};

const UNMADE_VOID_TIDE_HAZARD: RealmHazardDef = RealmHazardDef {
    id: "void_tide",
    name: "Void Tide",
    kind: RealmHazardKind::Drown,
    warning: "Warning: void tide drowns you. Carry brinestone or stay near a gate!",
    damage_per_tick: 15.0,
    tick_secs: 2.0,
    ward_item: "common.items.crafting_ing.brinestone",
    shelter_pos: [552, 624],
    shelter_radius: 18.0,
};

/// All realm rows: name, tier, palette, biome layer centre and population.
pub const REALMS: &[RealmDef] = &[
    RealmDef {
        id: "hearthwake_reach",
        name: REALM_HEARTHWAKE,
        tier: 8,
        center: [104, 96],
        biome_radius: 95,
        palette: RealmPaletteDef {
            floor: [104, 90, 68],
            stone: [124, 110, 90],
            dark: [80, 70, 58],
            accent: [168, 132, 82],
            wood: [96, 66, 40],
            glow: [255, 180, 84],
            ruin: [96, 94, 80],
        },
        mobs: &crate::realm_content::HEARTHWAKE_MOBS,
        node: Some(HEARTHWAKE_NODE),
        hazard: None,
    },
    RealmDef {
        id: "cinderfall_marches",
        name: REALM_CINDERFALL,
        tier: 16,
        center: [208, 160],
        biome_radius: 0,
        palette: RealmPaletteDef {
            floor: [66, 58, 56],
            stone: [82, 70, 66],
            dark: [44, 40, 40],
            accent: [142, 62, 42],
            wood: [68, 46, 36],
            glow: [255, 100, 40],
            ruin: [64, 58, 56],
        },
        mobs: &crate::realm_content::CINDERFALL_MOBS,
        node: Some(CINDERFALL_NODE),
        hazard: None,
    },
    RealmDef {
        id: "broken_throne",
        name: REALM_BROKEN_THRONE,
        tier: 25,
        center: [272, 224],
        biome_radius: 0,
        palette: RealmPaletteDef {
            floor: [68, 78, 90],
            stone: [90, 104, 120],
            dark: [48, 58, 70],
            accent: [126, 148, 172],
            wood: [60, 68, 80],
            glow: [146, 224, 255],
            ruin: [76, 88, 102],
        },
        mobs: &crate::realm_content::BROKEN_THRONE_MOBS,
        node: Some(BROKEN_THRONE_NODE),
        hazard: None,
    },
    RealmDef {
        id: "new_dawn",
        name: REALM_DAWN,
        tier: 35,
        center: [320, 192],
        biome_radius: 0,
        palette: RealmPaletteDef {
            floor: [154, 132, 90],
            stone: [184, 160, 110],
            dark: [116, 96, 64],
            accent: [224, 188, 102],
            wood: [132, 96, 52],
            glow: [255, 238, 154],
            ruin: [166, 146, 104],
        },
        mobs: &crate::realm_content::DAWN_MOBS,
        node: Some(DAWN_NODE),
        hazard: None,
    },
    RealmDef {
        id: "drowned_meridian",
        name: REALM_DROWNED_MERIDIAN,
        tier: 46,
        center: [440, 224],
        biome_radius: 95,
        palette: RealmPaletteDef {
            floor: [62, 96, 96],
            stone: [78, 114, 118],
            dark: [38, 62, 70],
            accent: [146, 196, 188],
            wood: [66, 78, 64],
            glow: [118, 242, 224],
            ruin: [104, 126, 122],
        },
        mobs: &crate::realm_content::DROWNED_MOBS,
        node: Some(DROWNED_MERIDIAN_NODE),
        hazard: None,
    },
    RealmDef {
        id: "stormfall_crags",
        name: REALM_STORMFALL,
        tier: 58,
        center: [520, 392],
        biome_radius: 95,
        palette: RealmPaletteDef {
            floor: [74, 70, 82],
            stone: [96, 90, 108],
            dark: [44, 40, 54],
            accent: [150, 116, 188],
            wood: [70, 58, 62],
            glow: [188, 154, 255],
            ruin: [88, 82, 98],
        },
        mobs: &crate::realm_content::STORMFALL_MOBS,
        node: Some(STORMFALL_CRAGS_NODE),
        hazard: None,
    },
    RealmDef {
        id: "frostmere_expanse",
        name: REALM_FROSTMERE,
        tier: 70,
        center: [700, 320],
        biome_radius: 90,
        palette: RealmPaletteDef {
            floor: [176, 198, 210],
            stone: [196, 218, 228],
            dark: [92, 124, 146],
            accent: [122, 198, 232],
            wood: [112, 130, 142],
            glow: [190, 246, 255],
            ruin: [154, 176, 192],
        },
        mobs: &crate::realm_content::FROSTMERE_MOBS,
        node: Some(FROSTMERE_EXPANSE_NODE),
        hazard: Some(FROSTMERE_EXPANSE_HAZARD),
    },
    RealmDef {
        id: "emberwaste_caldera",
        name: REALM_EMBERWASTE,
        tier: 82,
        center: [780, 480],
        biome_radius: 90,
        palette: RealmPaletteDef {
            floor: [78, 42, 36],
            stone: [96, 58, 48],
            dark: [44, 24, 22],
            accent: [198, 86, 42],
            wood: [70, 42, 30],
            glow: [255, 146, 60],
            ruin: [102, 66, 56],
        },
        mobs: &crate::realm_content::EMBERWASTE_MOBS,
        node: Some(EMBERWASTE_CALDERA_NODE),
        hazard: Some(EMBERWASTE_CALDERA_HAZARD),
    },
    RealmDef {
        id: "starfall_steppe",
        name: REALM_STARFALL,
        tier: 94,
        center: [880, 200],
        biome_radius: 90,
        palette: RealmPaletteDef {
            floor: [58, 54, 86],
            stone: [82, 74, 118],
            dark: [34, 30, 56],
            accent: [156, 128, 232],
            wood: [62, 52, 78],
            glow: [214, 184, 255],
            ruin: [90, 82, 112],
        },
        mobs: &crate::realm_content::STARFALL_MOBS,
        node: Some(STARFALL_STEPPE_NODE),
        hazard: Some(STARFALL_STATIC_HAZARD),
    },
    RealmDef {
        id: "the_unmade",
        name: REALM_UNMADE,
        tier: 106,
        center: [640, 640],
        biome_radius: 90,
        palette: RealmPaletteDef {
            floor: [38, 34, 48],
            stone: [56, 50, 68],
            dark: [20, 18, 28],
            accent: [96, 72, 132],
            wood: [44, 38, 46],
            glow: [128, 232, 220],
            ruin: [68, 60, 80],
        },
        mobs: &crate::realm_content::UNMADE_MOBS,
        node: Some(UNMADE_NODE),
        hazard: Some(UNMADE_VOID_TIDE_HAZARD),
    },
];

pub const REALM_HEARTHWAKE: &str = "Hearthwake Reach";
pub const REALM_CINDERFALL: &str = "Cinderfall Marches";
pub const REALM_BROKEN_THRONE: &str = "The Broken Throne";
pub const REALM_DAWN: &str = "The New Dawn";
pub const REALM_DROWNED_MERIDIAN: &str = "Drowned Meridian";
pub const REALM_STORMFALL: &str = "Stormfall Crags";
pub const REALM_FROSTMERE: &str = "Frostmere Expanse";
pub const REALM_EMBERWASTE: &str = "Emberwaste Caldera";
pub const REALM_STARFALL: &str = "Starfall Steppe";
pub const REALM_UNMADE: &str = "The Unmade";
pub const FINAL_ARENA_NAME: &str = "The Last Arena";
pub const ALL_REALMS: [&str; 10] = [
    REALM_HEARTHWAKE,
    REALM_CINDERFALL,
    REALM_BROKEN_THRONE,
    REALM_DAWN,
    REALM_DROWNED_MERIDIAN,
    REALM_STORMFALL,
    REALM_FROSTMERE,
    REALM_EMBERWASTE,
    REALM_STARFALL,
    REALM_UNMADE,
];

/// Boss rows. Add a row here and the server, world generation, map markers,
/// loot, and tests pick it up without extra match arms.
pub const BOSSES: &[BossDef] = &[
    BossDef {
        id: "ember_tusk",
        name: "Ember-Tusk Boar King",
        description: "A huge boar with ember-hot tusks. It guards the Hearthwake trails.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 6,
        health: 350.0,
        damage: 14.0,
        attack_patterns: &[BossAttack::Melee],
        arena_place: "Ember-Tusk Wallow",
        arena_pos: [96, 64],
        entity_config: "common.entity.bosses.ember_tusk",
        loot_table: "common.loot_tables.bosses.ember_tusk",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 2.6,
    },
    BossDef {
        id: "mire_crone",
        name: "Mire Crone",
        description: "A hunched robed crone who calls hexes from the marsh.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 8,
        health: 450.0,
        damage: 16.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Mire Crone's Hollow",
        arena_pos: [64, 144],
        entity_config: "common.entity.bosses.mire_crone",
        loot_table: "common.loot_tables.bosses.mire_crone",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.3,
    },
    BossDef {
        id: "ashen_warden",
        name: "Ashen Warden",
        description: "An armoured knight in grey ash that guards the First Flame Vault. It holds the Ember Realm Shard and its own smouldering heart.",
        kind: BossKind::StoryBoss,
        realm: REALM_HEARTHWAKE,
        level: 12,
        health: 900.0,
        damage: 22.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "Warden's Ring",
        arena_pos: [160, 80],
        entity_config: "common.entity.bosses.ashen_warden",
        loot_table: "common.loot_tables.bosses.ashen_warden",
        shard_item: Some("common.items.boss_drops.realm_shard_ember"),
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.15,
    },
    BossDef {
        id: "thornback_ravager",
        name: "Thornback Ravager",
        description: "A scarred beast that guards the thorny paths of Hearthwake Reach.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 5,
        health: 280.0,
        damage: 12.0,
        attack_patterns: &[BossAttack::Melee],
        arena_place: "Thornback Den",
        arena_pos: [48, 96],
        entity_config: "common.entity.wild.aggressive.werewolf",
        loot_table: "common.loot_tables.bosses.thornback_ravager",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 1.15,
    },
    BossDef {
        id: "boglight_hexer",
        name: "Boglight Hexer",
        description: "A marsh spellcaster who lights the fog with green hexfire.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 7,
        health: 380.0,
        damage: 15.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Boglight Fen",
        arena_pos: [112, 128],
        entity_config: "common.entity.dungeon.cultist.warlock",
        loot_table: "common.loot_tables.bosses.boglight_hexer",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.2,
    },
    BossDef {
        id: "graveoak_sentinel",
        name: "Graveoak Sentinel",
        description: "An old stone guardian wrapped in roots. It shakes the ground when it strikes.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 10,
        health: 620.0,
        damage: 19.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::GroundSlam],
        arena_place: "Graveoak Grove",
        arena_pos: [128, 48],
        entity_config: "common.entity.dungeon.haniwa.gravewarden",
        loot_table: "common.loot_tables.bosses.graveoak_sentinel",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 0.8,
    },
    BossDef {
        id: "slag_hound",
        name: "Slag Hound Alpha",
        description: "A giant dark hound that hunts the slag pits in a pack.",
        kind: BossKind::MiniBoss,
        realm: REALM_CINDERFALL,
        level: 14,
        health: 700.0,
        damage: 20.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Slag Pits",
        arena_pos: [192, 144],
        entity_config: "common.entity.bosses.slag_hound",
        loot_table: "common.loot_tables.bosses.slag_hound",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 2.0,
    },
    BossDef {
        id: "cinder_colossus",
        name: "Cinder Colossus",
        description: "A burning giant of black rock and fire. It holds the Cinder Realm Shard.",
        kind: BossKind::StoryBoss,
        realm: REALM_CINDERFALL,
        level: 18,
        health: 1600.0,
        damage: 30.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::Ranged,
            BossAttack::GroundSlam,
        ],
        arena_place: "Cinderfall Scar",
        arena_pos: [224, 160],
        entity_config: "common.entity.bosses.cinder_colossus",
        loot_table: "common.loot_tables.bosses.cinder_colossus",
        shard_item: Some("common.items.boss_drops.realm_shard_cinder"),
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Overcharged,
        scale: 0.85,
    },
    BossDef {
        id: "emberfang_stalker",
        name: "Emberfang Stalker",
        description: "A lean wolf with glowing fangs. It hunts the warm ash slopes.",
        kind: BossKind::MiniBoss,
        realm: REALM_CINDERFALL,
        level: 13,
        health: 600.0,
        damage: 18.0,
        attack_patterns: &[BossAttack::Melee],
        arena_place: "Emberfang Ridge",
        arena_pos: [176, 112],
        entity_config: "common.entity.wild.aggressive.wolf",
        loot_table: "common.loot_tables.bosses.emberfang_stalker",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 1.9,
    },
    BossDef {
        id: "slagborn_warlord",
        name: "Slagborn Warlord",
        description: "A burnt warlord in heavy plate. He breaks the ground with his blade.",
        kind: BossKind::MiniBoss,
        realm: REALM_CINDERFALL,
        level: 16,
        health: 900.0,
        damage: 24.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::GroundSlam],
        arena_place: "Slagborn Camp",
        arena_pos: [240, 112],
        entity_config: "common.entity.dungeon.cultist.warlord",
        loot_table: "common.loot_tables.bosses.slagborn_warlord",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.2,
    },
    BossDef {
        id: "cinderbone_oracle",
        name: "Cinderbone Oracle",
        description: "A one-eyed seer of the ash. It throws fire from across the field.",
        kind: BossKind::MiniBoss,
        realm: REALM_CINDERFALL,
        level: 17,
        health: 950.0,
        damage: 25.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Cinderbone Spire",
        arena_pos: [208, 200],
        entity_config: "common.entity.wild.aggressive.cyclops",
        loot_table: "common.loot_tables.bosses.cinderbone_oracle",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.15,
    },
    BossDef {
        id: "pale_duelist",
        name: "Pale Duelist",
        description: "A headless knight in pale armour. It seeks one clean duel.",
        kind: BossKind::MiniBoss,
        realm: REALM_BROKEN_THRONE,
        level: 22,
        health: 1300.0,
        damage: 28.0,
        attack_patterns: &[BossAttack::Melee],
        arena_place: "Pale Court",
        arena_pos: [288, 176],
        entity_config: "common.entity.wild.aggressive.dullahan",
        loot_table: "common.loot_tables.bosses.pale_duelist",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 1.15,
    },
    BossDef {
        id: "crownbreaker_ogre",
        name: "Crownbreaker Ogre",
        description: "A huge ogre that broke the old king's guard. Its hammer crushes stone.",
        kind: BossKind::MiniBoss,
        realm: REALM_BROKEN_THRONE,
        level: 25,
        health: 1800.0,
        damage: 34.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::GroundSlam],
        arena_place: "Crownbreaker Yard",
        arena_pos: [304, 224],
        entity_config: "common.entity.wild.aggressive.ogre",
        loot_table: "common.loot_tables.bosses.crownbreaker_ogre",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.5,
    },
    BossDef {
        id: "thronebone_strix",
        name: "Thronebone Strix",
        description: "A tall stone-skinned hunter of the broken halls. It hurls shards from afar.",
        kind: BossKind::MiniBoss,
        realm: REALM_BROKEN_THRONE,
        level: 27,
        health: 2000.0,
        damage: 36.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Thronebone Roost",
        arena_pos: [240, 272],
        entity_config: "common.entity.wild.aggressive.mountain_troll",
        loot_table: "common.loot_tables.bosses.thronebone_strix",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.25,
    },
    BossDef {
        id: "shattered_king",
        name: "The Shattered King",
        description: "The frost-crowned king of the Broken Throne. He holds the Crown Realm Shard.",
        kind: BossKind::WorldBoss,
        realm: REALM_BROKEN_THRONE,
        level: 30,
        health: 5000.0,
        damage: 45.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::Ranged,
            BossAttack::GroundSlam,
        ],
        arena_place: "The Broken Throne",
        arena_pos: [256, 224],
        entity_config: "common.entity.bosses.shattered_king",
        loot_table: "common.loot_tables.bosses.shattered_king",
        shard_item: Some("common.items.boss_drops.realm_shard_crown"),
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.15,
    },
    BossDef {
        id: "sunward_lancer",
        name: "Sunward Lancer",
        description: "An armoured lancer who guards the dawn road with a bright spear.",
        kind: BossKind::MiniBoss,
        realm: REALM_DAWN,
        level: 32,
        health: 2400.0,
        damage: 40.0,
        attack_patterns: &[BossAttack::Melee],
        arena_place: "Sunward Gate",
        arena_pos: [320, 96],
        entity_config: "common.entity.dungeon.myrmidon.hoplite",
        loot_table: "common.loot_tables.bosses.sunward_lancer",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 1.9,
    },
    BossDef {
        id: "dawnflame_magus",
        name: "Dawnflame Magus",
        description: "A sun-robed caster whose fire carries the first light of dawn.",
        kind: BossKind::MiniBoss,
        realm: REALM_DAWN,
        level: 34,
        health: 2600.0,
        damage: 42.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Dawnflame Altar",
        arena_pos: [352, 160],
        entity_config: "common.entity.dungeon.cultist.warlock",
        loot_table: "common.loot_tables.bosses.dawnflame_magus",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.35,
    },
    BossDef {
        id: "golden_warden",
        name: "Golden Warden",
        description: "A golden-armoured guardian of the New Dawn. It holds the Dawn Realm Shard.",
        kind: BossKind::StoryBoss,
        realm: REALM_DAWN,
        level: 36,
        health: 3400.0,
        damage: 48.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "Golden Vault",
        arena_pos: [336, 256],
        entity_config: "common.entity.dungeon.haniwa.general",
        loot_table: "common.loot_tables.bosses.golden_warden",
        shard_item: Some("common.items.boss_drops.realm_shard_dawn"),
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.35,
    },
    BossDef {
        id: "dawnwatch_sentinel",
        name: "Dawnwatch Sentinel",
        description: "A bright-armoured sentry who watches the eastern road of the New Dawn.",
        kind: BossKind::MiniBoss,
        realm: REALM_DAWN,
        level: 34,
        health: 2800.0,
        damage: 44.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Dawnwatch Terrace",
        arena_pos: [384, 96],
        entity_config: "common.entity.dungeon.myrmidon.marksman",
        loot_table: "common.loot_tables.bosses.dawnwatch_sentinel",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 1.25,
    },
    BossDef {
        id: "brine_crab_king",
        name: "Brine Crab King",
        description: "A colossal shell-backed crab that rules the sunken shallows of Drowned Meridian.",
        kind: BossKind::MiniBoss,
        realm: REALM_DROWNED_MERIDIAN,
        level: 44,
        health: 3600.0,
        damage: 58.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::GroundSlam],
        arena_place: "Brineclaw Shallows",
        arena_pos: [400, 176],
        entity_config: "common.entity.dungeon.sahagin.soldier_crab",
        loot_table: "common.loot_tables.bosses.brine_crab_king",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.8,
    },
    BossDef {
        id: "tidewraith_seer",
        name: "Tidewraith Seer",
        description: "A drowned oracle whose hexes rise with the cold tide.",
        kind: BossKind::MiniBoss,
        realm: REALM_DROWNED_MERIDIAN,
        level: 46,
        health: 4200.0,
        damage: 62.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Tidewraith Grotto",
        arena_pos: [456, 160],
        entity_config: "common.entity.dungeon.sahagin.sorcerer",
        loot_table: "common.loot_tables.bosses.tidewraith_seer",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.5,
    },
    BossDef {
        id: "sunken_knight",
        name: "Sunken Knight",
        description: "An old oath-keeper in barnacled plate who guards the drowned court.",
        kind: BossKind::MiniBoss,
        realm: REALM_DROWNED_MERIDIAN,
        level: 48,
        health: 4800.0,
        damage: 66.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::GroundSlam],
        arena_place: "Sunken Courtyard",
        arena_pos: [472, 240],
        entity_config: "common.entity.dungeon.myrmidon.hoplite",
        loot_table: "common.loot_tables.bosses.sunken_knight",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 1.45,
    },
    BossDef {
        id: "meridian_leviathan",
        name: "Meridian Leviathan",
        description: "A deep-sea titan that drags the sunken coast under its coils. It holds the Tide Realm Shard.",
        kind: BossKind::StoryBoss,
        realm: REALM_DROWNED_MERIDIAN,
        level: 50,
        health: 9500.0,
        damage: 78.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::Ranged,
            BossAttack::GroundSlam,
        ],
        arena_place: "Meridian Deep",
        arena_pos: [424, 288],
        entity_config: "common.entity.bosses.meridian_leviathan",
        loot_table: "common.loot_tables.bosses.meridian_leviathan",
        shard_item: Some("common.items.boss_drops.realm_shard_tide"),
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.3,
    },
    BossDef {
        id: "kraken",
        name: "Kraken",
        description: "A ship-breaker that wraps boats in its arms and hides behind black ink. Cut every tentacle to break free.",
        kind: BossKind::StoryBoss,
        realm: REALM_DROWNED_MERIDIAN,
        level: 50,
        health: 12000.0,
        damage: 74.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::GroundSlam, BossAttack::Ranged],
        arena_place: "Kraken's Ink Deep",
        arena_pos: [424, 352],
        entity_config: "common.entity.ocean_bosses.kraken",
        loot_table: "common.loot_tables.ocean_bosses.kraken",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.0,
    },
    BossDef {
        id: "leviathan",
        name: "Leviathan",
        description: "A deep-sea serpent that dives through flooded caves and drowned cities and surfaces to strike with its tail.",
        kind: BossKind::WorldBoss,
        realm: REALM_DROWNED_MERIDIAN,
        level: 52,
        health: 16000.0,
        damage: 92.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::GroundSlam, BossAttack::Ranged],
        arena_place: "Leviathan's Trench",
        arena_pos: [360, 336],
        entity_config: "common.entity.ocean_bosses.leviathan",
        loot_table: "common.loot_tables.ocean_bosses.leviathan",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.0,
    },
    BossDef {
        id: "megalodon",
        name: "Megalodon",
        description: "A giant shark that circles reefs and shallow bays before it bites. Blood in the water calls more of its kind.",
        kind: BossKind::MiniBoss,
        realm: REALM_DROWNED_MERIDIAN,
        level: 49,
        health: 9000.0,
        damage: 68.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Megalodon's Reef",
        arena_pos: [608, 304],
        entity_config: "common.entity.ocean_bosses.megalodon",
        loot_table: "common.loot_tables.ocean_bosses.megalodon",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.0,
    },
    BossDef {
        id: "crag_stormroc",
        name: "Crag Stormroc",
        description: "A storm-fed roc that nests on the lightning-bitten crags of Stormfall.",
        kind: BossKind::MiniBoss,
        realm: REALM_STORMFALL,
        level: 56,
        health: 6200.0,
        damage: 82.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Stormroc Eyrie",
        arena_pos: [488, 368],
        entity_config: "common.entity.wild.aggressive.roc",
        loot_table: "common.loot_tables.bosses.crag_stormroc",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 1.9,
    },
    BossDef {
        id: "thunder_ogre",
        name: "Thunder Ogre",
        description: "A thunder-scarred ogre whose hammer shakes the ash from the crags.",
        kind: BossKind::MiniBoss,
        realm: REALM_STORMFALL,
        level: 58,
        health: 7200.0,
        damage: 90.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::GroundSlam],
        arena_place: "Thunderbreak Yard",
        arena_pos: [536, 328],
        entity_config: "common.entity.wild.aggressive.ogre",
        loot_table: "common.loot_tables.bosses.thunder_ogre",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.8,
    },
    BossDef {
        id: "ashfall_wendigo",
        name: "Ashfall Wendigo",
        description: "A starving winter spirit wrapped in hot ash. It howls before it strikes.",
        kind: BossKind::MiniBoss,
        realm: REALM_STORMFALL,
        level: 60,
        health: 8200.0,
        damage: 96.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::GroundSlam],
        arena_place: "Ashfall Hollow",
        arena_pos: [560, 392],
        entity_config: "common.entity.wild.aggressive.wendigo",
        loot_table: "common.loot_tables.bosses.ashfall_wendigo",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.8,
    },
    BossDef {
        id: "stormcrown_tyrant",
        name: "Stormcrown Tyrant",
        description: "A crowned giant wreathed in ash and lightning. It holds the Storm Realm Shard.",
        kind: BossKind::StoryBoss,
        realm: REALM_STORMFALL,
        level: 62,
        health: 16000.0,
        damage: 110.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::Ranged,
            BossAttack::GroundSlam,
        ],
        arena_place: "Stormcrown Crag",
        arena_pos: [504, 424],
        entity_config: "common.entity.bosses.stormcrown_tyrant",
        loot_table: "common.loot_tables.bosses.stormcrown_tyrant",
        shard_item: Some("common.items.boss_drops.realm_shard_storm"),
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.35,
    },
    BossDef {
        id: "frostfang_alpha",
        name: "Frostfang Alpha",
        description: "The scarred leader of the Frostmere pack. Its breath freezes steel.",
        kind: BossKind::MiniBoss,
        realm: REALM_FROSTMERE,
        level: 68,
        health: 10000.0,
        damage: 120.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Frostfang Den",
        arena_pos: [660, 288],
        entity_config: "common.entity.wild.aggressive.frostfang",
        loot_table: "common.loot_tables.bosses.frostfang_alpha",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 2.1,
    },
    BossDef {
        id: "glacier_giant",
        name: "Glacier Giant",
        description: "A blue-skinned giant carved from old glacier ice. Its steps shake the snow.",
        kind: BossKind::MiniBoss,
        realm: REALM_FROSTMERE,
        level: 70,
        health: 11000.0,
        damage: 128.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::GroundSlam],
        arena_place: "Glacier Hollow",
        arena_pos: [712, 272],
        entity_config: "common.entity.wild.aggressive.cyclops",
        loot_table: "common.loot_tables.bosses.glacier_giant",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 2.2,
    },
    BossDef {
        id: "frostwyrm",
        name: "Frostwyrm",
        description: "A pale wyvern that hunts above the Frostmere ice fields.",
        kind: BossKind::MiniBoss,
        realm: REALM_FROSTMERE,
        level: 72,
        health: 12500.0,
        damage: 138.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Frostwyrm Lair",
        arena_pos: [736, 344],
        entity_config: "common.entity.wild.aggressive.frostwyvern",
        loot_table: "common.loot_tables.bosses.frostwyrm",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.85,
    },
    BossDef {
        id: "frost_matriarch",
        name: "Frost Matriarch",
        description: "The crowned queen of the Frostmere ice. She holds the Frost Realm Shard.",
        kind: BossKind::StoryBoss,
        realm: REALM_FROSTMERE,
        level: 74,
        health: 26000.0,
        damage: 165.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::Ranged,
            BossAttack::GroundSlam,
        ],
        arena_place: "Frostmere Heart",
        arena_pos: [676, 360],
        entity_config: "common.entity.bosses.frost_matriarch",
        loot_table: "common.loot_tables.bosses.frost_matriarch",
        shard_item: Some("common.items.boss_drops.realm_shard_frost"),
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.35,
    },
    BossDef {
        id: "caldera_warden",
        name: "Caldera Warden",
        description: "A fire-wreathed drake that guards the hot vents of Emberwaste.",
        kind: BossKind::MiniBoss,
        realm: REALM_EMBERWASTE,
        level: 80,
        health: 18000.0,
        damage: 175.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Warden's Vent",
        arena_pos: [740, 448],
        entity_config: "common.entity.wild.aggressive.lavadrake",
        loot_table: "common.loot_tables.bosses.caldera_warden",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 2.1,
    },
    BossDef {
        id: "ashfire_roc",
        name: "Ashfire Roc",
        description: "A roc with burning feathers that rides the caldera smoke.",
        kind: BossKind::MiniBoss,
        realm: REALM_EMBERWASTE,
        level: 82,
        health: 20000.0,
        damage: 185.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Ashfire Roost",
        arena_pos: [784, 424],
        entity_config: "common.entity.wild.aggressive.roc",
        loot_table: "common.loot_tables.bosses.ashfire_roc",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.95,
    },
    BossDef {
        id: "inferno_colossus",
        name: "Inferno Colossus",
        description: "A molten brute that crawls out of the deepest caldera crack.",
        kind: BossKind::MiniBoss,
        realm: REALM_EMBERWASTE,
        level: 84,
        health: 22500.0,
        damage: 196.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::GroundSlam],
        arena_place: "Inferno Pit",
        arena_pos: [816, 504],
        entity_config: "common.entity.wild.aggressive.hydra",
        loot_table: "common.loot_tables.bosses.inferno_colossus",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 2.0,
    },
    BossDef {
        id: "emberheart_titan",
        name: "Emberheart Titan",
        description: "A giant with a living furnace for a heart. It holds the Inferno Realm Shard.",
        kind: BossKind::StoryBoss,
        realm: REALM_EMBERWASTE,
        level: 86,
        health: 42000.0,
        damage: 225.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::Ranged,
            BossAttack::GroundSlam,
        ],
        arena_place: "Emberheart Core",
        arena_pos: [752, 512],
        entity_config: "common.entity.bosses.emberheart_titan",
        loot_table: "common.loot_tables.bosses.emberheart_titan",
        shard_item: Some("common.items.boss_drops.realm_shard_inferno"),
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.45,
    },
    BossDef {
        id: "starfall_thunderhorn",
        name: "Starfall Thunderhorn",
        description: "A storm-charged tusker that shakes the Starfall Steppe.",
        kind: BossKind::MiniBoss,
        realm: REALM_STARFALL,
        level: 92,
        health: 22000.0,
        damage: 180.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Thunderhorn Ridge",
        arena_pos: [840, 160],
        entity_config: "common.entity.wild.aggressive.tursus",
        loot_table: "common.loot_tables.bosses.starfall_thunderhorn",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 2.1,
    },
    BossDef {
        id: "steppe_skyroc",
        name: "Steppe Skyroc",
        description: "A high roc of the violet steppe that dives on intruders.",
        kind: BossKind::MiniBoss,
        realm: REALM_STARFALL,
        level: 94,
        health: 24000.0,
        damage: 190.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Skyroc Perch",
        arena_pos: [920, 224],
        entity_config: "common.entity.wild.aggressive.roc",
        loot_table: "common.loot_tables.bosses.steppe_skyroc",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 2.05,
    },
    BossDef {
        id: "starfall_magus",
        name: "Starfall Magus",
        description: "A star-cult sorcerer who calls static from the night sky.",
        kind: BossKind::MiniBoss,
        realm: REALM_STARFALL,
        level: 96,
        health: 26000.0,
        damage: 200.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged, BossAttack::GroundSlam],
        arena_place: "Starfall Circle",
        arena_pos: [880, 264],
        entity_config: "common.entity.wild.aggressive.occult_saurok",
        loot_table: "common.loot_tables.bosses.starfall_magus",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.8,
    },
    BossDef {
        id: "starfall_archon",
        name: "Starfall Archon",
        description: "A violet storm lord crowned with a fallen star. It holds the Starfall Realm Shard.",
        kind: BossKind::StoryBoss,
        realm: REALM_STARFALL,
        level: 98,
        health: 52000.0,
        damage: 260.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::Ranged,
            BossAttack::GroundSlam,
        ],
        arena_place: "Starfall Throne",
        arena_pos: [864, 208],
        entity_config: "common.entity.bosses.starfall_archon",
        loot_table: "common.loot_tables.bosses.starfall_archon",
        shard_item: Some("common.items.boss_drops.realm_shard_starfall"),
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.45,
    },
    BossDef {
        id: "void_reaver",
        name: "Void Reaver",
        description: "A warped raider that cuts at the edges of the Unmade.",
        kind: BossKind::MiniBoss,
        realm: REALM_UNMADE,
        level: 104,
        health: 34000.0,
        damage: 260.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::GroundSlam],
        arena_place: "Void Reaver Den",
        arena_pos: [600, 608],
        entity_config: "common.entity.wild.aggressive.occult_saurok",
        loot_table: "common.loot_tables.bosses.void_reaver",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Stable,
        scale: 2.1,
    },
    BossDef {
        id: "rift_giant",
        name: "Rift Giant",
        description: "A colossal one-eyed brute that carries a piece of the rift.",
        kind: BossKind::MiniBoss,
        realm: REALM_UNMADE,
        level: 106,
        health: 38000.0,
        damage: 280.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged, BossAttack::GroundSlam],
        arena_place: "Riftbreaker Yard",
        arena_pos: [688, 608],
        entity_config: "common.entity.wild.aggressive.cyclops",
        loot_table: "common.loot_tables.bosses.rift_giant",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Deft, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 2.2,
    },
    BossDef {
        id: "unmade_stalker",
        name: "Unmade Stalker",
        description: "A silent drake that hunts between the broken stones.",
        kind: BossKind::MiniBoss,
        realm: REALM_UNMADE,
        level: 108,
        health: 42000.0,
        damage: 300.0,
        attack_patterns: &[BossAttack::Melee, BossAttack::Ranged],
        arena_place: "Stalker Hollow",
        arena_pos: [672, 672],
        entity_config: "common.entity.wild.aggressive.frostwyvern",
        loot_table: "common.loot_tables.bosses.unmade_stalker",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 2.1,
    },
    BossDef {
        id: "the_unmade",
        name: "The Unmade",
        description: "A looming giant of erased matter. It holds the Unmade Realm Shard and changes in the fight.",
        kind: BossKind::StoryBoss,
        realm: REALM_UNMADE,
        level: 110,
        health: 96000.0,
        damage: 380.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::Ranged,
            BossAttack::GroundSlam,
        ],
        arena_place: "Unmade Court",
        arena_pos: [608, 664],
        entity_config: "common.entity.bosses.the_unmade",
        loot_table: "common.loot_tables.bosses.the_unmade",
        shard_item: Some("common.items.boss_drops.realm_shard_unmade"),
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.9,
    },
    BossDef {
        id: "unmade_avatar",
        name: "Avatar of the Unmade",
        description: "The world boss form of the Unmade. It can rise in any realm and has a second phase.",
        kind: BossKind::WorldBoss,
        realm: REALM_UNMADE,
        level: 112,
        health: 180000.0,
        damage: 520.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::Ranged,
            BossAttack::GroundSlam,
        ],
        arena_place: FINAL_ARENA_NAME,
        arena_pos: [692, 684],
        entity_config: "common.entity.bosses.unmade_avatar",
        loot_table: "common.loot_tables.bosses.unmade_avatar",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Overcharged,
        scale: 2.35,
    },
    BossDef {
        id: "kiln_wraith",
        name: "Kiln-Wraith of the Wilds",
        description: "A smoke-wreathed kiln spirit that haunts the wilds of Hearthwake Reach. It guards a unique ember drop.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 16,
        health: 1500.0,
        damage: 30.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "Kiln-Wraith Hollow",
        arena_pos: [78, 112],
        entity_config: "common.entity.bosses.kiln_wraith",
        loot_table: "common.loot_tables.bosses.kiln_wraith",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Duelist],
        seamed_kind: SeamKind::Stable,
        scale: 1.45,
    },
    BossDef {
        id: "forge_heart_warden",
        name: "Forge-Heart Warden",
        description: "The armoured keeper of the tier 50 delve forge. Its heart burns with old hearth fire.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 22,
        health: 4200.0,
        damage: 48.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "Forge-Heart Lair",
        arena_pos: [176, 56],
        entity_config: "common.entity.bosses.forge_heart_warden",
        loot_table: "common.loot_tables.bosses.forge_heart_warden",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.6,
    },
];

/// One named delve boss per Hearthwake delve. These are separate from the
/// overworld boss table so every delve has its own boss and loot table.
pub const HEARTHWAKE_DELVE_BOSSES: &[BossDef] = &[
    BossDef {
        id: "delve_ashborn_warden",
        name: "Ashborn Warden",
        description: "A bone-deep crypt warden that guards the Ashborn Crypt in Hearthwake Meadows.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 17,
        health: 1800.0,
        damage: 32.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "Ashborn Crypt",
        arena_pos: [104, 96],
        entity_config: "common.entity.bosses.hearthwake_delve_ashborn_warden",
        loot_table: "common.loot_tables.bosses.hearthwake_delve_ashborn_warden",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.8,
    },
    BossDef {
        id: "delve_emberroot_matron",
        name: "Emberroot Matron",
        description: "A root-crowned matron that tends the Emberroot Warren in Emberwood.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 18,
        health: 2000.0,
        damage: 34.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "Emberroot Warren",
        arena_pos: [64, 72],
        entity_config: "common.entity.bosses.hearthwake_delve_emberroot_matron",
        loot_table: "common.loot_tables.bosses.hearthwake_delve_emberroot_matron",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.8,
    },
    BossDef {
        id: "delve_oldgrowth_keeper",
        name: "Oldgrowth Keeper",
        description: "The ancient keeper of the Hearthstone Cellar under the old growth.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 19,
        health: 2300.0,
        damage: 36.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "Hearthstone Cellar",
        arena_pos: [148, 74],
        entity_config: "common.entity.bosses.hearthwake_delve_oldgrowth_keeper",
        loot_table: "common.loot_tables.bosses.hearthwake_delve_oldgrowth_keeper",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.9,
    },
    BossDef {
        id: "delve_mill_revenant",
        name: "Mill Revenant",
        description: "A haunted miller that stalks the Old Mill Undercroft in the farmlands.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 20,
        health: 2600.0,
        damage: 38.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "Old Mill Undercroft",
        arena_pos: [56, 120],
        entity_config: "common.entity.bosses.hearthwake_delve_mill_revenant",
        loot_table: "common.loot_tables.bosses.hearthwake_delve_mill_revenant",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.9,
    },
    BossDef {
        id: "delve_deep_keep_gatekeeper",
        name: "Deep Keep Gatekeeper",
        description: "The iron gatekeeper of Warden's Deep Keep at Riverbend.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 21,
        health: 3000.0,
        damage: 40.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "Warden's Deep Keep",
        arena_pos: [96, 138],
        entity_config: "common.entity.bosses.hearthwake_delve_deep_keep_gatekeeper",
        loot_table: "common.loot_tables.bosses.hearthwake_delve_deep_keep_gatekeeper",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.9,
    },
    BossDef {
        id: "delve_hollow_warden",
        name: "Hollow Warden",
        description: "A silent warden that keeps the Hearthwake Hollow.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 22,
        health: 3300.0,
        damage: 42.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "Hearthwake Hollow",
        arena_pos: [139, 109],
        entity_config: "common.entity.bosses.hearthwake_delve_hollow_warden",
        loot_table: "common.loot_tables.bosses.hearthwake_delve_hollow_warden",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.9,
    },
    BossDef {
        id: "delve_granary_boglight",
        name: "Granary Boglight",
        description: "A fen-light horror that nests in the Sunken Granary of Mistfen.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 22,
        health: 3200.0,
        damage: 42.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "Sunken Granary",
        arena_pos: [42, 98],
        entity_config: "common.entity.bosses.hearthwake_delve_granary_boglight",
        loot_table: "common.loot_tables.bosses.hearthwake_delve_granary_boglight",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.8,
    },
    BossDef {
        id: "delve_bell_tower_ravager",
        name: "Bell Tower Ravager",
        description: "A tower-breaking brute that haunts the Hollow Bell Tower in Wildwood.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 23,
        health: 3600.0,
        damage: 44.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "Hollow Bell Tower",
        arena_pos: [140, 44],
        entity_config: "common.entity.bosses.hearthwake_delve_bell_tower_ravager",
        loot_table: "common.loot_tables.bosses.hearthwake_delve_bell_tower_ravager",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Overcharged,
        scale: 1.9,
    },
    BossDef {
        id: "delve_first_flame_sentinel",
        name: "First Flame Sentinel",
        description: "The eternal sentinel of the First Flame Vault on Ashen Ridge.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 24,
        health: 4000.0,
        damage: 46.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "First Flame Vault",
        arena_pos: [104, 48],
        entity_config: "common.entity.bosses.hearthwake_delve_first_flame_sentinel",
        loot_table: "common.loot_tables.bosses.hearthwake_delve_first_flame_sentinel",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Overcharged,
        scale: 2.0,
    },
    BossDef {
        id: "delve_tideglass_abyss_walker",
        name: "Tideglass Abyss Walker",
        description: "A sea-glass abyss walker that rises from Hearthwake Abyss.",
        kind: BossKind::MiniBoss,
        realm: REALM_HEARTHWAKE,
        level: 24,
        health: 4200.0,
        damage: 48.0,
        attack_patterns: &[
            BossAttack::Melee,
            BossAttack::GroundSlam,
            BossAttack::Ranged,
        ],
        arena_place: "Hearthwake Abyss",
        arena_pos: [158, 92],
        entity_config: "common.entity.bosses.hearthwake_delve_tideglass_abyss_walker",
        loot_table: "common.loot_tables.bosses.hearthwake_delve_tideglass_abyss_walker",
        shard_item: None,
        seamed_reward: "common.items.weapons.sword_1h.starter",
        seamed_traits: [SeamTrait::Keen, SeamTrait::Deft],
        seamed_kind: SeamKind::Overcharged,
        scale: 2.0,
    },
];

/// Look up a Hearthwake delve boss by id.
pub fn hearthwake_delve_boss(id: &str) -> Option<&'static BossDef> {
    HEARTHWAKE_DELVE_BOSSES.iter().find(|boss| boss.id == id)
}

/// Look up a Hearthwake delve boss by its display name.
pub fn hearthwake_delve_boss_for_name(name: &str) -> Option<&'static BossDef> {
    HEARTHWAKE_DELVE_BOSSES.iter().find(|boss| boss.name == name)
}

/// Realm portal frame rows. The portal chain follows the story shards.
pub const REALM_PORTALS: &[RealmPortalDef] = &[
    RealmPortalDef {
        id: "ashen_gate",
        name: "Ashen Gate",
        realm: REALM_HEARTHWAKE,
        frame_pos: [208, 48],
        target_pos: [224, 160],
        requires_shard: "common.items.boss_drops.realm_shard_ember",
        requires_all_shards: false,
        opens_realm: REALM_CINDERFALL,
    },
    RealmPortalDef {
        id: "cinder_gate",
        name: "Cinder Gate",
        realm: REALM_CINDERFALL,
        frame_pos: [256, 192],
        target_pos: [256, 224],
        requires_shard: "common.items.boss_drops.realm_shard_cinder",
        requires_all_shards: false,
        opens_realm: REALM_BROKEN_THRONE,
    },
    RealmPortalDef {
        id: "crown_gate",
        name: "Crown Gate",
        realm: REALM_BROKEN_THRONE,
        frame_pos: [288, 256],
        target_pos: [288, 288],
        requires_shard: "common.items.boss_drops.realm_shard_crown",
        requires_all_shards: false,
        opens_realm: REALM_DAWN,
    },
    RealmPortalDef {
        id: "dawn_gate",
        name: "Dawn Gate",
        realm: REALM_DAWN,
        frame_pos: [376, 280],
        target_pos: [424, 264],
        requires_shard: "common.items.boss_drops.realm_shard_dawn",
        requires_all_shards: false,
        opens_realm: REALM_DROWNED_MERIDIAN,
    },
    RealmPortalDef {
        id: "tide_gate",
        name: "Tide Gate",
        realm: REALM_DROWNED_MERIDIAN,
        frame_pos: [468, 296],
        target_pos: [512, 376],
        requires_shard: "common.items.boss_drops.realm_shard_tide",
        requires_all_shards: false,
        opens_realm: REALM_STORMFALL,
    },
    RealmPortalDef {
        id: "storm_gate",
        name: "Stormreturn Gate",
        realm: REALM_STORMFALL,
        frame_pos: [472, 448],
        target_pos: [700, 320],
        requires_shard: "common.items.boss_drops.realm_shard_storm",
        requires_all_shards: false,
        opens_realm: REALM_FROSTMERE,
    },
    RealmPortalDef {
        id: "frost_gate",
        name: "Frost Gate",
        realm: REALM_FROSTMERE,
        frame_pos: [730, 372],
        target_pos: [780, 480],
        requires_shard: "common.items.boss_drops.realm_shard_frost",
        requires_all_shards: false,
        opens_realm: REALM_EMBERWASTE,
    },
    RealmPortalDef {
        id: "inferno_gate",
        name: "Inferno Gate",
        realm: REALM_EMBERWASTE,
        frame_pos: [808, 548],
        target_pos: [896, 200],
        requires_shard: "common.items.boss_drops.realm_shard_inferno",
        requires_all_shards: false,
        opens_realm: REALM_STARFALL,
    },
    RealmPortalDef {
        id: "starfall_gate",
        name: "Starfall Gate",
        realm: REALM_STARFALL,
        frame_pos: [904, 176],
        target_pos: [640, 640],
        requires_shard: "common.items.boss_drops.realm_shard_starfall",
        requires_all_shards: false,
        opens_realm: REALM_UNMADE,
    },
    RealmPortalDef {
        id: "unmade_gate",
        name: "The Final Gate",
        realm: REALM_UNMADE,
        frame_pos: [728, 648],
        target_pos: [692, 684],
        requires_shard: "common.items.boss_drops.realm_shard_unmade",
        requires_all_shards: true,
        opens_realm: REALM_UNMADE,
    },
];

pub fn final_gate_portal() -> Option<&'static RealmPortalDef> {
    REALM_PORTALS.iter().find(|portal| portal.requires_all_shards)
}

/// Story shard item ids, one per shard-bearing boss.
pub fn story_shard_items() -> Vec<&'static str> {
    BOSSES.iter().filter_map(|boss| boss.shard_item).collect()
}

/// True when the inventory holds at least one of every story shard.
pub fn inventory_holds_all_story_shards(inventory: &Inventory) -> bool {
    let held: Vec<String> = inventory
        .slots_with_id()
        .filter_map(|(_, slot)| {
            slot.as_ref()
                .and_then(|item| item.item_definition_id().itemdef_id().map(str::to_owned))
        })
        .collect();
    story_shard_items()
        .iter()
        .all(|shard| held.iter().any(|id| id == shard))
}

/// Gate rule: normal portals need one shard; the final gate needs all ten.
pub fn portal_requirements_met(portal: &RealmPortalDef, inventory: &Inventory) -> bool {
    if portal.requires_all_shards {
        inventory_holds_all_story_shards(inventory)
    } else {
        inventory.slots_with_id().any(|(_, slot)| {
            slot.as_ref().is_some_and(|item| {
                item.item_definition_id().itemdef_id() == Some(portal.requires_shard)
            })
        })
    }
}

pub fn final_gate_name_content() -> Content {
    Content::WithFallback(
        Box::new(Content::Key("hud-boss-final-gate-name".to_owned())),
        Box::new(Content::Plain("The Final Gate".to_owned())),
    )
}

pub fn final_gate_locked_content() -> Content {
    Content::WithFallback(
        Box::new(Content::Key("hud-boss-final-gate-locked".to_owned())),
        Box::new(Content::Plain(
            "The Final Gate is sealed. Hold all ten story shards to open it.".to_owned(),
        )),
    )
}

pub fn final_gate_open_content() -> Content {
    Content::WithFallback(
        Box::new(Content::Key("hud-boss-final-gate-open".to_owned())),
        Box::new(Content::Plain(
            "The Final Gate opens. The Last Arena awaits.".to_owned(),
        )),
    )
}

/// Nearest realm center, used to name the realm where a world boss appears.
pub fn realm_at_position(pos: Vec2<f32>) -> Option<&'static RealmDef> {
    REALMS.iter().min_by(|a, b| {
        let da = Vec2::new(a.center[0] as f32, a.center[1] as f32).distance_squared(pos);
        let db = Vec2::new(b.center[0] as f32, b.center[1] as f32).distance_squared(pos);
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
    })
}

pub fn boss(id: &str) -> Option<&'static BossDef> { BOSSES.iter().find(|b| b.id == id) }

pub fn boss_for_name(name: &str) -> Option<&'static BossDef> {
    BOSSES.iter().find(|b| b.name == name)
}

/// Find a boss row from its localized entity name (key or plain fallback).
pub fn boss_for_content(content: &Content) -> Option<&'static BossDef> {
    match content {
        Content::Plain(name) => boss_for_name(name),
        Content::Key(key) => BOSSES.iter().find(|b| boss_name_key(b) == *key),
        Content::Attr(key, _) | Content::Localized { key, .. } => {
            BOSSES.iter().find(|b| boss_name_key(b) == *key)
        },
        Content::WithFallback(true_content, fallback_content) => {
            boss_for_content(true_content).or_else(|| boss_for_content(fallback_content))
        },
    }
}

pub fn boss_name_key(def: &BossDef) -> String { format!("hud-boss-{}-name", def.id) }

pub fn boss_desc_key(def: &BossDef) -> String { format!("hud-boss-{}-desc", def.id) }

pub fn boss_arena_key(def: &BossDef) -> String { format!("hud-boss-{}-arena", def.id) }

/// Localized boss name with the English table name as fallback.
pub fn boss_name_content(def: &BossDef) -> Content {
    Content::WithFallback(
        Box::new(Content::Key(boss_name_key(def))),
        Box::new(Content::Plain(def.name.to_owned())),
    )
}

/// Localized boss description with the English table text as fallback.
pub fn boss_desc_content(def: &BossDef) -> Content {
    Content::WithFallback(
        Box::new(Content::Key(boss_desc_key(def))),
        Box::new(Content::Plain(def.description.to_owned())),
    )
}

/// Localized arena name with the English table name as fallback.
pub fn boss_arena_content(def: &BossDef) -> Content {
    Content::WithFallback(
        Box::new(Content::Key(boss_arena_key(def))),
        Box::new(Content::Plain(def.arena_place.to_owned())),
    )
}

/// Map label for a boss marker: place name, boss name, and level.
pub fn boss_marker_label_content(def: &BossDef) -> Content {
    let args = [
        ("place", LocalizationArg::Content(boss_arena_content(def))),
        ("name", LocalizationArg::Content(boss_name_content(def))),
        ("level", LocalizationArg::Nat(u64::from(def.level))),
    ];
    Content::WithFallback(
        Box::new(Content::localized_with_args(
            "hud-boss-marker-label",
            args,
        )),
        Box::new(Content::Plain(format!(
            "{} - {} (Lv {})",
            def.arena_place, def.name, def.level
        ))),
    )
}

pub fn real_portal(id: &str) -> Option<&'static RealmPortalDef> {
    REALM_PORTALS.iter().find(|p| p.id == id)
}

pub fn realm_def(name: &str) -> Option<&'static RealmDef> {
    REALMS.iter().find(|realm| realm.name == name)
}

pub fn realm_by_id(id: &str) -> Option<&'static RealmDef> {
    REALMS.iter().find(|realm| realm.id == id)
}

pub fn realm_name_key(realm: &RealmDef) -> String { format!("hud-realm-{}-name", realm.id) }

pub fn realm_name_content(realm: &RealmDef) -> Content {
    Content::WithFallback(
        Box::new(Content::Key(realm_name_key(realm))),
        Box::new(Content::Plain(realm.name.to_owned())),
    )
}

pub fn realm_mob_name_key(mob: &RealmMobDef) -> String {
    format!("hud-realm-mob-{}-name", mob.id)
}

pub fn realm_mob_name_content(mob: &RealmMobDef) -> Content {
    Content::Plain(crate::mob_scaling::mob_nameplate_name(mob.name, mob.level))
}

pub fn realm_hazard_name_key(hazard: &RealmHazardDef) -> String {
    format!("hud-realm-hazard-{}-name", hazard.id)
}

pub fn realm_hazard_warning_key(hazard: &RealmHazardDef) -> String {
    format!("hud-realm-hazard-{}-warning", hazard.id)
}

pub fn realm_hazard_name_content(hazard: &RealmHazardDef) -> Content {
    Content::WithFallback(
        Box::new(Content::Key(realm_hazard_name_key(hazard))),
        Box::new(Content::Plain(hazard.name.to_owned())),
    )
}

/// Localized warning line for a realm hazard, with English table fallback.
pub fn realm_hazard_warning_content(realm: &RealmDef, hazard: &RealmHazardDef) -> Content {
    let args = [
        (
            "realm",
            LocalizationArg::Content(realm_name_content(realm)),
        ),
        (
            "hazard",
            LocalizationArg::Content(realm_hazard_name_content(hazard)),
        ),
    ];
    Content::WithFallback(
        Box::new(Content::localized_with_args(
            realm_hazard_warning_key(hazard),
            args,
        )),
        Box::new(Content::Plain(format!(
            "{} in {}. {}",
            hazard.name, realm.name, hazard.warning
        ))),
    )
}

/// Return the realm and hazard active at a world position, if any.
pub fn realm_hazard_at(pos: Vec2<f32>) -> Option<(&'static RealmDef, &'static RealmHazardDef)> {
    REALMS.iter().find_map(|realm| {
        let hazard = realm.hazard.as_ref()?;
        if realm.biome_radius <= 0 {
            return None;
        }
        let dx = pos.x - realm.center[0] as f32;
        let dy = pos.y - realm.center[1] as f32;
        let radius = realm.biome_radius as f32;
        (dx * dx + dy * dy <= radius * radius).then_some((realm, hazard))
    })
}

/// Drop list for a realm mob. Returns an empty slice when none is set.
pub fn realm_mob_drops(mob: &RealmMobDef) -> &'static [&'static str] {
    crate::realm_content::realm_content_mob_drops(mob.id).unwrap_or_else(|| {
        REALM_MOB_DROPS
            .iter()
            .find(|row| row.mob_id == mob.id)
            .map_or(&[], |row| row.drops)
    })
}

pub fn realm_node_name_key(node: &RealmNodeDef) -> String {
    format!("hud-realm-node-{}-name", node.id)
}

pub fn realm_node_desc_key(node: &RealmNodeDef) -> String {
    format!("hud-realm-node-{}-desc", node.id)
}

pub fn realm_node_name_content(node: &RealmNodeDef) -> Content {
    Content::WithFallback(
        Box::new(Content::Key(realm_node_name_key(node))),
        Box::new(Content::Plain(node.name.to_owned())),
    )
}

pub fn realm_node_desc_content(node: &RealmNodeDef) -> Content {
    Content::WithFallback(
        Box::new(Content::Key(realm_node_desc_key(node))),
        Box::new(Content::Plain(node.description.to_owned())),
    )
}

/// Map marker label for a realm resource node: the localized node name.
pub fn realm_node_marker_label_content(node: &RealmNodeDef) -> Content {
    realm_node_name_content(node)
}

/// Build a real seamed reward item for a boss.
pub fn seamed_reward_item(def: &BossDef) -> Item {
    let mut item = Item::new_from_asset_expect(def.seamed_reward);
    let seam = SeamState::new(def.seamed_traits, def.seamed_kind)
        .expect("boss reward seam traits must not conflict");
    item.set_seam(seam);
    let ability_map = AbilityMap::load().read();
    let msm = MaterialStatManifest::load().read();
    item.update_item_state(&ability_map, &msm);
    item
}

/// Roll a boss's regular loot table and add the story shard plus the seamed
/// reward. Every entry is a real item asset.
pub fn boss_loot_items(def: &BossDef) -> Vec<Item> {
    let mut items = Vec::new();
    if let Some(stacks) = LootSpec::LootTable(def.loot_table.to_owned()).to_items() {
        for (count, item) in stacks {
            for _ in 0..count.max(1) {
                items.push(item.clone());
            }
        }
    }
    if let Some(shard) = def.shard_item
        && !items
            .iter()
            .any(|item| item.item_definition_id().itemdef_id() == Some(shard))
    {
        items.push(Item::new_from_asset_expect(shard));
    }
    items.push(seamed_reward_item(def));
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use vek::Vec3;

    #[test]
    fn boss_table_covers_all_kinds_and_realms() {
        let mini = BOSSES.iter().filter(|b| b.kind == BossKind::MiniBoss).count();
        let story = BOSSES.iter().filter(|b| b.kind == BossKind::StoryBoss).count();
        let world = BOSSES.iter().filter(|b| b.kind == BossKind::WorldBoss).count();
        assert_eq!(BOSSES.len(), 49);
        assert_eq!(mini, 36);
        assert_eq!(story, 10);
        assert_eq!(world, 3);
        for realm in ALL_REALMS {
            let realm_mini = BOSSES
                .iter()
                .filter(|b| b.realm == realm && b.kind == BossKind::MiniBoss)
                .count();
            assert!(
                realm_mini >= 3,
                "{realm} has only {realm_mini} mini-bosses"
            );
            assert!(BOSSES.iter().any(|b| b.realm == realm), "no boss in {realm}");
        }
        for boss in BOSSES {
            assert!(boss.health > 0.0 && boss.damage > 0.0);
            assert!(boss.level > 0);
            assert!(!boss.description.is_empty());
            assert!(!boss.attack_patterns.is_empty());
            assert!(boss.attack_patterns.contains(&BossAttack::Melee));
            assert!(!boss.arena_place.is_empty());
            assert!(!boss.entity_config.is_empty());
            assert!(!boss.loot_table.is_empty());
            // First realm and nearby content stay within 50 to 1,000 blocks.
            let d2 = boss.arena_pos[0] * boss.arena_pos[0] + boss.arena_pos[1] * boss.arena_pos[1];
            assert!(d2 >= 50 * 50 && d2 <= 1000 * 1000, "{} out of range", boss.id);
        }
    }

    #[test]
    fn boss_names_ids_and_arenas_are_unique_and_separated() {
        for (i, a) in BOSSES.iter().enumerate() {
            for b in BOSSES.iter().skip(i + 1) {
                assert_ne!(a.id, b.id, "duplicate id {}", a.id);
                assert_ne!(a.name, b.name, "duplicate name {}", a.name);
                let dx = a.arena_pos[0] - b.arena_pos[0];
                let dy = a.arena_pos[1] - b.arena_pos[1];
                assert!(
                    dx * dx + dy * dy >= 20 * 20,
                    "{} and {} are too close",
                    a.id,
                    b.id
                );
            }
            for portal in REALM_PORTALS {
                let dx = a.arena_pos[0] - portal.frame_pos[0];
                let dy = a.arena_pos[1] - portal.frame_pos[1];
                assert!(
                    dx * dx + dy * dy >= 20 * 20,
                    "{} is too close to portal {}",
                    a.id,
                    portal.id
                );
            }
        }
    }

    #[test]
    fn every_story_boss_drops_a_unique_shard_and_every_portal_uses_one() {
        let mut shards = Vec::new();
        for boss in BOSSES.iter().filter(|b| b.shard_item.is_some()) {
            let shard = boss.shard_item.unwrap();
            assert!(!shards.contains(&shard), "duplicate shard {shard}");
            shards.push(shard);
            assert!(Item::new_from_asset(shard).is_ok(), "missing shard {shard}");
        }
        for portal in REALM_PORTALS {
            assert!(
                shards.contains(&portal.requires_shard),
                "{} needs unknown shard {}",
                portal.id,
                portal.requires_shard
            );
            assert!(Item::new_from_asset(portal.requires_shard).is_ok());
        }
        // One portal per story shard.
        assert_eq!(shards.len(), REALM_PORTALS.len());
    }

    #[test]
    fn every_boss_loot_table_loads_and_drops_real_items_with_a_seamed_item() {
        for boss in BOSSES {
            assert!(
                LootSpec::LootTable(boss.loot_table.to_owned()).to_items().is_some(),
                "empty loot table for {}",
                boss.id
            );
            let items = boss_loot_items(boss);
            assert!(!items.is_empty());
            assert!(
                items.iter().any(|item| item.seam().is_some()),
                "{} drops no seamed item",
                boss.id
            );
            if let Some(shard) = boss.shard_item {
                assert!(items
                    .iter()
                    .any(|item| item.item_definition_id().itemdef_id() == Some(shard)));
            }
            for item in &items {
                assert!(Item::new_from_asset(item.item_definition_id().itemdef_id().unwrap()).is_ok());
            }
        }
    }

    #[test]
    fn arena_sizes_keep_leash_inside_the_arena_floor() {
        for kind in [BossKind::MiniBoss, BossKind::StoryBoss, BossKind::WorldBoss] {
            let leash = arena_leash_radius(kind);
            let overlap = arena_overlap_radius(kind);
            assert!(leash > 0);
            assert!(overlap > leash);
        }
        assert!(arena_leash_radius(BossKind::StoryBoss) < STORY_ARENA_RADIUS);
        assert!(arena_leash_radius(BossKind::WorldBoss) < WORLD_ARENA_RADIUS);
        assert!(arena_leash_radius(BossKind::MiniBoss) < MINI_ARENA_RADIUS);
        assert!(PORTAL_FRAME_RADIUS > 0);
    }

    #[test]
    fn new_realms_have_palettes_biomes_mobs_nodes_and_shards() {
        use crate::comp::tool::ToolKind;

        assert_eq!(ALL_REALMS.len(), 10);
        for realm in REALMS {
            assert!(ALL_REALMS.contains(&realm.name));
            assert!(!realm.id.is_empty());
            assert!(!realm_name_key(realm).is_empty());
            assert!(
                matches!(&realm_name_content(realm), Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(name) if name == realm.name))
            );
        }
        for name in [REALM_DROWNED_MERIDIAN, REALM_STORMFALL] {
            let realm = realm_def(name).expect("new realm row");
            assert!(realm.tier > 35);
            assert!(realm.biome_radius >= 50);
            assert!(realm.palette.floor != realm.palette.stone);
            assert!(
                realm.mobs.len() >= 20,
                "{} has {} mob types",
                realm.name,
                realm.mobs.len()
            );
            for mob in realm.mobs {
                assert!(!mob.id.is_empty() && !mob.name.is_empty());
                assert!(!mob.entity_config.starts_with("common.entity.bosses"));
                assert!(
                    mob.level.abs_diff(realm.tier) <= 4,
                    "{} mob {} level {} far from tier {}",
                    realm.name,
                    mob.id,
                    mob.level,
                    realm.tier
                );
                assert!(mob.roam_radius > 0.0);
                assert!(mob.aggro_radius > 0.0);
                assert!(mob.aggro_radius <= mob.roam_radius);
            }
            let node = realm.node.expect("new realm node");
            assert!(!node.id.is_empty() && !node.name.is_empty());
            assert!(Item::new_from_asset(node.item).is_ok());
            assert_eq!(node.sprite.mine_tool(), Some(ToolKind::Pick));
            assert!(node.sprite.default_loot_spec().is_some());
            assert_eq!(node.node_pos, node.marker_pos);
            let dx = node.marker_pos[0] as f32 - realm.center[0] as f32;
            let dy = node.marker_pos[1] as f32 - realm.center[1] as f32;
            assert!((dx * dx + dy * dy).sqrt() <= realm.biome_radius as f32);

            let expected_mini = if name == REALM_DROWNED_MERIDIAN { 4 } else { 3 };
            let expected_story = if name == REALM_DROWNED_MERIDIAN { 2 } else { 1 };
            let mini = BOSSES
                .iter()
                .filter(|b| b.realm == name && b.kind == BossKind::MiniBoss)
                .count();
            assert_eq!(mini, expected_mini, "{name} mini-boss count");
            let story: Vec<_> = BOSSES
                .iter()
                .filter(|b| b.realm == name && b.kind == BossKind::StoryBoss)
                .collect();
            // Drowned Meridian also has the three ocean bosses from the
            // ocean-deep branch: Megalodon as a mini-boss and Kraken as a
            // second story boss beside Meridian Leviathan.
            if name == REALM_DROWNED_MERIDIAN {
                assert_eq!(mini, 4, "{name} mini-boss count");
                assert_eq!(story.len(), 2, "{name} story-boss count");
            } else {
                assert_eq!(mini, 3, "{name} mini-boss count");
                assert_eq!(story.len(), 1, "{name} story-boss count");
            }
            assert!(story.iter().any(|b| b.shard_item.is_some()));
            assert!(
                REALM_PORTALS.iter().any(|p| p.opens_realm == name),
                "{name} has no portal row"
            );
        }
    }

    #[test]
    fn frostmere_and_emberwaste_have_hazards_drops_and_portal_chain() {
        use crate::comp::tool::ToolKind;
        use std::collections::HashSet;

        for (name, kind) in [
            (REALM_FROSTMERE, RealmHazardKind::Freeze),
            (REALM_EMBERWASTE, RealmHazardKind::Heat),
        ] {
            let realm = realm_def(name).expect("realm 7/8 row");
            assert!(realm.tier >= 70);
            assert!(realm.biome_radius >= 50);
            assert!(realm.palette.floor != realm.palette.stone);
            assert_eq!(realm.mobs.len(), 20, "{} mob count", realm.name);
            let mut signatures = HashSet::new();
            for mob in realm.mobs {
                assert!(!mob.id.is_empty() && !mob.name.is_empty());
                assert!(mob.level.abs_diff(realm.tier) <= 4);
                assert!(mob.roam_radius > 0.0);
                assert!(mob.aggro_radius > 0.0 && mob.aggro_radius <= mob.roam_radius);
                let drops = realm_mob_drops(mob);
                assert!(!drops.is_empty(), "{} has no drops", mob.id);
                assert!(
                    signatures.insert(drops.to_vec()),
                    "{} does not have its own drop list",
                    mob.id
                );
                for item in drops {
                    assert!(Item::new_from_asset(item).is_ok(), "missing drop {item}");
                }
            }
            let node = realm.node.expect("realm 7/8 node");
            assert!(!node.id.is_empty() && !node.name.is_empty());
            assert!(Item::new_from_asset(node.item).is_ok());
            assert_eq!(node.sprite.mine_tool(), Some(ToolKind::Pick));
            assert!(node.sprite.default_loot_spec().is_some());
            assert_eq!(node.node_pos, node.marker_pos);
            let hazard = realm.hazard.expect("realm 7/8 hazard");
            assert_eq!(hazard.kind, kind);
            assert!(hazard.damage_per_tick > 0.0);
            assert!(hazard.tick_secs > 0.0);
            assert!(!hazard.warning.is_empty());
            let warning = realm_hazard_warning_content(realm, &hazard);
            assert!(
                matches!(&warning, Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(text) if text.contains(hazard.warning) && text.contains(realm.name)))
            );
            let center = Vec2::new(realm.center[0] as f32, realm.center[1] as f32);
            let (found_realm, found_hazard) = realm_hazard_at(center).expect("hazard at centre");
            assert_eq!(found_realm.id, realm.id);
            assert_eq!(found_hazard.id, hazard.id);
            assert!(realm_hazard_at(Vec2::new(0.0, 0.0)).is_none());

            let expected_mini = if name == REALM_DROWNED_MERIDIAN { 4 } else { 3 };
            let expected_story = if name == REALM_DROWNED_MERIDIAN { 2 } else { 1 };
            let mini = BOSSES
                .iter()
                .filter(|b| b.realm == name && b.kind == BossKind::MiniBoss)
                .count();
            assert_eq!(mini, expected_mini, "{name} mini-boss count");
            let story: Vec<_> = BOSSES
                .iter()
                .filter(|b| b.realm == name && b.kind == BossKind::StoryBoss)
                .collect();
            assert_eq!(story.len(), expected_story, "{name} story-boss count");
            let shard = story[0].shard_item.expect("story shard");
            assert!(Item::new_from_asset(shard).is_ok());
            assert!(
                REALM_PORTALS.iter().any(|p| p.opens_realm == name),
                "{name} has no portal row"
            );
        }

        // The portal chain reaches Frostmere from Stormfall, then Emberwaste,
        // then Starfall with the Inferno shard.
        for (realm_name, shard, opens) in [
            (
                REALM_STORMFALL,
                "common.items.boss_drops.realm_shard_storm",
                REALM_FROSTMERE,
            ),
            (
                REALM_FROSTMERE,
                "common.items.boss_drops.realm_shard_frost",
                REALM_EMBERWASTE,
            ),
            (
                REALM_EMBERWASTE,
                "common.items.boss_drops.realm_shard_inferno",
                REALM_STARFALL,
            ),
        ] {
            assert!(
                BOSSES.iter().any(|b| b.realm == realm_name
                    && b.kind == BossKind::StoryBoss
                    && b.shard_item == Some(shard)),
                "{realm_name} story boss drops {shard}"
            );
            let portal = REALM_PORTALS
                .iter()
                .find(|p| p.realm == realm_name && p.requires_shard == shard)
                .expect("portal for chain shard");
            assert_eq!(portal.opens_realm, opens, "{} opens wrong realm", portal.id);
        }
    }

    #[test]
    fn starfall_and_unmade_have_hazards_drops_nodes_and_world_boss() {
        use crate::comp::tool::ToolKind;
        use std::collections::HashSet;

        for (name, kind) in [
            (REALM_STARFALL, RealmHazardKind::Shock),
            (REALM_UNMADE, RealmHazardKind::Drown),
        ] {
            let realm = realm_def(name).expect("realm 9/10 row");
            assert!(realm.tier >= 90);
            assert!(realm.biome_radius >= 50);
            assert!(realm.palette.floor != realm.palette.stone);
            assert_eq!(realm.mobs.len(), 20, "{} mob count", realm.name);
            let mut signatures = HashSet::new();
            for mob in realm.mobs {
                assert!(!mob.id.is_empty() && !mob.name.is_empty());
                assert!(mob.level.abs_diff(realm.tier) <= 4);
                assert!(mob.roam_radius > 0.0);
                assert!(mob.aggro_radius > 0.0 && mob.aggro_radius <= mob.roam_radius);
                let drops = realm_mob_drops(mob);
                assert!(!drops.is_empty(), "{} has no drops", mob.id);
                assert!(
                    signatures.insert(drops.to_vec()),
                    "{} does not have its own drop list",
                    mob.id
                );
                for item in drops {
                    assert!(Item::new_from_asset(item).is_ok(), "missing drop {item}");
                }
            }
            let node = realm.node.expect("realm 9/10 node");
            assert!(!node.id.is_empty() && !node.name.is_empty());
            assert!(Item::new_from_asset(node.item).is_ok());
            assert_eq!(node.sprite.mine_tool(), Some(ToolKind::Pick));
            assert!(node.sprite.default_loot_spec().is_some());
            assert_eq!(node.node_pos, node.marker_pos);
            let hazard = realm.hazard.expect("realm 9/10 hazard");
            assert_eq!(hazard.kind, kind);
            assert!(hazard.damage_per_tick > 0.0);
            assert!(hazard.tick_secs > 0.0);
            assert!(!hazard.warning.is_empty());
            assert!(Item::new_from_asset(hazard.ward_item).is_ok(), "missing ward item");
            assert!(hazard.warning.contains("Carry"), "warning must name a counter");
            assert!(hazard.shelter_radius > 0.0);
            let shelter = Vec2::new(
                hazard.shelter_pos[0] as f32,
                hazard.shelter_pos[1] as f32,
            );
            assert!(hazard_sheltered(&hazard, shelter));
            let center = Vec2::new(realm.center[0] as f32, realm.center[1] as f32);
            let dx = shelter.x - center.x;
            let dy = shelter.y - center.y;
            assert!((dx * dx + dy * dy).sqrt() <= realm.biome_radius as f32);
            assert!(!hazard_sheltered(&hazard, Vec2::new(0.0, 0.0)));
            let warning = realm_hazard_warning_content(realm, &hazard);
            assert!(
                matches!(&warning, Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(text) if text.contains(hazard.warning) && text.contains(realm.name)))
            );
            let (found_realm, found_hazard) = realm_hazard_at(center).expect("hazard at centre");
            assert_eq!(found_realm.id, realm.id);
            assert_eq!(found_hazard.id, hazard.id);

            let expected_mini = if name == REALM_DROWNED_MERIDIAN { 4 } else { 3 };
            let expected_story = if name == REALM_DROWNED_MERIDIAN { 2 } else { 1 };
            let mini = BOSSES
                .iter()
                .filter(|b| b.realm == name && b.kind == BossKind::MiniBoss)
                .count();
            assert_eq!(mini, expected_mini, "{name} mini-boss count");
            let story: Vec<_> = BOSSES
                .iter()
                .filter(|b| b.realm == name && b.kind == BossKind::StoryBoss)
                .collect();
            assert_eq!(story.len(), expected_story, "{name} story-boss count");
            let shard = story[0].shard_item.expect("story shard");
            assert!(Item::new_from_asset(shard).is_ok());
        }

        // Realm 10's story boss is a big one and has a world boss version.
        let story = boss("the_unmade").expect("realm 10 story boss");
        let world = boss("unmade_avatar").expect("realm 10 world boss version");
        assert_eq!(story.kind, BossKind::StoryBoss);
        assert_eq!(world.kind, BossKind::WorldBoss);
        assert_eq!(story.realm, REALM_UNMADE);
        assert_eq!(world.realm, REALM_UNMADE);
        assert!(story.health >= 90000.0 && story.scale >= 1.5);
        assert!(world.health > story.health && world.scale > story.scale);
        assert!(story.shard_item.is_some());
        assert!(world.shard_item.is_none());
        assert_eq!(world.arena_place, FINAL_ARENA_NAME);
        assert!(world_boss_spawn_def(world.id).is_some());
        assert!(world_boss_spawn_def(world.id).unwrap().any_realm);
    }

    #[test]
    fn full_ten_realm_portal_chain_ends_at_final_gate() {
        assert_eq!(REALMS.len(), 10);
        assert_eq!(REALM_PORTALS.len(), 10);
        assert_eq!(story_shard_items().len(), 10);
        assert_eq!(REALM_PORTALS.len(), 10, "one portal per story shard");
        for (i, portal) in REALM_PORTALS.iter().enumerate() {
            assert_eq!(portal.realm, ALL_REALMS[i], "{} realm order", portal.id);
            let shard_boss = BOSSES.iter().find(|b| {
                b.realm == portal.realm && b.shard_item == Some(portal.requires_shard)
            });
            assert!(shard_boss.is_some(), "{} has no story shard boss", portal.id);
            if i + 1 < REALM_PORTALS.len() {
                assert!(!portal.requires_all_shards);
                assert_eq!(portal.opens_realm, ALL_REALMS[i + 1], "{} opens wrong realm", portal.id);
            }
        }
        // Walk the chain from the first realm through every later realm.
        let mut current = ALL_REALMS[0];
        let mut reached = vec![current];
        for portal in REALM_PORTALS.iter().take(ALL_REALMS.len() - 1) {
            assert_eq!(portal.realm, current, "{} breaks the chain", portal.id);
            current = portal.opens_realm;
            reached.push(current);
        }
        assert_eq!(reached, ALL_REALMS);

        let gate = final_gate_portal().expect("final gate row");
        assert_eq!(gate.id, "unmade_gate");
        assert_eq!(gate.realm, REALM_UNMADE);
        assert!(gate.requires_all_shards);
        assert_eq!(gate.requires_shard, "common.items.boss_drops.realm_shard_unmade");
        let avatar = boss("unmade_avatar").unwrap();
        assert_eq!(gate.target_pos, avatar.arena_pos);
        assert_eq!(REALM_PORTALS.iter().filter(|p| p.requires_all_shards).count(), 1);
    }

    #[test]
    fn final_gate_rule_requires_all_ten_story_shards() {
        let gate = final_gate_portal().expect("final gate row");
        let shards = story_shard_items();
        assert_eq!(shards.len(), 10);
        let mut inv = Inventory::with_empty();
        assert!(!inventory_holds_all_story_shards(&inv));
        assert!(!portal_requirements_met(gate, &inv));
        for (i, shard) in shards.iter().enumerate() {
            inv.push(Item::new_from_asset_expect(shard)).expect("shard fits");
            let all = i + 1 == shards.len();
            assert_eq!(inventory_holds_all_story_shards(&inv), all);
            assert_eq!(portal_requirements_met(gate, &inv), all);
        }
        // One shard missing keeps the final gate sealed.
        let missing = inv.slots_with_id().find_map(|(slot_id, slot)| {
            let item = slot.as_ref()?;
            let id = item.item_definition_id().itemdef_id().map(str::to_owned);
            (id.as_deref() == Some(shards[0])).then_some(slot_id)
        });
        inv.remove(missing.expect("first shard slot"));
        assert!(!inventory_holds_all_story_shards(&inv));
        assert!(!portal_requirements_met(gate, &inv));

        // A normal portal needs only its own shard.
        let normal = real_portal("starfall_gate").expect("starfall gate");
        let mut one = Inventory::with_empty();
        one.push(Item::new_from_asset_expect(normal.requires_shard))
            .expect("shard fits");
        assert!(portal_requirements_met(normal, &one));
    }

    #[test]
    fn world_boss_spawn_table_is_rare_and_realm_wide() {
        assert!(!WORLD_BOSS_SPAWNS.is_empty());
        let mut ids = Vec::new();
        for row in WORLD_BOSS_SPAWNS {
            assert!(!ids.contains(&row.boss_id), "duplicate spawn row");
            ids.push(row.boss_id);
            let def = boss(row.boss_id).expect("spawn row boss exists");
            assert_eq!(def.kind, BossKind::WorldBoss);
            assert!(row.any_realm, "world boss must be able to spawn in any realm");
            assert!(row.spawn_chance > 0.0 && row.spawn_chance <= 0.05);
        }
        let row = world_boss_spawn_def("unmade_avatar").expect("avatar spawn row");
        assert!(roll_world_boss_spawn(0.0).is_some());
        assert!(roll_world_boss_spawn(row.spawn_chance * 0.5).is_some());
        assert!(roll_world_boss_spawn(row.spawn_chance + 0.01).is_none());
        assert!(roll_world_boss_spawn(1.0).is_none());
        assert!(roll_world_boss_spawn(-0.1).is_none());
        let def = boss("unmade_avatar").unwrap();
        let realm = realm_def(REALM_STARFALL).unwrap();
        let announce = world_boss_spawn_content(def, realm);
        assert!(
            matches!(&announce, Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(text) if text.contains(def.name) && text.contains(realm.name)))
        );
        assert_eq!(realm_at_position(Vec2::new(880.0, 200.0)).map(|r| r.name), Some(REALM_STARFALL));
    }

    #[test]
    fn final_boss_has_second_phase_with_new_attacks() {
        let def = boss("unmade_avatar").unwrap();
        let phase = second_phase_for(def.id).expect("avatar second phase");
        assert!(phase.health_fraction > 0.0 && phase.health_fraction < 1.0);
        assert!(phase.damage_multiplier > 1.0);
        assert!(phase.added_attacks.contains(&BossAttack::VoidNova));
        assert!(phase.added_attacks.contains(&BossAttack::StarfallRain));
        for attack in phase.added_attacks {
            assert!(!def.attack_patterns.contains(attack), "phase attack must be new");
        }
        assert!(second_phase_for("the_unmade").is_some());
        assert!(second_phase_for("starfall_archon").is_some());
        let content = phase_change_content(def, 2);
        assert!(
            matches!(&content, Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(text) if text.contains(def.name) && text.contains('2')))
        );
        for (key_fallback, expected) in [
            (final_gate_name_content(), "The Final Gate"),
            (final_gate_locked_content(), "all ten story shards"),
            (final_gate_open_content(), "The Last Arena"),
        ] {
            assert!(
                matches!(&key_fallback, Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(text) if text.contains(expected)))
            );
        }
    }

    #[test]
    fn ten_realm_bosses_have_two_phases_and_three_attacks() {
        let shard_bosses: Vec<_> = BOSSES
            .iter()
            .filter(|def| def.shard_item.is_some())
            .collect();
        assert_eq!(shard_bosses.len(), 10);
        for def in shard_bosses {
            let phase = second_phase_for(def.id)
                .unwrap_or_else(|| panic!("{} has no second phase", def.id));
            assert_eq!(phase.health_fraction, 0.5, "{} phase threshold", def.id);
            assert!(phase.damage_multiplier > 1.0, "{} phase damage", def.id);
            assert!(!phase.added_attacks.is_empty(), "{} phase attacks", def.id);
            for attack in phase.added_attacks {
                assert!(
                    !def.attack_patterns.contains(attack),
                    "{} phase attack must be new",
                    def.id
                );
            }
            for attack in [BossAttack::Melee, BossAttack::GroundSlam, BossAttack::Ranged] {
                assert!(
                    def.attack_patterns.contains(&attack),
                    "{} is missing {attack:?}",
                    def.id
                );
            }
        }
    }

    #[test]
    fn boss_attack_timings_are_clear() {
        assert!(BOSS_MELEE_WINDUP_SECS > 0.0);
        assert!(BOSS_AREA_WINDUP_SECS > 0.0);
        assert!(BOSS_RANGED_WINDUP_SECS > 0.0);
        assert_eq!(boss_attack_windup_secs(BossAttack::Melee), BOSS_MELEE_WINDUP_SECS);
        assert_eq!(
            boss_attack_windup_secs(BossAttack::GroundSlam),
            BOSS_AREA_WINDUP_SECS
        );
        assert_eq!(
            boss_attack_windup_secs(BossAttack::Ranged),
            BOSS_RANGED_WINDUP_SECS
        );
        assert!(boss_attack_has_ground_mark(BossAttack::GroundSlam));
        assert!(boss_attack_has_ground_mark(BossAttack::VoidNova));
        assert!(boss_attack_has_ground_mark(BossAttack::StarfallRain));
        assert!(!boss_attack_has_ground_mark(BossAttack::Melee));
        assert!(!boss_attack_has_ground_mark(BossAttack::Ranged));
    }

    #[test]
    fn arena_hazards_tie_to_realm_and_hurt_both() {
        assert_eq!(BOSS_ARENA_HAZARDS.len(), 12);
        let mut kinds = HashSet::new();
        for def in BOSSES.iter().filter(|def| def.shard_item.is_some()) {
            let hazard = arena_hazard_for_boss(def.id)
                .unwrap_or_else(|| panic!("{} has no arena hazard", def.id));
            assert_eq!(hazard.realm, def.realm, "{} hazard realm", def.id);
            assert!(hazard.damage_per_tick > 0.0 && hazard.tick_secs > 0.0);
            assert!(hazard.radius > 0.0);
            kinds.insert(hazard.kind);
            let anchor = Vec3::new(100.0, 100.0, 5.0);
            let center = arena_hazard_pos(hazard, anchor);
            assert!(arena_hazard_inside(hazard, anchor, center));
            assert!(arena_hazard_inside(hazard, anchor, center + Vec3::unit_x() * 0.5));
            assert!(!arena_hazard_inside(
                hazard,
                anchor,
                center + Vec3::unit_x() * (hazard.radius + 1.0)
            ));
        }
        for kind in [
            ArenaHazardKind::FireVent,
            ArenaHazardKind::Icefall,
            ArenaHazardKind::PoisonPool,
            ArenaHazardKind::Lightning,
            ArenaHazardKind::ShiftingSand,
        ] {
            assert!(kinds.contains(&kind), "missing hazard kind {kind:?}");
        }
        assert!(!arena_hazard_pulse_due(1.0, 2.0));
        assert!(arena_hazard_pulse_due(2.0, 2.0));
    }

    #[test]
    fn boss_add_waves_call_realm_mobs_until_twenty_percent() {
        for boss_idx in 0..10 {
            for wave in 0..2 {
                let count = boss_add_wave_count(boss_idx, wave);
                assert!((2..=4).contains(&count), "wave count {count}");
            }
        }
        let mut called = [false; 2];
        assert_eq!(boss_add_wave_due(0.9, &called, 0), None);
        let (wave, count) = boss_add_wave_due(0.75, &called, 0).expect("first wave");
        assert_eq!(wave, 0);
        assert!((2..=4).contains(&count));
        called[0] = true;
        assert_eq!(boss_add_wave_due(0.75, &called, 0), None);
        let (wave, count) = boss_add_wave_due(0.5, &called, 0).expect("second wave");
        assert_eq!(wave, 1);
        assert!((2..=4).contains(&count));
        called[1] = true;
        let untouched = [false; 2];
        assert_eq!(boss_add_wave_due(0.2, &untouched, 0), None);
        assert_eq!(boss_add_wave_due(0.19, &untouched, 0), None);
        assert_eq!(boss_add_wave_due(0.1, &called, 0), None);
    }

    #[test]
    fn boss_shard_drop_has_item_portal_and_message() {
        let mut portals = HashSet::new();
        let mut shards = HashSet::new();
        for def in BOSSES.iter().filter(|def| def.shard_item.is_some()) {
            let shard = def.shard_item.expect("shard boss");
            assert!(shards.insert(shard), "duplicate shard {shard}");
            assert!(
                boss_loot_items(def)
                    .iter()
                    .any(|item| item.item_definition_id().itemdef_id() == Some(shard)),
                "{} loot has no shard",
                def.id
            );
            let portal = portal_for_shard(shard)
                .unwrap_or_else(|| panic!("{} shard has no portal", def.id));
            assert!(portals.insert(portal.id), "duplicate portal {}", portal.id);
            let message = shard_drop_message(def);
            assert!(message.contains(def.name) && message.contains(shard));
        }
        assert_eq!(portals.len(), 10);
        assert!(shard_drop_message(&boss("unmade_avatar").unwrap()).contains("no realm shard"));
    }

    #[test]
    fn realm_node_map_markers_have_names_and_positions() {
        let mut ids = Vec::new();
        let mut positions = Vec::new();
        for realm in REALMS.iter().filter(|realm| realm.node.is_some()) {
            let node = realm.node.unwrap();
            assert!(!ids.contains(&node.id), "duplicate node id {}", node.id);
            ids.push(node.id);
            assert!(
                !positions.contains(&node.marker_pos),
                "duplicate marker position {:?}",
                node.marker_pos
            );
            positions.push(node.marker_pos);
            assert_eq!(
                realm_node_marker_label_content(&node),
                realm_node_name_content(&node)
            );
            let label = realm_node_marker_label_content(&node);
            assert!(
                matches!(&label, Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(name) if name == node.name))
            );
            let desc = realm_node_desc_content(&node);
            assert!(
                matches!(&desc, Content::WithFallback(_, plain) if matches!(&**plain, Content::Plain(text) if text == node.description))
            );
            for mob in realm.mobs {
                let name = match realm_mob_name_content(mob) {
                    Content::Plain(name) => name,
                    other => panic!("unexpected nameplate content: {other:?}"),
                };
                assert!(name.contains(mob.name));
                assert!(name.contains("Lv "));
            }
        }
        assert_eq!(ids.len(), 10);
        assert_eq!(positions.len(), 10);
        for mob in REALMS
            .iter()
            .flat_map(|realm| realm.mobs.iter())
        {
            assert!(!ids.contains(&mob.id), "mob id collides with node id");
        }
    }

    #[test]
    fn boss_names_resolve_from_localized_entity_names() {
        for boss in BOSSES {
            let content = boss_name_content(boss);
            assert_eq!(boss_for_content(&content).map(|b| b.id), Some(boss.id));
            let plain = Content::Plain(boss.name.to_owned());
            assert_eq!(boss_for_content(&plain).map(|b| b.id), Some(boss.id));
        }
    }

    #[test]
    fn boss_party_scale_grows_for_five_players() {
        assert_eq!(boss_party_scale(0), 1.0);
        assert_eq!(boss_party_scale(1), 1.0);
        assert!((boss_party_scale(2) - 1.45).abs() < 1e-6);
        assert!((boss_party_scale(3) - 1.9).abs() < 1e-6);
        assert!((boss_party_scale(4) - 2.35).abs() < 1e-6);
        assert!((boss_party_scale(5) - 2.8).abs() < 1e-6);
        assert_eq!(boss_party_scale(5), boss_party_scale(9));
        assert!(boss_party_scale(5) >= 2.0);
        assert_eq!(PARTY_MAX_SIZE, 5);
    }

    #[test]
    fn shared_boss_credit_pays_only_in_arena_party_members() {
        // Party 7: players 1, 2 and 4 are in the arena, player 3 is outside.
        // Player 9 is in another party, player 10 is solo; both are in the arena.
        let players = [
            (1u32, Some(7u32), true),
            (2, Some(7), true),
            (3, Some(7), false),
            (4, Some(7), true),
            (9, Some(8), true),
            (10, None, true),
        ];
        assert_eq!(
            shared_credit_recipients(SharedCreditTarget::Party(7), &players),
            vec![1, 2, 4]
        );
        assert_eq!(
            shared_credit_recipients(SharedCreditTarget::Solo(10), &players),
            vec![10]
        );
        assert_eq!(
            shared_credit_recipients(SharedCreditTarget::Solo(9), &players),
            vec![9]
        );
        // A solo player outside the arena gets nothing.
        assert!(shared_credit_recipients(
            SharedCreditTarget::<u32, u32>::Solo(11),
            &[(11u32, None, false), (12u32, None, true)]
        )
        .is_empty());
        // Party 8's member gets nothing from party 7's credit.
        assert!(!shared_credit_recipients(SharedCreditTarget::Party(7), &players).contains(&9));
    }

    #[test]
    fn party_revive_rule_allows_once_per_boss_fight() {
        assert_eq!(
            party_revive_decision(true, false, true),
            PartyReviveDecision::Allow
        );
        assert_eq!(
            party_revive_decision(true, true, true),
            PartyReviveDecision::AlreadyRevived
        );
        assert_eq!(
            party_revive_decision(false, false, true),
            PartyReviveDecision::NotPartyMember
        );
        assert_eq!(
            party_revive_decision(true, false, false),
            PartyReviveDecision::NoBossFight
        );
    }
}
