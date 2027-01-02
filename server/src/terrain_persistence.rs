use atomicwrites::{AtomicFile, OverwriteBehavior};
use bincode::{
    config::legacy,
    error::DecodeError,
    serde::{decode_from_std_read, encode_to_vec},
};
use common::{
    engine::save_io,
    terrain::{Block, TerrainChunk},
    vol::{RectRasterableVol, WriteVol},
};
use hashbrown::{HashMap, HashSet};
use schnellru::{Limiter, LruMap};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    any::{Any, type_name},
    fs::{self, File, OpenOptions},
    io::{self, Read as _, Seek as _, SeekFrom, Write as _},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tracing::{debug, error, info, warn};
use vek::*;

const MAX_BLOCK_CACHE: usize = 64_000_000;
const JOURNAL_MAGIC: &[u8; 4] = b"AMED";
const JOURNAL_VERSION: u16 = 1;
const JOURNAL_HEADER_SIZE: usize = 14;
const MAX_JOURNAL_RECORD_SIZE: usize = 16 * 1024 * 1024;
const TERRAIN_SCHEMA_VERSION: u32 = 1;
/// Current version of the world manifest file (`world.ron`). Version 1 files
/// did not always carry the field, so a missing field means version 1.
const MANIFEST_VERSION: u32 = 2;

#[derive(Clone, Serialize, Deserialize)]
struct ChunkSnapshot {
    schema_version: u32,
    sequence: u64,
    chunk: Chunk,
}

fn checksum(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & 0_u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

/// Stable identity and schema information for one persisted world.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct TerrainManifest {
    #[serde(default = "legacy_manifest_version")]
    schema_version: u32,
    world_id: common::uuid::Uuid,
    legacy_import_complete: bool,
}

fn legacy_manifest_version() -> u32 { 1 }

/// An inventory change coupled to a terrain edit.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InventoryDelta {
    pub slot: u32,
    pub item_definition: String,
    /// Positive values add items; negative values consume them.
    pub amount: i32,
}

/// A single before/after terrain change in a durable edit record.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct BlockMutation {
    pub pos: Vec3<i32>,
    pub before: Block,
    pub after: Block,
}

/// A durable, ordered set of terrain changes and its optional inventory cost.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TerrainEditRecord {
    pub world_id: common::uuid::Uuid,
    pub sequence: u64,
    pub actor: String,
    pub character_id: Option<i64>,
    pub timestamp_millis: u64,
    pub blocks: Vec<BlockMutation>,
    pub inventory_delta: Option<InventoryDelta>,
}

/// Retention and size limits for the terrain edit journal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerrainJournalLimits {
    /// Records older than this many milliseconds are pruned when possible.
    pub retention_millis: u64,
    /// Maximum number of records kept in the journal.
    pub max_records: u64,
    /// Maximum journal file size in bytes.
    pub max_bytes: u64,
}

impl Default for TerrainJournalLimits {
    fn default() -> Self {
        Self {
            retention_millis: 7 * 24 * 60 * 60 * 1_000,
            max_records: 100_000,
            max_bytes: 64 * 1024 * 1024,
        }
    }
}

impl From<&crate::settings::PlayerEditLimits> for TerrainJournalLimits {
    fn from(limits: &crate::settings::PlayerEditLimits) -> Self {
        Self {
            retention_millis: limits.journal_retention_hours.saturating_mul(3_600_000),
            max_records: limits.max_stored_edits.max(1),
            max_bytes: limits.max_journal_bytes.max(1),
        }
    }
}

/// Summary of one journal compaction pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JournalPruneReport {
    pub pruned_records: usize,
    pub remaining_records: usize,
    pub refreshed_chunks: usize,
    pub bytes_before: u64,
    pub bytes_after: u64,
}

/// Plan for an actor-aware rollback of stored terrain edits.
#[derive(Clone, Debug)]
pub struct RollbackPreview {
    /// Cells that can be restored, in rollback order.
    pub mutations: Vec<BlockMutation>,
    /// Cells skipped because the current block no longer matches the recorded
    /// after-state of the matching edit.
    pub conflicts: usize,
    /// Matching edits that cannot be reverted because history is missing.
    pub unavailable: usize,
    /// Actor filter used to build this preview.
    pub actor: Option<String>,
    /// Region filter used to build this preview.
    pub region: Option<Aabb<i32>>,
    /// Only edits at or after this Unix timestamp in milliseconds are included.
    pub since_millis: u64,
}

/// Result of committing a rollback.
#[derive(Clone, Debug, Default)]
pub struct RollbackResult {
    /// Sequence number of the rollback audit record.
    pub sequence: u64,
    /// Number of cells restored.
    pub reverted: usize,
    /// Matching edits skipped because of later edits.
    pub conflicts: usize,
    /// Restored cells to apply to live terrain.
    pub mutations: Vec<BlockMutation>,
}

/// Failures that prevent a terrain edit from being acknowledged.
#[derive(Debug)]
pub enum TerrainEditError {
    Io(io::Error),
    InvalidJournal(String),
    WrongWorld,
    StorageUnavailable,
}

impl std::fmt::Display for TerrainEditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "terrain storage I/O failed: {error}"),
            Self::InvalidJournal(message) => write!(f, "invalid terrain journal: {message}"),
            Self::WrongWorld => write!(f, "terrain edit belongs to a different world"),
            Self::StorageUnavailable => write!(f, "terrain storage is unavailable"),
        }
    }
}

impl std::error::Error for TerrainEditError {}

impl From<io::Error> for TerrainEditError {
    fn from(error: io::Error) -> Self { Self::Io(error) }
}

pub struct TerrainPersistence {
    path: PathBuf,
    world_id: common::uuid::Uuid,
    journal: Option<File>,
    journal_bytes: u64,
    limits: TerrainJournalLimits,
    records: Vec<TerrainEditRecord>,
    next_sequence: u64,
    storage_failed: bool,
    chunks: HashMap<Vec2<i32>, LoadedChunk>,
    /// A cache of recently unloaded chunks
    cached_chunks: LruMap<Vec2<i32>, (Chunk, u64), ByBlockLimiter>,
}

/// Wrapper over a [`Chunk`] that keeps track of modifications
#[derive(Default)]
pub struct LoadedChunk {
    chunk: Chunk,
    modified: bool,
    snapshot_sequence: u64,
}

