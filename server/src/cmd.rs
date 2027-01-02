//! # Implementing new commands.
//! To implement a new command provide a handler function
//! in [do_command].
#[cfg(feature = "worldgen")]
use crate::weather::WeatherJob;
use crate::{
    Server, Settings, StateExt,
    client::Client,
    location::Locations,
    login_provider::LoginProvider,
    settings::{
        BanInfo, BanOperation, BanOperationError, EditableSetting, SettingError, WhitelistInfo,
        WhitelistRecord,
        banlist::{BanAction, NormalizedIpAddr},
        server_description::ServerDescription,
        server_physics::ServerPhysicsForceRecord,
    },
    sys::terrain::SpawnEntityData,
    wiring::{self, OutputFormula},
    events::entity_creation::handle_create_npc,
    hunt::HuntRuntime,
};
#[cfg(feature = "worldgen")]
use common::{cmd::SPOT_PARSER, spot::Spot};
use slotmap::Key as _;

use assets::{AssetExt, Ron};
use authc::Uuid;
use chrono::{DateTime, NaiveTime, Timelike, Utc};
use common::{
    CachedSpatialGrid, Damage, DamageKind, Explosion, GroupTarget, LoadoutBuilder, RadiusEffect,
    assets,
    calendar::Calendar,
    cmd::{
        AreaKind, BUFF_PACK, BUFF_PARSER, EntityTarget, KIT_MANIFEST_PATH, KitSpec,
        PRESET_MANIFEST_PATH, ServerChatCommand,
    },
    combat,
    comp::{
        self, AdminRole, Aura, AuraKind, ChatType, Content, GizmoSubscriber, Inventory, Item,
        LightEmitter, LocalizationArg, WaypointArea,
        agent::{FlightMode, PidControllers},
        aura::{AuraKindVariant, AuraTarget},
        buff::{Buff, BuffData, BuffKind, BuffSource, DestInfo, MiscBuffData},
        inventory::{
            item::{ItemDef, ItemKind, MaterialStatManifest, Quality, all_items_expect, tool::AbilityMap},
            slot::Slot,
        },
        invite::InviteKind,
        misc::PortalData,
    },
    depot,
    effect::Effect,
    event::{
        ClientDisconnectEvent, CreateNpcEvent, CreateSpecialEntityEvent, EventBus, ExplosionEvent,
        GroupManipEvent, InitiateInviteEvent, PermanentChange, TamePetEvent,
    },
    generation::{EntityConfig, EntityInfo, SpecialEntity},
    hunt::{
        GUILD_CONTRACTS, GUILD_COIN_ITEM, HUNT_CONTRACTS, MASTER_HUNT, MASTER_HUNT_ID,
        SKIN_RANGE, SkinResult, contract_beast, guild_pay, is_skinning_tool,
    },
    link::Is,
    mythic_beasts::SECRET_BOSSES,
    mythic_round7::{lair_for_territory, titan_unlock, trophy_buff_for, trophy_item_for},
    mythic_content::{
        gear_pieces_for, nearest_territory, set_bonus_for, territory_for, titan_for,
    },
    mounting::{Rider, Volume, VolumeRider},
    npc::{self, get_npc_name},
    outcome::Outcome,
    parse_cmd_args,
    resources::{BattleMode, ProgramTime, Secs, Time, TimeOfDay, TimeScale},
    rtsim::Role,
    spiral::Spiral2d,
    terrain::{Block, BlockKind, CoordinateConversions, SpriteKind, StructureSprite},
    tether::Tethered,
    uid::Uid,
    vol::ReadVol,
};
#[cfg(feature = "worldgen")]
use common::{terrain::TERRAIN_CHUNK_BLOCKS_LG, weather};
use common_net::{
    msg::{DisconnectReason, Notification, PlayerListUpdate, ServerGeneral},
    sync::WorldSyncExt,
};
use common_state::{
    Areas, AreasContainer, BattleModeChangeArea, BlockChange, BuildArea, NoDurabilityArea,
    SpecialAreaError, State,
};
use core::{cmp::Ordering, convert::TryFrom};
use hashbrown::{HashMap, HashSet};
use humantime::Duration as HumanDuration;
use rand::{RngExt, rng};
use specs::{Builder, Entity as EcsEntity, Join, LendJoin, WorldExt, storage::StorageEntry};
use std::{
    fmt::Write, net::SocketAddr, num::NonZeroU32, ops::DerefMut, str::FromStr, sync::Arc,
    time::Duration,
};
use vek::*;
use wiring::{Circuit, Wire, WireNode, WiringAction, WiringActionEffect, WiringElement};
#[cfg(feature = "worldgen")]
use world::util::{LOCALITY, Sampler};

use common::comp::Alignment;
use tracing::{error, info, warn};

pub trait ChatCommandExt {
    fn execute(&self, server: &mut Server, entity: EcsEntity, args: Vec<String>);
}
impl ChatCommandExt for ServerChatCommand {
    fn execute(&self, server: &mut Server, entity: EcsEntity, args: Vec<String>) {
        if let Err(err) = do_command(server, entity, entity, args, self) {
            server.notify_client(
                entity,
                ServerGeneral::server_msg(ChatType::CommandError, err),
            );
        }
    }
}

type CmdResult<T> = Result<T, Content>;

/// Handler function called when the command is executed.
/// # Arguments
/// * `&mut Server` - the `Server` instance executing the command.
/// * `EcsEntity` - an `Entity` corresponding to the player that invoked the
///   command.
/// * `EcsEntity` - an `Entity` for the player on whom the command is invoked.
///   This differs from the previous argument when using /sudo
/// * `Vec<String>` - a `Vec<String>` containing the arguments of the command
///   after the keyword.
/// * `&ChatCommand` - the command to execute with the above arguments --
///   Handler functions must parse arguments from the the given `String`
///   (`parse_args!` exists for this purpose).
///
/// # Returns
///
/// A `Result` that is `Ok` if the command went smoothly, and `Err` if it
/// failed; on failure, the string is sent to the client who initiated the
/// command.
type CommandHandler =
    fn(&mut Server, EcsEntity, EcsEntity, Vec<String>, &ServerChatCommand) -> CmdResult<()>;

fn do_command(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    cmd: &ServerChatCommand,
) -> CmdResult<()> {
    // Make sure your role is at least high enough to execute this command.
    if cmd.needs_role() > server.entity_admin_role(client) {
        return Err(Content::localized_with_args("command-no-permission", [(
            "command_name",
            cmd.keyword(),
        )]));
    }

    let handler: CommandHandler = match cmd {
        ServerChatCommand::Adminify => handle_adminify,
        ServerChatCommand::Airship => handle_spawn_airship,
        ServerChatCommand::Alias => handle_alias,
        ServerChatCommand::AreaAdd => handle_area_add,
        ServerChatCommand::AreaList => handle_area_list,
        ServerChatCommand::AreaRemove => handle_area_remove,
        ServerChatCommand::Aura => handle_aura,
        ServerChatCommand::Ban => handle_ban,
        ServerChatCommand::BanIp => handle_ban_ip,
        ServerChatCommand::BanLog => handle_ban_log,
        ServerChatCommand::BattleMode => handle_battlemode,
        ServerChatCommand::BattleModeForce => handle_battlemode_force,
        ServerChatCommand::Boat => crate::cmd_ocean::handle_boat,
        ServerChatCommand::Body => handle_body,
        ServerChatCommand::Buff => handle_buff,
        ServerChatCommand::Build => handle_build,
        ServerChatCommand::Campfire => handle_spawn_campfire,
        ServerChatCommand::Cave => crate::cmd_ocean::handle_cave,
        ServerChatCommand::Class => handle_class,
        ServerChatCommand::ClassPoint => handle_class_point,
        ServerChatCommand::ClearPersistedTerrain => handle_clear_persisted_terrain,
        ServerChatCommand::CloneStructure => handle_clone_structure,
        ServerChatCommand::Cook => crate::cmd_ocean::handle_cook,
        ServerChatCommand::DeathEffect => handle_death_effect,
        ServerChatCommand::DeleteStructure => handle_delete_structure,
        ServerChatCommand::DebugColumn => handle_debug_column,
        ServerChatCommand::DebugWays => handle_debug_ways,
        ServerChatCommand::Defend => crate::cmd_ocean::handle_defend,
        ServerChatCommand::Dig => crate::cmd_ocean::handle_dig,
        ServerChatCommand::DisconnectAllPlayers => handle_disconnect_all_players,
        ServerChatCommand::Dive => crate::cmd_ocean::handle_dive,
        ServerChatCommand::DropAll => handle_drop_all,
        ServerChatCommand::Dummy => handle_spawn_training_dummy,
        ServerChatCommand::Explosion => handle_explosion,
        ServerChatCommand::Faction => handle_faction,
        ServerChatCommand::Fish => crate::cmd_ocean::handle_fish,
        ServerChatCommand::GiveItem => handle_give_item,
        ServerChatCommand::Gizmos => handle_gizmos,
        ServerChatCommand::GizmosRange => handle_gizmos_range,
        ServerChatCommand::Goto => handle_goto,
        ServerChatCommand::GotoRand => handle_goto_rand,
        ServerChatCommand::Group => handle_group,
        ServerChatCommand::GroupInvite => handle_group_invite,
        ServerChatCommand::GroupKick => handle_group_kick,
        ServerChatCommand::GroupLeave => handle_group_leave,
        ServerChatCommand::GroupPromote => handle_group_promote,
        ServerChatCommand::Health => handle_health,
        ServerChatCommand::Hunt => handle_hunt,
        ServerChatCommand::Boat => crate::cmd_ocean::handle_boat,
        ServerChatCommand::Cave => crate::cmd_ocean::handle_cave,
        ServerChatCommand::City => crate::cmd_ocean::handle_city,
        ServerChatCommand::Contest => crate::cmd_ocean::handle_contest,
        ServerChatCommand::Trade => crate::cmd_ocean::handle_trade,
        ServerChatCommand::Cook => crate::cmd_ocean::handle_cook,
        ServerChatCommand::Defend => crate::cmd_ocean::handle_defend,
        ServerChatCommand::Dig => crate::cmd_ocean::handle_dig,
        ServerChatCommand::Dive => crate::cmd_ocean::handle_dive,
        ServerChatCommand::Fish => crate::cmd_ocean::handle_fish,
        ServerChatCommand::Lever => crate::cmd_ocean::handle_lever,
        ServerChatCommand::Map => crate::cmd_ocean::handle_map,
        ServerChatCommand::Net => crate::cmd_ocean::handle_net,
        ServerChatCommand::Quest => crate::cmd_ocean::handle_quest,
        ServerChatCommand::Story => crate::quest::handle_story_command,
        ServerChatCommand::Recipes => crate::cmd_ocean::handle_recipes,
        ServerChatCommand::Resist => crate::cmd_ocean::handle_resist,
        ServerChatCommand::Skill => crate::cmd_ocean::handle_skill,
        ServerChatCommand::Sky => crate::cmd_ocean::handle_sky,
        ServerChatCommand::Trophy => crate::cmd_ocean::handle_trophy,
        ServerChatCommand::Use => crate::cmd_ocean::handle_use,
        ServerChatCommand::Village => crate::cmd_ocean::handle_village,
        ServerChatCommand::Port => crate::cmd_ocean::handle_port,
        ServerChatCommand::IntoNpc => handle_into_npc,
        ServerChatCommand::JoinFaction => handle_join_faction,
        ServerChatCommand::Jump => handle_jump,
        ServerChatCommand::Kick => handle_kick,
        ServerChatCommand::Kill => handle_kill,
        ServerChatCommand::KillNpcs => handle_kill_npcs,
        ServerChatCommand::Kingdom => handle_kingdom,
        ServerChatCommand::Kit => handle_kit,
        ServerChatCommand::Lantern => handle_lantern,
        ServerChatCommand::Lever => crate::cmd_ocean::handle_lever,
        ServerChatCommand::Light => handle_light,
        ServerChatCommand::MakeBlock => handle_make_block,
        ServerChatCommand::MakeNpc => handle_make_npc,
        ServerChatCommand::MakeSprite => handle_make_sprite,
        ServerChatCommand::Map => crate::cmd_ocean::handle_map,
        ServerChatCommand::Motd => handle_motd,
        ServerChatCommand::Net => crate::cmd_ocean::handle_net,
        ServerChatCommand::Object => handle_object,
        ServerChatCommand::Outcome => handle_outcome,
        ServerChatCommand::PermitBuild => handle_permit_build,
        ServerChatCommand::Players => handle_players,
        ServerChatCommand::Poise => handle_poise,
        ServerChatCommand::Portal => handle_spawn_portal,
        ServerChatCommand::ResetRecipes => handle_reset_recipes,
        ServerChatCommand::Rank => handle_rank,
        ServerChatCommand::Quest => crate::cmd_ocean::handle_quest,
        ServerChatCommand::Story => crate::quest::handle_story_command,
        ServerChatCommand::Recipes => crate::cmd_ocean::handle_recipes,
        ServerChatCommand::Region => handle_region,
        ServerChatCommand::Resist => crate::cmd_ocean::handle_resist,
        ServerChatCommand::ReloadChunks => handle_reload_chunks,
        ServerChatCommand::RemoveLights => handle_remove_lights,
        ServerChatCommand::Respawn => handle_respawn,
        ServerChatCommand::RevokeBuild => handle_revoke_build,
        ServerChatCommand::RevokeBuildAll => handle_revoke_build_all,
        ServerChatCommand::RollbackEdits => handle_rollback_edits,
        ServerChatCommand::Safezone => handle_safezone,
        ServerChatCommand::Say => handle_say,
        ServerChatCommand::ServerPhysics => handle_server_physics,
        ServerChatCommand::SetBodyType => handle_set_body_type,
        ServerChatCommand::SetMotd => handle_set_motd,
        ServerChatCommand::SetWaypoint => handle_set_waypoint,
        ServerChatCommand::Ship => handle_ship,
        ServerChatCommand::Site => handle_site,
        ServerChatCommand::Skill => crate::cmd_ocean::handle_skill,
        ServerChatCommand::SkillPoint => handle_skill_point,
        ServerChatCommand::SkillPreset => handle_skill_preset,
        ServerChatCommand::Sky => crate::cmd_ocean::handle_sky,
        ServerChatCommand::Spawn => handle_spawn,
        ServerChatCommand::Spot => handle_spot,
        ServerChatCommand::Sudo => handle_sudo,
        ServerChatCommand::Tell => handle_tell,
        ServerChatCommand::Time => handle_time,
        ServerChatCommand::TimeScale => handle_time_scale,
        ServerChatCommand::Tp => handle_tp,
        ServerChatCommand::Trophy => crate::cmd_ocean::handle_trophy,
        ServerChatCommand::RtsimTp => handle_rtsim_tp,
        ServerChatCommand::RtsimInfo => handle_rtsim_info,
        ServerChatCommand::RtsimNpc => handle_rtsim_npc,
        ServerChatCommand::RtsimPurge => handle_rtsim_purge,
        ServerChatCommand::RtsimChunk => handle_rtsim_chunk,
        ServerChatCommand::Unban => handle_unban,
        ServerChatCommand::UnbanIp => handle_unban_ip,
        ServerChatCommand::Use => crate::cmd_ocean::handle_use,
        ServerChatCommand::Version => handle_version,
        ServerChatCommand::Village => crate::cmd_ocean::handle_village,
        ServerChatCommand::Wiring => handle_spawn_wiring,
        ServerChatCommand::Whitelist => handle_whitelist,
        ServerChatCommand::World => handle_world,
        ServerChatCommand::WorldMode => handle_world_mode,
        ServerChatCommand::Difficulty => handle_difficulty,
        ServerChatCommand::SetSpawn => handle_set_spawn,
        ServerChatCommand::Trader => handle_trader,
        ServerChatCommand::SurvivalGoals => handle_survival_goals,
        ServerChatCommand::MakeVolume => handle_make_volume,
        ServerChatCommand::Location => handle_location,
        ServerChatCommand::CreateLocation => handle_create_location,
        ServerChatCommand::DeleteLocation => handle_delete_location,
        ServerChatCommand::WeatherZone => handle_weather_zone,
        ServerChatCommand::Lightning => handle_lightning,
        ServerChatCommand::Scale => handle_scale,
        ServerChatCommand::RepairEquipment => handle_repair_equipment,
        ServerChatCommand::Tether => handle_tether,
        ServerChatCommand::DestroyTethers => handle_destroy_tethers,
        ServerChatCommand::Mount => handle_mount,
        ServerChatCommand::Dismount => handle_dismount,
    };

    handler(server, client, target, args, cmd)
}

fn key_matches(key: impl slotmap::Key, query: &str) -> bool {
    let key = format!("{:?}", key.data());
    if query.contains("v") {
        key == query
    } else if let Some((idx, _)) = key.split_once('v') {
        idx == query
    } else {
        false
    }
}

// Fallibly get position of entity with the given descriptor (used for error
// message).
fn position(server: &Server, entity: EcsEntity, descriptor: &str) -> CmdResult<comp::Pos> {
    server
        .state
        .ecs()
        .read_storage::<comp::Pos>()
        .get(entity)
        .copied()
        .ok_or_else(|| {
            Content::localized_with_args("command-position-unavailable", [("target", descriptor)])
        })
}

fn insert_or_replace_component<C: specs::Component>(
    server: &mut Server,
    entity: EcsEntity,
    component: C,
    descriptor: &str,
) -> CmdResult<()> {
    server
        .state
        .ecs_mut()
        .write_storage()
        .insert(entity, component)
        .and(Ok(()))
        .map_err(|_| Content::localized_with_args("command-entity-dead", [("entity", descriptor)]))
}

fn uuid(server: &Server, entity: EcsEntity, descriptor: &str) -> CmdResult<Uuid> {
    server
        .state
        .ecs()
        .read_storage::<comp::Player>()
        .get(entity)
        .map(|player| player.uuid())
        .ok_or_else(|| {
            Content::localized_with_args("command-player-info-unavailable", [(
                "target", descriptor,
            )])
        })
}

fn socket_addr(server: &Server, entity: EcsEntity, descriptor: &str) -> CmdResult<SocketAddr> {
    server
        .state
        .ecs()
        .read_storage::<Client>()
        .get(entity)
        .ok_or_else(|| {
            Content::localized_with_args("command-entity-has-no-client", [("target", descriptor)])
        })?
        .connected_from_addr()
        .socket_addr()
        .ok_or_else(|| {
            Content::localized_with_args("command-client-has-no-socketaddr", [(
                "target", descriptor,
            )])
        })
}

fn real_role(server: &Server, uuid: Uuid, descriptor: &str) -> CmdResult<AdminRole> {
    server
        .editable_settings()
        .admins
        .get(&uuid)
        .map(|record| record.role.into())
        .ok_or_else(|| {
            Content::localized_with_args("command-player-role-unavailable", [(
                "target", descriptor,
            )])
        })
}

// Fallibly get uid of entity with the given descriptor (used for error
// message).
fn uid(server: &Server, target: EcsEntity, descriptor: &str) -> CmdResult<Uid> {
    server
        .state
        .ecs()
        .read_storage::<Uid>()
        .get(target)
        .copied()
        .ok_or_else(|| {
            Content::localized_with_args("command-uid-unavailable", [("target", descriptor)])
        })
}

fn area(server: &mut Server, area_name: &str, kind: &str) -> CmdResult<depot::Id<Aabb<i32>>> {
    get_areas_mut(kind, &mut server.state)?
        .area_metas()
        .get(area_name)
        .copied()
        .ok_or_else(|| {
            Content::localized_with_args("command-area-not-found", [("area", area_name)])
        })
}

// Prevent use through sudo.
fn no_sudo(client: EcsEntity, target: EcsEntity) -> CmdResult<()> {
    if client == target {
        Ok(())
    } else {
        // This happens when [ab]using /sudo
        Err(Content::localized("command-no-sudo"))
    }
}

fn can_send_message(target: EcsEntity, server: &mut Server) -> CmdResult<()> {
    if server
        .state
        .ecs()
        .read_storage::<Client>()
        .get(target)
        .is_none_or(|client| !client.client_type.can_send_message())
    {
        Err(Content::localized("command-cannot-send-message-hidden"))
    } else {
        Ok(())
    }
}

/// Ensure that client role is above target role, for the purpose of performing
/// some (often permanent) administrative action on the target.  Note that this
/// function is *not* a replacement for actually verifying that the client
/// should be able to execute the command at all, which still needs to be
/// rechecked, nor does it guarantee that either the client or the target
/// actually have an entry in the admin settings file.
///
/// For our purposes, there are *two* roles--temporary role, and permanent role.
/// For the purpose of these checks, currently *any* permanent role overrides
/// *any* temporary role (this may change if more roles are added that aren't
/// moderator or administrator).  If the permanent roles match, the temporary
/// roles are used as a tiebreaker.  /adminify should ensure that no one's
/// temporary role can be different from their permanent role without someone
/// with a higher role than their permanent role allowing it, and only permanent
/// roles should be recorded in the settings files.
fn verify_above_role(
    server: &mut Server,
    (client, client_uuid): (EcsEntity, Uuid),
    (player, player_uuid): (EcsEntity, Uuid),
    reason: Content,
) -> CmdResult<()> {
    let client_temp = server.entity_admin_role(client);
    let client_perm = server
        .editable_settings()
        .admins
        .get(&client_uuid)
        .map(|record| record.role);

    let player_temp = server.entity_admin_role(player);
    let player_perm = server
        .editable_settings()
        .admins
        .get(&player_uuid)
        .map(|record| record.role);

    if client_perm > player_perm || client_perm == player_perm && client_temp > player_temp {
        Ok(())
    } else {
        Err(reason)
    }
}

fn find_alias(ecs: &specs::World, alias: &str, find_hidden: bool) -> CmdResult<(EcsEntity, Uuid)> {
    (
        &ecs.entities(),
        &ecs.read_storage::<comp::Player>(),
        &ecs.read_storage::<Client>(),
    )
        .join()
        .find(|(_, player, client)| {
            // If `find_hidden` is set to false, disallow discovering this player using ie.
            // /tell or /group_invite
            player.alias == alias && (client.client_type.emit_login_events() || find_hidden)
        })
        .map(|(entity, player, _)| (entity, player.uuid()))
        .ok_or_else(|| {
            Content::localized_with_args("command-player-not-found", [("player", alias)])
        })
}

fn find_uuid(ecs: &specs::World, uuid: Uuid) -> CmdResult<EcsEntity> {
    (&ecs.entities(), &ecs.read_storage::<comp::Player>())
        .join()
        .find(|(_, player)| player.uuid() == uuid)
        .map(|(entity, _)| entity)
        .ok_or_else(|| {
            Content::localized_with_args("command-player-uuid-not-found", [(
                "uuid",
                uuid.to_string(),
            )])
        })
}

fn find_username(server: &mut Server, username: &str) -> CmdResult<Uuid> {
    server
        .state
        .mut_resource::<LoginProvider>()
        .username_to_uuid(username)
        .map_err(|_| {
            Content::localized_with_args("command-username-uuid-unavailable", [(
                "username", username,
            )])
        })
}

/// NOTE: Intended to be run only on logged-in clients.
fn uuid_to_username(
    server: &mut Server,
    fallback_entity: EcsEntity,
    uuid: Uuid,
) -> CmdResult<String> {
    let make_err = || {
        Content::localized_with_args("command-uuid-username-unavailable", [(
            "uuid",
            uuid.to_string(),
        )])
    };
    let player_storage = server.state.ecs().read_storage::<comp::Player>();

    let fallback_alias = &player_storage
        .get(fallback_entity)
        .ok_or_else(make_err)?
        .alias;

    server
        .state
        .ecs()
        .read_resource::<LoginProvider>()
        .uuid_to_username(uuid, fallback_alias)
        .map_err(|_| make_err())
}

fn edit_setting_feedback<S: EditableSetting>(
    server: &mut Server,
    client: EcsEntity,
    result: Option<(Content, Result<(), SettingError<S>>)>,
    failure: impl FnOnce() -> Content,
) -> CmdResult<()> {
    let (info, result) = result.ok_or_else(failure)?;
    match result {
        Ok(()) => {
            server.notify_client(
                client,
                ServerGeneral::server_msg(ChatType::CommandInfo, info),
            );
            Ok(())
        },
        Err(setting_error) => edit_setting_error_feedback(server, client, setting_error, || info),
    }
}

fn edit_banlist_feedback(
    server: &mut Server,
    client: EcsEntity,
    result: Result<(), BanOperationError>,
    // Message to provide if the edit was succesful (even if an IO error occurred, since the
    // setting will still be changed in memory)
    info: impl FnOnce() -> Content,
    // Message to provide if the edit was cancelled due to it having no effect.
    failure: impl FnOnce() -> Content,
) -> CmdResult<()> {
    match result {
        Ok(()) => {
            server.notify_client(
                client,
                ServerGeneral::server_msg(ChatType::CommandInfo, info()),
            );
            Ok(())
        },
        // TODO: whether there is a typo and the supplied username has no ban entry or if the
        // target was already banned/unbanned, the user of this command will always get the same
        // error message here, which seems like it could be misleading.
        Err(BanOperationError::NoEffect) => Err(failure()),
        Err(BanOperationError::EditFailed(setting_error)) => {
            edit_setting_error_feedback(server, client, setting_error, info)
        },
    }
}

fn edit_setting_error_feedback<S: EditableSetting>(
    server: &mut Server,
    client: EcsEntity,
    setting_error: SettingError<S>,
    info: impl FnOnce() -> Content,
) -> CmdResult<()> {
    match setting_error {
        SettingError::Io(err) => {
            let info = info();
            warn!(
                ?err,
                "Failed to write settings file to disk, but succeeded in memory (success message: \
                 {:?})",
                info,
            );
            server.notify_client(
                client,
                ServerGeneral::server_msg(
                    ChatType::CommandError,
                    Content::localized_with_args("command-error-write-settings", [
                        ("error", Content::Plain(format!("{:?}", err))),
                        ("message", info),
                    ]),
                ),
            );
            Ok(())
        },
        SettingError::Integrity(err) => Err(Content::localized_with_args(
            "command-error-while-evaluating-request",
            [("error", format!("{err:?}"))],
        )),
    }
}

fn handle_drop_all(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let pos = position(server, target, "target")?;

    let mut items = Vec::new();
    if let Some(mut inventory) = server
        .state
        .ecs()
        .write_storage::<Inventory>()
        .get_mut(target)
    {
        items = inventory.drain().collect();
    }

    let mut rng = rng();

    let item_to_place = items
        .into_iter()
        .filter(|i| !matches!(i.quality(), Quality::Debug));
    for item in item_to_place {
        let vel = Vec3::new(
            rng.random_range(-0.1..0.1),
            rng.random_range(-0.1..0.1),
            0.5,
        );

        server.state.create_item_drop(
            comp::Pos(Vec3::new(
                pos.0.x + rng.random_range(5.0..10.0),
                pos.0.y + rng.random_range(5.0..10.0),
                pos.0.z + 5.0,
            )),
            comp::Ori::default(),
            comp::Vel(vel),
            comp::PickupItem::new(item, ProgramTime(server.state.get_program_time()), true),
            None,
        );
    }

    Ok(())
}

fn handle_world_mode(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let Some(name) = args.first() else {
        return Err(Content::Plain(
            "Usage: /world_mode <survival|creative>".to_string(),
        ));
    };
    let mode = match name.to_ascii_lowercase().as_str() {
        "survival" => common::world_mode::WorldMode::Survival,
        "creative" => common::world_mode::WorldMode::Creative,
        _ => {
            return Err(Content::Plain(
                "Mode must be survival or creative.".to_string(),
            ));
        },
    };
    let data_dir = server.data_dir();
    let state = crate::world_mode::switch_mode(&data_dir.path, mode).ok_or_else(|| {
        Content::Plain("This world cannot change mode.".to_string())
    })?;
    server.settings_mut().gameplay.mode = state.mode;
    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain(format!("World mode is now {:?}.", state.mode)),
        ),
    );
    Ok(())
}

fn handle_difficulty(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    use common::world_mode::{Difficulty, WorldMode};
    let mode = server.settings().gameplay.mode;
    if let Some(name) = args.first() {
        let difficulty = Difficulty::from_key(name).ok_or_else(|| {
            Content::Plain("Difficulty must be peaceful, normal or hard.".to_string())
        })?;
        let data_dir = server.data_dir();
        let state = crate::world_mode::switch_difficulty(&data_dir.path, difficulty)
            .ok_or_else(|| Content::Plain("This world cannot change difficulty.".to_string()))?;
        server.settings_mut().gameplay.difficulty = state.difficulty;
        let effective = common::world_mode::effective_difficulty(mode, state.difficulty);
        let suffix = if mode.is_hardcore() {
            " Hardcore always plays at Hard."
        } else {
            ""
        };
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::Plain(format!(
                    "Difficulty is now {}.{suffix}",
                    effective.label()
                )),
            ),
        );
    } else {
        let effective = server.settings().gameplay.effective_difficulty();
        let suffix = if mode.is_hardcore() {
            " (Hardcore always uses Hard)"
        } else {
            ""
        };
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::Plain(format!(
                    "Difficulty: {}.{} Use /difficulty <peaceful|normal|hard>.{suffix}",
                    effective.label(),
                    effective.description(),
                )),
            ),
        );
        let _ = WorldMode::ALL;
    }
    Ok(())
}

fn handle_survival_goals(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain(
                "Starter goals: get wood, make a tool, find a town. Then sell junk and buy food from the starter trader."
                    .to_string(),
            ),
        ),
    );
    Ok(())
}

fn handle_set_spawn(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let pos = position(server, target, "target")?.0;
    let near_bed = {
        let terrain = server
            .state
            .ecs()
            .read_resource::<common::terrain::TerrainGrid>();
        let base = pos.map(|e| e.floor() as i32);
        let mut found = false;
        'search: for dx in -5..=5 {
            for dy in -5..=5 {
                for dz in -3..=3 {
                    let block_pos = base + Vec3::new(dx, dy, dz);
                    if let Ok(block) = terrain.get(block_pos)
                        && let Some(sprite) = block.get_sprite()
                        && matches!(
                            sprite,
                            SpriteKind::Bedroll
                                | SpriteKind::BedrollSnow
                                | SpriteKind::BedrollPirate
                                |                             SpriteKind::BedWoodWoodlandHead
                                | SpriteKind::BedWoodWoodlandMiddle
                                | SpriteKind::BedWoodWoodlandTail
                                | SpriteKind::BedCliffHead
                                | SpriteKind::BedCliffMiddle
                                | SpriteKind::BedCliffTail
                                | SpriteKind::BedCoastalHead
                                | SpriteKind::BedCoastalMiddle
                                | SpriteKind::BedCoastalTail
                        )
                    {
                        found = true;
                        break 'search;
                    }
                }
            }
        }
        found
    };
    let has_waystone = server
        .state
        .ecs()
        .read_storage::<Inventory>()
        .get(target)
        .is_some_and(|inv| {
            inv.slots_with_id().any(|(_, slot)| {
                slot.as_ref().is_some_and(|item| {
                    item.item_definition_id().itemdef_id()
                        == Some(common::sky_caves::WAYSTONE_ITEM)
                })
            })
        });
    if !near_bed && !has_waystone {
        return Err(Content::Plain(
            "You must stand near a bed or carry a waystone to set your spawn.".to_string(),
        ));
    }
    let data_dir = server.data_dir();
    common::world_mode::save_world_spawn(&data_dir.path, common::world_mode::WorldSpawn {
        pos: Some([pos.x, pos.y, pos.z]),
    })
    .map_err(|error| Content::Plain(format!("Could not save spawn point: {error}")))?;
    server
        .state
        .ecs()
        .write_storage::<comp::WorldSpawnPoint>()
        .insert(target, comp::WorldSpawnPoint(Some(pos)))
        .ok();
    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain(
                "Spawn point set. You will return here when you die.".to_string(),
            ),
        ),
    );
    Ok(())
}

fn trader_inventory_coins(inventory: &Inventory) -> u32 {
    inventory
        .slots_with_id()
        .filter_map(|(_, slot)| slot.as_ref())
        .filter(|item| {
            item.item_definition_id().itemdef_id() == Some(common::trader::COIN_ITEM)
        })
        .map(|item| item.amount())
        .sum()
}

fn trader_take_coins(
    inventory: &mut Inventory,
    amount: u32,
    ability_map: &AbilityMap,
    msm: &MaterialStatManifest,
) -> bool {
    if trader_inventory_coins(inventory) < amount {
        return false;
    }
    let mut left = amount;
    let slots = inventory
        .slots_with_id()
        .filter_map(|(slot, item)| {
            item.as_ref()
                .filter(|item| {
                    item.item_definition_id().itemdef_id() == Some(common::trader::COIN_ITEM)
                })
                .map(|item| (slot, item.amount()))
        })
        .collect::<Vec<_>>();
    for (slot, have) in slots {
        if left == 0 {
            break;
        }
        let take = have.min(left);
        if let Some(nz) = std::num::NonZeroU32::new(take) {
            inventory.take_amount(slot, nz, ability_map, msm);
            left -= take;
        }
    }
    left == 0
}

fn handle_trader(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    use common::trader;
    let action = args
        .iter()
        .map(|arg| arg.to_ascii_lowercase())
        .collect::<Vec<_>>();
    let action = match action.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => "prices".to_string(),
        ["prices"] => "prices".to_string(),
        ["sell"] => "sell".to_string(),
        ["buy", key] => format!("buy:{key}"),
        ["buy_tool"] => "buy:tool".to_string(),
        ["buy_food"] => "buy:food".to_string(),
        ["repair"] => "repair".to_string(),
        _ => {
            return Err(Content::Plain(
                "Usage: /trader <prices|sell|buy <item_key>|repair>".to_string(),
            ));
        },
    };

    let pos = position(server, target, "target")?.0;
    // Player level from the overworld story XP ladder (gates one shop item).
    let player_level = {
        let ecs = server.state.ecs();
        let key = ecs
            .read_storage::<comp::Player>()
            .get(target)
            .map(|player| player.uuid().to_string());
        key.map(|key| {
            ecs.read_resource::<crate::quest::QuestRuntime>()
                .level_of(&key)
        })
        .unwrap_or(1)
    };
    let trader_pos = server.state.ecs().read_resource::<crate::SpawnPoint>().0;
    if pos.distance(trader_pos) > trader::RANGE + 12.0 {
        return Err(Content::Plain(
            "The starter trader is in the first town. Walk closer and try again.".to_string(),
        ));
    }

    if action == "prices" {
        for line in trader::price_lines() {
            server.notify_client(
                client,
                ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(line)),
            );
        }
        return Ok(());
    }

    let message = {
    let ecs = server.state.ecs();
    let ability_map = (*ecs.read_resource::<AbilityMap>()).clone();
    let msm = (*ecs.read_resource::<MaterialStatManifest>()).clone();
    let mut inventories = ecs.write_storage::<Inventory>();
    let Some(mut inventory) = inventories.get_mut(target) else {
        return Err(Content::Plain("You have no inventory.".to_string()));
    };
    let coins = trader_inventory_coins(&inventory);

    let message = match action.as_str() {
        "sell" => {
            let mut sold = 0u32;
            let mut gained = 0u32;
            let junk_slots = inventory
                .slots_with_id()
                .filter_map(|(slot, slot_item)| {
                    let item = slot_item.as_ref()?;
                    let id = item.item_definition_id().itemdef_id()?.to_owned();
                    trader::junk_price(&id).map(|price| (slot, price, item.amount()))
                })
                .collect::<Vec<_>>();
            for (slot, price, amount) in junk_slots {
                if let Some(nz) = std::num::NonZeroU32::new(amount) {
                    inventory.take_amount(slot, nz, &ability_map, &msm);
                    sold += amount;
                    gained += price * amount;
                }
            }
            if sold == 0 {
                return Err(Content::Plain(
                    "You have no junk the trader wants (twigs, stones, rock, hide, leather strips)."
                        .to_string(),
                ));
            }
            let mut coin_item = Item::new_from_asset(trader::COIN_ITEM)
                .map_err(|_| Content::Plain("Coin item is missing.".to_string()))?;
            let _ = coin_item.set_amount(gained);
            if inventory.push(coin_item).is_err() {
                return Err(Content::Plain("Your inventory is full.".to_string()));
            }
            format!("Sold {sold} junk for {gained} coins.")
        },
        other if other.starts_with("buy:") => {
            let key = &other[4..];
            let Some(entry) = trader::shop_item(key) else {
                return Err(Content::Plain(format!(
                    "Unknown shop item '{key}'. Use /trader prices to see the list."
                )));
            };
            if entry.level_req > player_level {
                return Err(Content::Plain(trader::level_locked_line(
                    entry.level_req,
                    entry.name,
                )));
            }
            let (item_id, name, price) = (entry.item, entry.name, entry.price);
            if !trader_take_coins(&mut inventory, price, &ability_map, &msm) {
                return Err(Content::Plain(trader::cannot_afford_line(price, coins)));
            }
            let mut item = Item::new_from_asset(item_id)
                .map_err(|_| Content::Plain(format!("The trader is out of {name}.")))?;
            let _ = item.set_amount(1);
            if inventory.push(item).is_err() {
                // Return the coins if the item does not fit.
                let mut refund = Item::new_from_asset(trader::COIN_ITEM)
                    .map_err(|_| Content::Plain("Coin item is missing.".to_string()))?;
                let _ = refund.set_amount(price);
                let _ = inventory.push(refund);
                return Err(Content::Plain("Your inventory is full.".to_string()));
            }
            format!("Bought {name} for {price} coins.")
        },
        "repair" => {
            let worn = inventory
                .slots_with_id()
                .find_map(|(slot, slot_item)| {
                    let item = slot_item.as_ref()?;
                    (item.has_durability() && item.durability_lost().unwrap_or(0) > 0)
                        .then_some((slot, item.durability_lost().unwrap_or(0)))
                });
            let Some((slot, lost)) = worn else {
                return Err(Content::Plain(
                    "You have no worn tool or gear to repair.".to_string(),
                ));
            };
            if !trader_take_coins(&mut inventory, trader::REPAIR_PRICE, &ability_map, &msm) {
                return Err(Content::Plain(trader::cannot_afford_line(
                    trader::REPAIR_PRICE,
                    coins,
                )));
            }
            inventory.repair_item_at_slot(Slot::Inventory(slot), &ability_map, &msm);
            format!(
                "Repaired your worn item ({lost} durability lost) for {} coins.",
                trader::REPAIR_PRICE
            )
        },
        _ => "prices".to_string(),
    };
    message
    };

    {
        let mut inventory_update_buffers = server
        .state
        .ecs_mut()
        .write_storage::<comp::InventoryUpdateBuffer>();
        if let Some(buf) = inventory_update_buffers.get_mut(target) {
            buf.push(comp::InventoryUpdateEvent::Given);
        }
    }
    server.notify_client(
        client,
        ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(message)),
    );
    Ok(())
}

