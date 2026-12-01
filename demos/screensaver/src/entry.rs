//! The entry: when each grain square of the display turns, the black growing from one starting place (a point
//! on a side, a corner or inside the screen; more if a person asks), and the one curve of black each grain
//! follows from the desktop to black. Its grain is in device pixels and has nothing to do with the character cells.
//!
//! A grain's shade is a pure function of its arrival time, its spot in a 4 x 4 dither and the clock, through a
//! `Look` that is the same for every grain. Its arrival is itself a pure function of the seed's `Spread`, the
//! settings' `Pace` and the grain's place, so a window can upload the arrival map, or a page can compute every
//! arrival and shade in a shader from a few numbers (and, for the circuit, a coarse map).
//!
//! The organic spread is one shape by construction: a grain's time is its distance from the starting place,
//! divided by a speed that varies with the direction in a few broad lobes, plus broad lumps whose slope is held
//! under the distance's. So the time grows along every ray from the start, and the black at any moment is a
//! star around the start: one piece, without holes. Only the roughness (bumps of a few pixels and each grain's
//! own delay) crumbles its edge, within a band the tests measure.

use crate::curve::{self, Curve, Table};
use crate::params::Params;
use crate::rand::{hash, hash32, noise, noise32, range, unit, unit32};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// Where one starting place of the entry stands.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Place {
    /// A point on a side, at `centre` (0..1 along it).
    Side { side: Side, centre: f32 },
    /// A corner: right or left, bottom or top.
    Corner { right: bool, bottom: bool },
    /// A point inside the screen, at shares `x` and `y` of its width and height.
    Inside { x: f32, y: f32 },
}

/// The most starting places a person can ask for: the seed always draws this many, the settings use the first ones.
pub const STARTS_MAX: usize = 4;

/// One starting place the seed drew.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub place: Place,
    /// Its point in device pixels.
    pub point: [f32; 2],
}

/// How the front moves.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Style {
    /// One shape growing from its starting place in every direction, its outline wobbling in a few broad lobes.
    Organic,
    /// Along horizontal and vertical runs only, square by square, fast along some runs (lanes) that branch and
    /// join, its diagonals drawn as staircases.
    Circuit,
    /// Spreading by proximity: a grain turns black when the black around it pushes it past its own threshold, so
    /// dots appear alone ahead of the edge, crowd closer near it, and holes close by themselves.
    Pressure,
}

/// Where one grain square stands, read from its arrival and the look alone.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Grain {
    /// Before the front: the desktop shows.
    Desktop,
    /// Reached by the front and not black yet.
    Front,
    Black,
}

/// What one grain shows over the desktop: `desktop x (1 - alpha) + grey x alpha`, each 0..255.
/// Opacity is how much of the desktop is hidden; grey is the matter that hides it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Shade {
    pub alpha: u8,
    pub grey: u8,
}

impl Shade {
    pub const CLEAR: Shade = Shade { alpha: 0, grey: 0 };
    pub const BLACK: Shade = Shade { alpha: 255, grey: 0 };
}

/// The ordered dither's thresholds, a 4 x 4 Bayer matrix: neighbouring grains get thresholds far apart, so an
/// opacity between two levels reads as a fine even texture rather than as patches.
const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// The dither threshold of the grain at column `gx`, row `gy`, in (0, 1).
pub fn dither(gx: u32, gy: u32) -> f32 {
    (BAYER[((gy & 3) * 4 + (gx & 3)) as usize] as f32 + 0.5) / 16.0
}

/// The threshold of the grain at column `gx`, row `gy`, in (0, 1): the blue-noise table's when the pattern is
/// spaced, else the 4 x 4 dither's.
pub fn threshold(spaced: bool, gx: u32, gy: u32) -> f32 {
    if spaced { crate::blue::threshold(gx, gy) } else { dither(gx, gy) }
}

/// The uniforms of the shade, one value each for the whole display. A grain's opacity is 0 until the front
/// reaches it, then follows the darkening curve over `darken` seconds to 1. It is shown in `2^bits - 1` steps
/// spread by the dither. Only black at a rising opacity is sure never to lighten a desktop the window cannot
/// read, so a passage grey is an option, nothing more.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// 1..=8.
    pub bits: u32,
    /// Seconds from the front to black, at least 0.05 s so that the division by it stays sound.
    pub darken: f32,
    /// The darkening curve: the opacity at each sixty-fourth of `darken`.
    pub curve: Table,
    /// The grey at half opacity, 0..255.
    pub passage_grey: f32,
}

impl Look {
    pub fn new(p: &Params) -> Look {
        Look {
            bits: p.entry_bits.clamp(1, 8),
            darken: p.entry_darken_seconds.max(0.05),
            curve: Curve::of(p, "entry_darken_curve").table(),
            passage_grey: p.entry_passage_grey.clamp(0.0, 255.0),
        }
    }

    /// The steps between the desktop and black: 1 for one bit, 255 for eight.
    pub fn steps(&self) -> f32 {
        ((1u32 << self.bits) - 1) as f32
    }

