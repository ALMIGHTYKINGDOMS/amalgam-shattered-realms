#[cfg(feature = "worldgen")] use std::sync::Arc;

use common::{
    comp::{self, Agent, CharacterActivity, pet::is_mountable},
    consts::{MAX_MOUNT_RANGE, MAX_SPRITE_MOUNT_RANGE},
    event::MountEvent,
    link::Is,
    mounting::{Mounting, Rider, VolumeMounting, VolumePos, VolumeRider},
    uid::Uid,
};
#[cfg(feature = "worldgen")]
use common::{rtsim, uid::IdMaps};
use specs::{Entity as EcsEntity, WorldExt};
use vek::Vec3;

#[cfg(feature = "worldgen")]
use crate::rtsim::RtSim;
use crate::{Server, client::Client, state_ext::StateExt};
use common_net::msg::ServerGeneral;

pub fn within_mounting_range(
    player_position: Option<&comp::Pos>,
    mount_position: Option<&comp::Pos>,
) -> bool {
    match (player_position, mount_position) {
        (Some(ppos), Some(ipos)) => ppos.0.distance_squared(ipos.0) < MAX_MOUNT_RANGE.powi(2),
        _ => false,
    }
}

pub fn handle_mount(server: &mut Server, event: MountEvent) {
    match event {
        MountEvent::MountEntity(rider, mount) => handle_mount_entity(server, rider, mount),
        MountEvent::MountVolume(rider, mount) => handle_mount_volume(server, rider, mount),
        MountEvent::Unmount(rider) => handle_unmount(server, rider),
    }
}

fn handle_mount_entity(server: &mut Server, rider: EcsEntity, mount: EcsEntity) {
    let state = server.state_mut();

    let within_range = {
        let positions = state.ecs().read_storage::<comp::Pos>();
        within_mounting_range(positions.get(rider), positions.get(mount))
    };

    if within_range {
        let uids = state.ecs().read_storage::<Uid>();
        if let (Some(rider_uid), Some(mount_uid)) =
            (uids.get(rider).copied(), uids.get(mount).copied())
        {
            let is_pet_of = |mount, rider_uid| {
                matches!(
                    state
                        .ecs()
                        .read_storage::<comp::Alignment>()
                        .get(mount),
                    Some(comp::Alignment::Owned(owner)) if *owner == rider_uid,
                )
            };

            let can_ride = state
                .ecs()
                .read_storage()
                .get(mount)
                .zip(state.ecs().read_storage().get(mount))
                .is_some_and(|(mount_body, mount_mass)| {
                    is_mountable(
                        mount_body,
                        mount_mass,
                        state.ecs().read_storage().get(rider),
                        state.ecs().read_storage().get(rider),
                    )
                });

            let owned = is_pet_of(mount, rider_uid) || is_pet_of(rider, mount_uid);
            let saddled = state
                .ecs()
                .read_storage::<comp::Stats>()
                .get(mount)
                .is_some_and(|stats| stats.animal_saddled);
            match mount_decision(saddled, owned, can_ride) {
                Ok(()) => {
                    drop(uids);

                    state
                        .ecs()
                        .write_storage::<CharacterActivity>()
                        .get_mut(mount)
                        .map(|mut activity| activity.is_pet_staying = false);

                    state
                        .ecs()
                        .write_storage::<Agent>()
                        .get_mut(mount)
                        .map(|agent| agent.stay_pos = None);

                    let _ = state.link(Mounting {
                        mount: mount_uid,
                        rider: rider_uid,
                    });
                },
                Err(MountRefusal::NoSaddle) => {
                    drop(uids);
                    if let Some(client) = state.ecs().read_storage::<Client>().get(rider) {
                        client.send_fallible(ServerGeneral::server_msg(
                            comp::ChatType::CommandError,
                            comp::Content::Plain(
                                "This horse needs a saddle before you can ride it.".to_string(),
                            ),
                        ));
                    }
                },
                Err(_) => {},
            }
        }
    }
}

