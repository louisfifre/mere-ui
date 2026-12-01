//! Throwaway research prototype (not to merge): other ways to spread the entry's black, drawn as contact sheets
//! in the same layout as `entry-stills`, so that a person can judge them beside the round's presets.
//!
//! Every candidate is reduced to one number per device pixel: the second at which that pixel turns black (one
//! bit: before it the desktop, after it black). The body of black comes from the core's organic spread (the
//! blob's outline, without its roughness) or from a growth computed here; the band of grain at its edge comes
//! from a threshold per grain.
//!
//! `cargo run -p saver --release --example entry-spread-stills -- --out DIR [--only NAME]`

use mere_app::Gfx;
use mere_draw::{DrawList, ImageId};
use mere_math::{Color, Rect, Vec2};
use saver::{Desktop, stand_in};
use screensaver::rand::{hash, hash32, noise32, unit, unit32};
use screensaver::variants::entry_variant;
use screensaver::{Entry, Params, Spread};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const SCREEN: (u32, u32) = (3840, 2160);
const KEEP: u32 = 5;
const CELL: (u32, u32) = (SCREEN.0 / KEEP, SCREEN.1 / KEEP);
const GAP: u32 = 16;
const LINE: u32 = 28;
const MOMENTS: [f64; 3] = [0.25, 0.5, 0.75];
/// The grain of every candidate, in device pixels, as the presets.
const GRAIN: u32 = 2;
const GW: u32 = SCREEN.0 / GRAIN;
const GH: u32 = SCREEN.1 / GRAIN;
/// Seconds of every candidate's spread, so that the moments compare.
const SECONDS: f32 = 5.0;

// ---------------------------------------------------------------------------------------------------------
// Blue noise: Ulichney's void-and-cluster, 64 x 64, torus.

const BN: usize = 64;

fn blue_noise(seed: u64) -> Vec<f32> {
    let n = BN * BN;
    let sigma = 1.5f32;
    let r = 8i32;
    let mut kernel = Vec::new();
    for dy in -r..=r {
        for dx in -r..=r {
            kernel.push((dx, dy, (-((dx * dx + dy * dy) as f32) / (2.0 * sigma * sigma)).exp()));
        }
    }
    let add = |e: &mut [f32], i: usize, s: f32| {
        let (x, y) = ((i % BN) as i32, (i / BN) as i32);
        for &(dx, dy, k) in &kernel {
            let (xx, yy) = ((x + dx).rem_euclid(BN as i32) as usize, (y + dy).rem_euclid(BN as i32) as usize);
            e[yy * BN + xx] += s * k;
        }
    };
    // Initial pattern: a tenth of the cells, at random, then relaxed until stable.
    let mut on = vec![false; n];
    let mut e = vec![0f32; n];
    let mut count = 0;
    let mut k = 0u64;
    while count < n / 10 {
        let i = (hash(seed, k) % n as u64) as usize;
        k += 1;
        if !on[i] {
            on[i] = true;
            add(&mut e, i, 1.0);
            count += 1;
        }
    }
    let tightest = |on: &[bool], e: &[f32], want: bool| -> usize {
        let mut best = usize::MAX;
        for i in 0..n {
            if on[i] == want && (best == usize::MAX || (want && e[i] > e[best]) || (!want && e[i] < e[best])) {
                best = i;
            }
        }
        best
    };
    loop {
        let c = tightest(&on, &e, true);
        on[c] = false;
        add(&mut e, c, -1.0);
        let v = tightest(&on, &e, false);
        on[v] = true;
        add(&mut e, v, 1.0);
        if v == c {
            break;
        }
    }
    let mut rank = vec![0usize; n];
    // Phase 1: rank the initial ones by removing the tightest cluster.
    let (mut on1, mut e1) = (on.clone(), e.clone());
    for rk in (0..count).rev() {
        let c = tightest(&on1, &e1, true);
        on1[c] = false;
        add(&mut e1, c, -1.0);
        rank[c] = rk;
    }
    // Phases 2 and 3: fill the largest void, one by one, to the end.
    for rk in count..n {
        let v = tightest(&on, &e, false);
        on[v] = true;
        add(&mut e, v, 1.0);
        rank[v] = rk;
    }
    rank.iter().map(|&r| (r as f32 + 0.5) / n as f32).collect()
}

const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

#[derive(Copy, Clone)]
enum Thresholds {
    Bayer,
    White,
    Blue,
}

struct Tiles {
    blue: Vec<f32>,
    off: (u32, u32),
    seed: u32,
}

