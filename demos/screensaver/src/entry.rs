//! The entry: when each grain square of the display turns, spreading from one or more starting places (a line
//! on a side, a corner, a point inside the screen), and the one curve of black each grain follows from the
//! desktop to black. Its grain is in device pixels and has nothing to do with the character cells.
//!
//! A grain's shade is a pure function of its arrival time, its spot in a 4 x 4 dither and the clock, through a
//! `Look` that is the same for every grain of one seed. Its arrival is itself a pure function of the seed's
//! `Spread` (a coarse map of a few tens of thousands of values) and the grain's place, so a window can upload
//! either the arrival map or only the coarse map, and a shader computes every shade from it and the time.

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
    /// A line along a side, centred at `centre` (0..1 along it).
    Side { side: Side, centre: f32 },
    /// A corner: right or left, bottom or top.
    Corner { right: bool, bottom: bool },
    /// A point inside the screen, at shares `x` and `y` of its width and height.
    Inside { x: f32, y: f32 },
}

/// One starting place: where, when it opens, and the coarse squares it opens on.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub place: Place,
    /// When it opens, as a share of the coarse map's range: 0 for the first.
    pub at: f32,
    /// Its coarse squares, row-major indices into `Spread::map`.
    pub squares: Vec<u32>,
}

/// How the front moves from square to square.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Style {
    /// In every direction, faster here and slower there, its edge crumbling: the rounds' first spread.
    Organic,
    /// Along horizontal and vertical runs only, square by square, fast along some runs (lanes) that branch and
    /// join, its diagonals drawn as staircases.
    Circuit,
}

/// Where one grain square stands, read from its arrival and the look alone.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Grain {
    /// Before the front: the desktop shows, darkened by the faint start if the look has one.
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

/// The uniforms of the shade: one value each for the whole display, fixed by the settings and the seed. A
/// grain's opacity is one piece around the moment the front reaches it: over `reach` seconds before, a faint
/// start that rises to `veil` without ever slowing; then, over `ramp` seconds after, the rest of the way to
/// black, fast at the front and slower into black. It is shown in `2^bits - 1` steps spread by the dither. Only
/// black at a rising opacity is sure never to lighten a desktop the window cannot read, so a passage grey is an
/// option, nothing more.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// 1..=8.
    pub bits: u32,
    /// Seconds from the front to black, drawn per seed; at least 0.05 s so that the division by it stays sound.
    pub ramp: f32,
    /// The ramp's opacity is 1 - (1 - veil) (1 - x)^bend at share x of it: over 1 fast at the front, then slower.
    pub bend: f32,
    /// Seconds before the front at which the faint start begins; 0 is none.
    pub reach: f32,
    /// The opacity the faint start reaches at the front, 0..1.
    pub veil: f32,
    /// The grey at half opacity, 0..255.
    pub passage_grey: f32,
}

impl Look {
    /// The look of the seed whose spread is `s`, at the settings of `p`: the ramp and the bend are drawn from
    /// their ranges with the seed's own draws, so that each start differs a little.
    pub fn new(p: &Params, s: &Spread) -> Look {
        let between = |u: f32, lo: f32, hi: f32| lo + u * (hi.max(lo) - lo);
        Look {
            bits: p.entry_bits.clamp(1, 8),
            ramp: between(s.ramp_draw, p.entry_ramp_seconds_min, p.entry_ramp_seconds_max).max(0.05),
            bend: between(s.bend_draw, p.entry_bend_min, p.entry_bend_max).clamp(1.0, 8.0),
            reach: p.entry_reach_seconds.max(0.0),
            veil: if p.entry_reach_seconds > 0.0 { p.entry_veil.clamp(0.0, 1.0) } else { 0.0 },
            passage_grey: p.entry_passage_grey.clamp(0.0, 255.0),
        }
    }

    /// The steps between the desktop and black: 1 for one bit, 255 for eight.
    pub fn steps(&self) -> f32 {
        ((1u32 << self.bits) - 1) as f32
    }

