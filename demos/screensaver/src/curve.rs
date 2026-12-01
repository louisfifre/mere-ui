//! The animation curve of the entry: a cubic Bezier from (0, 0) to (1, 1) through two points a person sets, as
//! CSS's `cubic-bezier(x1, y1, x2, y2)`, turned once into a table of 65 values that every reader then reads with
//! a straight line between neighbours.
//!
//! Why a table: solving a Bezier for x needs a search; done here once per setting, in single precision with a
//! fixed bisection that a page repeats with `Math.fround`, the table is the same to the bit in Rust and in
//! JavaScript, and a shader only reads it, which costs two loads and a line per pixel and stays the same for any
//! later shape of curve. Within a sixty-fourth of the way the line departs from the Bezier by less than 0.002 for
//! every curve a person can set (`tests/entry.rs`).
//!
//! Each number is clamped to 0..=1. Then both coordinates of the Bezier never go back (their Bernstein
//! coefficients x1, x2 - x1, 1 - x2 make a non-negative quadratic), so a curve never runs back: a grain never
//! lightens and the front never retreats.

use crate::params::Params;

/// Steps of a table: it holds `SAMPLES + 1` values, at shares 0, 1/64, ..., 1.
pub const SAMPLES: usize = 64;

pub type Table = [f32; SAMPLES + 1];

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Curve {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

/// One coordinate of the Bezier at parameter `s`, with control values `p1` and `p2`; written in the order a page
/// repeats with `Math.fround` after each operation.
fn axis(s: f32, p1: f32, p2: f32) -> f32 {
    let u = 1.0 - s;
    let a = 3.0 * u * u * s * p1;
    let b = 3.0 * u * s * s * p2;
    a + b + s * s * s
}

/// The parameter at which the coordinate with controls `p1`, `p2` reaches `target`: 32 halvings, enough for
/// single precision, the same in every language.
fn solve(target: f32, p1: f32, p2: f32) -> f32 {
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..32 {
        let mid = (lo + hi) * 0.5;
        if axis(mid, p1, p2) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) * 0.5
}

impl Curve {
    pub const LINEAR: Curve = Curve { x1: 0.0, y1: 0.0, x2: 1.0, y2: 1.0 };

    /// The curve of a setting, from its four `Params` fields `<name>_x1` ... `_y2`; each clamped to 0..=1.
    pub fn of(p: &Params, name: &str) -> Curve {
        let entries = p.entries();
        let get = |k: &str| {
            let field = format!("{name}_{k}");
            entries.iter().find(|(n, _)| *n == field).unwrap_or_else(|| panic!("no curve field {field}")).1.clamp(0.0, 1.0)
        };
        Curve { x1: get("x1"), y1: get("y1"), x2: get("x2"), y2: get("y2") }
    }

    /// y at each share i / 64 of x: how far the animated value has gone at each share of its duration.
    pub fn table(&self) -> Table {
        build(self.x1, self.x2, self.y1, self.y2)
    }

    /// x at each share i / 64 of y: at which share of its duration the animated value reaches each share of its
    /// way, what the spread needs (it knows how far a grain is and asks when the front gets there).
    pub fn inverse_table(&self) -> Table {
        build(self.y1, self.y2, self.x1, self.x2)
    }
}

/// The table of the coordinate `out` against even steps of the coordinate `by`, kept non-decreasing against the
/// last bit of rounding.
fn build(by1: f32, by2: f32, out1: f32, out2: f32) -> Table {
    let mut t = [0.0f32; SAMPLES + 1];
    t[SAMPLES] = 1.0;
    for i in 1..SAMPLES {
        let s = solve(i as f32 / SAMPLES as f32, by1, by2);
        t[i] = axis(s, out1, out2).clamp(t[i - 1], 1.0);
    }
    t
}

/// The table read at share `u` (clamped to 0..=1), with a straight line between its two nearest values: what a
/// shader does too, step for step.
pub fn read(t: &Table, u: f32) -> f32 {
    let v = u.clamp(0.0, 1.0) * SAMPLES as f32;
    let i = (v.floor() as usize).min(SAMPLES - 1);
    let f = v - i as f32;
    t[i] + (t[i + 1] - t[i]) * f
}
