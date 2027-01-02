//! Save format version number and safe migration of old saves.
//!
//! Saves are stored as JSON with a version field:
//! `{ "version": 3, "data": { ... } }`.
//! Older saves that have no version field are treated as version 1. Migrations
//! run one step at a time. A save from a newer version than this build is not
//! loaded or overwritten: the caller gets a clear error.

use crate::engine::save_io;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Current version of the save format.
pub const CURRENT_SAVE_VERSION: u32 = 4;

/// The first version. Saves without a version field are this version.
pub const FIRST_SAVE_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// The text is not valid JSON or has no data.
    Corrupt(String),
    /// The save comes from a newer build.
    TooNew { found: u32, supported: u32 },
    /// No migration exists for a version step.
    MissingMigration { from: u32 },
    /// A migration failed and the save must not be touched.
    MigrationFailed { from: u32, reason: String },
    /// The migrated data does not match the current format.
    Format(String),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Corrupt(s) => write!(f, "save is corrupt: {s}"),
            Self::TooNew { found, supported } => write!(
                f,
                "save version {found} is newer than supported version {supported}"
            ),
            Self::MissingMigration { from } => {
                write!(f, "no migration from save version {from}")
            },
            Self::MigrationFailed { from, reason } => {
                write!(f, "migration from save version {from} failed: {reason}")
            },
            Self::Format(s) => write!(f, "save data does not match format: {s}"),
        }
    }
}

impl std::error::Error for SaveError {}

#[derive(Clone, Copy)]
pub struct Migration {
    pub from: u32,
    pub to: u32,
    pub name: &'static str,
    pub apply: fn(&mut Value) -> Result<(), String>,
}

#[derive(Clone, Default)]
pub struct SaveMigrator {
    target: u32,
    migrations: Vec<Migration>,
}

impl SaveMigrator {
    pub fn new(target: u32) -> Self {
        Self {
            target: target.max(FIRST_SAVE_VERSION),
            migrations: Vec::new(),
        }
    }

    /// The migrator for Amalgam saves with the built-in steps.
    pub fn amalgam() -> Self {
        let mut m = Self::new(CURRENT_SAVE_VERSION);
        m.add(Migration {
            from: 1,
            to: 2,
            name: "add schema marker",
            apply: v1_to_v2,
        });
        m.add(Migration {
            from: 2,
            to: 3,
            name: "rename gold to coins",
            apply: v2_to_v3,
        });
        m.add(Migration {
            from: 3,
            to: 4,
            name: "add content revision",
            apply: v3_to_v4,
        });
        m
    }

    pub fn add(&mut self, migration: Migration) {
        self.migrations.push(migration);
    }

    pub fn target(&self) -> u32 { self.target }

    fn step(&self, from: u32) -> Option<&Migration> {
        self.migrations.iter().find(|m| m.from == from)
    }

    /// Version of a parsed save value. Missing version means version 1.
    pub fn version_of(value: &Value) -> u32 {
        value
            .get("version")
            .and_then(Value::as_u64)
            .map(|v| v.min(u64::from(u32::MAX)) as u32)
            .unwrap_or(FIRST_SAVE_VERSION)
    }

    /// Version of a parsed save value, with a strict check of the header.
    /// A missing version field means version 1. A version field that is not a
    /// whole number of at least 1 is reported as a corrupt header instead of
    /// being treated as an old save.
    pub fn checked_version_of(value: &Value) -> Result<u32, SaveError> {
        match value.get("version") {
            None => Ok(FIRST_SAVE_VERSION),
            Some(header) => match header.as_u64() {
                Some(v) if v >= u64::from(FIRST_SAVE_VERSION) => {
                    Ok(v.min(u64::from(u32::MAX)) as u32)
                }
                _ => Err(SaveError::Corrupt(format!(
                    "bad save version header: {header}"
                ))),
            },
        }
    }

