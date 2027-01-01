//! Applies player blessings, curses and shrine auras through the buff system.
//!
//! A player who breaks a vow or angers a god loses the blessing and may carry
//! that god's bane as a curse. A shrine block placed in the world gives its
//! god's small blessing to every player near it, so a whole settlement around
//! the shrine is blessed.

use common::{
    comp::{Buffs, Health, Player, Pos},
    faith::{DivineEffect, God},
    resources::Time,
    terrain::TerrainGrid,
    vol::ReadVol,
};
use common_ecs::{Job, Origin, Phase, System};
use specs::{Entities, Join, ReadExpect, ReadStorage, WriteExpect, WriteStorage};
use vek::Vec3;

use crate::faith::FaithManager;

const SHRINE_SCAN_RADIUS: i32 = 5;

#[derive(Default)]
pub struct Sys;

fn apply_if_missing(buffs: &mut Buffs, effect: DivineEffect, now: f64) {
    if !buffs.contains(effect.kind) {
        let buff = effect.to_buff(now);
        buffs.insert(buff, Time(now));
    }
}

/// Find a god whose shrine block is near `pos` in the loaded terrain.
fn shrine_near(pos: Vec3<f32>, terrain: &TerrainGrid) -> Option<God> {
    let center = pos.map(|v| v.floor() as i32);
    for dx in -SHRINE_SCAN_RADIUS..=SHRINE_SCAN_RADIUS {
        for dy in -SHRINE_SCAN_RADIUS..=SHRINE_SCAN_RADIUS {
            for dz in -3..=4 {
                let block_pos = center + Vec3::new(dx, dy, dz);
                let Ok(block) = terrain.get(block_pos) else {
                    continue;
                };
                if let Some(god) = God::ALL.into_iter().find(|god| god.shrine_block() == *block) {
                    return Some(god);
                }
            }
        }
    }
    None
}

impl<'a> System<'a> for Sys {
    type SystemData = (
        WriteExpect<'a, FaithManager>,
        ReadExpect<'a, Time>,
        ReadExpect<'a, TerrainGrid>,
        Entities<'a>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Pos>,
        ReadStorage<'a, Health>,
        WriteStorage<'a, Buffs>,
    );

    const NAME: &'static str = "faith";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (mut faiths, time, terrain, entities, players, positions, healths, mut buffs): Self::SystemData,
    ) {
        let now = time.0;
        let scan_shrines = faiths.shrine_scan_due();
        for (entity, player, pos, health) in
            (&entities, &players, &positions, &healths).join()
        {
            if health.is_dead {
                continue;
            }
            let Some(mut buffs) = buffs.get_mut(entity) else {
                continue;
            };
            let state = faiths.state(player.uuid());
            if let Some(curse) = state.active_curse() {
                apply_if_missing(&mut buffs, curse, now);
            } else if let Some(blessing) = state.active_blessing() {
                apply_if_missing(&mut buffs, blessing, now);
            }
            if scan_shrines
                && let Some(god) = shrine_near(pos.0, &terrain)
            {
                apply_if_missing(&mut buffs, god.blessing(), now);
            }
        }
    }
}
