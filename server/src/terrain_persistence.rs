use atomicwrites::{AtomicFile, OverwriteBehavior};
use bincode::{
    config::legacy,
    error::DecodeError,
    serde::{decode_from_std_read, encode_to_vec},
};
use common::{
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
    schema_version: u32,
    world_id: common::uuid::Uuid,
    legacy_import_complete: bool,
}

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
    journal: File,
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
    pub fn new(mut data_dir: PathBuf) -> Self {
        let root = std::env::var("VELOREN_TERRAIN")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                data_dir.push("terrain");
                data_dir
            });

        fs::create_dir_all(&root).expect("Failed to create terrain persistence directory");

        let manifest_path = root.join("world.ron");
        let mut manifest = if manifest_path.exists() {
            let bytes = fs::read(&manifest_path).expect("Failed to read terrain manifest");
            ron::de::from_bytes::<TerrainManifest>(&bytes)
                .expect("Terrain manifest is invalid; refusing to create a different world")
        } else {
            let manifest = TerrainManifest {
                schema_version: TERRAIN_SCHEMA_VERSION,
                world_id: common::uuid::Uuid::new_v4(),
                legacy_import_complete: false,
            };
            Self::write_manifest(&manifest_path, &manifest)
                .expect("Failed to create terrain manifest");
            manifest
        };
        if manifest.schema_version > TERRAIN_SCHEMA_VERSION {
            panic!("Terrain data was written by a newer schema version");
        }

        let path = root.join(manifest.world_id.to_string());
        fs::create_dir_all(&path).expect("Failed to create world terrain directory");
        if !manifest.legacy_import_complete {
            Self::import_legacy_chunks(&root, &path)
                .expect("Failed to import existing terrain chunk files");
            manifest.legacy_import_complete = true;
            Self::write_manifest(&manifest_path, &manifest)
                .expect("Failed to mark terrain migration complete");
        }

        let journal_path = path.join("edit.journal");
        let mut journal = OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(&journal_path)
            .expect("Failed to open terrain edit journal");
        let records = Self::read_journal(&mut journal, manifest.world_id)
            .expect("Failed to replay terrain edit journal");
        let next_sequence = records.last().map_or(1, |record| record.sequence + 1);

        info!("Using {:?} as the terrain persistence path", path);

        Self {
            path,
            world_id: manifest.world_id,
            journal,
            records,
            next_sequence,
            storage_failed: false,
            chunks: HashMap::default(),
            cached_chunks: LruMap::new(ByBlockLimiter::new(MAX_BLOCK_CACHE)),
        }
    }

    fn write_manifest(path: &Path, manifest: &TerrainManifest) -> io::Result<()> {
        let bytes = ron::ser::to_string_pretty(manifest, ron::ser::PrettyConfig::default())
            .map_err(io::Error::other)?
            .into_bytes();
        AtomicFile::new(path, OverwriteBehavior::AllowOverwrite)
            .write(|file| file.write_all(&bytes))
            .map_err(|error| match error {
                atomicwrites::Error::Internal(error) | atomicwrites::Error::User(error) => error,
            })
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
        let mut expected_sequence = 1;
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
            if record.sequence != expected_sequence {
                return Err(TerrainEditError::InvalidJournal(format!(
                    "expected sequence {expected_sequence}, found {}",
                    record.sequence
                )));
            }
            expected_sequence += 1;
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

    /// Append an edit durably before applying it to the loaded terrain cache.
    pub fn commit(&mut self, mut record: TerrainEditRecord) -> Result<u64, TerrainEditError> {
        if self.storage_failed {
            return Err(TerrainEditError::StorageUnavailable);
        }
        record.world_id = self.world_id;
        record.sequence = self.next_sequence;
        if record.timestamp_millis == 0 {
            record.timestamp_millis = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64;
        }
        let payload = encode_to_vec(&record, legacy())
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
        if let Err(error) = self
            .journal
            .write_all(&frame)
            .and_then(|_| self.journal.sync_data())
        {
            self.storage_failed = true;
            return Err(TerrainEditError::Io(error));
        }

        let sequence = record.sequence;
        for mutation in &record.blocks {
            self.set_block(mutation.pos, mutation.after, sequence);
        }
        self.records.push(record);
        self.next_sequence += 1;
        Ok(sequence)
    }

    pub fn world_id(&self) -> common::uuid::Uuid { self.world_id }

    pub fn latest_sequence(&self) -> u64 { self.next_sequence.saturating_sub(1) }

    /// Number of records currently stored in the world journal.
    pub fn record_count(&self) -> u64 { self.records.len() as u64 }

    fn plan_rollback(
        &self,
        actor: Option<&str>,
        region: Option<Aabb<i32>>,
        since_millis: u64,
        live_blocks: Option<&HashMap<Vec3<i32>, Block>>,
    ) -> RollbackPreview {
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
            if actor.is_some_and(|actor| record.actor != actor) {
                continue;
            }
            if record.timestamp_millis < since_millis {
                continue;
            }
            for mutation in record.blocks.iter().rev() {
                if region.is_some_and(|region| !region.contains_point(mutation.pos)) {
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
        if let Err(error) = self.journal.sync_data() {
            self.storage_failed = true;
            error!(?error, "Failed to flush terrain edit journal");
        } else {
            self.storage_failed = false;
        }
    }

    pub fn flush(&mut self) -> Result<(), TerrainEditError> {
        match self.journal.sync_all() {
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

    pub fn clear_chunk(&mut self, chunk: Vec2<i32>) {
        self.cached_chunks.remove(&chunk);
        let snapshot_sequence = self.latest_sequence();
        self.chunks.insert(chunk, LoadedChunk {
            chunk: Chunk::default(),
            modified: true,
            snapshot_sequence,
        });
    }

    pub fn unload_all(&mut self) {
        for key in self.chunks.keys().copied().collect::<Vec<_>>() {
            self.unload_chunk(key);
        }
    }

    fn set_block(&mut self, pos: Vec3<i32>, block: Block, sequence: u64) {
        let key = pos
            .xy()
            .map2(TerrainChunk::RECT_SIZE, |e, sz| e.div_euclid(sz as i32));
        let loaded_chunk = self.load_chunk(key);
        let old_block = loaded_chunk
            .chunk
            .blocks
            .insert(pos - key * TerrainChunk::RECT_SIZE.map(|e| e as i32), block);
        if old_block != Some(block) {
            loaded_chunk.modified = true;
        }
        loaded_chunk.snapshot_sequence = sequence;
    }
}

impl Drop for TerrainPersistence {
    fn drop(&mut self) { self.unload_all(); }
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