impl TerrainPersistence {
    /// Create a new terrain persistence system using the given data directory.
    ///
    /// If the `VELOREN_TERRAIN` environment variable is set, this will be used
    /// as the persistence directory instead.
    pub fn new(mut data_dir: PathBuf, limits: TerrainJournalLimits) -> Self {
        let root = std::env::var("VELOREN_TERRAIN")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                data_dir.push("terrain");
                data_dir
            });

        fs::create_dir_all(&root).unwrap_or_else(|error| {
            panic!(
                "Failed to create terrain persistence directory {}: {error}",
                root.display()
            )
        });

        let manifest_path = root.join("world.ron");
        let manifest = if manifest_path.exists() {
            let (bytes, used_backup) = save_io::read_save_with_backup(&manifest_path)
                .unwrap_or_else(|error| {
                    panic!("Failed to load terrain manifest: {error}");
                });
            let parsed = ron::de::from_bytes::<TerrainManifest>(&bytes);
            let (parsed, repaired_from_backup) = match parsed {
                Ok(manifest) => (Ok(manifest), used_backup),
                Err(main_error) if !used_backup => {
                    // The main manifest is corrupt. Try the backup copy once,
                    // and put it back as the main file if it is valid.
                    let backup_path = save_io::backup_path(&manifest_path);
                    if backup_path.exists() {
                        let backup_bytes = save_io::read_save(&backup_path).unwrap_or_else(|error| {
                            panic!("Failed to load terrain manifest backup: {error}");
                        });
                        match ron::de::from_bytes::<TerrainManifest>(&backup_bytes) {
                            Ok(manifest) => {
                                warn!(
                                    "Terrain manifest {} is invalid ({main_error}); restored backup {}",
                                    manifest_path.display(),
                                    backup_path.display()
                                );
                                save_io::write_save_atomic(&manifest_path, &backup_bytes, false)
                                    .unwrap_or_else(|error| {
                                        panic!("Failed to restore terrain manifest backup: {error}");
                                    });
                                (Ok(manifest), false)
                            }
                            Err(_) => (Err(main_error), false),
                        }
                    } else {
                        (Err(main_error), false)
                    }
                }
                Err(main_error) => (Err(main_error), false),
            };
            let manifest = parsed.unwrap_or_else(|error| {
                panic!(
                    "Terrain manifest {} is invalid; refusing to create a different world: {error}",
                    manifest_path.display()
                )
            });
            if repaired_from_backup {
                warn!(
                    "Terrain manifest {} was unreadable; loaded backup {}",
                    manifest_path.display(),
                    save_io::backup_path(&manifest_path).display()
                );
                save_io::write_save_atomic(&manifest_path, &bytes, false).unwrap_or_else(|error| {
                    panic!("Failed to restore terrain manifest backup: {error}");
                });
            }
            manifest
        } else {
            let manifest = TerrainManifest {
                schema_version: MANIFEST_VERSION,
                world_id: common::uuid::Uuid::new_v4(),
                legacy_import_complete: false,
            };
            Self::write_manifest(&manifest_path, &manifest).unwrap_or_else(|error| {
                panic!("Failed to create terrain manifest: {error}");
            });
            manifest
        };
        if manifest.schema_version > MANIFEST_VERSION {
            panic!(
                "Terrain manifest {} has schema version {} but this build only supports {}; \
                 refusing to change the save",
                manifest_path.display(),
                manifest.schema_version,
                MANIFEST_VERSION
            );
        }
        // Safe migration: an old manifest keeps its world id and import flag.
        // Missing version numbers are read as version 1 and upgraded in place.
        let mut manifest = manifest;
        if manifest.schema_version < MANIFEST_VERSION {
            let from = manifest.schema_version;
            manifest.schema_version = MANIFEST_VERSION;
            Self::write_manifest(&manifest_path, &manifest).unwrap_or_else(|error| {
                panic!("Failed to migrate terrain manifest: {error}");
            });
            info!(
                "Migrated terrain manifest from version {} to {}",
                from, MANIFEST_VERSION
            );
        }

        let path = root.join(manifest.world_id.to_string());
        fs::create_dir_all(&path).unwrap_or_else(|error| {
            panic!(
                "Failed to create world terrain directory {}: {error}",
                path.display()
            )
        });
        if !manifest.legacy_import_complete {
            Self::import_legacy_chunks(&root, &path).unwrap_or_else(|error| {
                panic!("Failed to import existing terrain chunk files: {error}");
            });
            manifest.legacy_import_complete = true;
            Self::write_manifest(&manifest_path, &manifest).unwrap_or_else(|error| {
                panic!("Failed to mark terrain migration complete: {error}");
            });
        }

        let journal_path = path.join("edit.journal");
        let mut journal = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(&journal_path)
            .unwrap_or_else(|error| {
                panic!(
                    "Failed to open terrain edit journal {}: {error}",
                    journal_path.display()
                )
            });
        let records = Self::read_journal(&mut journal, manifest.world_id).unwrap_or_else(|error| {
            panic!(
                "Failed to replay terrain edit journal {}: {error}",
                journal_path.display()
            )
        });
        let next_sequence = records.last().map_or(1, |record| record.sequence + 1);
        let journal_bytes = journal.seek(SeekFrom::End(0)).unwrap_or(0);

        info!("Using {:?} as the terrain persistence path", path);

        let mut persistence = Self {
            path,
            world_id: manifest.world_id,
            journal: Some(journal),
            journal_bytes,
            limits,
            records,
            next_sequence,
            storage_failed: false,
            chunks: HashMap::default(),
            cached_chunks: LruMap::new(ByBlockLimiter::new(MAX_BLOCK_CACHE)),
        };
        persistence.maybe_prune(Self::now_millis());
        persistence
    }

    fn write_manifest(path: &Path, manifest: &TerrainManifest) -> io::Result<()> {
        let bytes = ron::ser::to_string_pretty(manifest, ron::ser::PrettyConfig::default())
            .map_err(|error| {
                io::Error::other(format!(
                    "could not encode terrain manifest {}: {error}",
                    path.display()
                ))
            })?
            .into_bytes();
        // Atomic temp-file write plus rotating backups (`world.ron.bak`,
        // `.bak.1` ... `.bak.4`) so a bad save or migration can be undone.
        let outcome = save_io::write_save_rotating(path, &bytes)?;
        if let Some(line) = outcome.log_line {
            info!("{line}");
        }
        Ok(())
    }

    fn import_legacy_chunks(root: &Path, world_path: &Path) -> io::Result<()> {
        let entries = fs::read_dir(root)?;
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if !name.starts_with("chunk_") || !name.ends_with(".dat") || !path.is_file() {
                continue;
            }

            let destination = world_path.join(name);
            if destination.exists() {
                let bytes = fs::read(&destination)?;
                if Chunk::deserialize_from(io::Cursor::new(bytes)).is_some() {
                    continue;
                }
                warn!(
                    ?destination,
                    "Preserved an invalid imported terrain chunk and imported it again"
                );
                Self::preserve_bad_snapshot(&destination);
            }
            let bytes = match fs::read(&path) {
                Ok(bytes) => bytes,
                Err(error) => {
                    warn!(
                        ?error,
                        ?path,
                        "Skipping unreadable legacy terrain chunk during import"
                    );
                    continue;
                },
            };
            let Some(chunk) = Chunk::deserialize_from(io::Cursor::new(bytes)) else {
                warn!(
                    ?path,
                    "Skipping invalid legacy terrain chunk during import; the source file is kept"
                );
                continue;
            };
            let encoded = encode_to_vec::<version::Current, _>(chunk.prepare_raw(), legacy())
                .map_err(io::Error::other)?;
            AtomicFile::new(&destination, OverwriteBehavior::AllowOverwrite)
                .write(|file| file.write_all(&encoded))?;
            let imported = fs::read(&destination)?;
            if Chunk::deserialize_from(io::Cursor::new(imported)).is_none() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "imported terrain chunk {} could not be reopened",
                        path.display()
                    ),
                ));
            }
        }
        Ok(())
    }

    fn read_journal(
        journal: &mut File,
        world_id: common::uuid::Uuid,
    ) -> Result<Vec<TerrainEditRecord>, TerrainEditError> {
        journal.seek(SeekFrom::Start(0))?;
        let mut bytes = Vec::new();
        journal.read_to_end(&mut bytes)?;
        let mut records = Vec::new();
        let mut offset = 0;
        let mut expected_sequence: Option<u64> = None;
        while offset < bytes.len() {
            if bytes.len() - offset < JOURNAL_HEADER_SIZE {
                warn!("Ignoring a truncated final terrain journal header");
                break;
            }
            let header = &bytes[offset..offset + JOURNAL_HEADER_SIZE];
            if &header[..4] != JOURNAL_MAGIC {
                return Err(TerrainEditError::InvalidJournal(format!(
                    "bad record magic at byte {offset}"
                )));
            }
            let version = u16::from_le_bytes([header[4], header[5]]);
            if version != JOURNAL_VERSION {
                return Err(TerrainEditError::InvalidJournal(format!(
                    "unsupported record version {version}"
                )));
            }
            let length = u32::from_le_bytes(header[6..10].try_into().unwrap()) as usize;
            let expected_checksum = u32::from_le_bytes(header[10..14].try_into().unwrap());
            if length > MAX_JOURNAL_RECORD_SIZE {
                return Err(TerrainEditError::InvalidJournal(format!(
                    "record length {length} exceeds the limit"
                )));
            }
            let end = offset + JOURNAL_HEADER_SIZE + length;
            if end > bytes.len() {
                warn!("Ignoring a truncated final terrain journal record");
                break;
            }
            let payload = &bytes[offset + JOURNAL_HEADER_SIZE..end];
            if checksum(payload) != expected_checksum {
                if end == bytes.len() {
                    warn!(
                        offset,
                        "Ignoring a final terrain journal record with a checksum mismatch"
                    );
                    break;
                }
                return Err(TerrainEditError::InvalidJournal(format!(
                    "checksum mismatch at byte {offset}"
                )));
            }
            let (record, consumed) = match bincode::serde::decode_from_slice::<TerrainEditRecord, _>(
                payload,
                legacy(),
            ) {
                Ok(decoded) => decoded,
                Err(error) if end == bytes.len() => {
                    warn!(
                        ?error,
                        offset, "Ignoring an unreadable final terrain journal record"
                    );
                    break;
                },
                Err(error) => {
                    return Err(TerrainEditError::InvalidJournal(error.to_string()));
                },
            };
            if consumed != payload.len() {
                return Err(TerrainEditError::InvalidJournal(format!(
                    "record has {} trailing bytes at byte {offset}",
                    payload.len() - consumed
                )));
            }
            if record.world_id != world_id {
                return Err(TerrainEditError::WrongWorld);
            }
            if record.sequence == 0 {
                return Err(TerrainEditError::InvalidJournal(
                    "sequence 0 is not valid".into(),
                ));
            }
            if let Some(expected) = expected_sequence {
                if record.sequence != expected {
                    return Err(TerrainEditError::InvalidJournal(format!(
                        "expected sequence {expected}, found {}",
                        record.sequence
                    )));
                }
            }
            // The first record may be greater than 1 after an old-record prune.
            expected_sequence = Some(record.sequence + 1);
            records.push(record);
            offset = end;
        }
        if offset != bytes.len() {
            journal.set_len(offset as u64)?;
            journal.sync_all()?;
        }
        journal.seek(SeekFrom::End(0))?;
        Ok(records)
    }

    fn now_millis() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }

    fn chunk_key(pos: Vec3<i32>) -> Vec2<i32> {
        pos.xy()
            .map2(TerrainChunk::RECT_SIZE, |e, size| e.div_euclid(size as i32))
    }

    fn encode_frame(record: &TerrainEditRecord) -> Result<Vec<u8>, TerrainEditError> {
        let payload = encode_to_vec(record, legacy())
            .map_err(|error| TerrainEditError::InvalidJournal(error.to_string()))?;
        if payload.len() > MAX_JOURNAL_RECORD_SIZE {
            return Err(TerrainEditError::InvalidJournal(
                "terrain edit record exceeds the size limit".into(),
            ));
        }
        let mut frame = Vec::with_capacity(JOURNAL_HEADER_SIZE + payload.len());
        frame.extend_from_slice(JOURNAL_MAGIC);
        frame.extend_from_slice(&JOURNAL_VERSION.to_le_bytes());
        frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        frame.extend_from_slice(&checksum(&payload).to_le_bytes());
        frame.extend_from_slice(&payload);
        Ok(frame)
    }

    /// Append an edit durably before applying it to the loaded terrain cache.
    pub fn commit(&mut self, mut record: TerrainEditRecord) -> Result<u64, TerrainEditError> {
        if self.storage_failed {
            return Err(TerrainEditError::StorageUnavailable);
        }
        record.world_id = self.world_id;
        record.sequence = self.next_sequence;
        if record.timestamp_millis == 0 {
            record.timestamp_millis = Self::now_millis();
        }
        let frame = Self::encode_frame(&record)?;
        let write_result = self
            .journal
            .as_mut()
            .ok_or(TerrainEditError::StorageUnavailable)
            .and_then(|journal| {
                journal
                    .write_all(&frame)
                    .and_then(|_| journal.sync_data())
                    .map_err(TerrainEditError::Io)
            });
        if let Err(error) = write_result {
            if matches!(error, TerrainEditError::Io(_)) {
                self.storage_failed = true;
            }
            return Err(error);
        }
        self.journal_bytes = self.journal_bytes.saturating_add(frame.len() as u64);

        let sequence = record.sequence;
        for mutation in &record.blocks {
            self.set_block(mutation.pos, mutation.after, sequence);
        }
        self.records.push(record);
        self.next_sequence += 1;
        self.maybe_prune(Self::now_millis());
        Ok(sequence)
    }

    fn should_prune(&self, now_millis: u64) -> bool {
        if self.records.len() <= 1 {
            return false;
        }
        let cutoff = now_millis.saturating_sub(self.limits.retention_millis);
        self.records[0].timestamp_millis < cutoff
            || self.records.len() as u64 > self.limits.max_records.max(1)
            || self.journal_bytes > self.limits.max_bytes
    }

    fn maybe_prune(&mut self, now_millis: u64) {
        if !self.should_prune(now_millis) {
            return;
        }
        match self.prune_journal(now_millis) {
            Ok(report) if report.pruned_records > 0 => info!(
                pruned_records = report.pruned_records,
                remaining_records = report.remaining_records,
                refreshed_chunks = report.refreshed_chunks,
                bytes_before = report.bytes_before,
                bytes_after = report.bytes_after,
                "Compacted terrain edit journal"
            ),
            Ok(_) => {},
            Err(error) => warn!(?error, "Could not compact terrain edit journal"),
        }
    }

    /// Remove old journal records while keeping rollback working for the
    /// retained window and keeping the journal under its size limits.
    ///
    /// Snapshots for chunks changed by removed records are first advanced to the
    /// latest sequence so their blocks remain after the records are dropped.
    /// The newest record is always kept so replay stays anchored.
    pub fn prune_journal(
        &mut self,
        now_millis: u64,
    ) -> Result<JournalPruneReport, TerrainEditError> {
        let total = self.records.len();
        let bytes_before = self.journal_bytes;
        if total <= 1 {
            return Ok(JournalPruneReport {
                remaining_records: total,
                bytes_after: bytes_before,
                ..Default::default()
            });
        }

        let cutoff = now_millis.saturating_sub(self.limits.retention_millis);
        let mut cut = 0;
        while cut < total - 1 && self.records[cut].timestamp_millis < cutoff {
            cut += 1;
        }
        let max_records = self.limits.max_records.max(1) as usize;
        if total > max_records {
            cut = cut.max(total - max_records);
        }
        if self.journal_bytes > self.limits.max_bytes {
            let mut kept_bytes = 0_u64;
            let mut keep_from = total;
            for index in (0..total).rev() {
                let size = Self::encode_frame(&self.records[index])?.len() as u64;
                let is_newest = index == total - 1;
                if is_newest || kept_bytes.saturating_add(size) <= self.limits.max_bytes {
                    kept_bytes = kept_bytes.saturating_add(size);
                    keep_from = index;
                } else {
                    break;
                }
            }
            cut = cut.max(keep_from);
        }
        cut = cut.min(total - 1);
        if cut == 0 {
            return Ok(JournalPruneReport {
                remaining_records: total,
                bytes_after: bytes_before,
                ..Default::default()
            });
        }

        let latest_sequence = self.latest_sequence();
        let mut affected: HashSet<Vec2<i32>> = HashSet::default();
        for record in &self.records[..cut] {
            for mutation in &record.blocks {
                affected.insert(Self::chunk_key(mutation.pos));
            }
        }
        let mut refreshed_chunks = 0;
        for key in affected {
            let origin = key * TerrainChunk::RECT_SIZE.map(|e| e as i32);
            let chunk = if let Some(loaded) = self.chunks.get(&key) {
                loaded.chunk.clone()
            } else {
                let mut loaded = self.load_chunk_from_disk(key);
                let base_sequence = loaded.snapshot_sequence;
                for record in &self.records {
                    if record.sequence <= base_sequence {
                        continue;
                    }
                    for mutation in &record.blocks {
                        if Self::chunk_key(mutation.pos) == key {
                            loaded.chunk.blocks.insert(mutation.pos - origin, mutation.after);
                        }
                    }
                }
                loaded.chunk
            };
            self.write_snapshot_file(key, &chunk, latest_sequence)?;
            if let Some(loaded) = self.chunks.get_mut(&key) {
                loaded.snapshot_sequence = latest_sequence;
                loaded.modified = false;
            }
            self.cached_chunks.remove(&key);
            refreshed_chunks += 1;
        }

        let mut bytes = Vec::new();
        for record in &self.records[cut..] {
            bytes.extend_from_slice(&Self::encode_frame(record)?);
        }
        let journal_path = self.path.join("edit.journal");
        // Close the append handle before the atomic replace so the rename can
        // replace the old journal on every platform.
        self.journal = None;
        let write_result = AtomicFile::new(&journal_path, OverwriteBehavior::AllowOverwrite)
            .write(|file| file.write_all(&bytes))
            .map_err(|error| match error {
                atomicwrites::Error::Internal(error) | atomicwrites::Error::User(error) => error,
            });
        if let Err(error) = write_result {
            match OpenOptions::new().read(true).append(true).open(&journal_path) {
                Ok(journal) => self.journal = Some(journal),
                Err(reopen_error) => {
                    error!(
                        ?reopen_error,
                        "Could not reopen terrain edit journal after failed compaction"
                    );
                    self.storage_failed = true;
                },
            }
            return Err(TerrainEditError::Io(error));
        }
        let journal = match OpenOptions::new().read(true).append(true).open(&journal_path) {
            Ok(journal) => journal,
            Err(error) => {
                self.storage_failed = true;
                return Err(TerrainEditError::Io(error));
            },
        };
        self.journal = Some(journal);
        let remaining_records = total - cut;
        self.journal_bytes = bytes.len() as u64;
        self.records.drain(..cut);
        Ok(JournalPruneReport {
            pruned_records: cut,
            remaining_records,
            refreshed_chunks,
            bytes_before,
            bytes_after: self.journal_bytes,
        })
    }

    fn write_snapshot_file(
        &self,
        key: Vec2<i32>,
        chunk: &Chunk,
        sequence: u64,
    ) -> Result<(), TerrainEditError> {
        let snapshot = ChunkSnapshot {
            schema_version: TERRAIN_SCHEMA_VERSION,
            sequence,
            chunk: chunk.clone(),
        };
        let bytes = encode_to_vec(snapshot, legacy())
            .map_err(|error| TerrainEditError::InvalidJournal(error.to_string()))?;
        let path = self.snapshot_path_for(key);
        Self::rotate_snapshot_backups(&path);
        AtomicFile::new(&path, OverwriteBehavior::AllowOverwrite)
            .write(|file| file.write_all(&bytes))
            .map_err(|error| match error {
                atomicwrites::Error::Internal(error) | atomicwrites::Error::User(error) => {
                    TerrainEditError::Io(error)
                },
            })
    }

    pub fn world_id(&self) -> common::uuid::Uuid { self.world_id }

    pub fn latest_sequence(&self) -> u64 { self.next_sequence.saturating_sub(1) }

    /// Number of records currently stored in the world journal.
    pub fn record_count(&self) -> u64 { self.records.len() as u64 }

    fn actor_matches(record_actor: &str, filter: &str) -> bool {
        record_actor == filter
            || record_actor
                .strip_prefix(filter)
                .is_some_and(|suffix| suffix.starts_with(':'))
    }

    fn player_actor_parts(actor: &str) -> Option<(&str, &str)> {
        let rest = actor.strip_prefix("player:")?;
        let (uuid, alias) = rest.split_once(':')?;
        (!uuid.is_empty() && !alias.is_empty()).then_some((uuid, alias))
    }

    fn clear_marker_chunks(actor: &str) -> Option<Vec<Vec2<i32>>> {
        let body = actor.strip_prefix("system:clear_chunks:")?;
        body.split(',')
            .map(|pair| {
                let (x, y) = pair.split_once(':')?;
                Some(Vec2::new(x.parse::<i32>().ok()?, y.parse::<i32>().ok()?))
            })
            .collect()
    }

    /// Resolve an offline player name or UUID to a stable journal actor filter
    /// (`player:<uuid>`) using only stored journal records.
    pub fn resolve_player_actor(&self, query: &str) -> Option<String> {
        let query = query.trim();
        if query.is_empty() {
            return None;
        }
        if let Ok(uuid) = common::uuid::Uuid::parse_str(query) {
            return Some(format!("player:{uuid}"));
        }
        let raw = query.strip_prefix("player:").unwrap_or(query);
        if let Ok(uuid) = common::uuid::Uuid::parse_str(raw) {
            return Some(format!("player:{uuid}"));
        }
        if let Some(uuid) = self.records.iter().rev().find_map(|record| {
            let (uuid, alias) = Self::player_actor_parts(&record.actor)?;
            (alias == query).then_some(uuid)
        }) {
            return Some(format!("player:{uuid}"));
        }
        let query_lower = query.to_lowercase();
        self.records.iter().rev().find_map(|record| {
            let (uuid, alias) = Self::player_actor_parts(&record.actor)?;
            (alias.to_lowercase() == query_lower).then(|| format!("player:{uuid}"))
        })
    }

    fn plan_rollback(
        &self,
        actor: Option<&str>,
        region: Option<Aabb<i32>>,
        since_millis: u64,
        live_blocks: Option<&HashMap<Vec3<i32>, Block>>,
    ) -> RollbackPreview {
        // Chunks cleared without per-cell records: older records in these chunks
        // no longer describe the current state and must count as conflicts.
        let mut cleared_chunks: HashMap<Vec2<i32>, u64> = HashMap::default();
        for record in &self.records {
            if let Some(chunks) = Self::clear_marker_chunks(&record.actor) {
                for key in chunks {
                    cleared_chunks
                        .entry(key)
                        .and_modify(|sequence| *sequence = (*sequence).max(record.sequence))
                        .or_insert(record.sequence);
                }
            }
        }

        // Current block for every cell touched by the journal.
        let mut simulated: HashMap<Vec3<i32>, Block> = HashMap::default();
        for record in &self.records {
            for mutation in &record.blocks {
                simulated.insert(mutation.pos, mutation.after);
            }
        }

        // When live terrain is supplied, a rollback only touches a cell when
        // live terrain still equals the journal's current block. Missing live
        // blocks (for example an unloaded chunk) count as a conflict so rollback
        // never overwrites a change it cannot see.
        let mut live_mismatch: HashSet<Vec3<i32>> = HashSet::new();
        if let Some(live) = live_blocks {
            for (pos, current) in &simulated {
                if live.get(pos) != Some(current) {
                    live_mismatch.insert(*pos);
                }
            }
        }

        let mut mutations = Vec::new();
        let mut conflicted_cells: HashSet<Vec3<i32>> = HashSet::new();
        for record in self.records.iter().rev() {
            if Self::clear_marker_chunks(&record.actor).is_some() {
                continue;
            }
            if actor.is_some_and(|actor| !Self::actor_matches(&record.actor, actor)) {
                continue;
            }
            if record.timestamp_millis < since_millis {
                continue;
            }
            for mutation in record.blocks.iter().rev() {
                if region.is_some_and(|region| !region.contains_point(mutation.pos)) {
                    continue;
                }
                if cleared_chunks
                    .get(&Self::chunk_key(mutation.pos))
                    .is_some_and(|clear_sequence| record.sequence < *clear_sequence)
                {
                    conflicted_cells.insert(mutation.pos);
                    continue;
                }
                let current = simulated.get(&mutation.pos).copied();
                if current == Some(mutation.after) && !live_mismatch.contains(&mutation.pos) {
                    simulated.insert(mutation.pos, mutation.before);
                    mutations.push(BlockMutation {
                        pos: mutation.pos,
                        before: mutation.after,
                        after: mutation.before,
                    });
                } else {
                    conflicted_cells.insert(mutation.pos);
                }
            }
        }

        RollbackPreview {
            mutations,
            conflicts: conflicted_cells.len(),
            unavailable: 0,
            actor: actor.map(str::to_owned),
            region,
            since_millis,
        }
    }

    /// Plan an actor-aware rollback without changing the store.
    ///
    /// A cell is reverted only when its current block still equals the
    /// recorded after-state of the matching edit. Later edits to the same cell
    /// are reported as conflicts and stay untouched.
    pub fn preview_rollback(
        &self,
        actor: Option<&str>,
        region: Option<Aabb<i32>>,
        since_millis: u64,
    ) -> RollbackPreview { self.plan_rollback(actor, region, since_millis, None) }

    /// Revalidate a rollback preview against the journal and live terrain,
    /// commit the restored blocks as a new audit record for the administrator,
    /// and return the mutations to apply to live terrain.
    pub fn apply_rollback(
        &mut self,
        preview: &RollbackPreview,
        admin_actor: &str,
        live_blocks: Option<&HashMap<Vec3<i32>, Block>>,
    ) -> Result<RollbackResult, TerrainEditError> {
        let plan = self.plan_rollback(
            preview.actor.as_deref(),
            preview.region,
            preview.since_millis,
            live_blocks,
        );
        if plan.mutations.is_empty() {
            return Ok(RollbackResult {
                sequence: self.latest_sequence(),
                reverted: 0,
                conflicts: plan.conflicts,
                mutations: Vec::new(),
            });
        }
        let reverted = plan
            .mutations
            .iter()
            .map(|mutation| mutation.pos)
            .collect::<HashSet<_>>()
            .len();
        let sequence = self.commit(TerrainEditRecord {
            world_id: common::uuid::Uuid::nil(),
            sequence: 0,
            actor: admin_actor.to_owned(),
            character_id: None,
            timestamp_millis: 0,
            blocks: plan.mutations.clone(),
            inventory_delta: None,
        })?;
        Ok(RollbackResult {
            sequence,
            reverted,
            conflicts: plan.conflicts,
            mutations: plan.mutations,
        })
    }

    pub fn pending_inventory_deltas(
        &self,
        character_id: i64,
        after_sequence: u64,
    ) -> Vec<TerrainEditRecord> {
        self.records
            .iter()
            .filter(|record| {
                record.sequence > after_sequence
                    && record.character_id == Some(character_id)
                    && record.inventory_delta.is_some()
            })
            .cloned()
            .collect()
    }

    /// Apply persistence changes to a newly generated chunk.
    pub fn apply_changes(&mut self, key: Vec2<i32>, terrain_chunk: &mut TerrainChunk) {
        let (snapshot_blocks, snapshot_sequence) = {
            let loaded_chunk = self.load_chunk(key);
            (
                loaded_chunk.chunk.blocks().collect::<Vec<_>>(),
                loaded_chunk.snapshot_sequence,
            )
        };

        for (rpos, new_block) in snapshot_blocks {
            if let Err(error) = terrain_chunk.map(rpos, |_| new_block) {
                warn!(
                    "Could not set block in chunk {:?} with position {:?} (out of bounds?): {:?}",
                    key, rpos, error
                );
            }
        }

        let chunk_origin = key * TerrainChunk::RECT_SIZE.map(|e| e as i32);
        let replayed = self
            .records
            .iter()
            .filter(|record| record.sequence > snapshot_sequence)
            .flat_map(|record| &record.blocks)
            .filter_map(|mutation| {
                let mutation_key = mutation
                    .pos
                    .xy()
                    .map2(TerrainChunk::RECT_SIZE, |e, size| e.div_euclid(size as i32));
                (mutation_key == key).then_some((mutation.pos - chunk_origin, mutation.after))
            })
            .collect::<Vec<_>>();

        let mut applied = Vec::with_capacity(replayed.len());
        for (rpos, block) in replayed {
            if let Err(error) = terrain_chunk.map(rpos, |_| block) {
                warn!(
                    ?key,
                    ?rpos,
                    ?error,
                    "Could not replay terrain edit into chunk"
                );
            } else {
                applied.push((rpos, block));
            }
        }

        let latest_sequence = self.latest_sequence();
        let loaded_chunk = self.load_chunk(key);
        for (rpos, block) in applied {
            loaded_chunk.chunk.blocks.insert(rpos, block);
            loaded_chunk.modified = true;
        }
        loaded_chunk.snapshot_sequence = latest_sequence;
    }

    /// Maintain terrain persistence (writing changes changes back to
    /// filesystem, etc.)
    pub fn maintain(&mut self) {
        let sync_result = self
            .journal
            .as_mut()
            .ok_or_else(|| io::Error::other("terrain edit journal is closed"))
            .and_then(|journal| journal.sync_data());
        if let Err(error) = sync_result {
            self.storage_failed = true;
            error!(?error, "Failed to flush terrain edit journal");
        } else {
            self.storage_failed = false;
            self.maybe_prune(Self::now_millis());
        }
    }

    /// True when the world save folder still accepts new files.
    pub fn save_folder_available(&self) -> bool { save_io::folder_writable(&self.path) }

    /// Flush the world during a clean shutdown.
    ///
    /// If the save folder is not available (removed, read-only or full), the
    /// server does not panic and does not touch any save file. Pending chunks
    /// stay in memory, the caller gets `StorageUnavailable`, and the files on
    /// disk stay exactly as they were.
    pub fn shutdown(&mut self) -> Result<(), TerrainEditError> {
        if !self.save_folder_available() {
            self.storage_failed = true;
            error!(
                path = %self.path.display(),
                "Save folder is unavailable at shutdown; leaving terrain files untouched"
            );
            return Err(TerrainEditError::StorageUnavailable);
        }
        self.flush()?;
        self.unload_all();
        Ok(())
    }

    pub fn flush(&mut self) -> Result<(), TerrainEditError> {
        let sync_result = self
            .journal
            .as_mut()
            .ok_or_else(|| io::Error::other("terrain edit journal is closed"))
            .and_then(|journal| journal.sync_all());
        match sync_result {
            Ok(()) => {
                self.storage_failed = false;
                Ok(())
            },
            Err(error) => {
                self.storage_failed = true;
                Err(TerrainEditError::Io(error))
            },
        }
    }

    fn path_for(&self, key: Vec2<i32>) -> PathBuf {
        let mut path = self.path.clone();
        path.push(format!("chunk_{}_{}.dat", key.x, key.y));
        path
    }

    fn snapshot_path_for(&self, key: Vec2<i32>) -> PathBuf {
        let mut path = self.path.clone();
        path.push(format!("chunk_{}_{}.snapshot", key.x, key.y));
        path
    }

    fn load_chunk(&mut self, key: Vec2<i32>) -> &mut LoadedChunk {
        if !self.chunks.contains_key(&key) {
            let loaded = self.load_chunk_from_disk(key);
            self.chunks.insert(key, loaded);
        }
        self.chunks.get_mut(&key).expect("chunk was just inserted")
    }

    fn load_chunk_from_disk(&mut self, key: Vec2<i32>) -> LoadedChunk {
        let path = self.path_for(key);
        // If the chunk has been recently unloaded and is still cached, dont read it
        // from disk
        if let Some((chunk, snapshot_sequence)) = self.cached_chunks.remove(&key) {
            return LoadedChunk {
                chunk,
                modified: false,
                snapshot_sequence,
            };
        }

        {
            let snapshot_path = self.snapshot_path_for(key);
            if snapshot_path.is_file() {
                let snapshot_result = fs::read(&snapshot_path).and_then(|bytes| {
                    bincode::serde::decode_from_slice::<ChunkSnapshot, _>(&bytes, legacy())
                        .map_err(|error| {
                            io::Error::new(io::ErrorKind::InvalidData, error.to_string())
                        })
                        .and_then(|(snapshot, consumed)| {
                            if consumed == bytes.len()
                                && snapshot.schema_version == TERRAIN_SCHEMA_VERSION
                            {
                                Ok(snapshot)
                            } else {
                                Err(io::Error::new(
                                    io::ErrorKind::InvalidData,
                                    "terrain snapshot schema or length is invalid",
                                ))
                            }
                        })
                });
                match snapshot_result {
                    Ok(snapshot) => {
                        return LoadedChunk {
                            chunk: snapshot.chunk,
                            modified: false,
                            snapshot_sequence: snapshot.sequence,
                        };
                    },
                    Err(error) => {
                        error!(?error, ?snapshot_path, "Could not load terrain snapshot");
                        Self::preserve_bad_snapshot(&snapshot_path);
                    },
                }
            }

            if !path.is_file() {
                return LoadedChunk::default();
            }
            match fs::read(&path) {
                Ok(bytes) => match Chunk::deserialize_from(io::Cursor::new(bytes)) {
                    Some(chunk) => LoadedChunk {
                        chunk,
                        modified: false,
                        snapshot_sequence: 0,
                    },
                    None => {
                        Self::preserve_bad_snapshot(&path);
                        LoadedChunk::default()
                    },
                },
                Err(error) => {
                    error!(?error, ?path, "Failed to read legacy terrain chunk");
                    LoadedChunk::default()
                },
            }
        }
    }

    fn preserve_bad_snapshot(path: &Path) {
        let Some(parent) = path.parent() else {
            return;
        };
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let mut backup = parent.join(format!("{name}.corrupt"));
        let mut index = 1_u32;
        while backup.exists() {
            backup = parent.join(format!("{name}.corrupt.{index}"));
            index += 1;
        }
        if let Err(error) = fs::rename(path, &backup) {
            error!(
                ?error,
                ?path,
                ?backup,
                "Failed to preserve corrupt terrain snapshot"
            );
        } else {
            warn!(?path, ?backup, "Preserved corrupt terrain snapshot");
        }
    }

    pub fn unload_chunk(&mut self, key: Vec2<i32>) {
        if let Some(LoadedChunk {
            chunk,
            modified,
            snapshot_sequence,
        }) = self.chunks.remove(&key)
        {
            if modified || self.cached_chunks.peek(&key).is_none() {
                self.cached_chunks
                    .insert(key, (chunk.clone(), snapshot_sequence));
            }

            // Prevent any uneccesarry IO when nothing in this chunk has changed
            if !modified {
                return;
            }

            let snapshot = ChunkSnapshot {
                schema_version: TERRAIN_SCHEMA_VERSION,
                sequence: snapshot_sequence,
                chunk,
            };
            let bytes = match encode_to_vec(snapshot, legacy()) {
                Err(err) => {
                    error!("Failed to serialize chunk data: {:?}", err);
                    return;
                },
                Ok(bytes) => bytes,
            };

            let path = self.snapshot_path_for(key);
            Self::rotate_snapshot_backups(&path);
            let atomic_file = AtomicFile::new(&path, OverwriteBehavior::AllowOverwrite);
            if let Err(err) = atomic_file.write(|file| file.write_all(&bytes)) {
                error!("Failed to write chunk data to file: {:?}", err);
            }
        }
    }

    fn rotate_snapshot_backups(path: &Path) {
        let backup = |index: u8| {
            let mut path = path.as_os_str().to_owned();
            path.push(format!(".backup.{index}"));
            PathBuf::from(path)
        };
        for index in (2..=3).rev() {
            let source = backup(index - 1);
            if source.is_file() {
                if Self::is_valid_snapshot(&source) {
                    if let Err(error) = fs::copy(&source, backup(index)) {
                        warn!(?error, ?source, "Could not rotate terrain snapshot backup");
                    }
                } else {
                    Self::preserve_bad_snapshot(&source);
                }
            }
        }
        if path.is_file() {
            if Self::is_valid_snapshot(path) {
                if let Err(error) = fs::copy(path, backup(1)) {
                    warn!(?error, ?path, "Could not retain previous terrain snapshot");
                }
            } else {
                Self::preserve_bad_snapshot(path);
            }
        }
    }

    fn is_valid_snapshot(path: &Path) -> bool {
        fs::read(path).is_ok_and(|bytes| {
            bincode::serde::decode_from_slice::<ChunkSnapshot, _>(&bytes, legacy()).is_ok_and(
                |(snapshot, consumed)| {
                    consumed == bytes.len() && snapshot.schema_version == TERRAIN_SCHEMA_VERSION
                },
            )
        })
    }

    /// Clear persisted chunks and add one journal marker so a later offline
    /// rollback does not restore blocks removed by the clear.
    pub fn clear_chunks(&mut self, chunks: &[Vec2<i32>]) {
        if chunks.is_empty() {
            return;
        }
        let marker = format!(
            "system:clear_chunks:{}",
            chunks
                .iter()
                .map(|key| format!("{}:{}", key.x, key.y))
                .collect::<Vec<_>>()
                .join(",")
        );
        let record = TerrainEditRecord {
            world_id: common::uuid::Uuid::nil(),
            sequence: 0,
            actor: marker,
            character_id: None,
            timestamp_millis: 0,
            blocks: Vec::new(),
            inventory_delta: None,
        };
        if let Err(error) = self.commit(record) {
            warn!(
                ?error,
                chunk_count = chunks.len(),
                "Could not journal terrain chunk clear"
            );
        }
        let snapshot_sequence = self.latest_sequence();
        for chunk in chunks {
            self.cached_chunks.remove(chunk);
            self.chunks.insert(*chunk, LoadedChunk {
                chunk: Chunk::default(),
                modified: true,
                snapshot_sequence,
            });
        }
    }

    pub fn clear_chunk(&mut self, chunk: Vec2<i32>) { self.clear_chunks(&[chunk]); }

    pub fn unload_all(&mut self) {
        for key in self.chunks.keys().copied().collect::<Vec<_>>() {
            self.unload_chunk(key);
        }
    }

    fn set_block(&mut self, pos: Vec3<i32>, block: Block, sequence: u64) {
        let key = Self::chunk_key(pos);
        let origin = key * TerrainChunk::RECT_SIZE.map(|e| e as i32);
        if !self.chunks.contains_key(&key) {
            // Load the chunk from its snapshot (or the cache) and replay every
            // journal record newer than that snapshot so the restored state is
            // current even when the chunk is not loaded in the live terrain.
            let mut loaded = self.load_chunk_from_disk(key);
            let base_sequence = loaded.snapshot_sequence;
            for record in &self.records {
                if record.sequence <= base_sequence {
                    continue;
                }
                for mutation in &record.blocks {
                    if Self::chunk_key(mutation.pos) == key {
                        loaded.chunk.blocks.insert(mutation.pos - origin, mutation.after);
                        loaded.modified = true;
                    }
                }
            }
            loaded.snapshot_sequence = self.latest_sequence();
            self.chunks.insert(key, loaded);
        }
        let loaded_chunk = self.chunks.get_mut(&key).expect("chunk was just inserted");
        let old_block = loaded_chunk.chunk.blocks.insert(pos - origin, block);
        if old_block != Some(block) {
            loaded_chunk.modified = true;
        }
        loaded_chunk.snapshot_sequence = sequence;
    }
}

