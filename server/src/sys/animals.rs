use common::{
    comp::Inventory,
    animals::{AnimalKind, follow_parent_step, gallop_speed, tick_gallop_stamina_with_multiplier},
    comp::{Pos, Stats},
    mounting::{Mount, Rider},
    link::Is,
    uid::IdMaps,
    comp::Controller,
};
use common_ecs::{Job, Origin, Phase, System};
use specs::{Entities, Entity, Join, Read, ReadExpect, ReadStorage, WriteStorage};

/// Ticks stored animal ages and moves babies toward the nearest adult of the same kind.
#[derive(Default)]
pub struct Sys;

impl<'a> System<'a> for Sys {
    type SystemData = (
        Entities<'a>,
        WriteStorage<'a, Stats>,
        WriteStorage<'a, Pos>,
        ReadStorage<'a, Is<Mount>>,
        ReadStorage<'a, Is<Rider>>,
        ReadStorage<'a, Controller>,
        ReadStorage<'a, Inventory>,
        ReadExpect<'a, IdMaps>,
    );

    const NAME: &'static str = "animals";
    const ORIGIN: Origin = Origin::Server;
    const PHASE: Phase = Phase::Create;

    fn run(
        _job: &mut Job<Self>,
        (entities, mut stats, mut positions, is_mounts, is_riders, controllers, inventories, id_maps): Self::SystemData,
    ) {
        const DT: f32 = 0.05;
        // Lodestone full set slows the wearer's real movement speed.
        let mut speed_changes: Vec<(Entity, Option<f32>)> = Vec::new();
        for (entity, inv, st) in (&entities, &inventories, &stats).join() {
            if is_mounts.get(entity).is_none() {
                let mult = common::combat::equipped_armor_set(inv)
                    .map(common::combat::set_move_speed_multiplier)
                    .unwrap_or(1.0);
                if mult < 1.0 {
                    speed_changes.push((entity, Some(mult)));
                } else if (st.move_speed_modifier - 0.85).abs() < 0.001 {
                    speed_changes.push((entity, None));
                }
            }
        }
        for (entity, mult) in speed_changes {
            if let Some(mut st) = stats.get_mut(entity) {
                match mult {
                    Some(mult) => st.move_speed_modifier = st.move_speed_modifier.min(mult),
                    None => st.move_speed_modifier = 1.0,
                }
            }
        }
        let mut list: Vec<(Entity, AnimalKind)> = Vec::new();
        for (entity, _pos) in (&entities, &positions).join() {
            // Mounted horses tick gallop stamina. Sprinting is read from the rider
            // later; for now only mounted horses use the stamina path.
            if is_mounts.get(entity).is_some() {
                let (sprinting, recovery_mult) = (&entities, &is_riders, &controllers)
                    .join()
                    .find_map(|(rider, r, c)| {
                        if id_maps.uid_entity(r.mount) == Some(entity) {
                            let mult = inventories
                                .get(rider)
                                .and_then(|inv| common::combat::equipped_armor_set(inv))
                                .map(common::combat::set_stamina_recovery_multiplier)
                                .unwrap_or(1.0);
                            Some((c.inputs.sprinting, mult))
                        } else {
                            None
                        }
                    })
                    .unwrap_or((false, 1.0));
                if let Some(mut st) = stats.get_mut(entity) {
                    tick_mounted_horse_with_recovery(&mut *st, true, sprinting, DT, recovery_mult);
                }
            }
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

/// Tick a mounted horse's gallop stamina and set its movement speed modifier.
/// Returns the speed multiplier applied (1.0 walking, or the gallop boost).
pub fn tick_mounted_horse(stats: &mut Stats, mounted: bool, sprinting: bool, dt: f32) -> f32 {
    tick_mounted_horse_with_recovery(stats, mounted, sprinting, dt, 1.0)
}

pub fn tick_mounted_horse_with_recovery(
    stats: &mut Stats,
    mounted: bool,
    sprinting: bool,
    dt: f32,
    recovery_multiplier: f32,
) -> f32 {
    if !mounted {
        return 1.0;
    }
    let _galloping = tick_gallop_stamina_with_multiplier(
        &mut stats.animal_stamina,
        &mut stats.animal_gallop_exhausted,
        sprinting,
        dt,
        recovery_multiplier,
    );
    let mult = gallop_speed(1.0, stats.animal_stamina, stats.animal_gallop_exhausted, sprinting);
    stats.move_speed_modifier = mult;
    mult
}

#[cfg(test)]
mod tests {
    use super::tick_mounted_horse;
    use common::{animals::{MAX_STAMINA, GALLOP_SPEED_MULTIPLIER}, comp::{Content, Stats, body::Body}};

    fn horse() -> Stats {
        let mut s = Stats::new(Content::Plain("Horse".into()), Body::default());
        s.animal_stamina = MAX_STAMINA;
        s.animal_saddled = true;
        s
    }

    #[test]
    fn mounted_sprinting_drains_stamina_and_boosts_speed() {
        let mut h = horse();
        let m = tick_mounted_horse(&mut h, true, true, 1.0);
        assert!(h.animal_stamina < MAX_STAMINA);
        assert!((m - GALLOP_SPEED_MULTIPLIER).abs() < 0.001);
    }

    #[test]
    fn mounted_walking_restores_stamina() {
        let mut h = horse();
        h.animal_stamina = 40.0;
        let m = tick_mounted_horse(&mut h, true, false, 1.0);
        assert!(h.animal_stamina > 40.0);
        assert_eq!(m, 1.0);
    }

    #[test]
    fn exhausted_horse_stays_slow() {
        let mut h = horse();
        h.animal_stamina = 0.0;
        h.animal_gallop_exhausted = true;
        let m = tick_mounted_horse(&mut h, true, true, 0.5);
        assert_eq!(m, 1.0);
    }
}