fn structure_center(server: &Server, target: EcsEntity) -> CmdResult<Vec3<i32>> {
    server
        .state
        .read_storage::<comp::Pos>()
        .get(target)
        .map(|pos| pos.0.map(|e| e.floor() as i32))
        .ok_or_else(|| Content::Plain("No position for target.".to_string()))
}

fn handle_clone_structure(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let (dx, dy, dz, radius) = parse_cmd_args!(args, i32, i32, i32, i32);
    let (Some(dx), Some(dy), Some(dz)) = (dx, dy, dz) else {
        return Err(Content::Plain(
            "Usage: /clone_structure <dx> <dy> <dz> [radius]".to_string(),
        ));
    };
    let radius = radius.unwrap_or(4).clamp(0, 32);
    let center = structure_center(server, target)?;
    let offset = Vec3::new(dx, dy, dz);
    let blocks: Vec<(Vec3<i32>, Block)> = {
        let terrain = server
            .state
            .ecs()
            .read_resource::<common::terrain::TerrainGrid>();
        let mut source = Vec::new();
        for x in -radius..=radius {
            for y in -radius..=radius {
                for z in -radius..=radius {
                    let pos = center + Vec3::new(x, y, z);
                    if let Ok(block) = terrain.get(pos) {
                        source.push((pos, *block));
                    }
                }
            }
        }
        source
    };
    let count = blocks.len();
    {
        let mut block_change = server
            .state
            .ecs_mut()
            .write_resource::<BlockChange>();
        for (pos, block) in blocks {
            let dest = pos + offset;
            if block_change.can_set_block(dest) {
                block_change.set(dest, block);
            }
        }
    }
    server.notify_client(
        _client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain(format!("Cloned {} blocks by {:?}.", count, offset)),
        ),
    );
    Ok(())
}

fn handle_delete_structure(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let radius = parse_cmd_args!(args, i32);
    let radius = radius.unwrap_or(4).clamp(0, 32);
    let center = structure_center(server, target)?;
    let air = Block::air(SpriteKind::Empty);
    let mut count = 0usize;
    {
        let mut block_change = server
            .state
            .ecs_mut()
            .write_resource::<BlockChange>();
        for x in -radius..=radius {
            for y in -radius..=radius {
                for z in -radius..=radius {
                    let pos = center + Vec3::new(x, y, z);
                    if block_change.can_set_block(pos) {
                        block_change.set(pos, air);
                        count += 1;
                    }
                }
            }
        }
    }
    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain(format!("Cleared {} blocks.", count)),
        ),
    );
    Ok(())
}

fn handle_give_item(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(item_name), give_amount_opt) = parse_cmd_args!(args, String, u32) {
        let give_amount = give_amount_opt.unwrap_or(1);
        if let Ok(item) = Item::new_from_asset(&item_name.replace(['/', '\\'], "."))
            .inspect_err(|error| error!(?error, "Failed to parse item asset!"))
        {
            let mut item: Item = item;
            let mut res = Ok(());

            const MAX_GIVE_AMOUNT: u32 = 2000;
            // Cap give_amount for non-stackable items
            let give_amount = if item.is_stackable() {
                give_amount
            } else {
                give_amount.min(MAX_GIVE_AMOUNT)
            };

            if let Ok(()) = item.set_amount(give_amount) {
                server
                    .state
                    .ecs()
                    .write_storage::<Inventory>()
                    .get_mut(target)
                    .map(|mut inv| {
                        // NOTE: Deliberately ignores items that couldn't be pushed.
                        if inv.push(item).is_err() {
                            res = Err(Content::localized_with_args(
                                "command-give-inventory-full",
                                [("total", give_amount as u64), ("given", 0)],
                            ));
                        }
                    });
            } else {
                let ability_map = server.state.ecs().read_resource::<AbilityMap>();
                let msm = server.state.ecs().read_resource::<MaterialStatManifest>();
                // This item can't stack. Give each item in a loop.
                server
                    .state
                    .ecs()
                    .write_storage::<Inventory>()
                    .get_mut(target)
                    .map(|mut inv| {
                        for i in 0..give_amount {
                            // NOTE: Deliberately ignores items that couldn't be pushed.
                            if inv.push(item.duplicate(&ability_map, &msm)).is_err() {
                                res = Err(Content::localized_with_args(
                                    "command-give-inventory-full",
                                    [("total", give_amount as u64), ("given", i as u64)],
                                ));
                                break;
                            }
                        }
                    });
            }

            if res.is_ok() {
                let msg = ServerGeneral::server_msg(
                    ChatType::CommandInfo,
                    Content::localized_with_args("command-give-inventory-success", [
                        ("total", LocalizationArg::from(give_amount as u64)),
                        ("item", LocalizationArg::from(item_name)),
                    ]),
                );
                server.notify_client(client, msg);
            }

            let mut inventory_update_buffers = server
                .state
                .ecs_mut()
                .write_storage::<comp::InventoryUpdateBuffer>();
            if let Some(buf) = inventory_update_buffers.get_mut(target) {
                buf.push(comp::InventoryUpdateEvent::Given);
            }

            res
        } else {
            Err(Content::localized_with_args("command-invalid-item", [(
                "item", item_name,
            )]))
        }
    } else {
        Err(action.help_content())
    }
}

fn handle_gizmos(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(kind), gizmo_target) = parse_cmd_args!(args, String, EntityTarget) {
        let mut subscribers = server.state().ecs().write_storage::<GizmoSubscriber>();

        let gizmo_target = gizmo_target
            .map(|gizmo_target| get_entity_target(gizmo_target, server))
            .transpose()?
            .map(|gizmo_target| {
                server
                    .state()
                    .ecs()
                    .read_storage()
                    .get(gizmo_target)
                    .copied()
                    .ok_or(Content::localized("command-entity-dead"))
            })
            .transpose()?;

        match kind.as_str() {
            "All" => {
                let subscriber = subscribers
                    .entry(target)
                    .map_err(|_| Content::localized("command-entity-dead"))?
                    .or_insert_with(Default::default);
                let context = match gizmo_target {
                    Some(uid) => comp::gizmos::GizmoContext::EnabledWithTarget(uid),
                    None => comp::gizmos::GizmoContext::Enabled,
                };
                for (_, ctx) in subscriber.gizmos.iter_mut() {
                    *ctx = context.clone();
                }
                Ok(())
            },
            "None" => {
                subscribers.remove(target);
                Ok(())
            },
            s => {
                if let Ok(kind) = comp::gizmos::GizmoSubscription::from_str(s) {
                    let subscriber = subscribers
                        .entry(target)
                        .map_err(|_| Content::localized("command-entity-dead"))?
                        .or_insert_with(Default::default);

                    subscriber.gizmos[kind] = match gizmo_target {
                        Some(uid) => comp::gizmos::GizmoContext::EnabledWithTarget(uid),
                        None => match subscriber.gizmos[kind] {
                            comp::gizmos::GizmoContext::Disabled => {
                                comp::gizmos::GizmoContext::Enabled
                            },
                            comp::gizmos::GizmoContext::Enabled
                            | comp::gizmos::GizmoContext::EnabledWithTarget(_) => {
                                comp::gizmos::GizmoContext::Disabled
                            },
                        },
                    };

                    Ok(())
                } else {
                    Err(action.help_content())
                }
            },
        }
    } else {
        Err(action.help_content())
    }
}

fn handle_gizmos_range(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(range) = parse_cmd_args!(args, f32) {
        let mut subscribers = server.state().ecs().write_storage::<GizmoSubscriber>();
        subscribers
            .entry(target)
            .map_err(|_| Content::localized("command-entity-dead"))?
            .or_insert_with(Default::default)
            .range = range;

        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_make_block(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(block_name), r, g, b) = parse_cmd_args!(args, String, u8, u8, u8) {
        if let Ok(bk) = BlockKind::from_str(block_name.as_str()) {
            let pos = position(server, target, "target")?;
            let new_block = Block::new(bk, Rgb::new(r, g, b).map(|e| e.unwrap_or(255)));
            let pos = pos.0.map(|e| e.floor() as i32);
            let old_block = server
                .state
                .get_block(pos)
                .unwrap_or_else(|| Block::air(SpriteKind::Empty));
            persist_admin_block_edit(server, client, pos, old_block, new_block)?;
            server.state.set_block(pos, new_block);
            Ok(())
        } else {
            Err(Content::localized_with_args(
                "command-invalid-block-kind",
                [("kind", block_name)],
            ))
        }
    } else {
        Err(action.help_content())
    }
}

fn handle_into_npc(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    use crate::events::shared::{TransformEntityError, transform_entity};

    if client != target {
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::localized("command-into_npc-warning"),
            ),
        );
    }

    let Some(entity_config) = parse_cmd_args!(args, String) else {
        return Err(action.help_content());
    };

    let config = match Ron::<EntityConfig>::load(&entity_config) {
        Ok(asset) => asset.read(),
        Err(_err) => {
            return Err(Content::localized_with_args(
                "command-entity-load-failed",
                [("config", entity_config)],
            ));
        },
    };

    let mut loadout_rng = rng();
    let entity_info = EntityInfo::at(
        server
            .state
            .read_component_copied::<comp::Pos>(target)
            .map(|p| p.0)
            .unwrap_or_default(),
    )
    .with_entity_config(
        config.clone().into_inner(),
        Some(&entity_config),
        &mut loadout_rng,
        None,
    );

    transform_entity(server, target, entity_info, true).map_err(|error| match error {
        TransformEntityError::EntityDead => {
            Content::localized_with_args("command-entity-dead", [("entity", "target")])
        },
        TransformEntityError::UnexpectedSpecialEntity => {
            Content::localized("command-unimplemented-spawn-special")
        },
        TransformEntityError::LoadingCharacter => {
            Content::localized("command-transform-invalid-presence")
        },
        TransformEntityError::EntityIsPlayer => {
            unreachable!(
                "Transforming players must be valid as we explicitly allowed player transformation"
            );
        },
    })
}

fn handle_make_npc(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let (entity_config, number) = parse_cmd_args!(args, String, i8);

    let entity_config = entity_config.ok_or_else(|| action.help_content())?;
    let number = match number {
        // Number of entities must be larger than 1
        Some(i8::MIN..=0) => {
            return Err(Content::localized("command-nof-entities-at-least"));
        },
        // But lower than 50
        Some(50..=i8::MAX) => {
            return Err(Content::localized("command-nof-entities-less-than"));
        },
        Some(number) => number,
        None => 1,
    };

    let config = match Ron::<EntityConfig>::load(&entity_config) {
        Ok(asset) => asset.read(),
        Err(_err) => {
            return Err(Content::localized_with_args(
                "command-entity-load-failed",
                [("config", entity_config)],
            ));
        },
    };

    let mut loadout_rng = rng();
    for _ in 0..number {
        let comp::Pos(pos) = position(server, target, "target")?;
        let entity_info = EntityInfo::at(pos).with_entity_config(
            config.clone().into_inner(),
            Some(&entity_config),
            &mut loadout_rng,
            None,
        );

        match SpawnEntityData::from_entity_info(entity_info) {
            SpawnEntityData::Special(_, _) => {
                return Err(Content::localized("command-unimplemented-spawn-special"));
            },
            SpawnEntityData::Npc(data) => {
                let (npc_builder, _pos) = data.to_npc_builder();

                server
                    .state
                    .ecs()
                    .read_resource::<EventBus<CreateNpcEvent>>()
                    .emit_now(CreateNpcEvent {
                        pos: comp::Pos(pos),
                        ori: comp::Ori::default(),
                        npc: npc_builder,
                    });
            },
        };
    }

    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized_with_args("command-spawned-entities-config", [
                ("n", number.to_string()),
                ("config", entity_config),
            ]),
        ),
    );

    Ok(())
}

fn handle_make_sprite(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(sprite_name) = parse_cmd_args!(args, String) {
        let pos = position(server, target, "target")?;
        let pos = pos.0.map(|e| e.floor() as i32);
        let old_block = server
            .state
            .get_block(pos)
            // TODO: Make more principled.
            .unwrap_or_else(|| Block::air(SpriteKind::Empty));
        let mut set_block = |block| -> CmdResult<()> {
            persist_admin_block_edit(server, client, pos, old_block, block)?;
            server.state.set_block(pos, block);
            Ok(())
        };
        if let Ok(sk) = SpriteKind::try_from(sprite_name.as_str()) {
            set_block(old_block.with_sprite(sk))?;

            Ok(())
        } else if let Ok(sprite) = ron::from_str::<StructureSprite>(sprite_name.as_str()) {
            set_block(sprite.apply_to_block(old_block).unwrap_or_else(|b| b))?;

            Ok(())
        } else {
            Err(Content::localized_with_args("command-invalid-sprite", [(
                "kind",
                sprite_name,
            )]))
        }
    } else {
        Err(action.help_content())
    }
}

fn persist_admin_block_edit(
    server: &mut Server,
    actor: EcsEntity,
    pos: Vec3<i32>,
    before: Block,
    after: Block,
) -> CmdResult<()> {
    #[cfg(feature = "persistent_world")]
    {
        let (actor_name, character_id) = {
            let ecs = server.state.ecs();
            let actor_name = ecs
                .read_storage::<comp::Player>()
                .get(actor)
                .map_or_else(
                    || format!("entity:{actor:?}"),
                    |player| format!("player:{}:{}", player.uuid(), player.alias),
                );
            let character_id = ecs
                .read_storage::<comp::Presence>()
                .get(actor)
                .and_then(|presence| presence.kind.character_id())
                .map(|character_id| character_id.0);
            (actor_name, character_id)
        };
        let mut terrain_persistence = server
            .state
            .ecs()
            .try_fetch_mut::<crate::TerrainPersistence>();
        let Some(terrain_persistence) = terrain_persistence.as_mut() else {
            return Err(Content::Plain("Terrain storage is unavailable.".into()));
        };
        terrain_persistence
            .commit(crate::terrain_persistence::TerrainEditRecord {
                world_id: common::uuid::Uuid::nil(),
                sequence: 0,
                actor: actor_name,
                character_id,
                timestamp_millis: 0,
                blocks: vec![crate::terrain_persistence::BlockMutation { pos, before, after }],
                inventory_delta: None,
            })
            .map_err(|error| Content::Plain(error.to_string()))?;
    }
    #[cfg(not(feature = "persistent_world"))]
    let _ = (server, actor, pos, before, after);
    Ok(())
}

fn handle_motd(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let locale = server
        .state
        .ecs()
        .read_storage::<Client>()
        .get(client)
        .and_then(|client| client.locale.clone());

    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain(
                server
                    .editable_settings()
                    .server_description
                    .get(locale.as_deref())
                    .map_or("", |d| &d.motd)
                    .to_string(),
            ),
        ),
    );
    Ok(())
}

fn handle_set_motd(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let data_dir = server.data_dir();
    let client_uuid = uuid(server, client, "client")?;
    // Ensure the person setting this has a real role in the settings file, since
    // it's persistent.
    let _client_real_role = real_role(server, client_uuid, "client")?;
    match parse_cmd_args!(args, String, String) {
        (Some(locale), Some(msg)) => {
            let edit =
                server
                    .editable_settings_mut()
                    .server_description
                    .edit(data_dir.as_ref(), |d| {
                        let info = Content::localized_with_args(
                            "command-set_motd-message-added",
                            [("message", format!("{:?}", msg))],
                        );

                        if let Some(description) = d.descriptions.get_mut(&locale) {
                            description.motd = msg;
                        } else {
                            d.descriptions.insert(locale, ServerDescription {
                                motd: msg,
                                rules: None,
                            });
                        }

                        Some(info)
                    });
            drop(data_dir);
            edit_setting_feedback(server, client, edit, || {
                unreachable!("edit always returns Some")
            })
        },
        (Some(locale), None) => {
            let edit =
                server
                    .editable_settings_mut()
                    .server_description
                    .edit(data_dir.as_ref(), |d| {
                        if let Some(description) = d.descriptions.get_mut(&locale) {
                            description.motd.clear();
                            Some(Content::localized("command-set_motd-message-removed"))
                        } else {
                            Some(Content::localized("command-set_motd-message-not-set"))
                        }
                    });
            drop(data_dir);
            edit_setting_feedback(server, client, edit, || {
                unreachable!("edit always returns Some")
            })
        },
        _ => Err(action.help_content()),
    }
}

fn handle_set_body_type(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(new_body_type), permanent) = parse_cmd_args!(args, String, bool) {
        let permananet = permanent.unwrap_or(false);
        let body = server
            .state
            .ecs()
            .read_storage::<comp::Body>()
            .get(target)
            .copied();
        if let Some(mut body) = body {
            fn parse_body_type<B: FromStr + std::fmt::Display>(
                input: &str,
                all_types: impl IntoIterator<Item = B>,
            ) -> CmdResult<B> {
                FromStr::from_str(input).map_err(|_| {
                    Content::localized_with_args("cmd-set_body_type-not_found", [(
                        "options",
                        all_types
                            .into_iter()
                            .map(|b| b.to_string())
                            .reduce(|mut a, b| {
                                a.push_str(",\n");
                                a.push_str(&b);
                                a
                            })
                            .unwrap_or_default(),
                    )])
                })
            }
            let old_body = body;
            match &mut body {
                comp::Body::Humanoid(body) => {
                    body.body_type =
                        parse_body_type(&new_body_type, comp::humanoid::ALL_BODY_TYPES)?;
                },
                comp::Body::QuadrupedSmall(body) => {
                    body.body_type =
                        parse_body_type(&new_body_type, comp::quadruped_small::ALL_BODY_TYPES)?;
                },
                comp::Body::QuadrupedMedium(body) => {
                    body.body_type =
                        parse_body_type(&new_body_type, comp::quadruped_medium::ALL_BODY_TYPES)?;
                },
                comp::Body::BirdMedium(body) => {
                    body.body_type =
                        parse_body_type(&new_body_type, comp::bird_medium::ALL_BODY_TYPES)?;
                },
                comp::Body::FishMedium(body) => {
                    body.body_type =
                        parse_body_type(&new_body_type, comp::fish_medium::ALL_BODY_TYPES)?;
                },
                comp::Body::Dragon(body) => {
                    body.body_type = parse_body_type(&new_body_type, comp::dragon::ALL_BODY_TYPES)?;
                },
                comp::Body::BirdLarge(body) => {
                    body.body_type =
                        parse_body_type(&new_body_type, comp::bird_large::ALL_BODY_TYPES)?;
                },
                comp::Body::FishSmall(body) => {
                    body.body_type =
                        parse_body_type(&new_body_type, comp::fish_small::ALL_BODY_TYPES)?;
                },
                comp::Body::BipedLarge(body) => {
                    body.body_type =
                        parse_body_type(&new_body_type, comp::biped_large::ALL_BODY_TYPES)?;
                },
                comp::Body::BipedSmall(body) => {
                    body.body_type =
                        parse_body_type(&new_body_type, comp::biped_small::ALL_BODY_TYPES)?;
                },
                comp::Body::Object(_) => {},
                comp::Body::Golem(body) => {
                    body.body_type = parse_body_type(&new_body_type, comp::golem::ALL_BODY_TYPES)?;
                },
                comp::Body::Theropod(body) => {
                    body.body_type =
                        parse_body_type(&new_body_type, comp::theropod::ALL_BODY_TYPES)?;
                },
                comp::Body::QuadrupedLow(body) => {
                    body.body_type =
                        parse_body_type(&new_body_type, comp::quadruped_low::ALL_BODY_TYPES)?;
                },
                comp::Body::Ship(_) => {},
                comp::Body::Arthropod(body) => {
                    body.body_type =
                        parse_body_type(&new_body_type, comp::arthropod::ALL_BODY_TYPES)?;
                },
                comp::Body::Item(_) => {},
                comp::Body::Crustacean(body) => {
                    body.body_type =
                        parse_body_type(&new_body_type, comp::crustacean::ALL_BODY_TYPES)?;
                },
                comp::Body::Plugin(_) => {},
            };

            if old_body != body {
                assign_body(server, target, body)?;

                if permananet {
                    if let (
                        Some(new_body),
                        Some(player),
                        Some(comp::Presence {
                            kind: comp::PresenceKind::Character(id),
                            ..
                        }),
                    ) = (
                        server.state.ecs().read_storage::<comp::Body>().get(target),
                        server
                            .state
                            .ecs()
                            .read_storage::<comp::Player>()
                            .get(target),
                        server
                            .state
                            .ecs()
                            .read_storage::<comp::Presence>()
                            .get(target),
                    ) {
                        server
                            .state()
                            .ecs()
                            .write_resource::<crate::persistence::character_updater::CharacterUpdater>()
                            .edit_character(
                                target,
                                player.uuid().to_string(),
                                *id,
                                None,
                                (*new_body,),
                                Some(PermanentChange {
                                    expected_old_body: old_body,
                                }),
                            );
                    } else {
                        return Err(Content::localized("cmd-set_body_type-not_character"));
                    }
                }
            }
            Ok(())
        } else {
            Err(Content::localized("cmd-set_body_type-no_body"))
        }
    } else {
        Err(action.help_content())
    }
}

fn handle_jump(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(x), Some(y), Some(z), dismount_volume) = parse_cmd_args!(args, f32, f32, f32, bool)
    {
        server
            .state
            .position_mut(target, dismount_volume.unwrap_or(true), |current_pos| {
                current_pos.0 += Vec3::new(x, y, z)
            })
    } else {
        Err(action.help_content())
    }
}

fn handle_goto(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(x), Some(y), Some(z), dismount_volume) = parse_cmd_args!(args, f32, f32, f32, bool)
    {
        server
            .state
            .position_mut(target, dismount_volume.unwrap_or(true), |current_pos| {
                current_pos.0 = Vec3::new(x, y, z)
            })
    } else {
        Err(action.help_content())
    }
}

#[cfg(feature = "worldgen")]
fn handle_goto_rand(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let mut rng = rand::rng();
    let map_size = server.world.sim().map_size_lg().vec();
    let chunk_side = 2_u32.pow(TERRAIN_CHUNK_BLOCKS_LG);
    let pos2d = Vec2::new(
        rng.random_range(0..(2_u32.pow(map_size.x) * chunk_side)) as f32,
        rng.random_range(0..(2_u32.pow(map_size.y) * chunk_side)) as f32,
    );
    let pos3d = pos2d.with_z(server.world.sim().get_surface_alt_approx(pos2d.as_()));
    server.state.position_mut_reposition(
        target,
        parse_cmd_args!(args, bool).unwrap_or(true),
        |current_pos| current_pos.0 = pos3d,
        true,
        false,
    )
}

#[cfg(not(feature = "worldgen"))]
fn handle_goto_rand(
    _server: &mut Server,
    _client: EcsEntity,
    _target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    Err(Content::Plain(
        "Unsupported without worldgen enabled".into(),
    ))
}

#[cfg(not(feature = "worldgen"))]
fn handle_site(
    _server: &mut Server,
    _client: EcsEntity,
    _target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    Err(Content::Plain(
        "Unsupported without worldgen enabled".into(),
    ))
}

#[cfg(feature = "worldgen")]
fn resolve_site(
    server: &Server,
    key: &str,
) -> CmdResult<(
    common::store::Id<world::site::Site>,
    Option<common::store::Id<world::site::Plot>>,
)> {
    if let Some(id) = key.strip_prefix("rtsim@") {
        let ws = server
            .state
            .ecs()
            .read_resource::<crate::rtsim::RtSim>()
            .state()
            .data()
            .sites
            .iter()
            .find(|(site_id, _)| key_matches(*site_id, id))
            .map(|(_, site)| site.world_site)
            .ok_or(Content::Plain(format!(
                "Could not find rtsim site with id {id}."
            )))?;

        let ws = ws.ok_or_else(|| {
            Content::Plain(format!(
                "The site '{key}' isn't associated with a world site."
            ))
        })?;

        return Ok((ws, None));
    }

    if let Some(plot_name) = key.strip_prefix("plot:") {
        use rand::seq::IteratorRandom;
        let plot_name = plot_name.to_lowercase();
        return server
            .index
            .sites
            .iter()
            .flat_map(|(id, site)| {
                site.plots
                    .iter()
                    .filter(|(_, plot)| plot.kind().to_string().to_lowercase().contains(&plot_name))
                    .map(move |(plot_id, _)| (id, Some(plot_id)))
            })
            .choose(&mut rng())
            .ok_or_else(|| {
                Content::Plain(format!("Couldn't find a plot with the key '{plot_name}'"))
            });
    }

    server
        .index
        .sites
        .iter()
        .find(|(_, site)| site.name() == Some(key))
        .map(|(id, _)| (id, None))
        .ok_or_else(|| Content::localized("command-site-not-found"))
}

/// TODO: Add autocompletion if possible (might require modifying enum to handle
/// dynamic values).
#[cfg(feature = "worldgen")]
fn handle_site(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(dest_name), dismount_volume) = parse_cmd_args!(args, String, bool) {
        let (site, plot) = resolve_site(server, &dest_name)?;
        let site = server.index.sites.get(site);
        let site_pos = if let Some(plot) = plot {
            let plot = site.plots.get(plot);
            site.tile_center_wpos(plot.root_tile())
        } else {
            site.origin
        };

        let site_pos =
            server
                .world
                .find_accessible_pos(server.index.as_index_ref(), site_pos, false);

        server.state.position_mut_reposition(
            target,
            dismount_volume.unwrap_or(true),
            |current_pos| current_pos.0 = site_pos,
            true,
            false,
        )
    } else {
        Err(action.help_content())
    }
}

fn handle_respawn(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let waypoint = server
        .state
        .read_storage::<comp::Waypoint>()
        .get(target)
        .ok_or(Content::localized("command-respawn-no-waypoint"))?
        .get_pos();

    server.state.position_mut_reposition(
        target,
        true,
        |current_pos| {
            current_pos.0 = waypoint;
        },
        true,
        false,
    )
}

fn handle_kill(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    server
        .state
        .ecs_mut()
        .write_storage::<comp::Health>()
        .get_mut(target)
        .map(|mut h| h.kill());
    Ok(())
}

fn handle_time(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    const DAY: u64 = 86400;

    let time_in_seconds = server.state.mut_resource::<TimeOfDay>().0;
    let current_day = time_in_seconds as u64 / DAY;
    let day_start = (current_day * DAY) as f64;

    // Find the next occurence of the given time in the day/night cycle
    let next_cycle = |time| {
        let new_time = day_start + time;
        new_time
            + if new_time < time_in_seconds {
                DAY as f64
            } else {
                0.0
            }
    };

    let time = parse_cmd_args!(args, String);
    const EMSG: &str = "time always valid";
    let new_time = match time.as_deref() {
        Some("midnight") => next_cycle(
            NaiveTime::from_hms_opt(0, 0, 0)
                .expect(EMSG)
                .num_seconds_from_midnight() as f64,
        ),
        Some("night") => next_cycle(
            NaiveTime::from_hms_opt(20, 0, 0)
                .expect(EMSG)
                .num_seconds_from_midnight() as f64,
        ),
        Some("dawn") => next_cycle(
            NaiveTime::from_hms_opt(5, 0, 0)
                .expect(EMSG)
                .num_seconds_from_midnight() as f64,
        ),
        Some("morning") => next_cycle(
            NaiveTime::from_hms_opt(8, 0, 0)
                .expect(EMSG)
                .num_seconds_from_midnight() as f64,
        ),
        Some("day") => next_cycle(
            NaiveTime::from_hms_opt(10, 0, 0)
                .expect(EMSG)
                .num_seconds_from_midnight() as f64,
        ),
        Some("noon") => next_cycle(
            NaiveTime::from_hms_opt(12, 0, 0)
                .expect(EMSG)
                .num_seconds_from_midnight() as f64,
        ),
        Some("dusk") => next_cycle(
            NaiveTime::from_hms_opt(17, 0, 0)
                .expect(EMSG)
                .num_seconds_from_midnight() as f64,
        ),
        Some(n) => match n.parse::<f64>() {
            Ok(n) => {
                // Incase the number of digits in the number is greater than 16
                if n >= 1e17 {
                    return Err(Content::localized_with_args(
                        "command-time-parse-too-large",
                        [("n", n.to_string())],
                    ));
                }
                if n < 0.0 {
                    return Err(Content::localized_with_args(
                        "command-time-parse-negative",
                        [("n", n.to_string())],
                    ));
                }
                // Seconds from next midnight
                next_cycle(0.0) + n
            },
            Err(_) => match NaiveTime::parse_from_str(n, "%H:%M") {
                // Relative to current day
                Ok(time) => next_cycle(time.num_seconds_from_midnight() as f64),
                // Accept `u12345`, seconds since midnight day 0
                Err(_) => match n
                    .get(1..)
                    .filter(|_| n.starts_with('u'))
                    .and_then(|n| n.trim_start_matches('u').parse::<u64>().ok())
                {
                    // Absolute time (i.e. from world epoch)
                    Some(n) => {
                        if (n as f64) < time_in_seconds {
                            return Err(Content::localized_with_args("command-time-backwards", [
                                ("t", n),
                            ]));
                        }
                        n as f64
                    },
                    None => {
                        return Err(Content::localized_with_args("command-time-invalid", [(
                            "t", n,
                        )]));
                    },
                },
            },
        },
        None => {
            // Would this ever change? Perhaps in a few hundred thousand years some
            // game archeologists of the future will resurrect the best game of all
            // time which, obviously, would be Veloren. By that time, the inescapable
            // laws of thermodynamics will mean that the earth's rotation period
            // would be slower. Of course, a few hundred thousand years is enough
            // for the circadian rhythm of human biology to have shifted to account
            // accordingly. When booting up Veloren for the first time in 337,241
            // years, they might feel a touch of anguish at the fact that their
            // earth days and the days within the game do not neatly divide into
            // one-another. Understandably, they'll want to change this. Who
            // wouldn't? It would be like turning the TV volume up to an odd number
            // or having a slightly untuned radio (assuming they haven't begun
            // broadcasting information directly into their brains). Totally
            // unacceptable. No, the correct and proper thing to do would be to
            // release a retroactive definitive edition DLC for $99 with the very
            // welcome addition of shorter day periods and a complementary
            // 'developer commentary' mode created by digging up the long-decayed
            // skeletons of the Veloren team, measuring various attributes of their
            // jawlines, and using them to recreate their voices. But how to go about
            // this Herculean task? This code is gibberish! The last of the core Rust
            // dev team died exactly 337,194 years ago! Rust is now a long-forgotten
            // dialect of the ancient ones, lost to the sands of time. Ashes to ashes,
            // dust to dust. When all hope is lost, one particularly intrepid
            // post-human hominid exployed by the 'Veloren Revival Corp' (no doubt we
            // still won't have gotten rid of this blasted 'capitalism' thing by then)
            // might notice, after years of searching, a particularly curious
            // inscription within the code. The letters `D`, `A`, `Y`. Curious! She
            // consults the post-human hominid scholars of the old. Care to empathise
            // with her shock when she discovers that these symbols, as alien as they
            // may seem, correspond exactly to the word `ⓕя𝐢ᵇᵇ𝔩Ｅ`, the word for
            // 'day' in the post-human hominid language, which is of course universal.
            // Imagine also her surprise when, after much further translating, she
            // finds a comment predicting her very existence and her struggle to
            // decode this great mystery. Rejoice! The Veloren Revival Corp. may now
            // persist with their great Ultimate Edition DLC because the day period
            // might now be changed because they have found the constant that controls
            // it! Everybody was henceforth happy until the end of time.
            //
            // This one's for you, xMac ;)
            let current_time = NaiveTime::from_num_seconds_from_midnight_opt(
                // Wraps around back to 0s if it exceeds 24 hours (24 hours = 86400s)
                (time_in_seconds as u64 % DAY) as u32,
                0,
            );
            let msg = match current_time {
                Some(time) => Content::localized_with_args("command-time-current", [(
                    "t",
                    time.format("%H:%M").to_string(),
                )]),
                None => Content::localized("command-time-unknown"),
            };
            server.notify_client(
                client,
                ServerGeneral::server_msg(ChatType::CommandInfo, msg),
            );
            return Ok(());
        },
    };

    server.state.mut_resource::<TimeOfDay>().0 = new_time;
    let time = server.state.ecs().read_resource::<Time>();

    // Update all clients with the new TimeOfDay (without this they would have to
    // wait for the next 100th tick to receive the update).
    let mut tod_lazymsg = None;
    let clients = server.state.ecs().read_storage::<Client>();
    let calendar = server.state.ecs().read_resource::<Calendar>();
    let time_scale = server.state.ecs().read_resource::<TimeScale>();
    for client in (&clients).join() {
        let msg = tod_lazymsg.unwrap_or_else(|| {
            client.prepare(ServerGeneral::TimeOfDay(
                TimeOfDay(new_time),
                (*calendar).clone(),
                *time,
                *time_scale,
            ))
        });
        let _ = client.send_prepared(&msg);
        tod_lazymsg = Some(msg);
    }

    if let Some(new_time) =
        NaiveTime::from_num_seconds_from_midnight_opt(((new_time as u64) % 86400) as u32, 0)
    {
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::Plain(format!("Time changed to: {}", new_time.format("%H:%M"))),
            ),
        );
    }
    Ok(())
}

fn handle_time_scale(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let time_scale = server
        .state
        .ecs_mut()
        .get_mut::<TimeScale>()
        .expect("Expected time scale to be added.");
    if args.is_empty() {
        let time_scale = time_scale.0;
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::localized_with_args("command-time_scale-current", [(
                    "scale",
                    time_scale.to_string(),
                )]),
            ),
        );
    } else if let Some(scale) = parse_cmd_args!(args, f64) {
        time_scale.0 = scale.clamp(0.0001, 1000.0);
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::localized_with_args("command-time_scale-changed", [(
                    "scale",
                    scale.to_string(),
                )]),
            ),
        );
        // Update all clients with the new TimeOfDay (without this they would have to
        // wait for the next 100th tick to receive the update).
        let mut tod_lazymsg = None;
        let clients = server.state.ecs().read_storage::<Client>();
        let time = server.state.ecs().read_resource::<Time>();
        let time_of_day = server.state.ecs().read_resource::<TimeOfDay>();
        let calendar = server.state.ecs().read_resource::<Calendar>();
        for client in (&clients).join() {
            let msg = tod_lazymsg.unwrap_or_else(|| {
                client.prepare(ServerGeneral::TimeOfDay(
                    *time_of_day,
                    (*calendar).clone(),
                    *time,
                    TimeScale(scale),
                ))
            });
            let _ = client.send_prepared(&msg);
            tod_lazymsg = Some(msg);
        }
    } else {
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandError,
                Content::Plain("Wrong parameter, expected f32.".to_string()),
            ),
        );
    }
    Ok(())
}

