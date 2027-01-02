//! World game modes (Survival, Creative, Hardcore) and the mode state file
//! that is saved with every world.
//!
//! The mode is stored twice:
//! - `meta.ron` (voxygen) keeps a copy for the world list.
//! - `world_mode.json` (this module) is the live state. The server writes it
//!   when a Hardcore world ends, and both the server and voxygen read it.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use specs::{Component, DerefFlaggedStorage, NullStorage, VecStorage};
use vek::Vec3;

pub const MODE_STATE_FILENAME: &str = "world_mode.json";
pub const SPAWN_FILENAME: &str = "world_spawn.json";
pub const TRADER_RANGE: f32 = 40.0;

/// Seconds of play at full bar before hunger reaches zero (40 minutes).
pub const HUNGER_DRAIN_PER_SEC: f32 = 100.0 / (40.0 * 60.0);
/// Seconds of play at full bar before thirst reaches zero (30 minutes).
pub const THIRST_DRAIN_PER_SEC: f32 = 100.0 / (30.0 * 60.0);

/// How much one survival food item restores.
pub const FOOD_HUNGER_RESTORE: f32 = 35.0;
/// How much one survival drink item restores.
pub const DRINK_THIRST_RESTORE: f32 = 40.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WorldMode {
    #[default]
    Survival,
    Creative,
    Hardcore,
}

impl WorldMode {
    pub const ALL: [WorldMode; 3] = [WorldMode::Survival, WorldMode::Creative, WorldMode::Hardcore];

    pub fn key(self) -> &'static str {
        match self {
            WorldMode::Survival => "survival",
            WorldMode::Creative => "creative",
            WorldMode::Hardcore => "hardcore",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim().to_ascii_lowercase().as_str() {
            "survival" => Some(WorldMode::Survival),
            "creative" => Some(WorldMode::Creative),
            "hardcore" => Some(WorldMode::Hardcore),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WorldMode::Survival => "Survival",
            WorldMode::Creative => "Creative",
            WorldMode::Hardcore => "Hardcore",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            WorldMode::Survival => {
                "The normal game. Gather, craft, eat, drink, sleep and build."
            },
            WorldMode::Creative => {
                "Free flight, no damage, instant break, unlimited items and build tools. \
                 Drops and achievements are off while Creative is active."
            },
            WorldMode::Hardcore => {
                "Survival with one life. Death ends the world. No respawn. \
                 Food and healing are halved and night is deadlier."
            },
        }
    }

    pub fn is_creative(self) -> bool { matches!(self, WorldMode::Creative) }

    pub fn is_hardcore(self) -> bool { matches!(self, WorldMode::Hardcore) }

    /// Creative players take no damage.
    pub fn takes_damage(self) -> bool { !self.is_creative() }

    /// Creative mining breaks a block in one hit.
    pub fn instant_break(self) -> bool { self.is_creative() }

    /// Creative placing does not consume items.
    pub fn unlimited_items(self) -> bool { self.is_creative() }

    /// Drops are turned off while Creative is active.
    pub fn keeps_drops(self) -> bool { !self.is_creative() }

    /// Achievements are turned off while Creative is active. The 0.1.1 build
    /// has no achievement subsystem yet; the flag is kept for future use and
    /// written on the mode.
    pub fn keeps_achievements(self) -> bool { !self.is_creative() }

    pub fn allows_respawn(self) -> bool { !self.is_hardcore() }

    /// Hardcore worlds cannot change mode. Survival and Creative can swap in
    /// the world mode settings screen.
    pub fn allows_mode_switch(self) -> bool { !self.is_hardcore() }

    /// Healing from food and consumables. Hardcore halves it.
    pub fn heal_multiplier(self) -> f32 {
        match self {
            WorldMode::Hardcore => 0.5,
            WorldMode::Survival | WorldMode::Creative => 1.0,
        }
    }