fn handle_mount_volume(server: &mut Server, rider: EcsEntity, volume_pos: VolumePos) {
    let state = server.state_mut();

    let mount_mat = volume_pos.get_mount_mat(
        &state.terrain(),
        &state.ecs().read_resource(),
        |e| {
            state
                .read_storage()
                .get(e)
                .copied()
                .zip(state.read_storage().get(e).copied())
        },
        &state.read_storage(),
    );

    if let Some((mat, block)) = mount_mat {
        let mount_pos = mat.mul_point(Vec3::zero());
        let within_range = {
            let positions = state.ecs().read_storage::<comp::Pos>();
            positions.get(rider).is_some_and(|pos| {
                pos.0.distance_squared(mount_pos) < MAX_SPRITE_MOUNT_RANGE.powi(2)
            })
        };

        let maybe_uid = state.ecs().read_storage::<Uid>().get(rider).copied();

        if let Some(rider_uid) = maybe_uid
            && within_range
        {
            let _link_successful = state
                .link(VolumeMounting {
                    pos: volume_pos,
                    block,
                    rider: rider_uid,
                })
                .is_ok();
            #[cfg(feature = "worldgen")]
            if _link_successful {
                let uid_allocator = state.ecs().read_resource::<IdMaps>();
                if let Some(rider_entity) = uid_allocator.uid_entity(rider_uid)
                    && let Some(rider_actor) = state
                        .ecs()
                        .read_storage::<rtsim::ActorId>()
                        .get(rider_entity)
                        .copied()
                    && let Some(volume_pos) = volume_pos.try_map_entity(|uid| {
                        let entity = uid_allocator.uid_entity(uid)?;
                        state.read_storage::<rtsim::ActorId>().get(entity).copied()
                    })
                {
                    state
                        .ecs()
                        .write_resource::<RtSim>()
                        .hook_character_mount_volume(
                            &state.ecs().read_resource::<Arc<world::World>>(),
                            state
                                .ecs()
                                .read_resource::<world::IndexOwned>()
                                .as_index_ref(),
                            volume_pos,
                            rider_actor,
                        );
                }
            }
        }
    }
}

fn handle_unmount(server: &mut Server, rider: EcsEntity) {
    let state = server.state_mut();
    let mount_uid = state
        .ecs()
        .read_storage::<Is<Rider>>()
        .get(rider)
        .map(|r| r.mount);
    state.ecs().write_storage::<Is<Rider>>().remove(rider);
    state.ecs().write_storage::<Is<VolumeRider>>().remove(rider);

    if let Some(mount_uid) = mount_uid
        && let Some(mount) = state.ecs().read_resource::<common::uid::IdMaps>().uid_entity(mount_uid)
    {
        let horse_pos = state.ecs().read_storage::<comp::Pos>().get(mount).map(|p| p.0);
        if let Some(horse_pos) = horse_pos {
            let terrain = state.terrain();
            let free = |x: i32, y: i32| {
                let bx = horse_pos.x.floor() as i32 + x;
                let by = horse_pos.y.floor() as i32 + y;
                let bz = horse_pos.z.floor() as i32;
                let feet = terrain.get(Vec3::new(bx, by, bz)).ok().copied().unwrap_or_default();
                let head = terrain.get(Vec3::new(bx, by, bz + 1)).ok().copied().unwrap_or_default();
                let ground = terrain.get(Vec3::new(bx, by, bz - 1)).ok().copied().unwrap_or_default();
                !feet.is_solid() && !head.is_solid() && ground.is_solid()
            };
            let dry = |x: i32, y: i32| {
                let bx = horse_pos.x.floor() as i32 + x;
                let by = horse_pos.y.floor() as i32 + y;
                let bz = horse_pos.z.floor() as i32;
                !terrain.get(Vec3::new(bx, by, bz)).ok().is_some_and(|b| b.is_liquid())
            };
            let (ox, oy) = pick_unmount_offset(free, dry);
            if let Some(pos) = state.ecs().write_storage::<comp::Pos>().get_mut(rider) {
                pos.0 = Vec3::new(
                    horse_pos.x.floor() + ox as f32 + 0.5,
                    horse_pos.y.floor() + oy as f32 + 0.5,
                    horse_pos.z,
                );
            }
        }
    }
}

