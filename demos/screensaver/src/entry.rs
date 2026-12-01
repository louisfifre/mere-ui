//! The entry: when each grain square of the display turns, spreading from one or more lines on the sides of
//! the screen, and the shade each grain passes through on its way to black. Its grain is in device pixels and
//! has nothing to do with the character cells.
//!
//! A grain's shade is a pure function of its arrival time, its place value, its spot in a 4 x 4 dither and
//! the clock less the look's lead, through a `Look` that is the same for every grain: a window uploads the arrival map and the place
//! values once, as two textures, and a shader computes every shade from them and the time.

use crate::params::Params;
use crate::rand::{hash, noise, range, smoothstep, unit};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// Where one grain square stands, read from its arrival and its ramp alone.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Grain {
    /// Not reached yet: the desktop shows, dimmed by the veil if there is one.
    Desktop,
    /// Reached and still on its ramp, not black yet.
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

/// The ordered dither's thresholds, a 4 x 4 Bayer matrix: neighbouring grains get thresholds far apart, so a
/// grey between two steps reads as a fine even texture rather than as patches.
const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// The dither threshold of the grain at column `gx`, row `gy`, in (0, 1).
pub fn dither(gx: u32, gy: u32) -> f32 {
    (BAYER[((gy & 3) * 4 + (gx & 3)) as usize] as f32 + 0.5) / 16.0
}

/// The uniforms of the shade: one value each for the whole display, fixed for one seed and one look.
///
/// Two kinds of look. The grey look (the first round's): the veil dims the desktop, then the front turns a grain
/// to an opaque grey that falls to black. The black look: one opacity of black per grain, rising without a step
/// from 0 (the desktop itself) to 1, the veil being the early part of that same curve; only black at a rising
/// opacity is sure never to lighten a desktop the window cannot read, so a passage grey is an option, nothing more.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// The black look rather than the grey one.
    pub black: bool,
    /// Black look: the grey a grain passes through at half opacity, 0 at both ends.
    pub passage_grey: f32,
    pub peak_grey: f32,
    /// This seed's ramp, before the place changes it.
    pub ramp_seconds: f32,
    pub ramp_by_place: f32,
    /// This seed's bend.
    pub bend: f32,
    pub dither_steps: f32,
    pub veil_seconds: f32,
    pub veil_alpha: f32,
}

impl Look {
    /// Seconds from the front to black for a grain of place value `place` (0..1). Never under 0.05 s, so the
    /// division by it stays sound.
    pub fn ramp(&self, place: f32) -> f32 {
        (self.ramp_seconds * (1.0 + self.ramp_by_place * (2.0 * place - 1.0))).max(0.05)
    }

    /// Seconds between the start of the entry and the front of a grain whose arrival is 0: the veil's reach,
    /// so that at the start every grain shows the desktop, the veil included.
    pub fn lead(&self) -> f32 {
        self.veil_seconds.max(0.0)
    }

    /// The veil's opacity `ahead` seconds before the front (`ahead` > 0), 0 beyond its reach.
    pub fn veil_opacity(&self, ahead: f32) -> f32 {
        if self.veil_seconds <= 0.0 || ahead >= self.veil_seconds {
            return 0.0;
        }
        self.veil_alpha.clamp(0.0, 1.0) * smoothstep(self.veil_seconds, 0.0, ahead)
    }

    /// The black look's opacity before the dither, `since` seconds from the front at place `place`: the veil's
    /// curve, then the ramp's. Continuous everywhere, the front included.
    pub fn opacity(&self, since: f32, place: f32) -> f32 {
        if since < 0.0 { self.veil_opacity(-since) } else { self.ramp_opacity(since / self.ramp(place)) }
    }

    /// The black look's opacity at share `x` of the ramp gone: from where the veil stops to 1, as
    /// 1 - (1 - from) x (1 - x)^bend. A bend over 1 comes fast and then eats slowly.
    pub fn ramp_opacity(&self, x: f32) -> f32 {
        if x >= 1.0 {
            return 1.0;
        }
        let from = self.veil_opacity(0.0);
        1.0 - (1.0 - from) * (1.0 - x.max(0.0)).powf(self.bend.max(0.0))
    }

    /// The black look's shade at opacity `a` for a grain of dither threshold `d`: the opacity in
    /// `dither_steps` levels spread by the dither (1 step: each grain is the desktop or black), and the
    /// passage grey, 4 a (1 - a) of it.
    pub fn black_shade(&self, a: f32, d: f32) -> Shade {
        let mut a = a.clamp(0.0, 1.0);
        if self.dither_steps >= 1.0 {
            let n = self.dither_steps.round();
            a = ((a * n + d).floor() / n).min(1.0);
        }
        let grey = self.passage_grey.clamp(0.0, 255.0) * 4.0 * a * (1.0 - a);
        Shade { alpha: (a * 255.0).round() as u8, grey: grey.round() as u8 }
    }

