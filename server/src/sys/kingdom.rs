//! Daily kingdom farm yield tick.

use common::{
    comp::Player,
    resources::TimeOfDay,
};
use common_ecs::{Job, Origin, Phase, System};
use specs::{ReadExpect, ReadStorage, WriteExpect};

use crate::{client::Client, kingdom::{KingdomManager, broadcast_kingdom_views}};

const DAY_SECONDS: f64 = 86_400.0;

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        WriteExpect<'a, KingdomManager>,
        ReadExpect<'a, TimeOfDay>,
        ReadStorage<'a, Player>,
        ReadStorage<'a, Client>,
    );

    const NAME: &'static str = "kingdom";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (mut kingdoms, time_of_day, players, clients): Self::SystemData,
    ) {
        let day = (time_of_day.0 / DAY_SECONDS).floor().max(0.0) as u64;
        let (advanced, _reports) = kingdoms.process_day(day);
        if advanced {
            broadcast_kingdom_views(&kingdoms, &players, &clients);
        }
    }
}
