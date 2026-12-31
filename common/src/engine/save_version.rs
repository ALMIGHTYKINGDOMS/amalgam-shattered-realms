//! Save format version number and safe migration of old saves.
//!
//! Saves are stored as JSON with a version field:
//! `{ "version": 3, "data": { ... } }`.
//! Older saves that have no version field are treated as version 1. Migrations
//! run one step at a time. A save from a newer version than this build is not
//! loaded or overwritten: the caller gets a clear error.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Current version of the save format.
pub const CURRENT_SAVE_VERSION: u32 = 3;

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
        let source_version = Self::version_of(&value);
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
}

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

/// Simple current save format used by tests and tools.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveData {
    pub player_name: String,
    pub schema: String,
    pub coins: u32,
    #[serde(default)]
    pub blocks_placed: u64,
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
}
