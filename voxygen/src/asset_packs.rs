//! Runtime optional asset packs for the Android install.
//!
//! The base pack ships inside the APK. Music, extra languages, high resolution
//! textures and world maps are downloaded on demand into the app files folder,
//! checked with SHA-256, resumed from a partial file, and shown as extra asset
//! folders at runtime. The base pack works on its own; every optional pack has
//! a fallback in the base pack.

use common::assets;
use flate2::read::DeflateDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{TcpStream, ToSocketAddrs},
    path::{Component, Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tracing::warn;

pub const PACK_MUSIC: &str = "music";
pub const PACK_EXTRA_LANGUAGES: &str = "extra_languages";
pub const PACK_HIGH_RES_TEXTURES: &str = "high_resolution_textures";
pub const PACK_WORLD_MAPS: &str = "world_maps";

/// Download order also sets the asset override priority when two packs have a
/// file with the same path (higher resolution first).
pub const OPTIONAL_PACKS: [&str; 4] = [
    PACK_HIGH_RES_TEXTURES,
    PACK_EXTRA_LANGUAGES,
    PACK_WORLD_MAPS,
    PACK_MUSIC,
];

const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/ALMIGHTYKINGDOMS/amalgam-shattered-realms/releases/latest/download/asset-packs.json";

/// Small release manifest read by the game: one entry per optional pack with
/// `name`, `size`, `sha256` and `url`. `unpacked_size` is optional so older
/// manifests still load; when it is 0 the unpacked size falls back to `size`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct PackManifest {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub packs: Vec<PackEntry>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct PackEntry {
    pub name: String,
    pub size: u64,
    #[serde(default)]
    pub unpacked_size: u64,
    pub sha256: String,
    pub url: String,
}

