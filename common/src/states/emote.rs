use super::utils::*;
use crate::{
    comp::{CharacterState, InventoryAction, StateUpdate, character_state::OutputEvents},
    player_comm::Emote,
    states::{
        behavior::{CharacterBehavior, JoinData},
        idle,
    },
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Short emote animation state. Returns to idle after the emote duration or
/// when the player starts moving.
#[derive(Copy, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Data {
    pub emote: Emote,
    pub timer: Duration,
    pub max_time: Duration,
}

impl Data {
    pub fn new(emote: Emote) -> Self {
        let max_time = Duration::from_secs_f32(emote.duration_secs());
        Self {
            emote,
            timer: Duration::default(),
            max_time,
        }
    }
}

impl CharacterBehavior for Data {
    fn behavior(&self, data: &JoinData, output_events: &mut OutputEvents) -> StateUpdate {
        let mut update = StateUpdate::from(data);

        handle_orientation(data, &mut update, 10.0, None);
        handle_wield(data, &mut update);
        handle_jump(data, output_events, &mut update, 1.0);

        let timer = self.timer + Duration::from_secs_f32(data.dt.0);
        update.character = if timer >= self.max_time
            || data.physics.on_ground.is_none()
            || data.inputs.move_dir.magnitude_squared() > 0.0
        {
            CharacterState::Idle(idle::Data::default())
        } else {
            CharacterState::Emote(Self {
                emote: self.emote,
                timer,
                max_time: self.max_time,
            })
        };

        update
    }

    fn manipulate_loadout(
        &self,
        data: &JoinData,
        output_events: &mut OutputEvents,
        inv_action: InventoryAction,
    ) -> StateUpdate {
        let mut update = StateUpdate::from(data);
        handle_manipulate_loadout(data, output_events, &mut update, inv_action);
        update
    }

    fn wield(&self, data: &JoinData, _: &mut OutputEvents) -> StateUpdate {
        let mut update = StateUpdate::from(data);
        attempt_wield(data, &mut update);
        update
    }

    fn stand(&self, data: &JoinData, _: &mut OutputEvents) -> StateUpdate {
        let mut update = StateUpdate::from(data);
        update.character = CharacterState::Idle(idle::Data::default());
        update
    }
}