fn handle_health(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(hp) = parse_cmd_args!(args, f32) {
        if let Some(mut health) = server
            .state
            .ecs()
            .write_storage::<comp::Health>()
            .get_mut(target)
        {
            let time = server.state.ecs().read_resource::<Time>();
            let change = comp::HealthChange {
                amount: hp - health.current(),
                by: None,
                cause: None,
                precise: false,
                time: *time,
                instance: rand::random(),
            };
            health.change_by(change);
            Ok(())
        } else {
            Err(Content::Plain("You have no health".into()))
        }
    } else {
        Err(Content::Plain("You must specify health amount!".into()))
    }
}

fn hunt_tell(server: &mut Server, client: EcsEntity, text: impl Into<String>) {
    server.notify_client(
        client,
        ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(text.into())),
    );
}

fn set_hunt_marker(server: &mut Server, client: EcsEntity, target: EcsEntity, pos: Vec3<f32>) -> CmdResult<()> {
    let marker = pos.xy().as_::<i32>();
    insert_or_replace_component(server, target, comp::MapMarker(marker), "target")?;
    server.notify_client(
        client,
        ServerGeneral::MapMarker(comp::MapMarkerUpdate::Owned(comp::MapMarkerChange::Update(
            marker,
        ))),
    );
    Ok(())
}

fn accept_hunt_contract(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    player_uid: Uid,
    player_pos: Vec3<f32>,
    id: &str,
) -> CmdResult<()> {
    let angle = rand::random::<f32>() * std::f32::consts::TAU;
    let dir = Vec3::new(angle.cos(), angle.sin(), 0.0);
    let (contract, trail, first) = {
        let mut rt = server.state.ecs().write_resource::<HuntRuntime>();
        let state = rt.sessions.entry(player_uid).or_default();
        let contract = state.accept(id, player_pos, dir).map_err(Content::Plain)?;
        let trail = state.trail.clone();
        let first = trail[0];
        (contract, trail, first)
    };
    let trail_end = *trail.last().unwrap();
    let beast = contract_beast(contract)
        .ok_or_else(|| Content::Plain("Contract beast missing.".to_string()))?;
    let spawned = spawn_hunt_beast(
        server,
        beast.entity_config,
        trail_end + Vec3::new(0.0, 0.0, 1.0),
    )?;
    let spawned_uid = {
        let uids = server.state.ecs().read_storage::<Uid>();
        uids.get(spawned).copied()
    };
    if let Some(uid) = spawned_uid {
        server
            .state
            .ecs_mut()
            .write_resource::<HuntRuntime>()
            .targets
            .insert(player_uid, uid);
    }
    set_hunt_marker(server, client, target, first)?;
    let extra = guild_pay(contract.id)
        .map(|p| format!(" Guild reward: {} coins on skinning.", p.reward_gold))
        .unwrap_or_default();
    hunt_tell(
        server,
        client,
        format!(
            "Contract accepted: {} ({}). Follow the tracks: /hunt track. First tracks are {:.0}m away; marker set.{}",
            contract.name,
            contract.beast_id,
            player_pos.distance(first),
            extra
        ),
    );
    Ok(())
}

fn remove_inventory_item(server: &mut Server, target: EcsEntity, item_id: &str, amount: u32) -> bool {
    let ability_map = server.state.ecs().read_resource::<AbilityMap>();
    let msm = server.state.ecs().read_resource::<MaterialStatManifest>();
    let mut invs = server.state.ecs().write_storage::<Inventory>();
    let Some(mut inv) = invs.get_mut(target) else {
        return false;
    };
    for _ in 0..amount {
        let Some(slot) = inv
            .slots_with_id()
            .find(|(_, slot)| {
                slot.as_ref()
                    .is_some_and(|item| item.item_definition_id().itemdef_id() == Some(item_id))
            })
            .map(|(id, _)| id)
        else {
            return false;
        };
        inv.take_amount(slot, NonZeroU32::new(1).unwrap(), &ability_map, &msm);
    }
    true
}

fn give_inventory_item(server: &mut Server, target: EcsEntity, item_id: &str, amount: u32) -> CmdResult<()> {
    let ability_map = server.state.ecs().read_resource::<AbilityMap>();
    let msm = server.state.ecs().read_resource::<MaterialStatManifest>();
    let mut invs = server.state.ecs().write_storage::<Inventory>();
    let Some(mut inv) = invs.get_mut(target) else {
        return Err(Content::Plain("No inventory to hold the reward.".to_string()));
    };
    let mut item = Item::new_from_asset(item_id)
        .map_err(|_| Content::Plain(format!("Reward item missing: {item_id}")))?;
    if item.is_stackable() {
        item.set_amount(amount).ok();
        if inv.push(item).is_err() {
            return Err(Content::Plain("Inventory full; could not store the reward.".to_string()));
        }
    } else {
        for _ in 0..amount {
            if inv.push(item.duplicate(&ability_map, &msm)).is_err() {
                return Err(Content::Plain("Inventory full; could not store the reward.".to_string()));
            }
        }
    }
    Ok(())
}

fn spawn_hunt_beast(server: &mut Server, entity_config: &str, pos: Vec3<f32>) -> CmdResult<EcsEntity> {
    let config = Ron::<EntityConfig>::load_expect_cloned(entity_config).into_inner();
    let mut loadout_rng = rng();
    let info = EntityInfo::at(pos).with_entity_config(
        config,
        Some(entity_config),
        &mut loadout_rng,
        None,
    );
    match SpawnEntityData::from_entity_info(info) {
        SpawnEntityData::Special(_, _) => Err(Content::Plain(
            "Hunt beast spawned as a special entity, which is unsupported.".to_string(),
        )),
        SpawnEntityData::Npc(data) => {
            let (npc, _) = data.to_npc_builder();
            Ok(handle_create_npc(
                server,
                CreateNpcEvent {
                    pos: comp::Pos(pos),
                    ori: comp::Ori::default(),
                    npc,
                },
            ))
        },
    }
}

fn hunt_entity_alive(server: &Server, uid: Uid) -> Option<(EcsEntity, Vec3<f32>)> {
    let ecs = server.state.ecs();
    let id_maps = ecs.read_resource::<common::uid::IdMaps>();
    let entity = id_maps.uid_entity(uid)?;
    let healths = ecs.read_storage::<comp::Health>();
    let health = healths.get(entity)?;
    if health.is_dead || health.current() <= 0.0 {
        return None;
    }
    let positions = ecs.read_storage::<comp::Pos>();
    let pos = positions.get(entity)?.0;
    Some((entity, pos))
}

fn handle_hunt(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let sub = args
        .first()
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "board".to_string());
    let arg = args.get(1).cloned();
    let player_uid = *server
        .state
        .ecs()
        .read_storage::<Uid>()
        .get(target)
        .ok_or_else(|| Content::Plain("Hunt requires a player with a UID.".to_string()))?;
    let player_pos = position(server, target, "target")?.0;

    match sub.as_str() {
        "board" | "contracts" => {
            let mut lines = vec!["== Hunt board ==".to_string()];
            for c in HUNT_CONTRACTS {
                lines.push(format!(
                    "/hunt accept {} - {} ({}). Worth {} gold. {}",
                    c.id, c.name, c.beast_id, c.trophy_worth, c.hint
                ));
            }
            lines.push("Guild paid contracts: /hunt guild, /hunt guild accept <id> (fee in coins, gold reward on skinning).".to_string());
            lines.push(format!("Master hunt: /hunt master (needs 3 different mythic trophies), /hunt master accept. /hunt place <beast> places a trophy in its territory for a buff."));
            lines.push("Use /hunt accept <id>, /hunt track, /hunt bait, /hunt trap, /hunt skin (needs dagger/knife in hand), /hunt trophies, /hunt place <beast>, /hunt lair [beast], /hunt buff, /hunt territory [beast], /hunt gear [beast].".to_string());
            hunt_tell(server, client, lines.join("\n"));
            Ok(())
        }
        "accept" => {
            let Some(id) = arg else {
                return Err(Content::Plain("Use /hunt accept <contract id>. See /hunt board.".to_string()));
            };
            accept_hunt_contract(server, client, target, player_uid, player_pos, &id)
        }
        "guild" => {
            if arg.as_deref().map(|s| s.to_ascii_lowercase()).as_deref() == Some("accept") {
                let Some(id) = args.get(2).map(|s| s.to_ascii_lowercase()) else {
                    return Err(Content::Plain("Use /hunt guild accept <contract id>. See /hunt guild.".to_string()));
                };
                let Some(pay) = guild_pay(&id) else {
                    return Err(Content::Plain(format!("'{}' is not a guild paid contract. Use /hunt guild.", id)));
                };
                if !remove_inventory_item(server, target, GUILD_COIN_ITEM, pay.fee_gold) {
                    return Err(Content::Plain(format!("Guild fee is {} coins; you do not have enough.", pay.fee_gold)));
                }
                accept_hunt_contract(server, client, target, player_uid, player_pos, &id)?;
                hunt_tell(server, client, format!("Guild fee paid: {} coins. Reward on skinning: {} coins.", pay.fee_gold, pay.reward_gold));
                Ok(())
            } else {
                let mut lines = vec!["== Hunter's guild paid contracts ==".to_string()];
                for c in GUILD_CONTRACTS {
                    let pay = guild_pay(c.id);
                    lines.push(format!(
                        "/hunt guild accept {} - {} ({}). Fee {} coins, reward {} coins. Worth {} gold. {}",
                        c.id, c.name, c.beast_id,
                        pay.map_or(0, |p| p.fee_gold), pay.map_or(0, |p| p.reward_gold),
                        c.trophy_worth, c.hint
                    ));
                }
                hunt_tell(server, client, lines.join("\n"));
                Ok(())
            }
        }
        "master" => {
            let (open, kinds, done) = {
                let rt = server.state.ecs().read_resource::<HuntRuntime>();
                rt.sessions.get(&player_uid).map_or((false, 0, false), |s| {
                    (s.master_hunt_open(), s.trophy_kinds(), s.master_completed)
                })
            };
            if arg.as_deref().map(|s| s.to_ascii_lowercase()).as_deref() == Some("accept") {
                if !open {
                    return Err(Content::Plain(format!(
                        "The master hunt needs {} different mythic trophies to open. You have {}.",
                        common::hunt::MASTER_HUNT_REQUIRED_TROPHIES, kinds
                    )));
                }
                accept_hunt_contract(server, client, target, player_uid, player_pos, MASTER_HUNT_ID)
            } else {
                hunt_tell(server, client, format!(
                    "== Master hunt == {}\n{} - target {}, trophy {}. Needs {} different mythic trophies; you have {}. {}Use /hunt master accept to open it. {}",
                    MASTER_HUNT.name, MASTER_HUNT.beast_id, MASTER_HUNT.beast_id, MASTER_HUNT.trophy,
                    common::hunt::MASTER_HUNT_REQUIRED_TROPHIES, kinds,
                    if open { "OPEN. " } else { "LOCKED. " },
                    if done { "Already completed." } else { "Reward: master hunter seal." }
                ));
                Ok(())
            }
        }
        "place" => {
            let Some(beast_id) = arg else {
                return Err(Content::Plain("Use /hunt place <beast>. You need that beast's trophy item.".to_string()));
            };
            let item = trophy_item_for(&beast_id)
                .ok_or_else(|| Content::Plain(format!("No placeable trophy for '{}'.", beast_id)))?;
            let has_trophy = server
                .state
                .ecs()
                .read_storage::<Inventory>()
                .get(target)
                .is_some_and(|inv| crate::mythic_beasts::inventory_has_item(inv, item));
            let (placed, unlocked_now, placed_count) = {
                let mut rt = server.state.ecs().write_resource::<HuntRuntime>();
                let state = rt.sessions.entry(player_uid).or_default();
                let unlocked_before = titan_unlock(&state.placed_trophies).is_some();
                let placed = state.place_trophy(&beast_id, player_pos, has_trophy).map_err(Content::Plain)?;
                let unlocked_now = !unlocked_before && titan_unlock(&state.placed_trophies).is_some();
                let placed_count = state.placed_trophies.len();
                (placed, unlocked_now, placed_count)
            };
            // Make the placed trophy visible in the world as a real item drop.
            if let Ok(item_obj) = Item::new_from_asset(placed.item) {
                let drop_pos = player_pos + Vec3::new(0.0, 0.0, 0.6);
                server.state.create_item_drop(
                    comp::Pos(drop_pos),
                    comp::Ori::default(),
                    comp::Vel(Vec3::zero()),
                    comp::PickupItem::new(item_obj, ProgramTime(server.state.get_program_time()), true),
                    None,
                );
            }
            let mut lines = vec![format!(
                "Placed {} trophy ({}) at ({:.0}, {:.0}) in {} territory. Placed trophies: {}.",
                placed.beast_id, placed.item, placed.pos.x, placed.pos.y, placed.territory_beast, placed_count
            )];
            let buff = {
                let rt = server.state.ecs().read_resource::<HuntRuntime>();
                rt.sessions.get(&player_uid).and_then(|s| trophy_buff_for(&s.placed_trophies, player_pos)).copied()
            };
            if let Some(buff) = buff {
                lines.push(format!("Active territory buff: {} (+{:.0}% damage, +{:.1} armour). {}", buff.buff_name, (buff.damage_mult - 1.0) * 100.0, buff.armour_bonus, buff.description));
            }
            if unlocked_now {
                let unlock = titan_unlock(&{
                    let rt = server.state.ecs().read_resource::<HuntRuntime>();
                    rt.sessions.get(&player_uid).map(|s| s.placed_trophies.clone()).unwrap_or_default()
                });
                if let Some(u) = unlock {
                    give_inventory_item(server, target, u.item, 1)?;
                    lines.push(format!("TITAN UNLOCK: both titan trophies placed. Unlocked {} and {}", u.item, u.effect));
                }
            }
            hunt_tell(server, client, lines.join("\n"));
            Ok(())
        }
        "lair" => {
            let territory = arg
                .as_deref()
                .and_then(territory_for)
                .or_else(|| {
                    let rt = server.state.ecs().read_resource::<HuntRuntime>();
                    rt.sessions.get(&player_uid).and_then(|s| s.contract()).and_then(|c| territory_for(c.beast_id))
                })
                .or_else(|| nearest_territory(player_pos).map(|(t, _)| t))
                .ok_or_else(|| Content::Plain("No lair found for that beast.".to_string()))?;
            let lair = lair_for_territory(territory)
                .ok_or_else(|| Content::Plain("No lair interior for that territory.".to_string()))?;
            set_hunt_marker(server, client, target, Vec3::new(territory.center.x as f32, territory.center.y as f32, player_pos.z))?;
            hunt_tell(server, client, format!(
                "{} ({} territory, entrance {}).\n  Hazard: {} - {:.0} damage. {}\n  Altar: {}\n  Trophy plinth: {}\n  Lair site marker set at territory centre ({}, {}).",
                lair.name, territory.beast_id, lair.entrance_side, lair.hazard_kind, lair.hazard_damage,
                lair.hazard_text, lair.altar, lair.plinth, territory.center.x, territory.center.y
            ));
            Ok(())
        }
        "buff" => {
            let buff = {
                let rt = server.state.ecs().read_resource::<HuntRuntime>();
                rt.sessions.get(&player_uid).and_then(|s| trophy_buff_for(&s.placed_trophies, player_pos)).copied()
            };
            match buff {
                Some(buff) => hunt_tell(server, client, format!("Active trophy buff: {} (+{:.0}% damage, +{:.1} armour). {}", buff.buff_name, (buff.damage_mult - 1.0) * 100.0, buff.armour_bonus, buff.description)),
                None => hunt_tell(server, client, "No trophy buff here. Place a matching trophy in this territory with /hunt place <beast>.".to_string()),
            }
            Ok(())
        }
        "track" => {
            let result = {
                let mut rt = server.state.ecs().write_resource::<HuntRuntime>();
                let Some(state) = rt.sessions.get_mut(&player_uid) else {
                    return Err(Content::Plain("No active contract. Use /hunt board and /hunt accept <id>.".to_string()));
                };
                state.track(player_pos)
            };
            match result.progress {
                common::hunt::TrailProgress::NoContract => {
                    Err(Content::Plain("No active contract. Use /hunt board and /hunt accept <id>.".to_string()))
                }
                common::hunt::TrailProgress::Hint {
                    point_index,
                    distance,
                    bearing,
                    ..
                } => {
                    if let Some(point) = result.target_point {
                        set_hunt_marker(server, client, target, point)?;
                    }
                    hunt_tell(
                        server,
                        client,
                        format!(
                            "Tracks continue to the {bearing}, {distance:.0}m away (point {}/{}). Use /hunt track when you reach them.",
                            point_index + 1,
                            common::hunt::TRAIL_POINT_COUNT
                        ),
                    );
                    Ok(())
                }
                common::hunt::TrailProgress::Reached {
                    point_index,
                    is_last,
                    point,
                } => {
                    if !is_last {
                        if let Some(next) = result.target_point {
                            set_hunt_marker(server, client, target, next)?;
                        }
                        hunt_tell(
                            server,
                            client,
                            format!(
                                "You found tracks and claw marks (point {}/{}). The trail leads on to the {}; follow the marker.",
                                point_index + 1,
                                common::hunt::TRAIL_POINT_COUNT,
                                common::hunt::compass_bearing(player_pos, result.target_point.unwrap_or(point))
                            ),
                        );
                        return Ok(());
                    }
                    // Last trail point: make sure the named beast is alive there.
                    let existing_uid = server
                        .state
                        .ecs()
                        .read_resource::<HuntRuntime>()
                        .targets
                        .get(&player_uid)
                        .copied();
                    let (beast_name, entity_config) = {
                        let rt = server.state.ecs().read_resource::<HuntRuntime>();
                        let state = rt.sessions.get(&player_uid).unwrap();
                        let c = state.contract().unwrap();
                        (c.name, contract_beast(c).unwrap().entity_config)
                    };
                    let (beast_pos, target_uid) = match existing_uid.and_then(|u| hunt_entity_alive(server, u)) {
                        Some((_, pos)) => (pos, existing_uid),
                        None => {
                            let spawned = spawn_hunt_beast(server, entity_config, point + Vec3::new(0.0, 0.0, 1.0))?;
                            let uid = {
                                let uids = server.state.ecs().read_storage::<Uid>();
                                uids.get(spawned).copied()
                            };
                            if let Some(uid) = uid {
                                server.state.ecs_mut().write_resource::<HuntRuntime>().targets.insert(player_uid, uid);
                            }
                            (point, uid)
                        }
                    };
                    let _ = target_uid;
                    set_hunt_marker(server, client, target, beast_pos)?;
                    let steps = {
                        let rt = server.state.ecs().read_resource::<HuntRuntime>();
                        rt.sessions.get(&player_uid).and_then(|s| s.contract()).map(|c| {
                            (c.bait_item, c.trap_item)
                        })
                    };
                    let (bait, trap) = steps.unwrap_or(("bait item", "trap item"));
                    hunt_tell(
                        server,
                        client,
                        format!(
                            "You found {} at ({:.0}, {:.0}). Put out {} with /hunt bait, set {} with /hunt trap to weaken it, then kill it and /hunt skin the carcass.",
                            beast_name, beast_pos.x, beast_pos.y, bait, trap
                        ),
                    );
                    Ok(())
                }
                common::hunt::TrailProgress::AlreadyLocated => {
                    let pos = result
                        .target_point
                        .or_else(|| {
                            server
                                .state
                                .ecs()
                                .read_resource::<HuntRuntime>()
                                .targets
                                .get(&player_uid)
                                .copied()
                                .and_then(|u| hunt_entity_alive(server, u))
                                .map(|(_, pos)| pos)
                        })
                        .unwrap_or(player_pos);
                    set_hunt_marker(server, client, target, pos)?;
                    hunt_tell(
                        server,
                        client,
                        format!(
                            "The beast is located near ({:.0}, {:.0}). /hunt bait draws it to you, /hunt trap weakens it; kill and /hunt skin it.",
                            pos.x, pos.y
                        ),
                    );
                    Ok(())
                }
            }
        }
        "bait" | "use" => {
            let (bait_item, existing_uid) = {
                let rt = server.state.ecs().read_resource::<HuntRuntime>();
                let c = rt
                    .sessions
                    .get(&player_uid)
                    .and_then(|s| s.contract())
                    .ok_or_else(|| Content::Plain("No active contract. Use /hunt board first.".to_string()))?;
                (c.bait_item, rt.targets.get(&player_uid).copied())
            };
            let has_bait = server
                .state
                .ecs()
                .read_storage::<Inventory>()
                .get(target)
                .is_some_and(|inv| crate::mythic_beasts::inventory_has_item(inv, bait_item));
            let beast_distance = existing_uid
                .and_then(|u| hunt_entity_alive(server, u))
                .map(|(_, pos)| pos.distance(player_pos));
            let (contract_name, entity_config) = {
                let mut rt = server.state.ecs().write_resource::<HuntRuntime>();
                let state = rt.sessions.get_mut(&player_uid).ok_or_else(|| {
                    Content::Plain("No active contract. Use /hunt board first.".to_string())
                })?;
                state
                    .bait(player_pos, has_bait, beast_distance)
                    .map_err(Content::Plain)?;
                let c = state.contract().unwrap();
                (c.name, contract_beast(c).unwrap().entity_config)
            };
            // Consume one bait item.
            let ability_map = server.state.ecs().read_resource::<AbilityMap>();
            let msm = server.state.ecs().read_resource::<MaterialStatManifest>();
            let bait_slot = server
                .state
                .ecs()
                .read_storage::<Inventory>()
                .get(target)
                .and_then(|inv| {
                    inv.slots_with_id()
                        .find(|(_, slot)| {
                            slot.as_ref().is_some_and(|item| {
                                item.item_definition_id().itemdef_id() == Some(bait_item)
                            })
                        })
                        .map(|(id, _)| id)
                });
            if let Some(slot) = bait_slot {
                let mut invs = server.state.ecs().write_storage::<Inventory>();
                if let Some(mut inv) = invs.get_mut(target) {
                    inv.take_amount(slot, NonZeroU32::new(1).unwrap(), &ability_map, &msm);
                }
            }
            drop(ability_map);
            drop(msm);
            // Move an existing beast to the bait spot, or draw a new one there.
            let target_uid = match existing_uid.and_then(|u| hunt_entity_alive(server, u)) {
                Some((entity, _)) => {
                    if let Some(mut pos) = server.state.ecs().write_storage::<comp::Pos>().get_mut(entity) {
                        pos.0 = player_pos;
                    }
                    if let Some(mut vel) = server.state.ecs().write_storage::<comp::Vel>().get_mut(entity) {
                        vel.0 = Vec3::zero();
                    }
                    existing_uid
                }
                None => {
                    let spawned = spawn_hunt_beast(server, entity_config, player_pos + Vec3::new(0.0, 0.0, 1.0))?;
                    let uid = {
                        let uids = server.state.ecs().read_storage::<Uid>();
                        uids.get(spawned).copied()
                    };
                    if let Some(uid) = uid {
                        server.state.ecs_mut().write_resource::<HuntRuntime>().targets.insert(player_uid, uid);
                    }
                    uid
                }
            };
            let _ = target_uid;
            set_hunt_marker(server, client, target, player_pos)?;
            hunt_tell(
                server,
                client,
                format!(
                    "Bait placed. {} is drawn to your spot ({:.0}, {:.0}) - one {} used. Now set your trap with /hunt trap, kill it, then /hunt skin the carcass.",
                    contract_name, player_pos.x, player_pos.y, bait_item
                ),
            );
            Ok(())
        }
        "trap" => {
            let (trap_item, contract_name) = {
                let rt = server.state.ecs().read_resource::<HuntRuntime>();
                let c = rt
                    .sessions
                    .get(&player_uid)
                    .and_then(|s| s.contract())
                    .ok_or_else(|| Content::Plain("No active contract. Use /hunt board first.".to_string()))?;
                (c.trap_item, c.name)
            };
            let has_trap = server
                .state
                .ecs()
                .read_storage::<Inventory>()
                .get(target)
                .is_some_and(|inv| crate::mythic_beasts::inventory_has_item(inv, trap_item));
            {
                let mut rt = server.state.ecs().write_resource::<HuntRuntime>();
                let state = rt.sessions.get_mut(&player_uid).ok_or_else(|| {
                    Content::Plain("No active contract. Use /hunt board first.".to_string())
                })?;
                state.set_trap(player_pos, has_trap).map_err(Content::Plain)?;
            }
            let ability_map = server.state.ecs().read_resource::<AbilityMap>();
            let msm = server.state.ecs().read_resource::<MaterialStatManifest>();
            let trap_slot = server
                .state
                .ecs()
                .read_storage::<Inventory>()
                .get(target)
                .and_then(|inv| {
                    inv.slots_with_id()
                        .find(|(_, slot)| {
                            slot.as_ref().is_some_and(|item| {
                                item.item_definition_id().itemdef_id() == Some(trap_item)
                            })
                        })
                        .map(|(id, _)| id)
                });
            if let Some(slot) = trap_slot {
                let mut invs = server.state.ecs().write_storage::<Inventory>();
                if let Some(mut inv) = invs.get_mut(target) {
                    inv.take_amount(slot, NonZeroU32::new(1).unwrap(), &ability_map, &msm);
                }
            }
            drop(ability_map);
            drop(msm);
            set_hunt_marker(server, client, target, player_pos)?;
            hunt_tell(
                server,
                client,
                format!(
                    "Trap ({}) set. {} is weakened - finish it, then /hunt skin the carcass.",
                    trap_item, contract_name
                ),
            );
            Ok(())
        }
        "territory" => {
            let territory = arg
                .as_deref()
                .and_then(territory_for)
                .or_else(|| {
                    let rt = server.state.ecs().read_resource::<HuntRuntime>();
                    rt.sessions
                        .get(&player_uid)
                        .and_then(|s| s.contract())
                        .and_then(|c| territory_for(c.beast_id))
                })
                .or_else(|| nearest_territory(player_pos).map(|(t, _)| t))
                .ok_or_else(|| Content::Plain("No territory found.".to_string()))?;
            let mut lines = vec![
                format!("{} territory: {}", territory.beast_id, territory.region_name),
                format!("  lair: {} at ({}, {}), radius {}", territory.lair, territory.center.x, territory.center.y, territory.radius),
                format!("  biome: {} | weather: {}", territory.biome, territory.weather),
                format!("  prey: {}", territory.prey.join(", ")),
                format!("  signs: {}", territory.signs.join(", ")),
            ];
            if let Some(titan) = titan_for(territory.beast_id) {
                lines.push(format!("  TITAN group of {}+ | phases: {} | hazard: {} ({:.1}s telegraph)", titan.min_group_size, titan.phases.join(" -> "), titan.hazard, titan.telegraph_secs));
            }
            hunt_tell(server, client, lines.join("\n"));
            Ok(())
        }
        "gear" => {
            let beast_id = arg
                .as_deref()
                .and_then(territory_for)
                .map(|t| t.beast_id)
                .or_else(|| {
                    let rt = server.state.ecs().read_resource::<HuntRuntime>();
                    rt.sessions
                        .get(&player_uid)
                        .and_then(|s| s.contract())
                        .map(|c| c.beast_id)
                })
                .ok_or_else(|| Content::Plain("Use /hunt gear <beast> or take that beast's contract first.".to_string()))?;
            let pieces = gear_pieces_for(beast_id);
            let mut lines = vec![format!("{} mythic gear set:", beast_id)];
            for p in pieces {
                lines.push(format!("  {}: {} ({})", p.slot.label(), p.item, p.stats));
            }
            if let Some(b) = set_bonus_for(beast_id) {
                lines.push(format!("  set bonus ({}): 2 pieces x{:.2} damage; 3 pieces x{:.2} damage, +{:.1} armour, {}", b.set_name, b.two_piece_damage_mult, b.three_piece_damage_mult, b.three_piece_armour_bonus, b.effect));
            }
            hunt_tell(server, client, lines.join("\n"));
            Ok(())
        }
        "skin" => {
            let has_tool = server
                .state
                .ecs()
                .read_storage::<Inventory>()
                .get(target)
                .is_some_and(|inv| {
                    inv.equipped_items().any(|item| {
                        let item_id = item.item_definition_id();
                        let id = item_id.itemdef_id();
                        let kind = match &*item.kind() {
                            ItemKind::Tool(tool) => Some(tool.kind),
                            _ => None,
                        };
                        is_skinning_tool(id, kind)
                    })
                });
            let (beast_id, contract_name) = {
                let rt = server.state.ecs().read_resource::<HuntRuntime>();
                let state = rt.sessions.get(&player_uid).ok_or_else(|| {
                    Content::Plain("No active contract. Use /hunt board first.".to_string())
                })?;
                let c = state.contract().ok_or_else(|| Content::Plain("No active contract.".to_string()))?;
                (c.beast_id, c.name)
            };
            let carcass = {
                let rt = server.state.ecs().read_resource::<HuntRuntime>();
                rt.best_carcass(beast_id, player_pos, SKIN_RANGE)
                    .map(|(i, c)| (i, c.pos, c.beast_id))
            };
            let Some((carcass_idx, carcass_pos, carcass_beast)) = carcass else {
                return Err(Content::Plain(format!(
                    "No slain {} carcass within {:.0}m to skin. Kill the beast first, then stand next to it.",
                    contract_name, SKIN_RANGE
                )));
            };
            let skin: SkinResult = {
                let mut rt = server.state.ecs().write_resource::<HuntRuntime>();
                let state = rt.sessions.get_mut(&player_uid).unwrap();
                state
                    .skin(has_tool, carcass_beast, carcass_pos, player_pos)
                    .map_err(Content::Plain)?
            };
            // Give the parts and trophy to the player.
            {
                let ability_map = server.state.ecs().read_resource::<AbilityMap>();
                let msm = server.state.ecs().read_resource::<MaterialStatManifest>();
                let mut invs = server.state.ecs().write_storage::<Inventory>();
                let Some(mut inv) = invs.get_mut(target) else {
                    return Err(Content::Plain("No inventory to hold the hunt yields.".to_string()));
                };
                for (item_id, amount) in skin
                    .parts
                    .iter()
                    .copied()
                    .chain(std::iter::once((skin.trophy.item, 1)))
                    .chain((skin.gold_reward > 0).then_some((GUILD_COIN_ITEM, skin.gold_reward)))
                {
                    let mut item = Item::new_from_asset(item_id)
                        .map_err(|_| Content::Plain(format!("Hunt yield item missing: {item_id}")))?;
                    if item.is_stackable() {
                        item.set_amount(amount).ok();
                        if inv.push(item).is_err() {
                            return Err(Content::Plain("Inventory full; could not store hunt yields.".to_string()));
                        }
                    } else {
                        for _ in 0..amount {
                            if inv.push(item.duplicate(&ability_map, &msm)).is_err() {
                                return Err(Content::Plain("Inventory full; could not store hunt yields.".to_string()));
                            }
                        }
                    }
                }
            }
            server
                .state
                .ecs_mut()
                .write_resource::<HuntRuntime>()
                .carcasses
                .get_mut(carcass_idx)
                .map(|c| c.skinned = true);
            let trophy_name = skin
                .trophy
                .item
                .rsplit('.')
                .next()
                .unwrap_or(skin.trophy.item)
                .replace('_', " ");
            let mut lines = vec![format!(
                "You skin {} with a real tool.",
                skin.name
            )];
            for (item, amount) in &skin.parts {
                lines.push(format!("  +{} x {}", amount, item));
            }
            lines.push(format!("Story: {}", skin.story));
            lines.push(format!(
                "Trophy: {} x{} ({}), worth {} gold. Trophy book value: {} gold. Total yield worth: {} gold.",
                trophy_name,
                skin.trophy.count,
                skin.trophy.item,
                skin.trophy.worth,
                {
                    let rt = server.state.ecs().read_resource::<HuntRuntime>();
                    rt.sessions.get(&player_uid).map_or(skin.trophy.worth, |s| s.trophy_worth())
                },
                skin.total_worth
            ));
            if skin.gold_reward > 0 {
                lines.push(format!("Guild reward paid: +{} coins. Use /hunt guild for more paid contracts.", skin.gold_reward));
            }
            if skin.master {
                lines.push("Master hunt complete: the master hunter seal is yours. Trophy kind count now counts toward /hunt master.".to_string());
            }
            hunt_tell(server, client, lines.join("\n"));
            Ok(())
        }
        "trophies" | "trophy" => {
            let lines = {
                let rt = server.state.ecs().read_resource::<HuntRuntime>();
                rt.sessions.get(&player_uid).map(|state| {
                    if state.trophies.is_empty() {
                        return "No trophies yet. Skin a named beast to earn one.".to_string();
                    }
                    let mut lines = vec![format!(
                        "Hunt trophies (total worth {} gold):",
                        state.trophy_worth()
                    )];
                    for t in &state.trophies {
                        let name = t.item.rsplit('.').next().unwrap_or(t.item).replace('_', " ");
                        lines.push(format!(
                            "  {} x{} - {} - worth {} gold each, {} gold total",
                            name, t.count, t.name, t.worth, t.worth * t.count
                        ));
                    }
                    lines.push(format!(
                        "Distinct trophy kinds: {} (master hunt needs {}). Master hunt open: {}. Placed trophies: {}. Titan unlocked: {}. Guild contracts completed: {}.",
                        state.trophy_kinds(), common::hunt::MASTER_HUNT_REQUIRED_TROPHIES,
                        state.master_hunt_open(), state.placed_trophies.len(), state.titan_unlocked,
                        state.guild_completed.len()
                    ));
                    lines.join("\n")
                })
            };
            let Some(lines) = lines else {
                hunt_tell(server, client, "No trophies yet. Take a contract with /hunt board.");
                return Ok(());
            };
            hunt_tell(server, client, lines);
            Ok(())
        }
        "clue" | "marker" => {
            // Re-send or set the secret arena marker for a clue the player carries.
            let clue = server
                .state
                .ecs()
                .read_storage::<Inventory>()
                .get(target)
                .and_then(|inv| {
                    crate::mythic_beasts::inventory_has_item(inv, SECRET_BOSSES[0].clue_item)
                        .then_some(SECRET_BOSSES[0])
                        .or_else(|| {
                            crate::mythic_beasts::inventory_has_item(inv, SECRET_BOSSES[1].clue_item)
                                .then_some(SECRET_BOSSES[1])
                        })
                });
            let Some(def) = clue else {
                return Err(Content::Plain("You carry no secret boss clue. Find one in a ruin or arena chest.".to_string()));
            };
            let wanted = SECRET_BOSSES.iter().position(|d| d.id == def.id).unwrap_or(0);
            let marker = server
                .world
                .civs()
                .sites()
                .filter(|site| site.kind == world::site::SiteKind::SecretArena)
                .find(|site| common::mythic_beasts::secret_arena_index(site.center) == wanted)
                .map(|site| site.center);
            if let Some(marker) = marker {
                set_hunt_marker(
                    server,
                    client,
                    target,
                    Vec3::new(marker.x as f32, marker.y as f32, player_pos.z),
                )?;
                hunt_tell(server, client, format!("Clue {} points to {} arena at ({}, {}). Marker set.", def.clue_item, def.name, marker.x, marker.y));
            } else {
                hunt_tell(server, client, format!("Clue {} points to {} ({}). No arena site found in this world.", def.clue_item, def.name, def.arena_site));
            }
            Ok(())
        }
        _ => Err(Content::Plain(
            "Unknown hunt subcommand. Use /hunt board, accept <id>, track, bait, trap, skin, trophies, guild, master, place <beast>, lair [beast], buff, territory, gear.".to_string(),
        )),
    }
}

fn handle_poise(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(new_poise) = parse_cmd_args!(args, f32) {
        if let Some(mut poise) = server
            .state
            .ecs()
            .write_storage::<comp::Poise>()
            .get_mut(target)
        {
            let time = server.state.ecs().read_resource::<Time>();
            let change = comp::PoiseChange {
                amount: new_poise - poise.current(),
                impulse: Vec3::zero(),
                by: None,
                cause: None,
                time: *time,
            };
            poise.change(change);
            Ok(())
        } else {
            Err(Content::Plain("You have no poise".into()))
        }
    } else {
        Err(Content::Plain("You must specify poise amount!".into()))
    }
}