impl Tiles {
    fn new(seed: u64, blue: &[f32]) -> Tiles {
        Tiles { blue: blue.to_vec(), off: ((hash(seed, 71) % 64) as u32, (hash(seed, 72) % 64) as u32), seed: hash(seed, 73) as u32 }
    }
    /// A threshold in (0, 1) for the cell at column `x`, row `y`.
    fn at(&self, kind: Thresholds, x: u32, y: u32) -> f32 {
        match kind {
            Thresholds::Bayer => (BAYER[((y & 3) * 4 + (x & 3)) as usize] as f32 + 0.5) / 16.0,
            Thresholds::White => unit32(hash32(self.seed, x, y)),
            Thresholds::Blue => self.blue[(((y + self.off.1) as usize) % BN) * BN + ((x + self.off.0) as usize) % BN],
        }
    }
}

// ---------------------------------------------------------------------------------------------------------
// Bodies: when the solid black reaches each grain, in seconds 0..=SECONDS.

/// The blob's params with its roughness off: the core's organic outline from one place, nothing else.
fn blob_params() -> Params {
    let mut p = entry_variant("blob").unwrap().params();
    for (k, v) in [
        ("entry_roughness", 0.0),
        ("entry_seconds", SECONDS),
        ("entry_spread_curve_x1", 0.0),
        ("entry_spread_curve_y1", 0.0),
        ("entry_spread_curve_x2", 1.0),
        ("entry_spread_curve_y2", 1.0),
        ("entry_grain_px", GRAIN as f32),
    ] {
        p.set(k, v).unwrap();
    }
    p
}

fn organic_body(seed: u64) -> Vec<f32> {
    Entry::new(seed, &blob_params(), SCREEN.0, SCREEN.1).arrivals().to_vec()
}

fn start_grain(seed: u64) -> (u32, u32) {
    let s = Spread::new(seed, &blob_params(), SCREEN.0, SCREEN.1);
    let pt = s.starts[0].point;
    (((pt[0] / GRAIN as f32) as u32).min(GW - 1), ((pt[1] / GRAIN as f32) as u32).min(GH - 1))
}

/// Broad slowness, as the organic lobes: e^(w (2 noise - 1)) over lumps of `px` device pixels.
fn slowness(seed: u64, wobble: f32, px: f32) -> Vec<f32> {
    let s = hash(seed, 0x5100) as u32;
    let mut v = Vec::with_capacity((GW * GH) as usize);
    for gy in 0..GH {
        for gx in 0..GW {
            let (x, y) = ((gx * GRAIN) as f32, (gy * GRAIN) as f32);
            v.push((wobble * (2.0 * noise32(s, x / px, y / px) - 1.0)).exp());
        }
    }
    v
}

fn normalise(t: &mut [f32]) {
    let m = t.iter().cloned().filter(|v| v.is_finite()).fold(0.0f32, f32::max).max(1e-6);
    for v in t.iter_mut() {
        *v = (*v / m).min(1.0) * SECONDS;
    }
}

/// Eden growth as first-passage percolation: Dijkstra over the grains, entering a grain costs an exponential
/// draw times the broad slowness.
fn eden_body(seed: u64) -> Vec<f32> {
    let slow = slowness(seed, 0.6, 500.0);
    let n = (GW * GH) as usize;
    let cost: Vec<f32> = (0..n)
        .map(|i| {
            let u = unit(hash(hash(seed, 0x5200), i as u64)).max(1e-7);
            -u.ln() * slow[i]
        })
        .collect();
    let mut t = vec![f32::INFINITY; n];
    let (sx, sy) = start_grain(seed);
    let s = (sy * GW + sx) as usize;
    t[s] = 0.0;
    let mut heap = BinaryHeap::new();
    heap.push(Reverse((0u32, s)));
    while let Some(Reverse((bits, i))) = heap.pop() {
        let ti = f32::from_bits(bits);
        if ti > t[i] {
            continue;
        }
        let (c, r) = ((i as u32) % GW, (i as u32) / GW);
        let near = [(c > 0).then(|| i - 1), (c + 1 < GW).then(|| i + 1), (r > 0).then(|| i - GW as usize), (r + 1 < GH).then(|| i + GW as usize)];
        for nb in near.into_iter().flatten() {
            let nt = ti + cost[nb];
            if nt < t[nb] {
                t[nb] = nt;
                heap.push(Reverse((nt.to_bits(), nb)));
            }
        }
    }
    normalise(&mut t);
    t
}

