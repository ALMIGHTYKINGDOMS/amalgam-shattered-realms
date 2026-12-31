//! Handles storage inspection, permissions and item moves for placed storage.

use common::{
    comp::{self, ChatType, Content, Player},
    consts::MAX_INTERACT_RANGE,
    event::StorageRequestEvent,
    player_storage::{
        self, StorageAction, StorageStore, StorageTier,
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
                    .map(|storage| storage.info(pos, uuid));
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
