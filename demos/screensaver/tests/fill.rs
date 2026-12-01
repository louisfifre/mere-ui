//! The circuit's hole filling: a pocket of desktop the black has closed in is eaten from its rim.

use screensaver::variants::entry_variant;
use screensaver::{Entry, Params};

const W: u32 = 960;
const H: u32 = 540;

fn circuit(fill: f32) -> Params {
    let mut p = entry_variant("circuit").unwrap().params();
    p.set("entry_circuit_fill", fill).unwrap();
    p
}

#[test]
fn no_fill_leaves_the_spreads_own_map() {
    for fill in [0.0, -1.0] {
        let e = Entry::new(3, &circuit(fill), W, H);
        assert!(e.pace.fill_map.is_empty(), "fill {fill}");
        // Every grain of one circuit square reads the spread's own map (at roughness 0 the arrival is the map).
        let mut p = circuit(fill);
        p.set("entry_roughness", 0.0).unwrap();
        let e = Entry::new(3, &p, W, H);
        let s = &e.spread;
        for (i, &t) in e.arrivals().iter().enumerate() {
            let (gx, gy) = (i as u32 % e.cols, i as u32 / e.cols);
            let (c, r) = ((gx * e.grain + 1) / s.px, (gy * e.grain + 1) / s.px);
            let share = s.map[(r.min(s.rows - 1) * s.cols + c.min(s.cols - 1)) as usize] as f32 / 65535.0;
            let want = screensaver::curve::read(&e.pace.spread, share) * e.pace.seconds;
            assert!((t - want).abs() < 1e-3, "grain {i}: {t} against {want}");
        }
    }
    // The other styles have none whatever the setting.
    for style in [0.0, 2.0] {
        let mut p = circuit(4.0);
        p.set("entry_style", style).unwrap();
        assert!(Entry::new(3, &p, W, H).pace.fill_map.is_empty(), "style {style}");
    }
}

#[test]
fn a_fill_only_brings_squares_forward_and_never_moves_the_start() {
    for seed in 0..4 {
        let e = Entry::new(seed, &circuit(4.0), W, H);
        let (map, fill) = (&e.spread.map, &e.pace.fill_map);
        assert_eq!(map.len(), fill.len());
        assert!(map.iter().zip(fill).all(|(m, f)| f <= m), "seed {seed}: a square turns later than its map says");
        let moved = map.iter().zip(fill).filter(|(m, f)| f < m).count();
        println!("seed {seed}: {moved} of {} squares brought forward", map.len());
        assert!(moved > 0, "seed {seed}: no pocket at all");
        for (i, &m) in map.iter().enumerate() {
            if m == 0 {
                assert_eq!(fill[i], 0);
            }
        }
        // Faster fills never turn a square later.
        let faster = Entry::new(seed, &circuit(8.0), W, H);
        assert!(faster.pace.fill_map.iter().zip(fill).all(|(a, b)| a <= b), "seed {seed}");
    }
}
