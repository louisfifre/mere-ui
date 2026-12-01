use screensaver::curve::{self, Curve};
use screensaver::entry::dither;
use screensaver::params::{ENTRY_SETTINGS, Kind};
use screensaver::variants::{ENTRY_VARIANTS, VARIANTS, entry_variant};
use screensaver::{Entry, Grain, Look, Params, Place, STARTS_MAX, Saver, Shade, Spread, Style};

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

/// The range a number setting's slider covers.
fn range_of(name: &str) -> (f32, f32) {
    match ENTRY_SETTINGS.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no setting {name}")).kind {
        Kind::Number { min, max, .. } => (min, max),
        Kind::Curve => panic!("{name} is a curve"),
    }
}

fn look_of(p: &Params) -> Look {
    Look::new(p)
}

/// Sets a curve setting's four fields.
fn set_curve(p: &mut Params, name: &str, c: [f32; 4]) {
    for (k, v) in ["x1", "y1", "x2", "y2"].iter().zip(c) {
        p.set(&format!("{name}_{k}"), v).unwrap();
    }
}

/// Curves at the ends of what a person can set: linear, a start as fast as it gets, a start as slow as it gets,
/// a step in the middle, and the presets' own.
const CURVES: [[f32; 4]; 6] = [
    [0.0, 0.0, 1.0, 1.0],
    [0.0, 1.0, 0.0, 1.0],
    [1.0, 0.0, 1.0, 0.0],
    [1.0, 0.0, 0.0, 1.0],
    [0.5, 0.85, 0.85, 1.0],
    [0.55, 0.05, 0.9, 0.55],
];

/// The defaults, every entry variant, and the ends of the sliders: the darkening's time and curve at one bit and
/// at eight, the spread's curve, four starting places, the most wobble and roughness. What the guarantees must
/// hold over.
fn settings() -> Vec<(String, Params)> {
    let mut all: Vec<(String, Params)> = vec![("defaults".into(), Params::default())];
    all.extend(ENTRY_VARIANTS.iter().map(|v| (v.name.to_string(), v.params())));
    let (d0, d1) = range_of("entry_darken_seconds");
    for (k, c) in CURVES.iter().enumerate().take(4) {
        for (darken, bits) in [(d0, 1.0), (d1, 8.0)] {
            let mut p = entry_variant("blob").unwrap().params();
            set_curve(&mut p, "entry_darken_curve", *c);
            set_curve(&mut p, "entry_spread_curve", CURVES[3 - k]);
            p.set("entry_darken_seconds", darken).unwrap();
            p.set("entry_bits", bits).unwrap();
            all.push((format!("darken {darken} s on {c:?}, {bits} bits"), p));
        }
    }
    for style in [0.0, 1.0, 2.0] {
        let mut p = entry_variant("one-bit").unwrap().params();
        for (n, v) in [("entry_style", style), ("entry_starts", STARTS_MAX as f32), ("entry_wobble", 1.0), ("entry_roughness", 2.0), ("entry_start_gap", 0.0)] {
            p.set(n, v).unwrap();
        }
        all.push((format!("style {style}, four starts at once, most wobble and roughness"), p));
    }
    all
}

#[test]
fn every_setting_is_one_value_with_one_sentence() {
    let mut p = Params::default();
    let names: Vec<&str> = p.entries().iter().map(|(n, _)| *n).collect();
    for (k, s) in ENTRY_SETTINGS.iter().enumerate() {
        assert!(ENTRY_SETTINGS[..k].iter().all(|o| o.name != s.name), "{} twice", s.name);
        assert!(s.sentence.len() > 30 && s.sentence.ends_with('.') && !s.label.is_empty(), "{}: no plain sentence", s.name);
        assert!(!s.name.ends_with("_min") && !s.name.ends_with("_max"), "{}: a pair, not one value", s.name);
        for f in s.fields() {
            let v = p.entries().into_iter().find(|(n, _)| *n == f).map(|(_, v)| v).unwrap_or_else(|| panic!("{f} is not a parameter"));
            match s.kind {
                Kind::Number { min, max, step } => {
                    assert!(min <= v && v <= max && step > 0.0, "{f}: default {v} outside {min}..{max}");
                    p.set(&f, max).unwrap();
                }
                Kind::Curve => assert!((0.0..=1.0).contains(&v), "{f}: default {v} outside 0..1"),
            }
        }
    }
    // No parameter of the entry is a pair any more.
    assert!(names.iter().all(|n| !(n.starts_with("entry_") && (n.ends_with("_min") || n.ends_with("_max")) && !n.starts_with("entry_circuit_run"))), "{names:?}");
    // The two main settings first, at their defaults: one bit, 2 px.
    assert_eq!((ENTRY_SETTINGS[0].name, ENTRY_SETTINGS[1].name), ("entry_bits", "entry_grain_px"));
    let d = Params::default();
    assert_eq!((d.entry_bits, d.entry_grain_px, d.entry_starts), (1, 2, 1));
}

