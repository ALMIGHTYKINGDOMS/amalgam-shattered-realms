//! Server runtime state for the hunting loop and secret boss chain.
//!
//! Pure hunt rules live in `common::hunt`. This resource keeps the live
//! targets, carcasses, markers and wake state for each player.

use common::{hunt::HuntState, uid::Uid};
use hashbrown::{HashMap, HashSet};
use vek::Vec3;

#[derive(Clone, Debug, PartialEq)]
pub struct HuntCarcass {
    pub uid: Uid,
    pub beast_id: &'static str,
    pub pos: Vec3<f32>,
    pub skinned: bool,
}

#[derive(Default)]
pub struct HuntRuntime {
    /// Per-player contract progress.
    pub sessions: HashMap<Uid, HuntState>,
    /// The tracked named beast entity for each player's contract.
    pub targets: HashMap<Uid, Uid>,
    /// Slain named beasts that can be skinned.
    pub carcasses: Vec<HuntCarcass>,
    /// Beasts already recorded as dead, to avoid duplicate carcasses.
    pub recorded_dead: HashSet<Uid>,
    /// Player Uids that already got their arena map marker.
    pub marker_sent: HashSet<Uid>,
    /// Secret boss Uids that have already woken.
    pub secret_awake: HashSet<Uid>,
}

impl HuntRuntime {
    pub fn record_carcass(&mut self, uid: Uid, beast_id: &'static str, pos: Vec3<f32>) {
        if self.recorded_dead.insert(uid) {
            self.carcasses.push(HuntCarcass {
                uid,
                beast_id,
                pos,
                skinned: false,
            });
            if self.carcasses.len() > 256 {
                let drop = self.carcasses.len() - 256;
                self.carcasses.drain(0..drop);
            }
        }
    }

    pub fn best_carcass(
        &self,
        beast_id: &str,
        player_pos: Vec3<f32>,
        range: f32,
    ) -> Option<(usize, &HuntCarcass)> {
        self.carcasses
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.skinned && c.beast_id == beast_id)
            .map(|(i, c)| (i, c.pos.distance(player_pos), c))
            .filter(|(_, distance, _)| *distance <= range)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _, c)| (i, c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carcasses_are_recorded_once_and_skinnable_only_in_range() {
        let uid = Uid(std::num::NonZeroU64::new(7).unwrap());
        let mut runtime = HuntRuntime::default();
        let pos = Vec3::new(10.0, 20.0, 3.0);
        runtime.record_carcass(uid, "griffin", pos);
        runtime.record_carcass(uid, "griffin", pos);
        assert_eq!(runtime.carcasses.len(), 1);
        assert!(runtime
            .best_carcass("griffin", pos + Vec3::new(2.0, 0.0, 0.0), 10.0)
            .is_some());
        assert!(runtime
            .best_carcass("griffin", pos + Vec3::new(50.0, 0.0, 0.0), 10.0)
            .is_none());
        assert!(runtime.best_carcass("swamp_hydra", pos, 10.0).is_none());
        runtime.carcasses[0].skinned = true;
        assert!(runtime.best_carcass("griffin", pos, 10.0).is_none());
    }
}
