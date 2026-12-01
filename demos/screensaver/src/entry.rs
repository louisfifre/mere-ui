//! The entry: when each grain square of the display turns, spreading from one or more lines on the sides of
//! the screen, and the one curve of black each grain follows from the desktop to black. Its grain is in device
//! pixels and has nothing to do with the character cells.
//!
//! A grain's shade is a pure function of its arrival time, its spot in a 4 x 4 dither and the clock, through a
//! `Look` that is the same for every grain. Its arrival is itself a pure function of the seed's `Spread` (a coarse
//! map of a few tens of thousands of values) and the grain's place, so a window can upload either the arrival map
//! or only the coarse map, and a shader computes every shade from it and the time.

use crate::params::Params;
use crate::rand::{hash, hash32, noise, noise32, range, unit32};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// Where one grain square stands, read from its arrival and the curve's length alone.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Grain {
    /// Not reached yet: the desktop shows.
    Desktop,
    /// Reached and still on its curve, not black yet.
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

/// The uniforms of the shade: one value each for the whole display, fixed by the settings, the same for every
/// seed. Each grain follows one curve of black from 0 (the desktop itself) at its arrival to 1, shown in
/// `2^bits - 1` steps spread by the dither. Only black at a rising opacity is sure never to lighten a desktop the
/// window cannot read, so a passage grey is an option, nothing more.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// 1..=8.
    pub bits: u32,
    /// The curve's length, at least 0.05 s so that the division by it stays sound.
    pub seconds: f32,
    /// 1..=8: under 1 the curve would leave the desktop with an infinite slope, a step.
    pub bend: f32,
    /// The grey at half opacity, 0..255.
    pub passage_grey: f32,
}

impl Look {
    pub fn new(p: &Params) -> Look {
        Look {
            bits: p.entry_bits.clamp(1, 8),
            seconds: p.entry_curve_seconds.max(0.05),
            bend: p.entry_bend.clamp(1.0, 8.0),
            passage_grey: p.entry_passage_grey.clamp(0.0, 255.0),
        }
    }

    /// The steps between the desktop and black: 1 for one bit, 255 for eight.
    pub fn steps(&self) -> f32 {
        ((1u32 << self.bits) - 1) as f32
    }

    /// The opacity before the dither `since` seconds after the grain's arrival: 0 before it, then
    /// 1 - (1 - x^bend)^2 at share x of the curve gone, 1 after it. Its slope is 0 at both ends and has no
    /// break between them: one movement, faint for a while, then faster, then softly into black.
    pub fn opacity(&self, since: f32) -> f32 {
        if since <= 0.0 {
            return 0.0;
        }
        let x = since / self.seconds;
        if x >= 1.0 {
            return 1.0;
        }
        let u = 1.0 - x.powf(self.bend);
        1.0 - u * u
    }

    /// The shade at opacity `a` for a grain of dither threshold `d`: the opacity in `steps()` levels spread by
    /// the dither (one bit: the desktop or black), and the passage grey, 4 a (1 - a) of it.
    pub fn shade_at(&self, a: f32, d: f32) -> Shade {
        let n = self.steps();
        let a = ((a.clamp(0.0, 1.0) * n + d).floor() / n).min(1.0);
        let grey = self.passage_grey * 4.0 * a * (1.0 - a);
        Shade { alpha: (a * 255.0).round() as u8, grey: grey.round() as u8 }
    }

    /// The shade `since` seconds after the arrival of a grain of dither threshold `d` (`since` < 0 is before):
    /// the whole formula a shader would hold.
    pub fn shade(&self, since: f32, d: f32) -> Shade {
        self.shade_at(self.opacity(since), d)
    }
}

/// The values this seed drew from the parameters' ranges, for a preview to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// Time from the first grain reached to the last.
    pub seconds: f32,
    /// Starting places, the first included.
    pub starts: u32,
    pub start_share: f32,
    pub unevenness: f32,
    pub patch_px: f32,
}

/// What a seed fixes of the entry on one display, before the grain size and the roughness are chosen: the
/// side, the drawn values, and the coarse map of when the front reaches each coarse square. A grain's arrival
/// is `arrival`, a pure function of this, the grain size, the roughness and the grain's place.
#[derive(Clone, Debug, PartialEq)]
pub struct Spread {
    /// The side of the first starting place.
    pub side: Side,
    pub drawn: Drawn,
    /// Coarse squares across and down, and their side in device pixels.
    pub cols: u32,
    pub rows: u32,
    pub px: u32,
    /// When the front reaches each coarse square, row-major, 0 for the first and 65535 for the last: a share of
    /// `span`, kept in 16 bits so that a window or a page can hold the very same values.
    pub map: Vec<u16>,
    pub detail_px: f32,
    /// The two delays at a roughness of 1.
    pub detail_seconds: f32,
    pub speckle_seconds: f32,
    /// The hash seeds of the bumps and of the per-grain delays, 32-bit so that a shader can compute them.
    pub detail_seed: u32,
    pub speckle_seed: u32,
}