    /// The opacity before the dither `since` seconds after the front (`since` < 0 is before it): the curve read
    /// at share `since / darken`, 1 after it.
    pub fn opacity(&self, since: f32) -> f32 {
        if since < 0.0 {
            return 0.0;
        }
        let x = since / self.darken;
        if x >= 1.0 {
            return 1.0;
        }
        curve::read(&self.curve, x)
    }

    /// The shade at opacity `a` for a grain of dither threshold `d`: the opacity in `steps()` levels spread by
    /// the dither (one bit: the desktop or black), and the passage grey, 4 a (1 - a) of it.
    pub fn shade_at(&self, a: f32, d: f32) -> Shade {
        let n = self.steps();
        let a = ((a.clamp(0.0, 1.0) * n + d).floor() / n).min(1.0);
        let grey = self.passage_grey * 4.0 * a * (1.0 - a);
        Shade { alpha: (a * 255.0).round() as u8, grey: grey.round() as u8 }
    }

    /// The shade `since` seconds after the front reached a grain of dither threshold `d`: the whole formula a
    /// shader holds.
    pub fn shade(&self, since: f32, d: f32) -> Shade {
        self.shade_at(self.opacity(since), d)
    }
}

/// What a seed fixes of the entry on one display before its settings: the style, the starting places, the
/// outline's lobes and lumps, the hash seeds of the roughness, and for the circuit its coarse map. A grain's
/// arrival is `arrival`, a pure function of this, a `Pace` and the grain's place.
#[derive(Clone, Debug, PartialEq)]
pub struct Spread {
    pub style: Style,
    /// Always `STARTS_MAX` places; the settings use the first `entry_starts`.
    pub starts: Vec<Start>,
    /// The display's size in device pixels.
    pub width: u32,
    pub height: u32,
    /// Organic: the outline's lobes, k = 1 to 4 times round, each as (amplitude x cos phase, amplitude x sin
    /// phase), the amplitudes summing to 1: the speed in direction theta is `1 + wobble x sum of a_k cos(k theta +
    /// phase_k)`.
    pub lobes: [[f32; 2]; 4],
    /// Organic: the hash seed of the broad lumps.
    pub lump_seed: u32,
    /// Circuit: coarse squares across and down, and their side in device pixels (0 for the organic spread).
    pub cols: u32,
    pub rows: u32,
    pub px: u32,
    /// Circuit: when the front reaches each coarse square, row-major, 0 for the first and 65535 for the last: a
    /// share of the spread's way, kept in 16 bits so that a page can hold the very same values. Empty for the
    /// organic spread, whose way a shader computes.
    pub map: Vec<u16>,
    pub detail_px: f32,
    /// The two delays at a roughness of 1.
    pub detail_seconds: f32,
    pub speckle_seconds: f32,
    /// The hash seeds of the bumps and of the per-grain delays, 32-bit so that a shader can compute them.
    pub detail_seed: u32,
    pub speckle_seed: u32,
    /// Pressure: when the pressure reaches the end of the band of grain in each coarse square (`map` is where it
    /// starts), as a share of the longest, 16 bits as `map`. Empty for the other styles.
    pub band: Vec<u16>,
    /// Pressure: for each sixty-fourth of the grain thresholds (the share of black), how far across the band the
    /// mean square has gone, 0 to 1. `[0.0; 65]` for the other styles.
    pub profile: Table,
}

/// Shortest times from the sources (index, start time) over a grid of `w` columns, `step(from, to)` the time
/// from a square to one of its 4 straight neighbours. Dijkstra rather than a plain distance: an uneven speed
/// makes the front creep around slow pockets and run ahead along fast lanes. Times are never negative, so their
/// bits order like the numbers; (time, index) gives a total order and a deterministic result.
fn shortest(w: usize, h: usize, sources: &[(usize, f32)], step: impl Fn(usize, usize) -> f32) -> Vec<f32> {
    let mut raw = vec![f32::INFINITY; w * h];
    let mut heap = BinaryHeap::new();
    for &(s, t) in sources {
        if t < raw[s] {
            raw[s] = t;
            heap.push(Reverse((t.to_bits(), s)));
        }
    }
    while let Some(Reverse((bits, i))) = heap.pop() {
        let t = f32::from_bits(bits);
        if t > raw[i] {
            continue;
        }
        let (c, r) = (i % w, i / w);
        let mut near = [None; 4];
        if c > 0 {
            near[0] = Some(i - 1);
        }
        if c + 1 < w {
            near[1] = Some(i + 1);
        }
        if r > 0 {
            near[2] = Some(i - w);
        }
        if r + 1 < h {
            near[3] = Some(i + w);
        }
        for n in near.into_iter().flatten() {
            let nt = t + step(i, n);
            if nt < raw[n] {
                raw[n] = nt;
                heap.push(Reverse((nt.to_bits(), n)));
            }
        }
    }
    raw
}

