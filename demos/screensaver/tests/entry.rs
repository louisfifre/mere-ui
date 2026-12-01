use screensaver::{Frame, Params, Saver, Side};

const COLS: u16 = 160;
const ROWS: u16 = 90;

fn covered(f: &Frame) -> Vec<(u16, u16)> {
    let mut v = Vec::new();
    for r in 0..f.rows {
        for c in 0..f.cols {
            if f.at(c, r).cover {
                v.push((c, r));
            }
        }
    }
    v
}

#[test]
fn the_entry_starts_on_one_side() {
    let p = Params::default();
    let mut seen = Vec::new();
    for seed in 0..40 {
        let s = Saver::new(seed, &p, COLS, ROWS);
        let side = s.side();
        if !seen.contains(&side) {
            seen.push(side);
        }
        let first = covered(&s.frame(0.0));
        assert!(!first.is_empty(), "seed {seed}: nothing covered at t = 0");
        let f0 = s.frame(0.0);
        for &(c, r) in &first {
            assert_ne!(f0.at(c, r).glyph, ' ', "seed {seed}: a covered cell is empty at t = 0");
            let on_edge = match side {
                Side::Top => r == 0,
                Side::Bottom => r == ROWS - 1,
                Side::Left => c == 0,
                Side::Right => c == COLS - 1,
            };
            assert!(on_edge, "seed {seed}: ({c},{r}) is off the {side:?} edge");
        }
        for (c, r) in covered(&s.frame(0.05 * p.entry_seconds as f64)) {
            let near = match side {
                Side::Top => r < ROWS / 4,
                Side::Bottom => r >= ROWS - ROWS / 4,
                Side::Left => c < COLS / 4,
                Side::Right => c >= COLS - COLS / 4,
            };
            assert!(near, "seed {seed}: ({c},{r}) is covered early, far from {side:?}");
        }
    }
    assert_eq!(seen.len(), 4, "sides seen: {seen:?}");
}

#[test]
fn the_entry_grows_and_never_goes_back() {
    let p = Params::default();
    let s = Saver::new(3, &p, COLS, ROWS);
    let end = s.entry_end();
    let mut was = vec![false; COLS as usize * ROWS as usize];
    let mut counts = Vec::new();
    let steps = (end * 30.0).ceil() as usize;
    for k in 0..=steps {
        let t = (k as f64 / 30.0).min(end);
        let f = s.frame(t);
        let mut n = 0;
        for (i, c) in f.cells.iter().enumerate() {
            assert!(c.cover || !was[i], "cell {i} uncovered again at t = {t}");
            was[i] = c.cover;
            n += c.cover as usize;
        }
        counts.push(n);
    }
    // Every window of one second must hold a strict growth, until everything is covered.
    let full = COLS as usize * ROWS as usize;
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
        let s = Saver::new(seed, &p, COLS, ROWS);
        let f = s.frame(s.entry_end());
        assert!(f.cells.iter().all(|c| c.cover && c.glyph == ' '), "seed {seed}: not all black at the end");
        assert!(s.entry_end() - p.front_seconds as f64 > 0.5 * p.entry_seconds as f64);
        let mid = s.frame(0.5 * p.entry_seconds as f64);
        assert!(mid.cells.iter().any(|c| !c.cover), "seed {seed}: everything covered at half time");
    }
}

#[test]
fn no_flow_before_the_entry_ends() {
    let p = Params::default();
    let s = Saver::new(5, &p, COLS, ROWS);
    let end = s.entry_end();
    let front = ['.', '·', '\'', ','];
    let mut k = 0;
    while (k as f64) * 0.1 < end {
        let f = s.frame(k as f64 * 0.1);
        for c in &f.cells {
            if c.glyph != ' ' {
                assert!(front.contains(&c.glyph), "glyph {:?} at step {k}", c.glyph);
                assert_eq!(c.grey as f32, p.front_grey.round());
            }
        }
        k += 1;
    }
}
