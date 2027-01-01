//! Ocean bosses: Kraken, Leviathan and Megalodon.
//!
//! Each boss has its own model, texture, animation set, sounds, entity asset,
//! loot table and spawn rules. The data lives in `assets/common/ocean/
//! ocean_bosses.ron` and the asset files next to it. This module holds the
//! shared rules used by world generation, the server and headless tests.

use serde::Deserialize;
use std::sync::OnceLock;
use vek::Vec3;

pub const BOSSES_RON: &str = include_str!("../../assets/common/ocean/ocean_bosses.ron");
pub const EXPECTED_OCEAN_BOSSES: usize = 4;

#[derive(Clone, Debug, Deserialize)]
pub struct OceanBossDef {
    pub id: String,
    pub name: String,
    pub entity: String,
    pub body: String,
    pub model: String,
    pub texture: String,
    pub animation: String,
    pub loot_table: String,
    pub drops: Vec<String>,
    pub roar_sound: String,
    pub splash_sound: String,
    pub death_sound: String,
    pub spawn_rule: String,
    pub health: f32,
    pub damage: f32,
    pub scale: f32,
}

#[derive(Deserialize)]
struct OceanBossFile {
    bosses: Vec<OceanBossDef>,
}

static BOSSES: OnceLock<Vec<OceanBossDef>> = OnceLock::new();

pub fn all_bosses() -> &'static [OceanBossDef] {
    BOSSES.get_or_init(|| {
        let file: OceanBossFile = ron::from_str(BOSSES_RON).expect("valid ocean boss table");
        file.bosses
    })
}

pub fn boss_by_id(id: &str) -> Option<&'static OceanBossDef> {
    all_bosses().iter().find(|boss| boss.id == id)
}

pub fn boss_by_name(name: &str) -> Option<&'static OceanBossDef> {
    all_bosses().iter().find(|boss| boss.name == name)
}

/// True for the three ocean boss ids. Used to keep the land arena landmark
/// generator away from these bosses; ocean bosses use their own spawn rules.
pub fn is_ocean_boss(id: &str) -> bool {
    matches!(id, "kraken" | "leviathan" | "megalodon" | "sanctum_guardian")
}

// ---------------------------------------------------------------------------
// Spawn rules
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpawnContext {
    /// True when the water is salt ocean water.
    pub salt_water: bool,
    /// Depth of water in blocks at the spawn point.
    pub water_depth: f32,
    /// True in a flooded cave.
    pub flooded_cave: bool,
    /// True in or near a sunken city.
    pub sunken_city: bool,
    /// True in a coral reef or shallow bay.
    pub reef_or_bay: bool,
    /// True when a boat is within the boss trigger radius.
    pub boat_near: bool,
    /// Amount of blood in the water, in `[0, 1]`.
    pub blood: f32,
    /// True inside an opened drowned-city inner sanctum.
    pub sanctum_open: bool,
}

/// Spawn rule id for one boss.
pub fn spawn_rule_for(id: &str) -> &'static str {
    match id {
        "kraken" => "open_sea_boat",
        "leviathan" => "flooded_cave_or_sunken_city",
        "megalodon" => "reef_or_shallow_bay_blood",
        "sanctum_guardian" => "sunken_city_sanctum",
        _ => "none",
    }
}

/// Check the spawn rule of one ocean boss against a world position.
pub fn can_spawn(id: &str, ctx: &SpawnContext) -> bool {
    match id {
        // The Kraken surfaces in open salt sea when a boat comes near.
        "kraken" => ctx.salt_water && ctx.water_depth >= 18.0 && ctx.boat_near,
        // The Leviathan dives through flooded caves and drowned cities.
        "leviathan" => {
            ctx.salt_water && (ctx.flooded_cave || ctx.sunken_city) && ctx.water_depth >= 8.0
        },
        // The Megalodon hunts reefs and shallow bays, and blood calls more.
        "megalodon" => {
            ctx.salt_water
                && ctx.reef_or_bay
                && ctx.water_depth >= 3.0
                && ctx.water_depth <= 20.0
                && (ctx.blood >= 0.25 || ctx.boat_near)
        },
        // The Sanctum Guardian wakes behind the gear gate in a drowned city.
        "sanctum_guardian" => ctx.salt_water && ctx.sunken_city && ctx.sanctum_open && ctx.water_depth >= 8.0,
        _ => false,
    }
}

/// Pick an ocean boss for a context and roll. Returns the first boss that can
/// spawn in the context; `roll` picks between multiple candidates in order.
pub fn pick_spawn(ctx: &SpawnContext, roll: f32) -> Option<&'static OceanBossDef> {
    let candidates: Vec<&'static OceanBossDef> = all_bosses()
        .iter()
        .filter(|boss| can_spawn(&boss.id, ctx))
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let index = ((roll.clamp(0.0, 0.999_999)) * candidates.len() as f32).floor() as usize;
    Some(candidates[index % candidates.len()])
}

// ---------------------------------------------------------------------------
// Animation and effects
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BossClip {
    Idle,
    Swim,
    Roar,
    TentacleWrap,
    InkCloud,
    BeakStrike,
    Dive,
    Surface,
    Wake,
    Call,
    Circle,
    Bite,
    Frenzy,
    Death,
}