impl PackManifest {
    pub fn entry(&self, name: &str) -> Option<&PackEntry> {
        self.packs.iter().find(|pack| pack.name == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManifestState {
    NotLoaded,
    Loading,
    Loaded(PackManifest),
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackStatus {
    NotInstalled,
    Downloading {
        downloaded: u64,
        total: u64,
    },
    Paused {
        downloaded: u64,
        total: u64,
    },
    Installing,
    Installed,
    Failed {
        message: String,
        downloaded: u64,
        total: u64,
    },
}

impl PackStatus {
    pub fn progress_fraction(&self) -> f32 {
        match self {
            PackStatus::Downloading { downloaded, total }
            | PackStatus::Paused { downloaded, total }
            | PackStatus::Failed {
                downloaded, total, ..
            } => {
                if *total == 0 {
                    0.0
                } else {
                    (*downloaded as f32 / *total as f32).clamp(0.0, 1.0)
                }
            },
            PackStatus::Installing => 1.0,
            PackStatus::Installed => 1.0,
            PackStatus::NotInstalled => 0.0,
        }
    }
}

/// What to do before starting a download because of the network the phone is
/// using.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadGate {
    Allowed,
    WarnMobileData,
    BlockedWifiOnly,
}

/// Wi-Fi only is on by default. On mobile data it blocks the download; with
/// Wi-Fi only off it warns first.
pub fn download_gate(wifi_only: bool, mobile_data: bool) -> DownloadGate {
    if mobile_data {
        if wifi_only {
            DownloadGate::BlockedWifiOnly
        } else {
            DownloadGate::WarnMobileData
        }
    } else {
        DownloadGate::Allowed
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PackUsage {
    pub music_enabled: bool,
    pub non_english_language: bool,
    pub in_world: bool,
}

/// Packs currently in active use. The player must confirm before such a pack is
/// deleted.
pub fn pack_in_use(name: &str, usage: PackUsage) -> bool {
    match name {
        PACK_MUSIC => usage.music_enabled,
        PACK_EXTRA_LANGUAGES => usage.non_english_language,
        PACK_HIGH_RES_TEXTURES | PACK_WORLD_MAPS => usage.in_world,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteResult {
    Deleted,
    NeedsConfirmation,
}

pub fn display_name(name: &str) -> &'static str {
    match name {
        PACK_MUSIC => "Music",
        PACK_EXTRA_LANGUAGES => "Extra languages",
        PACK_HIGH_RES_TEXTURES => "High resolution textures",
        PACK_WORLD_MAPS => "World maps",
        _ => "Asset pack",
    }
}

pub fn description(name: &str) -> &'static str {
    match name {
        PACK_MUSIC => "Soundtrack music. Without it the game is silent.",
        PACK_EXTRA_LANGUAGES => {
            "All languages except English. Without it the game uses English."
        },
        PACK_HIGH_RES_TEXTURES => {
            "512 px block and mob textures. Without it the base textures are used."
        },
        PACK_WORLD_MAPS => {
            "Prebuilt world map files. Without it a new world is generated and the map is drawn."
        },
        _ => "",
    }
}

pub fn format_mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

pub fn manifest_url() -> String {
    std::env::var("AMALGAM_PACK_MANIFEST_URL").unwrap_or_else(|_| DEFAULT_MANIFEST_URL.to_owned())
}

/// True when the phone is using mobile data. Desktop and tests return false.
pub fn is_mobile_data_connection() -> bool {
    #[cfg(target_os = "android")]
    {
        crate::android::is_mobile_data()
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}

/// Folder that holds downloaded packs. On Android this is the app files folder
/// (`files/packs`); tests and desktop builds use the userdata folder.
pub fn default_packs_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("AMALGAM_PACK_DIR") {
        return PathBuf::from(dir);
    }
    let userdata = common_base::userdata_dir();
    #[cfg(target_os = "android")]
    if let Some(parent) = userdata.parent() {
        return parent.join("packs");
    }
    userdata.join("packs")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct InstalledMarker {
    name: String,
    sha256: String,
}

struct DownloadControl {
    pause: AtomicBool,
    cancel: AtomicBool,
}

impl DownloadControl {
    fn new() -> Self {
        Self {
            pause: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
        }
    }

    fn should_pause(&self) -> bool { self.pause.load(Ordering::Relaxed) }

    fn should_cancel(&self) -> bool { self.cancel.load(Ordering::Relaxed) }
}

struct Inner {
    packs_dir: PathBuf,
    manifest: Mutex<ManifestState>,
    statuses: Mutex<HashMap<String, PackStatus>>,
    controls: Mutex<HashMap<String, Arc<DownloadControl>>>,
    installed: Mutex<HashMap<String, InstalledMarker>>,
}

/// Manager for optional asset packs. Cheap to clone; all clones share state.
#[derive(Clone)]
pub struct PackManager {
    inner: Arc<Inner>,
}

impl PackManager {
    pub fn open(packs_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&packs_dir);
        let mut installed = HashMap::new();
        let mut statuses = HashMap::new();
        for name in OPTIONAL_PACKS {
            let dir = packs_dir.join(name);
            let marker_path = dir.join(".installed.json");
            let assets_dir = dir.join("assets");
            if assets_dir.is_dir()
                && let Ok(text) = fs::read(&marker_path)
                && let Ok(marker) = serde_json::from_slice::<InstalledMarker>(&text)
            {
                installed.insert(name.to_owned(), marker);
                statuses.insert(name.to_owned(), PackStatus::Installed);
            } else {
                statuses.insert(name.to_owned(), PackStatus::NotInstalled);
            }
        }
        let this = Self {
            inner: Arc::new(Inner {
                packs_dir,
                manifest: Mutex::new(ManifestState::NotLoaded),
                statuses: Mutex::new(statuses),
                controls: Mutex::new(HashMap::new()),
                installed: Mutex::new(installed),
            }),
        };
        this.refresh_overrides();
        this
    }

    pub fn packs_dir(&self) -> &Path { &self.inner.packs_dir }

    fn refresh_overrides(&self) {
        let installed = self.inner.installed.lock().unwrap();
        let paths: Vec<PathBuf> = OPTIONAL_PACKS
            .iter()
            .filter(|name| installed.contains_key(**name))
            .map(|name| self.inner.packs_dir.join(name).join("assets"))
            .collect();
        assets::set_asset_overrides(paths);
    }

    pub fn is_installed(&self, name: &str) -> bool {
        self.inner.installed.lock().unwrap().contains_key(name)
    }

    pub fn installed_packs(&self) -> Vec<String> {
        let installed = self.inner.installed.lock().unwrap();
        OPTIONAL_PACKS
            .iter()
            .filter(|name| installed.contains_key(**name))
            .map(|name| (*name).to_owned())
            .collect()
    }

    pub fn status(&self, name: &str) -> PackStatus {
        if self.is_installed(name) {
            return PackStatus::Installed;
        }
        self.inner
            .statuses
            .lock()
            .unwrap()
            .get(name)
            .cloned()
            .unwrap_or(PackStatus::NotInstalled)
    }

    fn set_status(&self, name: &str, status: PackStatus) {
        if status != PackStatus::Installed {
            // Installed wins while the marker is present.
            if self.is_installed(name) {
                return;
            }
        }
        self.inner
            .statuses
            .lock()
            .unwrap()
            .insert(name.to_owned(), status);
    }

    pub fn manifest_state(&self) -> ManifestState {
        self.inner.manifest.lock().unwrap().clone()
    }

    pub fn entry(&self, name: &str) -> Option<PackEntry> {
        match &*self.inner.manifest.lock().unwrap() {
            ManifestState::Loaded(manifest) => manifest.entry(name).cloned(),
            _ => None,
        }
    }

    pub fn pack_size(&self, name: &str) -> Option<u64> { self.entry(name).map(|entry| entry.size) }

    /// Start loading the small release manifest in the background.
    pub fn fetch_manifest_async(&self) {
        {
            let mut state = self.inner.manifest.lock().unwrap();
            match &*state {
                ManifestState::Loading | ManifestState::Loaded(_) => return,
                _ => *state = ManifestState::Loading,
            }
        }
        let this = self.clone();
        let spawned = std::thread::Builder::new()
            .name("pack-manifest".to_owned())
            .spawn(move || {
                let result = fetch_manifest();
                let mut state = this.inner.manifest.lock().unwrap();
                *state = match result {
                    Ok(manifest) => ManifestState::Loaded(manifest),
                    Err(message) => ManifestState::Error(message),
                };
            });
        if spawned.is_err() {
            *self.inner.manifest.lock().unwrap() = ManifestState::Error(
                "Could not load the pack list. Check your network connection and try again."
                    .to_owned(),
            );
        }
    }

    /// Fetch the manifest now (used by tests and callers that need it ready).
    pub fn fetch_manifest_blocking(&self) -> Result<(), String> {
        {
            let mut state = self.inner.manifest.lock().unwrap();
            if matches!(&*state, ManifestState::Loaded(_)) {
                return Ok(());
            }
            *state = ManifestState::Loading;
        }
        let result = fetch_manifest();
        let mut state = self.inner.manifest.lock().unwrap();
        match result {
            Ok(manifest) => {
                *state = ManifestState::Loaded(manifest);
                Ok(())
            },
            Err(message) => {
                *state = ManifestState::Error(message.clone());
                Err(message)
            },
        }
    }

    /// Total bytes used by packs, partial downloads and markers.
    pub fn used_bytes(&self) -> u64 { dir_used_bytes(&self.inner.packs_dir) }

    fn part_path(&self, name: &str) -> PathBuf {
        self.inner.packs_dir.join(format!("{name}.part"))
    }

    fn part_len(&self, name: &str) -> u64 {
        fs::metadata(self.part_path(name))
            .map(|meta| meta.len())
            .unwrap_or(0)
    }

    /// Start (or resume) a pack download. The caller handles the Wi-Fi / mobile
    /// data gate and shows the size prompt before calling this.
    pub fn start_download(&self, name: &str) -> Result<(), String> {
        if !OPTIONAL_PACKS.contains(&name) {
            return Err("Unknown asset pack.".to_owned());
        }
        if self.is_installed(name) {
            return Ok(());
        }
        if self.inner.controls.lock().unwrap().contains_key(name) {
            return Ok(());
        }
        let entry = self.entry(name).ok_or_else(|| {
            "The download list is not ready. Check your network connection and try again."
                .to_owned()
        })?;
        if entry.size == 0
            || entry.sha256.len() != 64
            || !entry.url.starts_with("https://")
        {
            return Err("The download list is not valid. Try again later.".to_owned());
        }

        let existing = self.part_len(name);
        // The zip and its unpacked files exist together during extraction, so
        // the peak is the full zip (`existing + remaining`) plus unpacked files.
        check_pack_space(dir_free_bytes(&self.inner.packs_dir), name, &entry)?;

        let control = Arc::new(DownloadControl::new());
        self.inner
            .controls
            .lock()
            .unwrap()
            .insert(name.to_owned(), Arc::clone(&control));
        self.set_status(
            name,
            PackStatus::Downloading {
                downloaded: existing.min(entry.size),
                total: entry.size,
            },
        );

        let total = entry.size;
        let this = self.clone();
        let pack_name = name.to_owned();
        let spawned = std::thread::Builder::new()
            .name(format!("pack-{name}"))
            .spawn(move || this.run_download(pack_name, entry, control));
        if spawned.is_err() {
            self.inner.controls.lock().unwrap().remove(name);
            let message = "Download failed. Check your network connection and try again.".to_owned();
            self.set_status(
                name,
                PackStatus::Failed {
                    message,
                    downloaded: existing,
                    total,
                },
            );
            return Err("Could not start the download. Try again.".to_owned());
        }
        Ok(())
    }

    fn run_download(&self, name: String, entry: PackEntry, control: Arc<DownloadControl>) {
        let part_path = self.part_path(&name);
        let total = entry.size;
        let last_reported = Mutex::new(u64::MAX);
        let outcome = download_file(
            &entry.url,
            &part_path,
            &control,
            total,
            |downloaded| {
                let mut last = last_reported.lock().unwrap();
                if downloaded == total || downloaded.saturating_sub(*last) >= 128 * 1024 {
                    *last = downloaded;
                    self.set_status(
                        &name,
                        PackStatus::Downloading { downloaded, total },
                    );
                }
            },
        );

        let result = match outcome {
            Ok(DownloadOutcome::Completed) => {
                self.set_status(&name, PackStatus::Installing);
                self.install_archive(&name, &entry, &part_path)
            },
            Ok(DownloadOutcome::Paused) => {
                let downloaded = self.part_len(&name).min(total);
                self.set_status(
                    &name,
                    PackStatus::Paused { downloaded, total },
                );
                Ok(())
            },
            Ok(DownloadOutcome::Cancelled) => {
                let _ = fs::remove_file(&part_path);
                self.set_status(&name, PackStatus::NotInstalled);
                Ok(())
            },
            Err(message) => {
                let downloaded = self.part_len(&name).min(total);
                self.set_status(
                    &name,
                    PackStatus::Failed {
                        message,
                        downloaded,
                        total,
                    },
                );
                Ok(())
            },
        };
        if let Err(message) = result {
            let downloaded = self.part_len(&name).min(total);
            self.set_status(
                &name,
                PackStatus::Failed {
                    message,
                    downloaded,
                    total,
                },
            );
        }

        let mut controls = self.inner.controls.lock().unwrap();
        if controls
            .get(&name)
            .is_some_and(|current| Arc::ptr_eq(current, &control))
        {
            controls.remove(&name);
        }
    }

    pub fn pause(&self, name: &str) {
        if let Some(control) = self.inner.controls.lock().unwrap().get(name).cloned() {
            control.pause.store(true, Ordering::Relaxed);
        }
    }

    pub fn cancel(&self, name: &str) {
        if let Some(control) = self.inner.controls.lock().unwrap().get(name).cloned() {
            control.cancel.store(true, Ordering::Relaxed);
            // If the worker already stopped (paused or failed), clean up here.
            if self.inner.controls.lock().unwrap().contains_key(name) {
                return;
            }
        }
        let _ = fs::remove_file(self.part_path(name));
        if !self.is_installed(name) {
            self.set_status(name, PackStatus::NotInstalled);
        }
    }

    /// Delete a pack. If the pack is in use, returns `NeedsConfirmation`
    /// without deleting anything; call again with `confirmed = true` to delete.
    pub fn delete_pack(
        &self,
        name: &str,
        in_use: bool,
        confirmed: bool,
    ) -> Result<DeleteResult, String> {
        if !self.is_installed(name) {
            return Ok(DeleteResult::Deleted);
        }
        if in_use && !confirmed {
            return Ok(DeleteResult::NeedsConfirmation);
        }
        if let Some(control) = self.inner.controls.lock().unwrap().get(name) {
            control.cancel.store(true, Ordering::Relaxed);
        }
        let dir = self.inner.packs_dir.join(name);
        if dir.exists() {
            fs::remove_dir_all(&dir)
                .map_err(|_| "Could not delete the pack. Close the app and try again.".to_owned())?;
        }
        let _ = fs::remove_file(self.part_path(name));
        let _ = fs::remove_dir_all(self.inner.packs_dir.join(format!("{name}.tmp")));
        self.inner.installed.lock().unwrap().remove(name);
        self.set_status(name, PackStatus::NotInstalled);
        self.refresh_overrides();
        Ok(DeleteResult::Deleted)
    }

    fn install_archive(
        &self,
        name: &str,
        entry: &PackEntry,
        part_path: &Path,
    ) -> Result<(), String> {
        let digest = sha256_file(part_path)
            .map_err(|_| "Could not read the downloaded pack. Try again.".to_owned())?;
        if !digest.eq_ignore_ascii_case(&entry.sha256) {
            let _ = fs::remove_file(part_path);
            return Err("Download failed: the file is damaged. Try again.".to_owned());
        }

        let tmp_dir = self.inner.packs_dir.join(format!("{name}.tmp"));
        if tmp_dir.exists() {
            let _ = fs::remove_dir_all(&tmp_dir);
        }
        fs::create_dir_all(&tmp_dir)
            .map_err(|_| "Could not install the pack. Free up space and try again.".to_owned())?;
        if let Err(err) = extract_zip_file(part_path, &tmp_dir) {
            warn!(?err, ?name, "asset pack extraction failed");
            let _ = fs::remove_dir_all(&tmp_dir);
            let _ = fs::remove_file(part_path);
            return Err("Could not install the pack. Try again.".to_owned());
        }

        let final_dir = self.inner.packs_dir.join(name);
        if final_dir.exists() {
            fs::remove_dir_all(&final_dir).map_err(|_| {
                "Could not install the pack. Close the app and try again.".to_owned()
            })?;
        }
        fs::create_dir_all(&final_dir).map_err(|_| {
            "Could not install the pack. Free up space and try again.".to_owned()
        })?;
        fs::rename(&tmp_dir, final_dir.join("assets")).map_err(|_| {
            let _ = fs::remove_dir_all(&tmp_dir);
            "Could not install the pack. Try again.".to_owned()
        })?;
        let marker = InstalledMarker {
            name: name.to_owned(),
            sha256: entry.sha256.clone(),
        };
        let marker_json = serde_json::to_vec_pretty(&marker)
            .map_err(|_| "Could not install the pack. Try again.".to_owned())?;
        fs::write(final_dir.join(".installed.json"), marker_json).map_err(|_| {
            "Could not install the pack. Free up space and try again.".to_owned()
        })?;
        let _ = fs::remove_file(part_path);

        self.inner.installed.lock().unwrap().insert(name.to_owned(), marker);
        self.refresh_overrides();
        self.set_status(name, PackStatus::Installed);
        Ok(())
    }
}

const INSTALL_HEADROOM_BYTES: u64 = 16 * 1024 * 1024;

fn pack_unpacked_bytes(entry: &PackEntry) -> u64 {
    if entry.unpacked_size > 0 {
        entry.unpacked_size
    } else {
        entry.size
    }
}

/// Peak space needed while installing a pack: the zip stays on disk while the
/// unpacked files are written, so both are present at the same time.
fn pack_peak_bytes(entry: &PackEntry) -> u64 {
    entry.size.saturating_add(pack_unpacked_bytes(entry))
}

fn check_pack_space(available: Option<u64>, name: &str, entry: &PackEntry) -> Result<(), String> {
    let needed = pack_peak_bytes(entry).saturating_add(INSTALL_HEADROOM_BYTES);
    if let Some(available) = available
        && available < needed
    {
        return Err(format!(
            "Not enough free space for the {} pack. Installing needs {} free: {} peak ({} download + {} unpacked) + 16 MB spare. Only {} is free. Free up space and try again.",
            display_name(name),
            format_mb(needed),
            format_mb(pack_peak_bytes(entry)),
            format_mb(entry.size),
            format_mb(pack_unpacked_bytes(entry)),
            format_mb(available),
        ));
    }
    Ok(())
}

fn dir_free_bytes(path: &Path) -> Option<u64> {
    #[cfg(target_os = "android")]
    {
        crate::android::free_space_bytes(path)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = path;
        None
    }
}

pub fn dir_used_bytes(dir: &Path) -> u64 {
    fn walk(dir: &Path) -> u64 {
        let Ok(entries) = fs::read_dir(dir) else {
            return 0;
        };
        let mut total = 0;
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.is_dir() {
                total += walk(&path);
            } else if meta.is_file() {
                total += meta.len();
            }
        }
        total
    }
    walk(dir)
}

fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

// ---------------------------------------------------------------------------
// Downloading: HTTPS with plain status and resume support.
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
enum DownloadOutcome {
    Completed,
    Paused,
    Cancelled,
}

#[derive(Debug)]
enum HttpError {
    Paused,
    Cancelled,
    RangeNotSatisfiable,
    Status(u16),
    Other(String),
}

impl HttpError {
    fn plain(self, manifest: bool) -> String {
        match self {
            HttpError::Paused => "Paused".to_owned(),
            HttpError::Cancelled => "Cancelled".to_owned(),
            _ if manifest => {
                "Could not load the pack list. Check your network connection and try again."
                    .to_owned()
            },
            _ => "Download failed. Check your network connection and try again.".to_owned(),
        }
    }
}

trait FetchSink {
    fn on_status(&mut self, status: u16) -> Result<(), HttpError>;
    fn on_chunk(&mut self, chunk: &[u8]) -> Result<(), HttpError>;
}

struct VecSink {
    bytes: Vec<u8>,
}

impl FetchSink for VecSink {
    fn on_status(&mut self, _status: u16) -> Result<(), HttpError> { Ok(()) }

    fn on_chunk(&mut self, chunk: &[u8]) -> Result<(), HttpError> {
        if self.bytes.len() + chunk.len() > 2 * 1024 * 1024 {
            return Err(HttpError::Other("manifest too large".to_owned()));
        }
        self.bytes.extend_from_slice(chunk);
        Ok(())
    }
}

fn fetch_manifest() -> Result<PackManifest, String> {
    let url = manifest_url();
    let control = DownloadControl::new();
    let mut sink = VecSink { bytes: Vec::new() };
    http_fetch(&url, None, &control, &mut sink).map_err(|err| err.plain(true))?;
    let manifest: PackManifest = serde_json::from_slice(&sink.bytes)
        .map_err(|err| {
            warn!(?err, "invalid asset pack manifest");
            "The download list is not valid. Try again later.".to_owned()
        })?;
    Ok(manifest)
}

struct PartSink<'a> {
    part_path: &'a Path,
    existing: u64,
    downloaded: u64,
    file: Option<File>,
    on_progress: &'a mut dyn FnMut(u64),
}

impl FetchSink for PartSink<'_> {
    fn on_status(&mut self, status: u16) -> Result<(), HttpError> {
        let mut out = OpenOptions::new()
            .create(true)
            .write(true)
            .open(self.part_path)
            .map_err(|err| HttpError::Other(err.to_string()))?;
        if status == 206 && self.existing > 0 {
            out.seek(SeekFrom::Start(self.existing))
                .map_err(|err| HttpError::Other(err.to_string()))?;
        } else {
            if self.existing > 0 {
                self.downloaded = 0;
            }
            out.set_len(0)
                .map_err(|err| HttpError::Other(err.to_string()))?;
            out.seek(SeekFrom::Start(0))
                .map_err(|err| HttpError::Other(err.to_string()))?;
        }
        self.file = Some(out);
        Ok(())
    }

    fn on_chunk(&mut self, chunk: &[u8]) -> Result<(), HttpError> {
        if let Some(out) = &mut self.file {
            out.write_all(chunk)
                .map_err(|err| HttpError::Other(err.to_string()))?;
        }
        self.downloaded += chunk.len() as u64;
        (self.on_progress)(self.downloaded);
        Ok(())
    }
}

fn download_file(
    url: &str,
    part_path: &Path,
    control: &DownloadControl,
    total: u64,
    mut on_progress: impl FnMut(u64),
) -> Result<DownloadOutcome, String> {
    let mut retried = false;
    loop {
        if control.should_cancel() {
            return Ok(DownloadOutcome::Cancelled);
        }
        if control.should_pause() {
            return Ok(DownloadOutcome::Paused);
        }
        if let Some(parent) = part_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let existing = fs::metadata(part_path).map(|m| m.len()).unwrap_or(0);
        if existing > total {
            let _ = fs::remove_file(part_path);
        }
        let existing = fs::metadata(part_path).map(|m| m.len()).unwrap_or(0);
        let mut sink = PartSink {
            part_path,
            existing,
            downloaded: existing,
            file: None,
            on_progress: &mut on_progress,
        };
        let result = http_fetch(
            url,
            (existing > 0).then_some(existing),
            control,
            &mut sink,
        );
        let downloaded = sink.downloaded;
        if let Some(out) = &mut sink.file {
            let _ = out.flush();
        }

        match result {
            Ok(()) => {
                if downloaded >= total {
                    return Ok(DownloadOutcome::Completed);
                }
                return Err(
                    "Download stopped early. Try again to resume from where it stopped.".to_owned(),
                );
            },
            Err(HttpError::Paused) => return Ok(DownloadOutcome::Paused),
            Err(HttpError::Cancelled) => return Ok(DownloadOutcome::Cancelled),
            Err(HttpError::RangeNotSatisfiable) if existing > 0 && !retried => {
                let _ = fs::remove_file(part_path);
                retried = true;
            },
            Err(err) => return Err(err.plain(false)),
        }
    }
}

#[derive(Clone, Debug)]
struct ParsedUrl {
    https: bool,
    host: String,
    port: u16,
    path: String,
}

fn parse_url(url: &str) -> Result<ParsedUrl, HttpError> {
    let (scheme, rest) = url
        .split_once("://")
        .ok_or_else(|| HttpError::Other("bad url".to_owned()))?;
    let https = match scheme {
        "https" => true,
        "http" => false,
        _ => return Err(HttpError::Other("unsupported url".to_owned())),
    };
    let (authority, path) = match rest.split_once('/') {
        Some((authority, path)) => (authority, format!("/{path}")),
        None => (rest, "/".to_owned()),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (
            host.to_owned(),
            port.parse::<u16>()
                .map_err(|_| HttpError::Other("bad port".to_owned()))?,
        ),
        None => (
            authority.to_owned(),
            if https { 443 } else { 80 },
        ),
    };
    if host.is_empty() {
        return Err(HttpError::Other("bad host".to_owned()));
    }
    if !https && host != "127.0.0.1" && host != "localhost" {
        return Err(HttpError::Other("plain http is not allowed".to_owned()));
    }
    Ok(ParsedUrl {
        https,
        host,
        port,
        path,
    })
}

fn resolve_url(base: &str, location: &str) -> Result<String, HttpError> {
    if location.starts_with("https://") || location.starts_with("http://") {
        return Ok(location.to_owned());
    }
    let parsed = parse_url(base)?;
    let scheme = if parsed.https { "https" } else { "http" };
    let host = if parsed.host.contains(':') {
        format!("[{}]", parsed.host)
    } else {
        parsed.host.clone()
    };
    if location.starts_with('/') {
        Ok(format!("{scheme}://{host}:{}{location}", parsed.port))
    } else {
        let dir = parsed.path.rsplit_once('/').map(|(dir, _)| dir).unwrap_or("");
        Ok(format!("{scheme}://{host}:{}{dir}/{location}", parsed.port))
    }
}

fn build_tls_config() -> Result<Arc<rustls::ClientConfig>, HttpError> {
    let mut roots = rustls::RootCertStore::empty();
    for cert in webpki_root_certs::TLS_SERVER_ROOT_CERTS {
        let _ = roots.add(cert.clone());
    }
    let config = rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

/// Fetch a URL, following redirects. `on_status` is called before body bytes
/// are delivered (so a caller can truncate a partial file if the server
/// answered 200 instead of 206).
fn http_fetch(
    url: &str,
    range_start: Option<u64>,
    control: &DownloadControl,
    sink: &mut dyn FetchSink,
) -> Result<(), HttpError> {
    let mut current = url.to_owned();
    for _ in 0..6 {
        match http_fetch_once(&current, range_start, control, sink)? {
            FetchOnce::Done => return Ok(()),
            FetchOnce::Redirect(location) => {
                current = resolve_url(&current, &location)?;
            },
        }
    }
    Err(HttpError::Other("too many redirects".to_owned()))
}

enum FetchOnce {
    Done,
    Redirect(String),
}

fn http_fetch_once(
    url: &str,
    range_start: Option<u64>,
    control: &DownloadControl,
    sink: &mut dyn FetchSink,
) -> Result<FetchOnce, HttpError> {
    let parsed = parse_url(url)?;
    let addr = (parsed.host.as_str(), parsed.port)
        .to_socket_addrs()
        .map_err(|err| HttpError::Other(err.to_string()))?
        .next()
        .ok_or_else(|| HttpError::Other("could not resolve host".to_owned()))?;
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(20))
        .map_err(|err| HttpError::Other(err.to_string()))?;
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(30)));