/// The 3 x 3 coarse squares around the square that holds a starting point, on a grid of `w` x `h` squares of `px`.
fn squares(point: [f32; 2], px: u32, w: usize, h: usize) -> Vec<usize> {
    let c = ((point[0] / px as f32) as usize).min(w - 1);
    let r = ((point[1] / px as f32) as usize).min(h - 1);
    let mut v = Vec::new();
    for rr in r.saturating_sub(1)..=(r + 1).min(h - 1) {
        for cc in c.saturating_sub(1)..=(c + 1).min(w - 1) {
            v.push(rr * w + cc);
        }
    }
    v
}

const SIDES: [Side; 4] = [Side::Top, Side::Bottom, Side::Left, Side::Right];

impl Spread {
    pub fn new(seed: u64, p: &Params, width: u32, height: u32) -> Spread {
        let style = if p.entry_style >= 1.5 {
            Style::Pressure
        } else if p.entry_style >= 0.5 {
            Style::Circuit
        } else {
            Style::Organic
        };
        let (fw, fh) = (width as f32, height as f32);

        // Where each start stands. Each draw has its own hash key, so adding a draw later changes none of the
        // others; the first start on a side keeps the keys of the first rounds.
        let inside = p.entry_start_inside.clamp(0.0, 1.0);
        let corner = p.entry_start_corner.clamp(0.0, 1.0 - inside);
        let starts: Vec<Start> = (0..STARTS_MAX as u64)
            .map(|k| {
                let u = unit(hash(seed, 0x1000 + k));
                let place = if u < inside {
                    Place::Inside { x: range(hash(seed, 0x1100 + k), 0.15, 0.85), y: range(hash(seed, 0x1200 + k), 0.15, 0.85) }
                } else if u < inside + corner {
                    let c = hash(seed, 0x1300 + k);
                    Place::Corner { right: c & 1 == 1, bottom: c & 2 == 2 }
                } else if k == 0 {
                    Place::Side { side: SIDES[(hash(seed, 0xE0) % 4) as usize], centre: range(hash(seed, 0xE1), 0.15, 0.85) }
                } else {
                    Place::Side { side: SIDES[(hash(seed, 0xF00 + k) % 4) as usize], centre: range(hash(seed, 0xF20 + k), 0.15, 0.85) }
                };
                let point = match place {
                    Place::Side { side: Side::Top, centre } => [centre * fw, 0.0],
                    Place::Side { side: Side::Bottom, centre } => [centre * fw, fh],
                    Place::Side { side: Side::Left, centre } => [0.0, centre * fh],
                    Place::Side { side: Side::Right, centre } => [fw, centre * fh],
                    Place::Corner { right, bottom } => [if right { fw } else { 0.0 }, if bottom { fh } else { 0.0 }],
                    Place::Inside { x, y } => [x * fw, y * fh],
                };
                Start { place, point }
            })
            .collect();

        // The lobes: amplitudes falling as 1/k so that the broad ones lead, summing to 1.
        let amps: Vec<f32> = (1..=4u64).map(|k| (0.25 + unit(hash(seed, 0x1400 + k))) / k as f32).collect();
        let total: f32 = amps.iter().sum();
        let mut lobes = [[0.0f32; 2]; 4];
        for (k, l) in lobes.iter_mut().enumerate() {
            let phase = unit(hash(seed, 0x1500 + k as u64)) * std::f32::consts::TAU;
            let a = amps[k] / total;
            *l = [a * phase.cos(), a * phase.sin()];
        }

        let (mut band, mut profile) = (Vec::new(), [0.0f32; 65]);
        let (cols, rows, px, map) = match style {
            Style::Organic => (0, 0, 0, Vec::new()),
            Style::Circuit => circuit(seed, p, &starts, width, height),
            Style::Pressure => {
                let (cols, rows, px, map, b, pr) = pressure(seed, p, &starts, width, height);
                (band, profile) = (b, pr);
                (cols, rows, px, map)
            }
        };
        Spread {
            style,
            starts,
            width,
            height,
            lobes,
            lump_seed: hash(seed, 0x1600) as u32,
            cols,
            rows,
            px,
            map,
            detail_px: p.entry_detail_px.max(1.0),
            detail_seconds: p.entry_detail_seconds.max(0.0),
            speckle_seconds: p.entry_speckle_seconds.max(0.0),
            detail_seed: hash(seed, 0xE4) as u32,
            speckle_seed: hash(seed, 0xE3) as u32,
            band,
            profile,
        }
    }

    /// The organic way to the point (`x`, `y`), in device pixels of distance, before the pace's scale: the
    /// shortest over the open starts of their opening plus the distance over the direction's speed, plus the
    /// lumps, never under 0. Written step by step in the order a shader follows, so that both round alike.
    pub fn organic_way(&self, pace: &Pace, x: f32, y: f32) -> f32 {
        let mut best = f32::INFINITY;
        for k in 0..pace.starts as usize {
            let (dx, dy) = (x - self.starts[k].point[0], y - self.starts[k].point[1]);
            let r = (dx * dx + dy * dy).sqrt();
            let mut w = 0.0f32;
            if r > 0.0 {
                // cos(j theta + phase) from the powers of the direction as a complex number: no trigonometry, so
                // that a page in JavaScript and a shader compute the same.
                let (cx, cy) = (dx / r, dy / r);
                let (mut zx, mut zy) = (cx, cy);
                for l in &self.lobes {
                    w += zx * l[0] - zy * l[1];
                    let nx = zx * cx - zy * cy;
                    zy = zx * cy + zy * cx;
                    zx = nx;
                }
            }
            best = best.min(pace.open[k] + r / (1.0 + pace.wobble * w));
        }
        (best + pace.lump * (noise32(self.lump_seed, x / pace.lump_px, y / pace.lump_px) - pace.lump_zero)).max(0.0)
    }

