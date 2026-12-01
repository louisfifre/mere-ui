use screensaver::entry::dither;
use screensaver::params::ENTRY_SETTINGS;
use screensaver::variants::{ENTRY_VARIANTS, VARIANTS, entry_variant};
use screensaver::{Entry, Grain, Look, Params, Place, Saver, Shade, Side, Spread, Style};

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

/// The range a setting's slider covers.
fn range_of(name: &str) -> (f32, f32) {
    let s = ENTRY_SETTINGS.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no setting {name}"));
    (s.min, s.max)
}

/// The look of `p` for seed 0.
fn look_of(p: &Params) -> Look {
    Look::new(p, &Spread::new(0, p, 64, 36))
}

/// The defaults, every entry variant, and the corners of the ramp's and the faint start's sliders, each at one
/// bit and at eight: what the guarantees must hold over.
fn settings() -> Vec<(String, Params)> {
    let mut all: Vec<(String, Params)> = vec![("defaults".into(), Params::default())];
    all.extend(ENTRY_VARIANTS.iter().map(|v| (v.name.to_string(), v.params())));
    let ((r0, r1), (b0, b1), (_, reach), (_, veil)) =
        (range_of("entry_ramp_seconds_min"), range_of("entry_bend_min"), range_of("entry_reach_seconds"), range_of("entry_veil"));
    for (ramp, bend, lead) in [(r0, b0, 0.0), (r0, b1, reach), (r1, b0, reach), (r1, b1, 0.0)] {
        for bits in [1.0, 8.0] {
            let mut p = entry_variant("wave").unwrap().params();
            for (n, v) in [
                ("entry_ramp_seconds_min", ramp),
                ("entry_ramp_seconds_max", ramp),
                ("entry_bend_min", bend),
                ("entry_bend_max", bend),
                ("entry_reach_seconds", lead),
                ("entry_veil", veil),
                ("entry_bits", bits),
            ] {
                p.set(n, v).unwrap();
            }
            all.push((format!("ramp {ramp} s, bend {bend}, reach {lead} s, {bits} bits"), p));
        }
    }
    all
}

