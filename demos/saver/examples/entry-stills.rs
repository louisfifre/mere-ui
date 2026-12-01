//! Contact sheets of the entry: still pictures from the core's CPU reference over the stand-in desktop of a 4K
//! display, so that a person can judge the entry without a browser or a window.
//!
//! `cargo run -p saver --release --example entry-stills -- [--out DIR] [--seed N] [--variant NAME]
//! [--set NAME=VALUE]... [--tag TAG]` writes one
//! sheet per entry variant (or only the one named) and desktop, `entry-<variant>-<light|dark>.png`. For each of seeds N and N+1, a first row shows the
//! whole 3840 x 2160 screen at 25, 50 and 75 % of the entry's time, reduced by plain subsampling: one device
//! pixel kept in 5 each way, never a mean, 5 being odd so that every spot of the dither is kept (one in 4 would
//! keep a quarter of the dither's thresholds and lie about the density). The whole screen is where one shape
//! from one place is judged. A second row shows crops of 768 x 432 device pixels at the same moments, one for
//! one at the real grain, centred where the front reached most grains in the 0.3 s before.
//!
//! `--set NAME=VALUE` (repeatable) is applied over the variant's params and `--tag TAG` puts the tag in the file's
//! name, `entry-<variant>-<TAG>-<light|dark>.png`, and the settings in the title. Each seed's header counts the
//! closed pockets of desktop of 64 x 64 px or more at each moment (as `tests/shape.rs` measures them, on blocks of
//! 4 x 4 grains) and their share of the screen. A loupe sheet, `entry-<variant>[-<TAG>]-loupe-light.png`, shows the
//! first seed at 200 x 120 px where half is black, each device pixel repeated 3 times, never a mean.

use mere_app::Gfx;
use mere_draw::{DrawList, ImageId};
use mere_math::{Color, Rect, Vec2};
use saver::{Desktop, stand_in};
use screensaver::Entry;
use screensaver::variants::ENTRY_VARIANTS;

const SCREEN: (u32, u32) = (3840, 2160);
const KEEP: u32 = 5;
const CELL: (u32, u32) = (SCREEN.0 / KEEP, SCREEN.1 / KEEP);
const GAP: u32 = 16;
const LINE: u32 = 28;
const MOMENTS: [f64; 3] = [0.25, 0.5, 0.75];

