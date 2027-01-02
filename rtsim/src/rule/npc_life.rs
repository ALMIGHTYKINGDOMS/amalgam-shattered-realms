use crate::{RtState, Rule, RuleError, event::{EventCtx, OnTick}, living::tick_living};
use common::villagers::hour_from_time_of_day;

pub struct NpcLife;

impl Rule for NpcLife {
    fn start(rtstate: &mut RtState) -> Result<Self, RuleError> {
        rtstate.bind(on_tick);
        Ok(Self)
    }
}

fn on_tick(ctx: EventCtx<NpcLife, OnTick>) {
    let data = &mut *ctx.state.data_mut();
    let hour = hour_from_time_of_day(ctx.event.time_of_day.0);
    tick_living(data, hour);
}