/// Shortest times from the sources (index, start time) over a grid of `w` columns with a speed per square.
/// Dijkstra rather than a plain distance: an uneven speed field makes the front creep around slow pockets and run
/// ahead in fast tendrils, which is the "spreads more or less fast" look. Times are never negative, so their bits
/// order like the numbers; (time, index) gives a total order and a deterministic result.
fn spread(w: usize, h: usize, speed: &[f32], sources: &[(usize, f32)]) -> Vec<f32> {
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
        let (c, r) = ((i % w) as i64, (i / w) as i64);
        for dr in -1i64..=1 {
            for dc in -1i64..=1 {
                let (nc, nr) = (c + dc, r + dr);
                if (dc == 0 && dr == 0) || nc < 0 || nr < 0 || nc >= w as i64 || nr >= h as i64 {
                    continue;
                }
                let n = nr as usize * w + nc as usize;
                let step = if dc != 0 && dr != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
                let nt = t + step / ((speed[i] + speed[n]) / 2.0);
                if nt < raw[n] {
                    raw[n] = nt;
                    heap.push(Reverse((nt.to_bits(), n)));
                }
            }
        }
    }
    raw
}

/// The coarse squares of a starting line on `side`, centred at `centre` (0..1 along the side), `share` of it long.
fn line(side: Side, centre: f32, share: f32, w: usize, h: usize) -> Vec<usize> {
    let len = if matches!(side, Side::Top | Side::Bottom) { w } else { h };
    let half = ((len as f32 * share / 2.0).round() as usize).max(1);
    let centre = (centre * (len as f32 - 1.0)).round() as usize;
    let (from, to) = (centre.saturating_sub(half), (centre + half).min(len - 1));
    (from..=to)
        .map(|k| match side {
            Side::Top => k,
            Side::Bottom => (h - 1) * w + k,
            Side::Left => k * w,
            Side::Right => k * w + w - 1,
        })
        .collect()
}

const SIDES: [Side; 4] = [Side::Top, Side::Bottom, Side::Left, Side::Right];

impl Spread {
    pub fn new(seed: u64, p: &Params, width: u32, height: u32) -> Spread {
        let cpx = p.entry_coarse_px.max(1);
        let (w, h) = (width.div_ceil(cpx).max(1) as usize, height.div_ceil(cpx).max(1) as usize);

        // Each draw has its own hash key, so adding a draw later changes none of the others.
        let pick = |key: u64, lo: f32, hi: f32| range(hash(seed, key), lo, hi.max(lo));
        let drawn = Drawn {
            seconds: pick(0xE5, p.entry_seconds_min, p.entry_seconds_max),
            starts: 1 + (hash(seed, 0xE6) % p.entry_starts_max.max(1) as u64) as u32,
            start_share: pick(0xE7, p.entry_start_share_min, p.entry_start_share_max),
            unevenness: pick(0xE8, p.entry_unevenness_min, p.entry_unevenness_max),
            patch_px: pick(0xE9, p.entry_patch_px_min, p.entry_patch_px_max),
        };

        let side = SIDES[(hash(seed, 0xE0) % 4) as usize];
        let first = line(side, range(hash(seed, 0xE1), 0.15, 0.85), drawn.start_share, w, h);

        let speed_seed = hash(seed, 0xE2);
        let speed: Vec<f32> = (0..w * h)
            .map(|i| {
                let (x, y) = (((i % w) as f32 + 0.5) * cpx as f32, ((i / w) as f32 + 0.5) * cpx as f32);
                let n = noise(speed_seed, x / drawn.patch_px, y / drawn.patch_px);
                (drawn.unevenness * (2.0 * n - 1.0)).exp()
            })
            .collect();

        // Shortest paths on coarse squares only: a 4K display has millions of grain squares, too many to solve
        // over, so the grains read the coarse map between its centres. The later starting places open at a
        // share of the time the first alone takes, so the first spread is solved once alone to measure that
        // time; it is cheap at the coarse size.
        let mut sources: Vec<(usize, f32)> = first.iter().map(|&s| (s, 0.0)).collect();
        let mut raw = spread(w, h, &speed, &sources);
        if drawn.starts > 1 {
            let alone = raw.iter().cloned().fold(0.0f32, f32::max);
            for k in 1..drawn.starts as u64 {
                let s = SIDES[(hash(seed, 0xF00 + k) % 4) as usize];
                let at = pick(0xF10 + k, p.entry_late_start_min, p.entry_late_start_max) * alone;
                for i in line(s, range(hash(seed, 0xF20 + k), 0.15, 0.85), drawn.start_share, w, h) {
                    sources.push((i, at));
                }
            }
            raw = spread(w, h, &speed, &sources);
        }
        let raw_max = raw.iter().cloned().fold(0.0f32, f32::max).max(f32::MIN_POSITIVE);
        Spread {
            side,
            drawn,
            cols: w as u32,
            rows: h as u32,
            px: cpx,
            map: raw.iter().map(|&t| (t / raw_max * 65535.0).round() as u16).collect(),
            detail_px: p.entry_detail_px.max(1.0),
            detail_seconds: p.entry_detail_seconds.max(0.0),
            speckle_seconds: p.entry_speckle_seconds.max(0.0),
            detail_seed: hash(seed, 0xE4) as u32,
            speckle_seed: hash(seed, 0xE3) as u32,
        }
    }