impl Drop for TerrainPersistence {
    fn drop(&mut self) {
        // Never write into a save folder that is gone or not writable: keep
        // the existing files as they are instead of failing halfway.
        if self.save_folder_available() {
            self.unload_all();
        } else if !self.chunks.is_empty() {
            error!(
                path = %self.path.display(),
                "Save folder is unavailable on drop; skipping terrain chunk writes"
            );
        }
    }
}

#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Chunk {
    blocks: HashMap<Vec3<i32>, Block>,
}

impl Chunk {
    fn deserialize_from<R: io::Read + Clone>(reader: R) -> Option<Self> {
        version::try_load(reader)
    }

    fn prepare_raw(self) -> version::Current { self.into() }

    fn blocks(&self) -> impl Iterator<Item = (Vec3<i32>, Block)> + '_ {
        self.blocks.iter().map(|(k, b)| (*k, *b))
    }

    /// Get the number of blocks this chunk contains
    fn len(&self) -> usize { self.blocks.len() }
}

/// LRU limiter that limits by the number of blocks
struct ByBlockLimiter {
    /// Maximum number of blocks that can be contained
    block_limit: usize,
    /// Total number of blocks that are currently contained in the LRU
    counted_blocks: usize,
}

impl Limiter<Vec2<i32>, (Chunk, u64)> for ByBlockLimiter {
    type KeyToInsert<'a> = Vec2<i32>;
    type LinkType = u32;

