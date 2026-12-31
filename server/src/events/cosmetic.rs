//! Handles outfit slot changes and the first-login outfit prompt.
//! Cosmetics change looks only; no stats or buffs are touched here.

use crate::client::Client;
use common::{
    comp::{ChatType, Content, Outfit},
    cosmetic::{CosmeticSlot, cosmetic_def},
    event::{FinishOutfitEvent, SetCosmeticEvent},
};
use specs::{DispatcherBuilder, ReadStorage, WriteStorage};

use super::{ServerEvent, event_dispatch};

pub(super) fn register_event_systems(builder: &mut DispatcherBuilder) {
    event_dispatch::<SetCosmeticEvent>(builder, &[]);
    event_dispatch::<FinishOutfitEvent>(builder, &[]);
}

fn send_msg(clients: &ReadStorage<'_, Client>, entity: specs::Entity, msg: String) {
    if let Some(client) = clients.get(entity) {
        client.send_fallible(common_net::msg::ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain(msg),
        ));
    }
}

impl ServerEvent for SetCosmeticEvent {
    type SystemData<'a> = (WriteStorage<'a, Outfit>, ReadStorage<'a, Client>);

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (mut outfits, clients): Self::SystemData<'_>,
    ) {
        for SetCosmeticEvent {
            entity,
            slot,
            cosmetic_id,
        } in events
        {
            let Some(slot) = CosmeticSlot::from_u8(slot) else {
                send_msg(&clients, entity, "Unknown outfit slot.".to_string());
                continue;
            };
            let Some(mut outfit) = outfits.get_mut(entity) else {
                continue;
            };
            if let Some(id) = cosmetic_id {
                let Some(def) = cosmetic_def(&id) else {
                    send_msg(&clients, entity, format!("Unknown cosmetic '{id}'."));
                    continue;
                };
                if def.slot != slot {
                    send_msg(
                        &clients,
                        entity,
                        format!("{} is not a {} cosmetic.", def.name, slot.label()),
                    );
                    continue;
                }
                if !outfit.is_unlocked(def) {
                    send_msg(
                        &clients,
                        entity,
                        format!("Locked: {} is part of the Supporter cosmetic pack.", def.name),
                    );
                    continue;
                }
                outfit.set_slot(slot, Some(id));
                outfit.prompted = true;
                send_msg(
                    &clients,
                    entity,
                    format!("{} set to {}.", slot.label(), def.name),
                );
            } else {
                outfit.set_slot(slot, None);
                outfit.prompted = true;
                send_msg(&clients, entity, format!("{} cleared.", slot.label()));
            }
        }
    }
}

impl ServerEvent for FinishOutfitEvent {
    type SystemData<'a> = (WriteStorage<'a, Outfit>, ReadStorage<'a, Client>);

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (mut outfits, clients): Self::SystemData<'_>,
    ) {
        for FinishOutfitEvent { entity } in events {
            if let Some(mut outfit) = outfits.get_mut(entity) {
                outfit.prompted = true;
                send_msg(
                    &clients,
                    entity,
                    "Outfit saved. You can change it any time from the P Character panel.".to_string(),
                );
            }
        }
    }
}
