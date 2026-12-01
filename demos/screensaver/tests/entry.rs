use screensaver::entry::dither;
use screensaver::params::ENTRY_SETTINGS;
use screensaver::variants::{ENTRY_VARIANTS, VARIANTS, entry_variant};
use screensaver::{Entry, Grain, Look, Params, Saver, Shade, Side, Spread};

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

/// The defaults, every entry variant, and the corners of the curve's two settings at the ends of their sliders,
/// each at one bit and at eight: what the guarantees must hold over.
fn settings() -> Vec<(String, Params)> {
    let mut all: Vec<(String, Params)> = vec![("defaults".into(), Params::default())];
    all.extend(ENTRY_VARIANTS.iter().map(|v| (v.name.to_string(), v.params())));
    let ((l0, l1), (b0, b1)) = (range_of("entry_curve_seconds"), range_of("entry_bend"));
    for (len, bend) in [(l0, b0), (l0, b1), (l1, b0), (l1, b1)] {
        for bits in [1.0, 8.0] {
            let mut p = Params::default();
            p.set("entry_curve_seconds", len).unwrap();
            p.set("entry_bend", bend).unwrap();
            p.set("entry_bits", bits).unwrap();
            all.push((format!("{len} s, bend {bend}, {bits} bits"), p));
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
fn the_entry_starts_from_one_place_on_one_side() {
    let p = Params::default();
    let mut seen = Vec::new();
    let mut several = 0;
    for seed in 0..40 {
        let e = Entry::new(seed, &p, W, H);
        let side = e.side();
        if !seen.contains(&side) {
            seen.push(side);
        }
        several += (e.spread.drawn.starts > 1) as u32;
        // Early means just after the first grain turns: the bumps and the grains' own delays shift the start a little.
        let first = e.arrivals().iter().cloned().fold(f32::INFINITY, f32::min) as f64;
        let (cols, rows) = (e.cols as usize, e.rows as usize);
        let reached: Vec<(usize, usize)> = states(&e, first + 0.02 * e.spread.drawn.seconds as f64)
            .iter()
            .enumerate()
            .filter(|(_, s)| **s != Grain::Desktop)
            .map(|(i, _)| (i % cols, i / cols))
            .collect();
        assert!(!reached.is_empty(), "seed {seed}: nothing reached early");
        let (mut lo, mut hi) = (usize::MAX, 0usize);
        for &(c, r) in &reached {
            let near = match side {
                Side::Top => r < rows / 4,
                Side::Bottom => r >= rows - rows / 4,
                Side::Left => c < cols / 4,
                Side::Right => c >= cols - cols / 4,
            };
            assert!(near, "seed {seed}: ({c},{r}) is reached early, far from {side:?}");
            let along = if matches!(side, Side::Top | Side::Bottom) { c } else { r };
            lo = lo.min(along);
            hi = hi.max(along);
        }
        let side_len = if matches!(side, Side::Top | Side::Bottom) { cols } else { rows };
        assert!(hi - lo + 1 <= side_len / 2, "seed {seed}: the entry spans {} of {side_len} along its side", hi - lo + 1);
    }
    assert_eq!(seen.len(), 4, "sides seen: {seen:?}");
    // The later starting places must really happen, or the test above proves nothing about them.
    assert!(several >= 10, "only {several} of 40 seeds have more than one starting place");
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
                assert!(on || sh.alpha == 0, "{name}: square {i} darkened before its arrival at t = {t}");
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
            let half = 0.5 * e.spread.drawn.seconds as f64;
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

/// The most a 4 x 4 block changes, over a black and a white desktop, between two instants `dt` apart, from just
/// before the arrival to just after black.
fn largest_change(look: &Look, dt: f32) -> f32 {
    let mut worst = 0.0f32;
    let mut since = -0.5;
    while since < look.seconds + 0.5 {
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
fn no_depth_has_a_step() {
    // At every depth from one bit to eight, at the ends of the curve's sliders and with the most passage grey,
    // a 4 x 4 block changes by less than a tenth of the range in 1/60 s over a black or a white desktop: by the
    // density at one bit, by the levels at eight. Measured on 2026-12-01: 15.9 levels at most, at one bit, where
    // the dither's density moves by a sixteenth at a time; 2.4 at most from two bits up; 1.7 at eight bits.
    let dt = 1.0 / 60.0;
    let ((l0, l1), (b0, b1)) = (range_of("entry_curve_seconds"), range_of("entry_bend"));
    let (_, grey) = range_of("entry_passage_grey");
    let mut worst_all = 0.0f32;
    for bits in 1..=8u32 {
        for (seconds, bend) in [(l0, b0), (l0, b1), (l1, b0), (l1, b1), (4.5, 2.5)] {
            for passage_grey in [0.0, grey] {
                let look = Look { bits, seconds, bend, passage_grey };
                let worst = largest_change(&look, dt);
                worst_all = worst_all.max(worst);
                assert!(worst < STEP, "{look:?}: a block changes by {worst:.1} levels in 1/60 s");
            }
        }
        let worst = largest_change(&Look { bits, ..Look::new(&Params::default()) }, dt);
        println!("{bits} bits, defaults: a 4 x 4 block changes by {worst:.1} levels at most in 1/60 s");
    }
    println!("worst over every depth and both ends of the sliders: {worst_all:.1}");
}

/// The slope of the opacity, in opacity per second, by a central difference over 2 ms.
fn slope(look: &Look, since: f32) -> f32 {
    (look.opacity(since + 1e-3) - look.opacity(since - 1e-3)) / 2e-3
}

#[test]
fn the_curve_is_one_movement() {
    // The second round's long veil rose along a smoothstep that came to rest just as the front reached the grain,
    // then the ramp set off fast: its slope broke there, by 0.27 a second, and it read as two layers. The one
    // curve's slope never breaks: from one millisecond to the next it moves by under 0.05 a second, everywhere,
    // the arrival and black included, over the ends of both sliders; and a grain's opacity moves by at most 0.03
    // in 1/60 s, so no frame is a step before the dither.
    let ((l0, l1), (_, b1)) = (range_of("entry_curve_seconds"), range_of("entry_bend"));
    for seconds in [l0, 4.5, l1] {
        // Bend 1 starts at full speed at the arrival, by design; from 1.5 the start is gentle.
        for bend in [1.5, 2.5, b1] {
            let look = Look { bits: 8, seconds, bend, passage_grey: 0.0 };
            let (mut worst_break, mut worst_frame) = (0.0f32, 0.0f32);
            let mut since = -0.2;
            while since < seconds + 0.2 {
                worst_break = worst_break.max((slope(&look, since + 1e-3) - slope(&look, since)).abs());
                worst_frame = worst_frame.max(look.opacity(since + 1.0 / 60.0) - look.opacity(since));
                since += 1e-3;
            }
            assert!(worst_break < 0.05, "{seconds} s, bend {bend}: the slope breaks by {worst_break:.3} a second");
            assert!(worst_frame <= 0.03, "{seconds} s, bend {bend}: the opacity moves by {worst_frame:.3} in a frame");
        }
    }
    // The curve is faint for a long while, then speeds up: at the default bend, a third dark at half its time,
    // nearly black at nine tenths.
    let look = Look::new(&Params::default());
    assert!(look.opacity(0.5 * look.seconds) < 0.35 && look.opacity(0.9 * look.seconds) > 0.9);
}

#[test]
fn the_density_follows_the_curve_at_every_depth() {
    // A 4 x 4 block shows the curve's opacity within 1/32 of one step at any depth: at one bit that is the share
    // of black grains, the density; each bit more halves the step, so the block comes ever closer to the curve.
    // And at one bit, a grain is only ever the desktop or black.
    for bits in 1..=8u32 {
        let look = Look { bits, ..Look::new(&Params::default()) };
        let bound = 1.0 / (32.0 * look.steps()) + 0.5 / 255.0 + 1e-4;
        let mut since = -0.2;
        while since < look.seconds + 0.2 {
            let shades: Vec<Shade> = (0..16u32).map(|b| look.shade(since, dither(b & 3, b >> 2))).collect();
            if bits == 1 {
                assert!(shades.iter().all(|s| *s == Shade::CLEAR || *s == Shade::BLACK), "one bit: a grain neither desktop nor black at {since}");
            }
            let mean = shades.iter().map(|s| s.alpha as f32 / 255.0).sum::<f32>() / 16.0;
            let want = look.opacity(since);
            assert!((mean - want).abs() <= bound, "{bits} bits: the block shows {mean} for an opacity of {want} at {since}");
            since += 0.01;
        }
    }
}

#[test]
fn a_grain_passes_through_every_level_it_can_show() {
    // One grain sampled at 60 a second: at a depth whose step is larger than the most the curve moves in a frame,
    // it shows every level from the desktop to black; at eight bits, where a frame can cross two levels, at least
    // half of them. Measured on 2026-12-01 at the defaults: 2, 4, ... 128 levels, then 198 of 256 at eight bits.
    for bits in 1..=8u32 {
        let look = Look { bits, ..Look::new(&Params::default()) };
        let d = dither(1, 2);
        let mut seen: Vec<Shade> = Vec::new();
        let (mut since, mut fastest) = (-0.5f32, 0.0f32);
        while since <= look.seconds + 0.5 {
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
    let (none, calm, first) = (shake(0.0), shake(Params::default().entry_roughness), shake(1.0));
    println!("neighbours apart: {:.1} ms at 0, {:.1} ms at the default, {:.1} ms at 1", none * 1e3, calm * 1e3, first * 1e3);
    assert!(none < calm && calm < first, "{none} {calm} {first}");
    // At 0 only the coarse map's slope is left: a few milliseconds from one grain to the next.
    assert!(none < 0.01, "{none}");
}

#[test]
fn entry_variants_change_the_look_only() {
    for v in ENTRY_VARIANTS.iter().chain(VARIANTS.iter()) {
        for seed in [0, 9] {
            let (a, b) = (Entry::new(seed, &Params::default(), W, H), Entry::new(seed, &v.params(), W, H));
            assert_eq!(a.arrivals(), b.arrivals(), "{} seed {seed}: the arrival map changed", v.name);
        }
    }
    assert!(entry_variant("one-bit").is_some() && entry_variant("no-such-entry").is_none());
    assert_eq!(entry_variant("one-bit").unwrap().params(), Params::default());
}

#[test]
fn same_seed_same_map() {
    let p = Params::default();
    let a = Entry::new(4, &p, W, H);
    let b = Entry::new(4, &p, W, H);
    assert_eq!(a.arrivals(), b.arrivals());
    assert_eq!((&a.spread, &a.look), (&b.spread, &b.look));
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
    let secs: Vec<f32> = maps.iter().map(|e| e.spread.drawn.seconds).collect();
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
