use screensaver::{Frame, Params, Saver};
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
    let s = Saver::new(1, &p, cols, rows);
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