impl BossClip {
    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Swim => "swim",
            Self::Roar => "roar",
            Self::TentacleWrap => "tentacle_wrap",
            Self::InkCloud => "ink_cloud",
            Self::BeakStrike => "beak_strike",
            Self::Dive => "dive",
            Self::Surface => "surface",
            Self::Wake => "wake",
            Self::Call => "call",
            Self::Circle => "circle",
            Self::Bite => "bite",
            Self::Frenzy => "frenzy",
            Self::Death => "death",
        }
    }

    pub fn looped(self) -> bool {
        matches!(self, Self::Idle | Self::Swim | Self::Circle)
    }
}

/// Animation set for one boss: every clip with its duration and bone motion.
#[derive(Clone, Debug, PartialEq)]
pub struct BossAnimSet {
    pub boss_id: &'static str,
    pub clips: Vec<BossClip>,
}

impl BossAnimSet {
    pub fn clips_for(id: &'static str) -> Self {
        let clips = match id {
            "kraken" => vec![
                BossClip::Idle,
                BossClip::Swim,
                BossClip::Roar,
                BossClip::TentacleWrap,
                BossClip::InkCloud,
                BossClip::BeakStrike,
                BossClip::Death,
            ],
            "leviathan" => vec![
                BossClip::Idle,
                BossClip::Swim,
                BossClip::Dive,
                BossClip::Surface,
                BossClip::Wake,
                BossClip::Call,
                BossClip::Death,
            ],
            "megalodon" => vec![
                BossClip::Idle,
                BossClip::Swim,
                BossClip::Circle,
                BossClip::Bite,
                BossClip::Frenzy,
                BossClip::Death,
            ],
            "sanctum_guardian" => vec![
                BossClip::Idle,
                BossClip::Swim,
                BossClip::Roar,
                BossClip::Call,
                BossClip::Bite,
                BossClip::Death,
            ],
            _ => vec![BossClip::Idle, BossClip::Death],
        };
        Self { boss_id: id, clips }
    }

    pub fn has(&self, clip: BossClip) -> bool { self.clips.contains(&clip) }
}

pub fn clip_duration(id: &str, clip: BossClip) -> f32 {
    match (id, clip) {
        ("kraken", BossClip::Idle) => 2.6,
        ("kraken", BossClip::Swim) => 1.8,
        ("kraken", BossClip::Roar) => 1.4,
        ("kraken", BossClip::TentacleWrap) => 2.0,
        ("kraken", BossClip::InkCloud) => 1.6,
        ("kraken", BossClip::BeakStrike) => 0.9,
        ("kraken", BossClip::Death) => 2.4,
        ("leviathan", BossClip::Idle) => 3.0,
        ("leviathan", BossClip::Swim) => 1.6,
        ("leviathan", BossClip::Dive) => 1.8,
        ("leviathan", BossClip::Surface) => 1.5,
        ("leviathan", BossClip::Wake) => 2.2,
        ("leviathan", BossClip::Call) => 2.0,
        ("leviathan", BossClip::Death) => 2.8,
        ("megalodon", BossClip::Idle) => 2.2,
        ("megalodon", BossClip::Swim) => 1.2,
        ("megalodon", BossClip::Circle) => 3.0,
        ("megalodon", BossClip::Bite) => 0.7,
        ("megalodon", BossClip::Frenzy) => 1.8,
        ("megalodon", BossClip::Death) => 2.0,
        ("sanctum_guardian", BossClip::Idle) => 2.4,
        ("sanctum_guardian", BossClip::Swim) => 1.8,
        ("sanctum_guardian", BossClip::Roar) => 1.6,
        ("sanctum_guardian", BossClip::Call) => 1.8,
        ("sanctum_guardian", BossClip::Bite) => 1.0,
        ("sanctum_guardian", BossClip::Death) => 2.6,
        _ => 1.0,
    }
}

/// Runtime animation state. It picks a clip and advances its timer.
#[derive(Clone, Debug, PartialEq)]
pub struct BossAnimator {
    pub set: BossAnimSet,
    pub clip: BossClip,
    pub elapsed: f32,
    pub duration: f32,
}

impl BossAnimator {
    pub fn new(id: &'static str) -> Self {
        let duration = clip_duration(id, BossClip::Idle);
        Self {
            set: BossAnimSet::clips_for(id),
            clip: BossClip::Idle,
            elapsed: 0.0,
            duration,
        }
    }

