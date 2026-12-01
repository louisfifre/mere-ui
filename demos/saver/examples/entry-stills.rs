//! Contact sheets of the entry: still pictures from the core's CPU reference, at the real grain of a 4K display,
//! over the stand-in desktop, so that a person can judge the entry mid-way without a browser or a window.
//!
//! `cargo run -p saver --release --example entry-stills -- [--out DIR] [--seed N]` writes `entry-light.png` and
//! `entry-dark.png`. On each sheet a row is one preset at one seed, in the order of `ENTRY_VARIANTS`, each preset
//! at seed N then N+1; a column is one moment, at 30, 50 and 70 % of that entry's time. Each cell is a crop of
//! 800 x 450 device pixels shown one for one, centred on the grains the front reached in the 0.3 s before. No cell is reduced
//! or averaged.

use saver::{Desktop, stand_in};
use screensaver::variants::ENTRY_VARIANTS;
use screensaver::Entry;

const SCREEN: (u32, u32) = (3840, 2160);
const CELL: (u32, u32) = (800, 450);
const GAP: u32 = 16;
const MOMENTS: [f64; 3] = [0.3, 0.5, 0.7];

/// Where the front passes at `t`, in device pixels, whatever the length of the ramp behind it: the middle of
/// the tenth of the screen where most grains were reached in the 0.3 s before. The middle of the screen if none.
fn front_at(e: &Entry, t: f64) -> (u32, u32) {
    // Counted on a grid of 10 x 10 boxes; the centre of the box with the most.
    let (bw, bh) = (SCREEN.0 / 10, SCREEN.1 / 10);
    let mut count = [0u32; 100];
    for (i, &a) in e.arrivals().iter().enumerate() {
        if (0.0..0.3).contains(&(t - a as f64)) {
            let (x, y) = ((i as u32 % e.cols) * e.grain, (i as u32 / e.cols) * e.grain);
            count[((y / bh).min(9) * 10 + (x / bw).min(9)) as usize] += 1;
        }
    }
    let best = (0..100).max_by_key(|&k| (count[k], std::cmp::Reverse(k))).unwrap_or(0) as u32;
    if count[best as usize] == 0 {
        return (SCREEN.0 / 2, SCREEN.1 / 2);
    }
    ((best % 10) * bw + bw / 2, (best / 10) * bh + bh / 2)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let out = value("--out").unwrap_or_else(|| "target/screensaver".into());
    let seed: u64 = value("--seed").map_or(1, |s| s.parse().expect("--seed wants a number"));
    let seeds = [seed, seed + 1];
    let rows = ENTRY_VARIANTS.len() * seeds.len();
    let (sw, sh) = (MOMENTS.len() as u32 * (CELL.0 + GAP) + GAP, rows as u32 * (CELL.1 + GAP) + GAP);
    let desks = [(Desktop::Light, "light"), (Desktop::Dark, "dark")];
    let backs: Vec<Vec<u8>> = desks.iter().map(|&(d, _)| stand_in(d, SCREEN.0, SCREEN.1)).collect();
    let mut sheets: Vec<Vec<u8>> = desks.iter().map(|_| [24u8, 24, 24, 255].repeat((sw * sh) as usize)).collect();
    let mut row = 0u32;
    for v in &ENTRY_VARIANTS {
        for &s in &seeds {
            let e = Entry::new(s, &v.params(), SCREEN.0, SCREEN.1);
            for (col, share) in MOMENTS.iter().enumerate() {
                let t = share * e.end();
                let (fx, fy) = front_at(&e, t);
                let x0 = fx.saturating_sub(CELL.0 / 2).min(SCREEN.0 - CELL.0);
                let y0 = fy.saturating_sub(CELL.1 / 2).min(SCREEN.1 - CELL.1);
                let (ox, oy) = (GAP + col as u32 * (CELL.0 + GAP), GAP + row * (CELL.1 + GAP));
                for y in 0..CELL.1 {
                    for x in 0..CELL.0 {
                        let (dx, dy) = (x0 + x, y0 + y);
                        let shade = e.shade(t, ((dy / e.grain) * e.cols + dx / e.grain) as usize);
                        let a = shade.alpha as f32 / 255.0;
                        let di = ((dy * SCREEN.0 + dx) * 4) as usize;
                        let si = (((oy + y) * sw + ox + x) * 4) as usize;
                        for (back, sheet) in backs.iter().zip(sheets.iter_mut()) {
                            for k in 0..3 {
                                sheet[si + k] = (back[di + k] as f32 * (1.0 - a) + shade.grey as f32 * a).round() as u8;
                            }
                        }
                    }
                }
                eprintln!("{} seed {s}: {:.0} % = {t:.2} s of {:.2} s, crop at ({x0}, {y0})", v.name, share * 100.0, e.end());
            }
            row += 1;
        }
    }
    std::fs::create_dir_all(&out).expect("the output folder");
    for ((_, name), sheet) in desks.iter().zip(&sheets) {
        let path = std::path::Path::new(&out).join(format!("entry-{name}.png"));
        std::fs::write(&path, mere_png::encode(sw, sh, sheet)).expect("the sheet is written");
        eprintln!("wrote {}", path.display());
    }
}