    /// How fast hunger and thirst drain. Creative needs none.
    pub fn needs_decay_multiplier(self) -> f32 {
        match self {
            WorldMode::Creative => 0.0,
            WorldMode::Survival => 1.0,
            WorldMode::Hardcore => 1.5,
        }
    }

    /// Incoming damage at night.
    pub fn night_damage_multiplier(self) -> f32 {
        match self {
            WorldMode::Creative => 1.0,
            WorldMode::Survival => 1.1,
            WorldMode::Hardcore => 1.25,
        }
    }

    /// Reach in blocks for placing and mining.
    pub fn edit_reach(self) -> f32 {
        if self.is_creative() { 64.0 } else { 5.5 }
    }

    /// Edits per second allowed for a player.
    pub fn max_edits_per_second(self, configured: u32) -> u32 {
        if self.is_creative() {
            configured.max(256)
        } else {
            configured
        }
    }
}

impl std::fmt::Display for WorldMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(self.label()) }
}

/// Per-world difficulty, separate from the world mode. Hardcore ignores this
/// setting and always plays at Hard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Difficulty {
    Peaceful,
    #[default]
    Normal,
    Hard,
}

impl Difficulty {
    pub const ALL: [Difficulty; 3] = [Difficulty::Peaceful, Difficulty::Normal, Difficulty::Hard];

    pub fn key(self) -> &'static str {
        match self {
            Difficulty::Peaceful => "peaceful",
            Difficulty::Normal => "normal",
            Difficulty::Hard => "hard",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key.trim().to_ascii_lowercase().as_str() {
            "peaceful" => Some(Difficulty::Peaceful),
            "normal" => Some(Difficulty::Normal),
            "hard" => Some(Difficulty::Hard),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Peaceful => "Peaceful",
            Difficulty::Normal => "Normal",
            Difficulty::Hard => "Hard",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Difficulty::Peaceful => "No hostile spawns and no damage from hostile creatures.",
            Difficulty::Normal => "The standard world. Hostile creatures spawn as usual.",
            Difficulty::Hard => "Hostile creatures are more common and deal 50% more damage.",
        }
    }

    /// True when hostile creatures may spawn. Peaceful blocks them.
    pub fn allows_hostile_spawns(self) -> bool { !matches!(self, Difficulty::Peaceful) }

    /// Multiplier for damage from hostile creatures to players.
    pub fn hostile_damage_multiplier(self) -> f32 {
        match self {
            Difficulty::Peaceful => 0.0,
            Difficulty::Normal => 1.0,
            Difficulty::Hard => 1.5,
        }
    }

    /// Multiplier for hostile spawn rate. Peaceful blocks spawns entirely.
    pub fn hostile_spawn_multiplier(self) -> f32 {
        match self {
            Difficulty::Peaceful => 0.0,
            Difficulty::Normal => 1.0,
            Difficulty::Hard => 1.5,
        }
    }
}

impl std::fmt::Display for Difficulty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(self.label()) }
}

/// Live state of one world, saved next to `meta.ron`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldModeState {
    pub mode: WorldMode,
    /// True after a death in a Hardcore world. Dead worlds are read-only.
    pub dead: bool,
    /// Difficulty setting. Hardcore ignores it and always plays at Hard.
    #[serde(default)]
    pub difficulty: Difficulty,
}

impl Default for WorldModeState {
    fn default() -> Self {
        Self {
            mode: WorldMode::Survival,
            dead: false,
            difficulty: Difficulty::Normal,
        }
    }
}

impl WorldModeState {
    pub fn new(mode: WorldMode) -> Self {
        Self {
            mode,
            dead: false,
            difficulty: Difficulty::Normal,
        }
    }

    pub fn is_locked(&self) -> bool { self.mode.is_hardcore() && self.dead }

    /// Difficulty that actually applies: Hardcore always uses Hard.
    pub fn effective_difficulty(&self) -> Difficulty {
        if self.mode.is_hardcore() {
            Difficulty::Hard
        } else {
            self.difficulty
        }
    }
}