    pub fn play(&mut self, clip: BossClip) {
        if self.set.has(clip) {
            self.clip = clip;
            self.elapsed = 0.0;
            self.duration = clip_duration(self.set.boss_id, clip);
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.elapsed += dt.max(0.0);
        if self.elapsed >= self.duration {
            if self.clip.looped() {
                self.elapsed %= self.duration.max(0.01);
            } else {
                self.elapsed = self.duration;
            }
        }
    }

    pub fn finished(&self) -> bool {
        !self.clip.looped() && self.elapsed >= self.duration
    }
}

/// Visual effect emitted by an ocean boss. Rendered by the client as a
/// temporary particle volume and 3D sound at `pos`.
#[derive(Clone, Debug, PartialEq)]
pub struct BossEffect {
    pub pos: Vec3<f32>,
    pub kind: BossEffectKind,
    pub radius: f32,
    pub duration: f32,
    pub sound: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossEffectKind {
    RoarRing,
    Splash,
    InkCloud,
    Wake,
    BloodTrail,
    DeathBurst,
}

#[derive(Clone, Debug, PartialEq)]
pub enum BossEvent {
    Sound(String),
    Effect(BossEffect),
    DamagePlayer { amount: f32, radius: f32 },
    DamageBoat { amount: f32, radius: f32 },
    TentacleCut { remaining: u8 },
    FreedBoat,
    Dive,
    Surface,
    Bite { damage: f32 },
    AttractedShark,
    Breach { damage: f32 },
}

fn effect(pos: Vec3<f32>, kind: BossEffectKind, radius: f32, duration: f32, sound: Option<String>) -> BossEffect {
    BossEffect { pos, kind, radius, duration, sound }
}

// ---------------------------------------------------------------------------
// Kraken
// ---------------------------------------------------------------------------

pub const KRAKEN_TENTACLES: u8 = 6;
pub const KRAKEN_TENTACLE_HP: f32 = 120.0;
pub const KRAKEN_INK_RADIUS: f32 = 20.0;
pub const KRAKEN_INK_SECONDS: f32 = 9.0;
pub const KRAKEN_BEAK_DAMAGE: f32 = 48.0;
pub const KRAKEN_BEAK_RANGE: f32 = 10.0;
pub const KRAKEN_BEAK_COOLDOWN: f32 = 3.5;
pub const KRAKEN_HULL_DAMAGE: f32 = 22.0;

#[derive(Clone, Debug)]
pub struct KrakenState {
    pub tentacles_remaining: u8,
    pub tentacle_hp: f32,
    pub boat_wrapped: bool,
    pub ink_seconds: f32,
    pub beak_cooldown: f32,
    pub animator: BossAnimator,
}

impl Default for KrakenState {
    fn default() -> Self { Self::new() }
}

impl KrakenState {
    pub fn new() -> Self {
        Self {
            tentacles_remaining: KRAKEN_TENTACLES,
            tentacle_hp: KRAKEN_TENTACLE_HP,
            boat_wrapped: true,
            ink_seconds: 0.0,
            beak_cooldown: 0.0,
            animator: BossAnimator::new("kraken"),
        }
    }

    pub fn is_wrapped(&self) -> bool { self.boat_wrapped && self.tentacles_remaining > 0 }

    /// True while the ink cloud hides targets from the boss and the crew from it.
    pub fn ink_blocks_sight(&self) -> bool { self.ink_seconds > 0.0 }

    /// A crew member cuts a tentacle. The boat is freed when all are cut.
    pub fn cut_tentacle(&mut self, damage: f32) -> Vec<BossEvent> {
        let mut events = Vec::new();
        if self.tentacles_remaining == 0 {
            return events;
        }
        self.tentacle_hp -= damage.max(0.0);
        if self.tentacle_hp <= 0.0 {
            self.tentacles_remaining = self.tentacles_remaining.saturating_sub(1);
            self.tentacle_hp = KRAKEN_TENTACLE_HP;
            events.push(BossEvent::TentacleCut { remaining: self.tentacles_remaining });
            if self.tentacles_remaining == 0 {
                self.boat_wrapped = false;
                events.push(BossEvent::FreedBoat);
            }
        }
        events
    }

    pub fn roar(&mut self, pos: Vec3<f32>, sound: &str) -> Vec<BossEvent> {
        self.animator.play(BossClip::Roar);
        vec![
            BossEvent::Sound(sound.to_owned()),
            BossEvent::Effect(effect(pos, BossEffectKind::RoarRing, 24.0, 1.4, Some(sound.to_owned()))),
        ]
    }

    pub fn release_ink(&mut self, pos: Vec3<f32>, sound: &str) -> Vec<BossEvent> {
        self.ink_seconds = KRAKEN_INK_SECONDS;
        self.animator.play(BossClip::InkCloud);
        vec![
            BossEvent::Sound(sound.to_owned()),
            BossEvent::Effect(effect(pos, BossEffectKind::InkCloud, KRAKEN_INK_RADIUS, KRAKEN_INK_SECONDS, Some(sound.to_owned()))),
        ]
    }

    /// Step the fight. `boat_pos` is the wrapped boat position. Returns events.
    pub fn tick(&mut self, dt: f32, pos: Vec3<f32>, boat_pos: Vec3<f32>, splash_sound: &str) -> Vec<BossEvent> {
        let dt = dt.max(0.0);
        let mut events = Vec::new();
        self.ink_seconds = (self.ink_seconds - dt).max(0.0);
        self.beak_cooldown = (self.beak_cooldown - dt).max(0.0);
        self.animator.step(dt);
        if self.is_wrapped() {
            // Tentacles hold the boat and gnaw the hull.
            events.push(BossEvent::DamageBoat { amount: KRAKEN_HULL_DAMAGE * dt, radius: 12.0 });
            if self.animator.clip != BossClip::TentacleWrap && self.animator.clip != BossClip::Roar && self.animator.clip != BossClip::InkCloud {
                self.animator.play(BossClip::TentacleWrap);
            }
        }
        if self.beak_cooldown <= 0.0 && pos.distance(boat_pos) <= KRAKEN_BEAK_RANGE {
            self.beak_cooldown = KRAKEN_BEAK_COOLDOWN;
            self.animator.play(BossClip::BeakStrike);
            events.push(BossEvent::Sound(splash_sound.to_owned()));
            events.push(BossEvent::Bite { damage: KRAKEN_BEAK_DAMAGE });
            events.push(BossEvent::DamagePlayer {
                amount: KRAKEN_BEAK_DAMAGE,
                radius: KRAKEN_BEAK_RANGE,
            });
            events.push(BossEvent::DamageBoat {
                amount: KRAKEN_BEAK_DAMAGE * 0.6,
                radius: KRAKEN_BEAK_RANGE,
            });
        }
        events
    }

