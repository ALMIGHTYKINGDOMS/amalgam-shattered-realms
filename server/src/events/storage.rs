//! Handles storage inspection, permissions and item moves for placed storage.

use common::{
    comp::{self, ChatType, Content, Player},
    consts::MAX_INTERACT_RANGE,
    event::StorageRequestEvent,
    player_storage::{
        self, PlacedStorage, StorageAction, StorageStore, StorageTier,
    },
    terrain::TerrainGrid,
    vol::ReadVol,
};
use common_net::msg::ServerGeneral;
use specs::{DispatcherBuilder, ReadExpect, ReadStorage, WriteExpect, WriteStorage};
use tracing::warn;
use vek::Vec3;

use crate::client::Client;
use super::{ServerEvent, event_dispatch};

pub(super) fn register_event_systems(builder: &mut DispatcherBuilder) {
    event_dispatch::<StorageRequestEvent>(builder, &[]);
}

fn send_info(client: Option<&Client>, content: Content) {
    if let Some(client) = client {
        client.send_fallible(ServerGeneral::server_msg(ChatType::CommandInfo, content));
    }
}

fn in_reach(pos: Vec3<i32>, player_pos: Option<&comp::Pos>, body: Option<&comp::Body>, scale: Option<&comp::Scale>) -> bool {
    let Some(player_pos) = player_pos else {
        return false;
    };
    let scale = scale.map_or(1.0, |scale| scale.0);
    let eye = player_pos.0 + Vec3::unit_z() * body.map_or(1.6, |b| b.eye_height(scale));
    let center = pos.map(|e| e as f32 + 0.5);
    eye.distance(center) <= MAX_INTERACT_RANGE + 2.0
}

fn save_store(store: &StorageStore) {
    if let Err(error) = store.save() {
        warn!(?error, "Could not persist player storage");
    }
}

/// Create the storage record for a placed storage block the first time a
/// player opens it. Returns true when a new record was created.
fn ensure_store_entry(
    store: &mut StorageStore,
    pos: Vec3<i32>,
    tier: StorageTier,
    owner: common::uuid::Uuid,
    owner_name: String,
) -> bool {
    if store.get(pos).is_some_and(|storage| storage.tier == tier) {
        return false;
    }
    store.place(pos, tier, owner, owner_name);
    true
}

