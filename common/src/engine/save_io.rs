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

/// Number of previous saves kept by rotating saves: `.bak`, `.bak.1` ...
pub const MAX_ROTATED_SAVES: usize = 5;

/// Path of rotated backup slot `slot` (0 is the normal `.bak`, 1 is `.bak.1`,
/// and so on).
pub fn rotated_backup_path(path: &Path, slot: usize) -> PathBuf {
    if slot == 0 {
        return backup_path(path);
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".bak.{slot}"));
    path.with_file_name(name)
}

/// What a rotating save did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RotatingSaveOutcome {
    /// Backup file written with the previous save, if there was one.
    pub backup: Option<PathBuf>,
    /// Plain log line for the backup write, ready for a log.
    pub log_line: Option<String>,
}

/// Plain log line for one written backup.
pub fn backup_log_line(path: &Path, backup: &Path, keep: usize) -> String {
    format!(
        "save backup written: {} -> {} (keeping last {keep} saves)",
        path.display(),
        backup.display()
    )
}

/// Shift the rotated backups up by one and drop the oldest, so that
/// `.bak` stays free for the previous main file. Keeps `slots` previous saves.
pub fn rotate_backups(path: &Path, slots: usize) -> io::Result<()> {
    let slots = slots.max(1);
    let oldest = rotated_backup_path(path, slots - 1);
    if oldest.exists() {
        fs::remove_file(&oldest)?;
    }
    for slot in (1..slots).rev() {
        let from = rotated_backup_path(path, slot - 1);
        let to = rotated_backup_path(path, slot);
        if from.exists() {
            fs::rename(&from, &to)?;
        }
    }
    Ok(())
}

/// Write a save and rotate the previous saves, keeping the last
/// [`MAX_ROTATED_SAVES`] versions: the main file is the newest, then `.bak`,
/// `.bak.1` ... `.bak.4`. Returns the new backup path and a log line when a
/// previous save was kept.
pub fn write_save_rotating(path: &Path, bytes: &[u8]) -> io::Result<RotatingSaveOutcome> {
    rotate_backups(path, MAX_ROTATED_SAVES)?;
    let had_previous = path.exists();
    write_save_atomic(path, bytes, true)?;
    if had_previous {
        let backup = backup_path(path);
        let log_line = backup_log_line(path, &backup, MAX_ROTATED_SAVES);
        Ok(RotatingSaveOutcome {
            backup: Some(backup),
            log_line: Some(log_line),
        })
    } else {
        Ok(RotatingSaveOutcome {
            backup: None,
            log_line: None,
        })
    }
}

/// Read the newest valid save: the main file first, then the rotated backups
/// `.bak`, `.bak.1` ... The `validate` closure returns true when the bytes are
/// a usable save. Returns the bytes and the slot used (0 is the main file).
pub fn read_save_validated(
    path: &Path,
    validate: impl Fn(&[u8]) -> bool,
) -> io::Result<(Vec<u8>, usize)> {
    let mut last_error: Option<io::Error> = None;
    for slot in 0..MAX_ROTATED_SAVES {
        let candidate = if slot == 0 {
            path.to_path_buf()
        } else {
            rotated_backup_path(path, slot - 1)
        };
        match fs::read(&candidate) {
            Ok(bytes) if validate(&bytes) => return Ok((bytes, slot)),
            Ok(_) => {
                last_error = Some(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("save {} is not valid", candidate.display()),
                ));
            }
            Err(error) => {
                last_error = Some(io::Error::new(
                    error.kind(),
                    format!("could not read save {}: {error}", candidate.display()),
                ));
            }
        }
    }
    Err(last_error.unwrap_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("no valid save or backup found for {}", path.display()),
        )
    }))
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
    fn rotating_saves_keep_the_last_five() {
        let dir = test_dir("rotating");
        let path = dir.join("player.json");
        let first = write_save_rotating(&path, b"save 1").unwrap();
        assert!(first.backup.is_none());
        assert!(first.log_line.is_none());
        let mut last = None;
        for index in 2..=8u32 {
            last = Some(write_save_rotating(&path, format!("save {index}").as_bytes()).unwrap());
        }
        let last = last.unwrap();
        let backup = last.backup.expect("backup written");
        assert_eq!(backup, backup_path(&path));
        let line = last.log_line.expect("log line");
        assert!(line.starts_with("save backup written:"), "{line}");
        assert!(line.contains("keeping last 5 saves"), "{line}");
        assert_eq!(read_save(&path).unwrap(), b"save 8");
        assert_eq!(read_save(&rotated_backup_path(&path, 0)).unwrap(), b"save 7");
        assert_eq!(read_save(&rotated_backup_path(&path, 1)).unwrap(), b"save 6");
        assert_eq!(read_save(&rotated_backup_path(&path, 2)).unwrap(), b"save 5");
        assert_eq!(read_save(&rotated_backup_path(&path, 3)).unwrap(), b"save 4");
        // Sixth backup is not kept: the last 5 previous saves stay.
        assert_eq!(read_save(&rotated_backup_path(&path, 4)).unwrap(), b"save 3");
        assert!(!path.with_file_name("player.json.bak.5").exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn validated_read_falls_back_to_the_last_good_backup() {
        let dir = test_dir("validated");
        let path = dir.join("player.json");
        write_save_rotating(&path, b"one").unwrap();
        write_save_rotating(&path, b"two").unwrap();
        write_save_rotating(&path, b"three").unwrap();
        // Cut the main file in half.
        fs::write(&path, b"thr").unwrap();
        let validate = |bytes: &[u8]| bytes == b"one" || bytes == b"two" || bytes == b"three";
        let (bytes, slot) = read_save_validated(&path, validate).unwrap();
        assert_eq!(bytes, b"two");
        assert_eq!(slot, 1, "the .bak slot holds the previous save");
        // Every file bad: a clear error and nothing is changed.
        fs::write(&path, b"").unwrap();
        for slot in 0..MAX_ROTATED_SAVES {
            fs::write(rotated_backup_path(&path, slot), b"").unwrap();
        }
        let err = read_save_validated(&path, validate).unwrap_err();
        assert!(err.to_string().contains("could not read save") || err.to_string().contains("not valid"), "{err}");
        assert_eq!(read_save(&path).unwrap(), b"");
        fs::remove_dir_all(&dir).ok();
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
