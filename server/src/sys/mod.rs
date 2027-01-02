pub mod agent;
pub mod animals;
pub mod boss;
pub mod chunk_send;
pub mod delves;
pub mod hearthwake_story;
pub mod realm_combat;
pub mod realm_portals;
pub mod chunk_serialize;
pub mod class_path;
pub mod entity_sync;
pub mod invite_timeout;
pub mod item;
pub mod kingdom;
pub mod loot;
pub mod navy;
pub mod metrics;
pub mod msg;
pub mod mythic_beasts;
pub mod object;
pub mod ocean;
pub mod ocean_bosses;
pub mod ocean_runtime;
pub mod persistence;
pub mod pets;
pub mod sentinel;
pub mod server_info;
pub mod sky_caves;
pub mod subscription;
pub mod survival;
pub mod play;
pub mod tech_era;
pub mod teleporter;
pub mod terrain;
pub mod terrain_sync;
pub mod waypoint;
pub mod wiring;
pub mod villagers;

use common_ecs::{System, dispatch, run_now};
use common_systems::{melee, projectile};
use specs::DispatcherBuilder;
use std::{
    marker::PhantomData,
    time::{Duration, Instant},
};

pub type PersistenceScheduler = SysScheduler<persistence::Sys>;

pub fn add_server_systems(dispatch_builder: &mut DispatcherBuilder) {
    dispatch::<melee::Sys>(dispatch_builder, &[&projectile::Sys::sys_name()]);
    //Note: server should not depend on interpolation system
    dispatch::<agent::Sys>(dispatch_builder, &[]);
    dispatch::<villagers::Sys>(dispatch_builder, &[&agent::Sys::sys_name()]);
    dispatch::<animals::Sys>(dispatch_builder, &[]);
    // `boss::Sys` depends on `terrain::Sys`, so terrain must come first.
    dispatch::<terrain::Sys>(dispatch_builder, &[&msg::terrain::Sys::sys_name()]);
    dispatch::<boss::Sys>(dispatch_builder, &[&terrain::Sys::sys_name()]);
    dispatch::<delves::Sys>(dispatch_builder, &[]);
    dispatch::<hearthwake_story::Sys>(dispatch_builder, &[]);
    dispatch::<realm_combat::Sys>(dispatch_builder, &[&agent::Sys::sys_name()]);
    dispatch::<mythic_beasts::Sys>(dispatch_builder, &[&agent::Sys::sys_name()]);
    dispatch::<realm_portals::Sys>(dispatch_builder, &[]);
    dispatch::<sky_caves::Sys>(dispatch_builder, &[]);
    dispatch::<tech_era::Sys>(dispatch_builder, &[]);
    dispatch::<waypoint::Sys>(dispatch_builder, &[]);
    dispatch::<teleporter::Sys>(dispatch_builder, &[]);
    dispatch::<invite_timeout::Sys>(dispatch_builder, &[]);
    dispatch::<persistence::Sys>(dispatch_builder, &[]);
    dispatch::<class_path::Sys>(dispatch_builder, &[]);
    dispatch::<object::Sys>(dispatch_builder, &[]);
    dispatch::<wiring::Sys>(dispatch_builder, &[]);
    // no dependency, as we only work once per sec anyway.
    dispatch::<chunk_serialize::Sys>(dispatch_builder, &[]);
    // don't depend on chunk_serialize, as we assume everything is done in a SlowJow
    dispatch::<chunk_send::Sys>(dispatch_builder, &[]);
    dispatch::<item::Sys>(dispatch_builder, &[]);
    dispatch::<kingdom::Sys>(dispatch_builder, &[]);
    dispatch::<navy::Sys>(dispatch_builder, &[]);
    dispatch::<survival::Sys>(dispatch_builder, &[]);
    dispatch::<ocean::Sys>(dispatch_builder, &[]);
    dispatch::<ocean_runtime::Sys>(dispatch_builder, &[]);
    dispatch::<ocean_bosses::BoatSys>(dispatch_builder, &[]);
    dispatch::<ocean_bosses::BossSys>(dispatch_builder, &[]);
    dispatch::<play::Sys>(dispatch_builder, &[]);
    dispatch::<server_info::Sys>(dispatch_builder, &[]);
}

pub fn run_sync_systems(ecs: &mut specs::World) {
    // Setup for entity sync
    // If I'm not mistaken, these two could be ran in parallel
    run_now::<sentinel::Sys>(ecs);
    run_now::<subscription::Sys>(ecs);

    // Sync
    run_now::<terrain_sync::Sys>(ecs);
    run_now::<entity_sync::Sys>(ecs);
}

/// Used to schedule systems to run at an interval
pub struct SysScheduler<S> {
    interval: Duration,
    last_run: Instant,
    _phantom: PhantomData<S>,
}

impl<S> SysScheduler<S> {
    pub fn every(interval: Duration) -> Self {
        Self {
            interval,
            last_run: Instant::now(),
            _phantom: PhantomData,
        }
    }

    pub fn should_run(&mut self) -> bool {
        if self.last_run.elapsed() > self.interval {
            self.last_run = Instant::now();

            true
        } else {
            false
        }
    }
}

impl<S> Default for SysScheduler<S> {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(30),
            last_run: Instant::now(),
            _phantom: PhantomData,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build the same server system list as `Server::new`.
    /// Shred panics when a system is added before one of its dependencies, so
    /// this test fails if the list order is wrong.
    #[test]
    fn server_system_list_adds_dependencies_before_dependents() {
        let mut builder = DispatcherBuilder::new();
        common_systems::add_local_systems(&mut builder);
        msg::add_server_systems(&mut builder);
        add_server_systems(&mut builder);
        #[cfg(feature = "worldgen")]
        {
            crate::rtsim::add_server_systems(&mut builder);
            crate::weather::add_server_systems(&mut builder);
        }
        let _dispatcher = builder.build();
    }
}