    /// Migrate a save value in place up to `target`. On error the value is
    /// left as it was (migrations run on a copy).
    pub fn migrate_value(&self, value: &Value) -> Result<Value, SaveError> {
        let mut version = Self::version_of(value);
        if version > self.target {
            return Err(SaveError::TooNew {
                found: version,
                supported: self.target,
            });
        }
        if version < FIRST_SAVE_VERSION {
            version = FIRST_SAVE_VERSION;
        }
        let mut current = value.clone();
        // Unwrap the envelope so migrations work on the data body.
        let mut data = if current.get("data").is_some() {
            current
                .get_mut("data")
                .map(Value::take)
                .unwrap_or(Value::Null)
        } else {
            // Very old save: the whole object is the data.
            let mut v = current.clone();
            if let Some(obj) = v.as_object_mut() {
                obj.remove("version");
            }
            v
        };

        while version < self.target {
            let Some(mig) = self.step(version) else {
                return Err(SaveError::MissingMigration { from: version });
            };
            if mig.to <= version || mig.to > self.target {
                return Err(SaveError::MigrationFailed {
                    from: version,
                    reason: format!("bad migration step {} -> {}", mig.from, mig.to),
                });
            }
            let mut next = data.clone();
            (mig.apply)(&mut next).map_err(|reason| SaveError::MigrationFailed {
                from: version,
                reason,
            })?;
            data = next;
            version = mig.to;
        }

        Ok(serde_json::json!({
            "version": self.target,
            "data": data,
        }))
    }

    /// Load JSON text into the current type, migrating old saves.
    pub fn load_json<T: DeserializeOwned>(&self, text: &str) -> Result<(T, u32), SaveError> {
        let value: Value = serde_json::from_str(text).map_err(|e| SaveError::Corrupt(e.to_string()))?;
        if value.is_null() {
            return Err(SaveError::Corrupt("empty save".to_string()));
        }
        let source_version = Self::checked_version_of(&value)?;
        let migrated = self.migrate_value(&value)?;
        let body = migrated.get("data").cloned().unwrap_or(Value::Null);
        let data: T = serde_json::from_value(body).map_err(|e| SaveError::Format(e.to_string()))?;
        Ok((data, source_version))
    }

    /// Wrap data in a versioned envelope for writing.
    pub fn save_json<T: Serialize>(&self, data: &T) -> Result<String, SaveError> {
        let value = serde_json::to_value(data).map_err(|e| SaveError::Format(e.to_string()))?;
        let envelope = serde_json::json!({
            "version": self.target,
            "data": value,
        });
        serde_json::to_string_pretty(&envelope).map_err(|e| SaveError::Format(e.to_string()))
    }

    /// Migrate save JSON text and return the upgraded JSON text.
    /// The input text is not changed. A newer or corrupt save returns an error.
    pub fn migrate_text(&self, text: &str) -> Result<String, SaveError> {
        let value: Value = serde_json::from_str(text).map_err(|e| SaveError::Corrupt(e.to_string()))?;
        if value.is_null() {
            return Err(SaveError::Corrupt("empty save".to_string()));
        }
        Self::checked_version_of(&value)?;
        let migrated = self.migrate_value(&value)?;
        serde_json::to_string_pretty(&migrated).map_err(|e| SaveError::Format(e.to_string()))
    }

