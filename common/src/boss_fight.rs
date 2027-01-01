//! Real multi-phase boss fight rules.
//!
//! Each boss has two or three phases. A health threshold moves the fight to
//! the next phase and the boss roars. Every attack has a clear wind-up,
//! a visible ground marker and a sound. The fight picks moves from the
//! current phase by range, and never starts or lands an attack through a
//! wall. Near death the boss enrages, gets faster and hits harder.

use crate::bosses::{BossDef, BossKind};
use vek::Vec3;

/// Health fraction where a boss enrages near death.
pub const BOSS_ENRAGE_FRACTION: f32 = 0.20;
/// Move speed and wind-up speed multiplier while enraged.
pub const BOSS_ENRAGE_SPEED_MULTIPLIER: f32 = 1.35;
/// Damage multiplier while enraged.
pub const BOSS_ENRAGE_DAMAGE_MULTIPLIER: f32 = 1.30;

/// The moves a boss can pick from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BossMoveKind {
    /// Heavy melee slam with a wind-up.
    MeleeSlam,
    /// Fast charge along a marked lane.
    Charge,
    /// Ground pound with an expanding shockwave ring.
    GroundPound,
    /// Ranged volley of several marked shots.
    RangedVolley,
    /// One signature move that fits this boss.
    Signature,
}

impl BossMoveKind {
    pub fn id(self) -> &'static str {
        match self {
            BossMoveKind::MeleeSlam => "melee_slam",
            BossMoveKind::Charge => "charge",
            BossMoveKind::GroundPound => "ground_pound",
            BossMoveKind::RangedVolley => "ranged_volley",
            BossMoveKind::Signature => "signature",
        }
    }

    fn slot(self) -> usize {
        match self {
            BossMoveKind::MeleeSlam => 0,
            BossMoveKind::Charge => 1,
            BossMoveKind::GroundPound => 2,
            BossMoveKind::RangedVolley => 3,
            BossMoveKind::Signature => 4,
        }
    }
}

/// Shape of the visible ground warning for an attack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossMarkerShape {
    /// A circle on the ground under the target point.
    Circle,
    /// An expanding ring around the boss.
    Ring,
    /// A straight lane along the charge path.
    Lane,
    /// Several danger circles for a ranged volley.
    Volley,
}

/// One resolved attack definition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossMoveDef {
    pub kind: BossMoveKind,
    pub name: &'static str,
    pub sound: &'static str,
    pub marker_visual: &'static str,
    pub marker_shape: BossMarkerShape,
    pub range_min: f32,
    pub range_max: f32,
    pub radius: f32,
    pub damage_mult: f32,
    pub windup_secs: f32,
    pub cooldown_secs: f32,
    pub shockwave: bool,
}

/// Signature move data for one boss.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossSignatureDef {
    pub name: &'static str,
    pub sound: &'static str,
    pub marker_visual: &'static str,
    pub marker_shape: BossMarkerShape,
    pub range_min: f32,
    pub range_max: f32,
    pub radius: f32,
    pub damage_mult: f32,
    pub windup_secs: f32,
    pub cooldown_secs: f32,
    pub shockwave: bool,
}

/// One phase of a boss fight. `health_fraction` is the upper bound where the
/// phase starts. The first phase has `health_fraction: 1.0`.
#[derive(Clone, Copy, Debug)]
pub struct BossPhaseDef {
    pub health_fraction: f32,
    pub moves: &'static [BossMoveKind],
    pub damage_multiplier: f32,
    pub speed_multiplier: f32,
    pub cooldown_multiplier: f32,
    pub roar_sound: &'static str,
}

/// Fight data for one boss.
#[derive(Clone, Copy, Debug)]
pub struct BossFightDef {
    pub phases: &'static [BossPhaseDef],
    pub signature: BossSignatureDef,
    pub enrage_fraction: f32,
    pub enrage_speed_multiplier: f32,
    pub enrage_damage_multiplier: f32,
}

/// A boss death plan: body falls, loot drops, and an optional special item.
#[derive(Clone, Debug, PartialEq)]
pub struct BossDeathPlan {
    pub body_falls: bool,
    pub loot_table: &'static str,
    pub loot_drop_pos: Vec3<f32>,
    pub special_item: Option<&'static str>,
    pub special_drop_pos: Option<Vec3<f32>>,
    pub big_chest_pos: Option<Vec3<f32>>,
    pub big_chest_opens: bool,
}

/// Overworld boss death: the body falls, the boss loot table drops at the
/// body, and a story shard drops at the boss when the row has one.
pub fn overworld_boss_death_plan(def: &'static BossDef, death_pos: Vec3<f32>) -> BossDeathPlan {
    BossDeathPlan {
        body_falls: true,
        loot_table: def.loot_table,
        loot_drop_pos: death_pos,
        special_item: def.shard_item,
        special_drop_pos: def.shard_item.map(|_| death_pos),
        big_chest_pos: None,
        big_chest_opens: false,
    }
}

/// Event emitted by the fight simulation for server, HUD and tests.
#[derive(Clone, Debug, PartialEq)]
pub enum BossFightEvent {
    PhaseChanged {
        phase: u32,
        roar_sound: String,
        announce: String,
    },
    Enraged {
        speed_multiplier: f32,
        damage_multiplier: f32,
        roar_sound: String,
    },
    Telegraph {
        kind: BossMoveKind,
        name: String,
        sound: String,
        marker_visual: String,
        marker_shape: BossMarkerShape,
        origin: Vec3<f32>,
        marker: Vec3<f32>,
        marker_end: Vec3<f32>,
        volley_points: Vec<Vec3<f32>>,
        radius: f32,
        windup_secs: f32,
        land_at: f64,
        damage_multiplier: f32,
        shockwave: bool,
    },
    AttackLanded {
        kind: BossMoveKind,
        name: String,
        marker: Vec3<f32>,
        marker_end: Vec3<f32>,
        radius: f32,
        damage_multiplier: f32,
        shockwave: bool,
        hit_players: Vec<usize>,
        blocked_players: Vec<usize>,
        dodged: bool,
    },
    Death {
        body_falls: bool,
        loot_table: String,
        drop_pos: Vec3<f32>,
        shard_item: Option<String>,
    },
}

