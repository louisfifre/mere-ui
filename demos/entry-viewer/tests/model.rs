use entry_viewer::model::Model;
use screensaver::params::{ENTRY_SETTINGS, Kind};
use screensaver::variants::ENTRY_VARIANTS;
use screensaver::{Entry, Params};

const SCREEN: (u32, u32) = (320, 180);

fn same(m: &mut Model, what: &str) {
    let fresh = Entry::new(m.seed, &m.params, m.screen.0, m.screen.1);
    let e = m.entry();
    assert_eq!(e.arrivals(), fresh.arrivals(), "{what}: arrivals");
    assert!(e.spread == fresh.spread && e.pace == fresh.pace && e.look == fresh.look, "{what}: spread, pace or look");
}

#[test]
fn entry_after_one_move_equals_a_fresh_entry() {
    for seed in [3u64, 90210] {
        for (pi, v) in ENTRY_VARIANTS.iter().enumerate() {
            for s in ENTRY_SETTINGS.iter() {
                let moves: Vec<Vec<(String, f64)>> = match s.kind {
                    Kind::Number { min, max, .. } => {
                        vec![vec![(s.name.to_string(), min as f64)], vec![(s.name.to_string(), max as f64)]]
                    }
                    Kind::Curve => vec![s.fields().into_iter().zip([0.42, 0.0, 0.58, 1.0]).collect()],
                };
                for mv in moves {
                    let mut m = Model::new(seed, pi, SCREEN);
                    m.entry();
                    for (n, x) in &mv {
                        m.set(n, *x).unwrap();
                    }
                    same(&mut m, &format!("{} / {} / seed {seed} / {mv:?}", v.name, s.name));
                }
            }
        }
    }
}

#[test]
fn circuit_with_several_starts_follows_the_gap() {
    // A gap only matters with more than one start, which no single move from a preset reaches.
    let mut m = Model::new(7, 2, SCREEN);
    m.set("entry_starts", 4.0).unwrap();
    m.entry();
    m.set("entry_start_gap", 0.9).unwrap();
    same(&mut m, "circuit, 4 starts, gap 0.9");
    m.set("entry_style", 0.0).unwrap();
    same(&mut m, "then organic");
    m.seed = 8;
    same(&mut m, "then another seed");
    m.screen = (200, 120);
    same(&mut m, "then another screen");
}

#[test]
fn entry_changed_reports_each_new_entry_once() {
    let mut m = Model::new(1, 0, SCREEN);
    assert!(m.entry_changed());
    assert!(!m.entry_changed());
    m.set("entry_seconds", 3.0).unwrap();
    assert!(m.entry_changed());
    assert!(!m.entry_changed());
}

#[test]
fn a_moved_setting_makes_the_settings_your_own_until_it_is_back() {
    for i in 0..ENTRY_VARIANTS.len() {
        let mut m = Model::new(1, 0, SCREEN);
        m.choose_preset(i);
        assert_eq!(m.preset, i);
        assert!(!m.own_settings());
        let before = m.get("entry_seconds").unwrap();
        m.set("entry_seconds", before + 1.0).unwrap();
        assert!(m.own_settings());
        m.set("entry_seconds", before).unwrap();
        assert!(!m.own_settings());
    }
}

#[test]
fn play_args_parse_back_exactly() {
    let mut m = Model::new(42, 3, SCREEN);
    m.set("entry_seconds", 7.35).unwrap();
    m.set("entry_spread_curve_x1", 0.1).unwrap();
    let args = m.play_args();
    assert_eq!(&args[..3], ["--play", "--seed", "42"]);
    let mut p = Params::default();
    let mut it = args[3..].iter();
    while let Some(flag) = it.next() {
        assert_eq!(flag, "--set");
        let (n, x) = it.next().unwrap().split_once('=').unwrap();
        p.set(n, x.parse().unwrap()).unwrap();
    }
    for f in ENTRY_SETTINGS.iter().flat_map(|s| s.fields()) {
        let back = p.entries().into_iter().find(|(n, _)| *n == f).unwrap().1;
        assert_eq!(m.get(&f), Some(back as f64), "{f}");
    }
}

#[test]
fn an_entry_given_away_is_the_entry_and_the_next_one_still_follows_the_settings() {
    let mut m = Model::new(5, 2, SCREEN);
    let given = m.build();
    let fresh = Entry::new(m.seed, &m.params, m.screen.0, m.screen.1);
    assert_eq!(given.arrivals(), fresh.arrivals());
    // A move that only paces the spread, then one that solves it again: each built entry is a fresh one.
    m.set("entry_seconds", 4.0).unwrap();
    assert_eq!(m.build().arrivals(), Entry::new(m.seed, &m.params, m.screen.0, m.screen.1).arrivals());
    m.set("entry_starts", 3.0).unwrap();
    same(&mut m, "after a build");
}

#[test]
fn the_command_line_starts_the_same_settings_again() {
    let mut m = Model::new(77, 1, SCREEN);
    m.set("entry_roughness", 0.3).unwrap();
    m.set("entry_darken_curve_y2", 0.8).unwrap();
    let line = m.command_line();
    let words: Vec<&str> = line.split(' ').collect();
    assert_eq!(&words[..5], ["entry-viewer", "--preset", ENTRY_VARIANTS[1].name, "--seed", "77"]);
    // What `main` does with it: the preset, then each --set over it.
    let mut back = Model::new(77, 1, SCREEN);
    let mut it = words[5..].iter();
    while let Some(flag) = it.next() {
        assert_eq!(*flag, "--set");
        let (n, x) = it.next().unwrap().split_once('=').unwrap();
        back.set(n, x.parse().unwrap()).unwrap();
    }
    assert!(back.params == m.params, "the line gives other settings");
    assert!(back.own_settings());
}

/// Timings for the report: `cargo test -p entry-viewer --release -- --ignored --nocapture`.
#[test]
#[ignore]
fn timings() {
    use screensaver::Spread;
    use std::time::Instant;
    for (w, h) in [(1920, 1080), (3840, 2160)] {
        for i in [0usize, 2] {
            let p = ENTRY_VARIANTS[i].params();
            let t = Instant::now();
            let s = Spread::new(1, &p, w, h);
            let solve = t.elapsed();
            let t = Instant::now();
            let _ = Entry::from_spread(s, &p);
            println!("{w}x{h} {}: Spread::new {solve:?}, Entry::from_spread {:?}", ENTRY_VARIANTS[i].name, t.elapsed());
        }
    }
}
