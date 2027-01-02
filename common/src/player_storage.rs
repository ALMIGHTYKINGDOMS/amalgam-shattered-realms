//! Player storage blocks: small crate, locker and vault.
//!
//! The storage record is keyed by the placed block position and saved to a
//! JSON file, so a storage keeps its items and owner after a server restart.
//! The pure helpers in this module are also used by the server storage event
//! handler and by the unit tests for saving, ownership and quick stack.

use crate::{
    comp::{
        Inventory, Item,
        inventory::{
            InventorySortOrder,
            item::ItemKind,
            slot::InvSlotId,
        },
    },
    tech_era::EraId,
    terrain::{Block, SpriteKind},
};
use hashbrown::HashMap;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io,
    mem,
    path::{Path, PathBuf},
};
use uuid::Uuid;
use vek::Vec3;

/// The three craftable and placeable storage tiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StorageTier {
    SmallCrate,
    Locker,
    Vault,
}

impl StorageTier {
    pub const ALL: [Self; 3] = [Self::SmallCrate, Self::Locker, Self::Vault];

    /// Number of item slots in this tier.
    pub fn capacity(self) -> usize {
        match self {
            Self::SmallCrate => 12,
            Self::Locker => 24,
            Self::Vault => 48,
        }
    }

    /// Tech era that unlocks this storage tier.
    pub fn era(self) -> EraId {
        match self {
            Self::SmallCrate => EraId::Stone,
            Self::Locker => EraId::Bronze,
            Self::Vault => EraId::Iron,
        }
    }

    pub fn name_key(self) -> &'static str {
        match self {
            Self::SmallCrate => "hud-storage-tier-small_crate",
            Self::Locker => "hud-storage-tier-locker",
            Self::Vault => "hud-storage-tier-vault",
        }
    }

    pub fn item_def_id(self) -> &'static str {
        match self {
            Self::SmallCrate => "common.items.blocks.small_crate",
            Self::Locker => "common.items.blocks.locker",
            Self::Vault => "common.items.blocks.vault",
        }
    }

    pub fn from_item_def_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tier| tier.item_def_id() == id)
    }

    pub fn sprite_kind(self) -> SpriteKind {
        match self {
            Self::SmallCrate => SpriteKind::SmallCrate,
            Self::Locker => SpriteKind::Locker,
            Self::Vault => SpriteKind::Vault,
        }
    }

    pub fn from_sprite_kind(sprite: SpriteKind) -> Option<Self> {
        Self::ALL.into_iter().find(|tier| tier.sprite_kind() == sprite)
    }

    pub fn from_block(block: Block) -> Option<Self> {
        block.get_sprite().and_then(Self::from_sprite_kind).or_else(|| {
            crate::overworld_round6_furniture::storage_tier_for_block(block)
        })
    }

    /// Crates are open to nearby players. Lockers and vaults are private to
    /// their owner until the owner marks them as shared.
    pub fn is_private_by_default(self) -> bool {
        matches!(self, Self::Locker | Self::Vault)
    }
}

/// A storage placed in the world, tied to one block position.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlacedStorage {
    pub tier: StorageTier,
    pub owner: Uuid,
    pub owner_name: String,
    pub shared: bool,
    pub slots: Vec<Option<Item>>,
}

impl PlacedStorage {
    pub fn new(tier: StorageTier, owner: Uuid, owner_name: String) -> Self {
        Self {
            tier,
            owner,
            owner_name,
            shared: !tier.is_private_by_default(),
            slots: vec![None; tier.capacity()],
        }
    }

    /// True if `player` may open this storage.
    pub fn can_open(&self, player: Uuid) -> bool {
        self.owner == player || !self.tier.is_private_by_default() || self.shared
    }

    pub fn is_owner(&self, player: Uuid) -> bool { self.owner == player }

    pub fn info(&self, pos: Vec3<i32>, player: Uuid) -> StorageInfo {
        StorageInfo {
            pos,
            tier: self.tier,
            owner: self.owner,
            owner_name: self.owner_name.clone(),
            shared: self.shared,
            is_owner: self.is_owner(player),
            can_open: self.can_open(player),
        }
    }

