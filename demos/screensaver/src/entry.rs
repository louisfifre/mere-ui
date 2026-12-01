//! The entry: when each grain square of the display turns black, spreading from a line on one side of the screen.
//! Its grain is in device pixels and has nothing to do with the character cells.

use crate::params::Params;
use crate::rand::{hash, noise, range, unit};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// What one grain square shows.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Grain {
    Desktop,
    Front,
    Black,
}

pub struct Entry {
    pub side: Side,
    /// Device pixels, already clamped to 1..=4.
    pub grain: u32,
    /// Grain squares across: width.div_ceil(grain).
    pub cols: u32,
    /// Grain squares down: height.div_ceil(grain).
    pub rows: u32,
    /// Seconds, per grain square, row-major.
    arrival: Vec<f32>,
    front_seconds: f32,
}

impl Entry {
    pub fn new(seed: u64, p: &Params, width: u32, height: u32) -> Entry {
        let grain = p.entry_grain_px.clamp(1, 4);
        let (gcols, grows) = (width.div_ceil(grain), height.div_ceil(grain));
        let cpx = p.entry_coarse_px.max(1);
        let (w, h) = (width.div_ceil(cpx).max(1) as usize, height.div_ceil(cpx).max(1) as usize);
        let side = [Side::Top, Side::Bottom, Side::Left, Side::Right][(hash(seed, 0xE0) % 4) as usize];
        let len = if matches!(side, Side::Top | Side::Bottom) { w } else { h };
        let half = ((len as f32 * p.entry_start_share / 2.0).round() as usize).max(1);
        let centre = (range(hash(seed, 0xE1), 0.15, 0.85) * (len as f32 - 1.0)).round() as usize;
        let (from, to) = (centre.saturating_sub(half), (centre + half).min(len - 1));
        let sources: Vec<usize> = (from..=to)
            .map(|k| match side {
                Side::Top => k,
                Side::Bottom => (h - 1) * w + k,
                Side::Left => k * w,
                Side::Right => k * w + w - 1,
            })
            .collect();

        let speed_seed = hash(seed, 0xE2);
        let speed: Vec<f32> = (0..w * h)
            .map(|i| {
                let (x, y) = (((i % w) as f32 + 0.5) * cpx as f32, ((i / w) as f32 + 0.5) * cpx as f32);
                let n = noise(speed_seed, x / p.entry_patch_px, y / p.entry_patch_px);
                (p.entry_unevenness * (2.0 * n - 1.0)).exp()
            })
            .collect();

        // Dijkstra rather than a plain distance: an uneven speed field makes the front creep around slow
        // pockets and run ahead in fast tendrils, which is the "spreads more or less fast" look. It runs
        // once per display, not per frame. Times are never negative, so their bits order like the numbers;
        // (time, index) gives a total order and a deterministic result.
        // Coarse first, then fine: a 4K display has millions of grain squares, and shortest paths over
        // all of them would be slow to prepare, so they are solved on coarse squares and only refined per grain.
        let mut raw = vec![f32::INFINITY; w * h];
        let mut heap = BinaryHeap::new();
        for &s in &sources {
            raw[s] = 0.0;
            heap.push(Reverse((0f32.to_bits(), s)));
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

        let raw_max = raw.iter().cloned().fold(0.0f32, f32::max).max(f32::MIN_POSITIVE);
        let span = (p.entry_seconds - p.entry_detail_seconds - p.entry_speckle_seconds).max(0.5 * p.entry_seconds);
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
        let (xs, ys) = (axis(gcols, w), axis(grows, h));
        let mut arrival = Vec::with_capacity(gcols as usize * grows as usize);
        for (gy, &(r0, r1, fy)) in ys.iter().enumerate() {
            let y = (gy as u32 * grain) as f32 + grain as f32 / 2.0;
            for (gx, &(c0, c1, fx)) in xs.iter().enumerate() {
                let x = (gx as u32 * grain) as f32 + grain as f32 / 2.0;
                let top = raw[r0 * w + c0] + (raw[r0 * w + c1] - raw[r0 * w + c0]) * fx;
                let bottom = raw[r1 * w + c0] + (raw[r1 * w + c1] - raw[r1 * w + c0]) * fx;
                let coarse = top + (bottom - top) * fy;
                let detail = noise(detail_seed, x / p.entry_detail_px, y / p.entry_detail_px);
                let speckle = unit(hash(speckle_seed, arrival.len() as u64));
                let t = coarse / raw_max * span + detail * p.entry_detail_seconds + speckle * p.entry_speckle_seconds;
                arrival.push(t.min(p.entry_seconds));
            }
        }
        Entry { side, grain, cols: gcols, rows: grows, arrival, front_seconds: p.front_seconds }
    }

    /// Seconds after the start at which each grain square turns, row-major: what a window receives.
    pub fn arrivals(&self) -> &[f32] {
        &self.arrival
    }

    /// What grain square `i` shows at time `t`: Desktop before its arrival, Front for front_seconds after, then Black.
    pub fn state(&self, t: f64, i: usize) -> Grain {
        let since = t - self.arrival[i] as f64;
        if since < 0.0 {
            Grain::Desktop
        } else if since < self.front_seconds as f64 {
            Grain::Front
        } else {
            Grain::Black
        }
    }

    /// `state` for every square into `out` (resized to cols*rows): the cost a CPU window would pay per frame.
    pub fn paint(&self, t: f64, out: &mut Vec<Grain>) {
        out.clear();
        out.extend((0..self.arrival.len()).map(|i| self.state(t, i)));
    }
}
