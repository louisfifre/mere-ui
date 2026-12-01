//! The blue-noise threshold table of the spaced grain pattern: 64 x 64 ranks built by Ulichney's void-and-cluster
//! on a torus, so that the grains turning black first, or last, stand far apart whatever the cut of the table, and
//! the table tiles the screen without a seam. Computed once per process.
//!
//! Ranks, not floats, so that a page can hold the very same table: each cell's rank is 0..4095 and its threshold
//! `(rank + 0.5) / 4096`.

use crate::rand::hash;
use std::sync::OnceLock;

/// Side of the table.
pub const SIDE: usize = 64;

const CELLS: usize = SIDE * SIDE;

fn build() -> Vec<u16> {
    let n = CELLS;
    let sigma = 1.5f32;
    let r = 8i32;
    let mut kernel = Vec::new();
    for dy in -r..=r {
        for dx in -r..=r {
            kernel.push((dx, dy, (-((dx * dx + dy * dy) as f32) / (2.0 * sigma * sigma)).exp()));
        }
    }
    let add = |e: &mut [f32], i: usize, s: f32| {
        let (x, y) = ((i % SIDE) as i32, (i / SIDE) as i32);
        for &(dx, dy, k) in &kernel {
            let (xx, yy) = ((x + dx).rem_euclid(SIDE as i32) as usize, (y + dy).rem_euclid(SIDE as i32) as usize);
            e[yy * SIDE + xx] += s * k;
        }
    };
    // Initial pattern: a tenth of the cells, at random, then relaxed until stable.
    let mut on = vec![false; n];
    let mut e = vec![0f32; n];
    let mut count = 0;
    let mut k = 0u64;
    while count < n / 10 {
        let i = (hash(7, k) % n as u64) as usize;
        k += 1;
        if !on[i] {
            on[i] = true;
            add(&mut e, i, 1.0);
            count += 1;
        }
    }
    // The tightest cluster (the most crowded one) or the largest void (the least crowded empty one).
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
    let mut rank = vec![0u16; n];
    // Phase 1: rank the initial ones by removing the tightest cluster.
    let (mut on1, mut e1) = (on.clone(), e.clone());
    for rk in (0..count).rev() {
        let c = tightest(&on1, &e1, true);
        on1[c] = false;
        add(&mut e1, c, -1.0);
        rank[c] = rk as u16;
    }
    // Phases 2 and 3: fill the largest void, one by one, to the end.
    for rk in count..n {
        let v = tightest(&on, &e, false);
        on[v] = true;
        add(&mut e, v, 1.0);
        rank[v] = rk as u16;
    }
    rank
}

/// The 4096 ranks, row-major, 64 wide: a permutation of 0..4096.
pub fn ranks() -> &'static [u16] {
    static TABLE: OnceLock<Vec<u16>> = OnceLock::new();
    TABLE.get_or_init(build)
}

/// The threshold of the grain at column `gx`, row `gy`, in (0, 1): the table tiled over the screen.
pub fn threshold(gx: u32, gy: u32) -> f32 {
    (ranks()[((gy % SIDE as u32) * SIDE as u32 + gx % SIDE as u32) as usize] as f32 + 0.5) / CELLS as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_a_permutation_of_its_ranks() {
        let r = ranks();
        assert_eq!(r.len(), 4096);
        let mut seen = vec![false; 4096];
        for &v in r {
            assert!(!seen[v as usize], "rank {v} twice");
            seen[v as usize] = true;
        }
        assert!(seen.iter().all(|&s| s));
        assert!(threshold(0, 0) > 0.0 && threshold(63, 63) < 1.0);
        assert_eq!(threshold(64, 128), threshold(0, 0));
    }
}