    pub fn view(&self, pos: Vec3<i32>, player: Uuid) -> StorageView {
        StorageView {
            info: self.info(pos, player),
            slots: self.slots.clone(),
        }
    }

    pub fn used_slots(&self) -> usize { self.slots.iter().flatten().count() }
}

/// Public information about a nearby storage block.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageInfo {
    pub pos: Vec3<i32>,
    pub tier: StorageTier,
    pub owner: Uuid,
    pub owner_name: String,
    pub shared: bool,
    pub is_owner: bool,
    pub can_open: bool,
}

/// Storage contents shown in the storage window.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StorageView {
    pub info: StorageInfo,
    pub slots: Vec<Option<Item>>,
}

/// Requests a player can send to the server for a storage block.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StorageAction {
    /// Ask for the name, owner and lock state of the looked-at block.
    Inspect,
    Open,
    Close,
    QuickStack,
    QuickSortStorage,
    QuickSortBag,
    DepositAll,
    TakeAll,
    DepositSlot(InvSlotId),
    TakeSlot(usize),
    SetShared(bool),
}

/// File-backed storage blocks keyed by world block position.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StorageSave {
    #[serde(default, with = "block_map_serde")]
    pub blocks: HashMap<Vec3<i32>, PlacedStorage>,
}

/// JSON object keys must be strings, so block positions are stored as
/// `"x,y,z"` while the in-memory map stays keyed by `Vec3<i32>`.
mod block_map_serde {
    use super::*;
    use serde::{Deserializer, Serializer};
    use std::collections::BTreeMap;

    pub fn serialize<S: Serializer>(
        blocks: &HashMap<Vec3<i32>, PlacedStorage>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        let map: BTreeMap<String, &PlacedStorage> = blocks
            .iter()
            .map(|(pos, storage)| (format!("{},{},{}", pos.x, pos.y, pos.z), storage))
            .collect();
        map.serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<HashMap<Vec3<i32>, PlacedStorage>, D::Error> {
        let map = HashMap::<String, PlacedStorage>::deserialize(deserializer)?;
        Ok(map
            .into_iter()
            .filter_map(|(key, storage)| {
                let mut parts = key.split(',');
                let x = parts.next()?.trim().parse().ok()?;
                let y = parts.next()?.trim().parse().ok()?;
                let z = parts.next()?.trim().parse().ok()?;
                Some((Vec3::new(x, y, z), storage))
            })
            .collect())
    }
}

#[derive(Clone, Debug)]
pub struct StorageStore {
    path: PathBuf,
    save: StorageSave,
    dirty: bool,
}

impl StorageStore {
    /// Load storage blocks from `path`. Missing or unreadable files start empty.
    pub fn load_from(path: PathBuf) -> Self {
        let save = fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<StorageSave>(&text).ok())
            .unwrap_or_default();
        let mut store = Self {
            path,
            save,
            dirty: false,
        };
        // Keep slot counts in sync with the tier even if a save was edited.
        for storage in store.save.blocks.values_mut() {
            storage.slots.resize(storage.tier.capacity(), None);
        }
        store
    }

    pub fn path(&self) -> &Path { &self.path }

    pub fn blocks(&self) -> &HashMap<Vec3<i32>, PlacedStorage> { &self.save.blocks }

    pub fn get(&self, pos: Vec3<i32>) -> Option<&PlacedStorage> {
        self.save.blocks.get(&pos)
    }

    pub fn get_mut(&mut self, pos: Vec3<i32>) -> Option<&mut PlacedStorage> {
        self.dirty = true;
        self.save.blocks.get_mut(&pos)
    }

    pub fn place(
        &mut self,
        pos: Vec3<i32>,
        tier: StorageTier,
        owner: Uuid,
        owner_name: String,
    ) -> &mut PlacedStorage {
        self.dirty = true;
        self.save
            .blocks
            .insert(pos, PlacedStorage::new(tier, owner, owner_name));
        self.save
            .blocks
            .get_mut(&pos)
            .expect("storage was just inserted")
    }