#[derive(Clone, Debug)]
struct PendingAttack {
    kind: BossMoveKind,
    move_def: BossMoveDef,
    origin: Vec3<f32>,
    marker: Vec3<f32>,
    marker_end: Vec3<f32>,
    volley_points: Vec<Vec3<f32>>,
    land_at: f64,
    damage_multiplier: f32,
}

/// Live state of one boss fight.
#[derive(Clone, Debug)]
pub struct BossFight {
    def: &'static BossDef,
    profile: &'static BossFightDef,
    phase_index: usize,
    enraged: bool,
    dead: bool,
    pending: Option<PendingAttack>,
    cursor: usize,
    next_ready: [f64; 5],
}

impl BossFight {
    pub fn new(def: &'static BossDef) -> Self {
        Self {
            def,
            profile: boss_fight_def(def),
            phase_index: 0,
            enraged: false,
            dead: false,
            pending: None,
            cursor: 0,
            next_ready: [0.0; 5],
        }
    }

    pub fn profile(&self) -> &'static BossFightDef {
        self.profile
    }

    /// Current phase number, starting at 1.
    pub fn phase(&self) -> u32 {
        self.phase_index as u32 + 1
    }

    pub fn phase_count(&self) -> u32 {
        self.profile.phases.len() as u32
    }

    pub fn enraged(&self) -> bool {
        self.enraged
    }

    pub fn dead(&self) -> bool {
        self.dead
    }

    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Current movement speed multiplier from phase and enrage.
    pub fn current_speed_multiplier(&self) -> f32 {
        let phase = &self.profile.phases[self.phase_index];
        phase.speed_multiplier
            * if self.enraged {
                self.profile.enrage_speed_multiplier
            } else {
                1.0
            }
    }

    /// Feed the current health fraction. This moves phases at thresholds,
    /// enrages near death, and emits the death event at zero health.
    pub fn observe_health(
        &mut self,
        health_fraction: f32,
        _now: f64,
        death_pos: Vec3<f32>,
    ) -> Vec<BossFightEvent> {
        let mut events = Vec::new();
        if self.dead {
            return events;
        }
        if health_fraction <= 0.0 {
            self.dead = true;
            self.pending = None;
            events.push(BossFightEvent::Death {
                body_falls: true,
                loot_table: self.def.loot_table.to_owned(),
                drop_pos: death_pos,
                shard_item: self.def.shard_item.map(str::to_owned),
            });
            return events;
        }
        while self.phase_index + 1 < self.profile.phases.len()
            && health_fraction <= self.profile.phases[self.phase_index + 1].health_fraction
        {
            self.phase_index += 1;
            self.cursor = 0;
            let phase = &self.profile.phases[self.phase_index];
            events.push(BossFightEvent::PhaseChanged {
                phase: self.phase(),
                roar_sound: phase.roar_sound.to_owned(),
                announce: format!(
                    "{} enters phase {}!",
                    self.def.name,
                    self.phase()
                ),
            });
        }
        if !self.enraged && health_fraction <= self.profile.enrage_fraction {
            self.enraged = true;
            events.push(BossFightEvent::Enraged {
                speed_multiplier: self.profile.enrage_speed_multiplier,
                damage_multiplier: self.profile.enrage_damage_multiplier,
                roar_sound: "boss_enrage_roar".to_owned(),
            });
        }
        events
    }

    /// Advance one fight step. `los` returns true when the straight line
    /// between two points is clear of solid blocks.
    pub fn tick(
        &mut self,
        now: f64,
        boss_pos: Vec3<f32>,
        players: &[Vec3<f32>],
        los: &mut dyn FnMut(Vec3<f32>, Vec3<f32>) -> bool,
    ) -> Vec<BossFightEvent> {
        let mut events = Vec::new();
        if self.dead {
            return events;
        }
        if let Some(pending) = self.pending.take() {
            if now + 1e-9 < pending.land_at {
                self.pending = Some(pending);
                return events;
            }
            let mut hit_players = Vec::new();
            let mut blocked_players = Vec::new();
            for (index, player_pos) in players.iter().enumerate() {
                if !attack_covers(&pending, *player_pos) {
                    continue;
                }
                if los(pending.origin + Vec3::unit_z(), *player_pos + Vec3::unit_z()) {
                    hit_players.push(index);
                } else {
                    blocked_players.push(index);
                }
            }
            let dodged = hit_players.is_empty() && blocked_players.is_empty();
            events.push(BossFightEvent::AttackLanded {
                kind: pending.kind,
                name: pending.move_def.name.to_owned(),
                marker: pending.marker,
                marker_end: pending.marker_end,
                radius: pending.move_def.radius,
                damage_multiplier: pending.damage_multiplier,
                shockwave: pending.move_def.shockwave,
                hit_players,
                blocked_players,
                dodged,
            });
            return events;
        }

        let Some((_target_index, target_pos)) = players
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, pos)| pos.distance_squared(boss_pos) <= 45.0 * 45.0)
            .min_by(|(_, a), (_, b)| {
                a.distance_squared(boss_pos)
                    .partial_cmp(&b.distance_squared(boss_pos))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        else {
            return events;
        };
        let dist = boss_pos.distance(target_pos);
        let phase = &self.profile.phases[self.phase_index];
        // Never start an attack through a wall.
        if !los(boss_pos + Vec3::unit_z(), target_pos + Vec3::unit_z()) {
            return events;
        }

        let mut chosen = None;
        if !phase.moves.is_empty() {
            for step in 0..phase.moves.len() {
                let index = (self.cursor + step) % phase.moves.len();
                let kind = phase.moves[index];
                let move_def = move_def(self.profile, kind);
                if now + 1e-9 < self.next_ready[kind.slot()] {
                    continue;
                }
                if dist < move_def.range_min || dist > move_def.range_max {
                    continue;
                }
                chosen = Some((index, kind, move_def));
                break;
            }
        }
        let Some((move_index, kind, movement)) = chosen else {
            return events;
        };
        self.cursor = (move_index + 1) % phase.moves.len();
        let speed = phase.speed_multiplier
            * if self.enraged {
                self.profile.enrage_speed_multiplier
            } else {
                1.0
            };
        let windup_secs = (movement.windup_secs / speed).max(0.05);
        let cooldown_secs = (movement.cooldown_secs / speed / phase.cooldown_multiplier.max(0.1)).max(0.1);
        let land_at = now + windup_secs as f64;
        self.next_ready[kind.slot()] = land_at + cooldown_secs as f64;
        let damage_multiplier = movement.damage_mult
            * phase.damage_multiplier
            * if self.enraged {
                self.profile.enrage_damage_multiplier
            } else {
                1.0
            };

        let delta = target_pos - boss_pos;
        let planar = vek::Vec2::new(delta.x, delta.y);
        let planar_len = planar.magnitude();
        let dir = if planar_len > 0.001 {
            planar / planar_len
        } else {
            vek::Vec2::new(1.0, 0.0)
        };
        let perpendicular = vek::Vec2::new(-dir.y, dir.x);
        let marker;
        let marker_end;
        let mut volley_points = Vec::new();
        match movement.marker_shape {
            BossMarkerShape::Circle => {
                marker = target_pos;
                marker_end = target_pos;
            }
            BossMarkerShape::Ring => {
                marker = boss_pos;
                marker_end = boss_pos;
            }
            BossMarkerShape::Lane => {
                let length = dist.min(14.0);
                let end = Vec3::new(
                    boss_pos.x + dir.x * length,
                    boss_pos.y + dir.y * length,
                    boss_pos.z,
                );
                marker = end;
                marker_end = end;
            }
            BossMarkerShape::Volley => {
                marker = target_pos;
                marker_end = target_pos;
                if kind == BossMoveKind::Signature {
                    for (dx, dy) in [(2.5, 0.0), (-2.5, 0.0), (0.0, 2.5), (0.0, -2.5)] {
                        volley_points.push(target_pos + Vec3::new(dx, dy, 0.0));
                    }
                } else {
                    for offset in [-3.0f32, 0.0, 3.0] {
                        volley_points.push(
                            target_pos
                                + Vec3::new(perpendicular.x * offset, perpendicular.y * offset, 0.0),
                        );
                    }
                }
            }
        }
        let pending = PendingAttack {
            kind,
            move_def: movement,
            origin: boss_pos,
            marker,
            marker_end,
            volley_points: volley_points.clone(),
            land_at,
            damage_multiplier,
        };
        events.push(BossFightEvent::Telegraph {
            kind,
            name: movement.name.to_owned(),
            sound: movement.sound.to_owned(),
            marker_visual: movement.marker_visual.to_owned(),
            marker_shape: movement.marker_shape,
            origin: boss_pos,
            marker,
            marker_end,
            volley_points,
            radius: movement.radius,
            windup_secs,
            land_at,
            damage_multiplier,
            shockwave: movement.shockwave,
        });
        self.pending = Some(pending);
        events
    }
}