    /// Load a save file, migrate it and write it back when its version is old.
    ///
    /// The old file is kept as `<name>.bak` by the atomic write. A corrupt or
    /// newer save is never written back: the file is left exactly as it was.
    /// If the main file is missing or unreadable but the backup is good, the
    /// main file is repaired from the backup.
    pub fn upgrade_file(&self, path: &Path) -> Result<UpgradeOutcome, UpgradeError> {
        let (bytes, used_backup) = save_io::read_save_with_backup(path)
            .map_err(|e| UpgradeError::Io(e.to_string()))?;
        let text = String::from_utf8(bytes).map_err(|e| {
            UpgradeError::Save(SaveError::Corrupt(format!("save is not UTF-8 text: {e}")))
        })?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|e| UpgradeError::Save(SaveError::Corrupt(e.to_string())))?;
        if value.is_null() {
            return Err(UpgradeError::Save(SaveError::Corrupt(
                "empty save".to_string(),
            )));
        }
        let from = Self::checked_version_of(&value).map_err(UpgradeError::Save)?;
        let migrated = self
            .migrate_value(&value)
            .map_err(UpgradeError::Save)?;
        let migrated_text = serde_json::to_string_pretty(&migrated)
            .map_err(|e| UpgradeError::Save(SaveError::Format(e.to_string())))?;
        if !used_backup && from == self.target {
            return Ok(UpgradeOutcome::Unchanged);
        }
        save_io::write_save_atomic(path, migrated_text.as_bytes(), !used_backup)
            .map_err(|e| UpgradeError::Io(e.to_string()))?;
        if used_backup {
            Ok(UpgradeOutcome::RepairedFromBackup { to: self.target })
        } else {
            Ok(UpgradeOutcome::Migrated {
                from,
                to: self.target,
            })
        }
    }
}

/// What [`SaveMigrator::recover_file`] did to a save file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecoveryOutcome {
    /// The main file was valid and current; nothing was written.
    Current,
    /// The main file was old and was migrated and written back.
    Migrated { from: u32, to: u32 },
    /// The main file was corrupt or missing and was rebuilt from a rotated
    /// backup. `slot` is the backup slot used (1 is `.bak`).
    RecoveredFromBackup {
        slot: usize,
        source: PathBuf,
        log_line: String,
    },
}

impl SaveMigrator {
    /// Load a save through the rotating backups and repair the main file when
    /// it is corrupt or missing.
    ///
    /// The main file is checked first, then `.bak`, `.bak.1` ... up to
    /// [`save_io::MAX_ROTATED_SAVES`]. A valid save is migrated if it is old.
    /// When the main file was bad, the repaired file is written without
    /// touching the good backups, so broken data never replaces a good one.
    pub fn recover_file(&self, path: &Path) -> Result<RecoveryOutcome, UpgradeError> {
        let validate = |bytes: &[u8]| -> bool {
            let Ok(text) = std::str::from_utf8(bytes) else {
                return false;
            };
            let Ok(value) = serde_json::from_str::<Value>(text) else {
                return false;
            };
            !value.is_null() && Self::checked_version_of(&value).is_ok()
        };
        let (bytes, slot) = save_io::read_save_validated(path, validate)
            .map_err(|error| UpgradeError::Io(error.to_string()))?;
        let text = String::from_utf8(bytes).map_err(|error| {
            UpgradeError::Save(SaveError::Corrupt(format!(
                "save is not UTF-8 text: {error}"
            )))
        })?;
        let value: Value = serde_json::from_str(&text)
            .map_err(|error| UpgradeError::Save(SaveError::Corrupt(error.to_string())))?;
        let from = Self::checked_version_of(&value).map_err(UpgradeError::Save)?;
        let migrated = self.migrate_value(&value).map_err(UpgradeError::Save)?;
        let migrated_text = serde_json::to_string_pretty(&migrated)
            .map_err(|error| UpgradeError::Save(SaveError::Format(error.to_string())))?;
        if slot == 0 {
            if from == self.target {
                return Ok(RecoveryOutcome::Current);
            }
            save_io::write_save_atomic(path, migrated_text.as_bytes(), true)
                .map_err(|error| UpgradeError::Io(error.to_string()))?;
            return Ok(RecoveryOutcome::Migrated {
                from,
                to: self.target,
            });
        }
        // Repair from a backup: do not overwrite the good backup with the
        // broken main file.
        save_io::write_save_atomic(path, migrated_text.as_bytes(), false)
            .map_err(|error| UpgradeError::Io(error.to_string()))?;
        let source = save_io::rotated_backup_path(path, slot - 1);
        let log_line = format!(
            "save recovered from backup: {} -> {} (slot {}, migrated from version {} to {})",
            source.display(),
            path.display(),
            slot,
            from,
            self.target
        );
        Ok(RecoveryOutcome::RecoveredFromBackup {
            slot,
            source,
            log_line,
        })
    }
}