    /// The opacity before the dither `since` seconds after the front (`since` < 0 is before it): the faint start
    /// `veil x u^2` at share u of the reach gone, then `1 - (1 - veil) (1 - x)^bend` at share x of the ramp
    /// gone, 1 after it. Continuous at the front, where its speed jumps up: the knee that reads as a wave.
    pub fn opacity(&self, since: f32) -> f32 {
        if since < 0.0 {
            if self.reach <= 0.0 || -since >= self.reach {
                return 0.0;
            }
            let u = 1.0 + since / self.reach;
            return self.veil * u * u;
        }
        let x = since / self.ramp;
        if x >= 1.0 {
            return 1.0;
        }
        1.0 - (1.0 - self.veil) * (1.0 - x).powf(self.bend)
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

/// The values this seed drew from the parameters' ranges that shape its spread, for a preview to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// Starting places, the first included.
    pub starts: u32,
    pub start_share: f32,
    pub unevenness: f32,
    pub patch_px: f32,
}

/// What a seed fixes of the entry on one display, before its timing, its grain size and its roughness are
/// chosen: the starting places, the drawn values, and the coarse map of when the front reaches each coarse
/// square. A grain's arrival is `arrival`, a pure function of this, a `Pace` and the grain's place.
#[derive(Clone, Debug, PartialEq)]
pub struct Spread {
    pub style: Style,
    pub starts: Vec<Start>,
    pub drawn: Drawn,
    /// Coarse squares across and down, and their side in device pixels.
    pub cols: u32,
    pub rows: u32,
    pub px: u32,
    /// When the front reaches each coarse square, row-major, 0 for the first and 65535 for the last: a share of
    /// the spread's time, kept in 16 bits so that a window or a page can hold the very same values.
    pub map: Vec<u16>,
    pub detail_px: f32,
    /// The two delays at a roughness of 1.
    pub detail_seconds: f32,
    pub speckle_seconds: f32,
    /// The hash seeds of the bumps and of the per-grain delays, 32-bit so that a shader can compute them.
    pub detail_seed: u32,
    pub speckle_seed: u32,
    /// The seed's draws, 0..1, of the spread's time, of the ramp and of the bend: their values depend on the
    /// settings' ranges, so they are taken at `Pace::new` and `Look::new`.
    pub seconds_draw: f32,
    pub ramp_draw: f32,
    pub bend_draw: f32,
}

/// Shortest times from the sources (index, start time) over a grid of `w` columns, `step(from, to)` the time
/// from a square to a neighbour, over the 8 neighbours or the 4 straight ones. Dijkstra rather than a plain
/// distance: an uneven speed makes the front creep around slow pockets and run ahead along fast ways. Times are
/// never negative, so their bits order like the numbers; (time, index) gives a total order and a deterministic
/// result.
fn spread(w: usize, h: usize, sources: &[(usize, f32)], diagonals: bool, step: impl Fn(usize, usize) -> f32) -> Vec<f32> {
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
                if (dc == 0 && dr == 0) || (!diagonals && dc != 0 && dr != 0) || nc < 0 || nr < 0 || nc >= w as i64 || nr >= h as i64 {
                    continue;
                }
                let n = nr as usize * w + nc as usize;
                let nt = t + step(i, n);
                if nt < raw[n] {
                    raw[n] = nt;
                    heap.push(Reverse((nt.to_bits(), n)));
                }
            }
        }
    }
    raw
}