fn handle_alias(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(alias) = parse_cmd_args!(args, String) {
        // Prevent silly aliases
        comp::Player::alias_validate(&alias).map_err(|e| Content::Plain(e.to_string()))?;

        let old_alias_optional = server
            .state
            .ecs_mut()
            .write_storage::<comp::Player>()
            .get_mut(target)
            .map(|mut player| std::mem::replace(&mut player.alias, alias));

        // Update name on client player lists
        let ecs = server.state.ecs();
        if let (Some(uid), Some(player), Some(client), Some(old_alias)) = (
            ecs.read_storage::<Uid>().get(target),
            ecs.read_storage::<comp::Player>().get(target),
            ecs.read_storage::<Client>().get(target),
            old_alias_optional,
        ) && client.client_type.emit_login_events()
        {
            let msg = ServerGeneral::PlayerListUpdate(PlayerListUpdate::Alias(
                *uid,
                player.alias.clone(),
            ));
            server.state.notify_players(msg);

            // Announce alias change if target has a Body.
            if ecs.read_storage::<comp::Body>().get(target).is_some() {
                server.state.notify_players(ServerGeneral::server_msg(
                    ChatType::CommandInfo,
                    Content::Plain(format!("{} is now known as {}.", old_alias, player.alias)),
                ));
            }
        }
        if client != target {
            // Notify target that an admin changed the alias due to /sudo
            server.notify_client(
                target,
                ServerGeneral::server_msg(
                    ChatType::CommandInfo,
                    Content::Plain("An admin changed your alias.".to_string()),
                ),
            );
        }
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_tp(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let (entity_target, dismount_volume) = parse_cmd_args!(args, EntityTarget, bool);
    let player = if let Some(entity_target) = entity_target {
        get_entity_target(entity_target, server)?
    } else if client != target {
        client
    } else {
        return Err(action.help_content());
    };
    let player_pos = position(server, player, "player")?;
    server.state.position_mut_reposition(
        target,
        dismount_volume.unwrap_or(true),
        |target_pos| *target_pos = player_pos,
        false,
        false,
    )
}

fn handle_rtsim_tp(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    use crate::rtsim::RtSim;
    let (id, dismount_volume) = parse_cmd_args!(args, String, bool);
    let pos = if let Some(id) = id {
        server
            .state
            .ecs()
            .read_resource::<RtSim>()
            .state()
            .data()
            .actors
            .iter()
            .find(|(actor_id, _)| key_matches(*actor_id, &id))
            .map(|(_, actor)| actor)
            .ok_or_else(|| Content::Plain(format!("No NPC has the id {id}")))?
            .wpos
    } else {
        return Err(action.help_content());
    };
    server.state.position_mut_reposition(
        target,
        dismount_volume.unwrap_or(true),
        |target_pos| {
            target_pos.0 = pos;
        },
        false,
        false,
    )
}

fn handle_rtsim_info(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    use crate::rtsim::RtSim;
    let rtsim = server.state.ecs().read_resource::<RtSim>();
    let id = parse_cmd_args!(args.clone(), String)
        .map(Ok)
        .or_else(|| {
            let entity = parse_cmd_args!(args, EntityTarget)?;
            let entity = match get_entity_target(entity, server) {
                Ok(e) => e,
                Err(e) => return Some(Err(e)),
            };

            Some(Ok(format!(
                "{:?}",
                server
                    .state
                    .ecs()
                    .read_storage::<common::rtsim::ActorId>()
                    .get(entity)?
            )))
        })
        .transpose()?;

    if let Some(id) = id {
        let data = rtsim.state().data();
        let (id, actor) = data
            .actors
            .iter()
            .min_by_key(|(actor_id, _)| key_matches(*actor_id, &id))
            .ok_or_else(|| Content::Plain(format!("No actor has the id {id}")))?;

        let mut info = String::new();

        let _ = writeln!(&mut info, "-- General Information --");
        let _ = writeln!(&mut info, "Seed: {}", actor.seed);
        let _ = writeln!(&mut info, "Pos: {:?}", actor.wpos);
        let _ = writeln!(&mut info, "Role: {:?}", actor.role);
        let _ = writeln!(&mut info, "Home: {:?}", actor.home);
        let _ = writeln!(&mut info, "Faction: {:?}", actor.faction);
        if let Some(npc) = actor.npc() {
            let _ = writeln!(&mut info, "Personality: {:?}", npc.personality);
        }
        let _ = writeln!(&mut info, "-- Status --");
        let _ = writeln!(&mut info, "Current site: {:?}", actor.current_site);
        let _ = writeln!(&mut info, "Current mode: {:?}", actor.mode);
        let _ = writeln!(
            &mut info,
            "Riding: {:?}",
            data.actors
                .mounts
                .get_mount_link(id)
                .map(|link| format!("{:?}", link.mount.data()))
        );
        let _ = writeln!(&mut info, "-- Action State --");
        if let Some(npc) = actor.npc()
            && let Some(brain) = &npc.brain
        {
            let mut bt = Vec::new();
            brain.action.backtrace(&mut bt);
            for (i, action) in bt.into_iter().enumerate() {
                let _ = writeln!(&mut info, "[{}] {}", i, action);
            }
        } else {
            let _ = writeln!(&mut info, "<actor has no brain>");
        }

        server.notify_client(
            client,
            ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(info)),
        );

        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_rtsim_npc(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    use crate::rtsim::RtSim;
    if let (Some(query), count) = parse_cmd_args!(args, String, u32) {
        let terms = query
            .split(',')
            .filter(|s| !s.is_empty())
            .map(|s| s.trim().to_lowercase())
            .collect::<Vec<_>>();
        let npc_names = &common::npc::NPC_NAMES.read();
        let rtsim = server.state.ecs().read_resource::<RtSim>();
        let data = rtsim.state().data();
        let mut actors = data
            .actors
            .iter()
            .filter(|(actor_id, actor)| {
                let mut tags = vec![
                    actor
                        .profession()
                        .map(|p| format!("{:?}", p))
                        .unwrap_or_default(),
                    match &actor.role {
                        Role::Civilised(_) => "civilised".to_string(),
                        Role::Wild => "wild".to_string(),
                        Role::Monster => "monster".to_string(),
                        Role::Vehicle => "vehicle".to_string(),
                    },
                    format!("{:?}", actor.mode),
                    format!("{:?}", actor_id.data()),
                    npc_names[&actor.body].keyword.clone(),
                ];
                if let Some(species_meta) = npc_names.get_species_meta(&actor.body) {
                    tags.push(species_meta.keyword.clone());
                }
                if let Some(npc) = actor.npc()
                    && let Some(brain) = &npc.brain
                {
                    rtsim::ai::Action::backtrace(&brain.action, &mut tags);
                }
                terms.iter().all(|term| {
                    tags.iter()
                        .any(|tag| tag.trim().to_lowercase().contains(term.as_str()))
                })
            })
            .collect::<Vec<_>>();
        if let Ok(pos) = position(server, target, "target") {
            actors.sort_by_key(|(_, actor)| (actor.wpos.distance_squared(pos.0) * 10.0) as u64);
        }

        let mut info = String::new();

        let _ = writeln!(&mut info, "-- NPCs matching [{}] --", terms.join(", "));
        for (actor_id, actor) in actors.iter().take(count.unwrap_or(!0) as usize) {
            let _ = write!(
                &mut info,
                "{} ({:?}), ",
                actor.get_name().as_deref().unwrap_or("<unknown>"),
                actor_id.data(),
            );
        }
        let _ = writeln!(&mut info);
        let _ = writeln!(
            &mut info,
            "Showing {}/{} matching NPCs.",
            count.unwrap_or(actors.len() as u32),
            actors.len()
        );

        server.notify_client(
            client,
            ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(info)),
        );

        Ok(())
    } else {
        Err(action.help_content())
    }
}

// TODO: Remove this command when rtsim becomes more mature and we're sure we
// don't need purges to fix broken state.
fn handle_rtsim_purge(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    use crate::rtsim::RtSim;
    let client_uuid = uuid(server, client, "client")?;
    if !matches!(real_role(server, client_uuid, "client")?, AdminRole::Admin) {
        return Err(Content::localized("command-rtsim-purge-perms"));
    }

    if let Some(should_purge) = parse_cmd_args!(args, bool) {
        server
            .state
            .ecs()
            .write_resource::<RtSim>()
            .set_should_purge(should_purge);
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::Plain(format!(
                    "Rtsim data {} be purged on next startup",
                    if should_purge { "WILL" } else { "will NOT" },
                )),
            ),
        );
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_rtsim_chunk(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    use crate::rtsim::{ChunkStates, RtSim};
    let pos = position(server, target, "target")?;

    let chunk_key = pos.0.xy().as_::<i32>().wpos_to_cpos();

    let rtsim = server.state.ecs().read_resource::<RtSim>();
    let data = rtsim.state().data();

    let oob_err = || {
        Content::localized_with_args("command-chunk-out-of-bounds", [
            ("x", chunk_key.x.to_string()),
            ("y", chunk_key.y.to_string()),
        ])
    };

    let chunk_states = rtsim.state().resource::<ChunkStates>();
    let chunk_state = match chunk_states.0.get(chunk_key) {
        Some(Some(chunk_state)) => chunk_state,
        Some(None) => {
            return Err(Content::localized_with_args("command-chunk-not-loaded", [
                ("x", chunk_key.x.to_string()),
                ("y", chunk_key.y.to_string()),
            ]));
        },
        None => {
            return Err(oob_err());
        },
    };

    let mut info = String::new();
    let _ = writeln!(
        &mut info,
        "-- Chunk {}, {} Resources --",
        chunk_key.x, chunk_key.y
    );
    for (res, frac) in data.nature.chunk_resources(chunk_key).ok_or_else(oob_err)? {
        let total = chunk_state.max_res[res];
        let _ = writeln!(
            &mut info,
            "{:?}: {} / {} ({}%)",
            res,
            frac * total as f32,
            total,
            frac * 100.0
        );
    }

    server.notify_client(
        client,
        ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(info)),
    );

    Ok(())
}

fn handle_spawn(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    match parse_cmd_args!(args, String, npc::NpcBody, u32, bool, f32, bool) {
        (
            Some(opt_align),
            Some(npc::NpcBody(id, mut body)),
            opt_amount,
            opt_ai,
            opt_scale,
            opt_tethered,
        ) => {
            let uid = uid(server, target, "target")?;
            let alignment = parse_alignment(uid, &opt_align)?;

            if matches!(alignment, Alignment::Owned(_))
                && server
                    .state
                    .ecs()
                    .read_storage::<comp::Anchor>()
                    .contains(target)
            {
                return Err(Content::Plain(
                    "Spawning this pet would create an anchor chain".into(),
                ));
            }

            let amount = opt_amount.filter(|x| *x > 0).unwrap_or(1).min(50);

            let ai = opt_ai.unwrap_or(true);
            let pos = position(server, target, "target")?;
            let mut agent = comp::Agent::from_body(&body());

            if matches!(alignment, comp::Alignment::Owned(_)) {
                agent.psyche.idle_wander_factor = 0.25;
            } else {
                // If unowned, the agent should stay in a particular place
                agent = agent.with_patrol_origin(pos.0);
            }

            for _ in 0..amount {
                let vel = Vec3::new(
                    rng().random_range(-2.0..3.0),
                    rng().random_range(-2.0..3.0),
                    10.0,
                );

                let body = body();
                let loadout = LoadoutBuilder::from_default(&body).build();
                let inventory = Inventory::with_loadout(loadout, body);

                let mut entity_base = server
                    .state
                    .create_npc(
                        pos,
                        comp::Ori::default(),
                        comp::Stats::new(
                            Content::Plain(get_npc_name(id, npc::BodyType::from_body(body))),
                            body,
                        ),
                        comp::SkillSet::default(),
                        Some(comp::Health::new(body)),
                        comp::Poise::new(body),
                        inventory,
                        body,
                        opt_scale.map(comp::Scale).unwrap_or(body.scale()),
                    )
                    .with(comp::Vel(vel))
                    .with(alignment);

                if ai {
                    entity_base = entity_base.with(agent.clone());
                }

                let new_entity = entity_base.build();

                if opt_tethered == Some(true) {
                    let tether_leader = server
                        .state
                        .read_component_cloned::<Is<Rider>>(target)
                        .map(|is_rider| is_rider.mount)
                        .or_else(|| server.state.ecs().uid_from_entity(target));
                    let tether_follower = server.state.ecs().uid_from_entity(new_entity);

                    if let (Some(leader), Some(follower)) = (tether_leader, tether_follower) {
                        server
                            .state
                            .link(Tethered {
                                leader,
                                follower,
                                tether_length: 4.0,
                            })
                            .map_err(|_| Content::Plain("Failed to tether entities".to_string()))?;
                    } else {
                        return Err(Content::Plain("Tether members don't have Uids.".into()));
                    }
                }

                // Add to group system if a pet
                if matches!(alignment, comp::Alignment::Owned { .. }) {
                    server.state.emit_event_now(TamePetEvent {
                        owner_entity: target,
                        pet_entity: new_entity,
                    });
                } else if let Some(group) = alignment.group() {
                    insert_or_replace_component(server, new_entity, group, "new entity")?;
                }

                if let Some(uid) = server.state.ecs().uid_from_entity(new_entity) {
                    server.notify_client(
                        client,
                        ServerGeneral::server_msg(
                            ChatType::CommandInfo,
                            Content::localized_with_args("command-spawned-entity", [(
                                "id",
                                uid.0.get(),
                            )]),
                        ),
                    );
                }
            }
            server.notify_client(
                client,
                ServerGeneral::server_msg(
                    ChatType::CommandInfo,
                    Content::Plain(format!("Spawned {} entities", amount)),
                ),
            );
            Ok(())
        },
        _ => Err(action.help_content()),
    }
}

fn handle_spawn_training_dummy(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let pos = position(server, target, "target")?;
    let vel = Vec3::new(
        rng().random_range(-2.0..3.0),
        rng().random_range(-2.0..3.0),
        10.0,
    );

    let body = comp::Body::Object(comp::object::Body::TrainingDummy);

    let stats = comp::Stats::new(
        Content::with_attr("name-custom-village-dummy", "neut"),
        body,
    );
    let skill_set = comp::SkillSet::default();
    let health = comp::Health::new(body);
    let poise = comp::Poise::new(body);

    server
        .state
        .create_npc(
            pos,
            comp::Ori::default(),
            stats,
            skill_set,
            Some(health),
            poise,
            Inventory::with_empty(),
            body,
            comp::Scale(1.0),
        )
        .with(comp::Vel(vel))
        .build();

    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized("command-spawned-dummy"),
        ),
    );
    Ok(())
}

fn handle_spawn_airship(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let (body_name, angle) = parse_cmd_args!(args, String, f32);
    let mut pos = position(server, target, "target")?;
    pos.0.z += 50.0;
    const DESTINATION_RADIUS: f32 = 2000.0;
    let angle = angle.map(|a| a * std::f32::consts::PI / 180.0);
    let dir = angle.map(|a| Vec3::new(a.cos(), a.sin(), 0.0));
    let destination = dir.map(|dir| pos.0 + dir * DESTINATION_RADIUS + Vec3::new(0.0, 0.0, 200.0));
    let ship = if let Some(body_name) = body_name {
        *comp::ship::ALL_AIRSHIPS
            .iter()
            .find(|body| format!("{body:?}") == body_name)
            .ok_or_else(|| Content::Plain(format!("No such airship '{body_name}'.")))?
    } else {
        comp::ship::Body::random_airship_with(&mut rng())
    };
    let ori = comp::Ori::from(common::util::Dir::new(dir.unwrap_or(Vec3::unit_y())));
    let mut builder = server
        .state
        .create_ship(pos, ori, ship, |ship| ship.make_collider());
    if let Some(pos) = destination {
        let agent = comp::Agent::from_body(&comp::Body::Ship(ship))
            .with_destination(pos)
            .with_altitude_pid_controller(PidControllers::<16>::new_multi_pid_controllers(
                FlightMode::FlyThrough,
                pos,
            ));
        builder = builder.with(agent);
    }
    builder.build();

    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized("command-spawned-airship"),
        ),
    );
    Ok(())
}

fn handle_ship(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    no_sudo(client, target)?;
    can_send_message(target, server)?;
    match common::navy::parse_ship_command(&args) {
        Ok(cmd) => {
            let reply = run_ship_command(server, target, cmd)?;
            send_kingdom_info(server, target, reply);
            Ok(())
        },
        Err(msg) => {
            // Keep the old admin `/ship <body name>` spawn command working.
            if server.entity_admin_role(client) >= Some(AdminRole::Admin)
                && args.len() == 1
                && comp::ship::ALL_SHIPS
                    .iter()
                    .any(|body| format!("{body:?}") == args[0])
            {
                handle_spawn_ship(server, client, target, args, action)
            } else {
                Err(Content::Plain(msg))
            }
        },
    }
}

fn navy_actor(server: &Server, target: EcsEntity) -> CmdResult<Uuid> {
    server
        .state
        .ecs()
        .read_storage::<comp::Player>()
        .get(target)
        .map(|player| player.uuid())
        .ok_or_else(|| Content::localized("command-ship-no_player"))
}

fn run_ship_command(
    server: &mut Server,
    target: EcsEntity,
    cmd: common::navy::ShipCommand,
) -> CmdResult<Content> {
    use common::navy::{
        ContractState, FleetOrder, MAX_FLEET_SHIPS, SHIP_COMMAND_USAGE, ShipCommand,
        ShipUpgradeKind,
    };
    let actor = navy_actor(server, target)?;
    let day = (server.state.ecs().read_resource::<ProgramTime>().0.max(0.0) / 86_400.0) as u64;
    match cmd {
        ShipCommand::Help => Ok(Content::localized_with_args(
            "command-ship-usage",
            [("usage", SHIP_COMMAND_USAGE.to_string())],
        )),
        ShipCommand::Build(kind) => {
            let (result, update) = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                let mut kingdoms = ecs.write_resource::<crate::kingdom::KingdomManager>();
                let result = match navy.craft_ship(actor, kind, day, &mut kingdoms) {
                    Ok(_) => {
                        let fleet = kingdoms
                            .kingdom_of(actor)
                            .map(|kingdom| navy.state.kingdom_fleet_size(kingdom.id))
                            .unwrap_or(0);
                        Ok(Content::localized_with_args(
                            "command-ship-built",
                            [
                                ("ship", ship_kind_name(kind).to_string()),
                                ("fleet", fleet.to_string()),
                                ("max", MAX_FLEET_SHIPS.to_string()),
                            ],
                        ))
                    },
                    Err(err) => Ok(Content::localized_with_args(
                        "command-ship-build-failed",
                        [
                            ("ship", ship_kind_name(kind).to_string()),
                            ("reason", err.player_text()),
                        ],
                    )),
                };
                let update = if result.is_ok() {
                    kingdoms.view_for(actor).map(|mut view| {
                        if let Some(kingdom) = kingdoms.kingdom_of(actor) {
                            view.fleet_size = navy.state.kingdom_fleet_size(kingdom.id);
                        }
                        view
                    })
                } else {
                    None
                };
                (result, update)
            };
            if let Some(view) = update {
                server.notify_client(target, ServerGeneral::KingdomUpdate(Some(view)));
            }
            result
        },
        ShipCommand::Cancel => {
            let ecs = server.state.ecs();
            let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
            let kingdom_id = ecs
                .read_resource::<crate::kingdom::KingdomManager>()
                .kingdom_of(actor)
                .map(|kingdom| kingdom.id);
            let Some(kingdom_id) = kingdom_id else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            match navy.state.cancel_latest_order(kingdom_id) {
                Some(cancelled) => Ok(Content::localized_with_args(
                    "command-ship-cancelled",
                    [("cancelled", cancelled)],
                )),
                None => Ok(Content::localized("command-ship-nothing_to_cancel")),
            }
        },
        ShipCommand::Patrol(query) => {
            let ecs = server.state.ecs();
            let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
            let kingdom_id = ecs
                .read_resource::<crate::kingdom::KingdomManager>()
                .kingdom_of(actor)
                .map(|kingdom| kingdom.id);
            let Some(kingdom_id) = kingdom_id else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            match navy
                .state
                .order_patrol_for(kingdom_id, Some(actor), query.as_deref())
            {
                Ok((ship_id, _)) => {
                    let name = navy
                        .state
                        .ship(ship_id)
                        .map(|ship| ship.name.clone())
                        .unwrap_or_else(|| "Ship".to_string());
                    Ok(Content::localized_with_args(
                        "command-ship-patrol",
                        [("ship", name)],
                    ))
                },
                Err(err) => Ok(Content::Plain(err)),
            }
        },
        ShipCommand::Blockade(query) => {
            let Some(query) = query else {
                return Ok(Content::localized("command-ship-usage-blockade"));
            };
            let ecs = server.state.ecs();
            let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
            let kingdoms = ecs.read_resource::<crate::kingdom::KingdomManager>();
            let Some(target_kingdom) = kingdoms.kingdoms().iter().find(|kingdom| {
                kingdom.name.eq_ignore_ascii_case(&query)
                    || kingdom.id.to_string().starts_with(&query.to_ascii_lowercase())
            }) else {
                return Ok(Content::localized_with_args(
                    "command-ship-blockade_failed",
                    [("reason", format!("No kingdom named '{query}'."))],
                ));
            };
            let target_id = target_kingdom.id;
            let target_name = target_kingdom.name.clone();
            let ships = navy
                .state
                .ships
                .iter()
                .filter(|ship| {
                    ship.owner == kingdoms.kingdom_of(actor).map(|k| k.id)
                        && ship.class == common::navy::ShipClass::Navy
                })
                .count();
            match navy.blockade_port(actor, target_id, day, &kingdoms) {
                Some(_) => Ok(Content::localized_with_args(
                    "command-ship-blockade",
                    [
                        ("kingdom", target_name),
                        ("ships", ships.to_string()),
                    ],
                )),
                None => Ok(Content::localized_with_args(
                    "command-ship-blockade_failed",
                    [(
                        "reason",
                        "Check that the target has a harbour and you have a navy ship."
                            .to_string(),
                    )],
                )),
            }
        },
        ShipCommand::Escort(query) => {
            let ecs = server.state.ecs();
            let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
            let kingdom_id = ecs
                .read_resource::<crate::kingdom::KingdomManager>()
                .kingdom_of(actor)
                .map(|kingdom| kingdom.id);
            let Some(kingdom_id) = kingdom_id else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            match navy
                .state
                .assign_escort_for(kingdom_id, Some(actor), query.as_deref())
            {
                Ok((_, ship_id)) => {
                    let name = navy
                        .state
                        .ship(ship_id)
                        .map(|ship| ship.name.clone())
                        .unwrap_or_else(|| "Ship".to_string());
                    Ok(Content::localized_with_args(
                        "command-ship-escort",
                        [("ship", name)],
                    ))
                },
                Err(err) => Ok(Content::Plain(err)),
            }
        },
        ShipCommand::Board(query) => {
            let ecs = server.state.ecs();
            let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
            let kingdoms = ecs.read_resource::<crate::kingdom::KingdomManager>();
            match navy.board_nearest(actor, query.as_deref(), &kingdoms) {
                Ok(result) => Ok(Content::localized_with_args(
                    "command-ship-board",
                    [
                        ("result", if result.captured { "captured" } else if result.finished { "repelled" } else { "fighting" }.to_string()),
                        ("attackers", result.attackers_lost.to_string()),
                        ("defenders", result.defenders_lost.to_string()),
                        ("phase", result.phase.id().to_string()),
                        ("room", result.room.id().to_string()),
                        ("flag", format!("{:.0}/{:.0}", result.flag_hp, result.flag_max_hp)),
                        ("party", result.party_left.to_string()),
                        ("enemy", result.enemy_left.to_string()),
                        ("flag_state", if result.flag_cut { "cut" } else { "standing" }.to_string()),
                        ("help", if result.help_called { "called" } else { "none" }.to_string()),
                        ("status", if result.finished { "finished" } else { "continue" }.to_string()),
                    ],
                )),
                Err(err) => Ok(Content::localized_with_args(
                    "command-ship-board_failed",
                    [("reason", err)],
                )),
            }
        },
        ShipCommand::Ram(query) => {
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                let kingdoms = ecs.read_resource::<crate::kingdom::KingdomManager>();
                navy.ram_nearest(actor, query.as_deref(), &kingdoms)
            };
            match result {
                Ok(result) => Ok(Content::localized_with_args(
                    "command-ship-ram",
                    [
                        ("result", if result.captured { "captured" } else if result.finished { "repelled" } else { "fighting" }.to_string()),
                        ("status", if result.finished { "finished" } else { "continue" }.to_string()),
                        ("room", result.room.id().to_string()),
                        ("party", result.party_left.to_string()),
                        ("enemy", result.enemy_left.to_string()),
                    ],
                )),
                Err(err) => Ok(Content::localized_with_args(
                    "command-ship-ram_failed",
                    [("reason", err)],
                )),
            }
        }
        ShipCommand::Resist => {
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                let kingdoms = ecs.read_resource::<crate::kingdom::KingdomManager>();
                navy.resist_mermaid(actor, &kingdoms)
            };
            match result {
                Ok(res) => Ok(Content::localized_with_args(
                    "command-ship-resist",
                    [("message", res.message)],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-resist_failed",
                    [("reason", reason)],
                )),
            }
        }
        ShipCommand::Fire(target) => {
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                let kingdoms = ecs.read_resource::<crate::kingdom::KingdomManager>();
                navy.fire(actor, target.as_deref(), &kingdoms)
            };
            match result {
                Ok(fire) => Ok(Content::localized_with_args(
                    "command-ship-fire",
                    [
                        ("attacker", fire.attacker),
                        ("target", fire.target),
                        ("kind", fire.target_kind),
                        ("hull", format!("{:.0}", fire.hull_damage)),
                        ("sails", format!("{:.0}", fire.sail_damage)),
                        ("reload", format!("{:.0}", fire.reload_seconds)),
                        ("status", if fire.target_sunk { "sunk" } else { "hit" }.to_string()),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-fire_failed",
                    [("reason", reason)],
                )),
            }
        },
        ShipCommand::Status(query) => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let ecs = server.state.ecs();
            let navy = ecs.read_resource::<crate::navy::NavyManager>();
            match navy.state.ship_status_for(kingdom_id, query.as_deref()) {
                Ok(status) => Ok(Content::localized_with_args(
                    "command-ship-status",
                    [
                        ("ship", status.name),
                        ("kind", status.kind.id().to_string()),
                        ("state", status.state),
                        ("hull", format!("{:.0}/{:.0}", status.hull, status.max_hull)),
                        ("sails", format!("{:.0}/{:.0}", status.sails, status.max_sails)),
                        ("reload", format!("{:.0}", status.reload_remaining)),
                        ("shots", status.shots_fired.to_string()),
                        ("crew", format!("{}/{}", status.crew, status.crew_capacity)),
                        ("cargo", format!("{}/{}", status.cargo_used, status.cargo_slots)),
                        ("speed", format!("{:.1}", status.speed)),
                        ("pos", format!("{:.0}, {:.0}", status.pos.x, status.pos.y)),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-status_failed",
                    [("reason", reason)],
                )),
            }
        },
        ShipCommand::Salvage(query) => {
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                let kingdoms = ecs.read_resource::<crate::kingdom::KingdomManager>();
                navy.salvage(actor, query.as_deref(), &kingdoms)
            };
            match result {
                Ok(salvage) => {
                    let stored: u32 = salvage.stored.iter().map(|stack| stack.amount).sum();
                    let leftover: u32 = salvage.leftover.iter().map(|stack| stack.amount).sum();
                    Ok(Content::localized_with_args(
                        "command-ship-salvage",
                        [
                            ("ship", salvage.ship_name),
                            ("amount", stored.to_string()),
                            ("left", leftover.to_string()),
                        ],
                    ))
                }
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-salvage_failed",
                    [("reason", reason)],
                )),
            }
        },
        ShipCommand::Rank => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let ecs = server.state.ecs();
            let navy = ecs.read_resource::<crate::navy::NavyManager>();
            let kingdoms = ecs.read_resource::<crate::kingdom::KingdomManager>();
            let Some(kingdom) = kingdoms.kingdom_by_id(kingdom_id) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            Ok(navy_rank_content(&navy, kingdom, actor))
        },
        ShipCommand::Retreat => {
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                let kingdoms = ecs.read_resource::<crate::kingdom::KingdomManager>();
                navy.retreat(actor, None, &kingdoms)
            };
            match result {
                Ok(retreat) => Ok(Content::localized_with_args(
                    "command-ship-retreat",
                    [
                        ("survivors", retreat.survivors.to_string()),
                        ("room", retreat.room.id().to_string()),
                        ("flag", format!("{:.0}", retreat.flag_hp)),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-retreat_failed",
                    [("reason", reason)],
                )),
            }
        },
        ShipCommand::Talk => {
            let pos = server
                .state
                .ecs()
                .read_storage::<comp::Pos>()
                .get(target)
                .map(|pos| pos.0.xy())
                .ok_or_else(|| Content::localized("command-ship-no_player"))?;
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                navy.talk_to_captain(actor, pos)
            };
            match result {
                Ok(talk) => {
                    if talk.grant_chart {
                        give_player_item(server, target, common::navy::TREASURE_CHART_ITEM);
                    }
                    Ok(Content::localized_with_args(
                        "command-ship-talk",
                        [
                            ("step", talk.step.id().to_string()),
                            ("message", talk.message),
                        ],
                    ))
                }
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-talk_failed",
                    [("reason", reason)],
                )),
            }
        },
        ShipCommand::Recruits => {
            let list = common::navy::NAVY_RECRUITS
                .iter()
                .map(|recruit| format!("{} ({} coins)", recruit.skill, recruit.cost))
                .collect::<Vec<_>>()
                .join(", ");
            Ok(Content::localized_with_args(
                "command-ship-recruits",
                [("list", list)],
            ))
        },
        ShipCommand::Hire(skill) => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let Some(skill) = skill else {
                return Ok(Content::localized("command-ship-hire_usage"));
            };
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                let mut kingdoms = ecs.write_resource::<crate::kingdom::KingdomManager>();
                let Some(kingdom) = kingdoms.kingdom_by_id_mut(kingdom_id) else {
                    return Ok(Content::localized("command-ship-no_kingdom"));
                };
                navy.state
                    .hire_recruit(kingdom_id, &skill, &mut kingdom.treasury)
            };
            match result {
                Ok(hire) => Ok(Content::localized_with_args(
                    "command-ship-hire",
                    [
                        ("skill", hire.skill),
                        ("cost", hire.cost.to_string()),
                        ("ship", hire.ship_name),
                        ("crew", format!("{}/{}", hire.crew, hire.crew_capacity)),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-hire_failed",
                    [("reason", reason)],
                )),
            }
        },
        ShipCommand::Repair(query) => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let ecs = server.state.ecs();
            let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
            match navy.state.repair_ship_for(kingdom_id, query.as_deref()) {
                Ok((ship, restored)) => Ok(Content::localized_with_args(
                    "command-ship-repaired",
                    [
                        ("ship", ship),
                        ("restored", format!("{restored:.0}")),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-repair_failed",
                    [("reason", reason)],
                )),
            }
        },
        ShipCommand::Patch(query) => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let ecs = server.state.ecs();
            let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
            match navy.state.patch_ship_for(kingdom_id, query.as_deref()) {
                Ok((ship, restored)) => Ok(Content::localized_with_args(
                    "command-ship-patched",
                    [
                        ("ship", ship),
                        ("restored", format!("{restored:.0}")),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-patch_failed",
                    [("reason", reason)],
                )),
            }
        },
        ShipCommand::Sell { item, amount } => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let sale = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                navy.state.sell_cargo_for(kingdom_id, &item, amount)
            };
            match sale {
                Ok((ship, amount, coins)) => {
                    server
                        .state
                        .ecs()
                        .write_resource::<crate::kingdom::KingdomManager>()
                        .credit_treasury(kingdom_id, coins);
                    Ok(Content::localized_with_args(
                        "command-ship-sold",
                        [
                            ("ship", ship),
                            ("item", cargo_short_name(&item).to_string()),
                            ("amount", amount.to_string()),
                            ("coins", coins.to_string()),
                        ],
                    ))
                },
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-sell_failed",
                    [("reason", reason)],
                )),
            }
        },
        ShipCommand::Fleet { order, target } => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            if order == "status" {
                let info = {
                    let ecs = server.state.ecs();
                    let navy = ecs.read_resource::<crate::navy::NavyManager>();
                    navy.state
                        .fleet_for_kingdom(kingdom_id)
                        .map(|fleet| (fleet.order.id().to_string(), fleet.ships.len()))
                };
                return Ok(match info {
                    Some((fleet_order, ships)) => Content::localized_with_args(
                        "command-ship-fleet",
                        [
                            ("order", fleet_order),
                            ("message", "Fleet status.".to_string()),
                            ("ships", ships.to_string()),
                            ("target", "none".to_string()),
                        ],
                    ),
                    None => Content::localized_with_args(
                        "command-ship-fleet_failed",
                        [("reason", "You have no navy fleet ships.".to_string())],
                    ),
                });
            }
            let Some(parsed) = FleetOrder::from_id(&order) else {
                return Ok(Content::localized_with_args(
                    "command-ship-fleet_failed",
                    [("reason", format!("Unknown fleet order '{order}'."))],
                ));
            };
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                navy.state
                    .fleet_command_for(kingdom_id, Some(actor), parsed, target.as_deref())
            };
            match result {
                Ok(res) => Ok(Content::localized_with_args(
                    "command-ship-fleet",
                    [
                        ("order", res.order.id().to_string()),
                        ("message", res.message),
                        ("ships", res.ships.len().to_string()),
                        ("target", res.target.unwrap_or_else(|| "none".to_string())),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-fleet_failed",
                    [("reason", reason)],
                )),
            }
        }
        ShipCommand::Upgrade { kind, ship } => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let Some(parsed) = ShipUpgradeKind::from_id(&kind) else {
                return Ok(Content::localized_with_args(
                    "command-ship-upgrade_failed",
                    [("reason", format!("Unknown upgrade '{kind}'."))],
                ));
            };
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                let mut kingdoms = ecs.write_resource::<crate::kingdom::KingdomManager>();
                match kingdoms.kingdom_by_id_mut(kingdom_id) {
                    Some(realm) => {
                        navy.state.apply_ship_upgrade(realm, ship.as_deref(), parsed)
                    }
                    None => Err("Your kingdom was not found.".to_string()),
                }
            };
            match result {
                Ok(res) => Ok(Content::localized_with_args(
                    "command-ship-upgraded",
                    [
                        ("upgrade", res.kind.id().to_string()),
                        ("tier", res.tier.to_string()),
                        ("ship", res.ship),
                        ("coins", res.coins.to_string()),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-upgrade_failed",
                    [("reason", reason)],
                )),
            }
        }
        ShipCommand::Upgrades(query) => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let result = {
                let ecs = server.state.ecs();
                let navy = ecs.read_resource::<crate::navy::NavyManager>();
                let kingdoms = ecs.read_resource::<crate::kingdom::KingdomManager>();
                let Some(realm) = kingdoms.kingdom_by_id(kingdom_id) else {
                    return Ok(Content::localized_with_args(
                        "command-ship-upgrades_failed",
                        [("reason", "Your kingdom was not found.".to_string())],
                    ));
                };
                let offers = navy.state.upgrade_offers(realm, query.as_deref());
                let ship = navy
                    .state
                    .owned_ship_id(kingdom_id, query.as_deref())
                    .and_then(|id| navy.state.ship(id))
                    .map(|ship| ship.name.clone())
                    .unwrap_or_default();
                offers.map(|offers| (ship, offers))
            };
            match result {
                Ok((ship, offers)) => {
                    let list = offers
                        .iter()
                        .map(|(kind, tier, max, recipe, can, reason)| {
                            let mats = recipe
                                .materials
                                .iter()
                                .map(|stack| {
                                    format!("{} x{}", cargo_short_name(&stack.item), stack.amount)
                                })
                                .collect::<Vec<_>>()
                                .join(" + ");
                            format!(
                                "{} {}/{}: {}c + {} ({})",
                                kind.id(),
                                tier,
                                max,
                                recipe.coins,
                                mats,
                                if *can {
                                    "ready".to_string()
                                } else {
                                    reason.clone().unwrap_or_default()
                                }
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("; ");
                    Ok(Content::localized_with_args(
                        "command-ship-upgrades",
                        [("ship", ship), ("list", list)],
                    ))
                }
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-upgrades_failed",
                    [("reason", reason)],
                )),
            }
        }
        ShipCommand::Market => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let ecs = server.state.ecs();
            let navy = ecs.read_resource::<crate::navy::NavyManager>();
            let prices = navy.state.port_prices(kingdom_id, kingdom_id);
            let tariff = prices
                .first()
                .map(|price| price.tariff_percent)
                .unwrap_or(0);
            let list = prices
                .iter()
                .map(|price| {
                    format!(
                        "{} buy {} sell {} stock {}",
                        cargo_short_name(&price.item),
                        price.buy,
                        price.sell,
                        price.stock
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            Ok(Content::localized_with_args(
                "command-ship-market",
                [("tariff", tariff.to_string()), ("list", list)],
            ))
        }
        ShipCommand::Buy { item, amount } => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                let mut kingdoms = ecs.write_resource::<crate::kingdom::KingdomManager>();
                match kingdoms.kingdom_by_id_mut(kingdom_id) {
                    Some(realm) => {
                        navy.state
                            .buy_cargo_for(kingdom_id, &item, amount, &mut realm.treasury)
                    }
                    None => Err("Your kingdom was not found.".to_string()),
                }
            };
            match result {
                Ok(bought) => Ok(Content::localized_with_args(
                    "command-ship-bought",
                    [
                        ("amount", bought.amount.to_string()),
                        ("item", cargo_short_name(&bought.item).to_string()),
                        ("ship", bought.ship),
                        ("coins", bought.coins.to_string()),
                        ("used", bought.used.to_string()),
                        ("capacity", bought.capacity.to_string()),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-buy_failed",
                    [("reason", reason)],
                )),
            }
        }
        ShipCommand::Manifest(query) => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let result = {
                let ecs = server.state.ecs();
                let navy = ecs.read_resource::<crate::navy::NavyManager>();
                navy.state.ship_manifest(kingdom_id, query.as_deref())
            };
            match result {
                Ok(manifest) => {
                    let cargo = if manifest.cargo.is_empty() {
                        "empty".to_string()
                    } else {
                        manifest
                            .cargo
                            .iter()
                            .map(|stack| {
                                format!("{} x{}", cargo_short_name(&stack.item), stack.amount)
                            })
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    Ok(Content::localized_with_args(
                        "command-ship-manifest",
                        [
                            ("ship", manifest.ship),
                            ("cargo", cargo),
                            ("used", manifest.used.to_string()),
                            ("capacity", manifest.capacity.to_string()),
                            ("free", manifest.free.to_string()),
                            ("tariff", manifest.tariff_percent.to_string()),
                        ],
                    ))
                }
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-manifest_failed",
                    [("reason", reason)],
                )),
            }
        }
        ShipCommand::Work(request) => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            if request.is_none() || request.as_deref() == Some("status") {
                let ecs = server.state.ecs();
                let navy = ecs.read_resource::<crate::navy::NavyManager>();
                let contracts = navy.state.contracts_for(kingdom_id);
                let active = contracts
                    .iter()
                    .filter(|contract| contract.state == ContractState::Active)
                    .map(|contract| format!("{}: {}", contract.title, contract.progress))
                    .collect::<Vec<_>>()
                    .join("; ");
                return Ok(Content::localized_with_args(
                    "command-ship-work",
                    [
                        (
                            "list",
                            "escort, hunt <monster>, rescue, deliver <good>".to_string(),
                        ),
                        (
                            "active",
                            if active.is_empty() {
                                "none".to_string()
                            } else {
                                active
                            },
                        ),
                    ],
                ));
            }
            let pos = server
                .state
                .ecs()
                .read_storage::<comp::Pos>()
                .get(target)
                .map(|pos| pos.0.xy());
            let Some(pos) = pos else {
                return Ok(Content::localized("command-ship-no_player"));
            };
            let request_text = request.as_deref().unwrap_or("");
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                let kingdoms = ecs.read_resource::<crate::kingdom::KingdomManager>();
                navy.accept_harbour_work(actor, pos, request_text, day, &kingdoms)
            };
            match result {
                Ok(contract) => Ok(Content::localized_with_args(
                    "command-ship-contract",
                    [
                        ("title", contract.title),
                        ("description", contract.description),
                        ("reward", contract.reward_coins.to_string()),
                        ("deadline", contract.deadline_day.to_string()),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-work_failed",
                    [("reason", reason)],
                )),
            }
        }
        ShipCommand::Ghostbane(query) => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            if !player_has_item(server, target, common::navy::GHOST_BANE_ITEM) {
                return Ok(Content::localized_with_args(
                    "command-ship-ghostbane_failed",
                    [("reason", "You have no Ghostbane Flask in your inventory.".to_string())],
                ));
            }
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                navy.state.use_ghost_bane_for(kingdom_id, query.as_deref())
            };
            match result {
                Ok(ship) => {
                    take_player_item(server, target, common::navy::GHOST_BANE_ITEM);
                    Ok(Content::localized_with_args(
                        "command-ship-ghostbane",
                        [("ship", ship)],
                    ))
                }
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-ghostbane_failed",
                    [("reason", reason)],
                )),
            }
        },
        ShipCommand::Crew(query) => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let ecs = server.state.ecs();
            let navy = ecs.read_resource::<crate::navy::NavyManager>();
            match navy.state.crew_view_for(kingdom_id, query.as_deref()) {
                Ok(view) => {
                    let list = if view.crew.is_empty() {
                        "empty".to_string()
                    } else {
                        view.crew
                            .iter()
                            .map(|c| {
                                format!(
                                    "{} {} L{} xp {}/{} morale {:.0} wage {}c",
                                    c.name,
                                    c.role.id(),
                                    c.level,
                                    c.xp,
                                    c.xp_to_next(),
                                    c.morale,
                                    c.wage
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    Ok(Content::localized_with_args(
                        "command-ship-crew",
                        [
                            ("ship", view.ship_name),
                            ("list", list),
                            ("wages", view.wages_per_day.to_string()),
                            ("morale", format!("{:.0}", view.avg_morale)),
                            ("crew", format!("{}/{}", view.crew.len(), view.capacity)),
                        ],
                    ))
                }
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-crew_failed",
                    [("reason", reason)],
                )),
            }
        }
        ShipCommand::PayCrew(query) => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                let mut kingdoms = ecs.write_resource::<crate::kingdom::KingdomManager>();
                match kingdoms.kingdom_by_id_mut(kingdom_id) {
                    Some(realm) => navy.state.pay_crew_for_player(
                        kingdom_id,
                        query.as_deref(),
                        &mut realm.treasury,
                        Some(actor),
                    ),
                    None => Err("Your kingdom was not found.".to_string()),
                }
            };
            match result {
                Ok(paid) => Ok(Content::localized_with_args(
                    "command-ship-paid",
                    [
                        ("ship", paid.ship_name),
                        ("paid", paid.paid.to_string()),
                        ("crew", paid.crew.to_string()),
                        ("morale", format!("{:.0}", paid.avg_morale)),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-pay_failed",
                    [("reason", reason)],
                )),
            }
        }
        ShipCommand::Break(query) => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let mut seed = day
                .wrapping_mul(6364136223846793005)
                .wrapping_add(actor.as_u128() as u64)
                | 1;
            let ecs = server.state.ecs();
            let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
            match navy.state.contribute_break_blockade(
                kingdom_id,
                actor,
                query.as_deref(),
                &mut seed,
            ) {
                Ok(result) => Ok(Content::localized_with_args(
                    "command-ship-break",
                    [
                        ("progress", format!("{:.0}", result.progress)),
                        ("threshold", format!("{:.0}", result.threshold)),
                        ("status", if result.broken { "broken" } else { "pressing" }.to_string()),
                        ("contributors", result.contributors.to_string()),
                        ("message", result.message),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-break_failed",
                    [("reason", reason)],
                )),
            }
        }
        ShipCommand::HireNavy(query) => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                let mut kingdoms = ecs.write_resource::<crate::kingdom::KingdomManager>();
                match kingdoms.kingdom_by_id_mut(kingdom_id) {
                    Some(realm) => navy.state.hire_npc_navy_to_break(
                        kingdom_id,
                        actor,
                        query.as_deref(),
                        &mut realm.treasury,
                    ),
                    None => Err("Your kingdom was not found.".to_string()),
                }
            };
            match result {
                Ok(hired) => Ok(Content::localized_with_args(
                    "command-ship-navy_hired",
                    [
                        ("ticks", hired.ticks_remaining.to_string()),
                        ("blockade", hired.blockade_id.to_string()),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-navy_failed",
                    [("reason", reason)],
                )),
            }
        }
        ShipCommand::Flagship => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let ecs = server.state.ecs();
            let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
            match navy.state.mark_pirate_flagship_for(actor, kingdom_id) {
                Ok(message) => Ok(Content::localized_with_args(
                    "command-ship-flagship",
                    [("message", message)],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-flagship_failed",
                    [("reason", reason)],
                )),
            }
        }
        ShipCommand::King => {
            let Some(kingdom_id) = ship_kingdom_id(server, actor) else {
                return Ok(Content::localized("command-ship-no_kingdom"));
            };
            let mut seed = day
                .wrapping_mul(6364136223846793005)
                .wrapping_add(actor.as_u128() as u64)
                | 1;
            let ecs = server.state.ecs();
            let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
            match navy
                .state
                .fight_pirate_king_fleet(actor, kingdom_id, &mut seed)
            {
                Ok(battle) => Ok(Content::localized_with_args(
                    "command-ship-king",
                    [
                        ("status", if battle.won { "won" } else { "lost" }.to_string()),
                        ("ships", battle.attacker_ships.to_string()),
                        ("enemy", battle.defender_ships.to_string()),
                        ("flagship", battle.flagship),
                        ("art", battle.flagship_art),
                        ("power", format!("{:.0}/{:.0}", battle.player_power, battle.king_power)),
                        ("reward", battle.reward.len().to_string()),
                        ("step", battle.quest_step.id().to_string()),
                        ("message", battle.message),
                    ],
                )),
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-king_failed",
                    [("reason", reason)],
                )),
            }
        }
        ShipCommand::Hoard => {
            let has_chart = player_has_item(server, target, common::navy::TREASURE_CHART_ITEM);
            let result = {
                let ecs = server.state.ecs();
                let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                navy.open_hoard(has_chart)
            };
            match result {
                Ok((loot, _)) => {
                    {
                        let ecs = server.state.ecs();
                        let mut navy = ecs.write_resource::<crate::navy::NavyManager>();
                        navy.state.mark_hoard_claimed(actor);
                    }
                    take_player_item(server, target, common::navy::TREASURE_CHART_ITEM);
                    Ok(Content::localized_with_args(
                        "command-ship-hoard",
                        [("count", loot.len().to_string())],
                    ))
                }
                Err(reason) => Ok(Content::localized_with_args(
                    "command-ship-hoard_failed",
                    [("reason", reason)],
                )),
            }
        },
    }
}