fn attack_covers(pending: &PendingAttack, player_pos: Vec3<f32>) -> bool {
    let radius = pending.move_def.radius;
    match pending.move_def.marker_shape {
        BossMarkerShape::Lane => {
            let p = vek::Vec2::new(player_pos.x, player_pos.y);
            let a = vek::Vec2::new(pending.origin.x, pending.origin.y);
            let b = vek::Vec2::new(pending.marker_end.x, pending.marker_end.y);
            let ab = b - a;
            let len_sq = ab.magnitude_squared();
            let t = if len_sq <= 0.0001 {
                0.0
            } else {
                ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0)
            };
            let closest = a + ab * t;
            (p - closest).magnitude_squared() <= radius * radius
                && (player_pos.z - pending.origin.z).abs() <= 4.0
        }
        BossMarkerShape::Volley => pending
            .volley_points
            .iter()
            .any(|point| point.distance_squared(player_pos) <= radius * radius),
        BossMarkerShape::Circle | BossMarkerShape::Ring => {
            pending.marker.distance_squared(player_pos) <= radius * radius
        }
    }
}

/// Resolved move definition for one boss and move kind.
pub fn move_def(profile: &'static BossFightDef, kind: BossMoveKind) -> BossMoveDef {
    match kind {
        BossMoveKind::MeleeSlam => BossMoveDef {
            kind,
            name: "Heavy Slam",
            sound: "boss_slam_windup",
            marker_visual: "slam_circle",
            marker_shape: BossMarkerShape::Circle,
            range_min: 0.0,
            range_max: 4.2,
            radius: 3.2,
            damage_mult: 1.20,
            windup_secs: 0.65,
            cooldown_secs: 2.6,
            shockwave: false,
        },
        BossMoveKind::Charge => BossMoveDef {
            kind,
            name: "Charge",
            sound: "boss_charge_roar",
            marker_visual: "charge_lane",
            marker_shape: BossMarkerShape::Lane,
            range_min: 5.0,
            range_max: 24.0,
            radius: 2.6,
            damage_mult: 1.05,
            windup_secs: 0.9,
            cooldown_secs: 4.8,
            shockwave: false,
        },
        BossMoveKind::GroundPound => BossMoveDef {
            kind,
            name: "Ground Pound",
            sound: "boss_pound_roar",
            marker_visual: "shockwave_ring",
            marker_shape: BossMarkerShape::Ring,
            range_min: 0.0,
            range_max: 8.0,
            radius: 7.0,
            damage_mult: 1.15,
            windup_secs: 1.05,
            cooldown_secs: 6.0,
            shockwave: true,
        },
        BossMoveKind::RangedVolley => BossMoveDef {
            kind,
            name: "Ranged Volley",
            sound: "boss_volley_windup",
            marker_visual: "volley_markers",
            marker_shape: BossMarkerShape::Volley,
            range_min: 8.0,
            range_max: 30.0,
            radius: 2.4,
            damage_mult: 0.75,
            windup_secs: 0.85,
            cooldown_secs: 4.5,
            shockwave: false,
        },
        BossMoveKind::Signature => {
            let signature = &profile.signature;
            BossMoveDef {
                kind,
                name: signature.name,
                sound: signature.sound,
                marker_visual: signature.marker_visual,
                marker_shape: signature.marker_shape,
                range_min: signature.range_min,
                range_max: signature.range_max,
                radius: signature.radius,
                damage_mult: signature.damage_mult,
                windup_secs: signature.windup_secs,
                cooldown_secs: signature.cooldown_secs,
                shockwave: signature.shockwave,
            }
        }
    }
}