    fn is_over_the_limit(&self, _length: usize) -> bool { self.counted_blocks > self.block_limit }

    fn on_insert(
        &mut self,
        _length: usize,
        key: Self::KeyToInsert<'_>,
        chunk: (Chunk, u64),
    ) -> Option<(Vec2<i32>, (Chunk, u64))> {
        let chunk_size = chunk.0.len();

        if self.counted_blocks + chunk_size > self.block_limit {
            None
        } else {
            self.counted_blocks += chunk_size;
            Some((key, chunk))
        }
    }

    fn on_replace(
        &mut self,
        _length: usize,
        _old_key: &mut Vec2<i32>,
        _new_key: Self::KeyToInsert<'_>,
        old_chunk: &mut (Chunk, u64),
        new_chunk: &mut (Chunk, u64),
    ) -> bool {
        let old_size = old_chunk.0.len() as isize; // I assume chunks are never larger than a few thousand blocks anyways, cast should be OK
        let new_size = new_chunk.0.len() as isize;
        let new_total = self
            .counted_blocks
            .saturating_add_signed(new_size - old_size);

        if new_total > self.block_limit {
            false
        } else {
            self.counted_blocks = new_total;
            true
        }
    }

    fn on_removed(&mut self, _key: &mut Vec2<i32>, chunk: &mut (Chunk, u64)) {
        self.counted_blocks = self.counted_blocks.saturating_sub(chunk.0.len());
    }