fn give_player_item(server: &mut Server, target: EcsEntity, item_id: &str) -> bool {
    let Ok(mut item) = Item::new_from_asset(item_id) else {
        return false;
    };
    let _ = item.set_amount(1);
    let pushed = server
        .state
        .ecs()
        .write_storage::<Inventory>()
        .get_mut(target)
        .is_some_and(|mut inventory| inventory.push(item).is_ok());
    if pushed {
        let mut buffers = server
            .state
            .ecs_mut()
            .write_storage::<comp::InventoryUpdateBuffer>();
        if let Some(buffer) = buffers.get_mut(target) {
            buffer.push(comp::InventoryUpdateEvent::Given);
        }
    }
    pushed
}

fn navy_rank_content(
    navy: &crate::navy::NavyManager,
    kingdom: &common::kingdom::Kingdom,
    actor: Uuid,
) -> Content {
    let status = navy.state.rank_status(actor, Some(kingdom.id));
    let next = match status.next_rank {
        Some(next) => format!(
            "Next rank: {}. Needs: {}. Reward: {}.",
            next.title(),
            status.next_progress.clone().unwrap_or_default(),
            status.next_reward.clone().unwrap_or_default()
        ),
        None => "No next rank. You are at the top.".to_string(),
    };
    let fleet = navy.state.kingdom_fleet_size(kingdom.id);
    Content::localized_with_args(
        "command-rank-info",
        [
            ("rank", Content::localized(status.rank.name_key())),
            ("title", Content::Plain(status.title)),
            ("service", Content::Plain(status.service_points.to_string())),
            ("built", Content::Plain(status.ships_built.to_string())),
            ("fleet", Content::Plain(fleet.to_string())),
            ("max", Content::Plain(common::navy::MAX_FLEET_SHIPS.to_string())),
            ("kingdom", Content::Plain(kingdom.name.clone())),
            ("pay", Content::Plain(status.daily_pay.to_string())),
            ("next", Content::Plain(next)),
        ],
    )
}

fn ship_kingdom_id(server: &Server, actor: Uuid) -> Option<Uuid> {
    server
        .state
        .ecs()
        .read_resource::<crate::kingdom::KingdomManager>()
        .kingdom_of(actor)
        .map(|kingdom| kingdom.id)
}

fn cargo_short_name(item: &str) -> &str {
    item.rsplit('.').next().unwrap_or(item)
}

fn player_has_item(server: &Server, target: EcsEntity, item_id: &str) -> bool {
    server
        .state
        .ecs()
        .read_storage::<Inventory>()
        .get(target)
        .is_some_and(|inventory| {
            inventory.slots().flatten().any(|item| {
                item.item_definition_id().itemdef_id() == Some(item_id)
            })
        })
}

fn take_player_item(server: &mut Server, target: EcsEntity, item_id: &str) -> bool {
    let ecs = server.state.ecs();
    let ability_map = ecs.read_resource::<AbilityMap>();
    let msm = ecs.read_resource::<MaterialStatManifest>();
    let mut inventories = ecs.write_storage::<Inventory>();
    let Some(mut inventory) = inventories.get_mut(target) else {
        return false;
    };
    let slot = inventory.slots_with_id().find_map(|(slot, item)| {
        (item.as_ref()?.item_definition_id().itemdef_id() == Some(item_id)).then_some(slot)
    });
    let Some(slot) = slot else {
        return false;
    };
    inventory
        .take_amount(slot, NonZeroU32::new(1).unwrap(), &ability_map, &msm)
        .is_some()
}

fn ship_kind_name(kind: common::navy::ShipKind) -> &'static str {
    match kind {
        common::navy::ShipKind::Sloop => "Sloop",
        common::navy::ShipKind::TradeCog => "Trade Cog",
        common::navy::ShipKind::Warship => "Warship",
    }
}

fn handle_rank(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    no_sudo(client, target)?;
    can_send_message(target, server)?;
    if !args.is_empty() {
        return Err(Content::localized("command-rank-usage"));
    }
    let actor = navy_actor(server, target)?;
    let ecs = server.state.ecs();
    let navy = ecs.read_resource::<crate::navy::NavyManager>();
    let kingdoms = ecs.read_resource::<crate::kingdom::KingdomManager>();
    let Some(kingdom) = kingdoms.kingdom_of(actor) else {
        return Err(Content::localized("command-ship-no_kingdom"));
    };
    let content = navy_rank_content(&navy, kingdom, actor);
    let _ = kingdom;
    drop(kingdoms);
    drop(navy);
    send_kingdom_info(server, target, content);
    Ok(())
}

fn handle_spawn_ship(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let (body_name, tethered, angle) = parse_cmd_args!(args, String, bool, f32);
    let mut pos = position(server, target, "target")?;
    pos.0.z += 5.0;
    const DESTINATION_RADIUS: f32 = 2000.0;
    let angle = angle.map(|a| a * std::f32::consts::PI / 180.0);
    let dir = angle.map(|a| Vec3::new(a.cos(), a.sin(), 0.0));
    let destination = dir.map(|dir| pos.0 + dir * DESTINATION_RADIUS + Vec3::new(0.0, 0.0, 200.0));
    let ship = if let Some(body_name) = body_name {
        *comp::ship::ALL_SHIPS
            .iter()
            .find(|body| format!("{body:?}") == body_name)
            .ok_or_else(|| Content::Plain(format!("No such airship '{body_name}'.")))?
    } else {
        comp::ship::Body::random_airship_with(&mut rng())
    };
    let ori = comp::Ori::from(common::util::Dir::new(dir.unwrap_or(Vec3::unit_y())));
    let mut builder = server
        .state
        .create_ship(pos, ori, ship, |ship| ship.make_collider());

    if let Some(pos) = destination {
        let agent = comp::Agent::from_body(&comp::Body::Ship(ship))
            .with_destination(pos)
            .with_altitude_pid_controller(PidControllers::<16>::new_multi_pid_controllers(
                FlightMode::FlyThrough,
                pos,
            ));
        builder = builder.with(agent);
    }

    let new_entity = builder.build();

    if tethered == Some(true) {
        let tether_leader = server
            .state
            .read_component_cloned::<Is<Rider>>(target)
            .map(|is_rider| is_rider.mount)
            .or_else(|| {
                server
                    .state
                    .read_component_cloned::<Is<VolumeRider>>(target)
                    .and_then(|is_volume_rider| {
                        if let Volume::Entity(uid) = is_volume_rider.pos.kind {
                            Some(uid)
                        } else {
                            None
                        }
                    })
            })
            .or_else(|| server.state.ecs().uid_from_entity(target));
        let tether_follower = server.state.ecs().uid_from_entity(new_entity);

        if let (Some(leader), Some(follower)) = (tether_leader, tether_follower) {
            let tether_length = tether_leader
                .and_then(|uid| server.state.ecs().entity_from_uid(uid))
                .and_then(|e| server.state.read_component_cloned::<comp::Body>(e))
                .map(|b| b.dimensions().y * 1.5 + 1.0)
                .unwrap_or(6.0);
            server
                .state
                .link(Tethered {
                    leader,
                    follower,
                    tether_length,
                })
                .map_err(|_| Content::Plain("Failed to tether entities".to_string()))?;
        } else {
            return Err(Content::Plain("Tether members don't have Uids.".into()));
        }
    }

    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain("Spawned a ship".to_string()),
        ),
    );
    Ok(())
}

fn handle_make_volume(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    use comp::body::ship::figuredata::VoxelCollider;

    //let () = parse_cmd_args!(args);
    let pos = position(server, target, "target")?;
    let ship = comp::ship::Body::Volume;
    let sz = parse_cmd_args!(args, u32).unwrap_or(15);
    if !(1..=127).contains(&sz) {
        return Err(Content::localized("command-volume-size-incorrect"));
    };
    let sz = Vec3::broadcast(sz);
    let collider = {
        let terrain = server.state().terrain();
        comp::Collider::Volume(Arc::new(VoxelCollider::from_fn(sz, |rpos| {
            terrain
                .get(pos.0.map(|e| e.floor() as i32) + rpos - sz.map(|e| e as i32) / 2)
                .ok()
                .copied()
                .unwrap_or_else(Block::empty)
        })))
    };
    server
        .state
        .create_ship(
            comp::Pos(pos.0 + Vec3::unit_z() * (50.0 + sz.z as f32 / 2.0)),
            comp::Ori::default(),
            ship,
            move |_| collider,
        )
        .build();

    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized("command-volume-created"),
        ),
    );
    Ok(())
}

fn handle_spawn_campfire(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let pos = position(server, target, "target")?;
    server
        .state
        .ecs()
        .read_resource::<EventBus<CreateSpecialEntityEvent>>()
        .emit_now(CreateSpecialEntityEvent {
            pos: pos.0,
            entity: SpecialEntity::Waypoint,
        });

    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized("command-spawned-campfire"),
        ),
    );
    Ok(())
}

#[cfg(feature = "persistent_world")]
fn handle_clear_persisted_terrain(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let Some(radius) = parse_cmd_args!(args, i32) else {
        return Err(action.help_content());
    };
    // Clamp the radius to prevent accidentally passing too large radiuses
    let radius = radius.clamp(0, 64);

    let pos = position(server, target, "target")?;
    let chunk_key = server.state.terrain().pos_key(pos.0.as_());

    let mut terrain_persistence2 = server
        .state
        .ecs()
        .try_fetch_mut::<crate::terrain_persistence::TerrainPersistence>();
    if let Some(ref mut terrain_persistence) = terrain_persistence2 {
        let chunks = Spiral2d::with_radius(radius)
            .map(|offset| chunk_key + offset)
            .collect::<Vec<_>>();
        terrain_persistence.clear_chunks(&chunks);

        drop(terrain_persistence2);
        reload_chunks_inner(server, pos.0, Some(radius), false);

        Ok(())
    } else {
        Err(Content::localized(
            "command-experimental-terrain-persistence-disabled",
        ))
    }
}

#[cfg(not(feature = "persistent_world"))]
fn handle_clear_persisted_terrain(
    _server: &mut Server,
    _client: EcsEntity,
    _target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    Err(Content::localized(
        "command-server-no-experimental-terrain-persistence",
    ))
}

#[cfg(feature = "persistent_world")]
fn handle_rollback_edits(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let (Some(player_name), Some(area_name), Some(minutes)) =
        parse_cmd_args!(args, String, String, u32)
    else {
        return Err(action.help_content());
    };
    if minutes == 0 {
        return Err(action.help_content());
    }
    let online_target = find_alias(server.state.ecs(), &player_name, true).ok();
    let bb_id = area(server, &area_name, "build")?;
    let region = {
        let build_areas = server
            .state
            .ecs()
            .read_resource::<AreasContainer<BuildArea>>();
        *build_areas.areas().get(bb_id).ok_or_else(|| {
            Content::localized_with_args("command-area-not-found", [("area", area_name.clone())])
        })?
    };
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let since_ms = now_ms.saturating_sub(u64::from(minutes).saturating_mul(60_000));
    let (actor, target_online) = if let Some((_target_entity, target_uuid)) = online_target {
        (format!("player:{target_uuid}"), true)
    } else {
        let mut terrain_persistence = server
            .state
            .ecs()
            .try_fetch_mut::<crate::terrain_persistence::TerrainPersistence>();
        let Some(terrain_persistence) = terrain_persistence.as_mut() else {
            return Err(Content::localized(
                "command-experimental-terrain-persistence-disabled",
            ));
        };
        let Some(actor) = terrain_persistence.resolve_player_actor(&player_name) else {
            return Err(Content::localized_with_args(
                "command-player-not-found",
                [("player", player_name.clone())],
            ));
        };
        (actor, false)
    };
    let admin_actor = format!(
        "admin:{}",
        uuid(server, client, "client")
            .map_or_else(|_| "console".to_owned(), |uuid| uuid.to_string())
    );
    let preview = {
        let mut terrain_persistence = server
            .state
            .ecs()
            .try_fetch_mut::<crate::terrain_persistence::TerrainPersistence>();
        let Some(terrain_persistence) = terrain_persistence.as_mut() else {
            return Err(Content::localized(
                "command-experimental-terrain-persistence-disabled",
            ));
        };
        terrain_persistence.preview_rollback(Some(&actor), Some(region), since_ms)
    };
    // Online targets also confirm every candidate cell against live terrain so
    // a later change that is not in the journal becomes a conflict instead of
    // being overwritten. Offline targets use the journal's latest per-cell
    // state only.
    let live_blocks = if target_online {
        let terrain = server
            .state
            .ecs()
            .read_resource::<common::terrain::TerrainGrid>();
        Some(
            preview
                .mutations
                .iter()
                .filter_map(|mutation| {
                    terrain
                        .get(mutation.pos)
                        .ok()
                        .map(|block| (mutation.pos, *block))
                })
                .collect::<HashMap<_, _>>(),
        )
    } else {
        None
    };
    let result = {
        let mut terrain_persistence = server
            .state
            .ecs()
            .try_fetch_mut::<crate::terrain_persistence::TerrainPersistence>();
        let Some(terrain_persistence) = terrain_persistence.as_mut() else {
            return Err(Content::localized(
                "command-experimental-terrain-persistence-disabled",
            ));
        };
        terrain_persistence
            .apply_rollback(&preview, &admin_actor, live_blocks.as_ref())
            .map_err(|error| {
                Content::localized_with_args(
                    "command-rollback-edits-failed",
                    [("error", error.to_string())],
                )
            })?
    };
    let matched = (result
        .mutations
        .iter()
        .map(|mutation| mutation.pos)
        .collect::<HashSet<_>>()
        .len()
        + result.conflicts) as u64;
    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized_with_args(
                "command-rollback-edits-preview",
                [
                    ("matched", matched),
                    ("conflicts", result.conflicts as u64),
                    ("unavailable", preview.unavailable as u64),
                ],
            ),
        ),
    );
    if result.reverted == 0 {
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::localized_with_args(
                    "command-rollback-edits-none",
                    [("player", player_name), ("area", area_name)],
                ),
            ),
        );
    } else {
        for mutation in &result.mutations {
            server.state.set_block(mutation.pos, mutation.after);
        }
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::localized_with_args(
                    "command-rollback-edits-applied",
                    [
                        (
                            "reverted",
                            LocalizationArg::from(result.reverted as u64),
                        ),
                        ("player", LocalizationArg::from(player_name)),
                        ("area", LocalizationArg::from(area_name)),
                    ],
                ),
            ),
        );
    }
    Ok(())
}

#[cfg(not(feature = "persistent_world"))]
fn handle_rollback_edits(
    _server: &mut Server,
    _client: EcsEntity,
    _target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    Err(Content::localized(
        "command-server-no-experimental-terrain-persistence",
    ))
}

fn handle_safezone(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let range = parse_cmd_args!(args, f32);
    let pos = position(server, target, "target")?;
    server.state.create_safezone(range, pos).build();

    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized("command-spawned-safezone"),
        ),
    );
    Ok(())
}

fn handle_permit_build(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(area_name) = parse_cmd_args!(args, String) {
        let bb_id = area(server, &area_name, "build")?;
        let mut can_build = server.state.ecs().write_storage::<comp::CanBuild>();
        let entry = can_build
            .entry(target)
            .map_err(|_| Content::Plain("Cannot find target entity!".to_string()))?;
        let mut comp_can_build = entry.or_insert(comp::CanBuild {
            enabled: false,
            build_areas: HashSet::new(),
        });
        comp_can_build.build_areas.insert(bb_id);
        drop(can_build);
        if client != target {
            server.notify_client(
                target,
                ServerGeneral::server_msg(
                    ChatType::CommandInfo,
                    Content::localized_with_args("command-permit-build-given", [(
                        "area",
                        area_name.clone(),
                    )]),
                ),
            );
        }
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::localized_with_args("command-permit-build-granted", [("area", area_name)]),
            ),
        );
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_revoke_build(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(area_name) = parse_cmd_args!(args, String) {
        let bb_id = area(server, &area_name, "build")?;
        let mut can_build = server.state.ecs_mut().write_storage::<comp::CanBuild>();
        if let Some(mut comp_can_build) = can_build.get_mut(target) {
            comp_can_build.build_areas.retain(|&x| x != bb_id);
            drop(can_build);
            if client != target {
                server.notify_client(
                    target,
                    ServerGeneral::server_msg(
                        ChatType::CommandInfo,
                        Content::localized_with_args("command-revoke-build-recv", [(
                            "area",
                            area_name.clone(),
                        )]),
                    ),
                );
            }
            server.notify_client(
                client,
                ServerGeneral::server_msg(
                    ChatType::CommandInfo,
                    Content::localized_with_args("command-revoke-build", [("area", area_name)]),
                ),
            );
            Ok(())
        } else {
            Err(Content::localized("command-no-buid-perms"))
        }
    } else {
        Err(action.help_content())
    }
}

fn handle_revoke_build_all(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let ecs = server.state.ecs();

    ecs.write_storage::<comp::CanBuild>().remove(target);
    if client != target {
        server.notify_client(
            target,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::localized("command-revoke-build-all"),
            ),
        );
    }
    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized("command-revoked-all-build"),
        ),
    );
    Ok(())
}

fn handle_players(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let ecs = server.state.ecs();

    let entity_tuples = (
        &ecs.entities(),
        &ecs.read_storage::<comp::Player>(),
        &ecs.read_storage::<comp::Stats>(),
    );

    // Contruct list of every player currently online
    let mut player_list = String::new();
    for (_, player, stat) in entity_tuples.join() {
        player_list.push_str(&format!(
            "[{}]{}\n",
            player.alias,
            stat.name.as_plain().unwrap_or("<?>")
        ));
    }

    // Show all players currently online
    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized_with_args("players-list-header", [
                (
                    "count",
                    LocalizationArg::from(entity_tuples.join().count() as u64),
                ),
                ("player_list", LocalizationArg::from(player_list)),
            ]),
        ),
    );

    Ok(())
}

fn handle_spawn_portal(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let pos = position(server, target, "target")?;

    if let (Some(x), Some(y), Some(z), requires_no_aggro, buildup_time) =
        parse_cmd_args!(args, f32, f32, f32, bool, f64)
    {
        let requires_no_aggro = requires_no_aggro.unwrap_or(false);
        let buildup_time = Secs(buildup_time.unwrap_or(7.));
        server
            .state
            .create_teleporter(pos, PortalData {
                target: Vec3::new(x, y, z),
                buildup_time,
                requires_no_aggro,
            })
            .build();

        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::Plain("Spawned portal".to_string()),
            ),
        );
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_build(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(mut can_build) = server
        .state
        .ecs()
        .write_storage::<comp::CanBuild>()
        .get_mut(target)
    {
        can_build.enabled ^= true;

        let msg = Content::localized(if can_build.enabled {
            "command-set-build-mode-on-persistent"
        } else {
            "command-set-build-mode-off"
        });

        let chat_msg = ServerGeneral::server_msg(ChatType::CommandInfo, msg);
        if client != target {
            server.notify_client(target, chat_msg.clone());
        }
        server.notify_client(client, chat_msg);
        Ok(())
    } else {
        Err(Content::Plain(
            "You do not have permission to build.".into(),
        ))
    }
}

fn get_areas_mut<'l>(kind: &str, state: &'l mut State) -> CmdResult<&'l mut Areas> {
    Ok(match AreaKind::from_str(kind).ok() {
        Some(AreaKind::Build) => state
            .mut_resource::<AreasContainer<BuildArea>>()
            .deref_mut(),
        Some(AreaKind::NoDurability) => state
            .mut_resource::<AreasContainer<NoDurabilityArea>>()
            .deref_mut(),
        Some(AreaKind::BattleModeChange) => state
            .mut_resource::<AreasContainer<BattleModeChangeArea>>()
            .deref_mut(),
        None => Err(Content::Plain(format!("Invalid area type '{kind}'")))?,
    })
}

fn handle_area_add(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (
        Some(area_name),
        Some(kind),
        Some(xlo),
        Some(xhi),
        Some(ylo),
        Some(yhi),
        Some(zlo),
        Some(zhi),
    ) = parse_cmd_args!(args, String, String, i32, i32, i32, i32, i32, i32)
    {
        let special_areas = get_areas_mut(&kind, &mut server.state)?;
        let msg = ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain(format!("Created {kind} zone {}", area_name)),
        );
        special_areas
            .insert(area_name, Aabb {
                min: Vec3::new(xlo, ylo, zlo),
                max: Vec3::new(xhi, yhi, zhi),
            })
            .map_err(|area_name| {
                Content::Plain(format!("{kind} zone {} already exists!", area_name))
            })?;
        server.notify_client(client, msg);
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_area_list(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let format_areas = |areas: &Areas, kind: &str| {
        areas
            .area_metas()
            .iter()
            .fold(format!("{kind} areas:"), |acc, (area_name, bb_id)| {
                if let Some(aabb) = areas.areas().get(*bb_id) {
                    format!("{}\n{}: {} to {} ()", acc, area_name, aabb.min, aabb.max,)
                } else {
                    acc
                }
            })
    };
    let build_message = format_areas(
        server.state.mut_resource::<AreasContainer<BuildArea>>(),
        "Build",
    );
    let no_dura_message = format_areas(
        server
            .state
            .mut_resource::<AreasContainer<NoDurabilityArea>>(),
        "Durability free",
    );

    let msg = ServerGeneral::server_msg(
        ChatType::CommandInfo,
        Content::Plain([build_message, no_dura_message].join("\n")),
    );

    server.notify_client(client, msg);
    Ok(())
}

fn handle_area_remove(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(area_name), Some(kind)) = parse_cmd_args!(args, String, String) {
        let areas = get_areas_mut(&kind, &mut server.state)?;

        areas.remove(&area_name).map_err(|err| match err {
            SpecialAreaError::Reserved => Content::Plain(format!(
                "Special area is reserved and cannot be removed: {}",
                area_name
            )),
            SpecialAreaError::NotFound => {
                Content::Plain(format!("No such build area {}", area_name))
            },
        })?;
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::Plain(format!("Removed {kind} zone {area_name}")),
            ),
        );
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn parse_alignment(owner: Uid, alignment: &str) -> CmdResult<Alignment> {
    match alignment {
        "wild" => Ok(Alignment::Wild),
        "enemy" => Ok(Alignment::Enemy),
        "npc" => Ok(Alignment::Npc),
        "pet" => Ok(comp::Alignment::Owned(owner)),
        _ => Err(Content::localized_with_args("command-invalid-alignment", [
            ("alignment", alignment),
        ])),
    }
}

fn handle_kill_npcs(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let (radius, options) = parse_cmd_args!(args, f32, String);
    let kill_pets = if let Some(kill_option) = options {
        kill_option.contains("--also-pets")
    } else {
        false
    };

    let position = radius
        .map(|_| position(server, target, "target"))
        .transpose()?;

    let to_kill = {
        let ecs = server.state.ecs();
        let entities = ecs.entities();
        let positions = ecs.write_storage::<comp::Pos>();
        let healths = ecs.write_storage::<comp::Health>();
        let players = ecs.read_storage::<comp::Player>();
        let alignments = ecs.read_storage::<Alignment>();
        let rtsim_actors = ecs.read_storage::<common::rtsim::ActorId>();
        let mut rtsim = ecs.write_resource::<crate::rtsim::RtSim>();
        let spatial_grid;

        let mut iter_a;
        let mut iter_b;

        let iter: &mut dyn Iterator<
            Item = (
                EcsEntity,
                &comp::Health,
                (),
                Option<&comp::Alignment>,
                &comp::Pos,
            ),
        > = if let (Some(radius), Some(position)) = (radius, position) {
            spatial_grid = ecs.read_resource::<CachedSpatialGrid>();
            iter_a = spatial_grid
                .0
                .in_circle_aabr(position.0.xy(), radius)
                .filter_map(|entity| {
                    (
                        &entities,
                        &healths,
                        !&players,
                        alignments.maybe(),
                        &positions,
                    )
                        .lend_join()
                        .get(entity, &entities)
                })
                .filter(move |(_, _, _, _, pos)| {
                    pos.0.distance_squared(position.0) <= radius.powi(2)
                });

            &mut iter_a as _
        } else {
            iter_b = (
                &entities,
                &healths,
                !&players,
                alignments.maybe(),
                &positions,
            )
                .join();

            &mut iter_b as _
        };

        iter.filter_map(|(entity, _health, (), alignment, pos)| {
            let should_kill = kill_pets
                || if let Some(Alignment::Owned(owned)) = alignment {
                    ecs.entity_from_uid(*owned)
                        .is_none_or(|owner| !players.contains(owner))
                } else {
                    true
                };

            if should_kill {
                if let Some(actor) = rtsim_actors.get(entity).copied() {
                    rtsim.hook_rtsim_actor_death(
                        &ecs.read_resource::<Arc<world::World>>(),
                        ecs.read_resource::<world::IndexOwned>().as_index_ref(),
                        actor,
                        Some(pos.0),
                        None,
                    );
                }
                Some(entity)
            } else {
                None
            }
        })
        .collect::<Vec<_>>()
    };
    let count = to_kill.len();
    for entity in to_kill {
        // Directly remove entities instead of modifying health to avoid loot drops.
        if let Err(e) = server.state.delete_entity_recorded(entity) {
            error!(?e, ?entity, "Failed to delete entity");
        }
    }
    let text = if count > 0 {
        format!("Destroyed {} NPCs.", count)
    } else {
        "No NPCs on server.".to_string()
    };

    server.notify_client(
        client,
        ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(text)),
    );

    Ok(())
}

enum KitEntry {
    Spec(KitSpec),
    Item(Item),
}

impl From<KitSpec> for KitEntry {
    fn from(spec: KitSpec) -> Self { Self::Spec(spec) }
}

fn handle_kit(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    use common::cmd::KitManifest;

    let notify = |server: &mut Server, kit_name: &str| {
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::Plain(format!("Gave kit: {}", kit_name)),
            ),
        );
    };
    let name = parse_cmd_args!(args, String).ok_or_else(|| action.help_content())?;

    match name.as_str() {
        "all" => {
            // This can't fail, we have tests
            let items = all_items_expect();
            let total = items.len();

            let res = push_kit(
                items.into_iter().map(|item| (KitEntry::Item(item), 1)),
                total,
                server,
                target,
            );
            if res.is_ok() {
                notify(server, "all");
            }
            res
        },
        kit_name => {
            let kits = KitManifest::load(KIT_MANIFEST_PATH)
                .map(|kits| kits.read())
                .map_err(|_| {
                    Content::Plain(format!(
                        "Could not load manifest file {}",
                        KIT_MANIFEST_PATH
                    ))
                })?;

            let kit = kits
                .0
                .get(kit_name)
                .ok_or(Content::Plain(format!("Kit '{}' not found", kit_name)))?;

            let res = push_kit(
                kit.iter()
                    .map(|(item_id, quantity)| (item_id.clone().into(), *quantity)),
                kit.len(),
                server,
                target,
            );
            if res.is_ok() {
                notify(server, kit_name);
            }
            res
        },
    }
}