/// Pick an offset beside the horse: prefer a free dry block, then free wet, then
/// a fallback neighbour so the rider never stays inside the horse's block.
pub fn pick_unmount_offset(mut free: impl FnMut(i32, i32) -> bool, mut dry: impl FnMut(i32, i32) -> bool) -> (i32, i32) {
    const CANDIDATES: [(i32, i32); 16] = [
        (1, 0), (-1, 0), (0, 1), (0, -1),
        (1, 1), (1, -1), (-1, 1), (-1, -1),
        (2, 0), (-2, 0), (0, 2), (0, -2),
        (2, 1), (-2, 1), (2, -1), (-2, -1),
    ];
    for (x, y) in CANDIDATES {
        if free(x, y) && dry(x, y) {
            return (x, y);
        }
    }
    for (x, y) in CANDIDATES {
        if free(x, y) {
            return (x, y);
        }
    }
    (1, 0)
}

#[cfg(test)]
mod unmount_tests {
    use super::pick_unmount_offset;

    #[test]
    fn unmount_picks_free_dry_block_in_tight_spot() {
        let free = |x: i32, y: i32| !matches!((x, y), (1, 0) | (-1, 0) | (0, 1) | (0, -1) | (1, 1) | (1, -1) | (-1, 1) | (-1, -1));
        let wet = |x: i32, y: i32| (x, y) == (2, 0);
        assert_eq!(pick_unmount_offset(free, |x, y| !wet(x, y)), (0, 2));
    }

    #[test]
    fn unmount_uses_wet_free_block_when_no_dry_exists() {
        let free = |x: i32, y: i32| (x, y) == (1, 0);
        assert_eq!(pick_unmount_offset(free, |_, _| false), (1, 0));
    }
}

/// Why a player cannot mount an animal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountRefusal {
    NoSaddle,
    NotOwner,
    NotMountable,
}

/// Decide if a player may mount an animal. A saddle is required.
pub fn mount_decision(saddled: bool, owned: bool, can_ride: bool) -> Result<(), MountRefusal> {
    if !owned {
        Err(MountRefusal::NotOwner)
    } else if !saddled {
        Err(MountRefusal::NoSaddle)
    } else if !can_ride {
        Err(MountRefusal::NotMountable)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{MountRefusal, mount_decision};

    #[test]
    fn saddled_tamed_horse_mounts() {
        assert_eq!(mount_decision(true, true, true), Ok(()));
    }

    #[test]
    fn unsaddled_horse_refuses_mount() {
        assert_eq!(mount_decision(false, true, true), Err(MountRefusal::NoSaddle));
        assert_eq!(mount_decision(false, false, true), Err(MountRefusal::NotOwner));
    }
}

/// Why a player cannot mount an animal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountRefusal {
    NoSaddle,
    NotOwner,
    NotMountable,
}

/// Decide if a player may mount an animal. A saddle is required.
pub fn mount_decision(saddled: bool, owned: bool, can_ride: bool) -> Result<(), MountRefusal> {
    if !owned {
        Err(MountRefusal::NotOwner)
    } else if !saddled {
        Err(MountRefusal::NoSaddle)
    } else if !can_ride {
        Err(MountRefusal::NotMountable)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{MountRefusal, mount_decision};

    #[test]
    fn saddled_tamed_horse_mounts() {
        assert_eq!(mount_decision(true, true, true), Ok(()));
    }

    #[test]
    fn unsaddled_horse_refuses_mount() {
        assert_eq!(mount_decision(false, true, true), Err(MountRefusal::NoSaddle));
        assert_eq!(mount_decision(false, false, true), Err(MountRefusal::NotOwner));
    }
}
