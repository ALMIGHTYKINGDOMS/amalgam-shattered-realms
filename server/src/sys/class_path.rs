//! Grants class points from skill points earned by characters.

use common::comp::{ClassPath, SkillSet};
use common_ecs::{Job, Origin, Phase, System};
use specs::{Entities, Join, ReadStorage, WriteStorage};

#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        ReadStorage<'a, SkillSet>,
        WriteStorage<'a, ClassPath>,
    );

    const NAME: &'static str = "class_path_points";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (entities, skill_sets, mut class_paths): Self::SystemData,
    ) {
        for (entity, skill_set) in (&entities, &skill_sets).join() {
            let Some(mut class_path) = class_paths.get_mut(entity) else {
                continue;
            };
            if class_path.path.is_none() {
                continue;
            }
            let total_earned_sp: u32 = skill_set
                .skill_groups()
                .map(|group| u32::from(group.earned_sp))
                .sum();
            class_path.claim_class_points(total_earned_sp);
        }
    }
}