#[test]
fn every_setting_is_a_parameter_inside_its_range() {
    let mut p = Params::default();
    for s in &ENTRY_SETTINGS {
        let v = p.entries().into_iter().find(|(n, _)| *n == s.name).map(|(_, v)| v);
        let v = v.unwrap_or_else(|| panic!("{} is not a parameter", s.name));
        assert!(s.min <= v && v <= s.max && s.step > 0.0, "{}: default {v} outside {}..{}", s.name, s.min, s.max);
        p.set(s.name, s.max).unwrap();
    }
    // The two main settings first, at their defaults: one bit, 2 px.
    assert_eq!((ENTRY_SETTINGS[0].name, ENTRY_SETTINGS[1].name), ("entry_bits", "entry_grain_px"));
    let d = Params::default();
    assert_eq!((d.entry_bits, d.entry_grain_px), (1, 2));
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
fn the_grain_and_the_roughness_leave_the_spread_alone() {
    // Moving either slider refines the same coarse map again; it never solves another spread.
    let mut p = Params::default();
    let a = Spread::new(3, &p, W, H);
    p.set("entry_grain_px", 1.0).unwrap();
    p.set("entry_roughness", 2.0).unwrap();
    p.set("entry_bits", 8.0).unwrap();
    assert_eq!(a, Spread::new(3, &p, W, H));
    let e = Entry::from_spread(a.clone(), &p, W, H);
    assert_eq!(e.arrivals(), Entry::new(3, &p, W, H).arrivals());
}

#[test]
fn the_entry_starts_at_its_drawn_places() {
    // Each start's coarse squares are reached no later than it opens, the first start's at 0; the grains the
    // front reaches first lie near the first start; and over 40 seeds the starts fall on every side, at corners
    // and inside the screen, one or several.
    let mut sides = Vec::new();
    let (mut corners, mut insides, mut several) = (0, 0, 0);
    for style in [0.0, 1.0] {
        let mut p = Params::default();
        p.set("entry_style", style).unwrap();
        for seed in 0..40 {
            let e = Entry::new(seed, &p, W, H);
            let s = &e.spread;
            assert_eq!(s.starts.len() as u32, s.drawn.starts);
            assert_eq!(s.starts[0].at, 0.0);
            several += (s.starts.len() > 1) as u32;
            for st in &s.starts {
                let opens = (st.at * 65535.0).round() as u16;
                for &q in &st.squares {
                    assert!(s.map[q as usize] <= opens.saturating_add(1), "seed {seed}: {:?} reached after it opens", st.place);
                }
                match st.place {
                    Place::Side { side, .. } if !sides.contains(&side) => sides.push(side),
                    Place::Corner { .. } => corners += 1,
                    Place::Inside { .. } => insides += 1,
                    _ => {}
                }
            }
            // The first grains reached, within 10 ms of the first, stand within an eighth of the screen of the first start.
            let first = e.arrivals().iter().cloned().fold(f32::INFINITY, f32::min) as f64;
            let near = (W.max(H) / 8 / s.px) as i64;
            let at: Vec<(i64, i64)> = s.starts[0].squares.iter().map(|&q| ((q % s.cols) as i64, (q / s.cols) as i64)).collect();
            for (i, g) in states(&e, first + 0.01).iter().enumerate() {
                if *g == Grain::Desktop {
                    continue;
                }
                let (gx, gy) = ((i as u32 % e.cols) * e.grain / s.px, (i as u32 / e.cols) * e.grain / s.px);
                let d = at.iter().map(|&(c, r)| (c - gx as i64).abs().max((r - gy as i64).abs())).min().unwrap();
                assert!(d <= near, "seed {seed}: a grain reached first {d} squares from {:?}", s.starts[0].place);
            }
        }
    }
    let _ = Side::Top;
    assert_eq!(sides.len(), 4, "sides seen: {sides:?}");
    assert!(corners >= 5 && insides >= 10, "{corners} corners, {insides} inside");
    // The later starting places must really happen, or the test above proves nothing about them.
    assert!(several >= 20, "only {several} of 80 entries have more than one starting place");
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
                let faint = t >= (e.arrivals()[i] - e.look.reach) as f64;
                assert!(faint || sh.alpha == 0, "{name}: square {i} darkened before its faint start at t = {t}");
                was[i] = on;
                alpha[i] = sh.alpha;
                n += on as usize;
            }
            counts.push(n);
        }
        // Every window of one second after the first front must hold a strict growth, until everything is reached.
        let full = e.arrivals().len();
        let from = (e.look.reach as f64 * 30.0).ceil() as usize;
        for k in from..counts.len().saturating_sub(30) {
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
            let half = e.pace.lead as f64 + 0.5 * e.pace.seconds as f64;
            assert!(states(e, half).contains(&Grain::Desktop), "{name} seed {seed}: everything reached at half time");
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
/// before the faint start to just after black.
fn largest_change(look: &Look, dt: f32) -> f32 {
    let mut worst = 0.0f32;
    let mut since = -look.reach - 0.5;
    while since < look.ramp + 0.5 {
        for under in [0.0, 255.0] {
            worst = worst.max((block(look, since + dt, under) - block(look, since, under)).abs());
        }
        since += dt / 4.0;
    }
    worst
}

/// Above this, a change from one frame to the next at 60 Hz reads as a step: a tenth of the range.
const STEP: f32 = 25.5;

#[test]
fn no_depth_has_a_step_unless_the_ramp_starts_fast() {
    // At every depth from one bit to eight, at the ends of the bend's slider, with and without the faint start
    // and with the most passage grey, a 4 x 4 block changes by less than a tenth of the range in 1/60 s over a
    // black or a white desktop, for any ramp whose start, bend / ramp, is 4 a second or slower. A faster start
    // is a step by choice: the circuit's grains turn black at once.
    let dt = 1.0 / 60.0;
    let ((b0, b1), (_, ramp1), (_, grey), (_, reach), (_, veil)) = (
        range_of("entry_bend_min"),
        range_of("entry_ramp_seconds_max"),
        range_of("entry_passage_grey"),
        range_of("entry_reach_seconds"),
        range_of("entry_veil"),
    );
    let mut worst_all = 0.0f32;
    for bits in 1..=8u32 {
        for (ramp, bend) in [(0.5, b0), (0.5, 2.0), (b1 / 4.0, b1), (ramp1, b0), (ramp1, b1)] {
            for (reach, veil) in [(0.0, 0.0), (reach, veil), (0.3, veil)] {
                for passage_grey in [0.0, grey] {
                    let look = Look { bits, ramp, bend, reach, veil, passage_grey };
                    let worst = largest_change(&look, dt);
                    worst_all = worst_all.max(worst);
                    assert!(worst < STEP, "{look:?}: a block changes by {worst:.1} levels in 1/60 s");
                }
            }
        }
    }
    for v in &ENTRY_VARIANTS {
        println!("{}: a 4 x 4 block changes by {:.1} levels at most in 1/60 s", v.name, largest_change(&look_of(&v.params()), dt));
    }
    println!("worst over every depth and the ends of the sliders: {worst_all:.1}");
}

/// The slope of the opacity, in opacity per second, by a difference over 1 ms on one side of `since`.
fn slope(look: &Look, since: f32, after: bool) -> f32 {
    if after {
        (look.opacity(since + 1e-3) - look.opacity(since)) / 1e-3
    } else {
        (look.opacity(since) - look.opacity(since - 1e-3)) / 1e-3
    }
}

#[test]
fn the_curve_is_one_piece_with_a_knee_at_the_front() {
    // One piece: the opacity never drops and never jumps, by more than 0.01 in 1 ms anywhere over the sliders'
    // ends. Before the front the faint start never slows; at the front its speed jumps up for any ramp of a
    // second or less, the knee that reads as a wave; after it, it slows into black.
    let ((_, r1), (b0, b1), (_, reach1), (_, veil1)) =
        (range_of("entry_ramp_seconds_min"), range_of("entry_bend_min"), range_of("entry_reach_seconds"), range_of("entry_veil"));
    for ramp in [0.5, 1.0, r1] {
        for bend in [b0, b1] {
            for (reach, veil) in [(1.2, 0.12), (reach1, veil1), (0.5, 0.05)] {
                let look = Look { bits: 8, ramp, bend, reach, veil, passage_grey: 0.0 };
                let mut since = -reach - 0.2;
                let mut last_slope = 0.0f32;
                while since < ramp + 0.2 {
                    let step = look.opacity(since + 1e-3) - look.opacity(since);
                    assert!((0.0..=0.01).contains(&step), "{look:?}: the opacity moves by {step} in 1 ms at {since}");
                    if since < -1e-3 {
                        let s = slope(&look, since, true);
                        assert!(s >= last_slope - 1e-2, "{look:?}: the faint start slows at {since}");
                        last_slope = s;
                    }
                    since += 1e-3;
                }
                let (before, after) = (slope(&look, 0.0, false), slope(&look, 0.0, true));
                assert!(ramp > 1.0 || after > before, "{look:?}: no knee at the front, {before:.2} then {after:.2} a second");
                assert!((look.opacity(0.0) - veil).abs() < 1e-6, "{look:?}: the front is not at the faint start's end");
            }
        }
    }
    // The wave's knee: measured on 2026-12-01, about 0.2 a second just before the front and 2 just after.
    let look = look_of(&entry_variant("wave").unwrap().params());
    let (before, after) = (slope(&look, 0.0, false), slope(&look, 0.0, true));
    println!("wave: {before:.2} a second just before the front, {after:.2} just after");
    assert!(after > 8.0 * before, "the wave's knee is too soft: {before:.2} then {after:.2}");
}

#[test]
fn the_one_bit_variant_shades_as_the_second_round_did() {
    // The second round's black look (commit 87e432a), written again: for every seed its draws of the spread's
    // time, the ramp and the bend, and the shade of a grain at any time since the front, are bit for bit the same.
    fn old_shade(since: f32, ramp: f32, bend: f32, d: f32) -> Shade {
        let r = (ramp * (1.0 + 0.0 * (2.0 * 0.5 - 1.0))).max(0.05);
        let a: f32 = if since < 0.0 {
            0.0
        } else if since >= r {
            return Shade::BLACK;
        } else {
            let x = since / r;
            if x >= 1.0 { 1.0 } else { 1.0 - (1.0 - 0.0) * (1.0 - x.max(0.0)).powf(bend.max(0.0)) }
        };
        let a = ((a.clamp(0.0, 1.0) * 1.0 + d).floor() / 1.0).min(1.0);
        Shade { alpha: (a * 255.0).round() as u8, grey: 0 }
    }
    let unit = |h: u64| (h >> 40) as f32 / 16_777_216.0;
    let hash = screensaver::rand::hash;
    let p = entry_variant("one-bit").unwrap().params();
    for seed in 0..20u64 {
        let s = Spread::new(seed, &p, 64, 36);
        let look = Look::new(&p, &s);
        let ramp = 2.5 + unit(hash(seed, 0xEA)) * (3.5 - 2.5);
        let bend = 1.4 + unit(hash(seed, 0xEB)) * (2.0 - 1.4);
        assert_eq!((look.ramp, look.bend, look.reach), (ramp, bend, 0.0), "seed {seed}");
        let e = Entry::from_spread(s, &p, 64, 36);
        assert_eq!(e.pace.seconds, 5.0 + unit(hash(seed, 0xE5)) * (7.5 - 5.0), "seed {seed}");
        let mut since = -0.5f32;
        while since < 4.0 {
            for k in 0..16u32 {
                let d = dither(k & 3, k >> 2);
                assert_eq!(look.shade(since, d), old_shade(since, ramp, bend, d), "seed {seed} at {since}");
            }
            since += 0.003;
        }
    }
}

#[test]
fn the_density_follows_the_curve_at_every_depth() {
    // A 4 x 4 block shows the curve's opacity within 1/32 of one step at any depth: at one bit that is the share
    // of black grains, the density; each bit more halves the step, so the block comes ever closer to the curve.
    // And at one bit, a grain is only ever the desktop or black.
    for v in ["one-bit", "wave"] {
        for bits in 1..=8u32 {
            let look = Look { bits, ..look_of(&entry_variant(v).unwrap().params()) };
            let bound = 1.0 / (32.0 * look.steps()) + 0.5 / 255.0 + 1e-4;
            let mut since = -look.reach - 0.2;
            while since < look.ramp + 0.2 {
                let shades: Vec<Shade> = (0..16u32).map(|b| look.shade(since, dither(b & 3, b >> 2))).collect();
                if bits == 1 {
                    assert!(shades.iter().all(|s| *s == Shade::CLEAR || *s == Shade::BLACK), "one bit: a grain neither desktop nor black at {since}");
                }
                let mean = shades.iter().map(|s| s.alpha as f32 / 255.0).sum::<f32>() / 16.0;
                let want = look.opacity(since);
                assert!((mean - want).abs() <= bound, "{v}, {bits} bits: the block shows {mean} for an opacity of {want} at {since}");
                since += 0.01;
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
        while since <= look.ramp + 0.5 {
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
    // At roughness 0 every grain of one circuit square turns at the same moment, and every square but the starts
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
        let starts: Vec<u32> = s.starts.iter().flat_map(|st| st.squares.iter().copied()).collect();
        let (c, r) = (s.cols as i64, s.rows as i64);
        for q in 0..(c * r) {
            if starts.contains(&(q as u32)) {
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
            assert!(v.sets.iter().any(|(n, _)| *n == s.name), "{} leaves {} to the sliders", v.name, s.name);
        }
        assert!(v.sets.iter().any(|(n, _)| *n == "entry_style"), "{} leaves the style", v.name);
        for seed in [0, 9] {
            let (a, b) = (Spread::new(seed, &Params::default(), W, H), Spread::new(seed, &v.params(), W, H));
            let places = |s: &Spread| s.starts.iter().map(|st| st.place).collect::<Vec<Place>>();
            assert_eq!(places(&a), places(&b), "{} seed {seed}: the starting places moved", v.name);
        }
    }
    for v in &VARIANTS {
        for seed in [0, 9] {
            assert_eq!(Entry::new(seed, &Params::default(), W, H).arrivals(), Entry::new(seed, &v.params(), W, H).arrivals(), "{}", v.name);
        }
    }
    assert!(entry_variant("one-bit").is_some() && entry_variant("no-such-entry").is_none());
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
    // Measured on 2026-12-01 over seeds 0 to 23, each against the next: the share of grains reached more than
    // one second apart is 56 % on average, and 3 % at the least, for two seeds that start at the same corner (a
    // corner is one of four places).
    let p = Params::default();
    let maps: Vec<Entry> = (0..24).map(|s| Entry::new(s, &p, W, H)).collect();
    let shares: Vec<f32> = maps.windows(2).map(|w| apart(&w[0], &w[1], 1.0)).collect();
    let least = shares.iter().cloned().fold(1.0f32, f32::min);
    let mean = shares.iter().sum::<f32>() / shares.len() as f32;
    println!("grains more than 1 s apart: least {:.0} %, mean {:.0} %", least * 100.0, mean * 100.0);
    assert!(least >= 0.02, "two seeds share their map: {:.0} % apart", least * 100.0);
    assert!(mean >= 0.4, "seeds are too alike on average: {:.0} % apart", mean * 100.0);
    // The drawn values move within their ranges.
    let secs: Vec<f32> = maps.iter().map(|e| e.pace.seconds).collect();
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
