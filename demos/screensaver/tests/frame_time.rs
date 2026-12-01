use screensaver::variants::ENTRY_VARIANTS;
use screensaver::{Entry, Frame, Params, Saver};
use std::time::Instant;

/// Mean and max microseconds of `n` calls of `frame_into` at the times `at(k)`.
fn time(s: &Saver, out: &mut Frame, n: usize, at: impl Fn(usize) -> f64) -> (f64, f64) {
    let (mut sum, mut max) = (0.0f64, 0.0f64);
    for k in 0..n {
        let t0 = Instant::now();
        s.frame_into(at(k), out);
        let us = t0.elapsed().as_secs_f64() * 1e6;
        sum += us;
        max = max.max(us);
    }
    (sum / n as f64, max)
}

#[test]
fn frame_time_for_a_4k_display() {
    let p = Params::default();
    let (cols, rows) = Saver::grid_for(&p, 3840, 2160);
    assert_eq!((cols, rows), (160, 90));
    let t0 = Instant::now();
    let s = Saver::new(1, &p, 3840, 2160);
    println!("Saver::new: {:.0} us", t0.elapsed().as_secs_f64() * 1e6);

    let end = s.entry_end();
    let mut out = Frame::new(cols, rows);
    time(&s, &mut out, 30, |k| end + k as f64 / 60.0);
    time(&s, &mut out, 30, |k| k as f64 / 100.0);
    let (mean, max) = time(&s, &mut out, 600, |k| end + k as f64 / 60.0);
    println!("scene: mean {mean:.1} us, max {max:.1} us");
    let (emean, emax) = time(&s, &mut out, 600, |k| k as f64 / 100.0);
    println!("entry: mean {emean:.1} us, max {emax:.1} us");
    assert!(mean < 8000.0, "scene mean {mean} us");
}

#[test]
fn entry_cost_for_a_4k_display() {
    // At the default grain of 2 px and at the finest, 1 px: the preparation (the spread on coarse squares, then
    // every grain's arrival) and the cost of shading every grain on the CPU, which a window that shades on the GPU
    // does not pay. A debug build is ten times slower or more: it takes a few samples, under a looser bound.
    let (samples, slow) = if cfg!(debug_assertions) { (4usize, 10.0) } else { (60, 1.0) };
    for grain in [2.0, 1.0] {
        let mut p = Params::default();
        p.set("entry_grain_px", grain).unwrap();
        // One build first so that the timed one does not pay for cold caches and page faults.
        drop(Entry::new(1, &p, 3840, 2160));
        let t0 = Instant::now();
        let e = Entry::new(1, &p, 3840, 2160);
        let prepare = t0.elapsed().as_secs_f64() * 1e3;

        let mut out = Vec::new();
        let span = e.end();
        let (mut sum, mut max) = (0.0f64, 0.0f64);
        for k in 0..samples {
            let t0 = Instant::now();
            e.paint(span * k as f64 / (samples - 1) as f64, &mut out);
            let ms = t0.elapsed().as_secs_f64() * 1e3;
            sum += ms;
            max = max.max(ms);
        }
        println!("grain {grain} px ({} grains): Entry::new {prepare:.1} ms, paint mean {:.2} ms, max {max:.2} ms", out.len(), sum / samples as f64);
        assert!(prepare < 5000.0 * slow, "preparation {prepare} ms");
        assert!(sum / (samples as f64) < 500.0 * slow, "paint mean {} ms", sum / samples as f64);
    }
}

#[test]
fn every_entry_preset_is_prepared_in_time_for_a_4k_display() {
    // The time of Entry::new at 3840 x 2160 for each preset: the spread on its coarse squares, then every grain's
    // arrival. Printed, and bounded loosely (a debug build is ten times slower or more).
    let slow = if cfg!(debug_assertions) { 10.0 } else { 1.0 };
    for v in &ENTRY_VARIANTS {
        let p = v.params();
        drop(Entry::new(1, &p, 3840, 2160));
        let t0 = Instant::now();
        let e = Entry::new(1, &p, 3840, 2160);
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        println!("{}: Entry::new {ms:.0} ms at 3840 x 2160 ({} grains)", v.name, e.arrivals().len());
        assert!(ms < 3000.0 * slow, "{}: preparation {ms} ms", v.name);
    }
}