    fn on_cleared(&mut self) { self.counted_blocks = 0; }

    fn on_grow(&mut self, _new_memory_usage: usize) -> bool { true }
}

impl ByBlockLimiter {
    /// Creates a new by-block limit
    fn new(block_limit: usize) -> Self {
        Self {
            block_limit,
            counted_blocks: 0,
        }
    }
}

/// # Adding a new chunk format version
///
/// Chunk formats are designed to be backwards-compatible when loading, but are
/// not required to be backwards-compatible when saving (i.e: we must always be
/// able to load old formats, but we're not required to save old formats because
/// newer formats might contain richer information that is incompatible with an
/// older format).
///
/// The steps for doing this are as follows:
///
/// 1. Create a new 'raw format' type that implements [`Serialize`] and
///    `Deserialize`]. Make sure to add a version field. If in doubt, copy the
///    last raw format and increment the version number wherever it appears.
///    Don't forget to increment the version number in the
///    `serde(deserialize_with = ...}` attribute! Conventionally, these types
///    are named `V{N}` where `{N}` is the number succeeding the previous raw
///    format type.
///
/// 2. Add an implementation of `From<{YourRawFormat}>` for `Chunk`. As before,
///    see previous versions if in doubt.
///
/// 3. Change the type of [`version::Current`] to your new raw format type.
///
/// 4. Add an entry for your raw format at the top of the array in
///    [`version::loaders`].
///
/// 5. Remove the `Serialize` implementation from the previous raw format type:
///    we don't need it any longer!
mod version {
    use super::*;

