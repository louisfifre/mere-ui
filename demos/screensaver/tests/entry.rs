use screensaver::variants::{ENTRY_VARIANTS, VARIANTS, entry_variant};
use screensaver::{Entry, Grain, Params, Saver, Shade, Side};

const W: u32 = 960;
const H: u32 = 540;

fn states(e: &Entry, t: f64) -> Vec<Grain> {
    (0..e.arrivals().len()).map(|i| e.state(t, i)).collect()
}

fn painted(e: &Entry, t: f64) -> Vec<Shade> {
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
    assert_eq!(e.places().len(), 1920 * 1080);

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
    let mut several = 0;
    for seed in 0..40 {
        let e = Entry::new(seed, &p, W, H);
        if !seen.contains(&e.side) {
            seen.push(e.side);
        }
        several += (e.drawn.starts > 1) as u32;
        // Early means just after the first grain turns: the detail and speckle delays shift the whole start a little.
        let first = e.arrivals().iter().cloned().fold(f32::INFINITY, f32::min) as f64;
        let (cols, rows) = (e.cols as usize, e.rows as usize);
        let reached: Vec<(usize, usize)> = states(&e, first + 0.02 * e.drawn.seconds as f64)
            .iter()
            .enumerate()
            .filter(|(_, s)| **s != Grain::Desktop)
            .map(|(i, _)| (i % cols, i / cols))
            .collect();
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
    // The later starting places must really happen, or the test above proves nothing about them.
    assert!(several >= 10, "only {several} of 40 seeds have more than one starting place");
}

#[test]
fn the_entry_only_grows_and_only_darkens() {
    // Small, so that every variant can be stepped through at 30 steps a second in a debug build.
    let (w, h) = (480, 270);
    for v in &ENTRY_VARIANTS {
        let p = v.params();
        let s = Saver::new(3, &p, w, h);
        let e = s.entry();
        let end = s.entry_end();
        let mut was = vec![false; e.arrivals().len()];
        let mut alpha = vec![0u8; e.arrivals().len()];
        let mut counts = Vec::new();
        let steps = (end * 30.0).ceil() as usize;
        for k in 0..=steps {
            let t = (k as f64 / 30.0).min(end);
            let mut n = 0;
            for (i, (g, sh)) in states(e, t).iter().zip(painted(e, t)).enumerate() {
                let on = *g != Grain::Desktop;
                assert!(on || !was[i], "{}: square {i} back to the desktop at t = {t}", v.name);
                assert!(sh.alpha >= alpha[i], "{}: square {i} lets more desktop through at t = {t}", v.name);
                assert!(!on || sh.alpha == 255, "{}: square {i} reached but not opaque at t = {t}", v.name);
                was[i] = on;
                alpha[i] = sh.alpha;
                n += on as usize;
            }
            counts.push(n);
        }
        // Every window of one second must hold a strict growth, until everything is covered.
        let full = e.arrivals().len();
        for k in 0..counts.len().saturating_sub(30) {
            if counts[k] < full {
                assert!(counts[k + 30] > counts[k], "{}: no growth between steps {k} and {}", v.name, k + 30);
            }
        }
    }
}

#[test]
fn the_entry_ends_all_black() {
    for v in &ENTRY_VARIANTS {
        let p = v.params();
        for seed in 0..10 {
            let s = Saver::new(seed, &p, W, H);
            let e = s.entry();
            assert!(painted(e, s.entry_end()).iter().all(|g| *g == Shade::BLACK), "{} seed {seed}: not all black at the end", v.name);
            assert!(states(e, s.entry_end()).iter().all(|g| *g == Grain::Black), "{} seed {seed}: a grain not black", v.name);
            let half = 0.5 * e.drawn.seconds as f64;
            assert!(states(e, half).contains(&Grain::Desktop), "{} seed {seed}: everything reached at half time", v.name);
        }
    }
}

#[test]
fn the_reference_keeps_the_first_entry_s_two_states() {
    let p = Params::default();
    let e = Entry::new(6, &p, W, H);
    for k in 0..200 {
        let since = -1.0 + k as f32 * 0.01;
        let s = e.look.shade(since, 0.5, 0.5);
        let want = if since < 0.0 {
            Shade::CLEAR
        } else if since < 0.3 {
            Shade { alpha: 255, grey: 60 }
        } else {
            Shade::BLACK
        };
        assert_eq!(s, want, "at {since} s from the front");
    }
}

/// The distinct shades one grain passes through, sampled at 60 a second from 3 s before its arrival to black.
fn levels(e: &Entry, i: usize) -> usize {
    let a = e.arrivals()[i] as f64;
    let mut seen: Vec<Shade> = Vec::new();
    let mut t = a - 3.0;
    while t <= e.end() {
        let s = e.shade(t, i);
        if !seen.contains(&s) {
            seen.push(s);
        }
        t += 1.0 / 60.0;
    }
    seen.len()
}

#[test]
fn a_grain_passes_through_many_levels() {
    // Measured on 2026-12-01: 3 for the reference (desktop, grey, black); 80 to 170 for the smooth
    // variants, 6 for one grain of the dithered one.
    for v in &ENTRY_VARIANTS[1..] {
        let e = Entry::new(2, &v.params(), W, H);
        let i = e.arrivals().len() / 2 + e.cols as usize / 2;
        let n = levels(&e, i);
        println!("{}: {n} levels for the middle grain", v.name);
        if v.name == "dithered" {
            // One grain steps through few greys; the depth is in the texture of the band, so it is counted across
            // the grains on their ramp at one moment.
            let t = 0.5 * e.drawn.seconds as f64;
            let mut greys: Vec<u8> = painted(&e, t).iter().filter(|s| s.alpha == 255).map(|s| s.grey).collect();
            greys.sort();
            greys.dedup();
            assert!(n >= 5 && greys.len() >= 5, "{}: {n} levels, {} greys in the band", v.name, greys.len());
        } else {
            assert!(n >= 40, "{}: only {n} levels", v.name);
        }
    }
    let e = Entry::new(2, &Params::default(), W, H);
    assert_eq!(levels(&e, e.arrivals().len() / 2), 3);
}

#[test]
fn entry_variants_change_the_look_only() {
    for v in ENTRY_VARIANTS.iter().chain(VARIANTS.iter()) {
        for seed in [0, 9] {
            let (a, b) = (Entry::new(seed, &Params::default(), W, H), Entry::new(seed, &v.params(), W, H));
            assert_eq!(a.arrivals(), b.arrivals(), "{} seed {seed}: the arrival map changed", v.name);
            assert_eq!(a.places(), b.places(), "{} seed {seed}: the place values changed", v.name);
        }
    }
    assert!(entry_variant("long-ramp").is_some() && entry_variant("no-such-entry").is_none());
}

#[test]
fn same_seed_same_map() {
    let p = Params::default();
    let a = Entry::new(4, &p, W, H);
    let b = Entry::new(4, &p, W, H);
    assert_eq!(a.arrivals(), b.arrivals());
    assert_eq!(a.places(), b.places());
    assert_eq!((&a.drawn, &a.look), (&b.drawn, &b.look));
}

/// Share of grains reached at moments more than `gap` seconds apart in the two maps.
fn apart(a: &Entry, b: &Entry, gap: f32) -> f32 {
    let n = a.arrivals().iter().zip(b.arrivals()).filter(|(x, y)| (*x - *y).abs() > gap).count();
    n as f32 / a.arrivals().len() as f32
}

#[test]
fn different_seeds_give_clearly_different_maps() {
    // Measured on 2026-12-01 over seeds 0 to 23, each against the next: the share of grains reached more than
    // one second apart is 23 % at the least (two seeds that start on the same side) and 58 % on average.
    let p = Params::default();
    let maps: Vec<Entry> = (0..24).map(|s| Entry::new(s, &p, W, H)).collect();
    let shares: Vec<f32> = maps.windows(2).map(|w| apart(&w[0], &w[1], 1.0)).collect();
    let least = shares.iter().cloned().fold(1.0f32, f32::min);
    let mean = shares.iter().sum::<f32>() / shares.len() as f32;
    println!("grains more than 1 s apart: least {:.0} %, mean {:.0} %", least * 100.0, mean * 100.0);
    assert!(least >= 0.15, "two seeds share most of their map: {:.0} % apart", least * 100.0);
    assert!(mean >= 0.4, "seeds are too alike on average: {:.0} % apart", mean * 100.0);
    // The drawn values move within their ranges.
    let secs: Vec<f32> = maps.iter().map(|e| e.drawn.seconds).collect();
    let (lo, hi) = (secs.iter().cloned().fold(f32::MAX, f32::min), secs.iter().cloned().fold(0.0, f32::max));
    assert!(lo >= p.entry_seconds_min && hi <= p.entry_seconds_max && hi - lo > 0.5 * (p.entry_seconds_max - p.entry_seconds_min));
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
