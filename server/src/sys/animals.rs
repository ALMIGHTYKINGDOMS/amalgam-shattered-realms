use common::{animals::follow_parent_step, comp::{Pos, Stats}};
use common_ecs::{Job, Origin, Phase, System};
use specs::{Entities, Join, ReadStorage, WriteStorage};

/// Ticks stored animal ages and moves babies toward the nearest adult of the same kind.
#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (Entities<'a>, WriteStorage<'a, Stats>, WriteStorage<'a, Pos>);

    const NAME: &'static str = "animals";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(_job: &mut Job<Self>, (entities, mut stats, mut positions): Self::SystemData) {
        const DT: f32 = 0.05;
        let mut list: Vec<(specs::Entity, common::animals::AnimalKind)> = Vec::new();
        for (entity, _stats) in (&entities, &mut stats).join() {
            // Tick growth.
            if let Some(age) = stats.get_mut(entity).and_then(|s| s.animal_age.as_mut()) {
                age.tick(DT);
                if let Some(s) = stats.get_mut(entity) {
                    if let Some(a) = s.animal_age { if a.is_adult() { s.animal_fed = false; } }
                }
                if let Some(st) = stats.get(entity) {
                    if let Some(a) = st.animal_age { list.push((entity, a.kind)); }
                }
            }
        }
        let mut adults: Vec<(specs::Entity, common::animals::AnimalKind, [f32; 3])> = Vec::new();
        for (entity, kind) in &list {
            if let (Some(st), Some(pos)) = (stats.get(*entity), positions.get(*entity)) {
                if st.animal_age.is_some_and(|a| a.is_adult()) {
                    adults.push((*entity, *kind, [pos.0.x, pos.0.y, pos.0.z]));
                }
            }
        }
        let babies: Vec<_> = list.iter().copied().filter(|(e, _)| {
            stats.get(*e).and_then(|s| s.animal_age).is_some_and(|a| a.is_baby())
        }).collect();
        for (baby, kind) in babies {
            let Some(bp) = positions.get(baby) else { continue };
            let baby_pos = [bp.0.x, bp.0.y, bp.0.z];
            let nearest = adults.iter().filter(|(_, k, _)| *k == kind)
                .min_by(|a, b| {
                    let da = (a.2[0]-baby_pos[0]).powi(2)+(a.2[1]-baby_pos[1]).powi(2)+(a.2[2]-baby_pos[2]).powi(2);
                    let db = (b.2[0]-baby_pos[0]).powi(2)+(b.2[1]-baby_pos[1]).powi(2)+(b.2[2]-baby_pos[2]).powi(2);
                    da.total_cmp(&db)
                });
            if let Some((_, _, parent_pos)) = nearest {
                let np = follow_parent_step(baby_pos, *parent_pos, DT);
                if let Some(p) = positions.get_mut(baby) {
                    p.0 = vek::Vec3::new(np[0], np[1], np[2]);
                    let _ = entities;
                }
            }
        }
    }
}