    /// The newest supported raw format type. This should be changed every time
    /// a new raw format is added.
    // Step [3]
    pub type Current = V3;

    type LoadChunkFn<R> = fn(R) -> Result<Chunk, (&'static str, Box<DecodeError>)>;
    fn loaders<'a, R: io::Read + Clone>() -> &'a [LoadChunkFn<R>] {
        // Step [4]
        &[load_raw::<V3, _>, load_raw::<V2, _>, load_raw::<V1, _>]
    }

    // Convert back to current

    impl From<Chunk> for Current {
        fn from(chunk: Chunk) -> Self {
            Self {
                version: version_magic(3),
                blocks: chunk
                    .blocks
                    .into_iter()
                    .map(|(pos, b)| (pos.x as u8, pos.y as u8, pos.z as i16, b.to_u32()))
                    .collect(),
            }
        }
    }

    /// Version 3 of the raw chunk format.
    #[derive(Serialize, Deserialize)]
    pub struct V3 {
        #[serde(deserialize_with = "version::<_, 3>")]
        pub version: u64,
        pub blocks: Vec<(u8, u8, i16, u32)>,
    }

    impl From<V3> for Chunk {
        fn from(v3: V3) -> Self {
            Self {
                blocks: v3
                    .blocks
                    .into_iter()
                    .map(|(x, y, z, b)| {
                        (
                            Vec3::new(x as i32, y as i32, z as i32),
                            Block::from_u32(b).unwrap_or_else(Block::empty),
                        )
                    })
                    .collect(),
            }
        }
    }

    /// Version 2 of the raw chunk format.
    #[derive(Deserialize)]
    pub struct V2 {
        #[serde(deserialize_with = "version::<_, 2>")]
        pub version: u64,
        pub blocks: Vec<(u8, u8, i16, Block)>,
    }

    impl From<V2> for Chunk {
        fn from(v2: V2) -> Self {
            Self {
                blocks: v2
                    .blocks
                    .into_iter()
                    .map(|(x, y, z, b)| (Vec3::new(x as i32, y as i32, z as i32), b))
                    .collect(),
            }
        }
    }

    /// Version 1 of the raw chunk format.
    #[derive(Deserialize)]
    pub struct V1 {
        pub blocks: HashMap<Vec3<i32>, Block>,
    }

    impl From<V1> for Chunk {
        fn from(v1: V1) -> Self { Self { blocks: v1.blocks } }
    }

    // Utility things

    fn version_magic(n: u16) -> u64 { (n as u64) | (0x3352ACEEA789 << 16) }

    fn version<'de, D: serde::Deserializer<'de>, const V: u16>(de: D) -> Result<u64, D::Error> {
        u64::deserialize(de).and_then(|x| {
            if x == version_magic(V) {
                Ok(x)
            } else {
                Err(serde::de::Error::invalid_value(
                    serde::de::Unexpected::Unsigned(x),
                    &"incorrect magic/version bytes",
                ))
            }
        })
    }

    fn load_raw<RawChunk: Any + Into<Chunk> + DeserializeOwned, R: io::Read + Clone>(
        mut reader: R,
    ) -> Result<Chunk, (&'static str, Box<DecodeError>)> {
        decode_from_std_read::<RawChunk, _, _>(&mut reader, legacy())
            .map(Into::into)
            .map_err(|e| (type_name::<RawChunk>(), Box::new(e)))
    }

    pub fn try_load<R: io::Read + Clone>(reader: R) -> Option<Chunk> {
        loaders()
            .iter()
            .find_map(|load_raw| match load_raw(reader.clone()) {
                Ok(chunk) => Some(chunk),
                Err((raw_name, e)) => {
                    debug!(
                        "Attempt to load chunk with raw format `{}` failed: {:?}",
                        raw_name, e
                    );
                    None
                },
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::terrain::BlockKind;

    fn temp_data_dir() -> PathBuf {
        std::env::temp_dir().join(format!(
            "amalgam-terrain-test-{}",
            common::uuid::Uuid::new_v4()
        ))
    }

    fn test_limits() -> TerrainJournalLimits {
        TerrainJournalLimits {
            retention_millis: 60_000,
            max_records: 100,
            max_bytes: 1_000_000,
        }
    }

    fn block(r: u8, g: u8, b: u8) -> Block {
        Block::new(BlockKind::Rock, vek::Rgb::new(r, g, b))
    }

    fn record(
        actor: &str,
        timestamp_millis: u64,
        pos: Vec3<i32>,
        before: Block,
        after: Block,
    ) -> TerrainEditRecord {
        TerrainEditRecord {
            world_id: common::uuid::Uuid::nil(),
            sequence: 0,
            actor: actor.to_owned(),
            character_id: None,
            timestamp_millis,
            blocks: vec![BlockMutation { pos, before, after }],
            inventory_delta: None,
        }
    }

    #[test]
    fn prune_advances_snapshots_and_keeps_recent_rollback() {
        let data_dir = temp_data_dir();
        let limits = TerrainJournalLimits {
            retention_millis: 10_000,
            max_records: 100,
            max_bytes: 1_000_000,
        };
        let now = TerrainPersistence::now_millis();
        let a = block(1, 2, 3);
        let b = block(4, 5, 6);
        let c = block(7, 8, 9);
        let pos1 = Vec3::new(5, 5, 5);
        let pos2 = Vec3::new(40, 5, 5);
        let mut store = TerrainPersistence::new(data_dir.clone(), limits);
        assert_eq!(
            store
                .commit(record("player:u1:Alice", now, pos1, Block::empty(), a))
                .unwrap(),
            1
        );
        assert_eq!(
            store
                .commit(record("player:u1:Alice", now, pos2, Block::empty(), b))
                .unwrap(),
            2
        );
        assert_eq!(
            store
                .commit(record("player:u1:Alice", now + 10_000, pos1, a, c))
                .unwrap(),
            3
        );
        let report = store.prune_journal(now + 20_000).unwrap();
        assert_eq!(report.pruned_records, 2);
        assert_eq!(report.remaining_records, 1);
        assert_eq!(report.refreshed_chunks, 2);
        assert_eq!(store.record_count(), 1);
        assert_eq!(store.latest_sequence(), 3);
        let chunk0 = store.load_chunk_from_disk(Vec2::new(0, 0));
        assert_eq!(chunk0.snapshot_sequence, 3);
        assert_eq!(chunk0.chunk.blocks.get(&Vec3::new(5, 5, 5)), Some(&c));
        let chunk1 = store.load_chunk_from_disk(Vec2::new(1, 0));
        assert_eq!(chunk1.snapshot_sequence, 3);
        assert_eq!(chunk1.chunk.blocks.get(&Vec3::new(8, 5, 5)), Some(&b));
        let preview = store.preview_rollback(Some("player:u1"), None, 0);
        assert_eq!(preview.conflicts, 0);
        assert_eq!(preview.mutations.len(), 1);
        assert_eq!(preview.mutations[0].pos, pos1);
        assert_eq!(preview.mutations[0].after, a);
        let result = store.apply_rollback(&preview, "admin:test", None).unwrap();
        assert_eq!(result.reverted, 1);
        assert_eq!(result.sequence, 4);
        drop(store);
        let mut reopened = TerrainPersistence::new(data_dir.clone(), limits);
        assert_eq!(reopened.latest_sequence(), 4);
        let reopened_chunk0 = reopened.load_chunk_from_disk(Vec2::new(0, 0));
        assert_eq!(
            reopened_chunk0.chunk.blocks.get(&Vec3::new(5, 5, 5)),
            Some(&a)
        );
        let reopened_chunk1 = reopened.load_chunk_from_disk(Vec2::new(1, 0));
        assert_eq!(
            reopened_chunk1.chunk.blocks.get(&Vec3::new(8, 5, 5)),
            Some(&b)
        );
        drop(reopened);
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn offline_actor_resolution_matches_aliases_and_old_records() {
        let data_dir = temp_data_dir();
        let mut store = TerrainPersistence::new(data_dir.clone(), test_limits());
        let now = TerrainPersistence::now_millis();
        let old_uuid = "11111111-1111-1111-1111-111111111111";
        let new_uuid = "22222222-2222-2222-2222-222222222222";
        let pos1 = Vec3::new(5, 5, 5);
        let pos2 = Vec3::new(40, 5, 5);
        store
            .commit(record(
                &format!("player:{old_uuid}"),
                now,
                pos1,
                Block::empty(),
                block(1, 2, 3),
            ))
            .unwrap();
        store
            .commit(record(
                &format!("player:{new_uuid}:Bob"),
                now,
                pos2,
                Block::empty(),
                block(4, 5, 6),
            ))
            .unwrap();
        let new_filter = format!("player:{new_uuid}");
        assert_eq!(store.resolve_player_actor("Bob"), Some(new_filter.clone()));
        assert_eq!(store.resolve_player_actor("bob"), Some(new_filter.clone()));
        assert_eq!(
            store.resolve_player_actor(new_uuid),
            Some(new_filter.clone())
        );
        assert_eq!(
            store.resolve_player_actor(&format!("player:{new_uuid}")),
            Some(new_filter.clone())
        );
        assert_eq!(store.resolve_player_actor("Nobody"), None);
        let old_filter = format!("player:{old_uuid}");
        let old_preview = store.preview_rollback(Some(&old_filter), None, 0);
        assert_eq!(old_preview.mutations.len(), 1);
        assert_eq!(old_preview.mutations[0].pos, pos1);
        let new_preview = store.preview_rollback(Some(&new_filter), None, 0);
        assert_eq!(new_preview.mutations.len(), 1);
        assert_eq!(new_preview.mutations[0].pos, pos2);
        drop(store);
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn clear_marker_prevents_offline_rollback_resurrection() {
        let data_dir = temp_data_dir();
        let mut store = TerrainPersistence::new(data_dir.clone(), test_limits());
        let now = TerrainPersistence::now_millis();
        let pos1 = Vec3::new(5, 5, 5);
        store
            .commit(record(
                "player:u1:Alice",
                now,
                pos1,
                Block::empty(),
                block(1, 2, 3),
            ))
            .unwrap();
        store.clear_chunks(&[Vec2::new(0, 0)]);
        assert!(store.record_count() >= 2);
        let preview = store.preview_rollback(Some("player:u1"), None, 0);
        assert_eq!(preview.mutations.len(), 0);
        assert_eq!(preview.conflicts, 1);
        let result = store.apply_rollback(&preview, "admin:test", None).unwrap();
        assert_eq!(result.reverted, 0);
        store.unload_chunk(Vec2::new(0, 0));
        let chunk = store.load_chunk_from_disk(Vec2::new(0, 0));
        assert!(chunk.chunk.blocks.is_empty());
        drop(store);
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn old_save_without_manifest_version_keeps_world_and_inventory() {
        let data_dir = temp_data_dir();
        let mut store = TerrainPersistence::new(data_dir.clone(), test_limits());
        let now = TerrainPersistence::now_millis();
        let placed = block(7, 8, 9);
        let pos = Vec3::new(5, 5, 5);
        let mut edit = record("player:u1:Alice", now, pos, Block::empty(), placed);
        edit.character_id = Some(7);
        edit.inventory_delta = Some(InventoryDelta {
            slot: 3,
            item_definition: "common.items.crafting_ing.leather".to_owned(),
            amount: -2,
        });
        store.commit(edit).unwrap();
        let world_id = store.world_id;
        drop(store);

        // Turn the manifest into an old version 1 file with no version field.
        let manifest_path = data_dir.join("terrain").join("world.ron");
        let text = fs::read_to_string(&manifest_path).unwrap();
        assert!(text.contains("schema_version"), "manifest: {text}");
        let old_text: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("schema_version"))
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(&manifest_path, old_text).unwrap();

        // Loading the old save migrates the manifest and keeps the world block
        // and the pending inventory change for the character.
        let reopened = TerrainPersistence::new(data_dir.clone(), test_limits());
        assert_eq!(reopened.world_id, world_id);
        let mut reopened = reopened;
        let loaded = reopened.load_chunk_from_disk(Vec2::new(0, 0));
        assert_eq!(loaded.chunk.blocks.get(&pos), Some(&placed));
        let deltas = reopened.pending_inventory_deltas(7, 0);
        assert_eq!(deltas.len(), 1);
        let delta = deltas[0].inventory_delta.as_ref().expect("inventory delta kept");
        assert_eq!(delta.slot, 3);
        assert_eq!(delta.item_definition, "common.items.crafting_ing.leather");
        assert_eq!(delta.amount, -2);
        drop(reopened);

        let migrated = fs::read_to_string(&manifest_path).unwrap();
        assert!(
            migrated.contains(&format!("schema_version: {MANIFEST_VERSION}")),
            "manifest was not migrated: {migrated}"
        );
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn set_block_replays_retained_records_for_unloaded_chunk() {
        let data_dir = temp_data_dir();
        let mut store = TerrainPersistence::new(data_dir.clone(), test_limits());
        let a = block(1, 2, 3);
        let b = block(4, 5, 6);
        let c = block(7, 8, 9);
        let now = TerrainPersistence::now_millis();
        let pos1 = Vec3::new(5, 5, 5);
        let pos2 = Vec3::new(6, 5, 5);
        let key = Vec2::new(0, 0);
        store
            .commit(record("player:u1:Alice", now, pos1, Block::empty(), a))
            .unwrap();
        store
            .commit(record("player:u1:Alice", now, pos1, a, b))
            .unwrap();
        // Simulate a chunk that is not loaded and has no snapshot on disk yet.
        store.chunks.remove(&key);
        store.cached_chunks.remove(&key);
        store
            .commit(record("player:u1:Alice", now, pos2, Block::empty(), c))
            .unwrap();
        let loaded = store.chunks.get(&key).expect("commit should load the chunk");
        assert_eq!(loaded.chunk.blocks.get(&Vec3::new(5, 5, 5)), Some(&b));
        assert_eq!(loaded.chunk.blocks.get(&Vec3::new(6, 5, 5)), Some(&c));
        drop(store);
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn shutdown_with_unavailable_save_folder_keeps_world_and_files() {
        let data_dir = temp_data_dir();
        let mut store = TerrainPersistence::new(data_dir.clone(), test_limits());
        let pos = Vec3::new(5, 5, 5);
        let placed = block(7, 8, 9);
        let now = TerrainPersistence::now_millis();
        store
            .commit(record("player:u1:Alice", now, pos, Block::empty(), placed))
            .unwrap();
        let good_path = store.path.clone();
        let journal_path = good_path.join("edit.journal");
        let journal_before = fs::read(&journal_path).unwrap();
        assert!(store.save_folder_available());

        // Make the save folder unavailable: point it at a regular file.
        let not_a_folder = data_dir.join("not_a_folder");
        fs::write(&not_a_folder, b"this is a file").unwrap();
        store.path = not_a_folder.clone();
        assert!(!store.save_folder_available());

        let err = store.shutdown().unwrap_err();
        assert!(matches!(err, TerrainEditError::StorageUnavailable), "{err}");
        assert!(store.storage_failed);
        // The world is still in memory and the files were not touched.
        assert_eq!(store.record_count(), 1);
        assert!(store.chunks.contains_key(&Vec2::new(0, 0)));
        assert_eq!(fs::read(&journal_path).unwrap(), journal_before);
        assert_eq!(fs::read(&not_a_folder).unwrap(), b"this is a file");

        // Once the folder is back, shutdown saves the chunk snapshot and the
        // edit stays readable after a reopen.
        store.path = good_path;
        assert!(store.save_folder_available());
        store.shutdown().unwrap();
        assert_eq!(store.record_count(), 1);
        assert!(store.chunks.is_empty());
        let world_id = store.world_id;
        drop(store);
        let mut reopened = TerrainPersistence::new(data_dir.clone(), test_limits());
        assert_eq!(reopened.world_id(), world_id);
        let loaded = reopened.load_chunk_from_disk(Vec2::new(0, 0));
        assert_eq!(loaded.chunk.blocks.get(&pos), Some(&placed));
        drop(reopened);
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn corrupt_manifest_is_restored_from_backup() {
        let data_dir = temp_data_dir();
        let store = TerrainPersistence::new(data_dir.clone(), test_limits());
        let world_id = store.world_id();
        let manifest_path = data_dir.join("terrain").join("world.ron");
        assert!(manifest_path.is_file());
        // Save a copy as the backup, as a real second save would do.
        let backup_path = save_io::backup_path(&manifest_path);
        fs::copy(&manifest_path, &backup_path).unwrap();
        drop(store);
        // Corrupt the main manifest.
        fs::write(&manifest_path, "this is not a manifest {{{{").unwrap();
        // Reopening restores the backup and keeps the world id.
        let store = TerrainPersistence::new(data_dir.clone(), test_limits());
        assert_eq!(store.world_id(), world_id);
        let repaired = fs::read_to_string(&manifest_path).unwrap();
        assert!(repaired.contains("schema_version"), "{repaired}");
        drop(store);
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    #[should_panic(expected = "refusing to create a different world")]
    fn corrupt_manifest_without_backup_refuses_to_start_a_new_world() {
        let data_dir = temp_data_dir();
        let store = TerrainPersistence::new(data_dir.clone(), test_limits());
        drop(store);
        let manifest_path = data_dir.join("terrain").join("world.ron");
        // Drop any backup made by the last save so only the corrupt main file
        // is left.
        let _ = fs::remove_file(save_io::backup_path(&manifest_path));
        assert!(!save_io::backup_path(&manifest_path).exists());
        fs::write(&manifest_path, "truncated manifest without an end").unwrap();
        // No backup exists, so the invalid manifest must not be replaced by a
        // fresh world.
        let _store = TerrainPersistence::new(data_dir.clone(), test_limits());
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    #[should_panic(expected = "only supports")]
    fn newer_manifest_version_is_refused_and_left_untouched() {
        let data_dir = temp_data_dir();
        let store = TerrainPersistence::new(data_dir.clone(), test_limits());
        drop(store);
        let manifest_path = data_dir.join("terrain").join("world.ron");
        let text = fs::read_to_string(&manifest_path).unwrap();
        let newer = text.replace(
            &format!("schema_version: {MANIFEST_VERSION}"),
            "schema_version: 99",
        );
        assert!(newer.contains("schema_version: 99"), "{newer}");
        fs::write(&manifest_path, &newer).unwrap();
        let _store = TerrainPersistence::new(data_dir.clone(), test_limits());
        let _ = fs::remove_dir_all(&data_dir);
    }
}