#[test]
fn a_curve_never_runs_back_and_its_table_holds_the_bezier() {
    // Over a grid of every curve a person can set (each number in steps of 0.125), the table starts at 0, ends at
    // 1 and never goes down. The line between its values stays within 0.07 of the true Bezier wherever the curve
    // is no steeper than 4 at that place (measured 0.064 on 2026-12-01, next to the sharpest bends a person can
    // set), and within 0.005 for the presets' curves; a linear curve reads as itself.
    let g: Vec<f32> = (0..=8).map(|k| k as f32 / 8.0).collect();
    let mut worst = 0.0f64;
    for &x1 in &g {
        for &y1 in &g {
            for &x2 in &g {
                for &y2 in &g {
                    let c = Curve { x1, y1, x2, y2 };
                    for t in [c.table(), c.inverse_table()] {
                        assert!(t[0] == 0.0 && t[curve::SAMPLES] == 1.0, "{c:?}");
                        assert!(t.windows(2).all(|w| w[1] >= w[0]), "{c:?}: the table goes down");
                    }
                    // The true curve, densely, in double precision; compared where it is gentle.
                    let t = c.table();
                    let preset = CURVES[4..].iter().any(|p| *p == [x1, y1, x2, y2]);
                    let b = |s: f64, p1: f32, p2: f32| 3.0 * (1.0 - s) * (1.0 - s) * s * p1 as f64 + 3.0 * (1.0 - s) * s * s * p2 as f64 + s * s * s;
                    let pts: Vec<(f64, f64)> = (0..=4000).map(|k| k as f64 / 4000.0).map(|s| (b(s, x1, x2), b(s, y1, y2))).collect();
                    for w in pts.windows(2) {
                        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                        if dx <= 0.0 || dy > 4.0 * dx {
                            continue;
                        }
                        let err = (curve::read(&t, w[0].0 as f32) as f64 - w[0].1).abs();
                        worst = worst.max(err);
                        assert!(!preset || err < 0.005, "{c:?}: {err}");
                    }
                }
            }
        }
    }
    println!("the table departs from the Bezier by {worst:.4} at most where the slope is 4 or less");
    assert!(worst < 0.07, "{worst}");
    let lin = Curve::LINEAR.table();
    for k in 0..=100 {
        let u = k as f32 / 100.0;
        assert!((curve::read(&lin, u) - u).abs() < 1e-6, "linear at {u}");
    }
}

#[test]
fn the_presets_curves_keep_the_former_laws() {
    // One-bit's darkening is the second round's 1 - (1 - x)^1.7 (its bend drawn from 1.4 to 2, at the middle);
    // the circuit's spread is the fourth round's front, whose share of the way c was reached at c^0.7 of its time.
    let one = Look::new(&entry_variant("one-bit").unwrap().params());
    let circuit = Curve::of(&entry_variant("circuit").unwrap().params(), "entry_spread_curve").inverse_table();
    let (mut a, mut b) = (0.0f32, 0.0f32);
    for k in 0..=1000 {
        let x = k as f32 / 1000.0;
        a = a.max((one.opacity(x * one.darken) - (1.0 - (1.0 - x).powf(1.7))).abs());
        b = b.max((curve::read(&circuit, x) - x.powf(0.7)).abs());
    }
    println!("one-bit's darkening within {a:.4} of the power 1.7, the circuit's spread within {b:.4} of the power 0.7");
    assert!(a < 0.005 && b < 0.01, "{a} {b}");
}

