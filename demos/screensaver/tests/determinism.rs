use screensaver::{Params, Saver};

#[test]
fn same_inputs_give_the_same_frame() {
    let p = Params::default();
    let a = Saver::new(7, &p, 3840, 2160);
    let b = Saver::new(7, &p, 3840, 2160);
    let end = a.entry_end();
    for t in [0.0, 1.3, 5.9, end, end + 3.7, 61.2, 3600.5] {
        assert_eq!(a.frame(t), b.frame(t), "frames differ at t = {t}");
    }
}

#[test]
fn another_seed_gives_another_frame() {
    let p = Params::default();
    let a = Saver::new(7, &p, 3840, 2160);
    let b = Saver::new(8, &p, 3840, 2160);
    let t = a.entry_end() + 10.0;
    assert_ne!(a.frame(t), b.frame(t));
}