/// What [`SaveMigrator::upgrade_file`] did to a save file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpgradeOutcome {
    /// The save was already at the current version and nothing was written.
    Unchanged,
    /// The save was migrated and written back with a backup of the old file.
    Migrated { from: u32, to: u32 },
    /// The main file was missing or unreadable and was rebuilt from backup.
    RepairedFromBackup { to: u32 },
}

/// Why [`SaveMigrator::upgrade_file`] did not finish.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpgradeError {
    Io(String),
    Save(SaveError),
}

impl std::fmt::Display for UpgradeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(message) => write!(f, "save file error: {message}"),
            Self::Save(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for UpgradeError {}

fn v1_to_v2(data: &mut Value) -> Result<(), String> {
    let Some(obj) = data.as_object_mut() else {
        return Err("save data is not an object".to_string());
    };
    obj.entry("schema").or_insert_with(|| Value::String("amalgam".to_string()));
    Ok(())
}

fn v2_to_v3(data: &mut Value) -> Result<(), String> {
    let Some(obj) = data.as_object_mut() else {
        return Err("save data is not an object".to_string());
    };
    if let Some(gold) = obj.remove("gold") {
        obj.entry("coins").or_insert(gold);
    }
    Ok(())
}

fn v3_to_v4(data: &mut Value) -> Result<(), String> {
    let Some(obj) = data.as_object_mut() else {
        return Err("save data is not an object".to_string());
    };
    obj.entry("content_revision").or_insert(Value::from(0));
    Ok(())
}

/// Simple current save format used by tests and tools.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveData {
    pub player_name: String,
    pub schema: String,
    pub coins: u32,
    #[serde(default)]
    pub blocks_placed: u64,
    #[serde(default)]
    pub content_revision: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_save_round_trips_with_version() {
        let migrator = SaveMigrator::amalgam();
        let data = SaveData {
            player_name: "Tester".into(),
            schema: "amalgam".into(),
            coins: 42,
            blocks_placed: 7,
            content_revision: 0,
        };
        let text = migrator.save_json(&data).unwrap();
        let raw: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(raw["version"], CURRENT_SAVE_VERSION);
        let (loaded, source) = migrator.load_json::<SaveData>(&text).unwrap();
        assert_eq!(loaded, data);
        assert_eq!(source, CURRENT_SAVE_VERSION);
    }

    #[test]
    fn unversioned_old_save_is_migrated() {
        let migrator = SaveMigrator::amalgam();
        // Version 1 save: no version field, no schema, uses gold.
        let old = r#"{ "player_name": "Old", "gold": 15 }"#;
        let (loaded, source) = migrator.load_json::<SaveData>(old).unwrap();
        assert_eq!(source, 1);
        assert_eq!(loaded.player_name, "Old");
        assert_eq!(loaded.schema, "amalgam");
        assert_eq!(loaded.coins, 15);
        assert_eq!(loaded.blocks_placed, 0);
    }

    #[test]
    fn version_two_save_migrates_to_current() {
        let migrator = SaveMigrator::amalgam();
        let v2 = r#"{ "version": 2, "data": { "player_name": "V2", "schema": "amalgam", "gold": 9 } }"#;
        let (loaded, source) = migrator.load_json::<SaveData>(v2).unwrap();
        assert_eq!(source, 2);
        assert_eq!(loaded.coins, 9);
    }

    #[test]
    fn mapping_is_written_directly_into_target_field() {
        // A save that already has coins keeps them over gold.
        let migrator = SaveMigrator::amalgam();
        let v2 = r#"{ "version": 2, "data": { "player_name": "K", "schema": "amalgam", "gold": 1, "coins": 99 } }"#;
        let (loaded, _) = migrator.load_json::<SaveData>(v2).unwrap();
        assert_eq!(loaded.coins, 99);
    }

    #[test]
    fn newer_save_is_refused_not_corrupted() {
        let migrator = SaveMigrator::amalgam();
        let newer = format!(
            r#"{{ "version": {}, "data": {{ "player_name": "Future" }} }}"#,
            CURRENT_SAVE_VERSION + 5
        );
        let err = migrator.load_json::<SaveData>(&newer).unwrap_err();
        assert!(matches!(err, SaveError::TooNew { .. }), "err: {err}");
    }

    #[test]
    fn corrupt_save_gives_clear_error() {
        let migrator = SaveMigrator::amalgam();
        let err = migrator.load_json::<SaveData>("{ not json").unwrap_err();
        assert!(matches!(err, SaveError::Corrupt(_)));
        let err = migrator.load_json::<SaveData>("null").unwrap_err();
        assert!(matches!(err, SaveError::Corrupt(_)));
        let err = migrator
            .load_json::<SaveData>(r#"{ "version": 3, "data": { "player_name": 5 } }"#)
            .unwrap_err();
        assert!(matches!(err, SaveError::Format(_)));
    }

    #[test]
    fn missing_migration_step_is_reported() {
        let migrator = SaveMigrator::new(5);
        let save = serde_json::json!({ "version": 1, "data": {} });
        let err = migrator.migrate_value(&save).unwrap_err();
        assert_eq!(err, SaveError::MissingMigration { from: 1 });
    }

    #[test]
    fn failed_migration_leaves_original_value_untouched() {
        let mut migrator = SaveMigrator::new(2);
        migrator.add(Migration {
            from: 1,
            to: 2,
            name: "always fails",
            apply: |_| Err("boom".into()),
        });
        let original = serde_json::json!({ "version": 1, "data": { "keep": true } });
        let before = original.clone();
        let err = migrator.migrate_value(&original).unwrap_err();
        assert!(matches!(err, SaveError::MigrationFailed { from: 1, .. }));
        assert_eq!(original, before);
    }

    #[test]
    fn migration_runs_on_a_copy() {
        // A failing custom migration must not change the passed value.
        let migrator = SaveMigrator::new(3);
        let save = serde_json::json!({ "version": 1, "data": { "player_name": "A" } });
        let before = save.clone();
        let _ = migrator.migrate_value(&save);
        assert_eq!(save, before);
    }

    #[test]
    fn version_one_migrates_through_the_whole_chain() {
        let migrator = SaveMigrator::amalgam();
        let old = r#"{ "player_name": "Old", "gold": 15 }"#;
        let (loaded, source) = migrator.load_json::<SaveData>(old).unwrap();
        assert_eq!(source, 1);
        assert_eq!(loaded.coins, 15);
        assert_eq!(loaded.schema, "amalgam");
        assert_eq!(loaded.content_revision, 0);
    }

    #[test]
    fn version_three_gets_content_revision_default() {
        let migrator = SaveMigrator::amalgam();
        let v3 = r#"{ "version": 3, "data": { "player_name": "V3", "schema": "amalgam", "coins": 3, "content_revision": 9 } }"#;
        let (loaded, source) = migrator.load_json::<SaveData>(v3).unwrap();
        assert_eq!(source, 3);
        assert_eq!(loaded.content_revision, 9, "existing value must be kept");
        let v3_plain = r#"{ "version": 3, "data": { "player_name": "V3", "schema": "amalgam", "coins": 3 } }"#;
        let (loaded, _) = migrator.load_json::<SaveData>(v3_plain).unwrap();
        assert_eq!(loaded.content_revision, 0);
    }

    #[test]
    fn migrate_text_upgrades_without_changing_input() {
        let migrator = SaveMigrator::amalgam();
        let old = r#"{ "player_name": "T", "gold": 4 }"#;
        let text = migrator.migrate_text(old).unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["version"], CURRENT_SAVE_VERSION);
        assert_eq!(value["data"]["coins"], 4);
        assert_eq!(value["data"]["schema"], "amalgam");
        assert!(migrator.migrate_text("{ bad").is_err());
    }

    fn temp_save(name: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("amalgam_save_version_{name}_{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("player.json")
    }

    #[test]
    fn upgrade_file_migrates_and_keeps_backup() {
        let migrator = SaveMigrator::amalgam();
        let path = temp_save("migrate");
        let old = r#"{ "version": 2, "data": { "player_name": "U", "schema": "amalgam", "gold": 7 } }"#;
        std::fs::write(&path, old).unwrap();
        let outcome = migrator.upgrade_file(&path).unwrap();
        assert_eq!(
            outcome,
            UpgradeOutcome::Migrated {
                from: 2,
                to: CURRENT_SAVE_VERSION
            }
        );
        let (loaded, _) = migrator
            .load_json::<SaveData>(&std::fs::read_to_string(&path).unwrap())
            .unwrap();
        assert_eq!(loaded.coins, 7);
        let backup = save_io::backup_path(&path);
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), old);
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn upgrade_file_leaves_current_and_newer_saves_alone() {
        let migrator = SaveMigrator::amalgam();
        let path = temp_save("current");
        let data = SaveData {
            player_name: "Now".into(),
            schema: "amalgam".into(),
            coins: 1,
            blocks_placed: 0,
            content_revision: 2,
        };
        let text = migrator.save_json(&data).unwrap();
        std::fs::write(&path, &text).unwrap();
        assert_eq!(migrator.upgrade_file(&path).unwrap(), UpgradeOutcome::Unchanged);
        assert!(!save_io::backup_path(&path).exists());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);

        let newer = format!(
            r#"{{ "version": {}, "data": {{ "player_name": "Future" }} }}"#,
            CURRENT_SAVE_VERSION + 9
        );
        std::fs::write(&path, &newer).unwrap();
        let err = migrator.upgrade_file(&path).unwrap_err();
        assert!(matches!(err, UpgradeError::Save(SaveError::TooNew { .. })));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), newer);
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn upgrade_file_refuses_corrupt_save_without_writing() {
        let migrator = SaveMigrator::amalgam();
        let path = temp_save("corrupt");
        std::fs::write(&path, "{ broken").unwrap();
        let err = migrator.upgrade_file(&path).unwrap_err();
        assert!(matches!(err, UpgradeError::Save(SaveError::Corrupt(_))));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ broken");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn upgrade_file_repairs_missing_main_from_backup() {
        let migrator = SaveMigrator::amalgam();
        let path = temp_save("repair");
        let old = r#"{ "player_name": "B", "gold": 3 }"#;
        std::fs::write(save_io::backup_path(&path), old).unwrap();
        let outcome = migrator.upgrade_file(&path).unwrap();
        assert_eq!(
            outcome,
            UpgradeOutcome::RepairedFromBackup {
                to: CURRENT_SAVE_VERSION
            }
        );
        let (loaded, _) = migrator
            .load_json::<SaveData>(&std::fs::read_to_string(&path).unwrap())
            .unwrap();
        assert_eq!(loaded.coins, 3);
        // The backup stays as it was.
        assert_eq!(
            std::fs::read_to_string(save_io::backup_path(&path)).unwrap(),
            old
        );
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn failed_step_error_names_the_step() {
        let mut migrator = SaveMigrator::new(2);
        migrator.add(Migration {
            from: 1,
            to: 2,
            name: "broken step",
            apply: |_| Err("nope".into()),
        });
        let save = serde_json::json!({ "version": 1, "data": {} });
        let err = migrator.migrate_value(&save).unwrap_err().to_string();
        assert!(err.contains("nope"), "{err}");
        assert!(err.contains("version 1"), "{err}");
    }

    #[test]
    fn truncated_save_file_is_refused_and_left_untouched() {
        let migrator = SaveMigrator::amalgam();
        let path = temp_save("truncated");
        // A save cut off in the middle of the data object.
        let truncated = r#"{ "version": 3, "data": { "player_name": "Cut"#;
        std::fs::write(&path, truncated).unwrap();
        let err = migrator.upgrade_file(&path).unwrap_err();
        assert!(matches!(err, UpgradeError::Save(SaveError::Corrupt(_))), "{err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), truncated);
        assert!(!save_io::backup_path(&path).exists());
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn truncated_save_with_good_backup_is_repaired_not_replaced_by_broken_data() {
        let migrator = SaveMigrator::amalgam();
        let path = temp_save("truncated_backup");
        let good = r#"{ "version": 3, "data": { "player_name": "Good", "schema": "amalgam", "coins": 11 } }"#;
        std::fs::write(save_io::backup_path(&path), good).unwrap();
        std::fs::write(&path, "{ \"version\": 3, \"data\": {").unwrap();
        // A truncated main file is corrupt; this call must not write anything.
        let err = migrator.upgrade_file(&path).unwrap_err();
        assert!(matches!(err, UpgradeError::Save(SaveError::Corrupt(_))), "{err}");
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "{ \"version\": 3, \"data\": {"
        );
        // Removing the broken main file lets the good backup be restored.
        std::fs::remove_file(&path).unwrap();
        let outcome = migrator.upgrade_file(&path).unwrap();
        assert!(matches!(outcome, UpgradeOutcome::RepairedFromBackup { .. }));
        let (loaded, source) = migrator
            .load_json::<SaveData>(&std::fs::read_to_string(&path).unwrap())
            .unwrap();
        // The repaired file was migrated from version 3 up to the current one.
        assert_eq!(source, CURRENT_SAVE_VERSION);
        assert_eq!(loaded.player_name, "Good");
        assert_eq!(loaded.coins, 11);
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn broken_save_never_overwrites_the_backup() {
        let migrator = SaveMigrator::amalgam();
        let path = temp_save("broken_backup");
        let good = r#"{ "player_name": "Keep", "gold": 2 }"#;
        let backup = save_io::backup_path(&path);
        std::fs::write(&backup, good).unwrap();
        // Current main file is corrupt; upgrade_file must not write the backup
        // over it or replace the backup with broken data.
        std::fs::write(&path, "not json at all").unwrap();
        assert!(migrator.upgrade_file(&path).is_err());
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), good);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not json at all");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn truncated_save_recovers_from_the_previous_rotating_save() {
        let migrator = SaveMigrator::amalgam();
        let path = temp_save("rotating_recover");
        let save = |name: &str, coins: u32| SaveData {
            player_name: name.into(),
            schema: "amalgam".into(),
            coins,
            blocks_placed: 0,
            content_revision: 0,
        };
        let older = migrator.save_json(&save("Older", 11)).unwrap();
        let good = migrator.save_json(&save("Good", 22)).unwrap();
        let newest = migrator.save_json(&save("Newest", 33)).unwrap();
        save_io::write_save_rotating(&path, older.as_bytes()).unwrap();
        save_io::write_save_rotating(&path, good.as_bytes()).unwrap();
        let outcome = save_io::write_save_rotating(&path, newest.as_bytes()).unwrap();
        assert!(outcome.log_line.unwrap().contains("save backup written:"));

        // Cut the newest save in half, as a bad shutdown can do.
        let cut = &newest.as_bytes()[..newest.len() / 2];
        std::fs::write(&path, cut).unwrap();

        let recovery = migrator.recover_file(&path).unwrap();
        let slot = match &recovery {
            RecoveryOutcome::RecoveredFromBackup { slot, log_line, .. } => {
                assert!(log_line.contains("save recovered from backup:"), "{log_line}");
                assert_eq!(slot, &1);
                *slot
            }
            other => panic!("expected recovery from backup, got {other:?}"),
        };
        assert_eq!(slot, 1);
        let repaired = std::fs::read_to_string(&path).unwrap();
        let (loaded, source) = migrator.load_json::<SaveData>(&repaired).unwrap();
        assert_eq!(source, CURRENT_SAVE_VERSION);
        assert_eq!(loaded.player_name, "Good");
        assert_eq!(loaded.coins, 22);
        // The good backup was not replaced by the broken data.
        assert_eq!(
            std::fs::read_to_string(save_io::backup_path(&path)).unwrap(),
            good
        );
        // A second recovery now sees a valid main file and changes nothing.
        assert_eq!(migrator.recover_file(&path).unwrap(), RecoveryOutcome::Current);
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn recovery_with_no_good_backup_leaves_files_alone() {
        let migrator = SaveMigrator::amalgam();
        let path = temp_save("no_good_backup");
        std::fs::write(&path, "{ cut off").unwrap();
        let err = migrator.recover_file(&path).unwrap_err();
        assert!(matches!(err, UpgradeError::Io(_)), "{err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ cut off");
        assert!(!save_io::backup_path(&path).exists());
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn corrupt_version_header_is_refused_not_treated_as_version_one() {
        let migrator = SaveMigrator::amalgam();
        for header in [r#""three""#, "-1", "0", "null", "1.5", "[]"] {
            let text = format!(
                r#"{{ "version": {header}, "data": {{ "player_name": "Bad", "schema": "amalgam", "coins": 4 }} }}"#
            );
            let err = migrator.load_json::<SaveData>(&text).unwrap_err();
            assert!(matches!(err, SaveError::Corrupt(_)), "header {header}: {err}");
            assert!(migrator.migrate_text(&text).is_err(), "header {header}");
            let path = temp_save(&format!("bad_header_{}", header.len()));
            std::fs::write(&path, &text).unwrap();
            let err = migrator.upgrade_file(&path).unwrap_err();
            assert!(
                matches!(err, UpgradeError::Save(SaveError::Corrupt(_))),
                "header {header}: {err}"
            );
            // The file is left exactly as it was and no backup is made.
            assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
            assert!(!save_io::backup_path(&path).exists());
            std::fs::remove_dir_all(path.parent().unwrap()).ok();
        }
    }

    #[test]
    fn missing_save_and_missing_backup_returns_error_and_creates_nothing() {
        let migrator = SaveMigrator::amalgam();
        let path = temp_save("missing_both");
        let err = migrator.upgrade_file(&path).unwrap_err();
        assert!(matches!(err, UpgradeError::Io(_)), "{err}");
        assert!(err.to_string().contains("could not read save"), "{err}");
        assert!(!path.exists(), "no new save file may be created");
        assert!(!save_io::backup_path(&path).exists());
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn versions_one_to_three_upgrade_files_to_version_four() {
        let migrator = SaveMigrator::amalgam();
        let cases = [
            (1, r#"{ "player_name": "V1", "gold": 5 }"#),
            (
                2,
                r#"{ "version": 2, "data": { "player_name": "V2", "schema": "amalgam", "gold": 6 } }"#,
            ),
            (
                3,
                r#"{ "version": 3, "data": { "player_name": "V3", "schema": "amalgam", "coins": 7, "content_revision": 2 } }"#,
            ),
        ];
        for (from, text) in cases {
            let path = temp_save(&format!("upgrade_v{from}"));
            std::fs::write(&path, text).unwrap();
            let outcome = migrator.upgrade_file(&path).unwrap();
            assert_eq!(
                outcome,
                UpgradeOutcome::Migrated {
                    from,
                    to: CURRENT_SAVE_VERSION
                }
            );
            // The backup keeps the old text exactly.
            assert_eq!(
                std::fs::read_to_string(save_io::backup_path(&path)).unwrap(),
                text
            );
            let upgraded = std::fs::read_to_string(&path).unwrap();
            let value: Value = serde_json::from_str(&upgraded).unwrap();
            assert_eq!(value["version"], CURRENT_SAVE_VERSION);
            let (loaded, source) = migrator.load_json::<SaveData>(&upgraded).unwrap();
            assert_eq!(source, CURRENT_SAVE_VERSION);
            assert_eq!(loaded.schema, "amalgam");
            assert!(loaded.coins >= 5, "coins lost: {loaded:?}");
            assert!(!loaded.player_name.is_empty());
            std::fs::remove_dir_all(path.parent().unwrap()).ok();
        }
    }
}