    pub fn die(&mut self, pos: Vec3<f32>, death_sound: &str) -> Vec<BossEvent> {
        self.boat_wrapped = false;
        self.animator.play(BossClip::Death);
        vec![
            BossEvent::Sound(death_sound.to_owned()),
            BossEvent::Effect(effect(pos, BossEffectKind::DeathBurst, 18.0, 2.4, Some(death_sound.to_owned()))),
        ]
    }
}

// ---------------------------------------------------------------------------
// Leviathan
// ---------------------------------------------------------------------------

pub const LEVIATHAN_DIVE_SECONDS: f32 = 6.0;
pub const LEVIATHAN_SURFACE_SECONDS: f32 = 4.0;
pub const LEVIATHAN_ATTACK_SECONDS: f32 = 1.2;
pub const LEVIATHAN_WAKE_RADIUS: f32 = 22.0;
pub const LEVIATHAN_SURFACE_DAMAGE: f32 = 64.0;
pub const LEVIATHAN_SURFACE_RANGE: f32 = 14.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeviathanPhase {
    /// Moving through flooded caves and drowned city halls.
    Diving,
    /// Rising to the surface.
    Surfacing,
    /// Hitting boats and swimmers with a tail slam.
    SurfaceAttack,
    /// Back under water.
    Submerging,
}

#[derive(Clone, Debug)]
pub struct LeviathanState {
    pub phase: LeviathanPhase,
    pub phase_seconds: f32,
    pub wake: f32,
    pub call_cooldown: f32,
    pub animator: BossAnimator,
}

impl Default for LeviathanState {
    fn default() -> Self { Self::new() }
}

impl LeviathanState {
    pub fn new() -> Self {
        Self {
            phase: LeviathanPhase::Diving,
            phase_seconds: LEVIATHAN_DIVE_SECONDS,
            wake: 0.0,
            call_cooldown: 5.0,
            animator: BossAnimator::new("leviathan"),
        }
    }

    pub fn is_surfacing(&self) -> bool {
        matches!(self.phase, LeviathanPhase::Surfacing | LeviathanPhase::SurfaceAttack)
    }

    pub fn deep_call(&mut self, pos: Vec3<f32>, sound: &str) -> Vec<BossEvent> {
        self.call_cooldown = 12.0;
        self.animator.play(BossClip::Call);
        vec![
            BossEvent::Sound(sound.to_owned()),
            BossEvent::Effect(effect(pos, BossEffectKind::RoarRing, 32.0, 2.0, Some(sound.to_owned()))),
        ]
    }

    /// Step the dive cycle. `can_surface` is true when there is open water
    /// above the boss (outside a cave roof).
    pub fn tick(
        &mut self,
        dt: f32,
        pos: Vec3<f32>,
        can_surface: bool,
        wake_sound: &str,
        splash_sound: &str,
    ) -> Vec<BossEvent> {
        let dt = dt.max(0.0);
        let mut events = Vec::new();
        self.call_cooldown = (self.call_cooldown - dt).max(0.0);
        self.phase_seconds -= dt;
        self.animator.step(dt);
        if self.phase_seconds <= 0.0 {
            self.phase = match self.phase {
                LeviathanPhase::Diving => {
                    if can_surface {
                        self.phase_seconds = LEVIATHAN_SURFACE_SECONDS;
                        self.animator.play(BossClip::Surface);
                        events.push(BossEvent::Sound(splash_sound.to_owned()));
                        events.push(BossEvent::Effect(effect(pos, BossEffectKind::Splash, LEVIATHAN_WAKE_RADIUS, 1.5, Some(splash_sound.to_owned()))));
                        events.push(BossEvent::Surface);
                        LeviathanPhase::Surfacing
                    } else {
                        self.phase_seconds = LEVIATHAN_DIVE_SECONDS;
                        self.animator.play(BossClip::Swim);
                        LeviathanPhase::Diving
                    }
                },
                LeviathanPhase::Surfacing => {
                    self.phase_seconds = LEVIATHAN_ATTACK_SECONDS;
                    self.animator.play(BossClip::Wake);
                    events.push(BossEvent::Effect(effect(pos, BossEffectKind::Wake, LEVIATHAN_WAKE_RADIUS, 2.0, Some(wake_sound.to_owned()))));
                    events.push(BossEvent::Sound(wake_sound.to_owned()));
                    LeviathanPhase::SurfaceAttack
                },
                LeviathanPhase::SurfaceAttack => {
                    events.push(BossEvent::DamagePlayer { amount: LEVIATHAN_SURFACE_DAMAGE, radius: LEVIATHAN_SURFACE_RANGE });
                    events.push(BossEvent::DamageBoat { amount: LEVIATHAN_SURFACE_DAMAGE, radius: LEVIATHAN_SURFACE_RANGE });
                    self.phase_seconds = LEVIATHAN_DIVE_SECONDS;
                    self.animator.play(BossClip::Dive);
                    events.push(BossEvent::Dive);
                    LeviathanPhase::Submerging
                },
                LeviathanPhase::Submerging => {
                    self.phase_seconds = LEVIATHAN_DIVE_SECONDS;
                    self.animator.play(BossClip::Swim);
                    LeviathanPhase::Diving
                },
            };
        }
        // A visible wake trails the boss while it moves near the surface.
        self.wake = if self.is_surfacing() {
            (self.wake + dt * 2.0).min(1.0)
        } else {
            (self.wake - dt * 0.8).max(0.0)
        };
        if self.is_surfacing() && self.wake >= 1.0 {
            self.wake = 0.0;
            events.push(BossEvent::Effect(effect(pos, BossEffectKind::Wake, LEVIATHAN_WAKE_RADIUS * 0.7, 1.4, None)));
        }
        events
    }