    if parsed.https {
        let config = build_tls_config()?;
        let server_name = rustls::pki_types::ServerName::try_from(parsed.host.clone())
            .map_err(|_| HttpError::Other("bad server name".to_owned()))?;
        let conn = rustls::ClientConnection::new(config, server_name)
            .map_err(|err| HttpError::Other(err.to_string()))?;
        let mut stream = rustls::StreamOwned::new(conn, tcp);
        http_exchange(&mut stream, &parsed, range_start, control, sink)
    } else {
        let mut stream = tcp;
        http_exchange(&mut stream, &parsed, range_start, control, sink)
    }
}

fn http_exchange<S: Read + Write>(
    stream: &mut S,
    parsed: &ParsedUrl,
    range_start: Option<u64>,
    control: &DownloadControl,
    sink: &mut dyn FetchSink,
) -> Result<FetchOnce, HttpError> {
    let host_header = if parsed.port == 443 || parsed.port == 80 {
        parsed.host.clone()
    } else {
        format!("{}:{}", parsed.host, parsed.port)
    };
    let mut request = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: Amalgam-Android\r\nAccept-Encoding: identity\r\nConnection: close\r\n",
        parsed.path, host_header
    );
    if let Some(start) = range_start
        && start > 0
    {
        request.push_str(&format!("Range: bytes={start}-\r\n"));
    }
    request.push_str("\r\n");
    stream
        .write_all(request.as_bytes())
        .map_err(|err| HttpError::Other(err.to_string()))?;
    let _ = stream.flush();

    let mut head = Vec::with_capacity(2048);
    let mut temp = [0u8; 2048];
    const MAX_HEAD: usize = 64 * 1024;
    let header_end = loop {
        if let Some(pos) = find_header_end(&head) {
            break pos;
        }
        if head.len() > MAX_HEAD {
            return Err(HttpError::Other("response header too large".to_owned()));
        }
        let read = stream
            .read(&mut temp)
            .map_err(|err| HttpError::Other(err.to_string()))?;
        if read == 0 {
            return Err(HttpError::Other("connection closed before response".to_owned()));
        }
        head.extend_from_slice(&temp[..read]);
    };

    let head_text = String::from_utf8_lossy(&head[..header_end]).into_owned();
    let body_prefix = head[header_end..].to_vec();
    let mut lines = head_text.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let code = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or_else(|| HttpError::Other("bad response status".to_owned()))?;
    let mut headers = HashMap::new();
    for line in lines {
        if let Some((key, value)) = line.split_once(':') {
            headers.insert(key.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }

    if matches!(code, 301 | 302 | 303 | 307 | 308) {
        if let Some(location) = headers.get("location") {
            return Ok(FetchOnce::Redirect(location.clone()));
        }
        return Err(HttpError::Status(code));
    }
    if code == 416 {
        return Err(HttpError::RangeNotSatisfiable);
    }
    if code != 200 && code != 206 {
        return Err(HttpError::Status(code));
    }
    if control.should_cancel() {
        return Err(HttpError::Cancelled);
    }
    if control.should_pause() {
        return Err(HttpError::Paused);
    }
    sink.on_status(code)?;

    let content_length = headers
        .get("content-length")
        .and_then(|value| value.parse::<u64>().ok());
    let chunked = headers
        .get("transfer-encoding")
        .is_some_and(|value| value.to_ascii_lowercase().contains("chunked"));

    let mut reader = BufReader::new(PrefixReader {
        prefix: body_prefix,
        pos: 0,
        inner: stream,
    });

    if chunked {
        read_chunked_body(&mut reader, control, sink)
    } else if let Some(length) = content_length {
        copy_exact(&mut reader, length, control, sink)
    } else {
        copy_to_end(&mut reader, control, sink)
    }?;

    Ok(FetchOnce::Done)
}

fn find_header_end(bytes: &[u8]) -> Option<usize> {
    bytes
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|pos| pos + 4)
}

