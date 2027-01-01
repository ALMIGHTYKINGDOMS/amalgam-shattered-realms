//! Safe save file writes: temp file, fsync, atomic rename and a backup of the
//! last good save.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Path of the backup copy of `path`, e.g. `world.ron.bak`.
pub fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".bak");
    path.with_file_name(name)
}

/// Path of the temporary file used during an atomic write.
pub fn temp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

/// Write `bytes` to `path` through a temporary file and rename.
///
/// If `keep_backup` is true and `path` already exists, the previous file is
/// copied to [`backup_path`] before the new file replaces it. An error message
/// names the path that failed so a failed save is easy to diagnose.
pub fn write_save_atomic(path: &Path, bytes: &[u8], keep_backup: bool) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!(
                    "could not create save directory {}: {error}",
                    parent.display()
                ),
            )
        })?;
    }
    if keep_backup && path.exists() {
        let backup = backup_path(path);
        fs::copy(path, &backup).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!(
                    "could not write backup of save {} to {}: {error}",
                    path.display(),
                    backup.display()
                ),
            )
        })?;
    }
    let tmp = temp_path(path);
    {
        let mut file = File::create(&tmp).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("could not create temp save file {}: {error}", tmp.display()),
            )
        })?;
        file.write_all(bytes).map_err(|error| {
            let _ = fs::remove_file(&tmp);
            io::Error::new(
                error.kind(),
                format!("could not write save data to {}: {error}", tmp.display()),
            )
        })?;
        file.sync_all().map_err(|error| {
            let _ = fs::remove_file(&tmp);
            io::Error::new(
                error.kind(),
                format!("could not flush save data to {}: {error}", tmp.display()),
            )
        })?;
    }
    if let Err(error) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(io::Error::new(
            error.kind(),
            format!(
                "could not replace save {} with temp file {}: {error}",
                path.display(),
                tmp.display()
            ),
        ));
    }
    Ok(())
}

/// Read a save file and add the path to any error message.
pub fn read_save(path: &Path) -> io::Result<Vec<u8>> {
    fs::read(path).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("could not read save {}: {error}", path.display()),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn test_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("amalgam_save_io_{name}_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn atomic_write_creates_file_and_no_temp_file() {
        let dir = test_dir("create");
        let path = dir.join("world.ron");
        write_save_atomic(&path, b"first", false).unwrap();
        assert_eq!(read_save(&path).unwrap(), b"first");
        assert!(!temp_path(&path).exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn atomic_write_keeps_backup_of_last_save() {
        let dir = test_dir("backup");
        let path = dir.join("world.ron");
        write_save_atomic(&path, b"version 1", true).unwrap();
        write_save_atomic(&path, b"version 2", true).unwrap();
        assert_eq!(read_save(&path).unwrap(), b"version 2");
        assert_eq!(read_save(&backup_path(&path)).unwrap(), b"version 1");
        assert_eq!(backup_path(&path).file_name().unwrap(), "world.ron.bak");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn read_save_error_names_the_path() {
        let dir = test_dir("missing");
        let path = dir.join("missing.ron");
        let error = read_save(&path).unwrap_err().to_string();
        assert!(error.contains("could not read save"), "{error}");
        assert!(error.contains("missing.ron"), "{error}");
        fs::remove_dir_all(&dir).ok();
    }
}