fn push_kit<I>(kit: I, count: usize, server: &mut Server, target: EcsEntity) -> CmdResult<()>
where
    I: Iterator<Item = (KitEntry, u32)>,
{
    if let (Some(mut target_inventory), mut inv_update_buffers) = (
        server
            .state()
            .ecs()
            .write_storage::<Inventory>()
            .get_mut(target),
        server
            .state
            .ecs()
            .write_storage::<comp::InventoryUpdateBuffer>(),
    ) {
        // TODO: implement atomic `insert_all_or_nothing` on Inventory
        if target_inventory.free_slots() < count {
            return Err(Content::localized("command-kit-not-enough-slots"));
        }

        for (item_id, quantity) in kit {
            push_item(item_id, quantity, server, &mut |item| {
                let res = target_inventory.push(item);
                if let Some(buf) = inv_update_buffers.get_mut(target) {
                    buf.push(comp::InventoryUpdateEvent::Debug);
                }

                res
            })?;
        }

        Ok(())
    } else {
        Err(Content::localized("command-kit-inventory-unavailable"))
    }
}

fn push_item(
    item_id: KitEntry,
    quantity: u32,
    server: &Server,
    push: &mut dyn FnMut(Item) -> Result<(), (Item, Option<NonZeroU32>)>,
) -> CmdResult<()> {
    let items = match item_id {
        KitEntry::Spec(KitSpec::Item(item_id)) => vec![
            Item::new_from_asset(&item_id)
                .map_err(|_| Content::Plain(format!("Unknown item: {:#?}", item_id)))?,
        ],
        KitEntry::Spec(KitSpec::ModularWeaponSet {
            tool,
            material,
            hands,
        }) => comp::item::modular::generate_weapons(tool, material, hands)
            .map_err(|err| Content::Plain(format!("{:#?}", err)))?,
        KitEntry::Spec(KitSpec::ModularWeaponRandom {
            tool,
            material,
            hands,
        }) => {
            let mut rng = rand::rng();
            vec![
                comp::item::modular::random_weapon(tool, material, hands, &mut rng)
                    .map_err(|err| Content::Plain(format!("{:#?}", err)))?,
            ]
        },
        KitEntry::Item(item) => vec![item],
    };

    let mut res = Ok(());
    for mut item in items {
        // Either push stack or push one by one.
        if item.is_stackable() {
            // FIXME: in theory, this can fail,
            // but we don't have stack sizes yet.
            let _ = item.set_amount(quantity);
            res = push(item);
        } else {
            let ability_map = server.state.ecs().read_resource::<AbilityMap>();
            let msm = server.state.ecs().read_resource::<MaterialStatManifest>();

            for _ in 0..quantity {
                res = push(item.duplicate(&ability_map, &msm));

                if res.is_err() {
                    break;
                }
            }
        }

        // I think it's possible to pick-up item during this loop
        // and fail into case where you had space but now you don't?
        if res.is_err() {
            return Err(Content::localized("command-inventory-cant-fit-item"));
        }
    }

    Ok(())
}

fn handle_object(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let obj_type = parse_cmd_args!(args, String);

    let pos = position(server, target, "target")?;
    let ori = server
        .state
        .ecs()
        .read_storage::<comp::Ori>()
        .get(target)
        .copied()
        .ok_or_else(|| Content::Plain("Cannot get orientation for target".to_string()))?;
    /*let builder = server.state
    .create_object(pos, ori, obj_type)
    .with(ori);*/
    let obj_str_res = obj_type.as_deref();
    if let Some(obj_type) = comp::object::ALL_OBJECTS
        .iter()
        .find(|o| Some(o.to_string()) == obj_str_res)
    {
        server
            .state
            .create_object(pos, *obj_type)
            .with(
                comp::Ori::from_unnormalized_vec(
                    // converts player orientation into a 90° rotation for the object by using
                    // the axis with the highest value
                    {
                        let look_dir = ori.look_dir();
                        look_dir.map(|e| {
                            if e.abs() == look_dir.map(|e| e.abs()).reduce_partial_max() {
                                e
                            } else {
                                0.0
                            }
                        })
                    },
                )
                .unwrap_or_default(),
            )
            .build();
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::Plain(format!(
                    "Spawned: {}",
                    obj_str_res.unwrap_or("<Unknown object>")
                )),
            ),
        );
        Ok(())
    } else {
        Err(Content::Plain("Object not found!".into()))
    }
}

fn handle_outcome(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let mut i = 0;

    macro_rules! arg {
        () => {
            args.get(i).map(|r| {
                i += 1;
                r
            })
        };
        ($err:expr) => {
            arg!().ok_or_else(|| Content::Key(($err).to_string()))
        };
    }

    let target_pos = server
        .state
        .read_component_copied::<comp::Pos>(target)
        .unwrap_or(comp::Pos(Vec3::zero()));
    let target_uid = server
        .state
        .read_component_copied::<Uid>(target)
        .expect("All entities should have uids");

    macro_rules! vec_arg {
        () => {{
            let old_i = i;
            let pos = arg!().and_then(|arg| {
                let x = arg.parse().ok()?;
                let y = arg!()?.parse().ok()?;
                let z = arg!()?.parse().ok()?;

                Some(Vec3::new(x, y, z))
            });

            #[allow(unused_assignments)]
            if let Some(pos) = pos {
                pos
            } else {
                i = old_i;
                Vec3::default()
            }
        }};
    }

    macro_rules! pos_arg {
        () => {{
            let old_i = i;
            let pos = arg!().and_then(|arg| {
                let x = arg.parse().ok()?;
                let y = arg!()?.parse().ok()?;
                let z = arg!()?.parse().ok()?;

                Some(Vec3::new(x, y, z))
            });

            #[allow(unused_assignments)]
            if let Some(pos) = pos {
                pos
            } else {
                i = old_i;
                target_pos.0.as_()
            }
        }};
    }

    macro_rules! parse {
        ($err:expr, $expr:expr) => {
            arg!()
                .and_then($expr)
                .ok_or_else(|| Content::Key(($err).to_string()))
        };
        ($err:expr) => {
            parse!($err, |arg| arg.parse().ok())
        };
    }

    macro_rules! body_arg {
        () => {{ parse!("command-outcome-expected_body_arg").map(|npc::NpcBody(_, mut body)| body()) }};
    }

    macro_rules! uid_arg {
        () => {{
            parse!("command-outcome-expected_entity_arg").and_then(|entity| {
                let entity = get_entity_target(entity, server)?;
                Ok(server
                    .state()
                    .read_component_copied::<Uid>(entity)
                    .expect("All entities have uids"))
            })
        }};
    }

    macro_rules! parse_or_default {
        ($default:expr, @$expr:expr) => {{
            let old_i = i;
            let f = arg!().and_then($expr);

            #[allow(unused_assignments)]
            if let Some(f) = f {
                f
            } else {
                i = old_i;
                $default
            }
        }};
        (@$expr:expr) => {{ parse_or_default!(Default::default(), @$expr) }};
        ($default:expr) => {{ parse_or_default!($default, @|arg| arg.parse().ok()) }};
        () => {
            parse_or_default!(Default::default())
        };
    }

    let mut rng = rand::rng();

    let outcome = arg!("command-outcome-variant_expected")?;

    let outcome = match outcome.as_str() {
        "Explosion" => Outcome::Explosion {
            pos: pos_arg!(),
            power: parse_or_default!(1.0),
            radius: parse_or_default!(1.0),
            is_attack: parse_or_default!(),
            reagent: parse_or_default!(@|arg| comp::item::Reagent::from_str(arg).ok().map(Some)),
        },
        "Lightning" => Outcome::Lightning { pos: pos_arg!() },
        "ProjectileShot" => Outcome::ProjectileShot {
            pos: pos_arg!(),
            body: body_arg!()?,
            vel: vec_arg!(),
        },
        "ProjectileHit" => Outcome::ProjectileHit {
            pos: pos_arg!(),
            body: body_arg!()?,
            vel: vec_arg!(),
            source: uid_arg!().ok(),
            target: uid_arg!().ok(),
        },
        "Beam" => Outcome::Beam {
            pos: pos_arg!(),
            specifier: parse!("command-outcome-expected_frontent_specifier", |arg| {
                comp::beam::FrontendSpecifier::from_str(arg).ok()
            })?,
        },
        "ExpChange" => Outcome::ExpChange {
            uid: uid_arg!().unwrap_or(target_uid),
            exp: parse!("command-outcome-expected_integer")?,
            xp_pools: {
                let mut hashset = HashSet::new();
                while let Some(arg) = arg!() {
                    hashset.insert(ron::from_str(arg).map_err(|_| {
                        Content::Key("command-outcome-expected_skill_group_kind".to_string())
                    })?);
                }
                hashset
            },
        },
        "SkillPointGain" => Outcome::SkillPointGain {
            uid: uid_arg!().unwrap_or(target_uid),
            skill_tree: arg!("command-outcome-expected_skill_group_kind").and_then(|arg| {
                ron::from_str(arg).map_err(|_| {
                    Content::Key("command-outcome-expected_skill_group_kind".to_string())
                })
            })?,
            total_points: parse!("Expected an integer amount of points")?,
        },
        "ComboChange" => Outcome::ComboChange {
            uid: uid_arg!().unwrap_or(target_uid),
            combo: parse!("command-outcome-expected_integer")?,
        },
        "BreakBlock" => Outcome::BreakBlock {
            pos: pos_arg!(),
            color: Some(Rgb::from(vec_arg!())),
            tool: None,
        },
        "SummonedCreature" => Outcome::SummonedCreature {
            pos: pos_arg!(),
            body: body_arg!()?,
        },
        "HealthChange" => Outcome::HealthChange {
            pos: pos_arg!(),
            info: common::outcome::HealthChangeInfo {
                amount: parse_or_default!(),
                precise: parse_or_default!(),
                target: uid_arg!().unwrap_or(target_uid),
                by: uid_arg!().map(common::combat::DamageContributor::Solo).ok(),
                cause: None,
                instance: rng.random(),
            },
        },
        "Death" => Outcome::Death { pos: pos_arg!() },
        "Block" => Outcome::Block {
            pos: pos_arg!(),
            parry: parse_or_default!(),
            uid: uid_arg!().unwrap_or(target_uid),
        },
        "PoiseChange" => Outcome::PoiseChange {
            pos: pos_arg!(),
            state: parse_or_default!(comp::PoiseState::Normal, @|arg| comp::PoiseState::from_str(arg).ok()),
        },
        "GroundSlam" => Outcome::GroundSlam { pos: pos_arg!() },
        "IceSpikes" => Outcome::IceSpikes { pos: pos_arg!() },
        "IceCrack" => Outcome::IceCrack { pos: pos_arg!() },
        "FlashFreeze" => Outcome::FlashFreeze { pos: pos_arg!() },
        "Steam" => Outcome::Steam { pos: pos_arg!() },
        "LaserBeam" => Outcome::LaserBeam { pos: pos_arg!() },
        "CyclopsCharge" => Outcome::CyclopsCharge { pos: pos_arg!() },
        "FlamethrowerCharge" => Outcome::FlamethrowerCharge { pos: pos_arg!() },
        "FuseCharge" => Outcome::FuseCharge { pos: pos_arg!() },
        "TerracottaStatueCharge" => Outcome::TerracottaStatueCharge { pos: pos_arg!() },
        "SurpriseEgg" => Outcome::SurpriseEgg { pos: pos_arg!() },
        "Utterance" => Outcome::Utterance {
            pos: pos_arg!(),
            body: body_arg!()?,
            kind: parse_or_default!(comp::UtteranceKind::Greeting, @|arg| comp::UtteranceKind::from_str(arg).ok()),
            art: None,
        },
        "Glider" => Outcome::Glider {
            pos: pos_arg!(),
            wielded: parse_or_default!(true),
        },
        "SpriteDelete" => Outcome::SpriteDelete {
            pos: pos_arg!(),
            sprite: parse!("command-outcome-expected_sprite_kind", |arg| {
                SpriteKind::try_from(arg.as_str()).ok()
            })?,
        },
        "SpriteUnlocked" => Outcome::SpriteUnlocked { pos: pos_arg!() },
        "FailedSpriteUnlock" => Outcome::FailedSpriteUnlock { pos: pos_arg!() },
        "Whoosh" => Outcome::Whoosh { pos: pos_arg!() },
        "Swoosh" => Outcome::Swoosh { pos: pos_arg!() },
        "Slash" => Outcome::Slash { pos: pos_arg!() },
        "FireShockwave" => Outcome::FireShockwave { pos: pos_arg!() },
        "FireLowShockwave" => Outcome::FireLowShockwave { pos: pos_arg!() },
        "GroundDig" => Outcome::GroundDig { pos: pos_arg!() },
        "PortalActivated" => Outcome::PortalActivated { pos: pos_arg!() },
        "TeleportedByPortal" => Outcome::TeleportedByPortal { pos: pos_arg!() },
        "FromTheAshes" => Outcome::FromTheAshes { pos: pos_arg!() },
        "ClayGolemDash" => Outcome::ClayGolemDash { pos: pos_arg!() },
        "Bleep" => Outcome::Bleep { pos: pos_arg!() },
        "Charge" => Outcome::Charge { pos: pos_arg!() },
        "HeadLost" => Outcome::HeadLost {
            uid: uid_arg!().unwrap_or(target_uid),
            head: parse_or_default!(),
        },
        "Splash" => Outcome::Splash {
            vel: vec_arg!(),
            pos: pos_arg!(),
            mass: parse_or_default!(1.0),
            kind: parse_or_default!(
                comp::fluid_dynamics::LiquidKind::Water,
                @|arg| comp::fluid_dynamics::LiquidKind::from_str(arg).ok()
            ),
        },
        _ => {
            return Err(Content::localized_with_args(
                "command-outcome-invalid_outcome",
                [("outcome", Content::Plain(outcome.to_string()))],
            ));
        },
    };

    server
        .state()
        .ecs()
        .read_resource::<EventBus<Outcome>>()
        .emit_now(outcome);

    Ok(())
}

fn handle_light(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let (opt_r, opt_g, opt_b, opt_x, opt_y, opt_z, opt_s) =
        parse_cmd_args!(args, f32, f32, f32, f32, f32, f32, f32);

    let mut light_emitter = LightEmitter {
        col: Rgb::zero(),
        strength: 0.0,
        flicker: 0.0,
        animated: false,
        dir: None,
    };
    let mut light_offset_opt = None;

    if let (Some(r), Some(g), Some(b)) = (opt_r, opt_g, opt_b) {
        if r < 0.0 || g < 0.0 || b < 0.0 {
            return Err(Content::Plain(
                "cr, cg and cb values mustn't be negative.".into(),
            ));
        }

        let r = r.clamp(0.0, 1.0);
        let g = g.clamp(0.0, 1.0);
        let b = b.clamp(0.0, 1.0);
        light_emitter.col = Rgb::new(r, g, b)
    };
    if let (Some(x), Some(y), Some(z)) = (opt_x, opt_y, opt_z) {
        light_offset_opt = Some(comp::LightAnimation {
            offset: Vec3::new(x, y, z),
            col: light_emitter.col,
            strength: 0.0,
            dir: None,
        })
    };
    if let Some(s) = opt_s {
        light_emitter.strength = s.max(0.0)
    };
    let pos = position(server, target, "target")?;
    let builder = server
        .state
        .ecs_mut()
        .create_entity_synced()
        .with(pos)
        // TODO: I don't think we intend to add this component to non-client entities?
        .with(comp::ForceUpdate::forced())
        .with(light_emitter);
    if let Some(light_offset) = light_offset_opt {
        builder.with(light_offset).build();
    } else {
        builder.build();
    }
    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain("Spawned object.".to_string()),
        ),
    );
    Ok(())
}

fn handle_lantern(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(s), r, g, b) = parse_cmd_args!(args, f32, f32, f32, f32) {
        if let Some(mut light) = server
            .state
            .ecs()
            .write_storage::<LightEmitter>()
            .get_mut(target)
        {
            light.strength = s.clamp(0.1, 10.0);
            if let (Some(r), Some(g), Some(b)) = (r, g, b) {
                light.col = (r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)).into();
                server.notify_client(
                    client,
                    ServerGeneral::server_msg(
                        ChatType::CommandInfo,
                        Content::localized("command-lantern-adjusted-strength-color"),
                    ),
                )
            } else {
                server.notify_client(
                    client,
                    ServerGeneral::server_msg(
                        ChatType::CommandInfo,
                        Content::localized("command-lantern-adjusted-strength"),
                    ),
                )
            }
            Ok(())
        } else {
            Err(Content::localized("command-lantern-unequiped"))
        }
    } else {
        Err(action.help_content())
    }
}

fn handle_explosion(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let power = parse_cmd_args!(args, f32).unwrap_or(8.0);

    const MIN_POWER: f32 = 0.0;
    const MAX_POWER: f32 = 512.0;

    if power > MAX_POWER {
        return Err(Content::localized_with_args(
            "command-explosion-power-too-high",
            [("power", MAX_POWER.to_string())],
        ));
    } else if power <= MIN_POWER {
        return Err(Content::localized_with_args(
            "command-explosion-power-too-low",
            [("power", MIN_POWER.to_string())],
        ));
    }

    let pos = position(server, target, "target")?;
    let owner = server
        .state
        .ecs()
        .read_storage::<Uid>()
        .get(target)
        .copied();
    server.state.emit_event_now(ExplosionEvent {
        pos: pos.0,
        explosion: Explosion {
            effects: vec![
                RadiusEffect::Entity(Effect::Damage(Damage {
                    kind: DamageKind::Energy,
                    value: 100.0 * power,
                })),
                RadiusEffect::TerrainDestruction(power, Rgb::black()),
            ],
            radius: 3.0 * power,
            reagent: None,
            min_falloff: 0.0,
        },
        owner,
    });
    Ok(())
}

fn handle_set_waypoint(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let pos = position(server, target, "target")?;
    let time = *server.state.mut_resource::<Time>();
    let location_name = server
        .world()
        .get_location_name(server.index.as_index_ref(), pos.0.xy().as_::<i32>());

    insert_or_replace_component(
        server,
        target,
        comp::Waypoint::temp_new(pos.0, time),
        "target",
    )?;
    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized("command-set-waypoint-result"),
        ),
    );

    if let Some(location_name) = location_name {
        #[expect(deprecated, reason = "i18n location name")]
        let location_name = Content::legacy(location_name);
        server.notify_client(
            target,
            ServerGeneral::Notification(Notification::WaypointSaved { location_name }),
        );
    } else {
        error!(
            "Failed to get location name for waypoint. Client was not notified of new waypoint."
        );
    }

    Ok(())
}

fn handle_spawn_wiring(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let mut pos = position(server, target, "target")?;
    pos.0.x += 3.0;

    let mut outputs1 = HashMap::new();
    outputs1.insert("button".to_string(), OutputFormula::OnCollide {
        value: 1.0,
    });

    // Create the first element of the circuit.
    // This is a coin body. This element does not have any inputs or actions.
    // Instead there is one output. When there is a collision with this element the
    // value of 1.0 will be sent as an input with the "button" label. Any
    // element with an `Input` for the name "button" can use this value as an
    // input. The threshold does not matter as there are no effects for this
    // element.
    let builder1 = server
        .state
        .create_wiring(pos, comp::object::Body::Pebble, WiringElement {
            inputs: HashMap::new(),
            outputs: outputs1,
            actions: Vec::new(),
        })
        .with(comp::Density(100_f32));
    let ent1 = builder1.build();

    pos.0.x += 3.0;
    // The second element has no elements in the `inputs` field to start with. When
    // the circuit runs, the input as specified by the `Input` OutputFormula is
    // added to the inputs. The next tick the effect(s) are applied based on the
    // input value.
    let builder2 = server
        .state
        .create_wiring(pos, comp::object::Body::Pebble, WiringElement {
            inputs: HashMap::new(),
            outputs: HashMap::new(),
            actions: vec![WiringAction {
                formula: OutputFormula::Input {
                    name: String::from("button"),
                },
                threshold: 0.0,
                effects: vec![WiringActionEffect::SetLight {
                    r: OutputFormula::Input {
                        name: String::from("button"),
                    },
                    g: OutputFormula::Input {
                        name: String::from("button"),
                    },
                    b: OutputFormula::Input {
                        name: String::from("button"),
                    },
                }],
            }],
        })
        .with(comp::Density(100_f32));
    let ent2 = builder2.build();

    pos.0.x += 3.0;
    let builder3 = server
        .state
        .create_wiring(pos, comp::object::Body::TrainingDummy, WiringElement {
            inputs: HashMap::new(),
            outputs: HashMap::new(),
            actions: Vec::new(),
        })
        .with(comp::Density(comp::object::Body::TrainingDummy.density().0))
        .with(Circuit::new(vec![Wire {
            input: WireNode::new(ent1, "button".to_string()),
            output: WireNode::new(ent2, "button".to_string()),
        }]));
    builder3.build();

    server.notify_client(
        client,
        ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain("Wire".to_string())),
    );
    Ok(())
}

