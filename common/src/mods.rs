//! Mods: load `mods/<folder>/mod.ron` and merge content into game tables.
//!
//! Each enabled mod is loaded in load order. Later mods override entries with
//! the same id, so two mods that change the same thing resolve by order.
//! A broken mod is skipped with a plain reason and does not stop the game.

use hashbrown::{HashMap, HashSet};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

/// Folder beside `assets/` that holds mods.
pub fn default_mods_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("VELOREN_MODS") {
        return PathBuf::from(path);
    }
    crate::assets::ASSETS_PATH
        .parent()
        .map(|parent| parent.join("mods"))
        .unwrap_or_else(|| PathBuf::from("mods"))
}

/// Saved player choices for mods.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ModPreferences {
    /// Folder names in load order. Folders missing here go after these.
    pub order: Vec<String>,
    /// Folder names turned off. They are not loaded at start.
    pub disabled: Vec<String>,
}

impl ModPreferences {
    pub fn is_disabled(&self, folder: &str) -> bool {
        self.disabled.iter().any(|name| name == folder)
    }

    pub fn set_enabled(&mut self, folder: &str, enabled: bool) {
        self.disabled.retain(|name| name != folder);
        if !enabled {
            self.disabled.push(folder.to_string());
        }
    }

    /// Put every known folder into `order`, keeping existing order and adding
    /// unknown folders alphabetically at the end.
    pub fn ensure_order(&mut self, folders: &[String]) {
        let mut sorted = folders.to_vec();
        sorted.sort();
        let mut next: Vec<String> = self
            .order
            .iter()
            .filter(|name| sorted.contains(name))
            .cloned()
            .collect();
        for folder in sorted {
            if !next.contains(&folder) {
                next.push(folder);
            }
        }
        self.order = next;
    }

    /// Move a mod up or down in the saved load order. Returns true if moved.
    pub fn move_mod(&mut self, folder: &str, delta: i32, folders: &[String]) -> bool {
        self.ensure_order(folders);
        let Some(index) = self.order.iter().position(|name| name == folder) else {
            return false;
        };
        let target = index as i32 + delta;
        if target < 0 || target >= self.order.len() as i32 {
            return false;
        }
        self.order.swap(index, target as usize);
        true
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ModManifest {
    pub name: String,
    pub version: String,
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub content: ModContentRefs,
    /// Engine events this mod wants to hear about. Hooks with the same id as
    /// another mod are kept per mod: both mods get called in load order.
    #[serde(default)]
    pub hooks: Vec<ModHook>,
}

/// Which content files a mod adds, relative to its folder.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ModContentRefs {
    pub blocks: Vec<String>,
    pub items: Vec<String>,
    pub recipes: Vec<String>,
    pub mobs: Vec<String>,
    pub loot_tables: Vec<String>,
    pub text: Vec<String>,
    /// UI elements (panels, labels, buttons) added by the mod.
    pub ui: Vec<String>,
}

/// Engine events a mod can hook into.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum HookPoint {
    /// After the world and all content tables are loaded.
    OnWorldLoad,
    /// Every server or client tick.
    OnTick,
    /// Before a block is placed. A block hook can change the block id.
    OnBlockPlace,
    /// After a block is broken. A block hook can add drops.
    OnBlockBreak,
    /// When a mob is about to spawn. A mob hook can change its stats.
    OnMobSpawn,
    /// When a UI screen is built. A UI hook can add elements.
    OnUiBuild,
    /// When a chat message is sent.
    OnChatMessage,
    /// When a player joins or leaves.
    OnPlayerJoin,
    OnPlayerLeave,
    /// Before and after the world is saved.
    OnSave,
}

/// One hook entry in `mod.ron`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ModHook {
    /// Unique name for this hook inside the mod.
    pub id: String,
    pub event: HookPoint,
    /// Optional entry point the mod loader calls for this hook.
    #[serde(default)]
    pub run: Option<String>,
    /// Plain text shown on the Mods screen.
    #[serde(default)]
    pub description: String,
}

/// Where a mod UI element sits on the screen.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModUiAnchor {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
}

/// A UI element a mod adds. Text is looked up from the mod text table by key.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ModUiElement {
    pub id: String,
    /// Text key in the mod text table (for example `hud-mod-my-mod-label`).
    #[serde(default)]
    pub text_key: String,
    /// Optional sprite name for an icon or button.
    #[serde(default)]
    pub sprite: Option<String>,
    #[serde(default)]
    pub anchor: ModUiAnchor,
    /// Offset from the anchor in UI pixels.
    #[serde(default)]
    pub offset: (i32, i32),
    #[serde(default = "default_ui_size")]
    pub size: (u32, u32),
    /// Optional id of another UI element that owns this one.
    #[serde(default)]
    pub parent: Option<String>,
}

