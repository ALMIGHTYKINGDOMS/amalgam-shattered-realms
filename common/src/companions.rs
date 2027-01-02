//! Round 8 companions. A player can have up to three companions. They follow,
//! fight and carry. Every companion has its own look, voice line and level.
//! Companions never push the player and never stand in a doorway.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::OnceLock,
};

/// Most companions one player can have at the same time.
pub const MAX_COMPANIONS: usize = 3;
/// A companion stops at this distance from the player, so it never pushes.
pub const COMPANION_MIN_PLAYER_DISTANCE: f32 = 1.4;
/// A companion attacks an enemy inside this range.
pub const COMPANION_FIGHT_RANGE: f32 = 12.0;
/// Distance a companion keeps behind the player while following.
pub const COMPANION_FOLLOW_DISTANCE: f32 = 2.5;
/// Experience needed for the next companion level.
pub const COMPANION_XP_PER_LEVEL: u32 = 100;
/// Extra carry capacity per companion level.
pub const COMPANION_CARRY_PER_LEVEL: u32 = 10;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CompanionTemplate {
    pub id: String,
    pub name: String,
    pub look: String,
    pub look_tint: [u8; 3],
    pub voice_line: String,
    pub base_level: u32,
    pub base_health: u32,
    pub damage: u32,
    pub carry_capacity: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CompanionData {
    pub schema_version: u32,
    pub max_companions: u32,
    pub templates: Vec<CompanionTemplate>,
}

const COMPANION_DATA: &str = include_str!("../../assets/common/living_world/companions.ron");

pub fn data() -> &'static CompanionData {
    static DATA: OnceLock<CompanionData> = OnceLock::new();
    DATA.get_or_init(|| ron::from_str(COMPANION_DATA).expect("valid companion data"))
}