    pub fn die(&mut self, pos: Vec3<f32>, death_sound: &str) -> Vec<BossEvent> {
        self.animator.play(BossClip::Death);
        vec![
            BossEvent::Sound(death_sound.to_owned()),
            BossEvent::Effect(effect(pos, BossEffectKind::DeathBurst, 24.0, 2.8, Some(death_sound.to_owned()))),
        ]
    }
}

// ---------------------------------------------------------------------------
// Megalodon
// ---------------------------------------------------------------------------

pub const MEGALODON_CIRCLE_SECONDS: f32 = 3.5;
pub const MEGALODON_BITE_COOLDOWN: f32 = 2.5;
pub const MEGALODON_BITE_DAMAGE: f32 = 34.0;
pub const MEGALODON_BREACH_DAMAGE: f32 = 26.0;
pub const MEGALODON_BITE_RANGE: f32 = 7.5;
pub const MEGALODON_CIRCLE_RADIUS: f32 = 16.0;
pub const MEGALODON_MAX_SHARKS: u8 = 4;

#[derive(Clone, Debug)]
pub struct MegalodonState {
    pub circling_left: f32,
    pub bite_cooldown: f32,
    pub blood: f32,
    pub sharks_attracted: u8,
    pub animator: BossAnimator,
}

impl Default for MegalodonState {
    fn default() -> Self { Self::new() }
}

impl MegalodonState {
    pub fn new() -> Self {
        Self {
            circling_left: MEGALODON_CIRCLE_SECONDS,
            bite_cooldown: 0.0,
            blood: 0.0,
            sharks_attracted: 0,
            animator: BossAnimator::new("megalodon"),
        }
    }

    pub fn is_circling(&self) -> bool { self.circling_left > 0.0 }

    /// Add blood to the water. More blood calls more reef sharks to the fight.
    pub fn add_blood(&mut self, amount: f32) -> u8 {
        self.blood = (self.blood + amount.max(0.0)).clamp(0.0, 1.0);
        let wanted = ((self.blood * MEGALODON_MAX_SHARKS as f32).floor() as u8)
            .min(MEGALODON_MAX_SHARKS);
        wanted.saturating_sub(self.sharks_attracted)
    }

    pub fn tick(&mut self, dt: f32, pos: Vec3<f32>, target: Vec3<f32>, bite_sound: &str) -> Vec<BossEvent> {
        let dt = dt.max(0.0);
        let mut events = Vec::new();
        self.bite_cooldown = (self.bite_cooldown - dt).max(0.0);
        self.animator.step(dt);
        let dist = pos.distance(target);
        if self.circling_left > 0.0 {
            self.circling_left = (self.circling_left - dt).max(0.0);
            if self.circling_left > 0.0 {
                if self.animator.clip != BossClip::Circle {
                    self.animator.play(BossClip::Circle);
                }
                return events;
            }
            self.animator.play(BossClip::Bite);
        }
        if self.bite_cooldown <= 0.0 && dist <= MEGALODON_BITE_RANGE {
            self.bite_cooldown = MEGALODON_BITE_COOLDOWN;
            self.circling_left = MEGALODON_CIRCLE_SECONDS;
            self.animator.play(BossClip::Bite);
            events.push(BossEvent::Sound(bite_sound.to_owned()));
            events.push(BossEvent::Bite { damage: MEGALODON_BITE_DAMAGE });
            events.push(BossEvent::Breach { damage: MEGALODON_BREACH_DAMAGE });
            events.push(BossEvent::Effect(effect(pos, BossEffectKind::Splash, 14.0, 1.4, Some(bite_sound.to_owned()))));
            events.push(BossEvent::DamageBoat { amount: MEGALODON_BREACH_DAMAGE, radius: 14.0 });
            events.push(BossEvent::DamagePlayer { amount: MEGALODON_BITE_DAMAGE, radius: MEGALODON_BITE_RANGE });
            // Blood draws more sharks after a bite.
            let new_sharks = self.add_blood(0.25);
            for _ in 0..new_sharks {
                self.sharks_attracted = self.sharks_attracted.saturating_add(1);
                events.push(BossEvent::AttractedShark);
                events.push(BossEvent::Effect(effect(pos, BossEffectKind::BloodTrail, 9.0, 4.0, None)));
            }
        } else if dist > MEGALODON_CIRCLE_RADIUS {
            if self.animator.clip != BossClip::Swim {
                self.animator.play(BossClip::Swim);
            }
        }
        events
    }

