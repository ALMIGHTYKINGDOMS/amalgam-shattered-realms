//! Quest panel actions, giver talk, reward delivery and quest progress hooks.

use common::{
    assets::{AssetExt, Ron},
    comp::{
        self, ChatType, Content, Inventory, Player, SkillSet,
        inventory::item::MaterialStatManifest,
        skillset::SkillGroupKind,
        tool::AbilityMap,
    },
    event::{
        CreateNpcEvent, CreateQuestGiverEvent, EventBus, NpcBuilder, QuestActionEvent,
        QuestProgressEvent, QuestTalkEvent,
    },
    generation::{EntityConfig, EntityInfo},
    quest::{QuestAction, QuestEvent, RewardGrant, database},
    uid::Uid,
};
use common_net::msg::ServerGeneral;
use rand::rng;
use specs::{DispatcherBuilder, Entity as EcsEntity, Join, ReadExpect, ReadStorage, WorldExt, WriteExpect, WriteStorage};
use tracing::warn;
use vek::Vec3;

use crate::{
    Server,
    client::Client,
    events::{ServerEvent, entity_creation::handle_create_npc, event_dispatch},
    quest::QuestManager,
    sys::terrain::SpawnEntityData,
};

pub(super) fn register_event_systems(builder: &mut DispatcherBuilder) {
    event_dispatch::<QuestActionEvent>(builder, &[]);
    event_dispatch::<QuestTalkEvent>(builder, &[]);
    event_dispatch::<QuestProgressEvent>(builder, &[]);
}

fn send_info(client: Option<&Client>, text: String) {
    if let Some(client) = client {
        client.send_fallible(ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain(text),
        ));
    }
}

fn npc_builder_from_config(config_path: &str, pos: Vec3<f32>) -> Option<NpcBuilder> {
    let entity_config = match Ron::<EntityConfig>::load(config_path) {
        Ok(asset) => asset.read(),
        Err(error) => {
            warn!(?error, %config_path, "Quest giver entity config is unavailable");
            return None;
        },
    };
    let mut loadout_rng = rng();
    let entity_info = EntityInfo::at(pos).with_entity_config(
        entity_config.clone().into_inner(),
        Some(config_path),
        &mut loadout_rng,
        None,
    );
    match SpawnEntityData::from_entity_info(entity_info) {
        SpawnEntityData::Npc(data) => Some(data.to_npc_builder().0),
        SpawnEntityData::Special(_, _) => {
            warn!(%config_path, "Quest giver config did not spawn an NPC");
            None
        },
    }
}

/// Spawn one quest giver NPC and link its Uid to the giver id.
pub fn handle_create_quest_giver(server: &mut Server, ev: CreateQuestGiverEvent) {
    let db = database();
    let Some(def) = db.giver(&ev.giver) else {
        return;
    };
    let Some(mut npc) = npc_builder_from_config("common.entity.village.merchant", ev.pos) else {
        return;
    };
    npc.stats.name = Content::Plain(format!("{} — {}", def.name, def.title));
    let entity = handle_create_npc(
        server,
        CreateNpcEvent {
            pos: comp::Pos(ev.pos),
            ori: comp::Ori::default(),
            npc,
        },
    );
    let uid = server
        .state
        .ecs()
        .read_storage::<Uid>()
        .get(entity)
        .copied();
    if let Some(uid) = uid {
        server
            .state
            .ecs()
            .write_resource::<QuestManager>()
            .register_giver_entity(uid, ev.giver);
    }
}

fn count_item(inventory: &Inventory, item_id: &str) -> u32 {
    inventory
        .slots()
        .flatten()
        .filter(|item| item.item_definition_id().itemdef_id() == Some(item_id))
        .map(|item| item.amount())
        .sum()
}

fn push_grant(inventory: &mut Inventory, grant: &RewardGrant) {
    for reward in grant.items.iter().chain(grant.gear.iter()) {
        for _ in 0..reward.count.min(64) {
            if let Ok(item) = comp::Item::new_from_asset(&reward.item) {
                if inventory.push(item).is_err() {
                    break;
                }
            }
        }
    }
    if grant.coins > 0
        && let Ok(coin) = comp::Item::new_from_asset("common.items.utility.coins")
    {
        let mut left = grant.coins.min(10_000);
        while left > 0 {
            let mut stack = coin.clone();
            let amount = left.min(stack.amount().max(1));
            let _ = stack.set_amount(amount);
            if inventory.push(stack).is_err() {
                break;
            }
            left -= amount;
        }
    }
}

fn send_view(client: Option<&Client>, manager: &QuestManager, player: common::uuid::Uuid) {
    if let Some(client) = client {
        client.send_fallible(ServerGeneral::QuestUpdate(Box::new(
            manager.view_for(player),
        )));
    }
}