    /// Seconds of the coarse map's whole range at roughness `r`: what is left of the drawn time once the two
    /// delays are added, so that the last grain is reached at about the drawn time.
    pub fn span(&self, r: f32) -> f32 {
        (self.drawn.seconds - r * (self.detail_seconds + self.speckle_seconds)).max(0.5 * self.drawn.seconds)
    }

    /// The arrival of the grain at column `gx`, row `gy`, for grains of `grain` device pixels and roughness `r`:
    /// the coarse map read bilinearly at the grain's centre, plus the bumps and the grain's own delay. Written
    /// step by step in the order a shader follows, so that both round alike.
    pub fn arrival(&self, grain: u32, r: f32, gx: u32, gy: u32) -> f32 {
        let half = grain as f32 / 2.0;
        let (x, y) = ((gx * grain) as f32 + half, (gy * grain) as f32 + half);
        let axis = |c: f32, count: u32| {
            let u = (c / self.px as f32 - 0.5).clamp(0.0, (count - 1) as f32);
            let i0 = u.floor() as u32;
            (i0, (i0 + 1).min(count - 1), u - i0 as f32)
        };
        let ((c0, c1, fx), (r0, r1, fy)) = (axis(x, self.cols), axis(y, self.rows));
        let m = |c: u32, r: u32| self.map[(r * self.cols + c) as usize] as f32 / 65535.0;
        let top = m(c0, r0) + (m(c1, r0) - m(c0, r0)) * fx;
        let bottom = m(c0, r1) + (m(c1, r1) - m(c0, r1)) * fx;
        let c = top + (bottom - top) * fy;
        let detail = noise32(self.detail_seed, x / self.detail_px, y / self.detail_px);
        let speckle = unit32(hash32(self.speckle_seed, gx, gy));
        let t = c * self.span(r) + r * (detail * self.detail_seconds + speckle * self.speckle_seconds);
        t.min(self.drawn.seconds)
    }
}

pub struct Entry {
    pub spread: Spread,
    /// Device pixels, already clamped to 1..=4.
    pub grain: u32,
    /// Grain squares across: width.div_ceil(grain).
    pub cols: u32,
    /// Grain squares down: height.div_ceil(grain).
    pub rows: u32,
    /// Already clamped to 0..=2.
    pub roughness: f32,
    pub look: Look,
    /// Seconds, per grain square, row-major.
    arrival: Vec<f32>,
    end: f32,
}

impl Entry {
    pub fn new(seed: u64, p: &Params, width: u32, height: u32) -> Entry {
        Entry::from_spread(Spread::new(seed, p, width, height), p, width, height)
    }

    /// The entry of an already solved spread, at the grain, roughness and look of `p`: what changes when a
    /// person moves a setting, without solving the spread again.
    pub fn from_spread(spread: Spread, p: &Params, width: u32, height: u32) -> Entry {
        let grain = p.entry_grain_px.clamp(1, 4);
        let roughness = p.entry_roughness.clamp(0.0, 2.0);
        let look = Look::new(p);
        let (cols, rows) = (width.div_ceil(grain), height.div_ceil(grain));
        let mut arrival = Vec::with_capacity(cols as usize * rows as usize);
        for gy in 0..rows {
            for gx in 0..cols {
                arrival.push(spread.arrival(grain, roughness, gx, gy));
            }
        }
        // A millisecond more, so that rounding never leaves a grain short of black at the end.
        let end = arrival.iter().cloned().fold(0.0f32, f32::max) + look.seconds + 1e-3;
        Entry { spread, grain, cols, rows, roughness, look, arrival, end }
    }

    /// Seconds after the start at which each grain square is reached, row-major: what a window receives.
    pub fn arrivals(&self) -> &[f32] {
        &self.arrival
    }

    pub fn side(&self) -> Side {
        self.spread.side
    }

    /// When every grain is black: the scene starts here.
    pub fn end(&self) -> f64 {
        self.end as f64
    }

    /// Where grain square `i` stands at time `t`: Desktop before its arrival, Front on its curve, then Black.
    pub fn state(&self, t: f64, i: usize) -> Grain {
        let since = t - self.arrival[i] as f64;
        if since < 0.0 {
            Grain::Desktop
        } else if since < self.look.seconds as f64 {
            Grain::Front
        } else {
            Grain::Black
        }
    }

    /// What grain square `i` shows at time `t`.
    pub fn shade(&self, t: f64, i: usize) -> Shade {
        let (gx, gy) = ((i % self.cols as usize) as u32, (i / self.cols as usize) as u32);
        self.look.shade((t - self.arrival[i] as f64) as f32, dither(gx, gy))
    }

    /// `shade` for every square into `out` (resized to cols*rows): the cost a CPU window would pay per frame.
    pub fn paint(&self, t: f64, out: &mut Vec<Shade>) {
        out.clear();
        out.extend((0..self.arrival.len()).map(|i| self.shade(t, i)));
    }
}