struct PrefixReader<'a, S: Read> {
    prefix: Vec<u8>,
    pos: usize,
    inner: &'a mut S,
}

impl<S: Read> Read for PrefixReader<'_, S> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos < self.prefix.len() {
            let remaining = &self.prefix[self.pos..];
            let count = remaining.len().min(buf.len());
            buf[..count].copy_from_slice(&remaining[..count]);
            self.pos += count;
            return Ok(count);
        }
        self.inner.read(buf)
    }
}

fn check_transfer(control: &DownloadControl, transferred: u64, max: Option<u64>) -> Result<(), HttpError> {
    if control.should_cancel() {
        return Err(HttpError::Cancelled);
    }
    if control.should_pause() {
        return Err(HttpError::Paused);
    }
    if let Some(max) = max
        && transferred >= max
    {
        return Err(HttpError::Other("too much data".to_owned()));
    }
    Ok(())
}

fn copy_exact<R: Read>(
    reader: &mut R,
    length: u64,
    control: &DownloadControl,
    sink: &mut dyn FetchSink,
) -> Result<(), HttpError> {
    let mut remaining = length;
    let mut buffer = [0u8; 64 * 1024];
    while remaining > 0 {
        check_transfer(control, length - remaining, None)?;
        let to_read = remaining.min(buffer.len() as u64) as usize;
        let read = reader
            .read(&mut buffer[..to_read])
            .map_err(|err| HttpError::Other(err.to_string()))?;
        if read == 0 {
            return Err(HttpError::Other("connection closed early".to_owned()));
        }
        check_transfer(control, length - remaining, None)?;
        sink.on_chunk(&buffer[..read])?;
        remaining -= read as u64;
    }
    Ok(())
}

