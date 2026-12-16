
use crate::params::Params;

pub const SAMPLES: usize = 64;

pub type Table = [f32; SAMPLES + 1];

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Curve {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

fn axis(s: f32, p1: f32, p2: f32) -> f32 {
    let u = 1.0 - s;
    let a = 3.0 * u * u * s * p1;
    let b = 3.0 * u * s * s * p2;
    a + b + s * s * s
}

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

    pub fn of(p: &Params, name: &str) -> Curve {
        let entries = p.entries();
        let get = |k: &str| {
            let field = format!("{name}_{k}");
            entries.iter().find(|(n, _)| *n == field).unwrap_or_else(|| panic!("no curve field {field}")).1.clamp(0.0, 1.0)
        };
        Curve { x1: get("x1"), y1: get("y1"), x2: get("x2"), y2: get("y2") }
    }

    pub fn table(&self) -> Table {
        build(self.x1, self.x2, self.y1, self.y2)
    }

    pub fn inverse_table(&self) -> Table {
        build(self.y1, self.y2, self.x1, self.x2)
    }
}

fn build(by1: f32, by2: f32, out1: f32, out2: f32) -> Table {
    let mut t = [0.0f32; SAMPLES + 1];
    t[SAMPLES] = 1.0;
    for i in 1..SAMPLES {
        let s = solve(i as f32 / SAMPLES as f32, by1, by2);
        t[i] = axis(s, out1, out2).clamp(t[i - 1], 1.0);
    }
    t
}

pub fn read(t: &Table, u: f32) -> f32 {
    let v = u.clamp(0.0, 1.0) * SAMPLES as f32;
    let i = (v.floor() as usize).min(SAMPLES - 1);
    let f = v - i as f32;
    t[i] + (t[i + 1] - t[i]) * f
}