/// Three passes of a box blur of radius `r` over a `w` x `h` field: close to a Gaussian.
fn blur(f: &mut Vec<f32>, w: usize, h: usize, r: usize) {
    let mut tmp = vec![0f32; w * h];
    for _ in 0..3 {
        for y in 0..h {
            let row = &f[y * w..(y + 1) * w];
            let mut acc = 0f32;
            for x in 0..=r.min(w - 1) {
                acc += row[x];
            }
            for x in 0..w {
                let lo = x as i64 - r as i64;
                let cnt = ((x + r).min(w - 1) as i64 - lo.max(0) + 1) as f32;
                tmp[y * w + x] = acc / cnt;
                if x + r + 1 < w {
                    acc += row[x + r + 1];
                }
                if lo >= 0 {
                    acc -= row[lo as usize];
                }
            }
        }
        for x in 0..w {
            let mut acc = 0f32;
            for y in 0..=r.min(h - 1) {
                acc += tmp[y * w + x];
            }
            for y in 0..h {
                let lo = y as i64 - r as i64;
                let cnt = ((y + r).min(h - 1) as i64 - lo.max(0) + 1) as f32;
                f[y * w + x] = acc / cnt;
                if y + r + 1 < h {
                    acc += tmp[(y + r + 1) * w + x];
                }
                if lo >= 0 {
                    acc -= tmp[lo as usize * w + x];
                }
            }
        }
    }
}

/// The neighbour rule: each grain gathers pressure from the black around it (the share of black in a zone of
/// about `zone_px`, raised to `sharp`) and turns black when its pressure passes its own blue-noise threshold.
/// The share is measured on blocks of 8 px and read between them. Returns when each grain turned black.
fn pressure_body(seed: u64, tiles: &Tiles, zone_px: f32, sharp: f32) -> Vec<f32> {
    const B: u32 = 4; // grains per block side: 8 px
    let (bw, bh) = ((GW / B) as usize, (GH / B) as usize);
    let r = ((zone_px / (B * GRAIN) as f32) / 2.0).round().max(1.0) as usize;
    let slow = slowness(seed, 0.6, 500.0);
    let n = (GW * GH) as usize;
    let thr: Vec<f32> = (0..n).map(|i| -(1.0 - tiles.at(Thresholds::Blue, i as u32 % GW, i as u32 / GW)).ln()).collect();
    let mut black = vec![f32::INFINITY; n];
    let mut press = vec![0f32; n];
    let mut count = vec![0u32; bw * bh];
    let (sx, sy) = start_grain(seed);
    for gy in sy.saturating_sub(6)..(sy + 7).min(GH) {
        for gx in sx.saturating_sub(6)..(sx + 7).min(GW) {
            let i = (gy * GW + gx) as usize;
            black[i] = 0.0;
            count[((gy / B) as usize).min(bh - 1) * bw + ((gx / B) as usize).min(bw - 1)] += 1;
        }
    }
    let mut left = black.iter().filter(|v| v.is_infinite()).count();
    let rate = 0.5f32;
    let mut step = 0u32;
    let mut dens = vec![0f32; bw * bh];
    while left > 0 && step < 100_000 {
        step += 1;
        for (d, c) in dens.iter_mut().zip(&count) {
            *d = *c as f32 / (B * B) as f32;
        }
        blur(&mut dens, bw, bh, r);
        // Only blocks that see some black can change.
        for by in 0..bh {
            for bx in 0..bw {
                if dens[by * bw + bx] < 1e-4 || count[by * bw + bx] == B * B {
                    continue;
                }
                for gy in by as u32 * B..(by as u32 + 1) * B {
                    for gx in bx as u32 * B..(bx as u32 + 1) * B {
                        let i = (gy * GW + gx) as usize;
                        if black[i].is_finite() {
                            continue;
                        }
                        // Bilinear read of the block density at the grain's centre.
                        let fx = ((gx as f32 + 0.5) / B as f32 - 0.5).clamp(0.0, bw as f32 - 1.0);
                        let fy = ((gy as f32 + 0.5) / B as f32 - 0.5).clamp(0.0, bh as f32 - 1.0);
                        let (x0, y0) = (fx as usize, fy as usize);
                        let (x1, y1) = ((x0 + 1).min(bw - 1), (y0 + 1).min(bh - 1));
                        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
                        let top = dens[y0 * bw + x0] * (1.0 - tx) + dens[y0 * bw + x1] * tx;
                        let bot = dens[y1 * bw + x0] * (1.0 - tx) + dens[y1 * bw + x1] * tx;
                        let d = top * (1.0 - ty) + bot * ty;
                        press[i] += rate * d.powf(sharp) / slow[i];
                        if press[i] >= thr[i] {
                            black[i] = step as f32;
                            left -= 1;
                        }
                    }
                }
            }
        }
        // Count the new black after the sweep, so that one step reads one state.
        for c in count.iter_mut() {
            *c = 0;
        }
        for gy in 0..(bh as u32 * B) {
            for gx in 0..(bw as u32 * B) {
                if black[(gy * GW + gx) as usize].is_finite() {
                    count[(gy / B) as usize * bw + (gx / B) as usize] += 1;
                }
            }
        }
    }
    eprintln!("pressure seed {seed}: {step} steps, {left} grains left");
    normalise(&mut black);
    black
}

