//! The pressure style: black that spreads by proximity.

use screensaver::{Entry, Params, Style};
use std::time::Instant;

const W: u32 = 960;
const H: u32 = 540;

/// The pressure preset's settings (`variants::ENTRY_VARIANTS`).
fn pressure() -> Params {
    let mut p = Params::default();
    for (n, v) in [
        ("entry_style", 2.0), ("entry_bits", 1.0), ("entry_grain_px", 2.0), ("entry_seconds", 5.0),
        ("entry_darken_seconds", 0.05), ("entry_darken_curve_x1", 0.0), ("entry_darken_curve_y1", 0.0),
        ("entry_darken_curve_x2", 1.0), ("entry_darken_curve_y2", 1.0), ("entry_pattern", 1.0),
        ("entry_roughness", 0.0), ("entry_unevenness", 0.6), ("entry_patch_px", 500.0),
    ] {
        p.set(n, v).unwrap();
    }
    p
}

#[test]
fn the_pressure_fields_are_shares_of_one_band() {
    for seed in 0..4 {
        let e = Entry::new(seed, &pressure(), W, H);
        let s = &e.spread;
        assert_eq!(s.style, Style::Pressure);
        assert_eq!((s.cols, s.rows, s.px), (W.div_ceil(16), H.div_ceil(16), 16));
        assert_eq!((s.map.len(), s.band.len()), ((s.cols * s.rows) as usize, (s.cols * s.rows) as usize));
        assert!(s.map.iter().zip(&s.band).all(|(m, b)| m <= b), "seed {seed}: a band ends before it starts");
        assert_eq!(s.band.iter().max(), Some(&65535));
        assert!(s.map.contains(&0), "seed {seed}: no square where the band starts at 0");
        assert_eq!((s.profile[0], s.profile[64]), (0.0, 1.0));
        assert!(s.profile.windows(2).all(|w| w[0] <= w[1]), "seed {seed}: the profile runs back");
        assert!(e.pace.fill_map.is_empty());
    }
    // The other styles hold none of it.
    for style in [0.0, 1.0] {
        let mut p = pressure();
        p.set("entry_style", style).unwrap();
        let s = Entry::new(1, &p, W, H).spread;
        assert!(s.band.is_empty() && s.profile == [0.0; 65], "style {style}");
    }
}

#[test]
fn the_pressure_grows_from_the_first_place_only() {
    // More starting places asked change nothing of the spread: only the first is used.
    let mut p = pressure();
    let one = Entry::new(5, &p, W, H);
    p.set("entry_starts", 4.0).unwrap();
    let four = Entry::new(5, &p, W, H);
    assert_eq!(one.spread, four.spread);
    // The grain reached first stands within the 3 x 3 coarse squares around it, where the pressure starts full.
    let first = one.spread.starts[0].point;
    let at = one.arrivals().iter().enumerate().fold((0, f32::INFINITY), |m, (i, &t)| if t < m.1 { (i, t) } else { m }).0;
    let (x, y) = (((at as u32 % one.cols) * one.grain) as f32, ((at as u32 / one.cols) * one.grain) as f32);
    assert!((x - first[0]).abs().max((y - first[1]).abs()) <= 64.0, "the first grain, {x},{y}, is far from {first:?}");
}

#[test]
fn the_pressure_is_prepared_in_time() {
    let p = pressure();
    for (w, h) in [(1920, 1080), (3840, 2160)] {
        let t0 = Instant::now();
        let e = Entry::new(1, &p, w, h);
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        println!("pressure at {w} x {h}: Entry::new {ms:.0} ms");
        assert_eq!(e.spread.style, Style::Pressure);
        assert!(ms < if cfg!(debug_assertions) { 20000.0 } else { 3000.0 }, "{ms} ms");
    }
}

#[test]
fn seeds_differ_and_one_seed_repeats() {
    let p = pressure();
    let maps: Vec<Entry> = (0..8).map(|s| Entry::new(s, &p, W, H)).collect();
    for w in maps.windows(2) {
        let n = w[0].arrivals().iter().zip(w[1].arrivals()).filter(|(a, b)| (**a - **b).abs() > 0.25).count();
        let share = n as f32 / w[0].arrivals().len() as f32;
        assert!(share >= 0.02, "two seeds share their map: {:.1} % apart", share * 100.0);
    }
    let again = Entry::new(3, &p, W, H);
    assert_eq!(maps[3].arrivals(), again.arrivals());
    assert_eq!(maps[3].spread, again.spread);
}

/// For each block, how many blocks away the nearest block of `from` is (8-connected steps).
fn distance(from: &[bool], bw: usize, bh: usize) -> Vec<u32> {
    let mut d = vec![u32::MAX; from.len()];
    let mut queue: std::collections::VecDeque<usize> = (0..from.len()).filter(|&i| from[i]).collect();
    for &i in &queue {
        d[i] = 0;
    }
    while let Some(i) = queue.pop_front() {
        let (x, y) = ((i % bw) as i64, (i / bw) as i64);
        for dy in -1..=1i64 {
            for dx in -1..=1i64 {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= bw as i64 || ny >= bh as i64 {
                    continue;
                }
                let n = ny as usize * bw + nx as usize;
                if d[n] == u32::MAX {
                    d[n] = d[i] + 1;
                    queue.push_back(n);
                }
            }
        }
    }
    d
}

#[test]
fn no_black_grain_lies_far_ahead_of_the_edge() {
    let p = pressure();
    for seed in [1, 2] {
        let e = Entry::new(seed, &p, 1920, 1080);
        let (bw, bh) = ((e.cols / 4) as usize, (e.rows / 4) as usize);
        let block_px = 4.0 * e.grain as f32;
        let limit = (320.0 / block_px).ceil() as u32;
        for share in [0.25, 0.5] {
            let t = share * e.end() as f64;
            let (mut body, mut any) = (vec![false; bw * bh], vec![false; bw * bh]);
            for by in 0..bh {
                for bx in 0..bw {
                    let (mut sum, mut black) = (0.0, false);
                    for k in 0..16 {
                        let (gx, gy) = (bx * 4 + k % 4, by * 4 + k / 4);
                        let o = e.look.opacity((t - e.arrivals()[gy * e.cols as usize + gx] as f64) as f32);
                        sum += o;
                        black |= o > 0.5;
                    }
                    body[by * bw + bx] = sum / 16.0 >= 0.5;
                    any[by * bw + bx] = black;
                }
            }
            assert!(body.iter().any(|&b| b), "seed {seed} at {share}: no body");
            let d = distance(&body, bw, bh);
            let far = (0..bw * bh).filter(|&i| any[i]).map(|i| d[i]).max().unwrap_or(0);
            assert!(far <= limit, "seed {seed} at {share}: a black grain {} px from the body", far as f32 * block_px);
        }
    }
}