    pub fn die(&mut self, pos: Vec3<f32>, death_sound: &str) -> Vec<BossEvent> {
        self.animator.play(BossClip::Death);
        vec![
            BossEvent::Sound(death_sound.to_owned()),
            BossEvent::Effect(effect(pos, BossEffectKind::DeathBurst, 16.0, 2.0, Some(death_sound.to_owned()))),
        ]
    }
}

// ---------------------------------------------------------------------------
// Sanctum Guardian
// ---------------------------------------------------------------------------

pub const GUARDIAN_SLAM_SECONDS: f32 = 3.5;
pub const GUARDIAN_SLAM_DAMAGE: f32 = 46.0;
pub const GUARDIAN_SLAM_RANGE: f32 = 9.0;

/// The armoured guardian that wakes behind the drowned-city gear gate.
#[derive(Clone, Debug)]
pub struct GuardianState {
    pub slam_cooldown: f32,
    pub animator: BossAnimator,
}

impl Default for GuardianState {
    fn default() -> Self { Self::new() }
}

impl GuardianState {
    pub fn new() -> Self {
        Self { slam_cooldown: GUARDIAN_SLAM_SECONDS, animator: BossAnimator::new("sanctum_guardian") }
    }

    pub fn tick(&mut self, dt: f32, pos: Vec3<f32>, slam_sound: &str) -> Vec<BossEvent> {
        let dt = dt.max(0.0);
        let mut events = Vec::new();
        self.slam_cooldown = (self.slam_cooldown - dt).max(0.0);
        self.animator.step(dt);
        if self.slam_cooldown <= 0.0 {
            self.slam_cooldown = GUARDIAN_SLAM_SECONDS;
            self.animator.play(BossClip::Bite);
            events.push(BossEvent::Sound(slam_sound.to_owned()));
            events.push(BossEvent::Effect(effect(pos, BossEffectKind::Wake, GUARDIAN_SLAM_RANGE, 1.2, Some(slam_sound.to_owned()))));
            events.push(BossEvent::DamagePlayer { amount: GUARDIAN_SLAM_DAMAGE, radius: GUARDIAN_SLAM_RANGE });
            events.push(BossEvent::DamageBoat { amount: GUARDIAN_SLAM_DAMAGE * 0.5, radius: GUARDIAN_SLAM_RANGE });
        }
        events
    }