    pub fn remove(&mut self, pos: Vec3<i32>) -> Option<PlacedStorage> {
        let removed = self.save.blocks.remove(&pos);
        if removed.is_some() {
            self.dirty = true;
        }
        removed
    }

    pub fn mark_dirty(&mut self) { self.dirty = true; }

    pub fn is_dirty(&self) -> bool { self.dirty }

    /// Write the current storage state to disk.
    pub fn save(&self) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(&self.save)
            .map_err(|error| io::Error::other(error.to_string()))?;
        fs::write(&self.path, text).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("{}: {error}", self.path.display()),
            )
        })?;
        Ok(())
    }

    /// Save only if a mutation happened since the last save.
    pub fn flush(&mut self) -> io::Result<()> {
        if self.dirty {
            self.save()?;
            self.dirty = false;
        }
        Ok(())
    }
}

fn same_item_def(a: &Item, b: &Item) -> bool { a.item_definition_id() == b.item_definition_id() }

/// Insert one item stack into storage slots. Stackable items merge into
/// matching stacks first, then fill the first empty slot. Returns the number
/// of moved items, or the leftover item when there is no space.
pub fn insert_item_into_slots(
    mut item: Item,
    slots: &mut [Option<Item>],
) -> Result<u32, Item> {
    let original_amount = item.amount();
    if item.is_stackable() {
        for slot in slots.iter_mut().flatten() {
            if same_item_def(slot, &item) {
                let space = slot.max_amount().saturating_sub(slot.amount());
                let transfer = space.min(item.amount());
                if transfer > 0 {
                    let _ = slot.increase_amount(transfer);
                    if item.amount() == transfer {
                        return Ok(original_amount);
                    } else {
                        let _ = item.decrease_amount(transfer);
                    }
                }
            }
        }
    }
    if let Some(empty) = slots.iter_mut().find(|slot| slot.is_none()) {
        *empty = Some(item);
        Ok(original_amount)
    } else {
        Err(item)
    }
}

/// Move matching items from the player's bag into a storage. An item matches
/// when the storage already holds an item with the same definition id.
/// Returns the number of moved items.
pub fn quick_stack(inventory: &mut Inventory, storage: &mut PlacedStorage) -> u32 {
    let matching_slots: Vec<InvSlotId> = inventory
        .slots_with_id()
        .filter_map(|(slot_id, slot)| {
            let item = slot.as_ref()?;
            storage
                .slots
                .iter()
                .flatten()
                .any(|stored| same_item_def(stored, item))
                .then_some(slot_id)
        })
        .collect();

    let mut moved = 0u32;
    for slot_id in matching_slots {
        let Some(item) = inventory.remove(slot_id) else {
            continue;
        };
        match insert_item_into_slots(item, &mut storage.slots) {
            Ok(moved_amount) => moved = moved.saturating_add(moved_amount),
            Err(leftover) => {
                let _ = inventory.insert_at(slot_id, leftover);
                break;
            },
        }
    }
    moved
}

/// Move every item from the bag that fits into storage.
pub fn deposit_all(inventory: &mut Inventory, storage: &mut PlacedStorage) -> u32 {
    let slot_ids: Vec<InvSlotId> = inventory
        .slots_with_id()
        .filter_map(|(slot_id, slot)| slot.is_some().then_some(slot_id))
        .collect();
    let mut moved = 0u32;
    for slot_id in slot_ids {
        let Some(item) = inventory.remove(slot_id) else {
            continue;
        };
        match insert_item_into_slots(item, &mut storage.slots) {
            Ok(amount) => moved = moved.saturating_add(amount),
            Err(leftover) => {
                let _ = inventory.insert_at(slot_id, leftover);
            },
        }
    }
    moved
}

/// Move every stored item back into the bag where it fits.
pub fn take_all(inventory: &mut Inventory, storage: &mut PlacedStorage) -> u32 {
    let mut moved = 0u32;
    for slot in storage.slots.iter_mut() {
        let Some(item) = slot.take() else {
            continue;
        };
        let amount = item.amount();
        match inventory.push(item) {
            Ok(()) => moved = moved.saturating_add(amount),
            Err((leftover, _)) => {
                *slot = Some(leftover);
            },
        }
    }
    moved
}

