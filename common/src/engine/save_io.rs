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

/// Read a save file. When the main file is missing or unreadable, read the
/// backup copy instead. Returns the bytes and `true` when the backup was used.
pub fn read_save_with_backup(path: &Path) -> io::Result<(Vec<u8>, bool)> {
    match fs::read(path) {
        Ok(bytes) => Ok((bytes, false)),
        Err(main_error) => {
            let backup = backup_path(path);
            match fs::read(&backup) {
                Ok(bytes) => Ok((bytes, true)),
                Err(backup_error) => Err(io::Error::new(
                    main_error.kind(),
                    format!(
                        "could not read save {} ({main_error}) and could not read backup {} ({backup_error})",
                        path.display(),
                        backup.display()
                    ),
                )),
            }
        }
    }
}

/// Copy the backup file back over the save through the atomic write path.
pub fn restore_backup(path: &Path) -> io::Result<()> {
    let backup = backup_path(path);
    let bytes = read_save(&backup).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("could not restore backup for {}: {error}", path.display()),
        )
    })?;
    write_save_atomic(path, &bytes, false)
}

/// True when `folder` is a directory that can accept a new file right now.
/// Checks this by creating and removing a small probe file, so a missing
/// folder, a read-only folder or a full disk is reported before any real save
/// file is touched.
pub fn folder_writable(folder: &Path) -> bool {
    if !folder.is_dir() {
        return false;
    }
    let probe = folder.join(format!(".save_probe_{}", std::process::id()));
    match File::create(&probe).and_then(|mut file| {
        file.write_all(b"probe")?;
        file.sync_all()
    }) {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => {
            let _ = fs::remove_file(&probe);
            false
        }
    }
}

/// Write a save only when its size is at most `max_bytes`.
/// The existing save is left unchanged when the limit is hit.
pub fn write_save_checked(
    path: &Path,
    bytes: &[u8],
    keep_backup: bool,
    max_bytes: usize,
) -> io::Result<()> {
    if bytes.len() > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "save {} is {} bytes, over the limit of {max_bytes} bytes; existing file left unchanged",
                path.display(),
                bytes.len()
            ),
        ));
    }
    write_save_atomic(path, bytes, keep_backup)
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
    fn folder_writable_checks_a_real_directory() {
        let dir = test_dir("writable");
        assert!(folder_writable(&dir));
        // The probe file is removed again.
        let probes = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(".save_probe_"))
            .count();
        assert_eq!(probes, 0);
        let missing = dir.join("missing");
        assert!(!folder_writable(&missing));
        let file = dir.join("file.txt");
        fs::write(&file, b"x").unwrap();
        assert!(!folder_writable(&file));
        assert_eq!(fs::read(&file).unwrap(), b"x");
        fs::remove_dir_all(&dir).ok();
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
    fn backup_is_used_when_main_file_is_missing() {
        let dir = test_dir("fallback");
        let path = dir.join("world.ron");
        write_save_atomic(&path, b"first", true).unwrap();
        write_save_atomic(&path, b"second", true).unwrap();
        fs::remove_file(&path).unwrap();
        let (bytes, used_backup) = read_save_with_backup(&path).unwrap();
        assert!(used_backup);
        assert_eq!(bytes, b"first");
        // Restore puts the backup back as the main save.
        restore_backup(&path).unwrap();
        let (bytes, used_backup) = read_save_with_backup(&path).unwrap();
        assert!(!used_backup);
        assert_eq!(bytes, b"first");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn backup_error_names_both_files() {
        let dir = test_dir("nobackup");
        let path = dir.join("gone.ron");
        let error = read_save_with_backup(&path).unwrap_err().to_string();
        assert!(error.contains("gone.ron"), "{error}");
        assert!(error.contains("gone.ron.bak"), "{error}");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn checked_write_refuses_oversized_save() {
        let dir = test_dir("checked");
        let path = dir.join("world.ron");
        write_save_checked(&path, b"ok", true, 8).unwrap();
        let err = write_save_checked(&path, b"this is too long", true, 8).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert!(err.to_string().contains("over the limit"), "{err}");
        assert_eq!(read_save(&path).unwrap(), b"ok");
        assert!(!backup_path(&path).exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn backup_is_used_when_main_file_is_unreadable_as_dir() {
        let dir = test_dir("fallback_dir");
        let path = dir.join("world.ron");
        write_save_atomic(&path, b"saved", true).unwrap();
        write_save_atomic(&path, b"saved2", true).unwrap();
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        let (bytes, used_backup) = read_save_with_backup(&path).unwrap();
        assert!(used_backup);
        assert_eq!(bytes, b"saved");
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