fn handle_adminify(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(alias), desired_role) = parse_cmd_args!(args, String, String) {
        let desired_role = if let Some(mut desired_role) = desired_role {
            desired_role.make_ascii_lowercase();
            Some(match &*desired_role {
                "admin" => AdminRole::Admin,
                "moderator" => AdminRole::Moderator,
                _ => {
                    return Err(action.help_content());
                },
            })
        } else {
            None
        };
        let (player, player_uuid) = find_alias(server.state.ecs(), &alias, true)?;
        let client_uuid = uuid(server, client, "client")?;
        let uid = uid(server, player, "player")?;

        // Your permanent role, not your temporary role, is what's used to determine
        // what temporary roles you can grant.
        let client_real_role = real_role(server, client_uuid, "client")?;

        // This appears to prevent de-mod / de-admin for mods / admins with access to
        // this command, but it does not in the case where the target is
        // temporary, because `verify_above_role` always values permanent roles
        // above temporary ones.
        verify_above_role(
            server,
            (client, client_uuid),
            (player, player_uuid),
            Content::localized("command-adminify-reassign-to-above"),
        )?;

        // Ensure that it's not possible to assign someone a higher role than your own
        // (i.e. even if mods had the ability to create temporary mods, they
        // wouldn't be able to create temporary admins).
        //
        // Also note that we perform no more permissions checks after this point based
        // on the assignee's temporary role--even if the player's temporary role
        // is higher than the client's, we still allow the role to be reduced to
        // the selected role, as long as they would have permission to assign it
        // in the first place.  This is consistent with our
        // policy on bans--banning or lengthening a ban (decreasing player permissions)
        // can be done even after an unban or ban shortening (increasing player
        // permissions) by someone with a higher role than the person doing the
        // ban.  So if we change how bans work, we should change how things work
        // here, too, for consistency.
        if desired_role > Some(client_real_role) {
            return Err(Content::localized(
                "command-adminify-assign-higher-than-own",
            ));
        }

        let mut admin_storage = server.state.ecs().write_storage::<comp::Admin>();
        let entry = admin_storage
            .entry(player)
            .map_err(|_| Content::localized("command-adminify-cannot-find-player"))?;
        match (entry, desired_role) {
            (StorageEntry::Vacant(_), None) => {
                return Err(Content::localized("command-adminify-already-has-no-role"));
            },
            (StorageEntry::Occupied(o), None) => {
                let old_role = o.remove().0;
                server.notify_client(
                    client,
                    ServerGeneral::server_msg(
                        ChatType::CommandInfo,
                        Content::localized_with_args("command-adminify-removed-role", [
                            ("player", alias),
                            ("role", format!("{:?}", old_role)),
                        ]),
                    ),
                );
            },
            (entry, Some(desired_role)) => {
                let key = match entry
                    .replace(comp::Admin(desired_role))
                    .map(|old_admin| old_admin.0.cmp(&desired_role))
                {
                    Some(Ordering::Equal) => {
                        return Err(Content::localized("command-adminify-already-has-role"));
                    },
                    Some(Ordering::Greater) => "command-adminify-role-downgraded",
                    Some(Ordering::Less) | None => "command-adminify-role-upgraded",
                };
                server.notify_client(
                    client,
                    ServerGeneral::server_msg(
                        ChatType::CommandInfo,
                        Content::localized_with_args(key, [
                            ("player", alias),
                            ("role", format!("{:?}", desired_role)),
                        ]),
                    ),
                );
            },
        };

        // Notify the client that its role has been updated
        server.notify_client(player, ServerGeneral::SetPlayerRole(desired_role));

        if server
            .state
            .ecs()
            .read_storage::<Client>()
            .get(player)
            .is_some_and(|client| client.client_type.emit_login_events())
        {
            // Update player list so the player shows up as moderator in client chat.
            //
            // NOTE: We deliberately choose not to differentiate between moderators and
            // administrators in the player list.
            let is_moderator = desired_role.is_some();
            let msg =
                ServerGeneral::PlayerListUpdate(PlayerListUpdate::Moderator(uid, is_moderator));
            server.state.notify_players(msg);
        }
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_tell(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    no_sudo(client, target)?;
    can_send_message(target, server)?;

    if let (Some(alias), message_opt) = parse_cmd_args!(args, String, ..Vec<String>) {
        let ecs = server.state.ecs();
        let player = find_alias(ecs, &alias, false)?.0;

        if player == target {
            return Err(Content::localized("command-tell-to-yourself"));
        }
        let target_uid = uid(server, target, "target")?;
        let player_uid = uid(server, player, "player")?;
        let mode = comp::ChatMode::Tell(player_uid);
        insert_or_replace_component(server, target, mode.clone(), "target")?;
        if !message_opt.is_empty() {
            let msg = Content::Plain(message_opt.join(" "));
            server
                .state
                .send_chat(mode.to_msg(target_uid, msg, None)?, false);
        };
        server.notify_client(target, ServerGeneral::ChatMode(mode));
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_faction(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    no_sudo(client, target)?;
    can_send_message(target, server)?;

    let factions = server.state.ecs().read_storage();
    if let Some(comp::Faction(faction)) = factions.get(target) {
        let mode = comp::ChatMode::Faction(faction.to_string());
        drop(factions);
        insert_or_replace_component(server, target, mode.clone(), "target")?;
        let msg = args.join(" ");
        if !msg.is_empty()
            && let Some(uid) = server.state.ecs().read_storage().get(target)
        {
            server
                .state
                .send_chat(mode.to_msg(*uid, Content::Plain(msg), None)?, false);
        }
        server.notify_client(target, ServerGeneral::ChatMode(mode));
        Ok(())
    } else {
        Err(Content::localized("command-faction-join"))
    }
}

fn send_kingdom_info(server: &Server, entity: EcsEntity, content: Content) {
    server.notify_client(
        entity,
        ServerGeneral::server_msg(ChatType::CommandInfo, content),
    );
}

fn broadcast_kingdoms(server: &Server) {
    let ecs = server.state.ecs();
    let kingdoms = ecs.read_resource::<crate::kingdom::KingdomManager>();
    let players = ecs.read_storage::<comp::Player>();
    let clients = ecs.read_storage::<Client>();
    crate::kingdom::broadcast_kingdom_views(&kingdoms, &players, &clients);
}

fn handle_kingdom(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    no_sudo(client, target)?;
    can_send_message(target, server)?;
    let (uuid, alias) = {
        let players = server.state.ecs().read_storage::<comp::Player>();
        let player = players
            .get(target)
            .ok_or_else(|| Content::localized("command-kingdom-error-no_kingdom"))?;
        (player.uuid(), player.alias.clone())
    };
    let sub = args.first().map(String::as_str).unwrap_or("info");
    match sub {
        "info" => {
            let kingdoms = server.state.ecs().read_resource::<crate::kingdom::KingdomManager>();
            let view = kingdoms.view_for(uuid).ok_or_else(|| {
                Content::localized("command-kingdom-error-no_kingdom")
            })?;
            let members = 1 + view.members.len();
            let capital = view
                .capital
                .map(|pos| format!("{}, {}, {}", pos.x, pos.y, pos.z))
                .unwrap_or_else(|| "none".to_string());
            let info = Content::localized_with_args(
                "command-kingdom-info",
                [
                    ("name", view.name.clone()),
                    ("level", view.level.to_string()),
                    ("treasury", view.treasury.to_string()),
                    ("members", members.to_string()),
                    ("size", view.claim.side_length().to_string()),
                    ("farms", view.farm_count.to_string()),
                    ("max_farms", view.max_farms.to_string()),
                    ("villagers", view.villagers.to_string()),
                    ("max_villagers", view.max_villagers.to_string()),
                    ("capital", capital),
                    ("barracks", if view.barracks.is_some() { "yes" } else { "no" }.to_string()),
                    ("storehouse", if view.storehouse_upgrade.is_some() { "yes" } else { "no" }.to_string()),
                    ("units", view.units.len().to_string()),
                    ("max_units", view.max_units.to_string()),
                    ("upkeep", view.upkeep.to_string()),
                ],
            );
            drop(kingdoms);
            send_kingdom_info(server, target, info);
            send_kingdom_info(server, target, Content::localized("command-kingdom-hint"));
            Ok(())
        },
        "invite" => {
            let target_alias = args
                .get(1)
                .ok_or_else(|| Content::localized("command-kingdom-usage-invite"))?;
            let (target_entity, target_uuid) = find_alias(server.state.ecs(), target_alias, false)?;
            let target_alias = server
                .state
                .ecs()
                .read_storage::<comp::Player>()
                .get(target_entity)
                .map(|player| player.alias.clone())
                .unwrap_or_else(|| target_alias.clone());
            let kingdom_name = {
                let mut kingdoms =
                    server.state.ecs_mut().write_resource::<crate::kingdom::KingdomManager>();
                kingdoms
                    .invite_player(uuid, target_uuid, target_alias.clone())
                    .map_err(crate::kingdom::claim_error_message)?
            };
            send_kingdom_info(
                server,
                target_entity,
                Content::localized_with_args(
                    "command-kingdom-invite-received",
                    [
                        ("kingdom", kingdom_name.clone()),
                        ("player", alias.clone()),
                    ],
                ),
            );
            send_kingdom_info(
                server,
                target,
                Content::localized_with_args(
                    "command-kingdom-invite-sent",
                    [("player", target_alias), ("kingdom", kingdom_name)],
                ),
            );
            Ok(())
        },
        "accept" => {
            let kingdom_name = {
                let mut kingdoms =
                    server.state.ecs_mut().write_resource::<crate::kingdom::KingdomManager>();
                let kingdom_id = kingdoms
                    .accept_invite(uuid, &alias)
                    .map_err(crate::kingdom::claim_error_message)?;
                kingdoms
                    .kingdom_by_id(kingdom_id)
                    .map(|kingdom| kingdom.name.clone())
                    .unwrap_or_default()
            };
            send_kingdom_info(
                server,
                target,
                Content::localized_with_args(
                    "command-kingdom-accepted",
                    [("kingdom", kingdom_name)],
                ),
            );
            broadcast_kingdoms(server);
            Ok(())
        },
        "decline" => {
            let kingdom_name = {
                let mut kingdoms =
                    server.state.ecs_mut().write_resource::<crate::kingdom::KingdomManager>();
                let pending = kingdoms.pending_invite_for(uuid);
                kingdoms.decline_invite(uuid);
                let Some((name, _)) = pending else {
                    return Err(Content::localized("command-kingdom-error-no_invite"));
                };
                name
            };
            send_kingdom_info(
                server,
                target,
                Content::localized_with_args(
                    "command-kingdom-declined",
                    [("kingdom", kingdom_name)],
                ),
            );
            Ok(())
        },
        "officer" | "demote" => {
            let target_alias = args
                .get(1)
                .ok_or_else(|| Content::localized("command-kingdom-usage-officer"))?;
            let (_, target_uuid) = find_alias(server.state.ecs(), target_alias, false)?;
            let promote = sub == "officer";
            {
                let mut kingdoms =
                    server.state.ecs_mut().write_resource::<crate::kingdom::KingdomManager>();
                let result = if promote {
                    kingdoms.promote_officer(uuid, target_uuid)
                } else {
                    kingdoms.demote_officer(uuid, target_uuid)
                };
                result.map_err(crate::kingdom::claim_error_message)?;
            }
            send_kingdom_info(
                server,
                target,
                Content::localized_with_args(
                    if promote {
                        "command-kingdom-promoted"
                    } else {
                        "command-kingdom-demoted"
                    },
                    [("player", target_alias.clone())],
                ),
            );
            broadcast_kingdoms(server);
            Ok(())
        },
        "rename" => {
            let name = args[1..].join(" ");
            let new_name = {
                let mut kingdoms =
                    server.state.ecs_mut().write_resource::<crate::kingdom::KingdomManager>();
                kingdoms
                    .rename_kingdom(uuid, &name)
                    .map_err(crate::kingdom::claim_error_message)?
            };
            send_kingdom_info(
                server,
                target,
                Content::localized_with_args("command-kingdom-renamed", [("name", new_name)]),
            );
            broadcast_kingdoms(server);
            Ok(())
        },
        "resize" => {
            let half: i32 = args
                .get(1)
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| Content::localized("command-kingdom-usage-resize"))?;
            let half = {
                let mut kingdoms =
                    server.state.ecs_mut().write_resource::<crate::kingdom::KingdomManager>();
                kingdoms
                    .resize_claim(uuid, half)
                    .map_err(crate::kingdom::claim_error_message)?
            };
            let size = half.saturating_mul(2).saturating_add(1);
            send_kingdom_info(
                server,
                target,
                Content::localized_with_args(
                    "command-kingdom-resized",
                    [("half", half.to_string()), ("size", size.to_string())],
                ),
            );
            broadcast_kingdoms(server);
            Ok(())
        },
        "recruit" => {
            server.state.emit_event_now(common::event::KingdomActionEvent {
                entity: target,
                action: common::kingdom::KingdomAction::RecruitVillager,
            });
            Ok(())
        },
        "unit" => {
            let kind = args
                .get(1)
                .and_then(|id| common::kingdom::UnitKind::from_id(id))
                .ok_or_else(|| Content::localized("command-kingdom-usage-unit"))?;
            server.state.emit_event_now(common::event::KingdomActionEvent {
                entity: target,
                action: common::kingdom::KingdomAction::RecruitUnit(kind),
            });
            Ok(())
        },
        "leave" => {
            let name = {
                let mut kingdoms =
                    server.state.ecs_mut().write_resource::<crate::kingdom::KingdomManager>();
                kingdoms
                    .leave_kingdom(uuid)
                    .map_err(crate::kingdom::claim_error_message)?
            };
            send_kingdom_info(
                server,
                target,
                Content::localized_with_args("command-kingdom-left", [("kingdom", name)]),
            );
            broadcast_kingdoms(server);
            Ok(())
        },
        "host" => {
            let realm = args
                .get(1)
                .ok_or_else(|| Content::localized("command-kingdom-usage-host"))?
                .clone();
            server.state.emit_event_now(common::event::KingdomActionEvent {
                entity: target,
                action: common::kingdom::KingdomAction::RaiseWarHost(realm),
            });
            Ok(())
        }
        "realms" => {
            let ecs = server.state.ecs();
            let kingdoms = ecs.read_resource::<crate::kingdom::KingdomManager>();
            let mut lines = Vec::new();
            for realm in common::bosses::REALMS.iter() {
                let coming_soon = !common::realm_portals::realm_has_content(realm.id);
                let line = if let Some(control) = kingdoms.realm_wars().control(realm.id) {
                    let defender = control
                        .defender_host_id
                        .and_then(|id| kingdoms.realm_wars().host(id));
                    Content::localized("command-kingdom-realm-line-owned")
                        .with_arg("realm", realm.name.to_string())
                        .with_arg("owner", control.owner_name.clone())
                        .with_arg("tax", u64::from(control.tribute.tax_percent))
                        .with_arg("coins", control.tribute.coins_per_day)
                        .with_arg("goods", control.tribute.goods_per_day)
                        .with_arg("item", control.tribute.goods_item.clone())
                        .with_arg(
                            "captain",
                            defender
                                .map(|host| host.captain.clone())
                                .unwrap_or_default(),
                        )
                        .with_arg(
                            "troops",
                            u64::from(defender.map(|host| host.troops).unwrap_or(0)),
                        )
                } else if coming_soon {
                    Content::localized("command-kingdom-realm-line-coming_soon")
                        .with_arg("realm", realm.name.to_string())
                } else {
                    Content::localized("command-kingdom-realm-line-free")
                        .with_arg("realm", realm.name.to_string())
                        .with_arg("id", realm.id.to_string())
                };
                lines.push(line);
            }
            let host_lines: Vec<Content> = kingdoms
                .war_host_views()
                .into_iter()
                .filter(|host| host.phase != common::kingdom::WarHostPhase::Defeated)
                .map(|host| {
                    Content::localized("command-kingdom-host-line")
                        .with_arg("kingdom", host.kingdom_name)
                        .with_arg("captain", host.captain)
                        .with_arg("realm", host.realm_name)
                        .with_arg("troops", u64::from(host.troops))
                        .with_arg("phase", Content::localized(host.phase_key))
                })
                .collect();
            drop(kingdoms);
            for line in lines {
                send_kingdom_info(server, target, line);
            }
            for line in host_lines {
                send_kingdom_info(server, target, line);
            }
            Ok(())
        }
        _ => Err(Content::localized("command-kingdom-hint")),
    }
}

fn handle_group(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    no_sudo(client, target)?;
    can_send_message(target, server)?;

    let groups = server.state.ecs().read_storage::<comp::Group>();
    if let Some(group) = groups.get(target).copied() {
        let mode = comp::ChatMode::Group;
        drop(groups);
        insert_or_replace_component(server, target, mode.clone(), "target")?;
        let msg = args.join(" ");
        if !msg.is_empty()
            && let Some(uid) = server.state.ecs().read_storage().get(target)
        {
            server
                .state
                .send_chat(mode.to_msg(*uid, Content::Plain(msg), Some(group))?, false);
        }
        server.notify_client(target, ServerGeneral::ChatMode(mode));
        Ok(())
    } else {
        Err(Content::localized("command-group-join"))
    }
}

fn handle_group_invite(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    // Very hypothetical case: Prevent an admin from running /group_invite using
    // /sudo on a moderator who is currently in silent spectator.
    can_send_message(target, server)?;

    if let Some(target_alias) = parse_cmd_args!(args, String) {
        let target_player = find_alias(server.state.ecs(), &target_alias, false)?.0;
        let uid = uid(server, target_player, "player")?;

        server
            .state
            .emit_event_now(InitiateInviteEvent(target, uid, InviteKind::Group));

        if client != target {
            server.notify_client(
                target,
                ServerGeneral::server_msg(
                    ChatType::CommandInfo,
                    Content::localized_with_args("command-group_invite-invited-to-your-group", [(
                        "player",
                        target_alias.to_owned(),
                    )]),
                ),
            );
        }

        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::localized_with_args("command-group_invite-invited-to-group", [(
                    "player",
                    target_alias.to_owned(),
                )]),
            ),
        );
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_group_kick(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    // Checking if leader is already done in group_manip
    if let Some(target_alias) = parse_cmd_args!(args, String) {
        let target_player = find_alias(server.state.ecs(), &target_alias, false)?.0;
        let uid = uid(server, target_player, "player")?;

        server
            .state
            .emit_event_now(GroupManipEvent(target, comp::GroupManip::Kick(uid)));
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_group_leave(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    server
        .state
        .emit_event_now(GroupManipEvent(target, comp::GroupManip::Leave));
    Ok(())
}

fn handle_group_promote(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    // Checking if leader is already done in group_manip
    if let Some(target_alias) = parse_cmd_args!(args, String) {
        let target_player = find_alias(server.state.ecs(), &target_alias, false)?.0;
        let uid = uid(server, target_player, "player")?;

        server
            .state
            .emit_event_now(GroupManipEvent(target, comp::GroupManip::AssignLeader(uid)));
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_reset_recipes(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(mut inventory) = server
        .state
        .ecs()
        .write_storage::<comp::Inventory>()
        .get_mut(target)
    {
        inventory.reset_recipes();
        server.notify_client(target, ServerGeneral::UpdateRecipes);
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_region(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    no_sudo(client, target)?;
    can_send_message(target, server)?;

    let mode = comp::ChatMode::Region;
    insert_or_replace_component(server, target, mode.clone(), "target")?;
    let msg = args.join(" ");
    if !msg.is_empty()
        && let Some(uid) = server.state.ecs().read_storage().get(target)
    {
        server
            .state
            .send_chat(mode.to_msg(*uid, Content::Plain(msg), None)?, false);
    }
    server.notify_client(target, ServerGeneral::ChatMode(mode));
    Ok(())
}

fn handle_say(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    no_sudo(client, target)?;
    can_send_message(target, server)?;

    let mode = comp::ChatMode::Say;
    insert_or_replace_component(server, target, mode.clone(), "target")?;
    let msg = args.join(" ");
    if !msg.is_empty()
        && let Some(uid) = server.state.ecs().read_storage().get(target)
    {
        server
            .state
            .send_chat(mode.to_msg(*uid, Content::Plain(msg), None)?, false);
    }
    server.notify_client(target, ServerGeneral::ChatMode(mode));
    Ok(())
}

fn handle_world(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    no_sudo(client, target)?;
    can_send_message(target, server)?;

    let mode = comp::ChatMode::World;
    insert_or_replace_component(server, target, mode.clone(), "target")?;
    let msg = args.join(" ");
    if !msg.is_empty()
        && let Some(uid) = server.state.ecs().read_storage().get(target)
    {
        server
            .state
            .send_chat(mode.to_msg(*uid, Content::Plain(msg), None)?, false);
    }
    server.notify_client(target, ServerGeneral::ChatMode(mode));
    Ok(())
}

fn handle_join_faction(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    no_sudo(client, target)?;
    let emit_join_message = server
        .state
        .ecs()
        .read_storage::<Client>()
        .get(target)
        .is_some_and(|client| client.client_type.emit_login_events());

    let players = server.state.ecs().read_storage::<comp::Player>();
    if let Some(alias) = players.get(target).map(|player| player.alias.clone()) {
        drop(players);
        let (faction_leave, mode) = if let Some(faction) = parse_cmd_args!(args, String) {
            let mode = comp::ChatMode::Faction(faction.clone());
            insert_or_replace_component(server, target, mode.clone(), "target")?;
            let faction_join = server
                .state
                .ecs()
                .write_storage()
                .insert(target, comp::Faction(faction.clone()))
                .ok()
                .flatten()
                .map(|f| f.0);

            if emit_join_message {
                server.state.send_chat(
                    // TODO: Localise
                    ChatType::FactionMeta(faction.clone())
                        .into_plain_msg(format!("[{}] joined faction ({})", alias, faction)),
                    false,
                );
            }
            (faction_join, mode)
        } else {
            let mode = comp::ChatMode::default();
            insert_or_replace_component(server, target, mode.clone(), "target")?;
            let faction_leave = server
                .state
                .ecs()
                .write_storage()
                .remove(target)
                .map(|comp::Faction(f)| f);
            (faction_leave, mode)
        };
        if let Some(faction) = faction_leave
            && emit_join_message
        {
            server.state.send_chat(
                // TODO: Localise
                ChatType::FactionMeta(faction.clone())
                    .into_plain_msg(format!("[{}] left faction ({})", alias, faction)),
                false,
            );
        }
        server.notify_client(target, ServerGeneral::ChatMode(mode));
        Ok(())
    } else {
        Err(Content::Plain("Could not find your player alias".into()))
    }
}

fn handle_death_effect(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let mut args = args.into_iter();

    let Some(effect_str) = args.next() else {
        return Err(action.help_content());
    };

    let effect = match effect_str.as_str() {
        "transform" => {
            let entity_config = args.next().ok_or(action.help_content())?;

            // We don't actually use this loaded config for anything, this is just a check
            // to ensure loading succeeds later on.
            if Ron::<EntityConfig>::load(&entity_config).is_err() {
                return Err(Content::localized_with_args(
                    "command-entity-load-failed",
                    [("config", entity_config)],
                ));
            }

            let effect = combat::CombatEffect::Transform {
                entity_spec: entity_config,
                allow_players: true,
            };
            combat::StatEffect::new(combat::StatEffectTarget::Target, effect)
        },
        unknown_effect => {
            return Err(Content::localized_with_args(
                "command-death_effect-unknown",
                [("effect", unknown_effect)],
            ));
        },
    };

    let mut death_effects = server.state.ecs().write_storage::<combat::DeathEffects>();

    if let Some(death_effects) = death_effects.get_mut(target) {
        death_effects.0.push(effect);
    } else {
        death_effects
            .insert(target, combat::DeathEffects(vec![effect]))
            .unwrap();
    }

    Ok(())
}

#[cfg(not(feature = "worldgen"))]
fn handle_debug_column(
    _server: &mut Server,
    _client: EcsEntity,
    _target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    Err(Content::Plain(
        "Unsupported without worldgen enabled".into(),
    ))
}

#[cfg(feature = "worldgen")]
fn handle_debug_column(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let sim = server.world.sim();
    let calendar = (*server.state.ecs().read_resource::<Calendar>()).clone();
    let sampler = server.world.sample_columns();
    let wpos = if let (Some(x), Some(y)) = parse_cmd_args!(args, i32, i32) {
        Vec2::new(x, y)
    } else {
        let pos = position(server, target, "target")?;
        // FIXME: Deal with overflow, if needed.
        pos.0.xy().map(|x| x as i32)
    };
    let msg_generator = |calendar| {
        let alt = sim.get_interpolated(wpos, |chunk| chunk.alt)?;
        let basement = sim.get_interpolated(wpos, |chunk| chunk.basement)?;
        let water_alt = sim.get_interpolated(wpos, |chunk| chunk.water_alt)?;
        let chaos = sim.get_interpolated(wpos, |chunk| chunk.chaos)?;
        let temp = sim.get_interpolated(wpos, |chunk| chunk.temp)?;
        let humidity = sim.get_interpolated(wpos, |chunk| chunk.humidity)?;
        let rockiness = sim.get_interpolated(wpos, |chunk| chunk.rockiness)?;
        let tree_density = sim.get_interpolated(wpos, |chunk| chunk.tree_density)?;
        let spawn_rate = sim.get_interpolated(wpos, |chunk| chunk.spawn_rate)?;
        let chunk_pos = wpos.wpos_to_cpos();
        let chunk = sim.get(chunk_pos)?;
        let col = sampler.get((wpos, server.index.as_index_ref(), Some(calendar)))?;
        let gradient = sim.get_gradient_approx(chunk_pos)?;
        let downhill = chunk.downhill;
        let river = &chunk.river;
        let flux = chunk.flux;
        let path = chunk.path;
        let cliff_height = chunk.cliff_height;

        Some(format!(
            r#"wpos: {:?}
alt {:?} ({:?})
water_alt {:?} ({:?})
basement {:?}
river {:?}
gradient {:?}
downhill {:?}
chaos {:?}
flux {:?}
temp {:?}
humidity {:?}
rockiness {:?}
tree_density {:?}
spawn_rate {:?}
path {:?}
cliff_height {:?} "#,
            wpos,
            alt,
            col.alt,
            water_alt,
            col.water_level,
            basement,
            river,
            gradient,
            downhill,
            chaos,
            flux,
            temp,
            humidity,
            rockiness,
            tree_density,
            spawn_rate,
            path,
            cliff_height,
        ))
    };
    if let Some(s) = msg_generator(&calendar) {
        server.notify_client(
            client,
            ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(s)),
        );
        Ok(())
    } else {
        Err(Content::Plain("Not a pre-generated chunk.".into()))
    }
}

#[cfg(not(feature = "worldgen"))]
fn handle_debug_ways(
    _server: &mut Server,
    _client: EcsEntity,
    _target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    Err(Content::Plain(
        "Unsupported without worldgen enabled".into(),
    ))
}

#[cfg(feature = "worldgen")]
fn handle_debug_ways(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let sim = server.world.sim();
    let wpos = if let (Some(x), Some(y)) = parse_cmd_args!(args, i32, i32) {
        Vec2::new(x, y)
    } else {
        let pos = position(server, target, "target")?;
        // FIXME: Deal with overflow, if needed.
        pos.0.xy().map(|x| x as i32)
    };
    let msg_generator = || {
        let chunk_pos = wpos.wpos_to_cpos();
        let mut ret = String::new();
        for delta in LOCALITY {
            let pos = chunk_pos + delta;
            let chunk = sim.get(pos)?;
            writeln!(ret, "{:?}: {:?}", pos, chunk.path).ok()?;
        }
        Some(ret)
    };
    if let Some(s) = msg_generator() {
        server.notify_client(
            client,
            ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(s)),
        );
        Ok(())
    } else {
        Err(Content::Plain("Not a pre-generated chunk.".into()))
    }
}

fn handle_disconnect_all_players(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let client_uuid = uuid(server, client, "client")?;
    // Make sure temporary mods/admins can't run this command.
    let _role = real_role(server, client_uuid, "role")?;

    if parse_cmd_args!(args, String).as_deref() != Some("confirm") {
        return Err(Content::localized("command-disconnectall-confirm"));
    }

    let ecs = server.state.ecs();
    let players = &ecs.read_storage::<comp::Player>();

    // TODO: This logging and verification of admin commands would be better moved
    // to a more generic method used for auditing -all- admin commands.

    let player_name = if let Some(player) = players.get(client) {
        &*player.alias
    } else {
        warn!(
            "Failed to get player name for admin who used /disconnect_all_players - ignoring \
             command."
        );
        return Err(Content::localized("command-you-dont-exist"));
    };

    info!(
        "Disconnecting all clients due to admin command from {}",
        player_name
    );
    server.disconnect_all_clients_requested = true;

    Ok(())
}

fn handle_class(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let Some(path) = args.first() else {
        return Err(action.help_content());
    };
    let Some(def) = common::class_path::path_def(path) else {
        return Err(Content::Plain(format!("Unknown class path '{path}'.")));
    };
    let mut class_paths = server
        .state
        .ecs_mut()
        .write_storage::<common::class_path::ClassPath>();
    let Some(mut class_path) = class_paths.get_mut(target) else {
        return Err(Content::Plain("Target has no class path.".into()));
    };
    *class_path = common::class_path::ClassPath::new(def.id.clone());
    let msg = Content::Plain(format!("Class path set to {}.", def.name));
    drop(class_paths);
    server.notify_client(
        target,
        ServerGeneral::server_msg(ChatType::CommandInfo, msg),
    );
    Ok(())
}

fn handle_class_point(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let amount = args
        .first()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(1);
    let mut class_paths = server
        .state
        .ecs_mut()
        .write_storage::<common::class_path::ClassPath>();
    let Some(mut class_path) = class_paths.get_mut(target) else {
        return Err(Content::Plain("Target has no class path.".into()));
    };
    class_path.points = class_path.points.saturating_add(amount);
    let points = class_path.points;
    let msg = Content::Plain(format!("Gave {amount} class points ({points} available)."));
    drop(class_paths);
    server.notify_client(
        target,
        ServerGeneral::server_msg(ChatType::CommandInfo, msg),
    );
    Ok(())
}

fn handle_skill_point(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(a_skill_tree), Some(sp), entity_target) =
        parse_cmd_args!(args, String, u16, EntityTarget)
    {
        let skill_tree = parse_skill_tree(&a_skill_tree)?;
        let player = entity_target
            .map(|entity_target| get_entity_target(entity_target, server))
            .unwrap_or(Ok(target))?;

        if let Some(mut skill_set) = server
            .state
            .ecs_mut()
            .write_storage::<comp::SkillSet>()
            .get_mut(player)
        {
            skill_set.add_skill_points(skill_tree, sp);
            Ok(())
        } else {
            Err(Content::Plain("Entity has no stats!".into()))
        }
    } else {
        Err(action.help_content())
    }
}


fn parse_skill_tree(skill_tree: &str) -> CmdResult<comp::skillset::SkillGroupKind> {
    use comp::{item::tool::ToolKind, skillset::SkillGroupKind};
    match skill_tree {
        "general" => Ok(SkillGroupKind::General),
        "sword" => Ok(SkillGroupKind::Weapon(ToolKind::Sword)),
        "axe" => Ok(SkillGroupKind::Weapon(ToolKind::Axe)),
        "hammer" => Ok(SkillGroupKind::Weapon(ToolKind::Hammer)),
        "bow" => Ok(SkillGroupKind::Weapon(ToolKind::Bow)),
        "staff" => Ok(SkillGroupKind::Weapon(ToolKind::Staff)),
        "sceptre" => Ok(SkillGroupKind::Weapon(ToolKind::Sceptre)),
        "mining" => Ok(SkillGroupKind::Weapon(ToolKind::Pick)),
        _ => Err(Content::localized_with_args(
            "command-invalid-skill-group",
            [("group", skill_tree)],
        )),
    }
}

pub fn reload_chunks_inner(
    server: &mut Server,
    pos: Vec3<f32>,
    radius: Option<i32>,
    only_sites: bool,
) -> usize {
    let mut removed = 0;

    if let Some(radius) = radius {
        let chunk_key = server.state.terrain().pos_key(pos.as_());

        for key_offset in Spiral2d::with_radius(radius) {
            let chunk_key = chunk_key + key_offset;
            #[cfg(feature = "worldgen")]
            if only_sites
                && server
                    .world
                    .sim()
                    .get(chunk_key)
                    .is_none_or(|c| c.sites.is_empty())
            {
                continue;
            }

            #[cfg(feature = "persistent_world")]
            server
                .state
                .ecs()
                .try_fetch_mut::<crate::terrain_persistence::TerrainPersistence>()
                .map(|mut terrain_persistence| terrain_persistence.unload_chunk(chunk_key));
            if server.state.remove_chunk(chunk_key) {
                removed += 1;
            }
        }
    } else if cfg!(feature = "worldgen") && only_sites {
        let removed_chunks = &mut server
            .state
            .ecs()
            .write_resource::<common_state::TerrainChanges>()
            .removed_chunks;
        server.state.terrain_mut().retain(|chunk_key| {
            #[cfg(feature = "worldgen")]
            if server
                .world
                .sim()
                .get(chunk_key)
                .is_none_or(|c| c.sites.is_empty())
            {
                return true;
            }

            #[cfg(feature = "persistent_world")]
            server
                .state
                .ecs()
                .try_fetch_mut::<crate::terrain_persistence::TerrainPersistence>()
                .map(|mut terrain_persistence| terrain_persistence.unload_chunk(chunk_key));

            removed_chunks.insert(chunk_key);
            removed += 1;

            false
        });
    } else {
        #[cfg(feature = "persistent_world")]
        server
            .state
            .ecs()
            .try_fetch_mut::<crate::terrain_persistence::TerrainPersistence>()
            .map(|mut terrain_persistence| terrain_persistence.unload_all());
        removed = server.state.clear_terrain();
    }

    removed
}

fn handle_reload_chunks(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let (radius, only_sites) = parse_cmd_args!(args, i32, bool);

    let pos = position(server, target, "target")?.0;
    let removed = reload_chunks_inner(
        server,
        pos,
        radius.map(|radius| radius.clamp(0, 64)),
        only_sites.unwrap_or(false),
    );

    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized_with_args("command-reloaded-chunks", [(
                "reloaded",
                removed.to_string(),
            )]),
        ),
    );

    Ok(())
}

fn handle_remove_lights(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let opt_radius = parse_cmd_args!(args, f32);
    let player_pos = position(server, target, "target")?;
    let mut to_delete = vec![];

    let ecs = server.state.ecs();
    for (entity, pos, _, _, _) in (
        &ecs.entities(),
        &ecs.read_storage::<comp::Pos>(),
        &ecs.read_storage::<LightEmitter>(),
        !&ecs.read_storage::<WaypointArea>(),
        !&ecs.read_storage::<comp::Player>(),
    )
        .join()
    {
        if opt_radius
            .map(|r| pos.0.distance(player_pos.0) < r)
            .unwrap_or(true)
        {
            to_delete.push(entity);
        }
    }

    let size = to_delete.len();

    for entity in to_delete {
        if let Err(e) = server.state.delete_entity_recorded(entity) {
            error!(?e, "Failed to delete light: {:?}", e);
        }
    }

    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::Plain(format!("Removed {} lights!", size)),
        ),
    );
    Ok(())
}

fn get_entity_target(entity_target: EntityTarget, server: &Server) -> CmdResult<EcsEntity> {
    match entity_target {
        EntityTarget::Player(alias) => Ok(find_alias(server.state.ecs(), &alias, true)?.0),
        EntityTarget::RtsimNpc(id) => {
            let actor_id = server
                .state
                .ecs()
                .read_resource::<crate::rtsim::RtSim>()
                .state()
                .data()
                .actors
                .keys()
                .find(|actor_id| key_matches(*actor_id, &id))
                .ok_or(Content::Plain(format!(
                    "Could not find rtsim npc with id {id}."
                )))?;
            server
                .state()
                .ecs()
                .read_resource::<common::uid::IdMaps>()
                .rtsim_entity(actor_id)
                .ok_or(Content::Plain(format!("Npc with id {id} isn't loaded.")))
        },
        EntityTarget::Uid(uid) => server
            .state
            .ecs()
            .entity_from_uid(uid)
            .ok_or(Content::Plain(format!("{uid:?} not found."))),
    }
}

fn handle_sudo(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(entity_target), Some(cmd), cmd_args) =
        parse_cmd_args!(args, EntityTarget, String, ..Vec<String>)
    {
        if let Ok(action) = cmd.parse() {
            let entity = get_entity_target(entity_target, server)?;
            let client_uuid = uuid(server, client, "client")?;

            // If the entity target is a player check if client has authority to sudo it.
            {
                let players = server.state.ecs().read_storage::<comp::Player>();
                if let Some(player) = players.get(entity) {
                    let player_uuid = player.uuid();
                    drop(players);
                    verify_above_role(
                        server,
                        (client, client_uuid),
                        (entity, player_uuid),
                        Content::localized("command-sudo-higher-role"),
                    )?;
                } else if server.entity_admin_role(client) < Some(AdminRole::Admin) {
                    return Err(Content::localized(
                        "command-sudo-no-permission-for-non-players",
                    ));
                }
            }

            // TODO: consider making this into a tail call or loop (to avoid the potential
            // stack overflow, although it's less of a risk coming from only mods and
            // admins).
            do_command(server, client, entity, cmd_args, &action)
        } else {
            Err(Content::localized("command-unknown"))
        }
    } else {
        Err(action.help_content())
    }
}

fn handle_version(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized_with_args("command-version-current", [(
                "version",
                (*common::util::DISPLAY_VERSION).to_owned(),
            )]),
        ),
    );
    Ok(())
}

fn handle_whitelist(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let now = Utc::now();

    if let (Some(whitelist_action), Some(username)) = parse_cmd_args!(args, String, String) {
        let client_uuid = uuid(server, client, "client")?;
        let client_username = uuid_to_username(server, client, client_uuid)?;
        let client_role = real_role(server, client_uuid, "client")?;

        if whitelist_action.eq_ignore_ascii_case("add") {
            let uuid = find_username(server, &username)?;

            let record = WhitelistRecord {
                date: now,
                info: Some(WhitelistInfo {
                    username_when_whitelisted: username.clone(),
                    whitelisted_by: client_uuid,
                    whitelisted_by_username: client_username,
                    whitelisted_by_role: client_role.into(),
                }),
            };

            let edit =
                server
                    .editable_settings_mut()
                    .whitelist
                    .edit(server.data_dir().as_ref(), |w| {
                        if w.insert(uuid, record).is_some() {
                            None
                        } else {
                            Some(Content::localized_with_args("command-whitelist-added", [(
                                "username",
                                username.to_owned(),
                            )]))
                        }
                    });
            edit_setting_feedback(server, client, edit, || {
                Content::localized_with_args("command-whitelist-already-added", [(
                    "username", username,
                )])
            })
        } else if whitelist_action.eq_ignore_ascii_case("remove") {
            let client_uuid = uuid(server, client, "client")?;
            let client_role = real_role(server, client_uuid, "client")?;

            let uuid = find_username(server, &username)?;
            let mut err_key = "command-whitelist-unlisted";
            let edit =
                server
                    .editable_settings_mut()
                    .whitelist
                    .edit(server.data_dir().as_ref(), |w| {
                        w.remove(&uuid)
                            .filter(|record| {
                                if record.whitelisted_by_role() <= client_role.into() {
                                    true
                                } else {
                                    err_key = "command-whitelist-permission-denied";
                                    false
                                }
                            })
                            .map(|_| {
                                Content::localized_with_args("command-whitelist-removed", [(
                                    "username",
                                    username.to_owned(),
                                )])
                            })
                    });
            edit_setting_feedback(server, client, edit, || {
                Content::localized_with_args(err_key, [("username", username)])
            })
        } else {
            Err(action.help_content())
        }
    } else {
        Err(action.help_content())
    }
}

fn kick_player(
    server: &mut Server,
    (client, client_uuid): (EcsEntity, Uuid),
    (target_player, target_player_uuid): (EcsEntity, Uuid),
    reason: DisconnectReason,
) -> CmdResult<()> {
    verify_above_role(
        server,
        (client, client_uuid),
        (target_player, target_player_uuid),
        Content::localized("command-kick-higher-role"),
    )?;
    server.notify_client(target_player, ServerGeneral::Disconnect(reason));
    server
        .state
        .mut_resource::<EventBus<ClientDisconnectEvent>>()
        .emit_now(ClientDisconnectEvent(
            target_player,
            comp::DisconnectReason::Kicked,
        ));
    Ok(())
}

fn handle_kick(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(target_alias), reason_opt) = parse_cmd_args!(args, String, String) {
        let client_uuid = uuid(server, client, "client")?;
        let reason = reason_opt.unwrap_or_default();
        let ecs = server.state.ecs();
        let target_player = find_alias(ecs, &target_alias, true)?;

        kick_player(
            server,
            (client, client_uuid),
            target_player,
            DisconnectReason::Kicked(reason.clone()),
        )?;
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::Plain(format!(
                    "Kicked {} from the server with reason: {}",
                    target_alias, reason
                )),
            ),
        );
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn make_ban_info(server: &mut Server, client: EcsEntity, client_uuid: Uuid) -> CmdResult<BanInfo> {
    let client_username = uuid_to_username(server, client, client_uuid)?;
    let client_role = real_role(server, client_uuid, "client")?;
    let ban_info = BanInfo {
        performed_by: client_uuid,
        performed_by_username: client_username,
        performed_by_role: client_role.into(),
    };
    Ok(ban_info)
}

fn ban_end_date(
    now: chrono::DateTime<Utc>,
    parse_duration: Option<HumanDuration>,
) -> CmdResult<Option<chrono::DateTime<Utc>>> {
    let end_date = parse_duration
        .map(|duration| chrono::Duration::from_std(duration.into()))
        .transpose()
        .map_err(|err| {
            Content::localized_with_args("command-parse-duration-error", [(
                "error",
                format!("{err:?}"),
            )])
        })?
        // On overflow (someone adding some ridiculous time span), just make the ban infinite.
        // (end date of None is an infinite ban)
        .and_then(|duration| now.checked_add_signed(duration));
    Ok(end_date)
}

fn handle_ban(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let (Some(username), overwrite, parse_duration, reason_opt) =
        parse_cmd_args!(args, String, bool, HumanDuration, String)
    else {
        return Err(action.help_content());
    };

    let reason = reason_opt.unwrap_or_default();
    let overwrite = overwrite.unwrap_or(false);

    let client_uuid = uuid(server, client, "client")?;
    let ban_info = make_ban_info(server, client, client_uuid)?;

    let player_uuid = find_username(server, &username)?;

    let now = Utc::now();
    let end_date = ban_end_date(now, parse_duration)?;

    let result = server.editable_settings_mut().banlist.ban_operation(
        server.data_dir().as_ref(),
        now,
        player_uuid,
        username.clone(),
        BanOperation::Ban {
            reason: reason.clone(),
            info: ban_info,
            upgrade_to_ip: false,
            end_date,
        },
        overwrite,
    );
    let (result, ban_info) = match result {
        Ok(info) => (Ok(()), info),
        Err(err) => (Err(err), None),
    };

    edit_banlist_feedback(
        server,
        client,
        result,
        || {
            Content::localized_with_args("command-ban-added", [
                ("player", username.clone()),
                ("reason", reason),
            ])
        },
        || {
            Content::localized_with_args("command-ban-already-added", [(
                "player",
                username.clone(),
            )])
        },
    )?;
    // If the player is online kick them (this may fail if the player is a hardcoded
    // admin; we don't care about that case because hardcoded admins can log on even
    // if they're on the ban list).
    let ecs = server.state.ecs();
    if let Ok(target_player) = find_uuid(ecs, player_uuid) {
        let _ = kick_player(
            server,
            (client, client_uuid),
            (target_player, player_uuid),
            ban_info.map_or(DisconnectReason::Shutdown, DisconnectReason::Banned),
        );
    }
    Ok(())
}

fn handle_aura(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let target_uid = uid(server, target, "target")?;

    let (Some(aura_radius), aura_duration, new_entity, aura_target, Some(aura_kind_variant), spec) =
        parse_cmd_args!(args, f32, f32, bool, GroupTarget, AuraKindVariant, ..Vec<String>)
    else {
        return Err(action.help_content());
    };
    let new_entity = new_entity.unwrap_or(false);
    let aura_kind = match aura_kind_variant {
        AuraKindVariant::Buff => {
            let (Some(buff), strength, duration, misc_data_spec) =
                parse_cmd_args!(spec, String, f32, f64, String)
            else {
                return Err(Content::localized("command-aura-invalid-buff-parameters"));
            };
            let buffkind = parse_buffkind(&buff).ok_or_else(|| {
                Content::localized_with_args("command-buff-unknown", [("buff", buff.clone())])
            })?;
            let buffdata = build_buff(
                buffkind,
                strength.unwrap_or(1.0),
                duration.unwrap_or(10.0),
                (!buffkind.is_simple())
                    .then(|| {
                        misc_data_spec.ok_or_else(|| {
                            Content::localized_with_args("command-buff-data", [(
                                "buff",
                                buff.clone(),
                            )])
                        })
                    })
                    .transpose()?,
            )?;

            AuraKind::Buff {
                kind: buffkind,
                data: buffdata,
                category: None,
                source: if new_entity {
                    BuffSource::World
                } else {
                    BuffSource::Character {
                        by: target_uid,
                        tool_kind: None,
                    }
                },
            }
        },
        AuraKindVariant::FriendlyFire => AuraKind::FriendlyFire,
        AuraKindVariant::ForcePvP => AuraKind::ForcePvP,
    };
    let aura_target = server
        .state
        .read_component_copied::<Uid>(target)
        .map(|uid| match aura_target {
            Some(GroupTarget::InGroup) => AuraTarget::GroupOf(uid),
            Some(GroupTarget::OutOfGroup) => AuraTarget::NotGroupOf(uid),
            Some(GroupTarget::All) | None => AuraTarget::All,
        })
        .unwrap_or(AuraTarget::All);

    let time = Time(server.state.get_time());
    let aura = Aura::new(
        aura_kind,
        aura_radius,
        aura_duration.map(|duration| Secs(duration as f64)),
        aura_target,
        time,
        None,
    );

    if new_entity {
        let pos = position(server, target, "target")?;
        server
            .state
            .create_empty(pos)
            .with(comp::Auras::new(vec![aura]))
            .maybe_with(aura_duration.map(|duration| comp::Object::DeleteAfter {
                spawned_at: time,
                timeout: Duration::from_secs_f32(duration),
            }))
            .build();
    } else {
        let mut auras = server.state.ecs().write_storage::<comp::Auras>();
        if let Some(mut auras) = auras.get_mut(target) {
            auras.insert(aura);
        }
    }

    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized(if new_entity {
                "command-aura-spawn-new-entity"
            } else {
                "command-aura-spawn"
            }),
        ),
    );

    Ok(())
}

fn handle_ban_ip(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let (Some(username), overwrite, parse_duration, reason_opt) =
        parse_cmd_args!(args, String, bool, HumanDuration, String)
    else {
        return Err(action.help_content());
    };

    let reason = reason_opt.unwrap_or_default();
    let overwrite = overwrite.unwrap_or(false);

    let client_uuid = uuid(server, client, "client")?;
    let ban_info = make_ban_info(server, client, client_uuid)?;

    let player_uuid = find_username(server, &username)?;
    let now = Utc::now();
    let end_date = ban_end_date(now, parse_duration)?;

    let (players_to_kick, ban_result, frontend_info);

    let player_ip_addr = if let Some(player_addr) = find_uuid(server.state.ecs(), player_uuid)
        .ok()
        .and_then(|player_entity| socket_addr(server, player_entity, &username).ok())
    {
        Some(NormalizedIpAddr::from(player_addr.ip()))
    } else {
        server
            .state()
            .ecs()
            .read_resource::<crate::RecentClientIPs>()
            .last_addrs
            .peek(&player_uuid)
            .cloned()
    };

    // If we can get the address of the target player, apply an immediate IP ban
    if let Some(player_ip_addr) = player_ip_addr {
        let result = server.editable_settings_mut().banlist.ban_operation(
            server.data_dir().as_ref(),
            now,
            player_uuid,
            username.clone(),
            BanOperation::BanIp {
                reason: reason.clone(),
                info: ban_info,
                end_date,
                ip: player_ip_addr,
            },
            overwrite,
        );
        (ban_result, frontend_info) = match result {
            Ok(info) => (Ok(()), info),
            Err(err) => (Err(err), None),
        };

        edit_banlist_feedback(
            server,
            client,
            ban_result,
            || {
                Content::localized_with_args("command-ban-ip-added", [
                    ("player", username.clone()),
                    ("reason", reason),
                ])
            },
            || {
                Content::localized_with_args("command-ban-already-added", [(
                    "player",
                    username.clone(),
                )])
            },
        )?;

        // Kick all online players with this IP address them (this may fail if the
        // player is a hardcoded admin; we don't care about that case because
        // hardcoded admins can log on even if they're on the ban list).
        let ecs = server.state.ecs();
        players_to_kick = (
            &ecs.entities(),
            &ecs.read_storage::<Client>(),
            &ecs.read_storage::<comp::Player>(),
        )
            .join()
            .filter(|(_, client, _)| {
                client
                    .current_ip_addrs
                    .iter()
                    .any(|socket_addr| NormalizedIpAddr::from(socket_addr.ip()) == player_ip_addr)
            })
            .map(|(entity, _, player)| (entity, player.uuid()))
            .collect::<Vec<_>>();
    // Otherwise create a regular ban which will be upgraded to an IP ban on
    // any subsequent login attempts
    } else {
        let result = server.editable_settings_mut().banlist.ban_operation(
            server.data_dir().as_ref(),
            now,
            player_uuid,
            username.clone(),
            BanOperation::Ban {
                reason: reason.clone(),
                info: ban_info,
                upgrade_to_ip: true,
                end_date,
            },
            overwrite,
        );

        (ban_result, frontend_info) = match result {
            Ok(info) => (Ok(()), info),
            Err(err) => (Err(err), None),
        };

        edit_banlist_feedback(
            server,
            client,
            ban_result,
            || {
                Content::localized_with_args("command-ban-ip-queued", [
                    ("player", username.clone()),
                    ("reason", reason),
                ])
            },
            || {
                Content::localized_with_args("command-ban-already-added", [(
                    "player",
                    username.clone(),
                )])
            },
        )?;

        let ecs = server.state.ecs();
        players_to_kick = find_uuid(ecs, player_uuid)
            .map(|entity| (entity, player_uuid))
            .into_iter()
            .collect();
    }

    for (player_entity, player_uuid) in players_to_kick {
        let _ = kick_player(
            server,
            (client, client_uuid),
            (player_entity, player_uuid),
            frontend_info
                .clone()
                .map_or(DisconnectReason::Shutdown, DisconnectReason::Banned),
        );
    }

    Ok(())
}

