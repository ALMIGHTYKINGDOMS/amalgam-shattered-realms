//! Server-side player faith state: vows, curses and sin bindings.
//!
//! The rules live in `common::faith`. This resource keeps each player's
//! `FaithState` while the server runs.

use std::collections::HashMap;

use common::{
    faith::{FaithEvent, FaithState, God, Sin, SinOutcome, DivinePower},
    uuid::Uuid,
};

#[derive(Default)]
pub struct FaithManager {
    players: HashMap<Uuid, FaithState>,
    /// Tick counter used to scan for placed shrines once per second.
    tick: u64,
}

impl FaithManager {
    pub fn state(&self, player: Uuid) -> FaithState {
        self.players.get(&player).cloned().unwrap_or_default()
    }

    pub fn state_mut(&mut self, player: Uuid) -> &mut FaithState {
        self.players.entry(player).or_default()
    }

    pub fn patron(&self, player: Uuid) -> Option<God> {
        self.players.get(&player).and_then(|state| state.patron)
    }

    /// Dedicate a player to a god. Returns the blessing event.
    pub fn dedicate(&mut self, player: Uuid, god: God) -> FaithEvent {
        self.state_mut(player).dedicate(god)
    }

    /// Break a player's vow to their current patron. Returns the events.
    pub fn break_vow(&mut self, player: Uuid, roll: f32) -> Option<Vec<FaithEvent>> {
        let god = self.state(player).patron?;
        Some(self.state_mut(player).break_vow(god, roll))
    }

    /// Use a god or virtue power against a sin. The sin is never killed.
    pub fn use_power_on_sin(
        &mut self,
        player: Uuid,
        power: DivinePower,
        sin: Sin,
        roll: f32,
        now: f64,
    ) -> SinOutcome {
        self.state_mut(player)
            .use_power_on_sin(power, sin, roll, now)
    }

    /// True every ~30 ticks so shrine scans run about once per second.
    pub fn shrine_scan_due(&mut self) -> bool {
        let due = self.tick % 30 == 0;
        self.tick = self.tick.wrapping_add(1);
        due
    }
}