fn copy_to_end<R: Read>(
    reader: &mut R,
    control: &DownloadControl,
    sink: &mut dyn FetchSink,
) -> Result<(), HttpError> {
    let mut buffer = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        check_transfer(control, total, Some(8 * 1024 * 1024 * 1024))?;
        let read = reader
            .read(&mut buffer)
            .map_err(|err| HttpError::Other(err.to_string()))?;
        if read == 0 {
            break;
        }
        total += read as u64;
        sink.on_chunk(&buffer[..read])?;
    }
    Ok(())
}

fn read_chunked_body<R: BufRead>(
    reader: &mut R,
    control: &DownloadControl,
    sink: &mut dyn FetchSink,
) -> Result<(), HttpError> {
    let mut total = 0u64;
    loop {
        check_transfer(control, total, Some(8 * 1024 * 1024 * 1024))?;
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|err| HttpError::Other(err.to_string()))?;
        let size_text = line.trim().split(';').next().unwrap_or("").trim();
        let size = u64::from_str_radix(size_text, 16)
            .map_err(|_| HttpError::Other("bad chunk size".to_owned()))?;
        if size == 0 {
            // Consume optional trailers until the blank line.
            loop {
                let mut trailer = String::new();
                let read = reader
                    .read_line(&mut trailer)
                    .map_err(|err| HttpError::Other(err.to_string()))?;
                if read == 0 || trailer == "\r\n" || trailer == "\n" {
                    break;
                }
            }
            break;
        }
        let mut remaining = size;
        let mut buffer = [0u8; 64 * 1024];
        while remaining > 0 {
            let to_read = remaining.min(buffer.len() as u64) as usize;
            let read = reader
                .read(&mut buffer[..to_read])
                .map_err(|err| HttpError::Other(err.to_string()))?;
            if read == 0 {
                return Err(HttpError::Other("connection closed early".to_owned()));
            }
            total += read as u64;
            sink.on_chunk(&buffer[..read])?;
            remaining -= read as u64;
        }
        let mut crlf = [0u8; 2];
        reader
            .read_exact(&mut crlf)
            .map_err(|err| HttpError::Other(err.to_string()))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Zip extraction (stored and deflate entries, same subset as the APK glue).
// ---------------------------------------------------------------------------

fn read_u16(data: &[u8], offset: usize) -> Option<u16> {
    let bytes: [u8; 2] = data.get(offset..offset + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(bytes))
}

fn read_u32(data: &[u8], offset: usize) -> Option<u32> {
    let bytes: [u8; 4] = data.get(offset..offset + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

fn find_eocd<R: Read + Seek>(reader: &mut R) -> io::Result<(u64, usize)> {
    let file_len = reader.seek(SeekFrom::End(0))?;
    if file_len < 22 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "pack archive is too small",
        ));
    }
    let search_len = file_len.min(22 + 65535);
    let start = file_len - search_len;
    reader.seek(SeekFrom::Start(start))?;
    let mut tail = vec![0u8; search_len as usize];
    reader.read_exact(&mut tail)?;
    let pos = tail
        .windows(4)
        .rposition(|window| window == [0x50, 0x4b, 0x05, 0x06])
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "pack archive has no EOCD"))?;
    let central_offset = read_u32(&tail, pos + 16)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad EOCD offset"))?
        as u64;
    let entry_count = read_u16(&tail, pos + 10)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad EOCD count"))?
        as usize;
    Ok((central_offset, entry_count))
}