fn handle_ban_log(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let (Some(username), max_entries) = parse_cmd_args!(args, String, i32) else {
        return Err(action.help_content());
    };
    let max_entries = max_entries
        .and_then(|i| usize::try_from(i).ok())
        .unwrap_or(10);

    let player_uuid = find_username(server, &username)?;

    let display_record = |action: &BanAction,
                          username_at_ban: Option<&str>,
                          date: &DateTime<Utc>| {
        let display_ban_info = |info: &BanInfo| {
            format!(
                "By: {} [{}] ({:?})",
                info.performed_by_username, info.performed_by, info.performed_by_role
            )
        };
        let action = match action {
            BanAction::Unban(ban_info) => format!("Unbanned\n  {}", display_ban_info(ban_info)),
            BanAction::Ban(ban) => {
                format!(
                    "Banned\n  Reason: {}\n  Until: {}{}{}",
                    ban.reason,
                    ban.end_date
                        .map_or_else(|| "permanent".to_string(), |end_date| end_date.to_rfc3339()),
                    if ban.upgrade_to_ip {
                        "\n  Will be upgraded to IP ban"
                    } else {
                        Default::default()
                    },
                    ban.info
                        .as_ref()
                        .map(|info| format!("\n  {}", display_ban_info(info)))
                        .unwrap_or_default()
                )
            },
        };
        format!(
            "\n{action}\n  At: {}{}\n-------",
            date.to_rfc3339(),
            username_at_ban
                .filter(|at_ban| username != *at_ban)
                .map(|username| format!("\n  Username at ban: {username}"))
                .unwrap_or_default(),
        )
    };

    let editable_settings = server.editable_settings();
    let Some(entry) = editable_settings.banlist.uuid_bans().get(&player_uuid) else {
        return Err(Content::Plain(
            "No entries exist for this player".to_string(),
        ));
    };
    let mut ban_log = format!("Ban log for '{username}' [{player_uuid}]:\n\nBans:");

    for (entry_i, record) in entry
        .history
        .iter()
        .chain([&entry.current])
        .rev()
        .enumerate()
    {
        if entry_i >= max_entries {
            ban_log.push_str(&format!(
                "\n...{} More...",
                entry.history.len() + 1 - entry_i
            ));
            break;
        }
        ban_log.push_str(&display_record(
            &record.action,
            Some(&record.username_when_performed),
            &record.date,
        ));
    }

    ban_log.push_str("\n\nIP Bans:");

    for (entry_i, record) in editable_settings
        .banlist
        .ip_bans()
        .values()
        .flat_map(|entry| {
            entry
                .history
                .iter()
                .chain([&entry.current])
                .rev()
                .filter(|record| {
                    record
                        .uuid_when_performed
                        .is_some_and(|ip_ban_uuid| ip_ban_uuid == player_uuid)
                })
        })
        .enumerate()
    {
        if entry_i >= max_entries {
            ban_log.push_str("\n...More...");
            break;
        }
        ban_log.push_str(&display_record(&record.action, None, &record.date));
    }

    server.notify_client(
        client,
        ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(ban_log)),
    );

    Ok(())
}

fn handle_battlemode(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(argument) = parse_cmd_args!(args, String) {
        let battle_mode = match argument.as_str() {
            "pvp" => BattleMode::PvP,
            "pve" => BattleMode::PvE,
            _ => return Err(Content::localized("command-battlemode-available-modes")),
        };

        server.set_battle_mode_for(client, battle_mode);
    } else {
        server.get_battle_mode_for(client);
    }

    Ok(())
}

fn handle_battlemode_force(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let ecs = server.state.ecs();
    let settings = ecs.read_resource::<Settings>();

    if !settings.gameplay.battle_mode.allow_choosing() {
        return Err(Content::localized("command-disabled-by-settings"));
    }

    let mode = parse_cmd_args!(args, String).ok_or_else(|| action.help_content())?;
    let mode = match mode.as_str() {
        "pvp" => BattleMode::PvP,
        "pve" => BattleMode::PvE,
        _ => return Err(Content::localized("command-battlemode-available-modes")),
    };

    let mut players = ecs.write_storage::<comp::Player>();
    let mut player_info = players.get_mut(target).ok_or(Content::Plain(
        "Cannot get player component for target".to_string(),
    ))?;
    player_info.battle_mode = mode;

    server.notify_client(
        client,
        ServerGeneral::server_msg(
            ChatType::CommandInfo,
            Content::localized_with_args("command-battlemode-updated", [(
                "battlemode",
                format!("{mode:?}"),
            )]),
        ),
    );
    Ok(())
}

fn handle_unban(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let Some(username) = parse_cmd_args!(args, String) else {
        return Err(action.help_content());
    };

    let player_uuid = find_username(server, &username)?;

    let client_uuid = uuid(server, client, "client")?;
    let ban_info = make_ban_info(server, client, client_uuid)?;

    let now = Utc::now();

    let unban = BanOperation::Unban { info: ban_info };

    let result = server.editable_settings_mut().banlist.ban_operation(
        server.data_dir().as_ref(),
        now,
        player_uuid,
        username.clone(),
        unban,
        false,
    );

    edit_banlist_feedback(
        server,
        client,
        result.map(|_| ()),
        // TODO: it would be useful to indicate here whether an IP ban was also removed but we
        // don't have that info.
        || Content::localized_with_args("command-unban-successful", [("player", username.clone())]),
        || {
            Content::localized_with_args("command-unban-already-unbanned", [(
                "player",
                username.clone(),
            )])
        },
    )
}

fn handle_unban_ip(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let Some(username) = parse_cmd_args!(args, String) else {
        return Err(action.help_content());
    };

    let player_uuid = find_username(server, &username)?;

    let client_uuid = uuid(server, client, "client")?;
    let ban_info = make_ban_info(server, client, client_uuid)?;

    let now = Utc::now();

    let unban = BanOperation::UnbanIp {
        info: ban_info,
        uuid: player_uuid,
    };

    let result = server.editable_settings_mut().banlist.ban_operation(
        server.data_dir().as_ref(),
        now,
        player_uuid,
        username.clone(),
        unban,
        false,
    );

    edit_banlist_feedback(
        server,
        client,
        result.map(|_| ()),
        || {
            Content::localized_with_args("command-unban-ip-successful", [(
                "player",
                username.clone(),
            )])
        },
        || {
            Content::localized_with_args("command-unban-already-unbanned", [(
                "player",
                username.clone(),
            )])
        },
    )
}

fn handle_server_physics(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(username), enabled_opt, reason) = parse_cmd_args!(args, String, bool, String) {
        let uuid = find_username(server, &username)?;
        let server_force = enabled_opt.unwrap_or(true);
        let data_dir = server.data_dir();

        let result = server
            .editable_settings_mut()
            .server_physics_force_list
            .edit(data_dir.as_ref(), |list| {
                if server_force {
                    let Some(by) = server
                        .state()
                        .ecs()
                        .read_storage::<comp::Player>()
                        .get(client)
                        .map(|player| (player.uuid(), player.alias.clone()))
                    else {
                        return Some(Some(Content::localized("command-you-dont-exist")));
                    };
                    list.insert(uuid, ServerPhysicsForceRecord {
                        by: Some(by),
                        reason,
                    });
                    Some(None)
                } else {
                    list.remove(&uuid);
                    Some(None)
                }
            });

        if let Some((Some(error), _)) = result {
            return Err(error);
        }

        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::Plain(format!(
                    "Updated physics settings for {} ({}): {:?}",
                    username, uuid, server_force
                )),
            ),
        );
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_buff(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let (Some(buff), strength, duration, misc_data_spec) =
        parse_cmd_args!(args, String, f32, f64, String)
    else {
        return Err(action.help_content());
    };

    let strength = strength.unwrap_or(0.01);

    match buff.as_str() {
        "all" => {
            let duration = duration.unwrap_or(5.0);
            let buffdata = BuffData::new(strength, Some(Secs(duration)));

            // apply every(*) non-complex buff
            //
            // (*) BUFF_PACK contains all buffs except
            // invulnerability
            BUFF_PACK
                .iter()
                .filter_map(|kind_key| parse_buffkind(kind_key))
                .filter(|buffkind| buffkind.is_simple())
                .for_each(|buffkind| cast_buff(buffkind, buffdata, server, target));
        },
        "clear" => {
            if let Some(mut buffs) = server
                .state
                .ecs()
                .write_storage::<comp::Buffs>()
                .get_mut(target)
            {
                buffs.buffs.clear();
                buffs.kinds.clear();
            }
        },
        _ => {
            let buffkind = parse_buffkind(&buff).ok_or_else(|| {
                Content::localized_with_args("command-buff-unknown", [("buff", buff.clone())])
            })?;
            let buffdata = build_buff(
                buffkind,
                strength,
                duration.unwrap_or(match buffkind {
                    BuffKind::ComboGeneration => 1.0,
                    _ => 10.0,
                }),
                (!buffkind.is_simple())
                    .then(|| {
                        misc_data_spec.ok_or_else(|| {
                            Content::localized_with_args("command-buff-data", [(
                                "buff",
                                buff.clone(),
                            )])
                        })
                    })
                    .transpose()?,
            )?;

            cast_buff(buffkind, buffdata, server, target);
        },
    }

    Ok(())
}

fn build_buff(
    buff_kind: BuffKind,
    strength: f32,
    duration: f64,
    spec: Option<String>,
) -> CmdResult<BuffData> {
    if buff_kind.is_simple() {
        Ok(BuffData::new(strength, Some(Secs(duration))))
    } else {
        let spec = spec.expect("spec must be passed to build_buff if buff_kind is not simple");

        // Explicit match to remember that this function exists
        let misc_data = match buff_kind {
            BuffKind::Polymorphed => {
                let Ok(npc::NpcBody(_id, mut body)) = spec.parse() else {
                    return Err(Content::localized_with_args("command-buff-body-unknown", [
                        ("spec", spec.clone()),
                    ]));
                };
                MiscBuffData::Body(body())
            },
            BuffKind::Regeneration
            | BuffKind::Saturation
            | BuffKind::Potion
            | BuffKind::Agility
            | BuffKind::RestingHeal
            | BuffKind::Frenzied
            | BuffKind::EnergyRegen
            | BuffKind::ComboGeneration
            | BuffKind::IncreaseMaxEnergy
            | BuffKind::IncreaseMaxHealth
            | BuffKind::Invulnerability
            | BuffKind::ProtectingWard
            | BuffKind::Hastened
            | BuffKind::Fortitude
            | BuffKind::Reckless
            | BuffKind::Flame
            | BuffKind::Frigid
            | BuffKind::Lifesteal
            | BuffKind::ImminentCritical
            | BuffKind::Fury
            | BuffKind::Sunderer
            | BuffKind::Defiance
            | BuffKind::Bloodfeast
            | BuffKind::Berserk
            | BuffKind::Bleeding
            | BuffKind::Cursed
            | BuffKind::Burning
            | BuffKind::Crippled
            | BuffKind::Frozen
            | BuffKind::Wet
            | BuffKind::Ensnared
            | BuffKind::Poisoned
            | BuffKind::Parried
            | BuffKind::PotionSickness
            | BuffKind::Heatstroke
            | BuffKind::ScornfulTaunt
            | BuffKind::Rooted
            | BuffKind::Winded
            | BuffKind::Amnesia
            | BuffKind::OffBalance
            | BuffKind::Tenacity
            | BuffKind::Resilience
            | BuffKind::StormChaser
            | BuffKind::EagleEye
            | BuffKind::Chilled
            | BuffKind::ArdentHunt
            | BuffKind::IgniteArrow
            | BuffKind::FreezeArrow
            | BuffKind::DrenchArrow
            | BuffKind::JoltArrow => {
                if buff_kind.is_simple() {
                    unreachable!("is_simple() above")
                } else {
                    panic!("Buff Kind {buff_kind:?} is complex but has no defined spec parser")
                }
            },
        };

        Ok(BuffData::new(strength, Some(Secs(duration))).with_misc_data(misc_data))
    }
}

fn cast_buff(buffkind: BuffKind, data: BuffData, server: &mut Server, target: EcsEntity) {
    let ecs = &server.state.ecs();
    let mut buffs_all = ecs.write_storage::<comp::Buffs>();
    let stats = ecs.read_storage::<comp::Stats>();
    let masses = ecs.read_storage::<comp::Mass>();
    let time = ecs.read_resource::<Time>();
    if let Some(mut buffs) = buffs_all.get_mut(target) {
        let dest_info = DestInfo {
            stats: stats.get(target),
            mass: masses.get(target),
        };
        buffs.insert(
            Buff::new(
                buffkind,
                data,
                vec![],
                BuffSource::Command,
                *time,
                dest_info,
                None,
                None,
            ),
            *time,
        );
    }
}

fn parse_buffkind(buff: &str) -> Option<BuffKind> { BUFF_PARSER.get(buff).copied() }

fn handle_skill_preset(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(preset) = parse_cmd_args!(args, String) {
        if let Some(mut skill_set) = server
            .state
            .ecs_mut()
            .write_storage::<comp::SkillSet>()
            .get_mut(target)
        {
            match preset.as_str() {
                "clear" => {
                    clear_skillset(&mut skill_set);
                    Ok(())
                },
                preset => set_skills(&mut skill_set, preset),
            }
        } else {
            Err(Content::Plain("Player has no stats!".into()))
        }
    } else {
        Err(action.help_content())
    }
}

fn clear_skillset(skill_set: &mut comp::SkillSet) { *skill_set = comp::SkillSet::default(); }

fn set_skills(skill_set: &mut comp::SkillSet, preset: &str) -> CmdResult<()> {
    let presets = match common::cmd::SkillPresetManifest::load(PRESET_MANIFEST_PATH) {
        Ok(presets) => presets.read().0.clone(),
        Err(err) => {
            warn!("Error in preset: {}", err);
            return Err(Content::localized("command-skillpreset-load-error"));
        },
    };
    if let Some(preset) = presets.get(preset) {
        for (skill, level) in preset {
            let group = if let Some(group) = skill.skill_group_kind() {
                group
            } else {
                warn!("Skill in preset doesn't exist in any group");
                return Err(Content::localized("command-skillpreset-broken"));
            };
            for _ in 0..*level {
                let cost = skill_set.skill_cost(*skill);
                skill_set.add_skill_points(group, cost);
                match skill_set.unlock_skill(*skill) {
                    Ok(_) | Err(comp::skillset::SkillUnlockError::SkillAlreadyUnlocked) => Ok(()),
                    Err(err) => Err(Content::Plain(format!("{:?}", err))),
                }?;
            }
        }
        Ok(())
    } else {
        Err(Content::localized_with_args(
            "command-skillpreset-missing",
            [("preset", preset)],
        ))
    }
}

fn handle_location(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(name) = parse_cmd_args!(args, String) {
        let loc = server.state.ecs().read_resource::<Locations>().get(&name)?;
        server.state.position_mut(target, true, |target_pos| {
            target_pos.0 = loc;
        })
    } else {
        let locations = server.state.ecs().read_resource::<Locations>();
        let mut locations = locations.iter().map(|s| s.as_str()).collect::<Vec<_>>();
        locations.sort_unstable();
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                if locations.is_empty() {
                    Content::localized("command-locations-empty")
                } else {
                    Content::localized_with_args("command-locations-list", [(
                        "locations",
                        locations.join(", "),
                    )])
                },
            ),
        );
        Ok(())
    }
}

fn handle_create_location(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(name) = parse_cmd_args!(args, String) {
        let target_pos = position(server, target, "target")?;

        server
            .state
            .ecs_mut()
            .write_resource::<Locations>()
            .insert(name.clone(), target_pos.0)?;
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::localized_with_args("command-location-created", [("location", name)]),
            ),
        );

        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_delete_location(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(name) = parse_cmd_args!(args, String) {
        server
            .state
            .ecs_mut()
            .write_resource::<Locations>()
            .remove(&name)?;
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::localized_with_args("command-location-deleted", [("location", name)]),
            ),
        );

        Ok(())
    } else {
        Err(action.help_content())
    }
}

#[cfg(not(feature = "worldgen"))]
fn handle_weather_zone(
    _server: &mut Server,
    _client: EcsEntity,
    _target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    Err(Content::Plain(
        "Unsupported without worldgen enabled".into(),
    ))
}

#[cfg(feature = "worldgen")]
fn handle_weather_zone(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(name), radius, time) = parse_cmd_args!(args, String, f32, f32) {
        let radius = radius.map(|r| r / weather::CELL_SIZE as f32).unwrap_or(1.0);
        let time = time.unwrap_or(100.0);

        let mut add_zone = |weather: weather::Weather| {
            if let Ok(pos) = position(server, client, "player") {
                let pos = pos.0.xy() / weather::CELL_SIZE as f32;
                if let Some(weather_job) = server
                    .state
                    .ecs_mut()
                    .write_resource::<Option<WeatherJob>>()
                    .as_mut()
                {
                    weather_job.queue_zone(weather, pos, radius, time);
                }
            }
        };
        match name.as_str() {
            "clear" => {
                add_zone(weather::Weather {
                    cloud: 0.0,
                    rain: 0.0,
                    wind: Vec2::zero(),
                });
                Ok(())
            },
            "cloudy" => {
                add_zone(weather::Weather {
                    cloud: 0.4,
                    rain: 0.0,
                    wind: Vec2::zero(),
                });
                Ok(())
            },
            "rain" => {
                add_zone(weather::Weather {
                    cloud: 0.1,
                    rain: 0.15,
                    wind: Vec2::new(1.0, -1.0),
                });
                Ok(())
            },
            "wind" => {
                add_zone(weather::Weather {
                    cloud: 0.0,
                    rain: 0.0,
                    wind: Vec2::new(10.0, 10.0),
                });
                Ok(())
            },
            "storm" => {
                add_zone(weather::Weather {
                    cloud: 0.3,
                    rain: 0.3,
                    wind: Vec2::new(15.0, 20.0),
                });
                Ok(())
            },
            _ => Err(Content::localized("command-weather-valid-values")),
        }
    } else {
        Err(action.help_content())
    }
}

fn handle_lightning(
    server: &mut Server,
    client: EcsEntity,
    _target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let pos = position(server, client, "player")?.0;
    server
        .state
        .ecs()
        .read_resource::<EventBus<Outcome>>()
        .emit_now(Outcome::Lightning { pos });
    Ok(())
}

fn assign_body(server: &mut Server, target: EcsEntity, body: comp::Body) -> CmdResult<()> {
    insert_or_replace_component(server, target, body, "body")?;
    insert_or_replace_component(server, target, body.mass(), "mass")?;
    insert_or_replace_component(server, target, body.density(), "density")?;
    insert_or_replace_component(server, target, body.collider(), "collider")?;

    if let Some(mut stat) = server
        .state
        .ecs_mut()
        .write_storage::<comp::Stats>()
        .get_mut(target)
    {
        stat.original_body = body;
    }

    Ok(())
}

fn handle_body(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(npc::NpcBody(_id, mut body)) = parse_cmd_args!(args, npc::NpcBody) {
        let body = body();

        assign_body(server, target, body)
    } else {
        Err(action.help_content())
    }
}

fn handle_scale(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let (Some(scale), reset_mass) = parse_cmd_args!(args, f32, bool) {
        let scale = scale.clamped(0.025, 1000.0);
        insert_or_replace_component(server, target, comp::Scale(scale), "target")?;
        if reset_mass.unwrap_or(true) {
            let mass = server
                .state
                .ecs()
                .read_storage::<comp::Body>()
                .get(target)
                // Mass is derived from volume, which changes with the third power of scale
                .map(|body| body.mass().0 * scale.powi(3));
            if let Some(mass) = mass {
                insert_or_replace_component(server, target, comp::Mass(mass), "target")?;
            }
        }
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::localized_with_args("command-scale-set", [(
                    "scale",
                    format!("{scale:.1}"),
                )]),
            ),
        );
        Ok(())
    } else {
        Err(action.help_content())
    }
}

// /repair_equipment <false/true>
fn handle_repair_equipment(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let repair_inventory = parse_cmd_args!(args, bool).unwrap_or(false);
    let ecs = server.state.ecs();
    if let Some(mut inventory) = ecs.write_storage::<comp::Inventory>().get_mut(target) {
        let ability_map = ecs.read_resource::<AbilityMap>();
        let msm = ecs.read_resource::<MaterialStatManifest>();
        let slots = inventory
            .equipped_items_with_slot()
            .filter(|(_, item)| item.has_durability())
            .map(|(slot, _)| Slot::Equip(slot))
            .chain(
                repair_inventory
                    .then(|| {
                        inventory
                            .slots_with_id()
                            .filter(|(_, item)| {
                                item.as_ref().is_some_and(|item| item.has_durability())
                            })
                            .map(|(slot, _)| Slot::Inventory(slot))
                    })
                    .into_iter()
                    .flatten(),
            )
            .collect::<Vec<Slot>>();

        for slot in slots {
            inventory.repair_item_at_slot(slot, &ability_map, &msm);
        }

        let key = if repair_inventory {
            "command-repaired-inventory_items"
        } else {
            "command-repaired-items"
        };
        server.notify_client(
            client,
            ServerGeneral::server_msg(ChatType::CommandInfo, Content::localized(key)),
        );
        Ok(())
    } else {
        Err(action.help_content())
    }
}

fn handle_tether(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    enum Either<A, B> {
        Left(A),
        Right(B),
    }

    impl<A: FromStr, B: FromStr> FromStr for Either<A, B> {
        type Err = B::Err;

        fn from_str(s: &str) -> Result<Self, Self::Err> {
            A::from_str(s)
                .map(Either::Left)
                .or_else(|_| B::from_str(s).map(Either::Right))
        }
    }
    if let (Some(entity_target), length) = parse_cmd_args!(args, EntityTarget, Either<f32, bool>) {
        let entity_target = get_entity_target(entity_target, server)?;

        let tether_leader = server.state.ecs().uid_from_entity(target);
        let tether_follower = server.state.ecs().uid_from_entity(entity_target);

        if let (Some(leader), Some(follower)) = (tether_leader, tether_follower) {
            let base_len = server
                .state
                .read_component_cloned::<comp::Body>(target)
                .map(|b| b.dimensions().y * 1.5 + 1.0)
                .unwrap_or(6.0);
            let tether_length = match length {
                Some(Either::Left(l)) => l.max(0.0) + base_len,
                Some(Either::Right(true)) => {
                    let leader_pos = position(server, target, "leader")?;
                    let follower_pos = position(server, entity_target, "follower")?;

                    leader_pos.0.distance(follower_pos.0) + base_len
                },
                _ => base_len,
            };
            server
                .state
                .link(Tethered {
                    leader,
                    follower,
                    tether_length,
                })
                .map_err(|_| Content::Plain("Failed to tether entities".into()))
        } else {
            Err(Content::Plain("Tether members don't have Uids.".into()))
        }
    } else {
        Err(action.help_content())
    }
}

fn handle_destroy_tethers(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let mut destroyed = false;
    destroyed |= server
        .state
        .ecs()
        .write_storage::<Is<common::tether::Leader>>()
        .remove(target)
        .is_some();
    destroyed |= server
        .state
        .ecs()
        .write_storage::<Is<common::tether::Follower>>()
        .remove(target)
        .is_some();
    if destroyed {
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::localized("command-destroyed-tethers"),
            ),
        );
        Ok(())
    } else {
        Err(Content::localized("command-destroyed-no-tethers"))
    }
}

fn handle_mount(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    if let Some(entity_target) = parse_cmd_args!(args, EntityTarget) {
        let entity_target = get_entity_target(entity_target, server)?;

        let rider = server.state.ecs().uid_from_entity(target);
        let mount = server.state.ecs().uid_from_entity(entity_target);

        if let (Some(rider), Some(mount)) = (rider, mount) {
            server
                .state
                .link(common::mounting::Mounting { mount, rider })
                .map_err(|_| Content::Plain("Failed to mount entities".into()))
        } else {
            Err(Content::Plain(
                "Mount and/or rider doesn't have an Uid component.".into(),
            ))
        }
    } else {
        Err(action.help_content())
    }
}

fn handle_dismount(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    _args: Vec<String>,
    _action: &ServerChatCommand,
) -> CmdResult<()> {
    let mut destroyed = false;
    destroyed |= server
        .state
        .ecs()
        .write_storage::<Is<common::mounting::Rider>>()
        .remove(target)
        .is_some();
    destroyed |= server
        .state
        .ecs()
        .write_storage::<Is<common::mounting::VolumeRider>>()
        .remove(target)
        .is_some();
    destroyed |= server
        .state
        .ecs()
        .write_storage::<Is<common::mounting::Mount>>()
        .remove(target)
        .is_some();
    destroyed |= server
        .state
        .ecs()
        .write_storage::<common::mounting::VolumeRiders>()
        .get_mut(target)
        .is_some_and(|volume_riders| volume_riders.clear());

    if destroyed {
        server.notify_client(
            client,
            ServerGeneral::server_msg(
                ChatType::CommandInfo,
                Content::localized("command-dismounted"),
            ),
        );
        Ok(())
    } else {
        Err(Content::localized("command-no-dismount"))
    }
}

#[cfg(feature = "worldgen")]
fn handle_spot(
    server: &mut Server,
    _client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    let Some(target_spot) = parse_cmd_args!(args, String) else {
        return Err(action.help_content());
    };

    let maybe_spot_kind = SPOT_PARSER.get(&target_spot);

    let target_pos = server
        .state
        .read_component_copied::<comp::Pos>(target)
        .ok_or(Content::localized_with_args(
            "command-position-unavailable",
            [("target", "target")],
        ))?;
    let target_chunk = target_pos.0.xy().wpos_to_cpos().as_();

    let world = server.state.ecs().read_resource::<Arc<world::World>>();
    let spot_chunk = world
        .sim()
        .get_nearest_spot(target_chunk, |spot| match spot {
            Spot::RonFile(spot) => spot.base_structures == target_spot,
            spot_kind => Some(spot_kind) == maybe_spot_kind,
        });

    if let Some(spot_chunk) = spot_chunk {
        let pos = spot_chunk.cpos_to_wpos_center();
        let pos = (pos.as_() + 0.5).with_z(world.sim().get_surface_alt_approx(pos));
        drop(world);
        server.state.position_mut_reposition(
            target,
            true,
            |target_pos| {
                *target_pos = comp::Pos(pos);
            },
            true,
            false,
        )?;
        Ok(())
    } else {
        Err(Content::localized("command-spot-spot_not_found"))
    }
}

#[cfg(not(feature = "worldgen"))]
fn handle_spot(
    _: &mut Server,
    _: EcsEntity,
    _: EcsEntity,
    _: Vec<String>,
    _: &ServerChatCommand,
) -> CmdResult<()> {
    Err(Content::localized("command-spot-world_feature"))
}


fn sky_take_items(server: &mut Server, target: EcsEntity, items: &[(&str, u32)]) -> CmdResult<()> {
    {
        let ecs = server.state.ecs();
        let invs = ecs.read_storage::<Inventory>();
        let inv = invs
            .get(target)
            .ok_or_else(|| Content::Plain("No inventory.".to_owned()))?;
        for (item, count) in items {
            let have: u64 = inv
                .slots()
                .flatten()
                .filter(|i| i.item_definition_id().itemdef_id() == Some(*item))
                .map(|i| u64::from(i.amount()))
                .sum();
            if have < u64::from(*count) {
                return Err(Content::Plain(format!("Need {} x{}.", item, count)));
            }
        }
    }
    let ecs = server.state.ecs();
    let ability_map = ecs.read_resource::<AbilityMap>();
    let msm = ecs.read_resource::<MaterialStatManifest>();
    let mut invs = ecs.write_storage::<Inventory>();
    let mut inv = invs
        .get_mut(target)
        .ok_or_else(|| Content::Plain("No inventory.".to_owned()))?;
    for (item, count) in items {
        let def = Arc::<ItemDef>::load_expect_cloned(item);
        let _ = inv.remove_item_amount(&def, *count, &ability_map, &msm);
    }
    Ok(())
}

fn sky_give_items(server: &mut Server, target: EcsEntity, items: &[(&str, u32)]) {
    for (item_id, count) in items {
        if let Ok(mut item) = Item::new_from_asset(item_id) {
            let _ = item.set_amount(*count);
            let _ = server
                .state
                .ecs()
                .write_storage::<Inventory>()
                .get_mut(target)
                .map(|mut inv| inv.push(item));
        }
    }
}

fn handle_sky(
    server: &mut Server,
    client: EcsEntity,
    target: EcsEntity,
    args: Vec<String>,
    action: &ServerChatCommand,
) -> CmdResult<()> {
    no_sudo(client, target)?;
    can_send_message(target, server)?;
    let sub = args.first().map(String::as_str).unwrap_or("");
    let time_now = server.state.ecs().read_resource::<Time>().0;
    match sub {
        "shop" => {
            let state = server.state.ecs().read_resource::<crate::sys::sky_caves::SkyCaveState>();
            let ship = state
                .airship
                .ok_or_else(|| Content::Plain("Build the dock and board the airship first.".to_owned()))?;
            let mut lines = Vec::new();
            for upg in common::sky_caves::AIRSHIP_UPGRADES {
                let owned = match upg.id {
                    "bigger_hold" => ship.hold,
                    "better_lift" => ship.lift,
                    "storm_lantern" => ship.lantern,
                    "sky_harpoon" => ship.harpoon,
                    _ => false,
                };
                lines.push(format!("{} [{}] costs {} x{}", upg.name, if owned { "owned" } else { "for sale" }, upg.cost_count, upg.cost_item));
            }
            server.notify_client(
                target,
                ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(lines.join("; "))),
            );
            Ok(())
        }
        "upgrade" => {
            let id = args.get(1).map(String::as_str).unwrap_or("");
            let upg = common::sky_caves::airship_upgrade(id)
                .ok_or_else(|| Content::Plain("Unknown airship upgrade.".to_owned()))?;
            let has_ship = server
                .state
                .ecs()
                .read_resource::<crate::sys::sky_caves::SkyCaveState>()
                .airship
                .is_some();
            if !has_ship {
                return Err(Content::Plain("Build the dock and board the airship first.".to_owned()));
            }
            sky_take_items(server, target, &[(upg.cost_item, upg.cost_count)])?;
            let changed = {
                let mut state = server
                    .state
                    .ecs_mut()
                    .write_resource::<crate::sys::sky_caves::SkyCaveState>();
                state
                    .airship
                    .as_mut()
                    .is_some_and(|ship| ship.purchase_upgrade(upg.id))
            };
            if !changed {
                return Err(Content::Plain("That upgrade is already fitted or the airship is wrecked.".to_owned()));
            }
            server.notify_client(target, ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(format!("Fitted {} to the airship.", upg.name))));
            Ok(())
        }
        "home" => {
            let stage = args.get(1).map(String::as_str).unwrap_or("claim");
            let island_id = args.get(2).map(String::as_str).unwrap_or("");
            let island = common::sky_caves::sky_island(island_id)
                .ok_or_else(|| Content::Plain("Unknown sky island.".to_owned()))?;
            let costs: &[(&str, u32)] = match stage {
                "claim" => &common::sky_caves::HOME_CLAIM_COST,
                "chest" => &common::sky_caves::HOME_CHEST_COST,
                "bed" => &common::sky_caves::HOME_BED_COST,
                "waystone" => &common::sky_caves::HOME_WAYSTONE_COST,
                _ => return Err(Content::Plain("Unknown home build stage.".to_owned())),
            };
            sky_take_items(server, target, costs)?;
            let (ok, returned) = {
                let mut state = server
                    .state
                    .ecs_mut()
                    .write_resource::<crate::sys::sky_caves::SkyCaveState>();
                let home = state.homes.entry(target).or_default();
                let ok = match stage {
                    "claim" => home.claim(),
                    "chest" => home.build_chest(),
                    "bed" => home.build_bed(),
                    _ => home.build_waystone(),
                };
                let pos = common::sky_caves::sky_home_return_pos(island.id, home);
                (ok, pos)
            };
            if !ok {
                return Err(Content::Plain("Build the earlier home stages first.".to_owned()));
            }
            if let Some(pos) = returned {
                let _ = pos;
            }
            let msg = match stage {
                "claim" => format!("Claimed the {} home plot.", island.name),
                "chest" => format!("Built a chest on the {} home plot.", island.name),
                "bed" => format!("Built a bed on the {} home plot.", island.name),
                _ => format!("Built a waystone on the {} home plot. Travel there with /sky waystone {}.", island.name, island.id),
            };
            server.notify_client(target, ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(msg)));
            Ok(())
        }
        "waystone" => {
            let island_id = args.get(1).map(String::as_str).unwrap_or("");
            let island = common::sky_caves::sky_island(island_id)
                .ok_or_else(|| Content::Plain("Unknown sky island.".to_owned()))?;
            let home_pos = {
                let state = server.state.ecs().read_resource::<crate::sys::sky_caves::SkyCaveState>();
                state.homes.get(&target).and_then(|home| {
                    home.can_return()
                        .then(|| common::sky_caves::sky_home_return_pos(island.id, home))
                        .flatten()
                })
            };
            let mut used_home = home_pos.is_some();
            if home_pos.is_none() {
                sky_take_items(server, target, &[(common::sky_caves::WAYSTONE_ITEM, 1)])?;
                used_home = false;
            }
            let pos = home_pos.unwrap_or([
                island.waystone_pos[0],
                island.waystone_pos[1],
                island.altitude + 2,
            ]);
            server.state.position_mut_reposition(
                target,
                true,
                |current_pos| current_pos.0 = Vec3::new(pos[0] as f32 + 0.5, pos[1] as f32 + 0.5, pos[2] as f32),
                true,
                false,
            )?;
            let _ = used_home;
            server.notify_client(target, ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(format!("Waystone travel to {}.", island.name))));
            Ok(())
        }
        "run" => {
            let route_id = args.get(1).map(String::as_str).unwrap_or("");
            let route = common::sky_caves::trade_route(route_id)
                .ok_or_else(|| Content::Plain("Unknown trade route.".to_owned()))?;
            let (at_dock, cargo) = {
                let state = server.state.ecs().read_resource::<crate::sys::sky_caves::SkyCaveState>();
                let at_dock = state.airship.is_some_and(|ship| ship.docked_at == Some(route.from) || ship.target.is_none());
                (at_dock, true)
            };
            if at_dock {
                sky_take_items(server, target, &[(route.cargo_item, route.cargo_amount)])?;
            }
            let mut state = server
                .state
                .ecs_mut()
                .write_resource::<crate::sys::sky_caves::SkyCaveState>();
            let run = common::sky_caves::join_trade_run(route, time_now, at_dock, cargo, state.trade_run.is_some())
                .map_err(|e| Content::Plain(format!("Cannot join run: {:?}", e)))?;
            state.trade_run = Some(run);
            drop(state);
            let msg = format!("Joined {} for {} coins on arrival.", route.name, route.pay_coins);
            server.notify_client(target, ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(msg)));
            Ok(())
        }
        "pirate" => {
            let what = args.get(1).map(String::as_str).unwrap_or("attack");
            let id = args.get(2).map(String::as_str).unwrap_or("");
            let def = common::sky_caves::sky_pirate(id)
                .ok_or_else(|| Content::Plain("Unknown sky pirate.".to_owned()))?;
            let player_pos = server
                .state
                .ecs()
                .read_storage::<comp::Pos>()
                .get(target)
                .map(|p| p.0);
            let ship_pos = server
                .state
                .ecs()
                .read_resource::<crate::sys::sky_caves::SkyCaveState>()
                .airship
                .map(|s| Vec3::new(s.pos[0], s.pos[1], s.pos[2]));
            let result = {
                let mut state = server
                    .state
                    .ecs_mut()
                    .write_resource::<crate::sys::sky_caves::SkyCaveState>();
                let st = state
                    .pirates
                    .entry(def.id)
                    .or_insert_with(|| common::sky_caves::sky_pirate_state(&def));
                match what {
                    "attack" => {
                        let from = ship_pos.or(player_pos);
                        from.and_then(|p| common::sky_caves::sky_pirate_deck_fire(&def, st, p, 30.0, 18.0))
                            .map(|d| format!("Hit {} for {} hull damage (hull {:.0}).", def.name, d, st.hull))
                            .ok_or_else(|| Content::Plain("Get in airship or deck range, or the pirate is already taken.".to_owned()))
                    }
                    "board" => {
                        let pos = ship_pos.or(player_pos).ok_or_else(|| Content::Plain("No player position.".to_owned()))?;
                        if common::sky_caves::sky_pirate_board(&def, st, pos) {
                            Ok(format!("Boarded {}! Take it with /sky pirate take {}.", def.name, def.id))
                        } else {
                            Err(Content::Plain("Get close and break its hull below half first.".to_owned()))
                        }
                    }
                    "take" => match common::sky_caves::sky_pirate_take(&def, st) {
                        Some(reward) => Ok(format!("Took {}! Loot {} x{} and {} coins.", def.name, reward.item, reward.count, reward.coins)),
                        None => Err(Content::Plain("Board the pirate ship first.".to_owned())),
                    },
                    _ => Err(Content::Plain("Use /sky pirate attack|board|take <id>.".to_owned())),
                }
            };
            let msg = result?;
            if what == "take" {
                if let Some(def) = common::sky_caves::sky_pirate(id) {
                    let reward = {
                        let state = server.state.ecs().read_resource::<crate::sys::sky_caves::SkyCaveState>();
                        state.pirates.get(def.id).and_then(|st| {
                            st.taken.then_some(common::sky_caves::PirateReward {
                                item: def.loot_item,
                                count: def.loot_count,
                                coins: def.bounty_coins,
                            })
                        })
                    };
                    if let Some(reward) = reward {
                        sky_give_items(server, target, &[
                            (reward.item, reward.count),
                            ("common.items.utility.coins", reward.coins),
                        ]);
                    }
                }
            }
            server.notify_client(target, ServerGeneral::server_msg(ChatType::CommandInfo, Content::Plain(msg)));
            Ok(())
        }
        _ => Err(action.help_content()),
    }
}