impl ServerEvent for StorageRequestEvent {
    type SystemData<'a> = (
        ReadExpect<'a, TerrainGrid>,
        WriteExpect<'a, StorageStore>,
        ReadStorage<'a, comp::Pos>,
        ReadStorage<'a, comp::Body>,
        ReadStorage<'a, comp::Scale>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
        WriteStorage<'a, comp::Inventory>,
        WriteStorage<'a, comp::InventoryUpdateBuffer>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (
            terrain,
            mut store,
            positions,
            bodies,
            scales,
            players,
            clients,
            mut inventories,
            mut inventory_update_buffers,
        ): Self::SystemData<'_>,
    ) {
        for ev in events {
            let Some(player) = players.get(ev.entity) else {
                continue;
            };
            let uuid = player.uuid();
            let owner_name = player.alias.clone();
            let client = clients.get(ev.entity);
            let pos = ev.pos;

            if matches!(ev.action, StorageAction::QuickSortBag) {
                if let Some(mut inventory) = inventories.get_mut(ev.entity) {
                    storage_sort_bag(&mut inventory);
                    if let Some(buffer) = inventory_update_buffers.get_mut(ev.entity) {
                        buffer.push(comp::InventoryUpdateEvent::Swapped);
                    }
                }
                continue;
            }

            if matches!(ev.action, StorageAction::Close) {
                if let Some(client) = client {
                    client.send_fallible(ServerGeneral::StorageUpdate(None));
                }
                continue;
            }

            let tier = terrain
                .get(pos)
                .ok()
                .copied()
                .and_then(StorageTier::from_block);
            let Some(tier) = tier else {
                if matches!(ev.action, StorageAction::Inspect) {
                    if let Some(client) = client {
                        client.send_fallible(ServerGeneral::StorageLook(None));
                    }
                } else {
                    send_info(client, Content::localized("hud-storage-no_storage"));
                }
                continue;
            };

            if matches!(ev.action, StorageAction::Inspect) {
                if !in_reach(
                    pos,
                    positions.get(ev.entity),
                    bodies.get(ev.entity),
                    scales.get(ev.entity),
                ) {
                    if let Some(client) = client {
                        client.send_fallible(ServerGeneral::StorageLook(None));
                    }
                    continue;
                }
                let info = store
                    .get(pos)
                    .filter(|storage| storage.tier == tier)
                    .map(|storage| storage.info(pos, uuid))
                    .or_else(|| {
                        // Storage furniture (and the base crates) has no record
                        // until it is first opened. Show the tier and owner that
                        // opening it will create.
                        Some(PlacedStorage::new(tier, uuid, owner_name.clone()).info(pos, uuid))
                    });
                if let Some(client) = client {
                    client.send_fallible(ServerGeneral::StorageLook(info));
                }
                continue;
            }

            if !in_reach(
                pos,
                positions.get(ev.entity),
                bodies.get(ev.entity),
                scales.get(ev.entity),
            ) {
                send_info(client, Content::localized("hud-storage-too_far"));
                continue;
            }

            if ensure_store_entry(&mut store, pos, tier, uuid, owner_name.clone()) {
                save_store(&store);
            }
            let Some((can_open, is_owner)) = store
                .get(pos)
                .filter(|storage| storage.tier == tier)
                .map(|storage| (storage.can_open(uuid), storage.is_owner(uuid)))
            else {
                send_info(client, Content::localized("hud-storage-no_storage"));
                continue;
            };
            if !can_open {
                send_info(client, Content::localized("hud-storage-locked-private"));
                continue;
            }

            let mut inventory_changed = false;
            let mut moved = 0u32;
            let mut deny_share_change = false;

            match ev.action {
                StorageAction::Open => {},
                StorageAction::QuickStack => {
                    if let Some(mut inventory) = inventories.get_mut(ev.entity)
                        && let Some(storage) = store.get_mut(pos)
                    {
                        moved = player_storage::quick_stack(&mut inventory, storage);
                        inventory_changed = moved > 0;
                    }
                },
                StorageAction::QuickSortStorage => {
                    if let Some(storage) = store.get_mut(pos) {
                        storage_sort_storage(&mut storage.slots);
                    }
                },
                StorageAction::DepositAll => {
                    if let Some(mut inventory) = inventories.get_mut(ev.entity)
                        && let Some(storage) = store.get_mut(pos)
                    {
                        moved = player_storage::deposit_all(&mut inventory, storage);
                        inventory_changed = moved > 0;
                    }
                },
                StorageAction::TakeAll => {
                    if let Some(mut inventory) = inventories.get_mut(ev.entity)
                        && let Some(storage) = store.get_mut(pos)
                    {
                        moved = player_storage::take_all(&mut inventory, storage);
                        inventory_changed = moved > 0;
                    }
                },
                StorageAction::DepositSlot(slot_id) => {
                    let Some(item) = inventories.get_mut(ev.entity).and_then(|mut inv| inv.remove(slot_id))
                    else {
                        continue;
                    };
                    let amount = item.amount();
                    let mut leftover = None;
                    if let Some(storage) = store.get_mut(pos) {
                        if let Err(item) = player_storage::insert_item_into_slots(item, &mut storage.slots)
                        {
                            leftover = Some(item);
                        } else {
                            moved = amount;
                        }
                    }
                    if let Some(leftover) = leftover {
                        if let Some(mut inventory) = inventories.get_mut(ev.entity) {
                            let _ = inventory.insert_at(slot_id, leftover);
                        }
                    }
                    inventory_changed = moved > 0;
                },
                StorageAction::TakeSlot(index) => {
                    let Some(item) = store
                        .get_mut(pos)
                        .and_then(|storage| storage.slots.get_mut(index))
                        .and_then(Option::take)
                    else {
                        continue;
                    };
                    let amount = item.amount();
                    let mut leftover = None;
                    if let Some(mut inventory) = inventories.get_mut(ev.entity) {
                        match inventory.push(item) {
                            Ok(()) => moved = amount,
                            Err((item, _)) => leftover = Some(item),
                        }
                    } else {
                        leftover = Some(item);
                    }
                    if let Some(leftover) = leftover
                        && let Some(storage) = store.get_mut(pos)
                        && let Some(slot) = storage.slots.get_mut(index)
                    {
                        *slot = Some(leftover);
                    }
                    inventory_changed = moved > 0;
                },
                StorageAction::SetShared(shared) => {
                    if is_owner {
                        if let Some(storage) = store.get_mut(pos) {
                            storage.shared = shared;
                        }
                    } else {
                        deny_share_change = true;
                    }
                },
                StorageAction::QuickSortBag => {},
                StorageAction::Close | StorageAction::Inspect => {},
            }

            if deny_share_change {
                send_info(client, Content::localized("hud-storage-not_owner"));
            }

            if inventory_changed {
                if let Some(buffer) = inventory_update_buffers.get_mut(ev.entity) {
                    buffer.push(comp::InventoryUpdateEvent::Swapped);
                }
                save_store(&store);
            } else if matches!(
                ev.action,
                StorageAction::QuickStack
                    | StorageAction::DepositAll
                    | StorageAction::TakeAll
                    | StorageAction::QuickSortStorage
                    | StorageAction::SetShared(_)
            ) {
                if store.is_dirty() {
                    save_store(&store);
                }
            }

            if let Some(client) = client
                && let Some(storage) = store.get(pos)
            {
                client.send_fallible(ServerGeneral::StorageUpdate(Some(storage.view(pos, uuid))));
            }
            if moved > 0 {
                send_info(
                    client,
                    Content::localized_with_args("hud-storage-moved", [("count", moved.to_string())]),
                );
            }
            if !deny_share_change {
                if let StorageAction::SetShared(shared) = ev.action {
                    send_info(
                        client,
                        Content::localized(if shared {
                            "hud-storage-now_shared"
                        } else {
                            "hud-storage-now_private"
                        }),
                    );
                }
            }
        }
    }
}