/// Phase number for a health fraction, for HUD bars.
pub fn boss_phase_for_fraction(def: &BossDef, fraction: f32) -> u32 {
    let profile = boss_fight_def(def);
    if fraction <= 0.0 {
        return profile.phases.len() as u32;
    }
    let mut phase = 1u32;
    for (index, row) in profile.phases.iter().enumerate().skip(1) {
        if fraction <= row.health_fraction {
            phase = index as u32 + 1;
        }
    }
    phase
}

/// Enrage fraction for a boss, for HUD bars.
pub fn boss_enrage_fraction(def: &BossDef) -> f32 {
    boss_fight_def(def).enrage_fraction
}

const FALLBACK_MINI_PHASES: &[BossPhaseDef] = &[
    BossPhaseDef {
        health_fraction: 1.0,
        moves: &[BossMoveKind::MeleeSlam, BossMoveKind::Charge],
        damage_multiplier: 1.0,
        speed_multiplier: 1.0,
        cooldown_multiplier: 1.0,
        roar_sound: "boss_phase_roar",
    },
    BossPhaseDef {
        health_fraction: 0.5,
        moves: &[
            BossMoveKind::MeleeSlam,
            BossMoveKind::Charge,
            BossMoveKind::GroundPound,
            BossMoveKind::Signature,
        ],
        damage_multiplier: 1.2,
        speed_multiplier: 1.08,
        cooldown_multiplier: 0.9,
        roar_sound: "boss_phase_roar",
    },
];

const FALLBACK_STORY_PHASES: &[BossPhaseDef] = &[
    BossPhaseDef {
        health_fraction: 1.0,
        moves: &[
            BossMoveKind::MeleeSlam,
            BossMoveKind::Charge,
            BossMoveKind::RangedVolley,
        ],
        damage_multiplier: 1.0,
        speed_multiplier: 1.0,
        cooldown_multiplier: 1.0,
        roar_sound: "boss_phase_roar",
    },
    BossPhaseDef {
        health_fraction: 0.66,
        moves: &[
            BossMoveKind::MeleeSlam,
            BossMoveKind::GroundPound,
            BossMoveKind::Charge,
            BossMoveKind::RangedVolley,
        ],
        damage_multiplier: 1.2,
        speed_multiplier: 1.08,
        cooldown_multiplier: 0.9,
        roar_sound: "boss_phase_roar",
    },
    BossPhaseDef {
        health_fraction: 0.33,
        moves: &[
            BossMoveKind::MeleeSlam,
            BossMoveKind::GroundPound,
            BossMoveKind::RangedVolley,
            BossMoveKind::Signature,
        ],
        damage_multiplier: 1.4,
        speed_multiplier: 1.16,
        cooldown_multiplier: 0.82,
        roar_sound: "boss_phase_roar",
    },
];

const FALLBACK_MINI: BossFightDef = BossFightDef {
    phases: FALLBACK_MINI_PHASES,
    signature: BossSignatureDef {
        name: "Savage Pounce",
        sound: "boss_signature_roar",
        marker_visual: "savage_lane",
        marker_shape: BossMarkerShape::Lane,
        range_min: 4.0,
        range_max: 16.0,
        radius: 3.0,
        damage_mult: 1.5,
        windup_secs: 0.95,
        cooldown_secs: 7.0,
        shockwave: false,
    },
    enrage_fraction: BOSS_ENRAGE_FRACTION,
    enrage_speed_multiplier: BOSS_ENRAGE_SPEED_MULTIPLIER,
    enrage_damage_multiplier: BOSS_ENRAGE_DAMAGE_MULTIPLIER,
};

