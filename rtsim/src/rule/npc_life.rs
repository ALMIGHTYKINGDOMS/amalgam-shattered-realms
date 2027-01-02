use crate::{
    RtState, Rule, RuleError,
    event::{EventCtx, OnTick},
    life_sim::advance_life_day,
    living::tick_living,
};
use common::villagers::hour_from_time_of_day;

pub struct NpcLife {
    last_hour: Option<f32>,
}

impl Rule for NpcLife {
    fn start(rtstate: &mut RtState) -> Result<Self, RuleError> {
        rtstate.bind(on_tick);
        Ok(Self { last_hour: None })
    }
}

fn on_tick(ctx: EventCtx<NpcLife, OnTick>) {
    let hour = hour_from_time_of_day(ctx.event.time_of_day.0);
    let new_day = ctx
        .rule
        .last_hour
        .is_some_and(|last| hour + 0.5 < last);
    ctx.rule.last_hour = Some(hour);
    let data = &mut *ctx.state.data_mut();
    if new_day {
        advance_life_day(data);
    }
    tick_living(data, hour);
}
