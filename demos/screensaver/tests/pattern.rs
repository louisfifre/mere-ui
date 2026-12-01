//! The grain pattern: spaced points beside the 4 x 4 grid of dots.

use screensaver::curve::{self, Curve};
use screensaver::entry::threshold;
use screensaver::variants::entry_variant;
use screensaver::{Entry, Shade};

const W: u32 = 960;
const H: u32 = 540;

fn spaced(name: &str, seed: u64) -> (Entry, Entry) {
    let mut p = entry_variant(name).unwrap().params();
    let grid = Entry::new(seed, &p, W, H);
    p.set("entry_pattern", 1.0).unwrap();
    (grid, Entry::new(seed, &p, W, H))
}

#[test]
fn the_threshold_is_the_tables_when_spaced_and_the_dithers_otherwise() {
    for (gx, gy) in [(0, 0), (1, 2), (63, 63), (70, 130)] {
        assert_eq!(threshold(true, gx, gy), screensaver::blue::threshold(gx, gy));
        assert_eq!(threshold(false, gx, gy), screensaver::entry::dither(gx, gy));
    }
}

#[test]
fn a_spaced_grain_is_clear_or_black_and_its_arrival_folds_the_darkening_in() {
    for name in ["one-bit", "blob", "circuit"] {
        for seed in [1, 2] {
            let (grid, dots) = spaced(name, seed);
            let p = entry_variant(name).unwrap().params();
            let inverse = Curve::of(&p, "entry_darken_curve").inverse_table();
            assert_eq!((dots.look.bits, dots.look.curve), (1, [1.0; 65]));
            for (i, (&a, &b)) in grid.arrivals().iter().zip(dots.arrivals()).enumerate() {
                let (gx, gy) = (i as u32 % dots.cols, i as u32 / dots.cols);
                let t = screensaver::blue::threshold(gx, gy);
                assert_eq!(b, a + grid.look.darken * curve::read(&inverse, 1.0 - t), "{name} seed {seed}: grain {i}");
            }
            let end = dots.end();
            let mut out = Vec::new();
            for share in [0.1, 0.25, 0.4, 0.5, 0.75, 0.9] {
                dots.paint(share * end, &mut out);
                assert!(out.iter().all(|s| *s == Shade::CLEAR || *s == Shade::BLACK), "{name} seed {seed} at {share}: a grain between");
            }
        }
    }
}

#[test]
fn spaced_dots_keep_the_share_of_black_of_the_grid() {
    for name in ["one-bit", "blob"] {
        for seed in [1, 2] {
            let (grid, dots) = spaced(name, seed);
            let share = |e: &Entry, t: f64| {
                let mut out = Vec::new();
                e.paint(t, &mut out);
                out.iter().filter(|s| **s == Shade::BLACK).count() as f64 / out.len() as f64
            };
            // The same moments for both: the spaced entry ends later, as its black moments are folded into its arrivals.
            for f in [0.25, 0.5, 0.75] {
                let (a, b) = (share(&grid, f * grid.end()), share(&dots, f * grid.end()));
                println!("{name} seed {seed} at {f}: grid {a:.3}, dots {b:.3}");
                assert!((a - b).abs() <= 0.05, "{name} seed {seed} at {f}: {a} against {b}");
            }
        }
    }
}

#[test]
fn the_spaced_pattern_ends_when_its_last_grain_turns_black() {
    // Spaced, the darkening is already in each grain's arrival: the entry must not wait for it a second time.
    for name in ["one-bit", "blob", "circuit", "pressure", "circuit-solid"] {
        for seed in [1, 2] {
            let (grid, spaced) = spaced(name, seed);
            let last = spaced.arrivals().iter().cloned().fold(0.0f32, f32::max) as f64;
            assert!(spaced.end() - last <= 0.06, "{name} seed {seed}: ends {:.3} s after its last grain", spaced.end() - last);
            assert!(spaced.end() <= grid.end() + 0.06, "{name} seed {seed}: spaced ends at {:.3} s, the grid at {:.3} s", spaced.end(), grid.end());
        }
    }
}