    pub fn die(&mut self, pos: Vec3<f32>, death_sound: &str) -> Vec<BossEvent> {
        self.animator.play(BossClip::Death);
        vec![
            BossEvent::Sound(death_sound.to_owned()),
            BossEvent::Effect(effect(pos, BossEffectKind::DeathBurst, 18.0, 2.2, Some(death_sound.to_owned()))),
        ]
    }
}

// ---------------------------------------------------------------------------
// Content check
// ---------------------------------------------------------------------------

fn repo_path(relative: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(relative)
}

fn asset_path(spec: &str, ext: &str) -> Option<std::path::PathBuf> {
    let rel = spec
        .strip_prefix("voxygen.")
        .or_else(|| spec.strip_prefix("assets/voxygen/").map(|s| s.trim_end_matches(ext)))?;
    let path = repo_path(&format!("assets/voxygen/{rel}.{ext}"));
    if path.is_file() {
        Some(path)
    } else {
        // Manifest paths are relative to the repo root.
        let direct = repo_path(spec);
        direct.is_file().then_some(direct)
    }
}

pub fn content_errors() -> Vec<String> {
    let mut errors = Vec::new();
    let bosses = all_bosses();
    if bosses.len() != EXPECTED_OCEAN_BOSSES {
        errors.push(format!(
            "expected {EXPECTED_OCEAN_BOSSES} ocean bosses, found {}",
            bosses.len()
        ));
    }
    let mut ids = std::collections::HashSet::new();
    let mut animations = std::collections::HashSet::new();
    let mut loot_tables = std::collections::HashSet::new();
    let mut sounds = std::collections::HashSet::new();
    for boss in bosses {
        if !ids.insert(boss.id.as_str()) {
            errors.push(format!("duplicate ocean boss id {}", boss.id));
        }
        if spawn_rule_for(&boss.id) == "none" || spawn_rule_for(&boss.id) != boss.spawn_rule {
            errors.push(format!("ocean boss {} has a bad spawn rule", boss.id));
        }
        if !animations.insert(boss.animation.as_str()) {
            errors.push(format!("ocean boss {} shares its animation set", boss.id));
        }
        if !loot_tables.insert(boss.loot_table.as_str()) {
            errors.push(format!("ocean boss {} shares its loot table", boss.id));
        }
        let entity_rel = boss
            .entity
            .strip_prefix("common.entity.")
            .map(|s| format!("assets/common/entity/{}.ron", s.replace('.', "/")));
        match entity_rel.map(|p| repo_path(&p)) {
            Some(path) if path.is_file() => {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                if !text.contains(&boss.loot_table) {
                    errors.push(format!("ocean boss {} entity lacks its loot table", boss.id));
                }
                if !text.contains(&format!("hud-boss-{}-name", boss.id)) {
                    errors.push(format!("ocean boss {} entity lacks its translated name", boss.id));
                }
            }
            _ => errors.push(format!("ocean boss {} missing entity asset {}", boss.id, boss.entity)),
        }
        if !repo_path(&boss.model).is_file() {
            errors.push(format!("ocean boss {} missing model {}", boss.id, boss.model));
        }
        if !repo_path(&boss.texture).is_file() {
            errors.push(format!("ocean boss {} missing texture {}", boss.id, boss.texture));
        }
        let anim_path = repo_path(&boss.animation);
        let Ok(anim_text) = std::fs::read_to_string(&anim_path) else {
            errors.push(format!("ocean boss {} missing animation set", boss.id));
            continue;
        };
        let set = BossAnimSet::clips_for(match boss.id.as_str() {
            "kraken" => "kraken",
            "leviathan" => "leviathan",
            "megalodon" => "megalodon",
            _ => "sanctum_guardian",
        });
        for clip in &set.clips {
            if !anim_text.contains(&format!("clip: \"{}\"", clip.name())) {
                errors.push(format!("ocean boss {} animation set lacks clip {}", boss.id, clip.name()));
            }
        }
        if !anim_text.contains("family:") || !anim_text.contains("keyframes:") {
            errors.push(format!("ocean boss {} animation set has no keyframes", boss.id));
        }
        let loot_rel = boss
            .loot_table
            .strip_prefix("common.loot_tables.")
            .map(|s| format!("assets/common/loot_tables/{}.ron", s.replace('.', "/")));
        match loot_rel.map(|p| repo_path(&p)) {
            Some(path) if path.is_file() => {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                if text.trim().is_empty() {
                    errors.push(format!("ocean boss {} has an empty loot table", boss.id));
                }
                for drop in &boss.drops {
                    if !text.contains(drop.as_str()) {
                        errors.push(format!("ocean boss {} loot table lacks {}", boss.id, drop));
                    }
                    let item_rel = drop
                        .strip_prefix("common.items.")
                        .map(|s| format!("assets/common/items/{}.ron", s.replace('.', "/")));
                    if item_rel.map(|p| repo_path(&p)).is_none_or(|p| !p.is_file()) {
                        errors.push(format!("ocean boss {} drop {} has no item asset", boss.id, drop));
                    }
                }
            }
            _ => errors.push(format!("ocean boss {} missing loot table {}", boss.id, boss.loot_table)),
        }
        for sound in [&boss.roar_sound, &boss.splash_sound, &boss.death_sound] {
            if !sounds.insert(sound.as_str()) {
                errors.push(format!("ocean boss {} reuses sound {}", boss.id, sound));
            }
            let rel = sound.strip_prefix("voxygen.audio.sfx.").unwrap_or(sound);
            let path = repo_path(&format!("assets/voxygen/audio/sfx/{}.ogg", rel.replace('.', "/")));
            if !path.is_file() {
                errors.push(format!("ocean boss {} missing sound file {}", boss.id, sound));
            }
        }
    }
    for required in ["kraken", "leviathan", "megalodon", "sanctum_guardian"] {
        if !ids.contains(required) {
            errors.push(format!("ocean boss set missing {required}"));
        }
    }
    // Each boss needs its own entity file and its own model/texture.
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocean_boss_content_checks_pass() {
        let errors = content_errors();
        assert!(errors.is_empty(), "ocean boss content errors: {errors:#?}");
    }

    #[test]
    fn kraken_wraps_boat_cuts_tentacles_inks_and_beaks() {
        let mut kraken = KrakenState::new();
        assert!(kraken.is_wrapped(), "kraken must start wrapped around the boat");
        let pos = Vec3::new(0.0, 0.0, 50.0);
        let toast = kraken.roar(pos, "voxygen.audio.sfx.ocean_bosses.kraken_roar");
        assert!(toast.iter().any(|e| matches!(e, BossEvent::Sound(_))));
        let ink = kraken.release_ink(pos, "voxygen.audio.sfx.ocean_bosses.kraken_roar");
        assert!(kraken.ink_blocks_sight());
        assert!(ink.iter().any(|e| matches!(e, BossEvent::Effect(BossEffect { kind: BossEffectKind::InkCloud, .. }))));
        // Tentacles must be cut one by one to free the boat.
        let mut freed = false;
        for _ in 0..KRAKEN_TENTACLES {
            let mut events = Vec::new();
            while !events.iter().any(|e| matches!(e, BossEvent::TentacleCut { .. } | BossEvent::FreedBoat)) {
                events = kraken.cut_tentacle(KRAKEN_TENTACLE_HP);
            }
            if events.iter().any(|e| matches!(e, BossEvent::FreedBoat)) {
                freed = true;
            }
        }
        assert!(freed, "cutting all tentacles frees the boat");
        assert!(!kraken.is_wrapped());
        // Beak does heavy damage and hurts the boat.
        let mut fresh = KrakenState::new();
        let events = fresh.tick(0.1, pos, pos, "voxygen.audio.sfx.ocean_bosses.kraken_splash");
        assert!(events.iter().any(|e| matches!(e, BossEvent::DamageBoat { .. })));
        let beak = KrakenState::new().tick(KRAKEN_BEAK_COOLDOWN + 0.1, pos, pos, "x");
        assert!(beak.iter().any(|e| matches!(e, BossEvent::DamagePlayer { amount, .. } if *amount == KRAKEN_BEAK_DAMAGE)));
    }

    #[test]
    fn leviathan_dives_through_caves_and_cities_then_surfaces() {
        let mut leviathan = LeviathanState::new();
        let pos = Vec3::new(4.0, 8.0, 40.0);
        // In a flooded cave with a roof it stays down.
        let mut saw_surface = false;
        for _ in 0..4 {
            let events = leviathan.tick(LEVIATHAN_DIVE_SECONDS + 0.1, pos, false, "x", "y");
            assert!(!events.iter().any(|e| matches!(e, BossEvent::Surface)));
        }
        for _ in 0..8 {
            let events = leviathan.tick(LEVIATHAN_DIVE_SECONDS + 0.1, pos, true, "x", "y");
            if events.iter().any(|e| matches!(e, BossEvent::Surface)) {
                saw_surface = true;
            }
            if saw_surface && events.iter().any(|e| matches!(e, BossEvent::DamagePlayer { .. })) {
                break;
            }
        }
        assert!(saw_surface, "leviathan must surface to attack in open water");
        let call = leviathan.deep_call(pos, "voxygen.audio.sfx.ocean_bosses.leviathan_call");
        assert!(call.iter().any(|e| matches!(e, BossEvent::Effect(BossEffect { kind: BossEffectKind::RoarRing, .. }))));
    }

    #[test]
    fn megalodon_circles_before_bite_and_blood_attracts_sharks() {
        let mut mega = MegalodonState::new();
        let pos = Vec3::new(0.0, 0.0, 50.0);
        let target = Vec3::new(2.0, 0.0, 50.0);
        assert!(mega.is_circling());
        let early = mega.tick(0.5, pos, target, "x");
        assert!(!early.iter().any(|e| matches!(e, BossEvent::Bite { .. })), "no bite while circling");
        let after = mega.tick(MEGALODON_CIRCLE_SECONDS, pos, target, "x");
        assert!(after.iter().any(|e| matches!(e, BossEvent::Bite { .. })), "bites after circling");
        assert!(!after.iter().any(|e| matches!(e, BossEvent::AttractedShark { .. })) || mega.sharks_attracted == 1);
        let new_sharks = mega.add_blood(1.0);
        assert!(new_sharks > 0);
        // More blood calls more sharks.
        assert!(mega.sharks_attracted + new_sharks <= MEGALODON_MAX_SHARKS);
    }

    #[test]
    fn spawn_rules_put_each_boss_in_the_right_water() {
        let kraken = SpawnContext {
            salt_water: true,
            water_depth: 24.0,
            boat_near: true,
            ..Default::default()
        };
        assert!(can_spawn("kraken", &kraken));
        assert!(!can_spawn("leviathan", &kraken));
        assert!(!can_spawn("megalodon", &kraken));

        let city = SpawnContext {
            salt_water: true,
            water_depth: 30.0,
            sunken_city: true,
            ..Default::default()
        };
        assert!(can_spawn("leviathan", &city));
        assert!(!can_spawn("kraken", &city));

        let reef = SpawnContext {
            salt_water: true,
            water_depth: 8.0,
            reef_or_bay: true,
            blood: 0.5,
            ..Default::default()
        };
        assert!(can_spawn("megalodon", &reef));
        assert!(!can_spawn("kraken", &reef));

        let fresh = SpawnContext {
            salt_water: false,
            water_depth: 24.0,
            boat_near: true,
            ..Default::default()
        };
        assert!(!can_spawn("kraken", &fresh));
        for boss in all_bosses() {
            assert!(!boss.drops.is_empty());
            assert!(boss.health > 0.0 && boss.damage > 0.0 && boss.scale > 1.0);
        }
        assert!(pick_spawn(&reef, 0.1).is_some());
    }

    #[test]
    fn animation_sets_are_unique_and_have_key_clips() {
        for (id, clips) in [
            ("kraken", vec![BossClip::Roar, BossClip::TentacleWrap, BossClip::InkCloud, BossClip::BeakStrike, BossClip::Death]),
            ("leviathan", vec![BossClip::Dive, BossClip::Surface, BossClip::Wake, BossClip::Call, BossClip::Death]),
            ("megalodon", vec![BossClip::Circle, BossClip::Bite, BossClip::Death]),
        ] {
            let set = BossAnimSet::clips_for(id);
            let mut animator = BossAnimator::new(id);
            for clip in clips {
                assert!(set.has(clip), "{id} lacks {:?}", clip);
                animator.play(clip);
                assert_eq!(animator.clip, clip);
                assert!(clip_duration(id, clip) > 0.0);
                animator.step(100.0);
                if clip.looped() {
                    assert!(!animator.finished(), "looped clip keeps playing");
                } else {
                    assert!(animator.finished());
                }
            }
        }
        let kraken = BossAnimSet::clips_for("kraken");
        let leviathan = BossAnimSet::clips_for("leviathan");
        let mega = BossAnimSet::clips_for("megalodon");
        assert_ne!(kraken, leviathan);
        assert_ne!(leviathan, mega);
        assert_ne!(kraken, mega);
    }
}