    /// The arrival of the grain at column `gx`, row `gy`: its share of the spread's way (the organic way over its
    /// longest, or the circuit's coarse map square by square), turned into a share of the spread's time by the
    /// spread curve, plus the bumps (organic only) and the grain's own delay. Written step by step in the order a
    /// shader follows, so that both round alike.
    pub fn arrival(&self, pace: &Pace, gx: u32, gy: u32) -> f32 {
        let half = pace.grain as f32 / 2.0;
        let (x, y) = ((gx * pace.grain) as f32 + half, (gy * pace.grain) as f32 + half);
        let c = match self.style {
            Style::Organic => self.organic_way(pace, x, y) / pace.longest,
            Style::Pressure => {
                let b = threshold(pace.spaced, gx, gy);
                let (px, cols, rows) = (self.px as f32, self.cols, self.rows);
                let fx = (x / px - 0.5).clamp(0.0, cols as f32 - 1.0);
                let fy = (y / px - 0.5).clamp(0.0, rows as f32 - 1.0);
                let (x0, y0) = (fx as u32, fy as u32);
                let (x1, y1) = ((x0 + 1).min(cols - 1), (y0 + 1).min(rows - 1));
                let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
                let at = |v: &[u16], cx: u32, cy: u32| v[(cy * cols + cx) as usize] as f32 / 65535.0;
                let bilinear = |v: &[u16]| {
                    let top = at(v, x0, y0) * (1.0 - tx) + at(v, x1, y0) * tx;
                    let bot = at(v, x0, y1) * (1.0 - tx) + at(v, x1, y1) * tx;
                    top * (1.0 - ty) + bot * ty
                };
                let (start, end) = (bilinear(&self.map), bilinear(&self.band));
                start + (end - start) * curve::read(&self.profile, b)
            }
            Style::Circuit => {
                let (c, r) = (((x / self.px as f32) as u32).min(self.cols - 1), ((y / self.px as f32) as u32).min(self.rows - 1));
                let map = if pace.fill_map.is_empty() { &self.map } else { &pace.fill_map };
                map[(r * self.cols + c) as usize] as f32 / 65535.0
            }
        };
        let c = curve::read(&pace.spread, c);
        let detail = match self.style {
            Style::Organic => noise32(self.detail_seed, x / self.detail_px, y / self.detail_px),
            Style::Circuit | Style::Pressure => 0.0,
        };
        let speckle = unit32(hash32(self.speckle_seed, gx, gy));
        let r = pace.roughness;
        let span = (pace.seconds - r * (self.detail_seconds + self.speckle_seconds)).max(0.5 * pace.seconds);
        let t = c * span + r * (detail * self.detail_seconds + speckle * self.speckle_seconds);
        t.min(pace.seconds)
    }
}

/// The circuit's coarse map: Dijkstra over squares of `entry_circuit_px`, along rows and columns, from the 3 x 3
/// squares around each open start, each later start opening `entry_start_gap` of the first's time after the one
/// before. Its starting places' count is part of its spread.
fn circuit(seed: u64, p: &Params, starts: &[Start], width: u32, height: u32) -> (u32, u32, u32, Vec<u16>) {
    let cpx = p.entry_circuit_px.max(1);
    let (w, h) = (width.div_ceil(cpx).max(1) as usize, height.div_ceil(cpx).max(1) as usize);
    let patch = p.entry_patch_px.max(1.0);
    let speed_seed = hash(seed, 0xE2);
    let speed: Vec<f32> = (0..w * h)
        .map(|i| {
            let (x, y) = (((i % w) as f32 + 0.5) * cpx as f32, ((i / w) as f32 + 0.5) * cpx as f32);
            (p.entry_unevenness * (2.0 * noise(speed_seed, x / patch, y / patch) - 1.0)).exp()
        })
        .collect();
    // The lanes: each row and each column cut into runs of a drawn length, some of them fast.
    let lanes = |across: bool| -> Vec<f32> {
        let (lines, len) = if across { (h, w) } else { (w, h) };
        let mut fast = vec![1.0f32; w * h];
        let (lo, hi) = (p.entry_circuit_run_min.min(p.entry_circuit_run_max), p.entry_circuit_run_max.max(p.entry_circuit_run_min));
        let key = if across { 0xC1 } else { 0xC2 };
        for line in 0..lines {
            let (mut k, mut run) = (0usize, 0u64);
            while k < len {
                let hr = hash(hash(seed, key), (line as u64) << 32 | run);
                let n = lo as usize + (hr % (hi - lo + 1) as u64) as usize;
                let lane = unit(hash(hr, 1)) < p.entry_circuit_lanes;
                for j in k..(k + n).min(len) {
                    let i = if across { line * w + j } else { j * w + line };
                    fast[i] = if lane { p.entry_circuit_lane_speed.max(1.0) } else { 1.0 };
                }
                k += n;
                run += 1;
            }
        }
        fast
    };
    let (along_rows, along_cols) = (lanes(true), lanes(false));
    let step = |i: usize, n: usize| {
        // A move along a row is fast only between two squares of one fast run of that row; the same down a column.
        let lane = if i / w == n / w { &along_rows } else { &along_cols };
        1.0 / ((speed[i] + speed[n]) / 2.0 * lane[i].min(lane[n]))
    };
    let count = (p.entry_starts as usize).clamp(1, STARTS_MAX);
    let mut sources: Vec<(usize, f32)> = squares(starts[0].point, cpx, w, h).into_iter().map(|s| (s, 0.0)).collect();
    let mut raw = shortest(w, h, &sources, step);
    if count > 1 {
        // The later starts open at shares of the time the first alone takes, so the first is solved alone once.
        let alone = raw.iter().cloned().fold(0.0f32, f32::max);
        let gap = p.entry_start_gap.clamp(0.0, 1.0);
        for (k, st) in starts.iter().enumerate().take(count).skip(1) {
            sources.extend(squares(st.point, cpx, w, h).into_iter().map(|s| (s, k as f32 * gap * alone)));
        }
        raw = shortest(w, h, &sources, step);
    }
    let raw_max = raw.iter().cloned().fold(0.0f32, f32::max).max(f32::MIN_POSITIVE);
    (w as u32, h as u32, cpx, raw.iter().map(|&t| (t / raw_max * 65535.0).round() as u16).collect())
}

