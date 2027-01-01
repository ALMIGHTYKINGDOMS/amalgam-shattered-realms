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