const FALLBACK_STORY: BossFightDef = BossFightDef {
    phases: FALLBACK_STORY_PHASES,
    signature: BossSignatureDef {
        name: "Realm Verdict",
        sound: "boss_signature_roar",
        marker_visual: "realm_ring",
        marker_shape: BossMarkerShape::Ring,
        range_min: 0.0,
        range_max: 12.0,
        radius: 9.0,
        damage_mult: 1.7,
        windup_secs: 1.2,
        cooldown_secs: 9.0,
        shockwave: true,
    },
    enrage_fraction: BOSS_ENRAGE_FRACTION,
    enrage_speed_multiplier: BOSS_ENRAGE_SPEED_MULTIPLIER,
    enrage_damage_multiplier: BOSS_ENRAGE_DAMAGE_MULTIPLIER,
};

const ASHEN_P1: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::Charge,
    BossMoveKind::RangedVolley,
];
const ASHEN_P2: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::GroundPound,
    BossMoveKind::Charge,
    BossMoveKind::RangedVolley,
];
const ASHEN_P3: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::GroundPound,
    BossMoveKind::RangedVolley,
    BossMoveKind::Signature,
];

const ASHEN_WARDEN: BossFightDef = BossFightDef {
    phases: &[
        BossPhaseDef {
            health_fraction: 1.0,
            moves: ASHEN_P1,
            damage_multiplier: 1.0,
            speed_multiplier: 1.0,
            cooldown_multiplier: 1.0,
            roar_sound: "ashen_warden_phase_1",
        },
        BossPhaseDef {
            health_fraction: 0.66,
            moves: ASHEN_P2,
            damage_multiplier: 1.2,
            speed_multiplier: 1.08,
            cooldown_multiplier: 0.9,
            roar_sound: "ashen_warden_phase_2",
        },
        BossPhaseDef {
            health_fraction: 0.33,
            moves: ASHEN_P3,
            damage_multiplier: 1.4,
            speed_multiplier: 1.16,
            cooldown_multiplier: 0.82,
            roar_sound: "ashen_warden_phase_3",
        },
    ],
    signature: BossSignatureDef {
        name: "Ashen Verdict",
        sound: "ashen_warden_verdict",
        marker_visual: "ash_ring",
        marker_shape: BossMarkerShape::Ring,
        range_min: 0.0,
        range_max: 12.0,
        radius: 9.0,
        damage_mult: 1.8,
        windup_secs: 1.25,
        cooldown_secs: 9.0,
        shockwave: true,
    },
    enrage_fraction: BOSS_ENRAGE_FRACTION,
    enrage_speed_multiplier: BOSS_ENRAGE_SPEED_MULTIPLIER,
    enrage_damage_multiplier: BOSS_ENRAGE_DAMAGE_MULTIPLIER,
};

const EMBER_TUSK_P1: &[BossMoveKind] = &[BossMoveKind::MeleeSlam, BossMoveKind::Charge];
const EMBER_TUSK_P2: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::Charge,
    BossMoveKind::GroundPound,
    BossMoveKind::Signature,
];
const EMBER_TUSK: BossFightDef = BossFightDef {
    phases: &[
        BossPhaseDef {
            health_fraction: 1.0,
            moves: EMBER_TUSK_P1,
            damage_multiplier: 1.0,
            speed_multiplier: 1.0,
            cooldown_multiplier: 1.0,
            roar_sound: "boss_phase_roar",
        },
        BossPhaseDef {
            health_fraction: 0.5,
            moves: EMBER_TUSK_P2,
            damage_multiplier: 1.25,
            speed_multiplier: 1.1,
            cooldown_multiplier: 0.9,
            roar_sound: "boss_phase_roar",
        },
    ],
    signature: BossSignatureDef {
        name: "Blazing Gore",
        sound: "boss_tusk_gore",
        marker_visual: "fire_lane",
        marker_shape: BossMarkerShape::Lane,
        range_min: 4.0,
        range_max: 16.0,
        radius: 2.8,
        damage_mult: 1.6,
        windup_secs: 1.0,
        cooldown_secs: 7.0,
        shockwave: false,
    },
    enrage_fraction: BOSS_ENRAGE_FRACTION,
    enrage_speed_multiplier: BOSS_ENRAGE_SPEED_MULTIPLIER,
    enrage_damage_multiplier: BOSS_ENRAGE_DAMAGE_MULTIPLIER,
};

const MIRE_CRONE_P1: &[BossMoveKind] = &[BossMoveKind::RangedVolley, BossMoveKind::MeleeSlam];
const MIRE_CRONE_P2: &[BossMoveKind] = &[
    BossMoveKind::RangedVolley,
    BossMoveKind::GroundPound,
    BossMoveKind::Signature,
];
const MIRE_CRONE: BossFightDef = BossFightDef {
    phases: &[
        BossPhaseDef {
            health_fraction: 1.0,
            moves: MIRE_CRONE_P1,
            damage_multiplier: 1.0,
            speed_multiplier: 1.0,
            cooldown_multiplier: 1.0,
            roar_sound: "boss_phase_roar",
        },
        BossPhaseDef {
            health_fraction: 0.5,
            moves: MIRE_CRONE_P2,
            damage_multiplier: 1.2,
            speed_multiplier: 1.08,
            cooldown_multiplier: 0.9,
            roar_sound: "boss_phase_roar",
        },
    ],
    signature: BossSignatureDef {
        name: "Hex Rain",
        sound: "boss_hex_rain",
        marker_visual: "hex_pools",
        marker_shape: BossMarkerShape::Volley,
        range_min: 0.0,
        range_max: 28.0,
        radius: 2.5,
        damage_mult: 1.4,
        windup_secs: 1.1,
        cooldown_secs: 8.0,
        shockwave: false,
    },
    enrage_fraction: BOSS_ENRAGE_FRACTION,
    enrage_speed_multiplier: BOSS_ENRAGE_SPEED_MULTIPLIER,
    enrage_damage_multiplier: BOSS_ENRAGE_DAMAGE_MULTIPLIER,
};

