//! Mods page model: read installed mods from the mods folder, show name,
//! version and enabled state, toggle each mod, and show a clear empty state.

use common::mods::{self, ModPreferences, ModStatus};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModRow {
    pub folder: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
    pub status: String,
}

#[derive(Clone, Debug)]
pub struct ModsPage {
    mods_dir: PathBuf,
    prefs: ModPreferences,
    rows: Vec<ModRow>,
    skipped: Vec<String>,
}

impl ModsPage {
    pub fn new(mods_dir: impl Into<PathBuf>, prefs: ModPreferences) -> Self {
        let mut page = Self {
            mods_dir: mods_dir.into(),
            prefs,
            rows: Vec::new(),
            skipped: Vec::new(),
        };
        page.refresh();
        page
    }

    /// Read the folder again with the current saved switches.
    pub fn refresh(&mut self) {
        let result = mods::load_mods(&self.mods_dir, &self.prefs);
        self.skipped = result.skipped;
        self.rows = result
            .mods
            .into_iter()
            .map(|entry| {
                let enabled = !self.prefs.is_disabled(&entry.folder);
                let status = match &entry.status {
                    ModStatus::Loaded(_) => "Enabled".to_string(),
                    ModStatus::Disabled => "Disabled".to_string(),
                    ModStatus::Broken(reason) => format!("Broken: {reason}"),
                };
                ModRow {
                    folder: entry.folder,
                    name: entry.name,
                    version: entry.version,
                    enabled,
                    status,
                }
            })
            .collect();
    }

    pub fn mods_dir(&self) -> &Path { &self.mods_dir }
    pub fn folder_path(&self) -> PathBuf { self.mods_dir.clone() }
    pub fn rows(&self) -> &[ModRow] { &self.rows }
    pub fn skipped(&self) -> &[String] { &self.skipped }
    pub fn prefs(&self) -> &ModPreferences { &self.prefs }
    pub fn is_empty(&self) -> bool { self.rows.is_empty() }

    /// Clear empty-state text, shown when no mod folder is installed.
    pub fn empty_state(&self) -> String {
        format!(
            "No mods are installed. To add a mod, make a folder in {} with a mod.ron file inside it, then press Refresh.",
            self.mods_dir.display()
        )
    }

    /// Create the mods folder if it is missing.
    pub fn ensure_folder(&self) -> std::io::Result<()> { std::fs::create_dir_all(&self.mods_dir) }

    /// Open the mods folder in the system file browser (folder button).
    pub fn open_folder(&self) -> Result<(), String> {
        self.ensure_folder().map_err(|e| e.to_string())?;
        open::that_detached(&self.mods_dir).map_err(|e| e.to_string())
    }

    /// Flip one mod on or off. The result is the new enabled state.
    pub fn toggle(&mut self, folder: &str) -> Option<bool> {
        let row = self.rows.iter().find(|r| r.folder == folder)?;
        let new_state = !row.enabled;
        self.prefs.set_enabled(folder, new_state);
        self.refresh();
        Some(new_state)
    }

    pub fn toggle_index(&mut self, index: usize) -> Option<bool> {
        let folder = self.rows.get(index)?.folder.clone();
        self.toggle(&folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "amalgam-mods-page-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_mod(root: &Path, folder: &str, name: &str, version: &str) {
        let dir = root.join(folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("mod.ron"),
            format!("(name: \"{name}\", version: \"{version}\", author: \"Tester\")"),
        )
        .unwrap();
    }

    #[test]
    fn empty_folder_shows_clear_empty_state() {
        let dir = temp_dir("empty");
        let page = ModsPage::new(&dir, ModPreferences::default());
        assert!(page.is_empty());
        assert!(page.rows().is_empty());
        let text = page.empty_state();
        assert!(text.contains("No mods are installed"));
        assert!(text.contains(&dir.display().to_string()));
        assert_eq!(page.folder_path(), dir);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn lists_name_version_and_toggles_enabled_state() {
        let dir = temp_dir("list");
        write_mod(&dir, "alpha", "Alpha Mod", "1.2.3");
        write_mod(&dir, "beta", "Beta Mod", "0.4.0");
        let mut page = ModsPage::new(&dir, ModPreferences::default());
        assert!(!page.is_empty());
        assert_eq!(page.rows().len(), 2);
        let row = page.rows().iter().find(|r| r.folder == "alpha").unwrap();
        assert_eq!(row.name, "Alpha Mod");
        assert_eq!(row.version, "1.2.3");
        assert!(row.enabled);
        assert_eq!(row.status, "Enabled");

        // Turn alpha off. The row must show disabled and prefs must remember it.
        assert_eq!(page.toggle("alpha"), Some(false));
        let row = page.rows().iter().find(|r| r.folder == "alpha").unwrap();
        assert!(!row.enabled);
        assert_eq!(row.status, "Disabled");
        assert!(page.prefs().is_disabled("alpha"));

        // Turn alpha back on again.
        assert_eq!(page.toggle("alpha"), Some(true));
        let row = page.rows().iter().find(|r| r.folder == "alpha").unwrap();
        assert!(row.enabled);
        assert!(!page.prefs().is_disabled("alpha"));

        // Toggle by row index works too.
        let before = page.rows()[0].enabled;
        assert_eq!(page.toggle_index(0), Some(!before));

        // Unknown folder does nothing.
        assert_eq!(page.toggle("missing"), None);
        // Folder button path can be created.
        page.ensure_folder().unwrap();
        assert!(dir.is_dir());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn folder_path_is_available_before_folder_exists() {
        let dir = temp_dir("missing-parent").join("mods");
        let page = ModsPage::new(&dir, ModPreferences::default());
        assert!(page.is_empty());
        assert_eq!(page.folder_path(), dir);
        assert!(!dir.exists());
        page.ensure_folder().unwrap();
        assert!(dir.is_dir());
        if let Some(parent) = dir.parent() {
            fs::remove_dir_all(parent).ok();
        }
    }
}
