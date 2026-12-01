//! The entry: when each cell turns black, spreading from a line on one side of the screen.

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

pub struct Entry {
    pub side: Side,
    /// Seconds, per cell, row-major.
    arrival: Vec<f32>,
}

impl Entry {
    pub fn new(seed: u64, p: &Params, cols: u16, rows: u16) -> Entry {
        let (w, h) = (cols as usize, rows as usize);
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
                let (c, r) = ((i % w) as f32, (i / w) as f32);
                let n = noise(speed_seed, c / p.entry_patch_cells, r / p.entry_patch_cells);
                (p.entry_unevenness * (2.0 * n - 1.0)).exp()
            })
            .collect();

        // Dijkstra rather than a plain distance: an uneven speed field makes the front creep around slow
        // pockets and run ahead in fast tendrils, which is the "spreads more or less fast" look. It runs
        // once per grid, not per frame. Times are never negative, so their bits order like the numbers;
        // (time, index) gives a total order and a deterministic result.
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

        let max_raw = raw.iter().cloned().fold(0.0f32, f32::max).max(f32::MIN_POSITIVE);
        let scale = (p.entry_seconds - p.entry_grain_seconds) / max_raw;
        let grain = hash(seed, 0xE3);
        let arrival = raw
            .iter()
            .enumerate()
            .map(|(i, &t)| if t == 0.0 { 0.0 } else { t * scale + unit(hash(grain, i as u64)) * p.entry_grain_seconds })
            .collect();
        Entry { side, arrival }
    }

    pub fn arrival(&self, index: usize) -> f32 {
        self.arrival[index]
    }
}