impl ServerEvent for QuestActionEvent {
    type SystemData<'a> = (
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
        WriteStorage<'a, Inventory>,
        WriteStorage<'a, SkillSet>,
        WriteExpect<'a, QuestManager>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (players, clients, mut inventories, mut skill_sets, mut quests): Self::SystemData<'_>,
    ) {
        for event in events {
            let Some(player) = players.get(event.entity) else {
                continue;
            };
            let uuid = player.uuid();
            let client = clients.get(event.entity);
            let result: Result<(), String> = match &event.action {
                QuestAction::TurnIn { quest_id, giver } => quests
                    .turn_in(uuid, giver, quest_id)
                    .map(|grant| {
                        if let Some(mut inv) = inventories.get_mut(event.entity) {
                            push_grant(&mut inv, &grant);
                        }
                        if let Some(mut skills) = skill_sets.get_mut(event.entity)
                            && grant.experience > 0
                        {
                            skills.add_experience(SkillGroupKind::General, grant.experience);
                        }
                        let mut msg = format!(
                            "Quest complete: {}. Reward: {} coins, {} XP.",
                            grant.quest_name, grant.coins, grant.experience
                        );
                        if !grant.reward_note.is_empty() {
                            msg.push(' ');
                            msg.push_str(&grant.reward_note);
                        }
                        send_info(client, msg);
                    })
                    .map_err(|e| e.to_string()),
                other => quests.apply_action(uuid, other).map(|_| ()),
            };
            if let Err(error) = result {
                send_info(client, format!("Quest: {error}"));
            }
            send_view(client, &quests, uuid);
        }
    }
}

impl ServerEvent for QuestTalkEvent {
    type SystemData<'a> = (
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
        WriteStorage<'a, Inventory>,
        WriteStorage<'a, SkillSet>,
        WriteExpect<'a, QuestManager>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (players, clients, mut inventories, mut skill_sets, mut quests): Self::SystemData<'_>,
    ) {
        let db = database();
        for event in events {
            let Some(player) = players.get(event.entity) else {
                continue;
            };
            let uuid = player.uuid();
            let client = clients.get(event.entity);
            let Some(giver_id) = quests.giver_for_entity(event.npc).map(str::to_owned) else {
                continue;
            };
            let Some(giver) = db.giver(&giver_id) else {
                continue;
            };
            quests.record_event(
                uuid,
                &QuestEvent::Talk {
                    npc: giver_id.clone(),
                },
            );

            // A deliver objective turns in items when the player talks to its target.
            let book = quests.book(uuid).cloned().unwrap_or_default();
            for (quest_id, active) in &book.active {
                let Some(quest) = db.quest(quest_id) else {
                    continue;
                };
                for (index, objective) in quest.objectives.iter().enumerate() {
                    if let common::quest::ObjectiveDef::Deliver { item, count, npc } = objective
                        && npc == &giver_id
                        && active.progress.get(index).copied().unwrap_or(0) < *count
                        && inventories
                            .get(event.entity)
                            .is_some_and(|inv| count_item(inv, item) >= *count)
                    {
                        quests.record_event(
                            uuid,
                            &QuestEvent::Deliver {
                                item: item.clone(),
                                amount: *count,
                                npc: giver_id.clone(),
                            },
                        );
                    }
                }
            }

            let book = quests.book(uuid).cloned().unwrap_or_default();
            let available = book.available_from(db, &giver_id);
            let mut lines = vec![format!("{} — {}", giver.name, giver.title)];
            let main_offer = available.iter().copied().find(|quest| !quest.side);
            if let Some(quest) = main_offer.or_else(|| available.first().copied()) {
                lines.push(format!("Quest available: {}", quest.name));
                lines.push(quest.story.clone());
                for line in &quest.dialogue {
                    lines.push(format!("\"{line}\""));
                }
            }
            let ready: Vec<_> = book
                .active
                .keys()
                .filter_map(|id| db.quest(id))
                .filter(|quest| quest.giver == giver_id && book.ready_to_turn_in(db, &quest.id))
                .collect();
            for quest in ready {
                lines.push(format!("Ready to turn in: {}", quest.name));
            }
            send_info(client, lines.join("\n"));

            // Auto-accept the next main story quest from this giver.
            if let Some(quest) = main_offer {
                let _ = quests.accept(uuid, &giver_id, &quest.id);
            }
            // Auto turn-in for ready quests from this giver.
            let ready_ids: Vec<String> = db
                .quests()
                .iter()
                .filter(|q| q.giver == giver_id && book.ready_to_turn_in(db, &q.id))
                .map(|q| q.id.clone())
                .collect();
            for quest_id in ready_ids {
                if let Ok(grant) = quests.turn_in(uuid, &giver_id, &quest_id) {
                    if let Some(mut inv) = inventories.get_mut(event.entity) {
                        push_grant(&mut inv, &grant);
                    }
                    if let Some(mut skills) = skill_sets.get_mut(event.entity)
                        && grant.experience > 0
                    {
                        skills.add_experience(SkillGroupKind::General, grant.experience);
                    }
                    send_info(
                        client,
                        format!(
                            "Quest complete: {}. Reward: {} coins, {} XP.",
                            grant.quest_name, grant.coins, grant.experience
                        ),
                    );
                }
            }
            send_view(client, &quests, uuid);
        }
    }
}

impl ServerEvent for QuestProgressEvent {
    type SystemData<'a> = (
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
        WriteExpect<'a, QuestManager>,
    );

    fn handle(
        events: impl ExactSizeIterator<Item = Self>,
        (players, clients, mut quests): Self::SystemData<'_>,
    ) {
        for event in events {
            let Some(player) = players.get(event.entity) else {
                continue;
            };
            let uuid = player.uuid();
            let updates = quests.record_event(uuid, &event.event);
            if !updates.is_empty() {
                send_view(clients.get(event.entity), &quests, uuid);
            }
        }
    }
}

/// Emit a quest progress event for a player entity.
pub fn emit_progress(ecs: &specs::World, entity: EcsEntity, event: QuestEvent) {
    ecs.read_resource::<EventBus<QuestProgressEvent>>()
        .emit_now(QuestProgressEvent { entity, event });
}