/// Effective difficulty for a mode and saved difficulty setting.
pub fn effective_difficulty(mode: WorldMode, setting: Difficulty) -> Difficulty {
    if mode.is_hardcore() {
        Difficulty::Hard
    } else {
        setting
    }
}

/// Change the saved difficulty on disk. Hardcore ignores the setting but the
/// value can still be stored for a later mode switch; a dead world is locked.
pub fn set_world_difficulty(world_dir: &Path, difficulty: Difficulty) -> Option<WorldModeState> {
    let mut state = load_mode_state(world_dir).unwrap_or_default();
    if state.is_locked() {
        return None;
    }
    state.difficulty = difficulty;
    save_mode_state(world_dir, &state).ok()?;
    Some(state)
}

pub fn mode_state_path(world_dir: &Path) -> PathBuf { world_dir.join(MODE_STATE_FILENAME) }

pub fn load_mode_state(world_dir: &Path) -> Option<WorldModeState> {
    let text = fs::read_to_string(mode_state_path(world_dir)).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save_mode_state(world_dir: &Path, state: &WorldModeState) -> io::Result<()> {
    fs::create_dir_all(world_dir)?;
    let path = mode_state_path(world_dir);
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(state)
        .map_err(|error| io::Error::other(error.to_string()))?;
    fs::write(&tmp, text)?;
    fs::rename(tmp, path)
}

/// Load the state file, or create it from the fallback mode in `meta.ron`.
pub fn load_or_init_mode_state(world_dir: &Path, fallback_mode: WorldMode) -> WorldModeState {
    if let Some(state) = load_mode_state(world_dir) {
        return state;
    }
    let state = WorldModeState::new(fallback_mode);
    let _ = save_mode_state(world_dir, &state);
    state
}

/// Mark a Hardcore world dead after a player death. Returns `true` when the
/// world was changed to dead.
pub fn record_world_death(world_dir: &Path, mode: WorldMode) -> bool {
    if !mode.is_hardcore() {
        return false;
    }
    let mut state = load_mode_state(world_dir).unwrap_or_else(|| WorldModeState::new(mode));
    state.mode = WorldMode::Hardcore;
    if state.dead {
        return false;
    }
    state.dead = true;
    let _ = save_mode_state(world_dir, &state);
    true
}

/// True when the world on disk is a dead Hardcore world. A reload reads the
/// state file again, so the lock survives restarts.
pub fn is_world_locked(world_dir: &Path) -> bool {
    load_mode_state(world_dir).is_some_and(|state| state.is_locked())
}

/// Change the mode on disk. Hardcore cannot be switched to or from, and a dead
/// world stays locked. Returns the new state when the change was accepted.
pub fn switch_world_mode(world_dir: &Path, new_mode: WorldMode) -> Option<WorldModeState> {
    let mut state = load_mode_state(world_dir).unwrap_or_default();
    if state.is_locked() || !state.mode.allows_mode_switch() || new_mode.is_hardcore() {
        return None;
    }
    state.mode = new_mode;
    // Leaving Hardcore keeps the valid stored difficulty (Hard does not lock it).
    save_mode_state(world_dir, &state).ok()?;
    Some(state)
}

/// Saved player spawn point for a world. One per world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldSpawn {
    pub pos: Option<[f32; 3]>,
}

pub fn spawn_path(world_dir: &Path) -> PathBuf { world_dir.join(SPAWN_FILENAME) }

pub fn load_world_spawn(world_dir: &Path) -> WorldSpawn {
    fs::read_to_string(spawn_path(world_dir))
        .ok()
        .and_then(|text| serde_json::from_str::<WorldSpawn>(&text).ok())
        .unwrap_or_default()
}