const KILN_P1: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::GroundPound,
    BossMoveKind::RangedVolley,
];
const KILN_P2: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::GroundPound,
    BossMoveKind::Charge,
    BossMoveKind::RangedVolley,
];
const KILN_P3: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::GroundPound,
    BossMoveKind::RangedVolley,
    BossMoveKind::Signature,
];
const KILN_WRAITH: BossFightDef = BossFightDef {
    phases: &[
        BossPhaseDef {
            health_fraction: 1.0,
            moves: KILN_P1,
            damage_multiplier: 1.0,
            speed_multiplier: 1.0,
            cooldown_multiplier: 1.0,
            roar_sound: "boss_kiln_roar",
        },
        BossPhaseDef {
            health_fraction: 0.6,
            moves: KILN_P2,
            damage_multiplier: 1.2,
            speed_multiplier: 1.1,
            cooldown_multiplier: 0.9,
            roar_sound: "boss_kiln_roar",
        },
        BossPhaseDef {
            health_fraction: 0.3,
            moves: KILN_P3,
            damage_multiplier: 1.4,
            speed_multiplier: 1.18,
            cooldown_multiplier: 0.8,
            roar_sound: "boss_kiln_roar",
        },
    ],
    signature: BossSignatureDef {
        name: "Kiln Ember Burst",
        sound: "boss_kiln_ember_burst",
        marker_visual: "kiln_ember_volley",
        marker_shape: BossMarkerShape::Volley,
        range_min: 0.0,
        range_max: 24.0,
        radius: 2.8,
        damage_mult: 1.7,
        windup_secs: 1.1,
        cooldown_secs: 8.0,
        shockwave: false,
    },
    enrage_fraction: BOSS_ENRAGE_FRACTION,
    enrage_speed_multiplier: BOSS_ENRAGE_SPEED_MULTIPLIER,
    enrage_damage_multiplier: BOSS_ENRAGE_DAMAGE_MULTIPLIER,
};

const FORGE_P1: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::Charge,
    BossMoveKind::GroundPound,
];
const FORGE_P2: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::Charge,
    BossMoveKind::GroundPound,
    BossMoveKind::RangedVolley,
];
const FORGE_P3: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::GroundPound,
    BossMoveKind::RangedVolley,
    BossMoveKind::Signature,
];
const FORGE_HEART_WARDEN: BossFightDef = BossFightDef {
    phases: &[
        BossPhaseDef {
            health_fraction: 1.0,
            moves: FORGE_P1,
            damage_multiplier: 1.0,
            speed_multiplier: 1.0,
            cooldown_multiplier: 1.0,
            roar_sound: "boss_forge_roar",
        },
        BossPhaseDef {
            health_fraction: 0.65,
            moves: FORGE_P2,
            damage_multiplier: 1.25,
            speed_multiplier: 1.06,
            cooldown_multiplier: 0.9,
            roar_sound: "boss_forge_roar",
        },
        BossPhaseDef {
            health_fraction: 0.3,
            moves: FORGE_P3,
            damage_multiplier: 1.5,
            speed_multiplier: 1.14,
            cooldown_multiplier: 0.8,
            roar_sound: "boss_forge_roar",
        },
    ],
    signature: BossSignatureDef {
        name: "Forge-Heart Quake",
        sound: "boss_forge_heart_quake",
        marker_visual: "forge_heart_ring",
        marker_shape: BossMarkerShape::Ring,
        range_min: 0.0,
        range_max: 14.0,
        radius: 10.0,
        damage_mult: 2.0,
        windup_secs: 1.3,
        cooldown_secs: 9.0,
        shockwave: true,
    },
    enrage_fraction: BOSS_ENRAGE_FRACTION,
    enrage_speed_multiplier: BOSS_ENRAGE_SPEED_MULTIPLIER,
    enrage_damage_multiplier: BOSS_ENRAGE_DAMAGE_MULTIPLIER,
};

const SLAG_HOUND_P1: &[BossMoveKind] = &[BossMoveKind::MeleeSlam, BossMoveKind::Charge];
const SLAG_HOUND_P2: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::Charge,
    BossMoveKind::RangedVolley,
    BossMoveKind::Signature,
];
const SLAG_HOUND: BossFightDef = BossFightDef {
    phases: &[
        BossPhaseDef {
            health_fraction: 1.0,
            moves: SLAG_HOUND_P1,
            damage_multiplier: 1.0,
            speed_multiplier: 1.0,
            cooldown_multiplier: 1.0,
            roar_sound: "boss_phase_roar",
        },
        BossPhaseDef {
            health_fraction: 0.5,
            moves: SLAG_HOUND_P2,
            damage_multiplier: 1.2,
            speed_multiplier: 1.12,
            cooldown_multiplier: 0.9,
            roar_sound: "boss_phase_roar",
        },
    ],
    signature: BossSignatureDef {
        name: "Molten Howl",
        sound: "boss_molten_howl",
        marker_visual: "molten_ring",
        marker_shape: BossMarkerShape::Ring,
        range_min: 0.0,
        range_max: 10.0,
        radius: 8.0,
        damage_mult: 1.5,
        windup_secs: 1.0,
        cooldown_secs: 8.0,
        shockwave: true,
    },
    enrage_fraction: BOSS_ENRAGE_FRACTION,
    enrage_speed_multiplier: BOSS_ENRAGE_SPEED_MULTIPLIER,
    enrage_damage_multiplier: BOSS_ENRAGE_DAMAGE_MULTIPLIER,
};