fn storage_sort_bag(inventory: &mut comp::Inventory) {
    player_storage::sort_bag_by_kind(inventory);
}

fn storage_sort_storage(slots: &mut [Option<comp::Item>]) {
    player_storage::sort_storage_slots(slots);
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::overworld_blocks;

    #[test]
    fn furniture_storage_entry_is_created_on_first_open_and_accepts_deposits() {
        let block = overworld_blocks::block_placement_for_item(
            "common.items.overworld_library.crate_oak",
        )
        .expect("crate block");
        let tier = StorageTier::from_block(block).expect("crate storage tier");
        assert_eq!(tier, StorageTier::SmallCrate);
        let path = std::env::temp_dir().join(format!(
            "veloren-storage-event-{}-{}.json",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        let owner = common::uuid::Uuid::from_u128(0x7777);
        let pos = Vec3::new(11, 22, 33);
        let mut store = StorageStore::load_from(path.clone());
        assert!(ensure_store_entry(
            &mut store,
            pos,
            tier,
            owner,
            "Owner".to_string()
        ));
        // A second open reuses the same record and keeps its contents.
        assert!(!ensure_store_entry(
            &mut store,
            pos,
            tier,
            owner,
            "Owner".to_string()
        ));
        let storage = store.get_mut(pos).expect("placed storage");
        let item = comp::Item::new_from_asset_expect("common.items.log.wood");
        let moved = player_storage::insert_item_into_slots(item, &mut storage.slots)
            .expect("crate accepts item");
        assert_eq!(moved, 1);
        let item = storage.slots.iter_mut().flatten().next().cloned();
        assert_eq!(
            item.as_ref()
                .and_then(|item| item.item_definition_id().itemdef_id()),
            Some("common.items.log.wood")
        );
        store.save().expect("save storage");
        let reloaded = StorageStore::load_from(path.clone());
        let storage = reloaded.get(pos).expect("storage persisted");
        assert_eq!(storage.tier, tier);
        assert_eq!(storage.used_slots(), 1);
        let _ = std::fs::remove_file(path);
    }
}