// ---------------------------------------------------------------------------------------------------------
// Pictures.

/// When each device pixel turns black, or an entry of the core read through its own shade.
enum Black {
    Pixels(Vec<f32>),
    Core(Entry),
}

impl Black {
    fn at(&self, t: f64, x: u32, y: u32) -> bool {
        match self {
            Black::Pixels(b) => t >= b[(y * SCREEN.0 + x) as usize] as f64,
            Black::Core(e) => e.shade(t, ((y / e.grain) * e.cols + x / e.grain) as usize).alpha == 255,
        }
    }
    fn end(&self) -> f64 {
        match self {
            Black::Pixels(b) => b.iter().cloned().fold(0.0f32, f32::max) as f64 + 1e-3,
            Black::Core(e) => e.end(),
        }
    }
}

/// Per pixel, from per-grain body times and a threshold kind: one-bit, black at body + band x threshold.
fn banded(body: &[f32], tiles: &Tiles, kind: Thresholds, band: f32) -> Vec<f32> {
    let mut out = vec![0f32; (SCREEN.0 * SCREEN.1) as usize];
    for y in 0..SCREEN.1 {
        for x in 0..SCREEN.0 {
            let (gx, gy) = (x / GRAIN, y / GRAIN);
            out[(y * SCREEN.0 + x) as usize] = body[(gy * GW + gx) as usize] + band * tiles.at(kind, gx, gy);
        }
    }
    out
}

/// Dots that grow: the screen cut into cells of `cell` px; a cell's dot is born as one pixel at body + band x
/// its blue-noise threshold, then doubles its side every `grow` seconds up to the whole cell.
fn growing(body: &[f32], tiles: &Tiles, band: f32, grow: f32, cell: u32, seed: u64) -> Vec<f32> {
    let mut out = vec![0f32; (SCREEN.0 * SCREEN.1) as usize];
    let s = hash(seed, 0x5300);
    for cy in 0..SCREEN.1 / cell {
        for cx in 0..SCREEN.0 / cell {
            let (mx, my) = ((cx * cell + cell / 2) / GRAIN, (cy * cell + cell / 2) / GRAIN);
            let born = body[(my.min(GH - 1) * GW + mx.min(GW - 1)) as usize] + band * tiles.at(Thresholds::Blue, cx, cy);
            // Where the first pixel stands, and the nested squares around it that it grows into.
            let h = hash(s, (cy as u64) << 32 | cx as u64);
            let (px, py) = ((h % cell as u64) as u32, ((h >> 8) % cell as u64) as u32);
            for y in 0..cell {
                for x in 0..cell {
                    let mut size = 1;
                    let mut t = born;
                    // The smallest square of side 1, 2, 4... aligned in the cell that holds both this pixel and the first.
                    while size < cell && (x / size != px / size || y / size != py / size) {
                        size *= 2;
                        t += grow;
                    }
                    out[((cy * cell + y) * SCREEN.0 + cx * cell + x) as usize] = t;
                }
            }
        }
    }
    out
}

/// Where the front passes at `t`: the middle of the tenth of the screen where most grains turned black in the
/// 0.3 s before.
fn front_at(b: &Black, t: f64) -> (u32, u32) {
    let (bw, bh) = (SCREEN.0 / 10, SCREEN.1 / 10);
    let mut count = [0u32; 100];
    for y in (0..SCREEN.1).step_by(4) {
        for x in (0..SCREEN.0).step_by(4) {
            if b.at(t, x, y) && !b.at(t - 0.3, x, y) {
                count[((y / bh).min(9) * 10 + (x / bw).min(9)) as usize] += 1;
            }
        }
    }
    let best = (0..100).max_by_key(|&k| (count[k], Reverse(k))).unwrap_or(0) as u32;
    if count[best as usize] == 0 {
        return (SCREEN.0 / 2, SCREEN.1 / 2);
    }
    ((best % 10) * bw + bw / 2, (best / 10) * bh + bh / 2)
}