#[test]
fn the_grain_is_set_in_device_pixels() {
    let mut p = Params::default();
    let e = Entry::new(1, &p, 3840, 2160);
    assert_eq!((e.grain, e.cols, e.rows), (p.entry_grain_px, 3840 / p.entry_grain_px, 2160 / p.entry_grain_px));
    assert_eq!(e.arrivals().len(), (e.cols * e.rows) as usize);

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
fn the_settings_leave_the_organic_spread_alone() {
    // Moving any setting but the style plays the same spread again; it never solves another one. The circuit's
    // starting places' count is part of its spread (its coarse map is solved from them).
    let mut p = Params::default();
    let a = Spread::new(3, &p, W, H);
    for (n, v) in [("entry_grain_px", 1.0), ("entry_roughness", 2.0), ("entry_bits", 8.0), ("entry_seconds", 2.0), ("entry_starts", 4.0), ("entry_wobble", 1.0), ("entry_start_gap", 0.0), ("entry_darken_seconds", 0.1)] {
        p.set(n, v).unwrap();
    }
    set_curve(&mut p, "entry_spread_curve", [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(a, Spread::new(3, &p, W, H));
    let e = Entry::from_spread(a.clone(), &p);
    assert_eq!(e.arrivals(), Entry::new(3, &p, W, H).arrivals());
}

#[test]
fn the_entry_starts_at_one_drawn_place() {
    // By default one starting place: the grains the front reaches first, within 20 ms of the first, stand within
    // an eighth of the screen of it. Over 40 seeds the places fall on every side, at corners and inside. With four
    // places asked and no gap, each of them is reached at once.
    let mut sides = Vec::new();
    let (mut corners, mut insides) = (0, 0);
    for style in [0.0, 1.0, 2.0] {
        let mut p = Params::default();
        p.set("entry_style", style).unwrap();
        for seed in 0..40 {
            let e = Entry::new(seed, &p, W, H);
            let s = &e.spread;
            assert_eq!((s.starts.len(), e.pace.starts), (STARTS_MAX, 1));
            match s.starts[0].place {
                Place::Side { side, .. } if !sides.contains(&side) => sides.push(side),
                Place::Corner { .. } => corners += 1,
                Place::Inside { .. } => insides += 1,
                _ => {}
            }
            let first = e.arrivals().iter().cloned().fold(f32::INFINITY, f32::min) as f64;
            let near = (W.max(H) / 8) as f32;
            let [sx, sy] = s.starts[0].point;
            for (i, g) in states(&e, first + 0.02).iter().enumerate() {
                if *g == Grain::Desktop {
                    continue;
                }
                let (x, y) = (((i as u32 % e.cols) * e.grain) as f32, ((i as u32 / e.cols) * e.grain) as f32);
                let d = (x - sx).abs().max((y - sy).abs());
                assert!(d <= near, "seed {seed}: a grain reached first {d} px from {:?}", s.starts[0].place);
            }
        }
    }
    assert_eq!(sides.len(), 4, "sides seen: {sides:?}");
    assert!(corners >= 5 && insides >= 10, "{corners} corners, {insides} inside");
    let mut p = Params::default();
    p.set("entry_starts", 4.0).unwrap();
    p.set("entry_start_gap", 0.0).unwrap();
    p.set("entry_roughness", 0.0).unwrap();
    let e = Entry::new(7, &p, W, H);
    for st in &e.spread.starts {
        let (gx, gy) = ((st.point[0] as u32).min(W - 1) / e.grain, (st.point[1] as u32).min(H - 1) / e.grain);
        let t = e.arrivals()[(gy * e.cols + gx) as usize];
        assert!(t < 0.1, "{:?} reached at {t} s", st.place);
    }
}

#[test]
fn the_entry_only_grows_and_only_darkens() {
    // Small, so that every setting can be stepped through at 30 steps a second in a debug build.
    let (w, h) = (480, 270);
    for (name, p) in settings() {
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
                assert!(on || !was[i], "{name}: square {i} back to the desktop at t = {t}");
                assert!(sh.alpha >= alpha[i], "{name}: square {i} lets more desktop through at t = {t}");
                assert!(on || sh.alpha == 0, "{name}: square {i} darkened before the front at t = {t}");
                was[i] = on;
                alpha[i] = sh.alpha;
                n += on as usize;
            }
            counts.push(n);
        }
        // Every window of one second must hold a strict growth, until everything is reached.
        let full = e.arrivals().len();
        for k in 0..counts.len().saturating_sub(30) {
            if counts[k] < full {
                assert!(counts[k + 30] > counts[k], "{name}: no growth between steps {k} and {}", k + 30);
            }
        }
    }
}

#[test]
fn the_entry_ends_all_black() {
    for (name, p) in settings() {
        for seed in 0..4 {
            let s = Saver::new(seed, &p, W, H);
            let e = s.entry();
            assert!(painted(e, s.entry_end()).iter().all(|g| *g == Shade::BLACK), "{name} seed {seed}: not all black at the end");
            assert!(states(e, s.entry_end()).iter().all(|g| *g == Grain::Black), "{name} seed {seed}: a grain not black");
            let early = 0.2 * e.pace.seconds as f64;
            assert!(states(e, early).contains(&Grain::Desktop), "{name} seed {seed}: everything reached at a fifth of the time");
        }
    }
}

#[test]
fn every_setting_starts_on_the_desktop() {
    for (name, p) in settings() {
        for seed in 0..3 {
            let e = Entry::new(seed, &p, W, H);
            assert!(painted(&e, 0.0).iter().all(|s| *s == Shade::CLEAR), "{name} seed {seed}: some desktop is hidden at the start");
        }
    }
}

/// The colour over a desktop of grey `under`, averaged over the 16 spots of the dither: what the eye sees of a
/// 4 x 4 block of grains.
fn block(look: &Look, since: f32, under: f32) -> f32 {
    (0..16u32)
        .map(|b| {
            let s = look.shade(since, dither(b & 3, b >> 2));
            let a = s.alpha as f32 / 255.0;
            under * (1.0 - a) + s.grey as f32 * a
        })
        .sum::<f32>()
        / 16.0
}

/// The most a 4 x 4 block changes, over a black and a white desktop, between two instants `dt` apart, from
/// before the front to just after black.
fn largest_change(look: &Look, dt: f32) -> f32 {
    let mut worst = 0.0f32;
    let mut since = -0.5;
    while since < look.darken + 0.5 {
        for under in [0.0, 255.0] {
            worst = worst.max((block(look, since + dt, under) - block(look, since, under)).abs());
        }
        since += dt / 4.0;
    }
    worst
}

/// Above this, a change from one frame to the next at 60 Hz reads as a step: a tenth of the range.
const STEP: f32 = 25.5;

/// The steepest the darkening goes, in opacity a second.
fn steepest(look: &Look) -> f32 {
    look.curve.windows(2).map(|w| (w[1] - w[0]) * curve::SAMPLES as f32).fold(0.0, f32::max) / look.darken
}

#[test]
fn no_depth_has_a_step_unless_the_darkening_is_steep() {
    // At every depth from one bit to eight, over the curves at the sliders' ends and the darkening's times, with
    // and without the most passage grey, a 4 x 4 block changes by less than a tenth of the range in 1/60 s over a
    // black or a white desktop whenever the curve is never steeper than 4 a second. A steeper one is a step by
    // choice: the blob's sharp line behind its band, the circuit's grains that turn black at once.
    let dt = 1.0 / 60.0;
    let (_, grey) = range_of("entry_passage_grey");
    let mut checked = 0;
    for bits in 1..=8u32 {
        for c in CURVES {
            for darken in [0.5, 1.0, 3.0, 5.0] {
                for passage_grey in [0.0, grey] {
                    let mut p = Params::default();
                    set_curve(&mut p, "entry_darken_curve", c);
                    let look = Look { bits, darken, passage_grey, ..Look::new(&p) };
                    if steepest(&look) > 4.0 {
                        continue;
                    }
                    checked += 1;
                    let worst = largest_change(&look, dt);
                    assert!(worst < STEP, "{bits} bits, {c:?} over {darken} s: a block changes by {worst:.1} levels in 1/60 s");
                }
            }
        }
    }
    assert!(checked > 100, "{checked}");
    for v in &ENTRY_VARIANTS {
        let look = look_of(&v.params());
        println!("{}: steepest {:.1} a second, a 4 x 4 block changes by {:.1} levels at most in 1/60 s", v.name, steepest(&look), largest_change(&look, dt));
    }
}

#[test]
fn the_density_follows_the_curve_at_every_depth() {
    // A 4 x 4 block shows the curve's opacity within 1/32 of one step at any depth: at one bit that is the share
    // of black grains, the density; each bit more halves the step, so the block comes ever closer to the curve.
    // And at one bit, a grain is only ever the desktop or black.
    for v in ["one-bit", "blob"] {
        for bits in 1..=8u32 {
            let look = Look { bits, ..look_of(&entry_variant(v).unwrap().params()) };
            let bound = 1.0 / (32.0 * look.steps()) + 0.5 / 255.0 + 1e-4;
            let mut since = -0.2;
            while since < look.darken + 0.2 {
                let shades: Vec<Shade> = (0..16u32).map(|b| look.shade(since, dither(b & 3, b >> 2))).collect();
                if bits == 1 {
                    assert!(shades.iter().all(|s| *s == Shade::CLEAR || *s == Shade::BLACK), "one bit: a grain neither desktop nor black at {since}");
                }
                let mean = shades.iter().map(|s| s.alpha as f32 / 255.0).sum::<f32>() / 16.0;
                let want = look.opacity(since);
                assert!((mean - want).abs() <= bound, "{v}, {bits} bits: the block shows {mean} for an opacity of {want} at {since}");
                since += 0.002;
            }
        }
    }
}

#[test]
fn a_grain_passes_through_every_level_it_can_show() {
    // One grain sampled at 60 a second: at a depth whose step is larger than the most the curve moves in a frame,
    // it shows every level from the desktop to black; where a frame can cross two levels, at least half of them.
    for bits in 1..=8u32 {
        let look = Look { bits, ..look_of(&Params::default()) };
        let d = dither(1, 2);
        let mut seen: Vec<Shade> = Vec::new();
        let (mut since, mut fastest) = (-0.5f32, 0.0f32);
        while since <= look.darken + 0.5 {
            let s = look.shade(since, d);
            if !seen.contains(&s) {
                seen.push(s);
            }
            fastest = fastest.max(look.opacity(since + 1.0 / 60.0) - look.opacity(since));
            since += 1.0 / 60.0;
        }
        let levels = 1 + look.steps() as usize;
        println!("{bits} bits: {} of {levels} levels", seen.len());
        if fastest < 1.0 / look.steps() {
            assert_eq!(seen.len(), levels, "{bits} bits: a level skipped");
        } else {
            assert!(seen.len() * 2 >= levels, "{bits} bits: only {} of {levels} levels", seen.len());
        }
    }
}

#[test]
fn the_roughness_shakes_the_front_and_0_is_smooth() {
    // How far apart two neighbouring grains are reached, on average: the roughness of the front.
    let shake = |r: f32| {
        let mut p = Params::default();
        p.set("entry_roughness", r).unwrap();
        let e = Entry::new(2, &p, W, H);
        let a = e.arrivals();
        let c = e.cols as usize;
        let pairs: Vec<f32> = (0..a.len()).filter(|i| i % c + 1 < c).map(|i| (a[i + 1] - a[i]).abs()).collect();
        pairs.iter().sum::<f32>() / pairs.len() as f32
    };
    let (none, half, full) = (shake(0.0), shake(0.5), shake(Params::default().entry_roughness));
    println!("neighbours apart: {:.1} ms at 0, {:.1} ms at 0.5, {:.1} ms at the default", none * 1e3, half * 1e3, full * 1e3);
    assert!(none < half && half < full, "{none} {half} {full}");
    // At 0 only the coarse map's slope is left: a few milliseconds from one grain to the next.
    assert!(none < 0.01, "{none}");
}

#[test]
fn the_circuit_eats_whole_squares_along_rows_and_columns() {
    // At roughness 0 every grain of one circuit square turns at the same moment, and every square but the start's
    // is reached from a neighbour straight across or straight down, never only from a diagonal one.
    let mut p = entry_variant("circuit").unwrap().params();
    p.set("entry_roughness", 0.0).unwrap();
    for seed in 0..6 {
        let e = Entry::new(seed, &p, W, H);
        let s = &e.spread;
        assert_eq!((s.style, s.px), (Style::Circuit, 8));
        let a = e.arrivals();
        for (i, &t) in a.iter().enumerate() {
            let (gx, gy) = (i as u32 % e.cols, i as u32 / e.cols);
            let (sx, sy) = (gx * e.grain / s.px * s.px / e.grain, gy * e.grain / s.px * s.px / e.grain);
            assert_eq!(t, a[(sy * e.cols + sx) as usize], "seed {seed}: grain ({gx},{gy}) apart from its square");
        }
        let (c, r) = (s.cols as i64, s.rows as i64);
        for q in 0..(c * r) {
            if s.map[q as usize] == 0 {
                continue;
            }
            let (x, y) = (q % c, q / c);
            let straight = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
                .iter()
                .filter(|&&(nx, ny)| nx >= 0 && ny >= 0 && nx < c && ny < r)
                .any(|&(nx, ny)| s.map[(ny * c + nx) as usize] <= s.map[q as usize]);
            assert!(straight, "seed {seed}: square ({x},{y}) reached from nowhere straight");
        }
    }
}

#[test]
fn entry_variants_set_every_setting_and_keep_the_starting_places() {
    for v in &ENTRY_VARIANTS {
        for s in &ENTRY_SETTINGS {
            for f in s.fields() {
                assert!(v.sets.iter().any(|(n, _)| *n == f), "{} leaves {f} to the defaults", v.name);
            }
        }
        for seed in [0, 9] {
            let (a, b) = (Spread::new(seed, &Params::default(), W, H), Spread::new(seed, &v.params(), W, H));
            assert_eq!(a.starts, b.starts, "{} seed {seed}: the starting places moved", v.name);
        }
    }
    for v in &VARIANTS {
        for seed in [0, 9] {
            assert_eq!(Entry::new(seed, &Params::default(), W, H).arrivals(), Entry::new(seed, &v.params(), W, H).arrivals(), "{}", v.name);
        }
    }
    assert!(entry_variant("one-bit").is_some() && entry_variant("wave").is_none());
    assert_eq!(entry_variant("one-bit").unwrap().params(), Params::default());
}

#[test]
fn same_seed_same_map() {
    for v in &ENTRY_VARIANTS {
        let p = v.params();
        let a = Entry::new(4, &p, W, H);
        let b = Entry::new(4, &p, W, H);
        assert_eq!(a.arrivals(), b.arrivals(), "{}", v.name);
        assert_eq!((&a.spread, &a.look, &a.pace), (&b.spread, &b.look, &b.pace), "{}", v.name);
    }
}

/// Share of grains reached at moments more than `gap` seconds apart in the two maps.
fn apart(a: &Entry, b: &Entry, gap: f32) -> f32 {
    let n = a.arrivals().iter().zip(b.arrivals()).filter(|(x, y)| (*x - *y).abs() > gap).count();
    n as f32 / a.arrivals().len() as f32
}

#[test]
fn different_seeds_give_clearly_different_maps() {
    let p = Params::default();
    // Two seeds that start at the same corner differ only by the outline's lobes and lumps: least is measured at a
    // quarter of a second apart, the mean at one second.
    let maps: Vec<Entry> = (0..24).map(|s| Entry::new(s, &p, W, H)).collect();
    let least = maps.windows(2).map(|w| apart(&w[0], &w[1], 0.25)).fold(1.0f32, f32::min);
    let shares: Vec<f32> = maps.windows(2).map(|w| apart(&w[0], &w[1], 1.0)).collect();
    let mean = shares.iter().sum::<f32>() / shares.len() as f32;
    println!("grains more than 0.25 s apart, least {:.0} %; more than 1 s apart, mean {:.0} %", least * 100.0, mean * 100.0);
    assert!(least >= 0.02, "two seeds share their map: {:.0} % apart", least * 100.0);
    assert!(mean >= 0.4, "seeds are too alike on average: {:.0} % apart", mean * 100.0);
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
