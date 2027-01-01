use rand::{RngExt, rngs::StdRng, SeedableRng};
use veloren_world::layer::overworld::herd_profile;

#[test]
fn peaceful_herd_size_and_babies_share() {
    let mut rng = StdRng::seed_from_u64(42);
    let mut saw_baby_herd = false;
    for _ in 0..200 {
        let (size, babies) = herd_profile(&mut rng);
        assert!((3..=6).contains(&size), "herd size {size} outside 3..=6");
        assert!(babies >= 1 && babies < size, "babies {babies} not a share of {size}");
        if babies > 0 { saw_baby_herd = true; }
        let _ = rng.random::<u8>();
    }
    assert!(saw_baby_herd);
}

#[test]
fn each_farm_animal_is_in_a_biome_spawn_list() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/world/wildlife/spawn");
    let mut all = String::new();
    fn walk(dir: &std::path::Path, out: &mut String) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { walk(&p, out); }
            else if p.extension().is_some_and(|x| x == "ron") {
                out.push_str(&std::fs::read_to_string(p).unwrap());
                out.push('\n');
            }
        }
    }
    walk(&dir, &mut all);
    for animal in ["cattle", "sheep", "goat", "pig", "chicken"] {
        let id = format!("common.entity.wild.peaceful.{animal}");
        assert!(all.contains(&id), "{id} missing from all biome spawn lists");
    }
}