/// Rank used to sort storage by item kind.
pub fn item_kind_rank(kind: &ItemKind) -> u8 {
    match kind {
        ItemKind::Tool(_) => 0,
        ItemKind::ModularComponent(_) => 1,
        ItemKind::Armor(_) => 2,
        ItemKind::Block(_) => 3,
        ItemKind::Consumable { .. } => 4,
        ItemKind::Ingredient { .. } => 5,
        ItemKind::Utility { .. } => 6,
        ItemKind::Lantern { .. } => 7,
        ItemKind::Glider => 8,
        ItemKind::RecipeGroup { .. } => 9,
        ItemKind::TagExamples { .. } => 10,
        ItemKind::Quest => 11,
    }
}

#[expect(deprecated)]
fn item_sort_key(item: &Item) -> (u8, String) {
    (
        item_kind_rank(&item.kind()),
        item.legacy_name().into_owned(),
    )
}

/// Sort storage slots by item kind and then by name. Empty slots move last.
pub fn sort_storage_slots(slots: &mut [Option<Item>]) {
    let mut items: Vec<Item> = slots.iter_mut().filter_map(mem::take).collect();
    items.sort_by_key(item_sort_key);
    for (slot, item) in slots.iter_mut().zip(items) {
        *slot = Some(item);
    }
}