/// The coarse squares of a starting place on a grid of `w` x `h`: a line `share` of its side long, or the 3 x 3
/// squares at a corner or around a point.
fn squares(place: Place, share: f32, w: usize, h: usize) -> Vec<usize> {
    let block = |c: usize, r: usize| {
        let mut v = Vec::new();
        for rr in r.saturating_sub(1)..=(r + 1).min(h - 1) {
            for cc in c.saturating_sub(1)..=(c + 1).min(w - 1) {
                v.push(rr * w + cc);
            }
        }
        v
    };
    match place {
        Place::Side { side, centre } => {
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
        Place::Corner { right, bottom } => block(if right { w - 1 } else { 0 }, if bottom { h - 1 } else { 0 }),
        Place::Inside { x, y } => block(((x * w as f32) as usize).min(w - 1), ((y * h as f32) as usize).min(h - 1)),
    }
}

const SIDES: [Side; 4] = [Side::Top, Side::Bottom, Side::Left, Side::Right];

impl Spread {
    pub fn new(seed: u64, p: &Params, width: u32, height: u32) -> Spread {
        let style = if p.entry_style >= 0.5 { Style::Circuit } else { Style::Organic };
        let cpx = match style {
            Style::Organic => p.entry_coarse_px,
            Style::Circuit => p.entry_circuit_px,
        }
        .max(1);
        let (w, h) = (width.div_ceil(cpx).max(1) as usize, height.div_ceil(cpx).max(1) as usize);

        // Each draw has its own hash key, so adding a draw later changes none of the others.
        let pick = |key: u64, lo: f32, hi: f32| range(hash(seed, key), lo, hi.max(lo));
        let drawn = Drawn {
            starts: 1 + (hash(seed, 0xE6) % p.entry_starts_max.max(1) as u64) as u32,
            start_share: pick(0xE7, p.entry_start_share_min, p.entry_start_share_max),
            unevenness: pick(0xE8, p.entry_unevenness_min, p.entry_unevenness_max),
            patch_px: pick(0xE9, p.entry_patch_px_min, p.entry_patch_px_max),
        };

        // Where each start stands. A start on a side draws its side and its centre with the keys the first
        // rounds used, so a seed whose starts all fall on sides gives the second round's map.
        let inside = p.entry_start_inside.clamp(0.0, 1.0);
        let corner = p.entry_start_corner.clamp(0.0, 1.0 - inside);
        let place = |k: u64| {
            let u = unit(hash(seed, 0x1000 + k));
            if u < inside {
                Place::Inside { x: range(hash(seed, 0x1100 + k), 0.15, 0.85), y: range(hash(seed, 0x1200 + k), 0.15, 0.85) }
            } else if u < inside + corner {
                let c = hash(seed, 0x1300 + k);
                Place::Corner { right: c & 1 == 1, bottom: c & 2 == 2 }
            } else if k == 0 {
                Place::Side { side: SIDES[(hash(seed, 0xE0) % 4) as usize], centre: range(hash(seed, 0xE1), 0.15, 0.85) }
            } else {
                Place::Side { side: SIDES[(hash(seed, 0xF00 + k) % 4) as usize], centre: range(hash(seed, 0xF20 + k), 0.15, 0.85) }
            }
        };

        let speed_seed = hash(seed, 0xE2);
        let speed: Vec<f32> = (0..w * h)
            .map(|i| {
                let (x, y) = (((i % w) as f32 + 0.5) * cpx as f32, ((i / w) as f32 + 0.5) * cpx as f32);
                let n = noise(speed_seed, x / drawn.patch_px, y / drawn.patch_px);
                (drawn.unevenness * (2.0 * n - 1.0)).exp()
            })
            .collect();
        // The circuit's lanes: each row and each column cut into runs of a drawn length, some of them fast.
        let lanes = |across: bool| -> Vec<f32> {
            let (lines, len) = if across { (h, w) } else { (w, h) };
            let mut fast = vec![1.0f32; w * h];
            if style != Style::Circuit {
                return fast;
            }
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
            let diagonal = i % w != n % w && i / w != n / w;
            let mut v = (speed[i] + speed[n]) / 2.0;
            if style == Style::Circuit {
                // A move along a row is fast only between two squares of one fast run of that row; the same down a column.
                let lane = if i / w == n / w { &along_rows } else { &along_cols };
                v *= lane[i].min(lane[n]);
            }
            if diagonal { std::f32::consts::SQRT_2 / v } else { 1.0 / v }
        };
        let diagonals = style == Style::Organic;

        // Shortest paths on coarse squares only: a 4K display has millions of grain squares, too many to solve
        // over, so the grains read the coarse map. The later starting places open at a share of the time the
        // first alone takes, so the first spread is solved once alone to measure that time; it is cheap at the
        // coarse size.
        let first_place = place(0);
        let mut sources: Vec<(usize, f32)> = squares(first_place, drawn.start_share, w, h).into_iter().map(|s| (s, 0.0)).collect();
        let mut opened = vec![(first_place, 0.0f32)];
        let mut raw = spread(w, h, &sources, diagonals, step);
        if drawn.starts > 1 {
            let alone = raw.iter().cloned().fold(0.0f32, f32::max);
            for k in 1..drawn.starts as u64 {
                let at = pick(0xF10 + k, p.entry_late_start_min, p.entry_late_start_max) * alone;
                let pl = place(k);
                sources.extend(squares(pl, drawn.start_share, w, h).into_iter().map(|s| (s, at)));
                opened.push((pl, at));
            }
            raw = spread(w, h, &sources, diagonals, step);
        }
        let raw_max = raw.iter().cloned().fold(0.0f32, f32::max).max(f32::MIN_POSITIVE);
        let starts = opened
            .into_iter()
            .map(|(pl, at)| Start {
                place: pl,
                at: (at / raw_max).min(1.0),
                squares: squares(pl, drawn.start_share, w, h).into_iter().map(|s| s as u32).collect(),
            })
            .collect();
        Spread {
            style,
            starts,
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
            seconds_draw: unit(hash(seed, 0xE5)),
            ramp_draw: unit(hash(seed, 0xEA)),
            bend_draw: unit(hash(seed, 0xEB)),
        }
    }

    /// The arrival of the grain at column `gx`, row `gy`: the coarse map read at the grain's centre (between
    /// the centres for the organic spread, square by square for the circuit), bent by the pace's power, plus
    /// the bumps (organic only) and the grain's own delay, then the look's lead. Written step by step in the
    /// order a shader follows, so that both round alike.
    pub fn arrival(&self, pace: &Pace, gx: u32, gy: u32) -> f32 {
        let half = pace.grain as f32 / 2.0;
        let (x, y) = ((gx * pace.grain) as f32 + half, (gy * pace.grain) as f32 + half);
        let m = |c: u32, r: u32| self.map[(r * self.cols + c) as usize] as f32 / 65535.0;
        let mut c = match self.style {
            Style::Organic => {
                let axis = |v: f32, count: u32| {
                    let u = (v / self.px as f32 - 0.5).clamp(0.0, (count - 1) as f32);
                    let i0 = u.floor() as u32;
                    (i0, (i0 + 1).min(count - 1), u - i0 as f32)
                };
                let ((c0, c1, fx), (r0, r1, fy)) = (axis(x, self.cols), axis(y, self.rows));
                let top = m(c0, r0) + (m(c1, r0) - m(c0, r0)) * fx;
                let bottom = m(c0, r1) + (m(c1, r1) - m(c0, r1)) * fx;
                top + (bottom - top) * fy
            }
            Style::Circuit => m(((x / self.px as f32) as u32).min(self.cols - 1), ((y / self.px as f32) as u32).min(self.rows - 1)),
        };
        if pace.power != 1.0 {
            c = c.powf(pace.power);
        }
        let detail = match self.style {
            Style::Organic => noise32(self.detail_seed, x / self.detail_px, y / self.detail_px),
            Style::Circuit => 0.0,
        };
        let speckle = unit32(hash32(self.speckle_seed, gx, gy));
        let r = pace.roughness;
        let span = (pace.seconds - r * (self.detail_seconds + self.speckle_seconds)).max(0.5 * pace.seconds);
        let t = c * span + r * (detail * self.detail_seconds + speckle * self.speckle_seconds);
        t.min(pace.seconds) + pace.lead
    }
}

/// How one seed's spread is played: the grain size, the roughness, the time from the first grain reached to
/// the last (drawn per seed), how the front speeds up, and the look's lead.
#[derive(Clone, Debug, PartialEq)]
pub struct Pace {
    /// Device pixels, 1..=4.
    pub grain: u32,
    /// 0..=2.
    pub roughness: f32,
    pub seconds: f32,
    /// The coarse map's share c becomes c^power: 1 a steady front, under 1 slow near the start and faster
    /// across the screen.
    pub power: f32,
    /// Seconds from the start of the entry to the first front: the look's reach, so that the faint start too
    /// begins on the desktop.
    pub lead: f32,
}

impl Pace {
    pub fn new(p: &Params, s: &Spread, look: &Look) -> Pace {
        Pace {
            grain: p.entry_grain_px.clamp(1, 4),
            roughness: p.entry_roughness.clamp(0.0, 2.0),
            seconds: p.entry_seconds_min + s.seconds_draw * (p.entry_seconds_max.max(p.entry_seconds_min) - p.entry_seconds_min),
            power: p.entry_spread_power.clamp(0.2, 1.0),
            lead: look.reach,
        }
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
        Entry::from_spread(Spread::new(seed, p, width, height), p, width, height)
    }

    /// The entry of an already solved spread, at the timing, grain, roughness and look of `p`: what changes
    /// when a person moves a setting, without solving the spread again.
    pub fn from_spread(spread: Spread, p: &Params, width: u32, height: u32) -> Entry {
        let look = Look::new(p, &spread);
        let pace = Pace::new(p, &spread, &look);
        let grain = pace.grain;
        let (cols, rows) = (width.div_ceil(grain), height.div_ceil(grain));
        let mut arrival = Vec::with_capacity(cols as usize * rows as usize);
        for gy in 0..rows {
            for gx in 0..cols {
                arrival.push(spread.arrival(&pace, gx, gy));
            }
        }
        // A millisecond more, so that rounding never leaves a grain short of black at the end.
        let end = arrival.iter().cloned().fold(0.0f32, f32::max) + look.ramp + 1e-3;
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

    /// Where grain square `i` stands at time `t`: Desktop before the front, Front on its ramp, then Black.
    pub fn state(&self, t: f64, i: usize) -> Grain {
        let since = t - self.arrival[i] as f64;
        if since < 0.0 {
            Grain::Desktop
        } else if since < self.look.ramp as f64 {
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
