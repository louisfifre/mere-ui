use screensaver::{Entry, Grain, Params, Saver, Side};

const W: u32 = 960;
const H: u32 = 540;

fn painted(e: &Entry, t: f64) -> Vec<Grain> {
    let mut out = Vec::new();
    e.paint(t, &mut out);
    out
}

#[test]
fn the_grain_is_set_in_device_pixels() {
    let mut p = Params::default();
    assert_eq!(p.entry_grain_px, 2);
    let e = Entry::new(1, &p, 3840, 2160);
    assert_eq!((e.grain, e.cols, e.rows), (p.entry_grain_px, 3840 / p.entry_grain_px, 2160 / p.entry_grain_px));
    assert_eq!((e.cols, e.rows), (1920, 1080));
    assert_eq!(e.arrivals().len(), 1920 * 1080);

    p.set("entry_grain_px", 3.0).unwrap();
    let e = Entry::new(1, &p, 3840, 2160);
    assert_eq!((e.grain, e.cols, e.rows), (3, 1280, 720));

    p.set("entry_grain_px", 9.0).unwrap();
    let e = Entry::new(1, &p, 3840, 2160);
    assert_eq!((e.grain, e.cols, e.rows), (4, 960, 540));

    // `set` keeps a count at 1 or more, so a 0 is written to the field directly.
    p.entry_grain_px = 0;
    let e = Entry::new(1, &p, 3840, 2160);
    assert_eq!((e.grain, e.cols, e.rows), (1, 3840, 2160));
}

#[test]
fn the_entry_starts_from_one_place_on_one_side() {
    let p = Params::default();
    let mut seen = Vec::new();
    for seed in 0..40 {
        let e = Entry::new(seed, &p, W, H);
        if !seen.contains(&e.side) {
            seen.push(e.side);
        }
        // Early means just after the first grain turns: the detail and speckle delays shift the whole start a little.
        let first = e.arrivals().iter().cloned().fold(f32::INFINITY, f32::min) as f64;
        let states = painted(&e, first + 0.02 * p.entry_seconds as f64);
        let (cols, rows) = (e.cols as usize, e.rows as usize);
        let reached: Vec<(usize, usize)> =
            states.iter().enumerate().filter(|(_, s)| **s != Grain::Desktop).map(|(i, _)| (i % cols, i / cols)).collect();
        assert!(!reached.is_empty(), "seed {seed}: nothing reached early");
        let (mut lo, mut hi) = (usize::MAX, 0usize);
        for &(c, r) in &reached {
            let near = match e.side {
                Side::Top => r < rows / 4,
                Side::Bottom => r >= rows - rows / 4,
                Side::Left => c < cols / 4,
                Side::Right => c >= cols - cols / 4,
            };
            assert!(near, "seed {seed}: ({c},{r}) is reached early, far from {:?}", e.side);
            let along = if matches!(e.side, Side::Top | Side::Bottom) { c } else { r };
            lo = lo.min(along);
            hi = hi.max(along);
        }
        let side_len = if matches!(e.side, Side::Top | Side::Bottom) { cols } else { rows };
        assert!(hi - lo + 1 <= side_len / 2, "seed {seed}: the entry spans {} of {side_len} along its side", hi - lo + 1);
    }
    assert_eq!(seen.len(), 4, "sides seen: {seen:?}");
}

#[test]
fn the_entry_only_grows() {
    let p = Params::default();
    let s = Saver::new(3, &p, W, H);
    let e = s.entry();
    let end = s.entry_end();
    let mut was = vec![false; e.arrivals().len()];
    let mut counts = Vec::new();
    let steps = (end * 30.0).ceil() as usize;
    for k in 0..=steps {
        let t = (k as f64 / 30.0).min(end);
        let mut n = 0;
        for (i, g) in painted(e, t).iter().enumerate() {
            let on = *g != Grain::Desktop;
            assert!(on || !was[i], "square {i} back to the desktop at t = {t}");
            was[i] = on;
            n += on as usize;
        }
        counts.push(n);
    }
    // Every window of one second must hold a strict growth, until everything is covered.
    let full = e.arrivals().len();
    for k in 0..counts.len().saturating_sub(30) {
        if counts[k] < full {
            assert!(counts[k + 30] > counts[k], "no growth between steps {k} and {}", k + 30);
        }
    }
}

#[test]
fn the_entry_ends_all_black() {
    let p = Params::default();
    for seed in 0..10 {
        let s = Saver::new(seed, &p, W, H);
        let e = s.entry();
        assert!(painted(e, s.entry_end()).iter().all(|g| *g == Grain::Black), "seed {seed}: not all black at the end");
        assert!(painted(e, 0.5 * p.entry_seconds as f64).contains(&Grain::Desktop), "seed {seed}: everything reached at half time");
    }
}

#[test]
fn same_seed_same_map() {
    let p = Params::default();
    let a = Entry::new(4, &p, W, H);
    let b = Entry::new(4, &p, W, H);
    assert_eq!(a.arrivals(), b.arrivals());
    let c = Entry::new(5, &p, W, H);
    assert_ne!(a.arrivals(), c.arrivals());
}

#[test]
fn no_glyph_before_the_entry_ends() {
    let p = Params::default();
    let s = Saver::new(5, &p, 3840, 2160);
    let end = s.entry_end();
    let mut k = 0;
    while (k as f64) * 0.1 < end {
        assert_eq!(s.frame(k as f64 * 0.1).lit(), 0, "a glyph at step {k}");
        k += 1;
    }
}