/// Where the front passes at `t`, in device pixels: the middle of the tenth of the screen where most grains were
/// reached in the 0.3 s before. The middle of the screen if none.
fn front_at(e: &Entry, t: f64) -> (u32, u32) {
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

/// The colour of device pixel (`dx`, `dy`) at `t`: the desktop under the grain's shade.
fn pixel(e: &Entry, back: &[u8], t: f64, dx: u32, dy: u32) -> [u8; 3] {
    let shade = e.shade(t, ((dy / e.grain) * e.cols + dx / e.grain) as usize);
    let a = shade.alpha as f32 / 255.0;
    let di = ((dy * SCREEN.0 + dx) * 4) as usize;
    std::array::from_fn(|k| (back[di + k] as f32 * (1.0 - a) + shade.grey as f32 * a).round() as u8)
}

/// Closed pockets of desktop at `t`, measured as `tests/shape.rs` does: blocks of 4 x 4 grains whose mean opacity
/// is under one half are desktop; the 4-connected pieces of them that touch no side of the screen and cover
/// 64 x 64 px or more are pockets. Returns their count and their share of the screen in %.
fn pockets(e: &Entry, t: f64) -> (u32, f32) {
    let (bw, bh) = ((e.cols / 4) as usize, (e.rows / 4) as usize);
    let side = 4.0 * e.grain as f32;
    let mut desk = vec![false; bw * bh];
    for by in 0..bh {
        for bx in 0..bw {
            let mut sum = 0.0;
            for k in 0..16 {
                let (gx, gy) = (bx * 4 + k % 4, by * 4 + k / 4);
                sum += e.look.opacity((t - e.arrivals()[gy * e.cols as usize + gx] as f64) as f32);
            }
            desk[by * bw + bx] = sum / 16.0 < 0.5;
        }
    }
    let mut seen = vec![false; bw * bh];
    let (mut n, mut area) = (0u32, 0usize);
    for s in 0..bw * bh {
        if !desk[s] || seen[s] {
            continue;
        }
        seen[s] = true;
        let mut stack = vec![s];
        let (mut size, mut edge) = (0usize, false);
        while let Some(i) = stack.pop() {
            size += 1;
            let (x, y) = (i % bw, i / bw);
            edge |= x == 0 || y == 0 || x + 1 == bw || y + 1 == bh;
            let near = [(x > 0).then(|| i - 1), (x + 1 < bw).then(|| i + 1), (y > 0).then(|| i - bw), (y + 1 < bh).then(|| i + bw)];
            for j in near.into_iter().flatten() {
                if desk[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        if !edge && size as f32 * side * side >= 64.0 * 64.0 {
            n += 1;
            area += size;
        }
    }
    (n, area as f32 / (bw * bh) as f32 * 100.0)
}

fn is_black(e: &Entry, t: f64, x: u32, y: u32) -> bool {
    e.shade(t, ((y / e.grain) * e.cols + x / e.grain) as usize).alpha >= 128
}

/// The crop of `cw` x `ch` px whose share of black at `t` is nearest one half: the middle of the band of grain.
fn half_black(e: &Entry, t: f64, cw: u32, ch: u32) -> (u32, u32) {
    let mut best = (f32::INFINITY, 0, 0);
    for y0 in (0..=SCREEN.1 - ch).step_by(ch as usize / 2) {
        for x0 in (0..=SCREEN.0 - cw).step_by(cw as usize / 2) {
            let (mut n, mut k) = (0u32, 0u32);
            for y in (y0..y0 + ch).step_by(4) {
                for x in (x0..x0 + cw).step_by(4) {
                    n += 1;
                    k += is_black(e, t, x, y) as u32;
                }
            }
            let d = (k as f32 / n as f32 - 0.5).abs();
            if d < best.0 {
                best = (d, x0, y0);
            }
        }
    }
    (best.1, best.2)
}

/// The words are drawn by the kit's own renderer over the sheet, offscreen.
fn write_sheet(path: &std::path::Path, sw: u32, sh: u32, sheet: &[u8], words: &[(u32, u32, String)]) {
    let mut r = mere_win32::Renderer::offscreen(sw, sh, 1.0).expect("an offscreen renderer");
    r.upload_image(ImageId(1), sw, sh, sheet);
    r.begin(Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 });
    let mut list = DrawList::default();
    list.image(ImageId(1), Rect::new(0.0, 0.0, sw as f32, sh as f32));
    for (x, y, text) in words {
        list.text(Vec2::new(*x as f32, *y as f32 + 4.0), text.clone(), 15.0, Color { r: 0.92, g: 0.92, b: 0.92, a: 1.0 });
    }
    r.draw_list(&list);
    r.end();
    let rgba = r.read_rgba().expect("the sheet is read back");
    std::fs::write(path, mere_png::encode(sw, sh, &rgba)).expect("the sheet is written");
    eprintln!("wrote {}", path.display());
}

/// A loupe for the first seed, light desktop: at 25, 50 and 75 %, 200 x 120 px where half is black, each device
/// pixel repeated 3 times each way (nearest, never a mean).
fn loupe(out: &str, stem: &str, seed: u64, e: &Entry, back: &[u8]) {
    const K: u32 = 3;
    let (cw, ch) = (200u32, 120u32);
    let (sw, sh) = (MOMENTS.len() as u32 * (cw * K + GAP) + GAP, LINE + GAP + ch * K + GAP);
    let mut pic = [24u8, 24, 24, 255].repeat((sw * sh) as usize);
    let words = vec![(GAP, 4, format!("{stem}, seed {seed}: loupe x{K} (each device pixel repeated, no mean), {cw} x {ch} px, the place where half is black, at 25, 50, 75 %"))];
    for (col, share) in MOMENTS.iter().enumerate() {
        let t = share * e.end();
        let (x0, y0) = half_black(e, t, cw, ch);
        let ox = GAP + col as u32 * (cw * K + GAP);
        for y in 0..ch * K {
            for x in 0..cw * K {
                let c = pixel(e, back, t, x0 + x / K, y0 + y / K);
                let si = (((LINE + GAP + y) * sw + ox + x) * 4) as usize;
                pic[si..si + 3].copy_from_slice(&c);
            }
        }
    }
    write_sheet(&std::path::Path::new(out).join(format!("entry-{stem}-loupe-light.png")), sw, sh, &pic, &words);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let out = value("--out").unwrap_or_else(|| "target/screensaver".into());
    let seed: u64 = value("--seed").map_or(1, |s| s.parse().expect("--seed wants a number"));
    let seeds = [seed, seed + 1];
    let head = 2 * LINE + GAP;
    let block = LINE + CELL.1 + LINE + CELL.1 + GAP;
    let (sw, sh) = (MOMENTS.len() as u32 * (CELL.0 + GAP) + GAP, head + seeds.len() as u32 * block);
    let desks = [(Desktop::Light, "light"), (Desktop::Dark, "dark")];
    let backs: Vec<Vec<u8>> = desks.iter().map(|&(d, _)| stand_in(d, SCREEN.0, SCREEN.1)).collect();
    std::fs::create_dir_all(&out).expect("the output folder");
    let only = value("--variant");
    let tag = value("--tag");
    let sets: Vec<(String, f32)> = args
        .windows(2)
        .filter(|w| w[0] == "--set")
        .map(|w| {
            let (n, v) = w[1].split_once('=').expect("--set wants NAME=VALUE");
            (n.to_string(), v.parse().expect("--set wants a number"))
        })
        .collect();
    let settings = sets.iter().map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join(", ");
    for v in ENTRY_VARIANTS.iter().filter(|v| only.as_deref().is_none_or(|n| n == v.name)) {
        let mut params = v.params();
        for (n, x) in &sets {
            params.set(n, *x).unwrap_or_else(|e| panic!("--set {n}: {e:?}"));
        }
        let stem = tag.as_ref().map_or(v.name.to_string(), |t| format!("{}-{t}", v.name));
        let title = if tag.is_some() { format!("{} [{settings}]", v.name) } else { v.name.to_string() };
        let mut sheets: Vec<Vec<u8>> = desks.iter().map(|_| [24u8, 24, 24, 255].repeat((sw * sh) as usize)).collect();
        let mut words: Vec<(u32, u32, String)> = vec![
            (GAP, 4, format!("{title}: {}", v.question)),
            (GAP, 4 + LINE, format!("Whole rows: the whole {} x {} screen, 1 pixel kept in {KEEP} each way, plain subsampling, no averaging. Crop rows: one device pixel per pixel, the real grain.", SCREEN.0, SCREEN.1)),
        ];
        for (k, &s) in seeds.iter().enumerate() {
            let e = Entry::new(s, &params, SCREEN.0, SCREEN.1);
            let found: Vec<String> = MOMENTS
                .iter()
                .map(|m| {
                    let (n, share) = pockets(&e, m * e.end() as f64);
                    format!("{n} ({share:.2} %)")
                })
                .collect();
            let found = found.join(", ");
            eprintln!("{stem} seed {s}: closed pockets of 64 x 64 px or more at 25, 50, 75 %: {found}");
            if k == 0 {
                loupe(&out, &stem, s, &e, &backs[0]);
            }
            let top = head + k as u32 * block;
            words.push((GAP, top, format!("seed {s}, whole screen at 25, 50 and 75 % of {:.2} s, starting at {:?}; closed desktop pockets of 64 x 64 px or more: {found}", e.end(), e.spread.starts[0].place)));
            words.push((GAP, top + LINE + CELL.1, "the same moments, crops at the real grain where the front just passed".into()));
            for (col, share) in MOMENTS.iter().enumerate() {
                let t = share * e.end();
                let ox = GAP + col as u32 * (CELL.0 + GAP);
                let (fx, fy) = front_at(&e, t);
                let x0 = fx.saturating_sub(CELL.0 / 2).min(SCREEN.0 - CELL.0);
                let y0 = fy.saturating_sub(CELL.1 / 2).min(SCREEN.1 - CELL.1);
                for y in 0..CELL.1 {
                    for x in 0..CELL.0 {
                        for (back, sheet) in backs.iter().zip(sheets.iter_mut()) {
                            let whole = pixel(&e, back, t, x * KEEP, y * KEEP);
                            let crop = pixel(&e, back, t, x0 + x, y0 + y);
                            for (oy, c) in [(top + LINE, whole), (top + 2 * LINE + CELL.1, crop)] {
                                let si = (((oy + y) * sw + ox + x) * 4) as usize;
                                sheet[si..si + 3].copy_from_slice(&c);
                            }
                        }
                    }
                }
                eprintln!("{stem} seed {s}: {:.0} % = {t:.2} s of {:.2} s, crop at ({x0}, {y0})", share * 100.0, e.end());
            }
        }
        for ((_, name), sheet) in desks.iter().zip(&sheets) {
            write_sheet(&std::path::Path::new(&out).join(format!("entry-{stem}-{name}.png")), sw, sh, sheet, &words);
        }
    }
}