/// What a square holds when the pressure is full: the share of black it asks for is 1 - e^-12.
const P_FULL: f32 = 12.0;

/// Three passes of a box blur of radius `r` over the `w` x `h` field `f` (close to a Gaussian), only inside the
/// box `x0..=x1`, `y0..=y1`. Outside it `f` and `tmp` are 0, and stay 0 under the blur as long as the box reaches
/// three radii past what is not 0: the result is that of blurring the whole field, each line summed in the same
/// order. A window is clipped at the field's edge and divided by the squares it holds.
fn blur(f: &mut [f32], tmp: &mut [f32], w: usize, h: usize, r: usize, (x0, x1, y0, y1): (usize, usize, usize, usize)) {
    for _ in 0..3 {
        for y in y0..=y1 {
            let row = &f[y * w..(y + 1) * w];
            let mut acc = 0f32;
            for v in &row[x0.saturating_sub(r)..=(x0 + r).min(w - 1)] {
                acc += v;
            }
            for x in x0..=x1 {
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
        for x in x0..=x1 {
            let mut acc = 0f32;
            for y in y0.saturating_sub(r)..=(y0 + r).min(h - 1) {
                acc += tmp[y * w + x];
            }
            for y in y0..=y1 {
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

/// A share of black under one in ten thousand pushes nothing: the blur's running sums leave float residue (about
/// 1e-7) far from the black, which would otherwise raise the pressure there and start the band everywhere.
const D_FLOOR: f32 = 1e-4;

/// The pressure spread's coarse fields, a mean field on squares of `entry_coarse_px`: each square holds a
/// pressure that rises with the share of black in a zone of about `entry_pressure_zone_px` around it (raised to
/// `entry_pressure_sharpness`) and falls with the ground's slowness; a grain of threshold `b` turns black when
/// its square's pressure reaches `-ln(1 - b)`. The pressure starts full at the first starting place only.
///
/// Returns the squares across and down, their side, `map` (when the pressure first reaches the lowest threshold a grain
/// can hold in each: the band of grain starts) and `band` (when it reaches the level of the last threshold: solid black), both as shares
/// of the longest `band` in 16 bits, and `profile`, the mean share of the way across the band at which each
/// sixty-fourth of the thresholds is reached. A square the pressure has not filled after 20000 steps reads the
/// last step for the levels it did not reach.
fn pressure(seed: u64, p: &Params, starts: &[Start], width: u32, height: u32) -> (u32, u32, u32, Vec<u16>, Vec<u16>, Table) {
    const LEVELS: usize = 65;
    let b = p.entry_coarse_px.max(4);
    let (w, h) = (width.div_ceil(b).max(1) as usize, height.div_ceil(b).max(1) as usize);
    let n = w * h;
    let patch = p.entry_patch_px.max(1.0);
    let speed_seed = hash(seed, 0xE5);
    let slow: Vec<f32> = (0..n)
        .map(|i| {
            let (x, y) = (((i % w) as f32 + 0.5) * b as f32, ((i / w) as f32 + 0.5) * b as f32);
            (p.entry_unevenness * (2.0 * noise(speed_seed, x / patch, y / patch) - 1.0)).exp()
        })
        .collect();
    let sharp = p.entry_pressure_sharpness.max(0.5);
    let r = (p.entry_pressure_zone_px / b as f32 / 2.0).round().max(1.0) as usize;
    // The pressure at which each level of the threshold is reached: level k is the share k / 64 of black, the
    // last one a little short of 1.
    // Level 0 is the lowest threshold a grain can hold (half a rank of 4096), not 0, so that no residue starts a band.
    let theta: Vec<f32> = (0..LEVELS)
        .map(|k| match k {
            0 => -(1.0 - 0.5 / 4096.0f32).ln(),
            64 => -(1.0 / 8192.0f32).ln(),
            _ => -(1.0 - k as f32 / 64.0).ln(),
        })
        .collect();

    let mut pr = vec![0.0f32; n];
    let mut times = vec![f32::NAN; n * LEVELS];
    let mut next = vec![0u8; n];
    let (mut c0, mut c1, mut r0, mut r1) = (w, 0usize, h, 0usize);
    let mut full = 0usize;
    for i in squares(starts[0].point, b, w, h) {
        pr[i] = P_FULL;
        times[i * LEVELS..(i + 1) * LEVELS].fill(0.0);
        next[i] = LEVELS as u8;
        (c0, c1, r0, r1) = (c0.min(i % w), c1.max(i % w), r0.min(i / w), r1.max(i / w));
        full += 1;
    }
    let mut d = vec![0.0f32; n];
    let mut tmp = vec![0.0f32; n];
    let mut last = 0usize;
    for step in 1..=20_000usize {
        if full == n {
            break;
        }
        last = step;
        // The box of squares the black can reach this step, and no more: `d` is 0 outside it.
        let g = 3 * r + 1;
        let bx = (c0.saturating_sub(g), (c1 + g).min(w - 1), r0.saturating_sub(g), (r1 + g).min(h - 1));
        for y in bx.2..=bx.3 {
            for x in bx.0..=bx.1 {
                let i = y * w + x;
                d[i] = if pr[i] > 0.0 { 1.0 - (-pr[i]).exp() } else { 0.0 };
            }
        }
        blur(&mut d, &mut tmp, w, h, r, bx);
        for y in bx.2..=bx.3 {
            for v in &mut d[y * w + bx.0..=y * w + bx.1] {
                if *v < D_FLOOR {
                    *v = 0.0;
                }
            }
        }
        let (mut nc0, mut nc1, mut nr0, mut nr1) = (c0, c1, r0, r1);
        for y in bx.2..=bx.3 {
            for x in bx.0..=bx.1 {
                let i = y * w + x;
                let before = pr[i];
                if before >= P_FULL {
                    continue;
                }
                let after = (before + 0.5 * d[i].powf(sharp) / slow[i]).min(P_FULL);
                if after <= before {
                    continue;
                }
                pr[i] = after;
                if before == 0.0 {
                    (nc0, nc1, nr0, nr1) = (nc0.min(x), nc1.max(x), nr0.min(y), nr1.max(y));
                }
                while (next[i] as usize) < LEVELS {
                    let k = next[i] as usize;
                    // Every level, the 0th included, is the step the pressure passes its theta.
                    if after < theta[k] {
                        break;
                    }
                    let f = ((theta[k] - before) / (after - before)).clamp(0.0, 1.0);
                    times[i * LEVELS + k] = (step - 1) as f32 + f;
                    next[i] += 1;
                }
                if after >= P_FULL {
                    full += 1;
                }
            }
        }
        (c0, c1, r0, r1) = (nc0, nc1, nr0, nr1);
    }
    for i in 0..n {
        for k in next[i] as usize..LEVELS {
            times[i * LEVELS + k] = last as f32;
        }
    }

    let (t0, t64) = (|i: usize| times[i * LEVELS], |i: usize| times[i * LEVELS + LEVELS - 1]);
    let longest = (0..n).map(t64).fold(0.0f32, f32::max).max(f32::MIN_POSITIVE);
    let share = |v: f32| (v / longest * 65535.0).round() as u16;
    let map: Vec<u16> = (0..n).map(|i| share(t0(i))).collect();
    let band: Vec<u16> = (0..n).map(|i| share(t64(i))).collect();
    let mut profile = [0.0f32; LEVELS];
    let mut count = 0usize;
    for i in (0..n).filter(|&i| t64(i) > t0(i)) {
        count += 1;
        for (k, v) in profile.iter_mut().enumerate() {
            *v += (times[i * LEVELS + k] - t0(i)) / (t64(i) - t0(i));
        }
    }
    for (k, v) in profile.iter_mut().enumerate() {
        *v = if count > 0 { *v / count as f32 } else { k as f32 / 64.0 };
    }
    profile[0] = 0.0;
    for k in 1..LEVELS {
        profile[k] = profile[k].max(profile[k - 1]);
    }
    profile[LEVELS - 1] = 1.0;
    (w as u32, h as u32, b, map, band, profile)
}

/// The circuit's map with its pockets eaten from their rim, in integers so that a page in JavaScript gets the same
/// values. A pocket is a square the black has closed in: every way from it to the outer ring of the grid crosses
/// a square that turns later than it does. `close[i]` is the widest way from `i` to the ring (the largest, over
/// the 4-connected paths, of the smallest map value along the path); a square is in a pocket when `close < map`.
/// A pocket square then turns at its closing at the earliest and one `step` (the front's pace over `fill`) after a
/// neighbour at the earliest, so the black stays one piece and the pocket is eaten from its rim.
fn fill_pockets(map: &[u16], cols: usize, rows: usize, fill: f32) -> Vec<u16> {
    let n = cols * rows;
    let near = |i: usize| {
        let (c, r) = (i % cols, i / cols);
        [
            (c > 0).then(|| i - 1),
            (c + 1 < cols).then(|| i + 1),
            (r > 0).then(|| i - cols),
            (r + 1 < rows).then(|| i + cols),
        ]
    };
    let mut close = vec![0u16; n];
    let mut heap = BinaryHeap::new();
    for i in 0..n {
        let (c, r) = (i % cols, i / cols);
        if c == 0 || r == 0 || c + 1 == cols || r + 1 == rows {
            close[i] = map[i];
            heap.push((map[i], i));
        }
    }
    while let Some((v, i)) = heap.pop() {
        if v < close[i] {
            continue;
        }
        for j in near(i).into_iter().flatten() {
            let nv = v.min(map[j]);
            if nv > close[j] {
                close[j] = nv;
                heap.push((nv, j));
            }
        }
    }
    let pocket: Vec<bool> = (0..n).map(|i| close[i] < map[i]).collect();
    let step = (65535.0f32 / (cols + rows) as f32 / fill).round().max(1.0) as u32;
    let mut out: Vec<u32> = map.iter().map(|&v| v as u32).collect();
    let mut heap: BinaryHeap<Reverse<(u32, usize)>> = (0..n).map(|i| Reverse((out[i], i))).collect();
    while let Some(Reverse((ti, i))) = heap.pop() {
        if ti > out[i] {
            continue;
        }
        for j in near(i).into_iter().flatten() {
            if !pocket[j] {
                continue;
            }
            let nt = (ti + step).max(close[j] as u32);
            if nt < out[j] {
                out[j] = nt;
                heap.push(Reverse((nt, j)));
            }
        }
    }
    out.into_iter().map(|v| v.min(65535) as u16).collect()
}

/// How one seed's spread is played at the settings: the grain size, the roughness, the spread's time and curve,
/// and for the organic spread the open starts, their openings, the outline's wobble and lumps, and the longest
/// way, by which every way is divided.
#[derive(Clone, Debug, PartialEq)]
pub struct Pace {
    /// Device pixels, 1..=4.
    pub grain: u32,
    /// 0..=2.
    pub roughness: f32,
    pub seconds: f32,
    /// The spread curve inverted: the share of the spread's time at each sixty-fourth of its way.
    pub spread: Table,
    /// Open starts, 1..=`STARTS_MAX`.
    pub starts: u32,
    /// Organic: when each start opens, in pixels of way.
    pub open: [f32; STARTS_MAX],
    /// Organic: 0.4 x the wobble, the most the speed departs from 1 with the direction.
    pub wobble: f32,
    /// Organic: the lumps' size in device pixels, and their height in pixels of way.
    pub lump_px: f32,
    pub lump: f32,
    /// Organic: the lumps' value at the first start, taken off so that the way is 0 there.
    pub lump_zero: f32,
    /// Organic: the longest way on the display's border, where the way is longest since it grows along every
    /// ray from a start; 1 for the circuit.
    pub longest: f32,
    /// Circuit: the map with its pockets eaten from their rim (`fill_pockets`), solved at the settings so that a
    /// viewer moving the fill needs no new spread; empty unless the style is the circuit and `entry_circuit_fill`
    /// is above 0, and then `Spread::arrival` reads it instead of `Spread::map`.
    pub fill_map: Vec<u16>,
    /// The grain pattern is spaced points (blue noise), not the dither's grid.
    pub spaced: bool,
}

/// The longest organic way over the display's border, sampled every 8 device pixels and at the far corner: the
/// same points in a page.
fn longest_way(s: &Spread, pace: &Pace) -> f32 {
    let (w, h) = (s.width, s.height);
    let mut m = s.organic_way(pace, w as f32, h as f32);
    for x in (0..w).step_by(8) {
        m = m.max(s.organic_way(pace, x as f32, 0.0)).max(s.organic_way(pace, x as f32, h as f32));
    }
    for y in (0..h).step_by(8) {
        m = m.max(s.organic_way(pace, 0.0, y as f32)).max(s.organic_way(pace, w as f32, y as f32));
    }
    m.max(1.0)
}

impl Pace {
    pub fn new(p: &Params, s: &Spread) -> Pace {
        let wobble = p.entry_wobble.clamp(0.0, 1.0);
        let lump_px = p.entry_lump_px.max(16.0);
        let first = s.starts[0].point;
        let mut pace = Pace {
            grain: p.entry_grain_px.clamp(1, 4),
            roughness: p.entry_roughness.clamp(0.0, 2.0),
            seconds: p.entry_seconds.max(0.1),
            spread: Curve::of(p, "entry_spread_curve").inverse_table(),
            starts: p.entry_starts.clamp(1, STARTS_MAX as u32),
            open: [0.0; STARTS_MAX],
            wobble: 0.4 * wobble,
            lump_px,
            // A quarter of the lumps' size at most: their slope then stays under 0.25 x 1.5 x sqrt 2 = 0.53 of the
            // distance's at a wobble of 1, whose own slope is at least 1 / 1.4 = 0.71, so the way grows along every ray.
            lump: 0.25 * wobble * lump_px,
            lump_zero: noise32(s.lump_seed, first[0] / lump_px, first[1] / lump_px),
            longest: 1.0,
            spaced: p.entry_pattern >= 0.5,
            fill_map: Vec::new(),
        };
        if s.style == Style::Circuit && p.entry_circuit_fill > 0.0 {
            pace.fill_map = fill_pockets(&s.map, s.cols as usize, s.rows as usize, p.entry_circuit_fill);
        }
        if s.style == Style::Organic {
            if pace.starts > 1 {
                let all = pace.starts;
                pace.starts = 1;
                let alone = longest_way(s, &pace);
                let gap = p.entry_start_gap.clamp(0.0, 1.0);
                for k in 1..all as usize {
                    pace.open[k] = k as f32 * gap * alone;
                }
                pace.starts = all;
            }
            pace.longest = longest_way(s, &pace);
        }
        pace
    }
}

pub struct Entry {
    pub spread: Spread,
    pub pace: Pace,
    pub look: Look,
    /// Device pixels, already clamped to 1..=4.
    pub grain: u32,
    /// Grain squares across: width.div_ceil(grain).
    pub cols: u32,
    /// Grain squares down: height.div_ceil(grain).
    pub rows: u32,
    /// Seconds, per grain square, row-major.
    arrival: Vec<f32>,
    end: f32,
}

impl Entry {
    pub fn new(seed: u64, p: &Params, width: u32, height: u32) -> Entry {
        Entry::from_spread(Spread::new(seed, p, width, height), p)
    }

    /// The entry of an already solved spread, at the settings of `p`: what changes when a person moves a setting,
    /// without solving the spread again (for the circuit, its starting places' count is part of the spread).
    pub fn from_spread(spread: Spread, p: &Params) -> Entry {
        let mut look = Look::new(p);
        let pace = Pace::new(p, &spread);
        let grain = pace.grain;
        let (cols, rows) = (spread.width.div_ceil(grain), spread.height.div_ceil(grain));
        let mut arrival = Vec::with_capacity(cols as usize * rows as usize);
        for gy in 0..rows {
            for gx in 0..cols {
                arrival.push(spread.arrival(&pace, gx, gy));
            }
        }
        if pace.spaced {
            // With one bit and a dither threshold `d`, a grain turns black when the darkening reaches `1 - d`; the
            // inverse curve gives that moment, which is folded into the arrival with the blue-noise threshold in
            // place of `d`. The shader is then a step from clear to black at the arrival.
            let inverse = Curve::of(p, "entry_darken_curve").inverse_table();
            for gy in 0..rows {
                for gx in 0..cols {
                    let b = crate::blue::threshold(gx, gy);
                    let i = (gy * cols + gx) as usize;
                    arrival[i] = arrival[i] + look.darken * curve::read(&inverse, 1.0 - b);
                }
            }
            // Its darkening is already in the arrival: the step lasts the shortest darkening a look allows, so that
            // the end and a grain's front state are not held back by the darkening a second time.
            look = Look { bits: 1, darken: 0.05, curve: [1.0; 65], passage_grey: look.passage_grey };
        }
        // A millisecond more, so that rounding never leaves a grain short of black at the end.
        let end = arrival.iter().cloned().fold(0.0f32, f32::max) + look.darken + 1e-3;
        Entry { spread, pace, look, grain, cols, rows, arrival, end }
    }

    /// Seconds after the start at which the front reaches each grain square, row-major: what a window receives.
    pub fn arrivals(&self) -> &[f32] {
        &self.arrival
    }

    /// When every grain is black: the scene starts here.
    pub fn end(&self) -> f64 {
        self.end as f64
    }

    /// Where grain square `i` stands at time `t`: Desktop before the front, Front while it darkens, then Black.
    pub fn state(&self, t: f64, i: usize) -> Grain {
        let since = t - self.arrival[i] as f64;
        if since < 0.0 {
            Grain::Desktop
        } else if since < self.look.darken as f64 {
            Grain::Front
        } else {
            Grain::Black
        }
    }

    /// What grain square `i` shows at time `t`.
    pub fn shade(&self, t: f64, i: usize) -> Shade {
        let (gx, gy) = ((i % self.cols as usize) as u32, (i / self.cols as usize) as u32);
        self.look.shade((t - self.arrival[i] as f64) as f32, threshold(self.pace.spaced, gx, gy))
    }

    /// `shade` for every square into `out` (resized to cols*rows): the cost a CPU window would pay per frame.
    pub fn paint(&self, t: f64, out: &mut Vec<Shade>) {
        out.clear();
        out.extend((0..self.arrival.len()).map(|i| self.shade(t, i)));
    }
}