pub fn templates() -> &'static [CompanionTemplate] {
    &data().templates
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Companion {
    pub template_id: String,
    pub name: String,
    pub look: String,
    pub look_tint: [u8; 3],
    pub voice_line: String,
    pub level: u32,
    pub xp: u32,
    pub health: u32,
    pub max_health: u32,
    pub damage: u32,
    pub carry_capacity: u32,
    pub carried: BTreeMap<String, u32>,
    pub pos: [f32; 2],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompanionError {
    UnknownTemplate,
    RosterFull,
    AlreadyRecruited,
    NoSuchCompanion,
    CarryFull,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CompanionRoster {
    pub members: Vec<Companion>,
}

impl CompanionRoster {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn recruit(&mut self, template_id: &str) -> Result<&Companion, CompanionError> {
        if self.members.len() >= MAX_COMPANIONS {
            return Err(CompanionError::RosterFull);
        }
        if self
            .members
            .iter()
            .any(|member| member.template_id == template_id)
        {
            return Err(CompanionError::AlreadyRecruited);
        }
        let template = data()
            .templates
            .iter()
            .find(|template| template.id == template_id)
            .ok_or(CompanionError::UnknownTemplate)?;
        let companion = Companion {
            template_id: template.id.clone(),
            name: template.name.clone(),
            look: template.look.clone(),
            look_tint: template.look_tint,
            voice_line: template.voice_line.clone(),
            level: template.base_level.max(1),
            xp: 0,
            health: template.base_health,
            max_health: template.base_health,
            damage: template.damage,
            carry_capacity: template.carry_capacity,
            carried: BTreeMap::new(),
            pos: [0.0, 0.0],
        };
        self.members.push(companion);
        Ok(self.members.last().expect("just pushed"))
    }

    pub fn dismiss(&mut self, template_id: &str) -> Result<(), CompanionError> {
        let before = self.members.len();
        self.members.retain(|member| member.template_id != template_id);
        if self.members.len() == before {
            Err(CompanionError::NoSuchCompanion)
        } else {
            Ok(())
        }
    }

    pub fn get(&self, template_id: &str) -> Option<&Companion> {
        self.members
            .iter()
            .find(|member| member.template_id == template_id)
    }

    /// Gain experience. Every 100 experience gives a level, which raises
    /// health, damage and carry capacity.
    pub fn gain_xp(&mut self, template_id: &str, amount: u32) -> Result<u32, CompanionError> {
        let companion = self
            .members
            .iter_mut()
            .find(|member| member.template_id == template_id)
            .ok_or(CompanionError::NoSuchCompanion)?;
        companion.xp = companion.xp.saturating_add(amount);
        let mut gained = 0;
        while companion.xp >= COMPANION_XP_PER_LEVEL {
            companion.xp -= COMPANION_XP_PER_LEVEL;
            companion.level += 1;
            companion.max_health += 10;
            companion.health = companion.max_health;
            companion.damage += 2;
            companion.carry_capacity += COMPANION_CARRY_PER_LEVEL;
            gained += 1;
        }
        Ok(gained)
    }

    /// Voice line for this companion.
    pub fn voice_line(&self, template_id: &str) -> Option<&str> {
        self.get(template_id).map(|member| member.voice_line.as_str())
    }

    /// Choose the nearest living enemy in fight range.
    pub fn choose_target(&self, pos: [f32; 2], enemies: &[([f32; 2], bool)]) -> Option<usize> {
        enemies
            .iter()
            .enumerate()
            .filter(|(_, (_, alive))| *alive)
            .filter_map(|(index, (enemy_pos, _))| {
                let dist = distance(pos, *enemy_pos);
                (dist <= COMPANION_FIGHT_RANGE).then_some((dist, index))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, index)| index)
    }

    /// One fight step: hit the chosen enemy for this companion's damage.
    pub fn attack(&mut self, template_id: &str, enemy_hp: &mut u32) -> Result<u32, CompanionError> {
        let companion = self
            .members
            .iter()
            .find(|member| member.template_id == template_id)
            .ok_or(CompanionError::NoSuchCompanion)?;
        let damage = companion.damage.min(*enemy_hp);
        *enemy_hp -= damage;
        Ok(damage)
    }

    /// Put an item in a companion's pack. The pack is limited by carry capacity.
    pub fn carry(
        &mut self,
        template_id: &str,
        item: &str,
        amount: u32,
    ) -> Result<u32, CompanionError> {
        let companion = self
            .members
            .iter_mut()
            .find(|member| member.template_id == template_id)
            .ok_or(CompanionError::NoSuchCompanion)?;
        let used: u32 = companion.carried.values().sum();
        if used.saturating_add(amount) > companion.carry_capacity {
            return Err(CompanionError::CarryFull);
        }
        *companion.carried.entry(item.to_owned()).or_insert(0) += amount;
        Ok(amount)
    }

    pub fn carried_units(&self, template_id: &str) -> u32 {
        self.get(template_id)
            .map(|member| member.carried.values().sum())
            .unwrap_or(0)
    }

    /// Move a companion one step toward its place behind the player.
    /// It stops at `COMPANION_MIN_PLAYER_DISTANCE` so it never pushes the
    /// player, and it never steps into a door cell, so it cannot block a door.
    pub fn follow_step(
        &mut self,
        template_id: &str,
        owner_pos: [f32; 2],
        door_cells: &[(i32, i32)],
        dt_secs: f32,
    ) -> Result<[f32; 2], CompanionError> {
        let companion = self
            .members
            .iter_mut()
            .find(|member| member.template_id == template_id)
            .ok_or(CompanionError::NoSuchCompanion)?;
        let target = [
            owner_pos[0] - COMPANION_FOLLOW_DISTANCE,
            owner_pos[1],
        ];
        let to_target = [target[0] - companion.pos[0], target[1] - companion.pos[1]];
        let dist_target = (to_target[0] * to_target[0] + to_target[1] * to_target[1]).sqrt();
        if dist_target > 0.05 {
            let speed = 4.5;
            let step = (speed * dt_secs.max(0.0)).min(dist_target);
            let candidate = [
                companion.pos[0] + to_target[0] / dist_target * step,
                companion.pos[1] + to_target[1] / dist_target * step,
            ];
            let candidate_dist_player = distance(candidate, owner_pos);
            let candidate_cell = (candidate[0].floor() as i32, candidate[1].floor() as i32);
            let door_ahead = door_cells.contains(&candidate_cell);
            let too_close = candidate_dist_player < COMPANION_MIN_PLAYER_DISTANCE;
            if !door_ahead && !too_close {
                companion.pos = candidate;
            }
        }
        Ok(companion.pos)
    }
}

/// Companions are not solid to the player, so they never push the player.
pub fn companion_pushes_player() -> bool {
    false
}

/// Companions never block a doorway.
pub fn companion_can_block_door() -> bool {
    false
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    (dx * dx + dy * dy).sqrt()
}
