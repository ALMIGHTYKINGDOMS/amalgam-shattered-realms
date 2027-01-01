use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};
use tracing::warn;

/// Process-wide override set by platform glue (on Android: the app-private data folder).
static USERDATA_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

/// Set the userdata directory from platform code before `userdata_dir()` is first used.
pub fn set_userdata_dir(path: PathBuf) { let _ = USERDATA_OVERRIDE.set(path); }

const AMALGAM_USERDATA_ENV: &str = "AMALGAM_USERDATA";
const VELOREN_USERDATA_ENV: &str = "VELOREN_USERDATA";

// TODO: consider expanding this to a general install strategy variable that is
// also used for finding assets
// TODO: Ensure there are no NUL (\0) characters in userdata_dir (possible on
// MacOS but not Windows or Linux) as SQLite requires the database path does not
// include this character.
/// Determines the common user data directory used by the Amalgam engine.
///
/// The first specified in this list is used.
///   1. The AMALGAM_USERDATA (or legacy VELOREN_USERDATA) runtime environment variable
///   2. The AMALGAM_USERDATA_STRATEGY (or legacy VELOREN_USERDATA_STRATEGY) compile
///      time environment variable
///   3. The CARGO_WORKSPACE_DIR/userdata compile time environment variable
///      defined in .cargo/config.toml
///
/// # `AMALGAM_USERDATA_STRATEGY` environment variable
///
/// Read during compilation and useful to set when compiling for distribution.
///
/// Available options are:
/// * "system" => system specific project data directory
/// * "executable" => `<executable dir>/userdata`
///
/// On "system", data from the old `veloren` directory is copied into the new
/// `amalgam` directory on first run, so existing saves and settings are kept.
///
/// > **Note:** _case insensitive_
pub fn userdata_dir() -> PathBuf {
    // 1. The AMALGAM_USERDATA runtime environment variable (legacy VELOREN_USERDATA)
    std::env::var_os(AMALGAM_USERDATA_ENV)
        .or_else(|| std::env::var_os(VELOREN_USERDATA_ENV))
        .map(PathBuf::from)
        // 1b. Platform override (Android app-private data folder)
        .or_else(|| USERDATA_OVERRIDE.get().cloned())
        // 2. The AMALGAM_USERDATA_STRATEGY compile time environment variable
        .or_else(|| {
            match option_env!("AMALGAM_USERDATA_STRATEGY")
                .or(option_env!("VELOREN_USERDATA_STRATEGY"))
            {
                // "system" => system specific project data directory
                Some(s) if s.eq_ignore_ascii_case("system") => {
                    let new_dir = system_userdata_dir("amalgam", "amalgam");
                    let old_dir = system_userdata_dir("veloren", "veloren");
                    migrate_legacy_dir(&old_dir, &new_dir);
                    Some(new_dir)
                }
                // "executable" => <executable dir>/userdata
                Some(s) if s.eq_ignore_ascii_case("executable") => {
                    let mut path =
                        std::env::current_exe().expect("Failed to retrieve executable path!");
                    path.pop();
                    path.push("userdata");
                    Some(path)
                }
                Some(s) => {
                    warn!(
                        "Compiled with an invalid AMALGAM_USERDATA_STRATEGY: \"{}\". Valid values are \
                         unset, \"system\", and \"executable\". Falling back to unset case.",
                        s,
                    );
                    None
                }
                _ => None,
            }
        })
        // 3. The CARGO_WORKSPACE_DIR/userdata compile time environment variable defined in
        //    .cargo/config.toml
        .unwrap_or_else(|| {
            let mut path = PathBuf::from(env!("CARGO_WORKSPACE_DIR"));
            let exe_path = std::env::current_exe().expect("Failed to retrieve executable path!");
            // If this path exists
            // and the binary path is prefixed by this path
            // put the userdata folder there
            if path.exists() && exe_path.starts_with(&path) {
                path.push("userdata");
                path
            } else {
                // otherwise warn and fallback to the executable strategy
                let project_path = path;
                let mut path = exe_path;
                path.pop();
                path.push("userdata");
                #[rustfmt::skip]
                warn!(
                    "This binary is outside the project folder where it was compiled ({}) and was \
                     not compiled with AMALGAM_USERDATA_STRATEGY set to \"system\" or \
                     \"executable\". Falling back the to the \"executable\" strategy (the \
                     userdata folder will be placed in the same folder as the executable: {})\n\
                     NOTE: You can manually select a userdata folder (overriding this automatic \
                     selection) by setting the environment variable {} to the desired directory \
                     before running.\n\
                     NOTE: If you have not moved the executable this can occur when using a \
                     custom cargo target-dir that is not inside the project folder.",
                    project_path.display(),
                    path.display(),
                    AMALGAM_USERDATA_ENV,
                );
                path
            }
        })
}

fn system_userdata_dir(organization: &str, application: &str) -> PathBuf {
    directories_next::ProjectDirs::from("net", organization, application)
        .expect("System's $HOME directory path not found!")
        .data_dir()
        .join("userdata")
}

/// Copy files from an old data directory into a new one without overwriting
/// files that already exist in the new directory. Used to move old Veloren-era
/// saves and settings to Amalgam folders on first run.
pub fn migrate_legacy_dir(old: &Path, new: &Path) {
    if !old.is_dir() || old == new {
        return;
    }
    if let Err(error) = copy_missing_tree(old, new) {
        warn!(
            ?error,
            old = %old.display(),
            new = %new.display(),
            "Failed to copy legacy Amalgam userdata"
        );
    }
}

fn copy_missing_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let source = entry.path();
        let target = dst.join(entry.file_name());
        if source.is_dir() {
            copy_missing_tree(&source, &target)?;
        } else if !target.exists() {
            fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "amalgam-userdata-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copies_legacy_files_and_keeps_new_files() {
        let root = temp_root("migrate");
        let old = root.join("veloren");
        let new = root.join("amalgam");
        fs::create_dir_all(old.join("saves")).unwrap();
        fs::create_dir_all(&new).unwrap();
        fs::write(old.join("settings.ron"), "old settings").unwrap();
        fs::write(old.join("saves").join("db.sqlite"), "old world").unwrap();
        fs::write(new.join("settings.ron"), "new settings").unwrap();

        migrate_legacy_dir(&old, &new);

        assert_eq!(fs::read_to_string(new.join("settings.ron")).unwrap(), "new settings");
        assert_eq!(
            fs::read_to_string(new.join("saves").join("db.sqlite")).unwrap(),
            "old world"
        );
        fs::remove_dir_all(root).unwrap();
    }
}