/// Desktop pockets inside the black at `t`, measured on grains: desktop pieces (4-connected) that touch no side
/// of the screen. Returns (pieces of at least 1024 grains, 64 x 64 px, their share of the screen in %, the largest in grains).
fn pockets(b: &Black, t: f64) -> (u32, f32, u32) {
    let (w, h) = (GW as usize, GH as usize);
    let desk: Vec<bool> = (0..w * h).map(|i| !b.at(t, (i % w) as u32 * GRAIN, (i / w) as u32 * GRAIN)).collect();
    let mut seen = vec![false; w * h];
    let (mut n, mut area, mut big) = (0u32, 0u64, 0u32);
    let mut stack = Vec::new();
    for s in 0..w * h {
        if !desk[s] || seen[s] {
            continue;
        }
        seen[s] = true;
        stack.push(s);
        let (mut size, mut edge) = (0u32, false);
        while let Some(i) = stack.pop() {
            size += 1;
            let (x, y) = (i % w, i / w);
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                edge = true;
            }
            let near = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
            for j in near.into_iter().flatten() {
                if desk[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        if !edge && size >= 1024 {
            n += 1;
            area += size as u64;
            big = big.max(size);
        }
    }
    (n, area as f32 / (w * h) as f32 * 100.0, big)
}

fn colour(b: &Black, back: &[u8], t: f64, x: u32, y: u32) -> [u8; 3] {
    if b.at(t, x, y) {
        return [0, 0, 0];
    }
    let i = ((y * SCREEN.0 + x) * 4) as usize;
    [back[i], back[i + 1], back[i + 2]]
}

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

/// One contact sheet per desktop, as `entry-stills`: per seed, the whole screen kept one pixel in 5 (plain
/// subsampling), then crops at the real grain where the front just passed, at 25, 50 and 75 %.
fn sheets(out: &str, name: &str, words0: &str, runs: &[(u64, Black)], backs: &[Vec<u8>]) {
    let head = 2 * LINE + GAP;
    let block = LINE + CELL.1 + LINE + CELL.1 + GAP;
    let (sw, sh) = (MOMENTS.len() as u32 * (CELL.0 + GAP) + GAP, head + runs.len() as u32 * block);
    let mut pics: Vec<Vec<u8>> = backs.iter().map(|_| [24u8, 24, 24, 255].repeat((sw * sh) as usize)).collect();
    let mut words: Vec<(u32, u32, String)> = vec![
        (GAP, 4, format!("{name}: {words0}")),
        (GAP, 4 + LINE, "Whole rows: the whole 3840 x 2160 screen, 1 pixel kept in 5 each way, plain subsampling, no averaging. Crop rows: one device pixel per pixel, the real grain.".into()),
    ];
    for (k, (seed, b)) in runs.iter().enumerate() {
        let end = b.end();
        let top = head + k as u32 * block;
        let mut line = format!("seed {seed}, whole screen at 25, 50, 75 % of {end:.2} s. Closed pockets of desktop >= 64x64 px:");
        for (col, share) in MOMENTS.iter().enumerate() {
            let t = share * end;
            let (pn, pa, pb) = pockets(b, t);
            line += &format!(" {:.0} %: {pn} ({pa:.2} % of screen);", share * 100.0);
            let ox = GAP + col as u32 * (CELL.0 + GAP);
            let (fx, fy) = front_at(b, t);
            let x0 = fx.saturating_sub(CELL.0 / 2).min(SCREEN.0 - CELL.0);
            let y0 = fy.saturating_sub(CELL.1 / 2).min(SCREEN.1 - CELL.1);
            for y in 0..CELL.1 {
                for x in 0..CELL.0 {
                    for (back, pic) in backs.iter().zip(pics.iter_mut()) {
                        let whole = colour(b, back, t, x * KEEP, y * KEEP);
                        let crop = colour(b, back, t, x0 + x, y0 + y);
                        for (oy, c) in [(top + LINE, whole), (top + 2 * LINE + CELL.1, crop)] {
                            let si = (((oy + y) * sw + ox + x) * 4) as usize;
                            pic[si..si + 3].copy_from_slice(&c);
                        }
                    }
                }
            }
            eprintln!("{name} seed {seed}: {:.0} % = {t:.2} s, crop at ({x0}, {y0}), pockets {pn} / {pa:.3} % / largest {pb}", share * 100.0);
        }
        words.push((GAP, top, line));
        words.push((GAP, top + LINE + CELL.1, "the same moments, crops at the real grain where the front just passed".into()));
    }
    for ((d, pic), dn) in ["light", "dark"].iter().zip(&pics).zip(0..) {
        let _ = dn;
        write_sheet(&std::path::Path::new(out).join(format!("spread-{name}-{d}.png")), sw, sh, pic, &words);
    }
}


/// The crop of `cw` x `ch` px whose share of black at `t` is nearest one half: the middle of the band of grain.
fn half_black(b: &Black, t: f64, cw: u32, ch: u32) -> (u32, u32) {
    let mut best = (f32::INFINITY, 0, 0);
    for y0 in (0..=SCREEN.1 - ch).step_by(ch as usize / 2) {
        for x0 in (0..=SCREEN.0 - cw).step_by(cw as usize / 2) {
            let (mut n, mut k) = (0u32, 0u32);
            for y in (y0..y0 + ch).step_by(4) {
                for x in (x0..x0 + cw).step_by(4) {
                    n += 1;
                    k += b.at(t, x, y) as u32;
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

/// A loupe: for seed `runs[0]`, at 25, 50 and 75 %, a crop of 200 x 120 device pixels that is half black,
/// in the band, each pixel repeated 3 times each way (nearest, never a mean), so that 1 px and 2 px read apart.
fn loupe(out: &str, name: &str, runs: &[(u64, Black)], backs: &[Vec<u8>]) {
    const K: u32 = 3;
    let (cw, ch) = (200u32, 120u32);
    let (sw, sh) = (MOMENTS.len() as u32 * (cw * K + GAP) + GAP, LINE + GAP + ch * K + GAP);
    let mut pics: Vec<Vec<u8>> = backs.iter().map(|_| [24u8, 24, 24, 255].repeat((sw * sh) as usize)).collect();
    let (seed, b) = &runs[0];
    let mut words = vec![(GAP, 4, format!("{name}, seed {seed}: loupe x{K} (each device pixel repeated, no mean), 200 x 120 px, the place where half is black, at 25, 50, 75 %"))];
    for (col, share) in MOMENTS.iter().enumerate() {
        let t = share * b.end();
        let (x0, y0) = half_black(b, t, cw, ch);
        let ox = GAP + col as u32 * (cw * K + GAP);
        let _ = &mut words;
        for y in 0..ch * K {
            for x in 0..cw * K {
                for (back, pic) in backs.iter().zip(pics.iter_mut()) {
                    let c = colour(b, back, t, x0 + x / K, y0 + y / K);
                    let si = (((LINE + GAP + y) * sw + ox + x) * 4) as usize;
                    pic[si..si + 3].copy_from_slice(&c);
                }
            }
        }
    }
    for (d, pic) in ["light", "dark"].iter().zip(&pics) {
        write_sheet(&std::path::Path::new(out).join(format!("spread-{name}-loupe-{d}.png")), sw, sh, pic, &words);
    }
}

/// Crops only, side by side, at one moment: the same body with different thresholds, to compare the grain.
fn compare(out: &str, name: &str, title: &str, cols: &[(&str, Black)], share: f64, backs: &[Vec<u8>]) {
    let cw = 640u32;
    let ch = 640u32;
    let (sw, sh) = (cols.len() as u32 * (cw + GAP) + GAP, 2 * LINE + GAP + LINE + ch + GAP);
    let mut pics: Vec<Vec<u8>> = backs.iter().map(|_| [24u8, 24, 24, 255].repeat((sw * sh) as usize)).collect();
    let mut words = vec![(GAP, 4, format!("{name}: {title}")), (GAP, 4 + LINE, "Crops at the real grain, one device pixel per pixel, 640 x 640 px, the same place and moment in each.".to_string())];
    let t = share * cols[0].1.end();
    let (fx, fy) = front_at(&cols[0].1, t);
    let x0 = fx.saturating_sub(cw / 2).min(SCREEN.0 - cw);
    let y0 = fy.saturating_sub(ch / 2).min(SCREEN.1 - ch);
    for (k, (label, b)) in cols.iter().enumerate() {
        let ox = GAP + k as u32 * (cw + GAP);
        let top = 2 * LINE + GAP;
        words.push((ox, top, label.to_string()));
        for y in 0..ch {
            for x in 0..cw {
                for (back, pic) in backs.iter().zip(pics.iter_mut()) {
                    let c = colour(b, back, t, x0 + x, y0 + y);
                    let si = (((top + LINE + y) * sw + ox + x) * 4) as usize;
                    pic[si..si + 3].copy_from_slice(&c);
                }
            }
        }
    }
    for (d, pic) in ["light", "dark"].iter().zip(&pics) {
        write_sheet(&std::path::Path::new(out).join(format!("spread-{name}-{d}.png")), sw, sh, pic, &words);
    }
}

// ---------------------------------------------------------------------------------------------------------
// The circuit: its coarse map, and the same map with its closed pockets eaten from their rim.

fn circuit_params(sets: &[(&str, f32)]) -> Params {
    let mut p = entry_variant("circuit").unwrap().params();
    for (k, v) in sets {
        p.set(k, *v).unwrap();
    }
    p
}

/// The circuit's spread with every pocket filled: a coarse square that the black closes in (every way from it to
/// a side of the screen crosses black) is eaten from the pocket's rim at `fill` times the normal speed of one
/// square, from the moment it is closed.
fn close_pockets(mut s: Spread, fill: f32) -> Spread {
    let (w, h) = (s.cols as usize, s.rows as usize);
    let t: Vec<f32> = s.map.iter().map(|&v| v as f32 / 65535.0).collect();
    // Closing time: the widest way to a side, max over ways of the min time along it.
    let mut close = vec![f32::NEG_INFINITY; w * h];
    let mut heap: BinaryHeap<(u32, usize)> = BinaryHeap::new();
    for i in 0..w * h {
        let (x, y) = (i % w, i / w);
        if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
            close[i] = t[i];
            heap.push((t[i].to_bits(), i));
        }
    }
    while let Some((bits, i)) = heap.pop() {
        let c = f32::from_bits(bits);
        if c < close[i] {
            continue;
        }
        let (x, y) = (i % w, i / w);
        let near = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
        for j in near.into_iter().flatten() {
            let nc = c.min(t[j]);
            if nc > close[j] {
                close[j] = nc;
                heap.push((nc.to_bits(), j));
            }
        }
    }
    // A step of one square at the normal speed, in shares of the way: the screen's half perimeter in squares.
    let step = 1.0 / (w + h) as f32 / fill;
    let mut out = t.clone();
    let mut heap: BinaryHeap<Reverse<(u32, usize)>> = (0..w * h).map(|i| Reverse((out[i].to_bits(), i))).collect();
    while let Some(Reverse((bits, i))) = heap.pop() {
        let ti = f32::from_bits(bits);
        if ti > out[i] {
            continue;
        }
        let (x, y) = (i % w, i / w);
        let near = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
        for j in near.into_iter().flatten() {
            if close[j] < t[j] {
                let nt = (ti + step).max(close[j]);
                if nt < out[j] {
                    out[j] = nt;
                    heap.push(Reverse((nt.to_bits(), j)));
                }
            }
        }
    }
    s.map = out.iter().map(|&v| (v.clamp(0.0, 1.0) * 65535.0).round() as u16).collect();
    s
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();
    let out = value("--out").unwrap_or_else(|| "target/screensaver/spread".into());
    let only = value("--only");
    let want = |n: &str| only.as_deref().is_none_or(|o| o.split(',').any(|x| x == n));
    std::fs::create_dir_all(&out).expect("the output folder");
    let backs: Vec<Vec<u8>> = [Desktop::Light, Desktop::Dark].iter().map(|&d| stand_in(d, SCREEN.0, SCREEN.1)).collect();
    let blue = blue_noise(7);
    let seeds = [1u64, 2];
    let band = 0.6f32;

    if want("grain-compare") {
        let tiles = Tiles::new(1, &blue);
        let body = organic_body(1);
        let cols: Vec<(&str, Black)> = vec![
            ("Bayer 4 x 4 (today's dither)", Black::Pixels(banded(&body, &tiles, Thresholds::Bayer, band))),
            ("white noise (today's speckle)", Black::Pixels(banded(&body, &tiles, Thresholds::White, band))),
            ("blue noise (void-and-cluster)", Black::Pixels(banded(&body, &tiles, Thresholds::Blue, band))),
        ];
        compare(&out, "grain-compare", "one body, a band of 0.6 s where the chance of black rises evenly; only the thresholds differ", &cols, 0.5, &backs);
    }
    if want("blue-band") {
        let runs: Vec<(u64, Black)> = seeds.iter().map(|&s| (s, Black::Pixels(banded(&organic_body(s), &Tiles::new(s, &blue), Thresholds::Blue, band)))).collect();
        sheets(&out, "blue-band", "the blob's outline without roughness; behind its edge a band of 0.6 s where each 2 px grain turns black at its blue-noise threshold", &runs, &backs);
        loupe(&out, "blue-band", &runs, &backs);
    }
    if want("grow-2") {
        let runs: Vec<(u64, Black)> = seeds.iter().map(|&s| (s, Black::Pixels(growing(&organic_body(s), &Tiles::new(s, &blue), band, 0.4, 2, s)))).collect();
        sheets(&out, "grow-2", "the same body and band; each dot is born as 1 px at its blue-noise moment and becomes 2 x 2 px 0.4 s later", &runs, &backs);
        loupe(&out, "grow-2", &runs, &backs);
    }
    if want("grow-4") {
        let runs: Vec<(u64, Black)> = seeds.iter().map(|&s| (s, Black::Pixels(growing(&organic_body(s), &Tiles::new(s, &blue), band, 0.3, 4, s)))).collect();
        sheets(&out, "grow-4", "the same body and band; each dot is born as 1 px, then 2 x 2, then 4 x 4 px, 0.3 s apart (a reading of the chunks)", &runs, &backs);
        loupe(&out, "grow-4", &runs, &backs);
    }
    if want("eden") {
        let runs: Vec<(u64, Black)> = seeds
            .iter()
            .map(|&s| (s, Black::Pixels(banded(&eden_body(s), &Tiles::new(s, &blue), Thresholds::Blue, 0.4))))
            .collect();
        sheets(&out, "eden", "Eden growth: the black eats grain by grain from one place, each step a random cost, broad slow and fast regions; a band of 0.4 s of blue-noise grain", &runs, &backs);
        loupe(&out, "eden", &runs, &backs);
    }
    if want("pressure") {
        let runs: Vec<(u64, Black)> = seeds
            .iter()
            .map(|&s| {
                let tiles = Tiles::new(s, &blue);
                let body = pressure_body(s, &tiles, 96.0, 2.0);
                let mut px = vec![0f32; (SCREEN.0 * SCREEN.1) as usize];
                for y in 0..SCREEN.1 {
                    for x in 0..SCREEN.0 {
                        px[(y * SCREEN.0 + x) as usize] = body[((y / GRAIN) * GW + x / GRAIN) as usize];
                    }
                }
                (s, Black::Pixels(px))
            })
            .collect();
        sheets(&out, "pressure", "the neighbour rule: each grain turns black when the black in a zone of about 96 px around it has pushed past its blue-noise threshold", &runs, &backs);
        loupe(&out, "pressure", &runs, &backs);
    }
    for preset in ["one-bit", "blob"] {
        let name = format!("{preset}-today");
        if want(&name) {
            let runs: Vec<(u64, Black)> = seeds.iter().map(|&s| (s, Black::Core(Entry::new(s, &entry_variant(preset).unwrap().params(), SCREEN.0, SCREEN.1)))).collect();
            loupe(&out, &name, &runs, &backs);
        }
    }
    // The circuit: today, then the smallest settings, then the pockets closed.
    let circuits: [(&str, &str, Vec<(&str, f32)>); 4] = [
        ("circuit-today", "the circuit preset as it is", vec![]),
        ("circuit-even", "the circuit with entry_unevenness 0 (no slow regions)", vec![("entry_unevenness", 0.0)]),
        ("circuit-lanes-3", "the circuit with entry_circuit_lane_speed 3 (lanes 3 times faster, not 12)", vec![("entry_circuit_lane_speed", 3.0)]),
        ("circuit-even-lanes-3", "the circuit with both: unevenness 0 and lanes 3 times faster", vec![("entry_unevenness", 0.0), ("entry_circuit_lane_speed", 3.0)]),
    ];
    for (name, words, sets) in &circuits {
        if want(name) {
            let runs: Vec<(u64, Black)> = seeds.iter().map(|&s| (s, Black::Core(Entry::new(s, &circuit_params(sets), SCREEN.0, SCREEN.1)))).collect();
            sheets(&out, name, words, &runs, &backs);
            loupe(&out, name, &runs, &backs);
        }
    }
    if want("circuit-closed") {
        let p = circuit_params(&[]);
        let runs: Vec<(u64, Black)> = seeds
            .iter()
            .map(|&s| (s, Black::Core(Entry::from_spread(close_pockets(Spread::new(s, &p, SCREEN.0, SCREEN.1), 4.0), &p))))
            .collect();
        sheets(&out, "circuit-closed", "the circuit preset, lanes kept; a pocket the black closes in is eaten from its rim at 4 times the normal speed from that moment", &runs, &backs);
        loupe(&out, "circuit-closed", &runs, &backs);
    }
}