pub fn save_world_spawn(world_dir: &Path, spawn: WorldSpawn) -> io::Result<()> {
    fs::create_dir_all(world_dir)?;
    let path = spawn_path(world_dir);
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(&spawn)
        .map_err(|error| io::Error::other(error.to_string()))?;
    fs::write(&tmp, text)?;
    fs::rename(tmp, path)
}

/// Runtime component synced to the client so the HUD can show mode controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveWorldMode(pub WorldMode);

impl Component for ActiveWorldMode {
    type Storage = DerefFlaggedStorage<Self, VecStorage<Self>>;
}

/// Hunger and thirst bars for Survial and Hardcore players.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurvivalNeeds {
    pub hunger: f32,
    pub thirst: f32,
}

impl Default for SurvivalNeeds {
    fn default() -> Self {
        Self {
            hunger: 100.0,
            thirst: 100.0,
        }
    }
}

impl SurvivalNeeds {
    pub fn is_hungry(&self) -> bool { self.hunger <= 20.0 }

    pub fn is_thirsty(&self) -> bool { self.thirst <= 20.0 }

    pub fn starvation_damage_per_sec(&self) -> f32 {
        if self.hunger <= 0.0 || self.thirst <= 0.0 {
            1.0
        } else if self.is_hungry() || self.is_thirsty() {
            0.0
        } else {
            0.0
        }
    }

    /// Apply one tick of decay. Resting (sitting) stops the drain.
    pub fn tick(&mut self, dt_secs: f32, mode: WorldMode, resting: bool) {
        if resting || mode.is_creative() {
            return;
        }
        let mult = mode.needs_decay_multiplier();
        self.hunger = (self.hunger - HUNGER_DRAIN_PER_SEC * mult * dt_secs).max(0.0);
        self.thirst = (self.thirst - THIRST_DRAIN_PER_SEC * mult * dt_secs).max(0.0);
    }

    pub fn eat_food(&mut self, mode: WorldMode) {
        let restore = FOOD_HUNGER_RESTORE * mode.heal_multiplier();
        self.hunger = (self.hunger + restore).min(100.0);
        self.thirst = (self.thirst + 10.0 * mode.heal_multiplier()).min(100.0);
    }

    pub fn drink(&mut self, mode: WorldMode) {
        let restore = DRINK_THIRST_RESTORE * mode.heal_multiplier();
        self.thirst = (self.thirst + restore).min(100.0);
        self.hunger = (self.hunger + 10.0 * mode.heal_multiplier()).min(100.0);
    }
}

impl Component for SurvivalNeeds {
    type Storage = DerefFlaggedStorage<Self, VecStorage<Self>>;
}

/// Creative flight marker. The physics system lets entities with this
/// component move up with jump and down with sneak while ignoring gravity.
#[derive(Copy, Clone, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanFly;

impl Component for CanFly {
    type Storage = DerefFlaggedStorage<Self, NullStorage<Self>>;
}

/// Player's saved spawn point, synced to the client for the map and deaths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldSpawnPoint(pub Option<Vec3<f32>>);

impl Component for WorldSpawnPoint {
    type Storage = DerefFlaggedStorage<Self, VecStorage<Self>>;
}

/// True when the player stands near the starter trader in the first town.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraderNear(pub bool);

impl Component for TraderNear {
    type Storage = DerefFlaggedStorage<Self, VecStorage<Self>>;
}

/// Plain-language death line, shown on the death screen and in chat.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeathNotice(pub String);