fn safe_relative_path(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {},
            _ => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        None
    } else {
        Some(clean)
    }
}

fn extract_zip_file(zip_path: &Path, dest_dir: &Path) -> io::Result<()> {
    let mut reader = File::open(zip_path)?;
    let (central_offset, entry_count) = find_eocd(&mut reader)?;
    reader.seek(SeekFrom::Start(central_offset))?;
    let mut central_header = [0u8; 46];
    for _ in 0..entry_count {
        reader.read_exact(&mut central_header)?;
        if &central_header[0..4] != b"PK\x01\x02" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bad zip central directory entry",
            ));
        }
        let method = read_u16(&central_header, 10).unwrap_or(0xffff);
        let compressed_size = read_u32(&central_header, 20).unwrap_or(0) as u64;
        let name_len = read_u16(&central_header, 28).unwrap_or(0) as usize;
        let extra_len = read_u16(&central_header, 30).unwrap_or(0) as usize;
        let comment_len = read_u16(&central_header, 32).unwrap_or(0) as usize;
        let local_offset = read_u32(&central_header, 42).unwrap_or(0) as u64;

        let mut name_bytes = vec![0u8; name_len];
        reader.read_exact(&mut name_bytes)?;
        let mut skip = vec![0u8; extra_len + comment_len];
        reader.read_exact(&mut skip)?;
        let name = String::from_utf8_lossy(&name_bytes).replace('\\', "/");
        let Some(relative) = safe_relative_path(&name) else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unsafe path in pack archive: {name}"),
            ));
        };
        let out_path = dest_dir.join(&relative);
        if name.ends_with('/') {
            fs::create_dir_all(&out_path)?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let current_pos = reader.stream_position()?;
        reader.seek(SeekFrom::Start(local_offset))?;
        let mut local_header = [0u8; 30];
        reader.read_exact(&mut local_header)?;
        if &local_header[0..4] != b"PK\x03\x04" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bad zip local header",
            ));
        }
        let local_name_len = read_u16(&local_header, 26).unwrap_or(0) as u64;
        let local_extra_len = read_u16(&local_header, 28).unwrap_or(0) as u64;
        reader.seek(SeekFrom::Start(
            local_offset + 30 + local_name_len + local_extra_len,
        ))?;

        let mut output = File::create(&out_path)?;
        match method {
            0 => {
                let mut remaining = compressed_size;
                let mut buffer = [0u8; 64 * 1024];
                while remaining > 0 {
                    let to_read = remaining.min(buffer.len() as u64) as usize;
                    reader.read_exact(&mut buffer[..to_read])?;
                    output.write_all(&buffer[..to_read])?;
                    remaining -= to_read as u64;
                }
            },
            8 => {
                let mut decoder =
                    DeflateDecoder::new(std::io::Read::by_ref(&mut reader).take(compressed_size));
                io::copy(&mut decoder, &mut output)?;
            },
            other => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unsupported zip method {other} for {name}"),
                ));
            },
        }
        reader.seek(SeekFrom::Start(current_pos))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        net::TcpListener,
        sync::atomic::AtomicUsize,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(tag: &str) -> Self {
            static COUNTER: AtomicUsize = AtomicUsize::new(0);
            let unique = format!(
                "amalgam-pack-test-{tag}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
                    + COUNTER.fetch_add(1, Ordering::Relaxed) as u128
            );
            let path = std::env::temp_dir().join(unique);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path { &self.0 }
    }

    impl Drop for TestDir {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    /// Minimal stored zip writer for tests (no compression).
    fn stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        let mut offset = 0u32;
        for (name, data) in entries {
            let name_bytes = name.as_bytes();
            let size = data.len() as u32;
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&0u32.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(data);

            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&size.to_le_bytes());
            central.extend_from_slice(&size.to_le_bytes());
            central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name_bytes);

            offset += 30 + name_bytes.len() as u32 + size;
        }
        let central_offset = out.len() as u32;
        let central_size = central.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&central_size.to_le_bytes());
        out.extend_from_slice(&central_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    fn sha256_bytes(bytes: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        hex::encode(hasher.finalize())
    }

    #[test]
    fn manifest_parses_name_size_sha256_and_url() {
        let manifest: PackManifest = serde_json::from_str(
            r#"{
                "version": 1,
                "packs": [
                    {
                        "name": "music",
                        "size": 255492344,
                        "unpacked_size": 260155178,
                        "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                        "url": "https://github.com/example/repo/releases/download/v1/music.zip"
                    }
                ]
            }"#,
        )
        .unwrap();
        let entry = manifest.entry("music").unwrap();
        assert_eq!(entry.size, 255492344);
        assert_eq!(entry.unpacked_size, 260155178);
        assert_eq!(entry.sha256.len(), 64);
        assert!(entry.url.ends_with("/music.zip"));
    }

    #[test]
    fn wifi_only_blocks_mobile_and_warns_when_off() {
        assert_eq!(download_gate(true, true), DownloadGate::BlockedWifiOnly);
        assert_eq!(download_gate(false, true), DownloadGate::WarnMobileData);
        assert_eq!(download_gate(true, false), DownloadGate::Allowed);
        assert_eq!(download_gate(false, false), DownloadGate::Allowed);
    }

    #[test]
    fn pack_delete_asks_first_when_in_use() {
        let usage = PackUsage {
            music_enabled: true,
            non_english_language: true,
            in_world: true,
        };
        assert!(pack_in_use(PACK_MUSIC, usage));
        assert!(pack_in_use(PACK_EXTRA_LANGUAGES, usage));
        assert!(pack_in_use(PACK_HIGH_RES_TEXTURES, usage));
        assert!(pack_in_use(PACK_WORLD_MAPS, usage));
        assert!(!pack_in_use(PACK_MUSIC, PackUsage::default()));
    }

    #[test]
    fn delete_in_use_pack_requires_confirmation_then_frees_space() {
        let dir = TestDir::new("delete");
        let manager = PackManager::open(dir.path().join("packs"));
        let zip = stored_zip(&[("voxygen/i18n/de/common.ftl", b"common-okay = OK\n")]);
        let entry = PackEntry {
            name: PACK_EXTRA_LANGUAGES.to_owned(),
            size: zip.len() as u64,
            unpacked_size: zip.len() as u64,
            sha256: sha256_bytes(&zip),
            url: "https://example.invalid/extra_languages.zip".to_owned(),
        };
        let part = manager.part_path(PACK_EXTRA_LANGUAGES);
        fs::write(&part, &zip).unwrap();
        manager.install_archive(PACK_EXTRA_LANGUAGES, &entry, &part).unwrap();
        assert!(manager.is_installed(PACK_EXTRA_LANGUAGES));
        let used = manager.used_bytes();
        assert!(used > 0);
        assert!(dir.path().join("packs/extra_languages/assets/voxygen/i18n/de/common.ftl").is_file());

        assert_eq!(
            manager.delete_pack(PACK_EXTRA_LANGUAGES, true, false).unwrap(),
            DeleteResult::NeedsConfirmation
        );
        assert!(manager.is_installed(PACK_EXTRA_LANGUAGES));
        assert!(manager.used_bytes() > 0);

        assert_eq!(
            manager.delete_pack(PACK_EXTRA_LANGUAGES, true, true).unwrap(),
            DeleteResult::Deleted
        );
        assert!(!manager.is_installed(PACK_EXTRA_LANGUAGES));
        assert_eq!(manager.used_bytes(), 0);
    }

    #[test]
    fn damaged_checksum_is_rejected_and_partial_removed() {
        let dir = TestDir::new("checksum");
        let manager = PackManager::open(dir.path().join("packs"));
        let zip = stored_zip(&[("voxygen/audio/soundtrack/title.ogg", b"ogg")]);
        let entry = PackEntry {
            name: PACK_MUSIC.to_owned(),
            size: zip.len() as u64,
            unpacked_size: zip.len() as u64,
            sha256: "0".repeat(64),
            url: "https://example.invalid/music.zip".to_owned(),
        };
        let part = manager.part_path(PACK_MUSIC);
        fs::write(&part, &zip).unwrap();
        let err = manager.install_archive(PACK_MUSIC, &entry, &part).unwrap_err();
        assert!(err.contains("damaged"));
        assert!(!manager.is_installed(PACK_MUSIC));
        assert!(!part.exists());
    }

    #[test]
    fn zip_extraction_rejects_parent_paths() {
        let dir = TestDir::new("traversal");
        let zip_path = dir.path().join("bad.zip");
        let zip = stored_zip(&[("../escape.txt", b"no")]);
        fs::write(&zip_path, zip).unwrap();
        let out = dir.path().join("out");
        fs::create_dir_all(&out).unwrap();
        assert!(extract_zip_file(&zip_path, &out).is_err());
        assert!(!dir.path().join("escape.txt").exists());
    }

    #[test]
    fn pack_install_and_storage_count_include_partials() {
        let dir = TestDir::new("storage");
        let manager = PackManager::open(dir.path().join("packs"));
        fs::write(manager.part_path(PACK_WORLD_MAPS), vec![7u8; 1024]).unwrap();
        assert!(manager.used_bytes() >= 1024);
        fs::remove_file(manager.part_path(PACK_WORLD_MAPS)).unwrap();
        assert_eq!(manager.used_bytes(), 0);
    }

    #[test]
    fn peak_space_check_uses_zip_plus_unpacked_and_reports_clear_message() {
        let entry = PackEntry {
            name: PACK_MUSIC.to_owned(),
            size: 255_492_344,
            unpacked_size: 260_155_178,
            sha256: "0".repeat(64),
            url: "https://example.invalid/music.zip".to_owned(),
        };
        // Music peak: 243.7 MB zip + 248.1 MB unpacked = 491.8 MB, plus 16 MB spare.
        assert_eq!(pack_peak_bytes(&entry), 515_647_522);
        assert!(check_pack_space(Some(100_000_000), PACK_MUSIC, &entry).is_err());
        let needed = pack_peak_bytes(&entry) + INSTALL_HEADROOM_BYTES;
        assert!(check_pack_space(Some(needed), PACK_MUSIC, &entry).is_ok());
        assert!(check_pack_space(None, PACK_MUSIC, &entry).is_ok());
        let err = check_pack_space(Some(needed - 1), PACK_MUSIC, &entry).unwrap_err();
        assert!(err.contains("Not enough free space for the Music pack"), "{err}");
        assert!(err.contains("507.8 MB free"), "{err}");
        assert!(err.contains("491.8 MB peak"), "{err}");
        assert!(err.contains("243.7 MB download"), "{err}");
        assert!(err.contains("248.1 MB unpacked"), "{err}");
        assert!(err.contains("16 MB spare"), "{err}");
        assert!(err.contains("is free"), "{err}");

        // Older manifests have no unpacked_size: fall back to the zip size.
        let old = PackEntry {
            unpacked_size: 0,
            ..entry
        };
        assert_eq!(pack_peak_bytes(&old), 510_984_688);
    }

    #[test]
    fn progress_fraction_is_clamped() {
        let status = PackStatus::Downloading {
            downloaded: 25,
            total: 100,
        };
        assert!((status.progress_fraction() - 0.25).abs() < 0.001);
        let over = PackStatus::Downloading {
            downloaded: 200,
            total: 100,
        };
        assert_eq!(over.progress_fraction(), 1.0);
        assert_eq!(PackStatus::NotInstalled.progress_fraction(), 0.0);
        assert_eq!(PackStatus::Installed.progress_fraction(), 1.0);
    }

    #[test]
    fn resume_download_uses_range_and_keeps_partial_edge() {
        let dir = TestDir::new("resume");
        let part = dir.path().join("music.part");
        fs::write(&part, b"hello").unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let _ = sock.set_read_timeout(Some(Duration::from_secs(5)));
            let mut request = Vec::new();
            let mut buf = [0u8; 1024];
            while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                let read = sock.read(&mut buf).unwrap();
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&buf[..read]);
            }
            let text = String::from_utf8_lossy(&request).to_ascii_lowercase();
            assert!(text.contains("range: bytes=5-"), "request was: {text}");
            let body = b" world";
            write!(
                sock,
                "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes 5-10/11\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            sock.write_all(body).unwrap();
        });

        let control = DownloadControl::new();
        let url = format!("http://{addr}/music.zip");
        let outcome = download_file(&url, &part, &control, 11, |_| {}).unwrap();
        server.join().unwrap();
        assert_eq!(outcome, DownloadOutcome::Completed);
        assert_eq!(fs::read(&part).unwrap(), b"hello world");
    }

    #[test]
    fn paused_download_keeps_partial_file() {
        let dir = TestDir::new("pause");
        let part = dir.path().join("music.part");
        fs::write(&part, b"abc").unwrap();
        let control = DownloadControl::new();
        control.pause.store(true, Ordering::Relaxed);
        let outcome = download_file(
            "http://127.0.0.1:9/never-connected.zip",
            &part,
            &control,
            100,
            |_| {},
        )
        .unwrap();
        assert_eq!(outcome, DownloadOutcome::Paused);
        assert_eq!(fs::read(&part).unwrap(), b"abc");
    }
}
