use screensaver::{Params, Saver};

/// Share of lit cells in any frame of the scene.
const LIT_SHARE_MAX: f64 = 0.05;
/// Longest time one cell stays lit without a break.
const LIT_SECONDS_MAX: f64 = 4.0;

#[test]
fn the_scene_fades_in_after_the_entry() {
    let p = Params::default();
    let s = Saver::new(2, &p, 3840, 2160);
    let end = s.entry_end();
    assert_eq!(s.frame(end).lit(), 0);

    let (mut sum, mut n) = (0usize, 0usize);
    let mut t = end + p.handover_seconds as f64;
    while t <= end + p.handover_seconds as f64 + 20.0 {
        sum += s.frame(t).lit();
        n += 1;
        t += 0.5;
    }
    assert!(sum as f64 / n as f64 > 0.0, "nothing is ever lit");

    let mut max_grey = 0u8;
    let mut t = end;
    while t <= end + 1.0 {
        max_grey = max_grey.max(s.frame(t).cells.iter().map(|c| c.grey).max().unwrap());
        t += 0.05;
    }
    assert!(max_grey as f32 <= p.grey_max / 4.0, "grey {max_grey} in the first second");
}

#[test]
fn few_cells_are_lit() {
    let p = Params::default();
    let mut worst = 0.0f64;
    for (width, height) in [(3840u32, 2160u32), (1920, 1080)] {
        let mut worst_here = 0.0f64;
        for seed in 0..4 {
            let s = Saver::new(seed, &p, width, height);
            let end = s.entry_end();
            let (cols, rows) = s.grid();
            let total = cols as f64 * rows as f64;
            for k in 0..=480 {
                let share = s.frame(end + k as f64 * 0.25).lit() as f64 / total;
                worst_here = worst_here.max(share);
            }
        }
        println!("largest lit share in the scene at {width}x{height} pixels: {worst_here:.4}");
        worst = worst.max(worst_here);
    }
    assert!(worst <= LIT_SHARE_MAX, "lit share {worst}");

    let s = Saver::new(0, &p, 3840, 2160);
    let mut during = 0.0f64;
    for k in 0..=(s.entry_end() / 0.05) as usize {
        during = during.max(s.frame(k as f64 * 0.05).lit() as f64 / (160.0 * 90.0));
    }
    println!("largest lit share during the entry at 160x90 seed 0: {during:.4}");
}

fn scene_frames(seed: u64) -> impl Iterator<Item = screensaver::Frame> {
    let p = Params::default();
    let s = Saver::new(seed, &p, 3840, 2160);
    let end = s.entry_end();
    (0..=1800).map(move |k| s.frame(end + k as f64 * 0.1))
}

#[test]
fn no_cell_stays_lit_long() {
    let mut longest = 0usize;
    for seed in 0..4 {
        let mut run = vec![0usize; 160 * 90];
        for f in scene_frames(seed) {
            for (i, c) in f.cells.iter().enumerate() {
                if c.glyph != ' ' {
                    run[i] += 1;
                    longest = longest.max(run[i]);
                } else {
                    run[i] = 0;
                }
            }
        }
    }
    let seconds = longest as f64 * 0.1;
    println!("longest lit run: {seconds:.1} s");
    assert!(seconds <= LIT_SECONDS_MAX, "a cell stayed lit {seconds} s");
}

#[test]
fn greys_stay_dark() {
    let p = Params::default();
    let glyphs = ['-', '/', '|', '\\', '.', '·', '\'', ','];
    for seed in 0..4 {
        for f in scene_frames(seed) {
            for c in f.cells.iter().filter(|c| c.glyph != ' ') {
                assert!(glyphs.contains(&c.glyph), "glyph {:?}", c.glyph);
                let g = c.grey as f32;
                assert!(g >= p.grey_min && g <= p.grey_max, "grey {g}");
            }
        }
    }
}
