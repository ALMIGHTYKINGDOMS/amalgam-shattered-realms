//! Handles the first-time race choice and its appearance preset.

use crate::client::Client;
use common::{
    comp::{Body, CharacterCreation, ChatType, ClassPath, Content, Race, Stats},
    event::{ChangeBodyEvent, EventBus, PermanentChange, PickRaceEvent},
};
use specs::{DispatcherBuilder, Read, ReadStorage, WriteStorage};

use super::{ServerEvent, event_dispatch};

pub(super) fn register_event_systems(builder: &mut DispatcherBuilder) {
    event_dispatch::<PickRaceEvent>(builder, &[]);
}

fn send_msg(clients: &ReadStorage<'_, Client>, entity: specs::Entity, msg: String) {
    if let Some(client) = clients.get(entity) {
        client.send_fallible(common_net::msg::ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain(msg),
        ));
    }
}

impl ServerEvent for PickRaceEvent {
    type SystemData<'a> = (
        WriteStorage<'a, Race>,
        WriteStorage<'a, Body>,
        WriteStorage<'a, Stats>,
        ReadStorage<'a, ClassPath>,
        ReadStorage<'a, CharacterCreation>,
        ReadStorage<'a, Client>,
        Read<'a, EventBus<ChangeBodyEvent>>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (
            mut races,
            bodies,
            mut stats,
            class_paths,
            creations,
            clients,
            change_body,
        ): Self::SystemData<'_>,
    ) {
        let default_creation = CharacterCreation::default();
        let mut change_body_emitter = change_body.emitter();
        for PickRaceEvent { entity, race_id, color } in events {
            let Some(def) = common::race::race_def(&race_id) else {
                send_msg(&clients, entity, format!("Unknown race '{race_id}'."));
                continue;
            };
            let Some(mut race) = races.get_mut(entity) else {
                continue;
            };
            if race.race.is_some() {
                send_msg(&clients, entity, "You already have a race.".to_string());
                continue;
            }
            let color = color.min(def.appearance.color_choices.len().saturating_sub(1) as u8);
            let old_mods = class_paths.get(entity).map(|class_path| {
                common::character_creation::saved_passive_modifiers(
                    race.race.as_deref(),
                    class_path,
                    creations.get(entity).unwrap_or(&default_creation),
                )
            });
            race.race = Some(def.id.clone());
            race.color = color;
            if let Some(old_mods) = old_mods
                && let Some(class_path) = class_paths.get(entity)
                && let Some(mut stat) = stats.get_mut(entity)
            {
                let new_mods = common::character_creation::saved_passive_modifiers(
                    race.race.as_deref(),
                    class_path,
                    creations.get(entity).unwrap_or(&default_creation),
                );
                common::character_creation::apply_passive_change_to_stats(
                    &mut stat, old_mods, new_mods,
                );
            }

            if let Some(old_body) = bodies.get(entity).copied()
                && let Some(new_body) = def.body(color)
                && old_body != new_body
            {
                if let Some(mut stat) = stats.get_mut(entity) {
                    stat.original_body = new_body;
                }
                change_body_emitter.emit(ChangeBodyEvent {
                    entity,
                    new_body,
                    permanent_change: Some(PermanentChange {
                        expected_old_body: old_body,
                    }),
                });
            }

            let favoured = def.favoured_paths.join(", ");
            let color_name = def
                .color_choice(color)
                .map(|c| c.name.as_str())
                .unwrap_or("default");
            send_msg(
                &clients,
                entity,
                format!(
                    "Race set to {} ({}). {} Favoured class paths: {}. Next, choose your class.",
                    def.name, color_name, def.description, favoured
                ),
            );
        }
    }
}
