//! Server-side world mode state: Hardcore death lock and saved hunger/thirst.
//!
//! The per-world state file (`world_mode.json`) lives next to the server's
//! data directory, which is the singleplayer world folder in singleplayer.
//! `record_player_death` marks a Hardcore world dead; the lock is read from the
//! file again after a restart.

use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use common::world_mode::{self, SurvivalNeeds, WorldMode, WorldModeState};

const NEEDS_FILENAME: &str = "survival_needs.json";

/// Mark the world dead if the player died in a Hardcore world.
pub fn record_player_death(data_dir: &Path, mode: WorldMode) -> bool {
    world_mode::record_world_death(data_dir, mode)
}

/// Returns true when the saved world is a dead Hardcore world. Read from disk
/// every time, so the lock survives a reload.
pub fn world_is_locked(data_dir: &Path) -> bool { world_mode::is_world_locked(data_dir) }

pub fn current_state(data_dir: &Path) -> Option<WorldModeState> {
    world_mode::load_mode_state(data_dir)
}

/// Change the mode on disk and return the new state when accepted.
pub fn switch_mode(data_dir: &Path, mode: WorldMode) -> Option<WorldModeState> {
    world_mode::switch_world_mode(data_dir, mode)
}

/// Change the saved difficulty on disk and return the new state when accepted.
pub fn switch_difficulty(
    data_dir: &Path,
    difficulty: common::world_mode::Difficulty,
) -> Option<WorldModeState> {
    world_mode::set_world_difficulty(data_dir, difficulty)
}

/// Hunger/thirst saved per player UUID, stored as JSON in the world folder.
/// This avoids a database migration for a value the server alone owns.
pub struct NeedsStore {
    path: PathBuf,
    save: HashMap<String, SurvivalNeeds>,
    dirty: bool,
    last_save: Instant,
}

impl NeedsStore {
    pub fn load_from(path: PathBuf) -> Self {
        let save = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<HashMap<String, SurvivalNeeds>>(&text).ok())
            .unwrap_or_default();
        Self {
            path,
            save,
            dirty: false,
            last_save: Instant::now(),
        }
    }

    pub fn for_path(data_dir: &Path) -> Self {
        Self::load_from(data_dir.join(NEEDS_FILENAME))
    }

    pub fn get(&self, uuid: &str) -> SurvivalNeeds {
        self.save.get(uuid).copied().unwrap_or_default()
    }

    pub fn set(&mut self, uuid: String, needs: SurvivalNeeds) {
        let old = self.save.get(&uuid).copied();
        if old.is_none_or(|old| {
            (old.hunger - needs.hunger).abs() > 0.05 || (old.thirst - needs.thirst).abs() > 0.05
        }) {
            self.save.insert(uuid, needs);
            self.dirty = true;
        }
    }

    /// Save at most every 10 seconds, or immediately on demand.
    pub fn maybe_save(&mut self) {
        if self.last_save.elapsed() >= Duration::from_secs(10) {
            let _ = self.flush();
        }
    }

    pub fn flush(&mut self) -> io::Result<()> {
        self.last_save = Instant::now();
        if !self.dirty {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(&self.save)
            .map_err(|error| io::Error::other(error.to_string()))?;
        fs::write(&self.path, text)?;
        self.dirty = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "amalgam-server-world-mode-{name}-{}-{}",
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
    fn hardcore_world_is_marked_dead_after_death_and_stays_locked_after_reload() {
        let dir = temp_dir("hardcore-death");
        world_mode::load_or_init_mode_state(&dir, WorldMode::Hardcore);
        assert!(!world_is_locked(&dir), "fresh hardcore world is enterable");

        // A player death in Hardcore marks the world dead.
        assert!(record_player_death(&dir, WorldMode::Hardcore));
        assert!(world_is_locked(&dir));

        // Simulated reload: reload the state from disk only.
        let reloaded = world_mode::load_mode_state(&dir).expect("state file survives reload");
        assert_eq!(reloaded.mode, WorldMode::Hardcore);
        assert!(reloaded.dead);
        assert!(world_is_locked(&dir), "dead world stays locked after a reload");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn survival_world_is_not_marked_dead_after_death() {
        let dir = temp_dir("survival-death");
        world_mode::load_or_init_mode_state(&dir, WorldMode::Survival);
        assert!(!record_player_death(&dir, WorldMode::Survival));
        assert!(!world_is_locked(&dir));
        let reloaded = world_mode::load_mode_state(&dir).expect("state file survives reload");
        assert_eq!(reloaded.mode, WorldMode::Survival);
        assert!(!reloaded.dead);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn needs_store_saves_and_reloads() {
        let dir = temp_dir("needs");
        let mut store = NeedsStore::for_path(&dir);
        let mut needs = SurvivalNeeds::default();
        needs.hunger = 42.0;
        needs.thirst = 17.0;
        store.set("player-one".to_string(), needs);
        store.flush().unwrap();
        let reloaded = NeedsStore::for_path(&dir);
        let loaded = reloaded.get("player-one");
        assert_eq!(loaded.hunger, 42.0);
        assert_eq!(loaded.thirst, 17.0);
        let _ = fs::remove_dir_all(dir);
    }
}