    /// The shade `ahead` seconds before the front (`ahead` > 0), for a grain of dither threshold `d`. The grey
    /// look's veil is black at a rising opacity, never dithered.
    pub fn before(&self, ahead: f32, d: f32) -> Shade {
        let a = self.veil_opacity(ahead);
        if self.black { self.black_shade(a, d) } else { Shade { alpha: (a * 255.0).round() as u8, grey: 0 } }
    }

    /// The ramp, at share `x` of it gone (0 at the front, 1 at black), for a grain of dither threshold `d`.
    /// The grey look: opaque, its grey falling from the peak to 0. The black look: its opacity rising to 1.
    pub fn on_ramp(&self, x: f32, d: f32) -> Shade {
        if x >= 1.0 {
            return Shade::BLACK;
        }
        if self.black {
            return self.black_shade(self.ramp_opacity(x), d);
        }
        let mut g = (1.0 - x.max(0.0)).powf(self.bend.max(0.0));
        if self.dither_steps >= 1.0 {
            let n = self.dither_steps.round();
            g = ((g * n + d).floor() / n).min(1.0);
        }
        Shade { alpha: 255, grey: (self.peak_grey.clamp(0.0, 255.0) * g).round() as u8 }
    }

    /// The shade `since` seconds after the front reached a grain of place `place` and dither threshold `d`
    /// (`since` < 0 is before): the whole formula a shader would hold.
    pub fn shade(&self, since: f32, place: f32, d: f32) -> Shade {
        if since < 0.0 {
            return self.before(-since, d);
        }
        let r = self.ramp(place);
        if since >= r { Shade::BLACK } else { self.on_ramp(since / r, d) }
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

pub struct Entry {
    /// The side of the first starting place.
    pub side: Side,
    /// Device pixels, already clamped to 1..=4.
    pub grain: u32,
    /// Grain squares across: width.div_ceil(grain).
    pub cols: u32,
    /// Grain squares down: height.div_ceil(grain).
    pub rows: u32,
    pub look: Look,
    pub drawn: Drawn,
    /// Seconds, per grain square, row-major.
    arrival: Vec<f32>,
    /// 0..1 per grain square, row-major: smooth over `entry_place_px`.
    place: Vec<f32>,
    end: f32,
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

impl Entry {
    pub fn new(seed: u64, p: &Params, width: u32, height: u32) -> Entry {
        let grain = p.entry_grain_px.clamp(1, 4);
        let (gcols, grows) = (width.div_ceil(grain), height.div_ceil(grain));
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
        let look = Look {
            black: p.entry_black >= 0.5,
            passage_grey: p.entry_passage_grey,
            peak_grey: p.entry_peak_grey,
            ramp_seconds: pick(0xEA, p.entry_ramp_seconds_min, p.entry_ramp_seconds_max),
            ramp_by_place: p.entry_ramp_by_place,
            bend: pick(0xEB, p.entry_bend_min, p.entry_bend_max),
            dither_steps: p.entry_dither_steps,
            veil_seconds: p.entry_veil_seconds,
            veil_alpha: p.entry_veil_alpha,
        };

        let side = SIDES[(hash(seed, 0xE0) % 4) as usize];
        let first = line(side, range(hash(seed, 0xE1), 0.15, 0.85), drawn.start_share, w, h);

        let speed_seed = hash(seed, 0xE2);
        let centre = |i: usize| (((i % w) as f32 + 0.5) * cpx as f32, ((i / w) as f32 + 0.5) * cpx as f32);
        let speed: Vec<f32> = (0..w * h)
            .map(|i| {
                let (x, y) = centre(i);
                let n = noise(speed_seed, x / drawn.patch_px, y / drawn.patch_px);
                (drawn.unevenness * (2.0 * n - 1.0)).exp()
            })
            .collect();
        let place_seed = hash(seed, 0xEC);
        let place_px = p.entry_place_px.max(1.0);
        let coarse_place: Vec<f32> = (0..w * h)
            .map(|i| {
                let (x, y) = centre(i);
                noise(place_seed, x / place_px, y / place_px)
            })
            .collect();

        // Coarse first, then fine: a 4K display has millions of grain squares, and shortest paths over all of them
        // would be slow to prepare, so they are solved on coarse squares and only refined per grain. The later
        // starting places open at a share of the time the first alone takes, so the first spread is solved once
        // alone to measure that time; it is cheap at the coarse size.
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
        let span = (drawn.seconds - p.entry_detail_seconds - p.entry_speckle_seconds).max(0.5 * drawn.seconds);
        let (detail_seed, speckle_seed) = (hash(seed, 0xE4), hash(seed, 0xE3));
        // Bilinear between the coarse centres: the pair of coarse indices and the weight of each grain
        // column and row, worked out once rather than per square.
        let axis = |n: u32, count: usize| -> Vec<(usize, usize, f32)> {
            (0..n)
                .map(|k| {
                    let centre = (k * grain) as f32 + grain as f32 / 2.0;
                    let u = (centre / cpx as f32 - 0.5).clamp(0.0, (count - 1) as f32);
                    let i0 = u.floor() as usize;
                    (i0, (i0 + 1).min(count - 1), u - i0 as f32)
                })
                .collect()
        };
        let bilinear = |m: &[f32], (c0, c1, fx): (usize, usize, f32), (r0, r1, fy): (usize, usize, f32)| {
            let top = m[r0 * w + c0] + (m[r0 * w + c1] - m[r0 * w + c0]) * fx;
            let bottom = m[r1 * w + c0] + (m[r1 * w + c1] - m[r1 * w + c0]) * fx;
            top + (bottom - top) * fy
        };
        let (xs, ys) = (axis(gcols, w), axis(grows, h));
        let count = gcols as usize * grows as usize;
        let (mut arrival, mut place) = (Vec::with_capacity(count), Vec::with_capacity(count));
        let mut end = 0.0f32;
        for (gy, &yw) in ys.iter().enumerate() {
            let y = (gy as u32 * grain) as f32 + grain as f32 / 2.0;
            for (gx, &xw) in xs.iter().enumerate() {
                let x = (gx as u32 * grain) as f32 + grain as f32 / 2.0;
                let detail = noise(detail_seed, x / p.entry_detail_px, y / p.entry_detail_px);
                let speckle = unit(hash(speckle_seed, arrival.len() as u64));
                let t = bilinear(&raw, xw, yw) / raw_max * span + detail * p.entry_detail_seconds + speckle * p.entry_speckle_seconds;
                let t = t.min(drawn.seconds);
                let pl = bilinear(&coarse_place, xw, yw).clamp(0.0, 1.0);
                end = end.max(t + look.ramp(pl));
                arrival.push(t);
                place.push(pl);
            }
        }
        // A millisecond more, so that rounding never leaves a grain short of black at the end.
        let end = end + look.lead() + 1e-3;
        Entry { side, grain, cols: gcols, rows: grows, look, drawn, arrival, place, end }
    }

    /// Seconds after the start at which each grain square is reached, row-major: what a window receives.
    pub fn arrivals(&self) -> &[f32] {
        &self.arrival
    }

    /// The place value of each grain square, 0..1, row-major: the second thing a window receives.
    pub fn places(&self) -> &[f32] {
        &self.place
    }

    /// Seconds from the start to the time 0 of the arrival map (the look's lead): a grain's front passes at
    /// `lead() + arrivals()[i]`, which a window adds, as the map does not hold it.
    pub fn lead(&self) -> f64 {
        self.look.lead() as f64
    }

    /// When every grain is black: the scene starts here.
    pub fn end(&self) -> f64 {
        self.end as f64
    }

    /// Where grain square `i` stands at time `t`: Desktop before its arrival, Front on its ramp, then Black.
    pub fn state(&self, t: f64, i: usize) -> Grain {
        let since = t - self.lead() - self.arrival[i] as f64;
        if since < 0.0 {
            Grain::Desktop
        } else if since < self.look.ramp(self.place[i]) as f64 {
            Grain::Front
        } else {
            Grain::Black
        }
    }

    /// What grain square `i` shows at time `t`.
    pub fn shade(&self, t: f64, i: usize) -> Shade {
        let (gx, gy) = ((i % self.cols as usize) as u32, (i / self.cols as usize) as u32);
        self.look.shade((t - self.lead() - self.arrival[i] as f64) as f32, self.place[i], dither(gx, gy))
    }

    /// `shade` for every square into `out` (resized to cols*rows): the cost a CPU window would pay per frame.
    pub fn paint(&self, t: f64, out: &mut Vec<Shade>) {
        out.clear();
        out.extend((0..self.arrival.len()).map(|i| self.shade(t, i)));
    }
}
