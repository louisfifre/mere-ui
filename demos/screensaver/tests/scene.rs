use screensaver::scene::CODE_GLYPHS;
use screensaver::variants::VARIANTS;
use screensaver::{Frame, Saver, variants::Variant};

/// Share of lit cells in any frame of the scene.
const LIT_SHARE_MAX: f64 = 0.05;
/// Longest time one cell stays lit without a break.
const LIT_SECONDS_MAX: f64 = 4.0;
/// Seeds each variant is run on.
const SEEDS: std::ops::Range<u64> = 0..4;

fn scene_frames(v: &Variant, seed: u64) -> impl Iterator<Item = Frame> {
    let s = Saver::new(seed, &v.params(), 3840, 2160);
    let end = s.entry_end();
    (0..=1800).map(move |k| s.frame(end + k as f64 * 0.1))
}

#[test]
fn the_scene_fades_in_after_the_entry() {
    for v in &VARIANTS {
        let p = v.params();
        let s = Saver::new(2, &p, 3840, 2160);
        let end = s.entry_end();
        assert_eq!(s.frame(end).lit(), 0, "{}: lit at the end of the entry", v.name);

        let (mut sum, mut n) = (0usize, 0usize);
        let mut t = end + p.handover_seconds as f64;
        while t <= end + p.handover_seconds as f64 + 20.0 {
            sum += s.frame(t).lit();
            n += 1;
            t += 0.5;
        }
        assert!(sum as f64 / n as f64 > 0.0, "{}: nothing is ever lit", v.name);

        let mut max_grey = 0u8;
        let mut t = end;
        while t <= end + 1.0 {
            max_grey = max_grey.max(s.frame(t).cells.iter().map(|c| c.grey).max().unwrap());
            t += 0.05;
        }
        assert!(max_grey as f32 <= p.grey_max / 4.0, "{}: grey {max_grey} in the first second", v.name);
    }
}

#[test]
fn few_cells_are_lit() {
    for v in &VARIANTS {
        let p = v.params();
        let mut worst = 0.0f64;
        for (width, height) in [(3840u32, 2160u32), (1920, 1080)] {
            let mut worst_here = 0.0f64;
            for seed in SEEDS {
                let s = Saver::new(seed, &p, width, height);
                let end = s.entry_end();
                let (cols, rows) = s.grid();
                let total = cols as f64 * rows as f64;
                for k in 0..=480 {
                    worst_here = worst_here.max(s.frame(end + k as f64 * 0.25).lit() as f64 / total);
                }
            }
            println!("{}: largest lit share in the scene at {width}x{height} pixels: {worst_here:.4}", v.name);
            assert!(worst_here <= LIT_SHARE_MAX, "{}: lit share {worst_here} at {width}x{height}", v.name);
            worst = worst.max(worst_here);
        }
        assert!(worst <= LIT_SHARE_MAX, "{}: lit share {worst}", v.name);
    }
}

#[test]
fn no_cell_stays_lit_long() {
    for v in &VARIANTS {
        let (cols, rows) = Saver::grid_for(&v.params(), 3840, 2160);
        let mut longest = 0usize;
        for seed in SEEDS {
            let mut run = vec![0usize; cols as usize * rows as usize];
            for f in scene_frames(v, seed) {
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
        println!("{}: longest lit run: {seconds:.1} s", v.name);
        assert!(seconds <= LIT_SECONDS_MAX, "{}: a cell stayed lit {seconds} s", v.name);
    }
}

#[test]
fn greys_stay_dark() {
    let marks = ['-', '/', '|', '\\', '.', '·', '\'', ','];
    for v in &VARIANTS {
        let p = v.params();
        for seed in SEEDS {
            for f in scene_frames(v, seed) {
                for c in f.cells.iter().filter(|c| c.glyph != ' ') {
                    assert!(marks.contains(&c.glyph) || CODE_GLYPHS.contains(c.glyph), "{}: glyph {:?}", v.name, c.glyph);
                    let g = c.grey as f32;
                    assert!(g >= p.grey_min && g <= p.grey_max, "{}: grey {g}", v.name);
                }
            }
        }
    }
}