macro_rules! story_profile {
    ($phases:expr, $sig_name:literal, $sig_sound:literal, $sig_visual:literal, $sig_shape:ident, $range_max:literal, $radius:literal, $damage:literal, $windup:literal) => {
        BossFightDef {
            phases: $phases,
            signature: BossSignatureDef {
                name: $sig_name,
                sound: $sig_sound,
                marker_visual: $sig_visual,
                marker_shape: BossMarkerShape::$sig_shape,
                range_min: 0.0,
                range_max: $range_max,
                radius: $radius,
                damage_mult: $damage,
                windup_secs: $windup,
                cooldown_secs: 9.0,
                shockwave: true,
            },
            enrage_fraction: BOSS_ENRAGE_FRACTION,
            enrage_speed_multiplier: BOSS_ENRAGE_SPEED_MULTIPLIER,
            enrage_damage_multiplier: BOSS_ENRAGE_DAMAGE_MULTIPLIER,
        }
    };
}

const CINDER_P1: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::GroundPound,
    BossMoveKind::RangedVolley,
];
const CINDER_P2: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::GroundPound,
    BossMoveKind::Charge,
    BossMoveKind::RangedVolley,
];
const CINDER_P3: &[BossMoveKind] = &[
    BossMoveKind::MeleeSlam,
    BossMoveKind::GroundPound,
    BossMoveKind::RangedVolley,
    BossMoveKind::Signature,
];
const CINDER_PHASES: &[BossPhaseDef] = &[
    BossPhaseDef {
        health_fraction: 1.0,
        moves: CINDER_P1,
        damage_multiplier: 1.0,
        speed_multiplier: 1.0,
        cooldown_multiplier: 1.0,
        roar_sound: "boss_phase_roar",
    },
    BossPhaseDef {
        health_fraction: 0.65,
        moves: CINDER_P2,
        damage_multiplier: 1.2,
        speed_multiplier: 1.08,
        cooldown_multiplier: 0.9,
        roar_sound: "boss_phase_roar",
    },
    BossPhaseDef {
        health_fraction: 0.3,
        moves: CINDER_P3,
        damage_multiplier: 1.45,
        speed_multiplier: 1.16,
        cooldown_multiplier: 0.82,
        roar_sound: "boss_phase_roar",
    },
];
const CINDER_COLOSSUS: BossFightDef = story_profile!(
    CINDER_PHASES,
    "Caldera Burst",
    "boss_caldera_burst",
    "caldera_ring",
    Ring,
    12.0,
    10.0,
    1.8,
    1.3
);

const SHATTERED_KING: BossFightDef = story_profile!(
    FALLBACK_STORY_PHASES,
    "Crown Shatter",
    "boss_crown_shatter",
    "crown_ring",
    Ring,
    13.0,
    11.0,
    1.9,
    1.4
);
const MERIDIAN_LEVIATHAN: BossFightDef = story_profile!(
    FALLBACK_STORY_PHASES,
    "Tidal Crush",
    "boss_tidal_crush",
    "tide_circle",
    Circle,
    14.0,
    8.0,
    1.7,
    1.2
);
const STORMCROWN_TYRANT: BossFightDef = story_profile!(
    FALLBACK_STORY_PHASES,
    "Thunder Crown",
    "boss_thunder_crown",
    "lightning_marks",
    Volley,
    30.0,
    3.0,
    1.6,
    1.15
);
const FROST_MATRIARCH: BossFightDef = story_profile!(
    FALLBACK_STORY_PHASES,
    "Glacier Blizzard",
    "boss_glacier_blizzard",
    "frost_marks",
    Volley,
    28.0,
    3.0,
    1.5,
    1.15
);
const EMBERHEART_TITAN: BossFightDef = story_profile!(
    FALLBACK_STORY_PHASES,
    "Heart of Fire",
    "boss_heart_fire",
    "fire_ring",
    Ring,
    12.0,
    10.0,
    1.8,
    1.3
);
const STARFALL_ARCHON: BossFightDef = story_profile!(
    FALLBACK_STORY_PHASES,
    "Starfall Rain",
    "boss_starfall_rain",
    "star_marks",
    Volley,
    30.0,
    2.8,
    1.7,
    1.2
);
const THE_UNMADE: BossFightDef = story_profile!(
    FALLBACK_STORY_PHASES,
    "Unmaking Pulse",
    "boss_unmaking_pulse",
    "void_ring",
    Ring,
    14.0,
    12.0,
    2.0,
    1.4
);
const UNMADE_AVATAR: BossFightDef = story_profile!(
    FALLBACK_STORY_PHASES,
    "Void Collapse",
    "boss_void_collapse",
    "void_ring",
    Ring,
    14.0,
    12.0,
    2.0,
    1.4
);
const KRAKEN_PROFILE: BossFightDef = story_profile!(
    FALLBACK_STORY_PHASES,
    "Ink and Beak",
    "ocean_kraken_beak",
    "ink_circle",
    Circle,
    12.0,
    6.0,
    1.8,
    1.3
);
const LEVIATHAN_PROFILE: BossFightDef = story_profile!(
    FALLBACK_STORY_PHASES,
    "Trench Breaker",
    "ocean_leviathan_wake",
    "wake_ring",
    Ring,
    18.0,
    8.0,
    2.0,
    1.35
);
const MEGALODON_PROFILE: BossFightDef = story_profile!(
    FALLBACK_STORY_PHASES,
    "Blood Frenzy",
    "ocean_megalodon_bite",
    "bite_lane",
    Lane,
    9.0,
    5.0,
    1.6,
    1.15
);