impl Component for DeathNotice {
    type Storage = DerefFlaggedStorage<Self, VecStorage<Self>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "amalgam-world-mode-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn mode_keys_round_trip() {
        for mode in WorldMode::ALL {
            assert_eq!(WorldMode::from_key(mode.key()), Some(mode));
            assert_eq!(mode.to_string(), mode.label());
        }
        assert_eq!(WorldMode::from_key("nope"), None);
    }

    #[test]
    fn hardcore_world_death_is_saved_and_survives_reload() {
        let dir = temp_dir("hardcore");
        let state = load_or_init_mode_state(&dir, WorldMode::Hardcore);
        assert_eq!(state.mode, WorldMode::Hardcore);
        assert!(!state.dead);
        assert!(!is_world_locked(&dir));

        assert!(record_world_death(&dir, WorldMode::Hardcore));

        // Reload from disk: still dead and locked.
        let reloaded = load_mode_state(&dir).expect("state file exists");
        assert_eq!(reloaded.mode, WorldMode::Hardcore);
        assert!(reloaded.dead);
        assert!(is_world_locked(&dir));
        // A second death does not change anything.
        assert!(!record_world_death(&dir, WorldMode::Hardcore));
        // Dead worlds cannot switch mode.
        assert!(switch_world_mode(&dir, WorldMode::Survival).is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn survival_world_is_not_dead_after_a_death() {
        let dir = temp_dir("survival");
        load_or_init_mode_state(&dir, WorldMode::Survival);
        assert!(!record_world_death(&dir, WorldMode::Survival));
        assert!(!is_world_locked(&dir));
        let reloaded = load_mode_state(&dir).unwrap();
        assert_eq!(reloaded.mode, WorldMode::Survival);
        assert!(!reloaded.dead);
        assert_eq!(switch_world_mode(&dir, WorldMode::Creative).unwrap().mode, WorldMode::Creative);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn difficulty_keys_and_hardcore_override() {
        for difficulty in Difficulty::ALL {
            assert_eq!(Difficulty::from_key(difficulty.key()), Some(difficulty));
        }
        assert_eq!(Difficulty::from_key("nope"), None);
        assert_eq!(effective_difficulty(WorldMode::Hardcore, Difficulty::Peaceful), Difficulty::Hard);
        assert_eq!(effective_difficulty(WorldMode::Survival, Difficulty::Peaceful), Difficulty::Peaceful);
        assert_eq!(Difficulty::Peaceful.hostile_spawn_multiplier(), 0.0);
        assert!(Difficulty::Hard.hostile_damage_multiplier() > Difficulty::Normal.hostile_damage_multiplier());
        let dir = temp_dir("difficulty");
        load_or_init_mode_state(&dir, WorldMode::Survival);
        let state = set_world_difficulty(&dir, Difficulty::Hard).unwrap();
        assert_eq!(state.difficulty, Difficulty::Hard);
        assert_eq!(load_mode_state(&dir).unwrap().difficulty, Difficulty::Hard);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn world_spawn_is_saved_and_loaded() {
        let dir = temp_dir("spawn");
        assert_eq!(load_world_spawn(&dir).pos, None);
        save_world_spawn(&dir, WorldSpawn {
            pos: Some([1.0, 2.0, 3.0]),
        })
        .unwrap();
        assert_eq!(load_world_spawn(&dir).pos, Some([1.0, 2.0, 3.0]));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn needs_decay_and_rest_stop_it() {
        let mut needs = SurvivalNeeds::default();
        needs.tick(60.0, WorldMode::Survival, false);
        assert!(needs.hunger < 100.0);
        let after = needs.hunger;
        needs.tick(60.0, WorldMode::Survival, true);
        assert_eq!(needs.hunger, after, "resting stops the drain");
        let mut hardcore = SurvivalNeeds::default();
        hardcore.tick(60.0, WorldMode::Hardcore, false);
        assert!(hardcore.hunger < needs.hunger);
        let mut creative = SurvivalNeeds::default();
        creative.tick(60.0, WorldMode::Creative, false);
        assert_eq!(creative.hunger, 100.0);
        let mut fed = SurvivalNeeds::default();
        fed.hunger = 10.0;
        fed.eat_food(WorldMode::Survival);
        assert!(fed.hunger > 10.0);
        let mut hard_fed = SurvivalNeeds::default();
        hard_fed.hunger = 10.0;
        hard_fed.eat_food(WorldMode::Hardcore);
        assert!(hard_fed.hunger < fed.hunger, "hardcore food restores less");
    }
}
