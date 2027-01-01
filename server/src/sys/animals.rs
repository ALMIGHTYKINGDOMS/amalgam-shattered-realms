use common::{animals::{AnimalKind, follow_parent_step}, comp::{Pos, Stats}};
use common_ecs::{Job, Origin, Phase, System};
use specs::{Entities, Entity, Join, WriteStorage};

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
        let mut list: Vec<(Entity, AnimalKind)> = Vec::new();
        for (entity, _pos) in (&entities, &positions).join() {
            if let Some(mut st) = stats.get_mut(entity)
                && st.animal_age.is_some()
            {
                if let Some(age) = st.animal_age.as_mut() {
                    age.tick(DT);
                }
                let is_adult = st.animal_age.is_some_and(|a| a.is_adult());
                if is_adult {
                    st.animal_fed = false;
                }
                if let Some(kind) = st.animal_age.map(|a| a.kind) {
                    list.push((entity, kind));
                }
            }
        }
        let mut adults: Vec<(Entity, AnimalKind, [f32; 3])> = Vec::new();
        let mut babies: Vec<(Entity, AnimalKind, [f32; 3])> = Vec::new();
        for (entity, kind) in &list {
            let (Some(st), Some(pos)) = (stats.get(*entity), positions.get(*entity)) else { continue };
            let p = [pos.0.x, pos.0.y, pos.0.z];
            if st.animal_age.is_some_and(|a| a.is_adult()) {
                adults.push((*entity, *kind, p));
            } else {
                babies.push((*entity, *kind, p));
            }
        }
        for (baby, kind, bp) in babies {
            let nearest = adults.iter().filter(|(_, k, _)| *k == kind).min_by(|a, b| {
                let da = (a.2[0]-bp[0]).powi(2)+(a.2[1]-bp[1]).powi(2)+(a.2[2]-bp[2]).powi(2);
                let db = (b.2[0]-bp[0]).powi(2)+(b.2[1]-bp[1]).powi(2)+(b.2[2]-bp[2]).powi(2);
                da.total_cmp(&db)
            });
            if let Some((_, _, parent_pos)) = nearest {
                let np = follow_parent_step(bp, *parent_pos, DT);
                if let Some(p) = positions.get_mut(baby) {
                    p.0 = vek::Vec3::new(np[0], np[1], np[2]);
                }
            }
        }
    }
}