/// Fight profile for one boss. The 13 custom overworld beasts each have their
/// own data. Other rows use a role fallback with full phases and attacks.
pub fn boss_fight_def(def: &BossDef) -> &'static BossFightDef {
    match def.id {
        "ashen_warden" => &ASHEN_WARDEN,
        "ember_tusk" => &EMBER_TUSK,
        "mire_crone" => &MIRE_CRONE,
        "kiln_wraith" => &KILN_WRAITH,
        "forge_heart_warden" => &FORGE_HEART_WARDEN,
        "slag_hound" => &SLAG_HOUND,
        "cinder_colossus" => &CINDER_COLOSSUS,
        "shattered_king" => &SHATTERED_KING,
        "meridian_leviathan" => &MERIDIAN_LEVIATHAN,
        "stormcrown_tyrant" => &STORMCROWN_TYRANT,
        "frost_matriarch" => &FROST_MATRIARCH,
        "emberheart_titan" => &EMBERHEART_TITAN,
        "starfall_archon" => &STARFALL_ARCHON,
        "the_unmade" => &THE_UNMADE,
        "unmade_avatar" => &UNMADE_AVATAR,
        "kraken" => &KRAKEN_PROFILE,
        "leviathan" => &LEVIATHAN_PROFILE,
        "megalodon" => &MEGALODON_PROFILE,
        _ => match def.kind {
            BossKind::MiniBoss => &FALLBACK_MINI,
            BossKind::StoryBoss => &FALLBACK_STORY,
            BossKind::WorldBoss => &FALLBACK_STORY,
        },
    }
}

/// The bosses with their own fight profiles, including the two Hearthwake
/// realm bosses, the ocean bosses and the other realm bosses.
pub const OVERWORLD_BOSS_PROFILE_IDS: [&str; 18] = [
    "ashen_warden",
    "cinder_colossus",
    "ember_tusk",
    "emberheart_titan",
    "frost_matriarch",
    "meridian_leviathan",
    "mire_crone",
    "kiln_wraith",
    "forge_heart_warden",
    "shattered_king",
    "slag_hound",
    "starfall_archon",
    "stormcrown_tyrant",
    "the_unmade",
    "unmade_avatar",
    "kraken",
    "leviathan",
    "megalodon",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bosses::{BOSSES, boss};

    #[test]
    fn all_boss_profiles_have_two_or_three_phases_and_a_signature() {
        for def in BOSSES {
            let profile = boss_fight_def(def);
            assert!(
                (2..=3).contains(&profile.phases.len()),
                "{} needs two or three phases",
                def.id
            );
            assert_eq!(profile.phases[0].health_fraction, 1.0);
            let mut last = 1.01;
            for phase in profile.phases {
                assert!(phase.health_fraction <= last);
                last = phase.health_fraction;
                assert!(!phase.moves.is_empty());
                assert!(!phase.roar_sound.is_empty());
            }
            assert!(!profile.signature.name.is_empty());
            assert!(!profile.signature.sound.is_empty());
            assert!(!profile.signature.marker_visual.is_empty());
            assert!(profile.signature.windup_secs > 0.0);
            let last_moves = profile.phases.last().unwrap().moves;
            assert!(
                last_moves.contains(&BossMoveKind::Signature),
                "{} last phase needs its signature move",
                def.id
            );
        }
        for id in OVERWORLD_BOSS_PROFILE_IDS {
            assert!(boss(id).is_some(), "missing overworld boss {id}");
        }
    }

    #[test]
    fn ashen_warden_has_three_phases_own_sounds_and_unique_heart_drop() {
        let def = boss("ashen_warden").expect("ashen warden");
        let profile = boss_fight_def(def);
        assert_eq!(profile.phases.len(), 3);
        assert_eq!(profile.phases[0].roar_sound, "ashen_warden_phase_1");
        assert_eq!(profile.phases[1].roar_sound, "ashen_warden_phase_2");
        assert_eq!(profile.phases[2].roar_sound, "ashen_warden_phase_3");
        assert_eq!(profile.signature.sound, "ashen_warden_verdict");
        assert_eq!(profile.signature.name, "Ashen Verdict");
        assert!(profile.phases.last().unwrap().moves.contains(&BossMoveKind::Signature));
        let items = crate::bosses::boss_loot_items(def);
        assert!(items.iter().any(|item| {
            item.item_definition_id().itemdef_id()
                == Some("common.items.boss_drops.ashen_warden_heart")
        }));
    }

    #[test]
    fn new_hearthwake_bosses_have_own_phases_sounds_and_drop_items() {
        for id in ["kiln_wraith", "forge_heart_warden"] {
            let def = boss(id).expect("new Hearthwake boss row");
            let profile = boss_fight_def(def);
            assert_eq!(profile.phases.len(), 3, "{id} phase count");
            let mut sounds = Vec::new();
            for phase in profile.phases {
                sounds.push(phase.roar_sound);
            }
            sounds.push(profile.signature.sound);
            assert!(sounds.iter().all(|sound| sound.contains("kiln") || sound.contains("forge")));
            assert!(profile.signature.damage_mult > 1.4);
            assert!(profile.phases.last().unwrap().moves.contains(&BossMoveKind::Signature));
            let other = boss_fight_def(boss("ashen_warden").unwrap());
            assert_ne!(profile.signature.name, other.signature.name);
            assert_ne!(profile.signature.sound, other.signature.sound);
            assert!(crate::bosses::second_phase_for(id).is_some());
            assert!(crate::bosses::arena_hazard_for_boss(id).is_some());
            assert!(crate::bosses::boss_loot_items(def).iter().any(|item| {
                item.item_definition_id().itemdef_id() == Some(match id {
                    "kiln_wraith" => "common.items.boss_drops.kiln_wraith_ember",
                    _ => "common.items.boss_drops.forge_heart_core",
                })
            }));
        }
    }
}