fn default_ui_size() -> (u32, u32) { (200, 40) }

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ModBlock {
    pub id: String,
    pub name: String,
    pub sprite: String,
    #[serde(default = "default_true")]
    pub solid: bool,
    #[serde(default = "default_hardness")]
    pub hardness: f32,
}

fn default_true() -> bool { true }
fn default_hardness() -> f32 { 1.0 }
fn default_one() -> u32 { 1 }
fn default_weight() -> f32 { 1.0 }

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModItemKind {
    Block,
    Lantern,
    Tool,
    Material,
    Food,
    Other,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ModItem {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub kind: ModItemKind,
    #[serde(default = "default_one")]
    pub stack_size: u32,
    #[serde(default)]
    pub place_block: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ModIngredient {
    pub item: String,
    #[serde(default = "default_one")]
    pub amount: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ModRecipe {
    pub id: String,
    pub output: String,
    #[serde(default = "default_one")]
    pub output_count: u32,
    pub inputs: Vec<ModIngredient>,
    #[serde(default)]
    pub craft_sprite: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ModMob {
    pub id: String,
    pub name: String,
    pub health: u32,
    pub damage: u32,
    #[serde(default)]
    pub loot_table: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ModLootEntry {
    pub item: String,
    #[serde(default = "default_weight")]
    pub weight: f32,
    #[serde(default = "default_one")]
    pub min: u32,
    #[serde(default = "default_one")]
    pub max: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct ModLootTable {
    pub id: String,
    pub entries: Vec<ModLootEntry>,
}

/// Count of entries a mod adds or changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModContentCounts {
    pub blocks: usize,
    pub items: usize,
    pub recipes: usize,
    pub mobs: usize,
    pub loot_tables: usize,
    pub text: usize,
    pub ui: usize,
    pub hooks: usize,
}

impl ModContentCounts {
    pub fn total(self) -> usize {
        self.blocks
            + self.items
            + self.recipes
            + self.mobs
            + self.loot_tables
            + self.text
            + self.ui
            + self.hooks
    }
}

/// Merged content tables. Later mods in load order win on the same id.
#[derive(Clone, Debug, Default)]
pub struct ModTables {
    pub blocks: HashMap<String, ModBlock>,
    pub items: HashMap<String, ModItem>,
    pub recipes: HashMap<String, ModRecipe>,
    pub mobs: HashMap<String, ModMob>,
    pub loot_tables: HashMap<String, ModLootTable>,
    pub text: HashMap<String, String>,
    pub ui: HashMap<String, ModUiElement>,
    /// Hooks keyed by `<mod folder>/<hook id>` so every mod keeps its own.
    pub hooks: HashMap<String, ModHook>,
    pub sources: ModSources,
}

/// Which mod supplied each merged entry.
#[derive(Clone, Debug, Default)]
pub struct ModSources {
    pub blocks: HashMap<String, String>,
    pub items: HashMap<String, String>,
    pub recipes: HashMap<String, String>,
    pub mobs: HashMap<String, String>,
    pub loot_tables: HashMap<String, String>,
    pub text: HashMap<String, String>,
    pub ui: HashMap<String, String>,
    pub hooks: HashMap<String, String>,
}

#[derive(Clone, Debug, Default)]
struct ModDelta {
    blocks: HashMap<String, ModBlock>,
    items: HashMap<String, ModItem>,
    recipes: HashMap<String, ModRecipe>,
    mobs: HashMap<String, ModMob>,
    loot_tables: HashMap<String, ModLootTable>,
    text: HashMap<String, String>,
    ui: HashMap<String, ModUiElement>,
    hooks: HashMap<String, ModHook>,
}

impl ModDelta {
    fn counts(&self) -> ModContentCounts {
        ModContentCounts {
            blocks: self.blocks.len(),
            items: self.items.len(),
            recipes: self.recipes.len(),
            mobs: self.mobs.len(),
            loot_tables: self.loot_tables.len(),
            text: self.text.len(),
            ui: self.ui.len(),
            hooks: self.hooks.len(),
        }
    }
}

impl ModTables {
    /// All hooks that listen to `event`, in load order (key is
    /// `<mod folder>/<hook id>`).
    pub fn hooks_for(&self, event: HookPoint) -> Vec<(&str, &ModHook)> {
        let mut found: Vec<(&str, &ModHook)> = self
            .hooks
            .iter()
            .filter(|(_, hook)| hook.event == event)
            .map(|(key, hook)| (key.as_str(), hook))
            .collect();
        found.sort_by_key(|(key, _)| *key);
        found
    }

    fn merge(&mut self, source: &str, delta: ModDelta) {
        for (id, block) in delta.blocks {
            self.sources.blocks.insert(id.clone(), source.to_string());
            self.blocks.insert(id, block);
        }
        for (id, item) in delta.items {
            self.sources.items.insert(id.clone(), source.to_string());
            self.items.insert(id, item);
        }
        for (id, recipe) in delta.recipes {
            self.sources.recipes.insert(id.clone(), source.to_string());
            self.recipes.insert(id, recipe);
        }
        for (id, mob) in delta.mobs {
            self.sources.mobs.insert(id.clone(), source.to_string());
            self.mobs.insert(id, mob);
        }
        for (id, table) in delta.loot_tables {
            self.sources.loot_tables.insert(id.clone(), source.to_string());
            self.loot_tables.insert(id, table);
        }
        for (key, value) in delta.text {
            self.sources.text.insert(key.clone(), source.to_string());
            self.text.insert(key, value);
        }
        for (id, element) in delta.ui {
            self.sources.ui.insert(id.clone(), source.to_string());
            self.ui.insert(id, element);
        }
        for (id, hook) in delta.hooks {
            let key = format!("{}/{}", source, id);
            self.sources.hooks.insert(key.clone(), source.to_string());
            self.hooks.insert(key, hook);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModStatus {
    Loaded(ModContentCounts),
    Disabled,
    Broken(String),
}

/// Actions a player can do on the Mods screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModAction {
    Toggle(String),
    MoveUp(String),
    MoveDown(String),
    Reload,
}

impl ModStatus {
    pub fn is_loaded(&self) -> bool { matches!(self, Self::Loaded(_)) }
}

/// One row in the Mods screen.
#[derive(Clone, Debug)]
pub struct ModListEntry {
    pub folder: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub status: ModStatus,
    pub counts: ModContentCounts,
}

/// Result of one load pass.
#[derive(Clone, Debug, Default)]
pub struct ModLoadResult {
    pub mods: Vec<ModListEntry>,
    pub tables: ModTables,
    /// Plain messages for mods that were skipped.
    pub skipped: Vec<String>,
}

/// Load every mod folder in `mods_dir` using saved order and on/off switches.
pub fn load_mods(mods_dir: &Path, prefs: &ModPreferences) -> ModLoadResult {
    let mut result = ModLoadResult::default();
    let folders = match discover_folders(mods_dir) {
        Ok(folders) => folders,
        Err(err) => {
            if err.kind() != std::io::ErrorKind::NotFound {
                result.skipped.push(format!(
                    "Mods folder '{}' could not be read: {}",
                    mods_dir.display(),
                    err
                ));
            }
            return result;
        },
    };

    let mut ordered = Vec::new();
    for folder in &prefs.order {
        if folders.contains(folder) && !ordered.contains(folder) {
            ordered.push(folder.clone());
        }
    }
    for folder in &folders {
        if !ordered.contains(folder) {
            ordered.push(folder.clone());
        }
    }

    for folder in ordered {
        let dir = mods_dir.join(&folder);
        let enabled = !prefs.is_disabled(&folder);
        let manifest = read_manifest(&dir);
        let mut entry = ModListEntry {
            folder: folder.clone(),
            name: folder.clone(),
            version: String::new(),
            author: String::new(),
            description: String::new(),
            status: ModStatus::Disabled,
            counts: ModContentCounts::default(),
        };

        match &manifest {
            Ok(m) => {
                entry.name = m.name.clone();
                entry.version = m.version.clone();
                entry.author = m.author.clone();
                entry.description = m.description.clone();
            },
            Err(err) => {
                if !enabled {
                    entry.status = ModStatus::Disabled;
                    result.mods.push(entry);
                    continue;
                }
                let reason = err.clone();
                let message = format!("Mod '{}' was skipped: {}", entry.name, reason);
                entry.status = ModStatus::Broken(reason);
                result.skipped.push(message);
                result.mods.push(entry);
                continue;
            },
        }

        if !enabled {
            entry.status = ModStatus::Disabled;
            result.mods.push(entry);
            continue;
        }

        let manifest = manifest.expect("checked above");
        match load_mod_delta(&dir, &manifest, &result.tables) {
            Ok(delta) => {
                entry.counts = delta.counts();
                result.tables.merge(&folder, delta);
                entry.status = ModStatus::Loaded(entry.counts);
                result.mods.push(entry);
            },
            Err(reason) => {
                let message = format!("Mod '{}' was skipped: {}", entry.name, reason);
                entry.status = ModStatus::Broken(reason);
                result.skipped.push(message);
                result.mods.push(entry);
            },
        }
    }

    result
}

/// List mod folders in the order the player saved, for move up/down actions.
pub fn ordered_folder_names(mods_dir: &Path, prefs: &ModPreferences) -> Vec<String> {
    let mut folders = discover_folders(mods_dir).unwrap_or_default();
    let mut ordered = Vec::new();
    for folder in &prefs.order {
        if folders.contains(folder) && !ordered.contains(folder) {
            ordered.push(folder.clone());
        }
    }
    folders.sort();
    for folder in folders {
        if !ordered.contains(&folder) {
            ordered.push(folder);
        }
    }
    ordered
}

fn discover_folders(mods_dir: &Path) -> std::io::Result<Vec<String>> {
    let mut folders = Vec::new();
    for entry in fs::read_dir(mods_dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            if let Some(name) = entry.file_name().to_str() {
                folders.push(name.to_string());
            }
        }
    }
    folders.sort();
    Ok(folders)
}

fn read_manifest(dir: &Path) -> Result<ModManifest, String> {
    let path = dir.join("mod.ron");
    let text = fs::read_to_string(&path)
        .map_err(|_| "mod.ron is missing or cannot be read".to_string())?;
    let manifest: ModManifest = ron::from_str(&text)
        .map_err(|err| format!("mod.ron has a syntax error: {}", err))?;
    if manifest.name.trim().is_empty() {
        return Err("mod.ron has an empty name".to_string());
    }
    if manifest.version.trim().is_empty() {
        return Err("mod.ron has an empty version".to_string());
    }
    if manifest.author.trim().is_empty() {
        return Err("mod.ron has an empty author".to_string());
    }
    Ok(manifest)
}

fn safe_relative_path(relative: &str) -> Result<PathBuf, String> {
    let path = Path::new(relative);
    if path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(format!(
            "content file '{}' is outside the mod folder",
            relative
        ));
    }
    Ok(path.to_path_buf())
}

fn read_content<T: for<'de> Deserialize<'de>>(
    dir: &Path,
    relative: &str,
) -> Result<T, String> {
    let path = dir.join(safe_relative_path(relative)?);
    let text = fs::read_to_string(&path)
        .map_err(|_| format!("content file '{}' is missing or cannot be read", relative))?;
    ron::from_str(&text)
        .map_err(|err| format!("content file '{}' has a syntax error: {}", relative, err))
}

fn load_mod_delta(
    dir: &Path,
    manifest: &ModManifest,
    existing: &ModTables,
) -> Result<ModDelta, String> {
    let mut delta = ModDelta::default();
    let mut seen_blocks = HashSet::new();
    let mut seen_items = HashSet::new();
    let mut seen_recipes = HashSet::new();
    let mut seen_mobs = HashSet::new();
    let mut seen_loot = HashSet::new();
    let mut seen_text = HashSet::new();
    let mut seen_ui = HashSet::new();
    let mut seen_hooks = HashSet::new();

    for hook in &manifest.hooks {
        if hook.id.trim().is_empty() {
            return Err("mod.ron has a hook without an id".to_string());
        }
        if hook.event == HookPoint::OnMobSpawn && hook.run.is_some() && hook.run.as_deref() == Some("") {
            return Err(format!("hook '{}' has an empty run entry", hook.id));
        }
        if !seen_hooks.insert(hook.id.clone()) {
            return Err(format!("hook '{}' is defined more than once", hook.id));
        }
        delta.hooks.insert(hook.id.clone(), hook.clone());
    }

    for file in &manifest.content.blocks {
        let block: ModBlock = read_content(dir, file)?;
        if block.id.trim().is_empty() {
            return Err(format!("content file '{}' has a block without an id", file));
        }
        if block.name.trim().is_empty() {
            return Err(format!("block '{}' has an empty name", block.id));
        }
        if !seen_blocks.insert(block.id.clone()) {
            return Err(format!("block '{}' is defined more than once", block.id));
        }
        delta.blocks.insert(block.id.clone(), block);
    }

    for file in &manifest.content.items {
        let item: ModItem = read_content(dir, file)?;
        if item.id.trim().is_empty() {
            return Err(format!("content file '{}' has an item without an id", file));
        }
        if item.name.trim().is_empty() {
            return Err(format!("item '{}' has an empty name", item.id));
        }
        if item.stack_size == 0 {
            return Err(format!("item '{}' has stack size zero", item.id));
        }
        if !seen_items.insert(item.id.clone()) {
            return Err(format!("item '{}' is defined more than once", item.id));
        }
        delta.items.insert(item.id.clone(), item);
    }

    for file in &manifest.content.recipes {
        let recipe: ModRecipe = read_content(dir, file)?;
        if recipe.id.trim().is_empty() {
            return Err(format!(
                "content file '{}' has a recipe without an id",
                file
            ));
        }
        if recipe.output_count == 0 {
            return Err(format!("recipe '{}' makes zero items", recipe.id));
        }
        if !seen_recipes.insert(recipe.id.clone()) {
            return Err(format!("recipe '{}' is defined more than once", recipe.id));
        }
        delta.recipes.insert(recipe.id.clone(), recipe);
    }

    for file in &manifest.content.mobs {
        let mob: ModMob = read_content(dir, file)?;
        if mob.id.trim().is_empty() {
            return Err(format!("content file '{}' has a mob without an id", file));
        }
        if mob.name.trim().is_empty() {
            return Err(format!("mob '{}' has an empty name", mob.id));
        }
        if mob.health == 0 {
            return Err(format!("mob '{}' has zero health", mob.id));
        }
        if !seen_mobs.insert(mob.id.clone()) {
            return Err(format!("mob '{}' is defined more than once", mob.id));
        }
        delta.mobs.insert(mob.id.clone(), mob);
    }

    for file in &manifest.content.loot_tables {
        let table: ModLootTable = read_content(dir, file)?;
        if table.id.trim().is_empty() {
            return Err(format!(
                "content file '{}' has a loot table without an id",
                file
            ));
        }
        if table.entries.is_empty() {
            return Err(format!("loot table '{}' has no entries", table.id));
        }
        for entry in &table.entries {
            if entry.weight <= 0.0 || entry.min > entry.max {
                return Err(format!(
                    "loot table '{}' has an entry with a bad weight or amount",
                    table.id
                ));
            }
        }
        if !seen_loot.insert(table.id.clone()) {
            return Err(format!(
                "loot table '{}' is defined more than once",
                table.id
            ));
        }
        delta.loot_tables.insert(table.id.clone(), table);
    }

    for file in &manifest.content.text {
        let path = dir.join(safe_relative_path(file)?);
        let text = fs::read_to_string(&path)
            .map_err(|_| format!("text file '{}' is missing or cannot be read", file))?;
        for (lineno, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(format!(
                    "text file '{}' line {} is not 'key = value'",
                    file,
                    lineno + 1
                ));
            };
            let key = key.trim();
            let value = value.trim();
            if key.is_empty() || value.is_empty() {
                return Err(format!(
                    "text file '{}' line {} has an empty key or value",
                    file,
                    lineno + 1
                ));
            }
            if !seen_text.insert(key.to_string()) {
                return Err(format!("text key '{}' is defined more than once", key));
            }
            delta.text.insert(key.to_string(), value.to_string());
        }
    }

    for file in &manifest.content.ui {
        let element: ModUiElement = read_content(dir, file)?;
        if element.id.trim().is_empty() {
            return Err(format!("content file '{}' has a UI element without an id", file));
        }
        if element.size.0 == 0 || element.size.1 == 0 {
            return Err(format!("UI element '{}' has an empty size", element.id));
        }
        if !seen_ui.insert(element.id.clone()) {
            return Err(format!("UI element '{}' is defined more than once", element.id));
        }
        delta.ui.insert(element.id.clone(), element);
    }

    let text_known = |id: &str| delta.text.contains_key(id) || existing.text.contains_key(id);

    for element in delta.ui.values() {
        if !element.text_key.trim().is_empty() && !text_known(&element.text_key) {
            return Err(format!(
                "UI element '{}' uses unknown text key '{}'",
                element.id, element.text_key
            ));
        }
        if let Some(parent) = &element.parent {
            if !delta.ui.contains_key(parent) && !existing.ui.contains_key(parent) {
                return Err(format!(
                    "UI element '{}' uses unknown parent '{}'",
                    element.id, parent
                ));
            }
        }
    }

    let block_known = |id: &str| delta.blocks.contains_key(id) || existing.blocks.contains_key(id);
    let item_known = |id: &str| {
        delta.items.contains_key(id)
            || existing.items.contains_key(id)
            || id.starts_with("common.items.")
    };
    let loot_known = |id: &str| {
        delta.loot_tables.contains_key(id)
            || existing.loot_tables.contains_key(id)
            || id.starts_with("common.loot_tables.")
    };

    for item in delta.items.values() {
        if let Some(block) = &item.place_block {
            if !block_known(block) {
                return Err(format!(
                    "item '{}' places unknown block '{}'",
                    item.id, block
                ));
            }
        }
    }
    for recipe in delta.recipes.values() {
        if !item_known(&recipe.output) {
            return Err(format!(
                "recipe '{}' makes unknown item '{}'",
                recipe.id, recipe.output
            ));
        }
        for input in &recipe.inputs {
            if !item_known(&input.item) {
                return Err(format!(
                    "recipe '{}' uses unknown item '{}'",
                    recipe.id, input.item
                ));
            }
        }
    }
    for mob in delta.mobs.values() {
        if let Some(table) = &mob.loot_table {
            if !loot_known(table) {
                return Err(format!(
                    "mob '{}' uses unknown loot table '{}'",
                    mob.id, table
                ));
            }
        }
    }
    for table in delta.loot_tables.values() {
        for entry in &table.entries {
            if !item_known(&entry.item) {
                return Err(format!(
                    "loot table '{}' uses unknown item '{}'",
                    table.id, entry.item
                ));
            }
        }
    }

    Ok(delta)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn test_root(name: &str) -> PathBuf {
        let unique = format!(
            "veloren-mods-{}-{}-{}",
            name,
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        );
        let base = if cfg!(windows) {
            std::env::var_os("LOCALAPPDATA")
                .map(|dir| PathBuf::from(dir).join("Temp"))
                .unwrap_or_else(std::env::temp_dir)
        } else {
            std::env::temp_dir()
        };
        let dir = base.join(unique);
        fs::create_dir_all(&dir).expect("create test mods dir");
        dir
    }

    fn write_mod(root: &Path, folder: &str, block_id: &str, sprite: &str) {
        let dir = root.join(folder);
        fs::create_dir_all(dir.join("content")).unwrap();
        fs::write(
            dir.join("mod.ron"),
            format!(
                "(\n    name: \"{}\",\n    version: \"1.0.0\",\n    author: \"Tester\",\n    description: \"Test mod\",\n    content: (\n        blocks: [\"content/block.ron\"],\n        text: [\"content/text.ftl\"],\n    ),\n)\n",
                folder
            ),
        )
        .unwrap();
        fs::write(
            dir.join("content/block.ron"),
            format!(
                "( id: \"{}\", name: \"{}\", sprite: \"{}\", solid: true, hardness: 1.5 )\n",
                block_id, block_id, sprite
            ),
        )
        .unwrap();
        fs::write(
            dir.join("content/text.ftl"),
            format!("hud-mod-{}-name = {}\n", block_id, block_id),
        )
        .unwrap();
    }

    #[test]
    fn loads_sample_mod_from_repo() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../mods");
        let result = load_mods(&root, &ModPreferences::default());
        assert!(result.skipped.is_empty(), "skipped: {:?}", result.skipped);
        let sample = result
            .mods
            .iter()
            .find(|m| m.folder == "copper_lantern")
            .expect("sample mod listed");
        assert_eq!(sample.name, "Copper Lantern");
        assert!(sample.status.is_loaded(), "status: {:?}", sample.status);
        assert_eq!(sample.counts.blocks, 1);
        assert_eq!(sample.counts.items, 1);
        assert_eq!(sample.counts.recipes, 1);
        assert!(result.tables.blocks.contains_key("copper_lantern"));
        assert_eq!(
            result.tables.items["copper_lantern"].place_block.as_deref(),
            Some("copper_lantern")
        );
        assert_eq!(result.tables.recipes["copper_lantern"].output, "copper_lantern");
        assert_eq!(
            result.tables.text.get("hud-mod-copper_lantern-name").map(String::as_str),
            Some("Copper Lantern")
        );
    }

    #[test]
    fn broken_mod_is_skipped_with_plain_reason_and_game_continues() {
        let root = test_root("broken");
        write_mod(&root, "good_mod", "good_block", "SmallCrate");
        let bad = root.join("bad_mod");
        fs::create_dir_all(&bad).unwrap();
        fs::write(
            bad.join("mod.ron"),
            "( name: \"Bad\", version: \"1.0\", author: \"Tester\", content: () )",
        )
        .unwrap();
        // Write broken content RON for a second broken mod.
        fs::write(
            bad.join("mod.ron"),
            "( name: \"Bad\", version: \"1.0\", author: \"Tester\", content: ( blocks: [\"missing.ron\"] ) )",
        )
        .unwrap();
        let missing_manifest = root.join("no_manifest");
        fs::create_dir_all(&missing_manifest).unwrap();

        let result = load_mods(&root, &ModPreferences::default());
        assert!(result.tables.blocks.contains_key("good_block"));
        let bad_entry = result.mods.iter().find(|m| m.folder == "bad_mod").unwrap();
        assert!(matches!(bad_entry.status, ModStatus::Broken(_)));
        let reason = match &bad_entry.status {
            ModStatus::Broken(reason) => reason,
            _ => unreachable!(),
        };
        assert!(reason.contains("missing or cannot be read"), "reason: {reason}");
        let missing_entry = result
            .mods
            .iter()
            .find(|m| m.folder == "no_manifest")
            .unwrap();
        match &missing_entry.status {
            ModStatus::Broken(reason) => assert!(reason.contains("mod.ron")),
            other => panic!("expected broken, got {other:?}"),
        }
        assert_eq!(result.skipped.len(), 2);
        assert!(result.skipped.iter().all(|msg| msg.contains("was skipped")));
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn merge_and_order_resolve_same_entry() {
        let root = test_root("order");
        write_mod(&root, "mod_a", "shared_block", "SpriteA");
        write_mod(&root, "mod_b", "shared_block", "SpriteB");

        let mut prefs = ModPreferences {
            order: vec!["mod_a".into(), "mod_b".into()],
            ..Default::default()
        };
        let first = load_mods(&root, &prefs);
        assert_eq!(first.tables.blocks["shared_block"].sprite, "SpriteB");
        assert_eq!(
            first.tables.sources.blocks["shared_block"].as_str(),
            "mod_b"
        );

        assert!(prefs.move_mod("mod_b", -1, &["mod_a".into(), "mod_b".into()]));
        assert_eq!(prefs.order, vec!["mod_b".to_string(), "mod_a".to_string()]);
        let second = load_mods(&root, &prefs);
        assert_eq!(second.tables.blocks["shared_block"].sprite, "SpriteA");
        assert_eq!(
            second.tables.sources.blocks["shared_block"].as_str(),
            "mod_a"
        );

        prefs.set_enabled("mod_a", false);
        let third = load_mods(&root, &prefs);
        assert_eq!(third.tables.blocks["shared_block"].sprite, "SpriteB");
        assert!(matches!(
            third.mods.iter().find(|m| m.folder == "mod_a").unwrap().status,
            ModStatus::Disabled
        ));
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn recipe_with_unknown_item_is_skipped() {
        let root = test_root("badref");
        let dir = root.join("bad_recipe");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("mod.ron"),
            "( name: \"Bad Recipe\", version: \"1.0\", author: \"Tester\", content: ( recipes: [\"recipe.ron\"] ) )",
        )
        .unwrap();
        fs::write(
            dir.join("recipe.ron"),
            "( id: \"bad\", output: \"missing_item\", inputs: [] )",
        )
        .unwrap();
        let result = load_mods(&root, &ModPreferences::default());
        let entry = result.mods.iter().find(|m| m.folder == "bad_recipe").unwrap();
        match &entry.status {
            ModStatus::Broken(reason) => {
                assert!(reason.contains("unknown item"), "reason: {reason}")
            },
            other => panic!("expected broken, got {other:?}"),
        }
        assert!(result.tables.recipes.is_empty());
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn mod_adds_ui_elements_and_hooks() {
        let root = test_root("ui_hooks");
        write_mod(&root, "ui_mod", "altar_block", "SmallCrate");
        let dir = root.join("ui_mod");
        fs::write(
            dir.join("mod.ron"),
            "(\n    name: \"UI Mod\",\n    version: \"1.0.0\",\n    author: \"Tester\",\n    content: (\n        blocks: [\"content/block.ron\"],\n        text: [\"content/text.ftl\"],\n        ui: [\"content/ui.ron\"],\n    ),\n    hooks: [\n        (id: \"spawn_buff\", event: on_mob_spawn, run: Some(\"on_spawn\"), description: \"Boost mobs\"),\n        (id: \"panel\", event: on_ui_build),\n    ],\n)\n",
        )
        .unwrap();
        fs::write(
            dir.join("content/ui.ron"),
            "( id: \"altar_panel\", text_key: \"hud-mod-altar_block-name\", anchor: top_right, offset: (10, 20), size: (300, 60) )\n",
        )
        .unwrap();

        let result = load_mods(&root, &ModPreferences::default());
        assert!(result.skipped.is_empty(), "skipped: {:?}", result.skipped);
        let entry = result.mods.iter().find(|m| m.folder == "ui_mod").unwrap();
        assert_eq!(entry.counts.ui, 1);
        assert_eq!(entry.counts.hooks, 2);
        let panel = &result.tables.ui["altar_panel"];
        assert_eq!(panel.anchor, ModUiAnchor::TopRight);
        assert_eq!(panel.size, (300, 60));
        assert_eq!(result.tables.sources.ui["altar_panel"], "ui_mod");
        let hook = &result.tables.hooks["ui_mod/spawn_buff"];
        assert_eq!(hook.event, HookPoint::OnMobSpawn);
        assert_eq!(hook.run.as_deref(), Some("on_spawn"));
        assert_eq!(result.tables.hooks["ui_mod/panel"].event, HookPoint::OnUiBuild);
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn ui_element_with_missing_text_key_is_skipped() {
        let root = test_root("ui_bad_text");
        write_mod(&root, "bad_ui", "block_x", "SmallCrate");
        let dir = root.join("bad_ui");
        fs::write(
            dir.join("mod.ron"),
            "( name: \"Bad UI\", version: \"1.0\", author: \"Tester\", content: ( blocks: [\"content/block.ron\"], ui: [\"ui.ron\"] ) )",
        )
        .unwrap();
        fs::write(
            dir.join("ui.ron"),
            "( id: \"label\", text_key: \"hud-does-not-exist\" )",
        )
        .unwrap();
        let result = load_mods(&root, &ModPreferences::default());
        let entry = result.mods.iter().find(|m| m.folder == "bad_ui").unwrap();
        match &entry.status {
            ModStatus::Broken(reason) => {
                assert!(reason.contains("unknown text key"), "reason: {reason}")
            },
            other => panic!("expected broken, got {other:?}"),
        }
        assert!(result.tables.ui.is_empty());
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn hooks_are_found_by_event_in_load_order() {
        let root = test_root("hook_events");
        write_mod(&root, "mod_a", "block_a", "SmallCrate");
        write_mod(&root, "mod_b", "block_b", "SmallCrate");
        for (folder, event) in [("mod_a", "on_mob_spawn"), ("mod_b", "on_mob_spawn")] {
            let dir = root.join(folder);
            fs::write(
                dir.join("mod.ron"),
                format!(
                    "( name: \"{}\", version: \"1.0\", author: \"Tester\", content: ( blocks: [\"content/block.ron\"] ), hooks: [ (id: \"spawn\", event: {}) ] )",
                    folder, event
                ),
            )
            .unwrap();
        }
        let result = load_mods(&root, &ModPreferences::default());
        assert!(result.skipped.is_empty(), "skipped: {:?}", result.skipped);
        let spawn_hooks = result.tables.hooks_for(HookPoint::OnMobSpawn);
        assert_eq!(spawn_hooks.len(), 2);
        assert_eq!(spawn_hooks[0].0, "mod_a/spawn");
        assert_eq!(spawn_hooks[1].0, "mod_b/spawn");
        assert!(result.tables.hooks_for(HookPoint::OnTick).is_empty());
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn two_mods_keep_their_own_hooks() {
        let root = test_root("two_hooks");
        write_mod(&root, "mod_a", "block_a", "SmallCrate");
        write_mod(&root, "mod_b", "block_b", "SmallCrate");
        for folder in ["mod_a", "mod_b"] {
            let dir = root.join(folder);
            fs::write(
                dir.join("mod.ron"),
                format!(
                    "( name: \"{}\", version: \"1.0\", author: \"Tester\", content: ( blocks: [\"content/block.ron\"] ), hooks: [ (id: \"tick\", event: on_tick) ] )",
                    folder
                ),
            )
            .unwrap();
        }
        let result = load_mods(&root, &ModPreferences::default());
        assert!(result.skipped.is_empty(), "skipped: {:?}", result.skipped);
        assert_eq!(result.tables.hooks.len(), 2);
        assert!(result.tables.hooks.contains_key("mod_a/tick"));
        assert!(result.tables.hooks.contains_key("mod_b/tick"));
        fs::remove_dir_all(root).ok();
    }
}