/// Sort the player's bag by item kind.
pub fn sort_bag_by_kind(inventory: &mut Inventory) {
    inventory.sort(InventorySortOrder::Category);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_item(id: &str, amount: u32) -> Item {
        let mut item = Item::new_from_asset_expect(id);
        item.set_amount(amount).expect("valid test amount");
        item
    }

    fn temp_store_path(name: &str) -> PathBuf {
        let unique = format!(
            "veloren-storage-{}-{}-{}.json",
            name,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        );
        let temp_dir = if cfg!(windows) {
            std::env::var_os("LOCALAPPDATA")
                .map(|dir| PathBuf::from(dir).join("Temp"))
                .unwrap_or_else(std::env::temp_dir)
        } else {
            std::env::temp_dir()
        };
        let mut candidates = vec![temp_dir];
        if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) {
            candidates.push(exe_dir);
        }
        for dir in candidates {
            let candidate = dir.join(&unique);
            if fs::write(&candidate, b"").is_ok() {
                let _ = fs::remove_file(&candidate);
                return candidate;
            }
        }
        panic!("no writable temporary directory for storage test");
    }

    #[test]
    fn saving_round_trip_keeps_items_and_owner() {
        let path = temp_store_path("save");
        let owner = Uuid::from_u128(0x1111);
        let pos = Vec3::new(10, 20, 30);
        let mut store = StorageStore::load_from(path.clone());
        let storage = store.place(pos, StorageTier::Vault, owner, "Owner".to_string());
        storage.slots[0] = Some(test_item("common.items.log.wood", 7));
        storage.slots[3] = Some(test_item("common.items.crafting_ing.stones", 9));
        storage.shared = true;
        store.save().expect("save storage");

        let reloaded = StorageStore::load_from(path.clone());
        let storage = reloaded.get(pos).expect("storage survived reload");
        assert_eq!(storage.tier, StorageTier::Vault);
        assert_eq!(storage.owner, owner);
        assert_eq!(storage.owner_name, "Owner");
        assert!(storage.shared);
        assert_eq!(storage.slots.len(), 48);
        let wood = storage.slots[0].as_ref().expect("wood stack");
        assert_eq!(wood.item_definition_id().itemdef_id(), Some("common.items.log.wood"));
        assert_eq!(wood.amount(), 7);
        let stones = storage.slots[3].as_ref().expect("stone stack");
        assert_eq!(stones.amount(), 9);

        let _ = fs::remove_file(path);
    }

    #[test]
    fn ownership_rules_for_private_and_shared() {
        let owner = Uuid::from_u128(0x2222);
        let other = Uuid::from_u128(0x3333);
        let locker = PlacedStorage::new(StorageTier::Locker, owner, "Owner".to_string());
        assert!(locker.can_open(owner));
        assert!(!locker.can_open(other));

        let vault = PlacedStorage::new(StorageTier::Vault, owner, "Owner".to_string());
        assert!(vault.can_open(owner));
        assert!(!vault.can_open(other));

        let crate_storage = PlacedStorage::new(StorageTier::SmallCrate, owner, "Owner".to_string());
        assert!(crate_storage.can_open(other));

        let mut shared_vault = vault;
        shared_vault.shared = true;
        assert!(shared_vault.can_open(other));

        let mut shared_locker = locker;
        shared_locker.shared = true;
        assert!(shared_locker.can_open(other));
    }

    #[test]
    fn furniture_storage_blocks_map_to_tiers() {
        use crate::{
            overworld_blocks,
            overworld_round6_furniture::{FurnitureFunction, furniture_pieces},
        };
        let mut storage_count = 0;
        for piece in furniture_pieces() {
            let block = overworld_blocks::block_placement_for_item(piece.item_id)
                .expect("furniture item places a block");
            match piece.function {
                FurnitureFunction::Storage => {
                    storage_count += 1;
                    let tier = StorageTier::from_block(block).unwrap_or_else(|| {
                        panic!("storage furniture {} has no tier", piece.id)
                    });
                    assert_eq!(Some(tier), piece.storage_tier(), "{}", piece.id);
                    assert!(tier.capacity() >= 24);
                },
                _ => assert_eq!(
                    StorageTier::from_block(block),
                    None,
                    "non-storage furniture {} must not open storage",
                    piece.id
                ),
            }
        }
        assert_eq!(storage_count, 24);
    }

    #[test]
    fn furniture_storage_deposits_and_withdraws_items() {
        use crate::overworld_round6_furniture::storage_tier_for_item;
        let owner = Uuid::from_u128(0x5555);
        let item_id = "common.items.overworld_library.wardrobe_oak";
        let tier = storage_tier_for_item(item_id).expect("wardrobe is storage");
        assert_eq!(tier, StorageTier::Locker);
        let path = temp_store_path("furniture");
        let mut store = StorageStore::load_from(path.clone());
        let pos = Vec3::new(3, 4, 5);
        store.place(pos, tier, owner, "Owner".to_string());

        let mut inventory = Inventory::with_empty();
        inventory
            .push(test_item("common.items.log.wood", 6))
            .expect("space");
        let moved = deposit_all(&mut inventory, store.get_mut(pos).expect("storage"));
        assert_eq!(moved, 6);
        assert!(inventory.slots().flatten().next().is_none());
        assert_eq!(
            store.get(pos).expect("storage").used_slots(),
            1,
            "deposit filled one slot"
        );

        let taken = take_all(&mut inventory, store.get_mut(pos).expect("storage"));
        assert_eq!(taken, 6);
        assert_eq!(
            inventory
                .slots()
                .flatten()
                .filter(|item| item.item_definition_id().itemdef_id()
                    == Some("common.items.log.wood"))
                .map(Item::amount)
                .sum::<u32>(),
            6
        );
        assert_eq!(store.get(pos).expect("storage").used_slots(), 0);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn quick_stack_moves_only_matching_items() {
        let owner = Uuid::from_u128(0x4444);
        let mut storage = PlacedStorage::new(StorageTier::SmallCrate, owner, "Owner".to_string());
        storage.slots[0] = Some(test_item("common.items.log.wood", 10));

        let mut inventory = Inventory::with_empty();
        inventory
            .push(test_item("common.items.log.wood", 5))
            .expect("space");
        inventory
            .push(test_item("common.items.crafting_ing.stones", 4))
            .expect("space");

        let moved = quick_stack(&mut inventory, &mut storage);
        assert_eq!(moved, 5);
        assert_eq!(storage.slots[0].as_ref().expect("wood").amount(), 15);
        let stones_left = inventory
            .slots()
            .flatten()
            .find(|item| item.item_definition_id().itemdef_id() == Some("common.items.crafting_ing.stones"))
            .expect("stones stay in bag");
        assert_eq!(stones_left.amount(), 4);
    }
}
